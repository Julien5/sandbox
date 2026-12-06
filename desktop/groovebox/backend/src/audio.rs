use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{FromSample, SizedSample};
use fundsp::prelude::*;
use rtrb::Consumer;
use std::io;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use crate::event::{FrontendEvent, FrontendEvents, MidiEvent};

pub const DEFAULT_WAV_PATH: &str = "/tmp/output.wav";

const BUFFER_FRAMES: u32 = 128;

#[derive(Clone)]
pub enum AudioPort {
    Device,
    File(String),
}

struct AudioHandle {
    thread: Option<JoinHandle<()>>,
    stop: Arc<AtomicBool>,
}

struct Speaker {
    stream: cpal::Stream,
    handle: AudioHandle,
}

struct WaveFile {
    handle: AudioHandle,
}

enum AudioConnection {
    None,
    AudioSpeaker(Speaker),
    AudioFile(WaveFile),
}

pub struct AudioOutput {
    source: AudioPort,
    connection: Mutex<AudioConnection>,
}

impl AudioOutput {
    pub fn new_device() -> Self {
        Self {
            source: AudioPort::Device,
            connection: Mutex::new(AudioConnection::None),
        }
    }

    pub fn new_file(path: &str) -> Self {
        Self {
            source: AudioPort::File(path.to_string()),
            connection: Mutex::new(AudioConnection::None),
        }
    }

    pub fn start_stream(
        &self,
        midi_events: Consumer<MidiEvent>,
        frontend_events: Consumer<FrontendEvent>,
    ) {
        match &self.source {
            AudioPort::File(path) => self.start_file_stream(path, midi_events, frontend_events),
            AudioPort::Device => self.start_device_stream(midi_events, frontend_events),
        }
    }

    pub fn done(&self) -> bool {
        match &*self.connection.lock().unwrap() {
            AudioConnection::AudioFile(file) => file.handle.thread.as_ref().unwrap().is_finished(),
            AudioConnection::AudioSpeaker(_) => true,
            AudioConnection::None => true,
        }
    }

    fn start_file_stream(
        &self,
        path: &str,
        mut midi_events: Consumer<MidiEvent>,
        mut frontend_events: Consumer<FrontendEvent>,
    ) {
        let stop = Arc::new(AtomicBool::new(false));
        let stop_thread = stop.clone();
        let path = path.to_string();
        let handle = thread::Builder::new()
            .name("nano-audio-sim".into())
            .spawn(move || {
                let spec = hound::WavSpec {
                    channels: 2,
                    sample_rate: 44100,
                    bits_per_sample: 16,
                    sample_format: hound::SampleFormat::Int,
                };

                let Ok(mut writer) = hound::WavWriter::create(&path, spec) else {
                    log::error!("could not create wav file {}", path);
                    return;
                };

                let freq = shared(300.0);
                let mut graph = Box::new(Graph::new(spec.sample_rate as usize, freq));
                let mut rendered: usize = 0;
                let start = Instant::now();
                loop {
                    if stop_thread.load(Ordering::Relaxed) {
                        break;
                    }
                    while let Ok(event) = midi_events.pop() {
                        graph.apply_midi_event(event);
                    }
                    while let Ok(event) = frontend_events.pop() {
                        graph.apply_frontend_event(event);
                    }
                    rendered += send_to_file(&mut writer, &mut graph);
                    let target = rendered as f64 / spec.sample_rate as f64; // seconds of wall clock
                    let elapsed = start.elapsed().as_secs_f64();
                    if target > elapsed {
                        thread::sleep(Duration::from_secs_f64(target - elapsed));
                    } //
                }

                let _ = writer.finalize();
            })
            .expect("failed to spawn audio simulation thread");

        *self.connection.lock().unwrap() = AudioConnection::AudioFile(WaveFile {
            handle: AudioHandle {
                thread: Some(handle),
                stop,
            },
        });
    }

    fn start_device_stream(
        &self,
        mut midi_events: Consumer<MidiEvent>,
        mut frontend_events: Consumer<FrontendEvent>,
    ) {
        let host = cpal::default_host();
        let device = host.default_output_device().expect("no output device");
        let config = device.default_output_config().expect("no output config");
        let sample_rate = config.sample_rate() as usize;
        let channels = config.channels() as usize;
        let sample_format = config.sample_format();

        log::trace!(
            "audio device config: {} Hz, {} ch, {:?}",
            sample_rate,
            channels,
            sample_format
        );

        let stop = Arc::new(AtomicBool::new(false));
        let stop_clone = stop.clone();
        let frames_written = Arc::new(std::sync::atomic::AtomicUsize::new(0));
        let frames_written_clone = frames_written.clone();

        let err_fn = move |err| {
            log::error!("cpal stream error: {}", err);
        };

        let mut config: cpal::StreamConfig = config.into();
        config.buffer_size = cpal::BufferSize::Fixed(BUFFER_FRAMES);
        let freq = shared(300.0);
        let mut graph = Box::new(Graph::new(sample_rate, freq));
        let stream_result = device.build_output_stream(
            config,
            move |data: &mut [f32], _: &cpal::OutputCallbackInfo| {
                if stop_clone.load(Ordering::Relaxed) {
                    return;
                }
                while let Ok(event) = midi_events.pop() {
                    graph.apply_midi_event(event);
                }
                while let Ok(event) = frontend_events.pop() {
                    graph.apply_frontend_event(event);
                }
                send_to_speakers(data, &channels, &mut graph);
                frames_written_clone.fetch_add(data.len() / channels, Ordering::Relaxed);
            },
            err_fn,
            None,
        );

        let stream = match stream_result {
            Ok(s) => s,
            Err(e) => {
                log::error!("could not build output stream: {}", e);
                return;
            }
        };

        if let Err(e) = stream.play() {
            log::error!("could not play output stream: {}", e);
            return;
        }

        *self.connection.lock().unwrap() = AudioConnection::AudioSpeaker(Speaker {
            stream,
            handle: AudioHandle { thread: None, stop },
        });
    }

    pub fn disconnect(&self) {
        log::info!("audio disconnect: start");
        let conn = std::mem::replace(&mut *self.connection.lock().unwrap(), AudioConnection::None);
        match conn {
            AudioConnection::AudioSpeaker(speaker) => {
                speaker.handle.stop.store(true, Ordering::Relaxed);
                drop(speaker.stream);
            }
            AudioConnection::AudioFile(file) => {
                file.handle.stop.store(true, Ordering::Relaxed);
                let _ = file.handle.thread.unwrap().join();
            }
            AudioConnection::None => {}
        }
        log::info!("audio disconnect: done");
    }
}

struct Graph {
    unit: Box<dyn AudioUnit>,
    freq: fundsp::shared::Shared,
}

impl Graph {
    fn make_chirp(sample_rate: usize, base_freq: &Shared) -> Box<dyn AudioUnit> {
        // `envelope` outputs the decaying sweep offset; `var(&base_freq)` adds the base pitch in the graph
        let sweep = envelope(|t: f64| 2000.0 * (-t * 25.0).exp());
        let freq = var(&base_freq) + sweep;
        let amp = envelope(|t: f64| (-t * 12.0).exp());
        let mut chirp = Box::new((freq >> sine::<f32>()) * amp >> pan(0.25));
        chirp.set_sample_rate(sample_rate as f64);
        chirp.allocate();
        chirp
    }
    pub fn new(sample_rate: usize, freq: Shared) -> Self {
        let unit = Self::make_chirp(sample_rate, &freq);
        Graph { unit, freq }
    }

    pub fn get_stereo(&mut self) -> (f32, f32) {
        self.unit.get_stereo()
    }

    pub fn apply_midi_event(&mut self, event: MidiEvent) {
        if event.is_note_on() {
            let f2 = self.freq.value() + 64.0;
            self.freq.set_value(f2);
            self.unit.reset();
        }
    }

    pub fn apply_frontend_event(&mut self, event: FrontendEvent) {
        match event.event {
            FrontendEvents::ChangeFrequency(f) => {
                self.freq.set_value(f);
                self.unit.reset();
            }
        }
    }
}

fn send_to_speakers<T: SizedSample + FromSample<f64>>(
    output: &mut [T],
    channels: &usize,
    graph: &mut Graph,
) {
    for frame in output.chunks_mut(*channels) {
        let sample = graph.get_stereo();
        let left: T = T::from_sample(sample.0 as f64);
        let right: T = T::from_sample(sample.1 as f64);

        for (channel, sample) in frame.iter_mut().enumerate() {
            *sample = if channel & 1 == 0 { left } else { right };
        }
    }
}

fn send_to_file<W>(writer: &mut hound::WavWriter<W>, graph: &mut Graph) -> usize
where
    W: io::Write + io::Seek,
{
    const RENDER_BLOCK: usize = 128;
    let mut rendered = 0;
    for _ in 0..RENDER_BLOCK {
        let (l, r) = graph.get_stereo();
        let ftoi = |f| (f * i16::MAX as f32) as i16;
        let _ = writer.write_sample(ftoi(l));
        let _ = writer.write_sample(ftoi(r));
        rendered += 1;
    }
    rendered
}

use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use fundsp::prelude::*;
use rtrb::Consumer;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};

use crate::event::{FrontendEvent, FrontendEvents, MidiEvent};

pub const DEFAULT_WAV_PATH: &str = "/tmp/output.wav";

const BUFFER_FRAMES: u32 = 128;

#[derive(Clone)]
pub enum AudioPort {
    Device,
    Simulation(String),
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
            source: AudioPort::Simulation(path.to_string()),
            connection: Mutex::new(AudioConnection::None),
        }
    }

    pub fn start_stream(
        &self,
        midi_events: Consumer<MidiEvent>,
        frontend_events: Consumer<FrontendEvent>,
    ) {
        match &self.source {
            AudioPort::Simulation(path) => self.start_simulation_stream(path, midi_events),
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

    fn start_simulation_stream(&self, path: &str, mut events: Consumer<MidiEvent>) {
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
                let sr = spec.sample_rate as f32;
                let mut graph = Box::new(Graph::new(sr, freq));

                for _ in 0..u32::MAX {
                    if stop_thread.load(Ordering::Relaxed) {
                        break;
                    }
                    while let Ok(event) = events.pop() {
                        apply_midi_event(&mut graph, event);
                    }
                    let value = graph.unit.get_mono();
                    let s16 = (value * i16::MAX as f32) as i16;
                    let _ = writer.write_sample(s16);
                    let _ = writer.write_sample(s16);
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
        let sr = config.sample_rate() as f32;
        let channels = config.channels() as usize;
        let sample_format = config.sample_format();

        log::trace!(
            "audio device config: {} Hz, {} ch, {:?}",
            sr,
            channels,
            sample_format
        );

        let stop = Arc::new(AtomicBool::new(false));
        let stop_clone = stop.clone();
        let frames_written = Arc::new(std::sync::atomic::AtomicU64::new(0));
        let frames_written_clone = frames_written.clone();

        let err_fn = move |err| {
            log::error!("cpal stream error: {}", err);
        };

        let mut config: cpal::StreamConfig = config.into();
        config.buffer_size = cpal::BufferSize::Fixed(BUFFER_FRAMES);
        let freq = shared(300.0);
        let mut graph = Box::new(Graph::new(sr, freq));

        let stream_result = device.build_output_stream(
            config,
            move |data: &mut [f32], _: &cpal::OutputCallbackInfo| {
                while let Ok(event) = midi_events.pop() {
                    apply_midi_event(&mut graph, event);
                }
                while let Ok(event) = frontend_events.pop() {
                    apply_frontend_event(&mut graph, event);
                }
                let stop = stop_clone.load(Ordering::Relaxed);
                let mut param = FrameParameters { stop, channels };
                match fill_frame(data, &mut param, &mut graph.unit) {
                    Ok(_) => {
                        let len = data.len() / channels;
                        frames_written_clone.fetch_add(len as u64, Ordering::Relaxed);
                    }
                    Err(_) => {
                        return;
                    }
                }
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

struct FrameParameters {
    stop: bool,
    channels: usize,
}

struct FrameError {
    _code: u32,
}

struct Graph {
    unit: Box<dyn AudioUnit>,
    freq: fundsp::shared::Shared,
}

impl Graph {
    fn make_chirp(sr: f32, base_freq: &Shared) -> Box<dyn AudioUnit> {
        // `envelope` outputs the decaying sweep offset; `var(&base_freq)` adds the base pitch in the graph
        let sweep = envelope(|t: f64| 2000.0 * (-t * 25.0).exp());
        let freq = var(&base_freq) + sweep;
        let amp = envelope(|t: f64| (-t * 12.0).exp());
        let mut chirp = Box::new((freq >> sine::<f32>()) * amp >> pan(0.25));
        chirp.set_sample_rate(sr as f64);
        chirp.allocate();
        chirp
    }
    pub fn new(sr: f32, freq: Shared) -> Self {
        let unit = Self::make_chirp(sr, &freq);
        Graph { unit, freq }
    }
}

fn apply_midi_event(signal: &mut Box<Graph>, event: MidiEvent) {
    if event.is_note_on() {
        let f2 = signal.freq.value() + 64.0;
        signal.freq.set_value(f2);
        signal.unit.reset();
    }
}

fn apply_frontend_event(signal: &mut Box<Graph>, event: FrontendEvent) {
    match event.event {
        FrontendEvents::ChangeFrequency(f) => {
            signal.freq.set_value(f);
            signal.unit.reset();
        }
    }
}

fn fill_frame(
    frame: &mut [f32],
    data: &mut FrameParameters,
    signal: &mut Box<dyn AudioUnit>,
) -> std::result::Result<(), FrameError> {
    if data.stop {
        for sample in frame.iter_mut() {
            *sample = 0.0;
        }
        return Err(FrameError { _code: 1 });
    }
    for frame in frame.chunks_mut(data.channels) {
        let (l, r) = signal.get_stereo();
        for (index, s) in frame.iter_mut().enumerate() {
            if index == 0 {
                *s = l;
            } else {
                assert!(index == 1);
                *s = r;
            }
        }
    }
    Ok(())
}

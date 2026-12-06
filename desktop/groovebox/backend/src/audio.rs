use cpal::traits::{DeviceTrait, HostTrait, StreamTrait};
use cpal::{FromSample, SizedSample};
use rtrb::Consumer;
use std::io;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::{self, JoinHandle};
use std::time::{Duration, Instant};

use crate::event::*;
use crate::graph::*;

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

                let mut graph = Box::new(Graph::new(spec.sample_rate as usize));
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
                    let current = start.elapsed().as_secs_f64();
                    graph.fill_sequencer(current);
                    if target > current {
                        thread::sleep(Duration::from_secs_f64(target - current));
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
        let mut samples_written = 0usize;

        let err_fn = move |err| {
            log::error!("cpal stream error: {}", err);
        };

        let mut config: cpal::StreamConfig = config.into();
        config.buffer_size = cpal::BufferSize::Fixed(BUFFER_FRAMES);
        let mut graph = Box::new(Graph::new(sample_rate));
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
                samples_written += send_to_speakers(data, &channels, &mut graph);

                let current_time = samples_written as f64 / sample_rate as f64;
                graph.fill_sequencer(current_time);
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

fn send_to_speakers<T: SizedSample + FromSample<f64>>(
    output: &mut [T],
    channels: &usize,
    graph: &mut Graph,
) -> usize {
    for frame in output.chunks_mut(*channels) {
        let sample = graph.get_stereo();
        let left: T = T::from_sample(sample.0 as f64);
        let right: T = T::from_sample(sample.1 as f64);

        for (channel, sample) in frame.iter_mut().enumerate() {
            *sample = if channel & 1 == 0 { left } else { right };
        }
    }
    output.len() / channels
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

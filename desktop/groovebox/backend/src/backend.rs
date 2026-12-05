#![allow(dead_code, unused)]

use rtrb::Producer;

use crate::{
    audio::AudioOutput,
    event::{self, FrontendEvent, MidiEvent},
    midi, simulation,
};

pub type MidiPort = midi::MidiPort;

pub struct Backend {
    midi: Option<midi::Midi>,
    audio: Option<AudioOutput>,
    frontend_audio_in: Option<Producer<FrontendEvent>>,
}

impl Backend {
    pub fn new() -> Self {
        Self {
            midi: None,
            audio: None,
            frontend_audio_in: None,
        }
    }

    pub fn list_midi_ports() -> Vec<MidiPort> {
        midi::list_midi_ports()
    }

    pub fn select_midi_port(&mut self, port: &MidiPort) {
        assert!(self.midi.is_none());
        self.midi = Some(midi::Midi::new_device(port));
    }

    pub fn select_midi_simulation(&mut self, spec: &str) {
        assert!(self.midi.is_none());
        self.midi = Some(midi::Midi::new_simulation(spec));
    }

    pub fn select_audio_device(&mut self) {
        assert!(self.audio.is_none());
        self.audio = Some(AudioOutput::new_device());
    }

    pub fn select_audio_file(&mut self, path: &str) {
        assert!(self.audio.is_none());
        self.audio = Some(AudioOutput::new_file(path));
    }

    pub fn open(&mut self, event_sender: event::EventSender, error_sender: event::ErrorSender) {
        let (midi_audio_in, midi_audio_out) = rtrb::RingBuffer::<event::MidiEvent>::new(4096);
        let (frontend_audio_in, frontend_audio_out) =
            rtrb::RingBuffer::<event::FrontendEvent>::new(4096);
        self.frontend_audio_in = Some(frontend_audio_in);
        match self.midi.as_ref() {
            Some(midi) => {
                midi.start_event_stream(midi_audio_in, event_sender, error_sender);
            }
            None => {}
        }
        match self.audio.as_ref() {
            Some(audio) => {
                audio.start_stream(midi_audio_out, frontend_audio_out);
            }
            None => {}
        }
    }

    pub fn send_event(&mut self, event: FrontendEvent) {
        debug_assert!(self.frontend_audio_in.is_some());
        let _ = self.frontend_audio_in.as_mut().unwrap().push(event);
    }

    pub fn done(&self) -> bool {
        let b1 = match self.midi.as_ref() {
            None => true,
            Some(midi) => midi.stream_done(),
        };
        let b2 = match self.audio.as_ref() {
            Some(audio) => audio.done(),
            None => true,
        };
        b1 && b2
    }

    pub fn disconnect(&mut self) {
        if self.midi.is_none() && self.audio.is_none() {
            return;
        }
        match self.midi.as_ref() {
            Some(midi) => {
                midi.disconnect();
            }
            None => {}
        }
        self.midi = None;
        match self.audio.as_ref() {
            Some(audio) => {
                audio.disconnect();
            }
            None => {}
        }
        self.audio = None;
    }
}

pub fn test_log() {
    log::trace!("backend test log trace");
    log::info!("backend test log info");
    log::error!("backend test log error");
}

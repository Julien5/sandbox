#![allow(dead_code)]

use fundsp::prelude::*;

use crate::event::{FrontendEvent, FrontendEvents, MidiEvent};

pub struct Graph {
    master: Box<dyn AudioUnit>,
    sequencer: Sequencer,
    midi_controlled: fundsp::shared::Shared,
    time_controlled: fundsp::shared::Shared,
    sample_rate: usize,
    sound_factory: Box<dyn MakeSound + Send>,
    next_step_done: Option<usize>,
}

trait MakeSound: Send {
    fn create(&mut self) -> Box<dyn AudioUnit>;
}

struct ChirpFactory {
    sample_rate: usize,
    freq: Shared,
}

impl ChirpFactory {
    fn new(sample_rate: usize, freq: Shared) -> Self {
        ChirpFactory { sample_rate, freq }
    }
}

impl MakeSound for ChirpFactory {
    fn create(&mut self) -> Box<dyn AudioUnit> {
        // `envelope` outputs the decaying sweep offset; `var(&base_freq)` adds the base pitch in the graph
        let sweep = envelope(|t: f64| 1000.0 * (-t * 5.0).exp());
        let freq = var(&self.freq) + sweep;
        let amp = envelope(|t: f64| (-t * 2.0).exp());
        let mut chirp = Box::new((freq >> sine::<f32>()) * amp >> pan(0.25));
        chirp.set_sample_rate(self.sample_rate as f64);
        chirp.allocate();
        chirp
    }
}

impl Graph {
    fn time(step: usize) -> f64 {
        let bpm = 120f64;
        // at a given bpm, a 16th-note step lasts 60/bpm/4 seconds
        step as f64 * 60.0 / bpm / 4.0
    }

    fn step(time: f64) -> usize {
        let bpm = 120f64;
        (bpm * time / 15.0).floor() as usize
    }

    fn make_live_instrument(
        sample_rate: usize,
        base_freq: &Shared,
    ) -> An<impl AudioNode<Inputs = U0, Outputs = U2> + use<>> {
        // `envelope` outputs the decaying sweep offset; `var(&base_freq)` adds the base pitch in the graph
        let sweep = envelope(|t: f64| 20.0 * (-t * 25.0).exp());
        let freq = var(&base_freq) + sweep;
        let amp = envelope(|t: f64| (-t * 10.0).exp());
        let mut chirp = (freq >> sine::<f32>()) * amp >> pan(0.25);
        chirp.set_sample_rate(sample_rate as f64);
        chirp.allocate();
        chirp
    }

    pub fn fill_sequencer(&mut self, current_time: f64) {
        let step = Self::step(current_time);
        let next_step = step + 1;
        match self.next_step_done {
            Some(next) => {
                if next == next_step {
                    return;
                }
            }
            _ => {}
        }
        let next_step_time = Self::time(next_step);
        if next_step % 4 == 0 {
            log::info!("next step time: {:.2}s", next_step_time);
            let s8 = next_step / 4;
            self.time_controlled.set_value(350f32 + 50f32 * s8 as f32);
            self.sequencer.push(
                next_step_time,
                next_step_time + 0.6,
                Fade::Smooth,
                0.0,
                0.5,
                self.sound_factory.create(),
            );
        }
        self.next_step_done = Some(next_step);
        // self.sequencer.commit();
    }
    pub fn new(sample_rate: usize) -> Self {
        let time_controlled = shared(300.0);
        let midi_controlled = shared(300.0);
        let live = Self::make_live_instrument(sample_rate, &midi_controlled);
        let mut sequencer = Sequencer::new(0, 2, ReplayMode::All);
        let backend = sequencer.backend();
        let master = Box::new(live + Net::wrap(Box::new(backend)));
        let sound_factory = Box::new(ChirpFactory::new(sample_rate, time_controlled.clone()));
        Graph {
            master,
            sequencer,
            midi_controlled,
            time_controlled,
            sample_rate,
            sound_factory,
            next_step_done: None,
        }
    }

    pub fn get_stereo(&mut self) -> (f32, f32) {
        self.master.get_stereo()
    }

    pub fn apply_midi_event(&mut self, event: MidiEvent) {
        if event.is_note_on() {
            log::info!("note: {}", event.note);
            let f2 = 120.0 + (event.note - 48) as f32 * 16.0;
            self.midi_controlled.set_value(f2);
            self.master.reset();
        }
    }

    pub fn apply_frontend_event(&mut self, event: FrontendEvent) {
        match event.event {
            FrontendEvents::ChangeFrequency(f) => {
                self.midi_controlled.set_value(f);
                self.master.reset();
            }
        }
    }
}

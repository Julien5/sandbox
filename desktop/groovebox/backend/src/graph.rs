use fundsp::prelude::*;

use crate::event::{FrontendEvent, FrontendEvents, MidiEvent};

pub struct Graph {
    master: Box<dyn AudioUnit>,
    #[allow(dead_code)]
    sequencer: Sequencer,
    freq: fundsp::shared::Shared,
    sample_rate: usize,
}

impl Graph {
    fn step_time(step: usize, bpm: f64) -> f64 {
        // at a given bpm, a 16th-note step lasts 60/bpm/4 seconds
        step as f64 * 60.0 / bpm / 4.0
    }
    fn make_chirp0(&self) -> An<impl AudioNode<Inputs = U0, Outputs = U2> + use<>> {
        // `envelope` outputs the decaying sweep offset; `var(&base_freq)` adds the base pitch in the graph
        let sweep = envelope(|t: f64| 1000.0 * (-t * 5.0).exp());
        let freq = 350.0 + sweep;
        let amp = envelope(|t: f64| (-t * 2.0).exp());
        let mut chirp = (freq >> sine::<f32>()) * amp >> pan(0.25);
        chirp.set_sample_rate(self.sample_rate as f64);
        chirp.allocate();
        chirp
    }

    fn make_chirp(
        sample_rate: usize,
        base_freq: &Shared,
    ) -> An<impl AudioNode<Inputs = U0, Outputs = U2> + use<>> {
        // `envelope` outputs the decaying sweep offset; `var(&base_freq)` adds the base pitch in the graph
        let sweep = envelope(|t: f64| 1000.0 * (-t * 5.0).exp());
        let freq = var(&base_freq) + sweep;
        let amp = envelope(|t: f64| (-t * 2.0).exp());
        let mut chirp = (freq >> sine::<f32>()) * amp >> pan(0.25);
        chirp.set_sample_rate(sample_rate as f64);
        chirp.allocate();
        chirp
    }
    pub fn fill_sequencer(&mut self) {
        let bpm = 120f64;
        for i in 0..16 * 128 {
            let t = Self::step_time(i, bpm);
            if i % 4 == 0 {
                self.sequencer.push(
                    t,
                    t + 0.6,
                    Fade::Smooth,
                    0.0,
                    0.5,
                    Box::new(self.make_chirp0()),
                );
            }
        }
    }
    pub fn new(sample_rate: usize, freq: Shared) -> Self {
        let live = Self::make_chirp(sample_rate, &freq);
        let mut sequencer = Sequencer::new(0, 2, ReplayMode::All);
        let backend = sequencer.backend();
        let master = Box::new(live + Net::wrap(Box::new(backend)));
        Graph {
            master,
            sequencer,
            freq,
            sample_rate,
        }
    }

    pub fn get_stereo(&mut self) -> (f32, f32) {
        self.master.get_stereo()
    }

    pub fn apply_midi_event(&mut self, event: MidiEvent) {
        if event.is_note_on() {
            let f2 = self.freq.value() + 64.0;
            self.freq.set_value(f2);
            self.master.reset();
        }
    }

    pub fn apply_frontend_event(&mut self, event: FrontendEvent) {
        match event.event {
            FrontendEvents::ChangeFrequency(f) => {
                self.freq.set_value(f);
                self.master.reset();
            }
        }
    }
}

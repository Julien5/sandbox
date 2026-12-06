use fundsp::prelude::*;

use crate::event::{FrontendEvent, FrontendEvents, MidiEvent};

pub struct Graph {
    live: Box<dyn AudioUnit>,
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
        let live = Self::make_chirp(sample_rate, &freq);
        Graph { live, freq }
    }

    pub fn get_stereo(&mut self) -> (f32, f32) {
        self.live.get_stereo()
    }

    pub fn apply_midi_event(&mut self, event: MidiEvent) {
        if event.is_note_on() {
            let f2 = self.freq.value() + 64.0;
            self.freq.set_value(f2);
            self.live.reset();
        }
    }

    pub fn apply_frontend_event(&mut self, event: FrontendEvent) {
        match event.event {
            FrontendEvents::ChangeFrequency(f) => {
                self.freq.set_value(f);
                self.live.reset();
            }
        }
    }
}

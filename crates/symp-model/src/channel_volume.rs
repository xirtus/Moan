//! MIDI CC7 output stage for engines with fixed internal render blocks.
//! Apply changes at host sample offsets, independent of the synthesis clock.

use crate::{SympEvent, SympEventKind};

#[derive(Clone, Copy, Debug)]
pub struct ChannelVolume {
    gain: f32,
    target: f32,
    step: f32,
    remaining: usize,
    ramp: usize,
}

impl ChannelVolume {
    pub fn new(sr: f32) -> Self {
        Self {
            gain: 1.0,
            target: 1.0,
            step: 0.0,
            remaining: 0,
            ramp: (0.005 * sr.max(8000.0)) as usize,
        }
    }

    pub fn reset(&mut self) {
        self.gain = 1.0;
        self.target = 1.0;
        self.remaining = 0;
    }

    pub fn set(&mut self, value: f32) {
        if !value.is_finite() {
            return;
        }
        let value = value.clamp(0.0, 1.0);
        let target = value * value;
        if self.target != target {
            self.target = target;
            self.step = (target - self.gain) / self.ramp as f32;
            self.remaining = self.ramp;
        }
    }

    pub fn tick(&mut self) -> f32 {
        if self.remaining != 0 {
            self.remaining -= 1;
            self.gain = if self.remaining == 0 {
                self.target
            } else {
                self.gain + self.step
            };
        }
        self.gain
    }

    pub fn process(&mut self, events: &[SympEvent], l: &mut [f32], r: &mut [f32]) {
        if events.is_empty() && self.gain == 1.0 && self.remaining == 0 {
            return;
        }
        let mut next = 0;
        for (i, (left, right)) in l.iter_mut().zip(r.iter_mut()).enumerate() {
            while next < events.len() && events[next].sample_offset as usize <= i {
                if let SympEventKind::ControlChange { cc: 7, value } = events[next].kind {
                    self.set(value);
                }
                next += 1;
            }
            let gain = self.tick();
            *left *= gain;
            *right *= gain;
        }
    }
}

// SPDX-License-Identifier: GPL-3.0-or-later
//! Port of `chowdsp/tape/ToneControl.h/.cpp` (Surge XT, GPL-3.0-or-later; Jatin Chowdhury):
//! the tape model's pre-emphasis tilt (shelving) filter, with a matching de-emphasis stage.
use crate::shared::iir::ShelfFilter;
use crate::shared::smoothed_value::SmoothedMult;
use symp_riptide_core::consts::BLOCK_SIZE;
#[allow(unused_imports)]
use symp_riptide_core::util::*;

const SLEW_TIME: f64 = 0.05;

pub struct ToneStage {
    tone: [ShelfFilter; 2],
    low_gain: [SmoothedMult; 2],
    high_gain: [SmoothedMult; 2],
    t_freq: [SmoothedMult; 2],
    fs: f32,
}

impl Default for ToneStage {
    fn default() -> Self {
        ToneStage {
            tone: [ShelfFilter::default(); 2],
            low_gain: [SmoothedMult::new(1.0); 2],
            high_gain: [SmoothedMult::new(1.0); 2],
            t_freq: [SmoothedMult::new(500.0); 2],
            fs: 44100.0,
        }
    }
}

fn set_smooth_values(values: &mut [SmoothedMult; 2], new_value: f32) {
    if new_value == values[0].get_target_value() {
        return;
    }
    values[0].set_target_value(new_value);
    values[1].set_target_value(new_value);
}

impl ToneStage {
    pub fn prepare(&mut self, sample_rate: f64) {
        self.fs = sample_rate as f32;
        for ch in 0..2 {
            for v in [
                &mut self.low_gain[ch],
                &mut self.high_gain[ch],
                &mut self.t_freq[ch],
            ] {
                v.reset_sr(sample_rate, SLEW_TIME);
                let t = v.get_target_value();
                v.set_current_and_target_value(t);
            }
            self.tone[ch].reset();
            self.tone[ch].calc_coefs(
                self.low_gain[ch].get_target_value(),
                self.high_gain[ch].get_target_value(),
                self.t_freq[ch].get_target_value(),
                self.fs,
            );
        }
    }

    pub fn set_low_gain(&mut self, low_gain_db: f32) {
        set_smooth_values(&mut self.low_gain, 10.0f32.powf(low_gain_db * 0.05));
    }
    pub fn set_high_gain(&mut self, high_gain_db: f32) {
        set_smooth_values(&mut self.high_gain, 10.0f32.powf(high_gain_db * 0.05));
    }
    pub fn set_trans_freq(&mut self, new_t_freq: f32) {
        set_smooth_values(&mut self.t_freq, new_t_freq);
    }

    pub fn process_block(&mut self, l: &mut [f32; BLOCK_SIZE], r: &mut [f32; BLOCK_SIZE]) {
        for ch in 0..2 {
            let x: &mut [f32; BLOCK_SIZE] = if ch == 0 { &mut *l } else { &mut *r };
            if self.low_gain[ch].is_smoothing()
                || self.high_gain[ch].is_smoothing()
                || self.t_freq[ch].is_smoothing()
            {
                for n in 0..BLOCK_SIZE {
                    let lg = self.low_gain[ch].get_next_value();
                    let hg = self.high_gain[ch].get_next_value();
                    let tf = self.t_freq[ch].get_next_value();
                    self.tone[ch].calc_coefs(lg, hg, tf, self.fs);
                    x[n] = self.tone[ch].process_sample(x[n]);
                }
            } else {
                self.tone[ch].process_block(x);
            }
        }
    }
}

#[derive(Default)]
pub struct ToneControl {
    tone_in: ToneStage,
    tone_out: ToneStage,
    bass: f32,
    treble: f32,
}

const DB_SCALE: f32 = 18.0;

impl ToneControl {
    pub fn prepare(&mut self, sample_rate: f64) {
        self.tone_in.prepare(sample_rate);
        self.tone_out.prepare(sample_rate);
    }

    pub fn set_params(&mut self, tone: f32) {
        self.bass = 0.0;
        self.treble = 0.0;
        if tone > 0.0 {
            // boost treble
            self.treble = tone.abs();
            self.bass = -0.5 * self.treble;
        } else if tone < 0.0 {
            // boost bass
            self.bass = tone.abs();
            self.treble = -0.5 * self.bass;
        }
    }

    pub fn process_block_in(&mut self, l: &mut [f32; BLOCK_SIZE], r: &mut [f32; BLOCK_SIZE]) {
        self.tone_in.set_low_gain(DB_SCALE * self.bass);
        self.tone_in.set_high_gain(DB_SCALE * self.treble);
        self.tone_in.set_trans_freq(800.0); // @TODO: make this a parameter later...
        self.tone_in.process_block(l, r);
    }

    pub fn process_block_out(&mut self, l: &mut [f32; BLOCK_SIZE], r: &mut [f32; BLOCK_SIZE]) {
        self.tone_out.set_low_gain(-1.0 * DB_SCALE * self.bass);
        self.tone_out.set_high_gain(-1.0 * DB_SCALE * self.treble);
        self.tone_out.set_trans_freq(800.0); // @TODO: make this a parameter later...
        self.tone_out.process_block(l, r);
    }
}

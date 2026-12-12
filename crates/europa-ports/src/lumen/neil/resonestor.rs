// SPDX-License-Identifier: MIT
//! Resonestor: two-voice bank of four tuned comb resonators excited by the input or noise
//! bursts, from the Clouds "parasites" firmware (Copyright 2014 Matthias Puech, MIT).

use alloc::vec;
use alloc::vec::Vec;

use super::fx::{layout, DelayLine, Float32, FxEngine, Context};
use super::random::Random;
use super::FloatFrame;
use crate::lumen::stmlib::*;

const CHORDS: [[f32; 18]; 3] = [
    [
        0.0, 4.0 / 128.0, 16.0 / 128.0, 4.0 / 128.0, 4.0 / 128.0, 12.0, 12.0, 4.0, 4.0, 3.0, 3.0, 2.0, 4.0, 3.0, 4.0,
        3.0, 4.0, 4.0,
    ],
    [0.0, 8.0 / 128.0, 32.0 / 128.0, 7.0, 12.0, 24.0, 7.0, 7.0, 7.0, 7.0, 7.0, 7.0, 7.0, 7.0, 7.0, 7.0, 7.0, 7.0],
    [
        0.0,
        12.0 / 128.0,
        48.0 / 128.0,
        7.0 + 4.0 / 128.0,
        12.0 + 4.0 / 128.0,
        36.0,
        19.0,
        12.0,
        11.0,
        10.0,
        12.0,
        12.0,
        12.0,
        14.0,
        14.0,
        16.0,
        16.0,
        16.0,
    ],
];

const MAX_COMB: f32 = 1000.0;
const BASE_PITCH: f32 = 261.626;

#[inline]
fn interpolate_plateau(table: &[f32], index: f32, size: f32) -> f32 {
    let (i, f) = integral_fractional(index * size);
    let a = table[i as usize];
    let b = table.get(i as usize + 1).copied().unwrap_or(a);
    if f < 1.0 / 2.0 { a + (b - a) * f * 2.0 } else { b }
}

pub struct Resonestor {
    engine: FxEngine,
    buffer: Vec<f32>,
    feedback: [f32; 2],
    pitch: [f32; 2],
    chord: [f32; 2],
    narrow: [f32; 2],
    damp: [f32; 2],
    harmonicity: [f32; 2],
    distortion: [f32; 2],
    spread_amount: f32,
    stereo: f32,
    separation: f32,
    burst_time: f32,
    burst_comb: f32,
    burst_duration: f32,
    trigger: i16,
    previous_trigger: i16,
    freeze: i16,
    previous_freeze: i16,
    spread_delay: [f32; 3],
    comb_period: [[f32; 2]; 4],
    comb_feedback: [[f32; 2]; 4],
    hp: [[f32; 2]; 4],
    lp: [[Svf; 2]; 4],
    bp: [[Svf; 2]; 4],
    burst_lp: Svf,
    rand_lp: Svf,
    rand_hp: OnePole,
    voice: i32,
}

impl Default for Resonestor {
    fn default() -> Self {
        Self {
            engine: FxEngine::new(16384),
            buffer: vec![0.0; 16384],
            feedback: [0.0; 2],
            pitch: [0.0; 2],
            chord: [0.0; 2],
            narrow: [0.0; 2],
            damp: [0.0; 2],
            harmonicity: [0.0; 2],
            distortion: [0.0; 2],
            spread_amount: 0.0,
            stereo: 0.0,
            separation: 0.0,
            burst_time: 0.0,
            burst_comb: 0.0,
            burst_duration: 0.0,
            trigger: 0,
            previous_trigger: 0,
            freeze: 0,
            previous_freeze: 0,
            spread_delay: [0.0; 3],
            comb_period: [[0.0; 2]; 4],
            comb_feedback: [[0.0; 2]; 4],
            hp: [[0.0; 2]; 4],
            lp: Default::default(),
            bp: Default::default(),
            burst_lp: Svf::default(),
            rand_lp: Svf::default(),
            rand_hp: OnePole::default(),
            voice: 0,
        }
    }
}

impl Resonestor {
    /// Upstream runs on the granular buffer memory; the engine clears it on init.
    pub fn init(&mut self) {
        self.engine.clear(&mut self.buffer);
        for v in 0..2 {
            self.pitch[v] = 0.0;
            self.chord[v] = 0.0;
            self.feedback[v] = 0.0;
            self.narrow[v] = 0.001;
            self.damp[v] = 1.0;
            self.harmonicity[v] = 1.0;
            self.distortion[v] = 0.0;
        }
        self.spread_amount = 0.0;
        self.stereo = 0.0;
        self.burst_time = 0.0;
        self.burst_comb = 1.0;
        self.burst_duration = 0.0;
        self.trigger = 0;
        self.previous_trigger = 0;
        self.freeze = 0;
        self.previous_freeze = 0;
        self.voice = 0;
        for i in 0..3 {
            self.spread_delay[i] = Random::get_float() * 3999.0;
        }
        self.burst_lp.init();
        self.rand_lp.init();
        self.rand_hp.init();
        self.rand_hp.set_f(FreqApprox::Fast, 1.0 / 32000.0);
        for v in 0..2 {
            for p in 0..4 {
                self.lp[p][v].init();
                self.bp[p][v].init();
                self.hp[p][v] = 0.0;
                self.comb_period[p][v] = 0.0;
                self.comb_feedback[p][v] = 0.0;
            }
        }
    }

    fn v(&self) -> usize {
        self.voice as usize
    }
    pub fn set_pitch(&mut self, x: f32) {
        let v = self.v();
        self.pitch[v] = x;
    }
    pub fn set_chord(&mut self, x: f32) {
        let v = self.v();
        self.chord[v] = x;
    }
    pub fn set_feedback(&mut self, x: f32) {
        let v = self.v();
        self.feedback[v] = x;
    }
    pub fn set_narrow(&mut self, x: f32) {
        let v = self.v();
        self.narrow[v] = x;
    }
    pub fn set_damp(&mut self, x: f32) {
        let v = self.v();
        self.damp[v] = x;
    }
    pub fn set_distortion(&mut self, mut x: f32) {
        x *= x * x;
        let v = self.v();
        self.distortion[v] = x;
    }
    pub fn set_trigger(&mut self, t: bool) {
        self.previous_trigger = self.trigger;
        self.trigger = t as i16;
    }
    pub fn set_burst_damp(&mut self, x: f32) {
        self.burst_lp.set_f_q(FreqApprox::Fast, x * x * 0.5, 0.8);
    }
    pub fn set_burst_comb(&mut self, x: f32) {
        self.burst_comb = x;
    }
    pub fn set_burst_duration(&mut self, x: f32) {
        self.burst_duration = x;
    }
    pub fn set_spread_amount(&mut self, x: f32) {
        self.spread_amount = x;
    }
    pub fn set_stereo(&mut self, x: f32) {
        self.stereo = x;
    }
    pub fn set_separation(&mut self, x: f32) {
        self.separation = x;
    }
    pub fn set_freeze(&mut self, f: bool) {
        self.previous_freeze = self.freeze;
        self.freeze = f as i16;
    }
    pub fn set_harmonicity(&mut self, x: f32) {
        let v = self.v();
        self.harmonicity[v] = x;
    }

    #[allow(clippy::too_many_arguments)]
    fn comb(
        &mut self,
        c: &mut Context<'_, Float32>,
        bd: DelayLine,
        line: DelayLine,
        pre: f32,
        part: usize,
        voice: usize,
        vol: f32,
        random: f32,
    ) {
        c.load(0.0);
        c.read(bd, (pre * self.spread_amount) as i32, vol);
        let tap = self.comb_period[part][voice] * (1.0 + random);
        c.interpolate_hermite(line, tap, self.comb_feedback[part][voice] * 0.7);
        c.interpolate_hermite(line, tap * self.harmonicity[voice], self.comb_feedback[part][voice] * 0.3);
        let mut acc = 0.0;
        c.write_to(&mut acc);
        acc = self.lp[part][voice].process(FilterMode::LowPass, acc);
        acc = self.bp[part][voice].process(FilterMode::BandPassNormalized, acc);
        c.load(acc);
        c.hp(&mut self.hp[part][voice], 10.0 / 32000.0);
        c.write_value(&mut acc, 0.5);
        c.soft_limit();
        c.write_value(&mut acc, 2.0);
        c.write(line, 0, 0.0);
    }

    pub fn process(&mut self, in_out: &mut [FloatFrame]) {
        let [c00, c10, c20, c30, bc, bd0, bd1, c01, c11, c21, c31] =
            layout([1000, 1000, 1000, 1000, 200, 4000, 4000, 1000, 1000, 1000, 1000]);
        if self.trigger != 0 && self.previous_trigger == 0 && self.freeze == 0 {
            self.voice = (self.voice == 0) as i32;
        }
        if self.freeze != 0 && self.previous_freeze == 0 {
            self.previous_freeze = self.freeze;
            self.voice = (self.voice == 0) as i32;
        }
        let v = self.v();
        self.comb_period[0][v] = constrain(32000.0 / BASE_PITCH / semitones_to_ratio(self.pitch[v]), 0.0, MAX_COMB);
        for p in 1..4 {
            let pitch = interpolate_plateau(&CHORDS[p - 1], self.chord[v], 16.0);
            self.comb_period[p][v] = constrain(self.comb_period[0][v] / semitones_to_ratio(pitch), 0.0, MAX_COMB);
        }
        for p in 0..4 {
            let freq = 1.0 / self.comb_period[p][v];
            self.bp[p][v].set_f_q(FreqApprox::Fast, freq, self.narrow[v]);
            let lp_freq = constrain((2.0 * freq + 1.0) * self.damp[v], 0.0, 1.0);
            self.lp[p][v].set_f_q(FreqApprox::Fast, lp_freq, 0.4);
            // glibc powf is correctly rounded; libm::powf can be 1 ULP off.
            self.comb_feedback[p][v] = libm::pow(self.feedback[v] as f64, (self.comb_period[p][v] / 32000.0) as f64) as f32;
        }
        if self.trigger != 0 && self.previous_trigger == 0 {
            self.previous_trigger = self.trigger;
            self.burst_time = self.comb_period[0][v];
            self.burst_time *= 2.0 * self.burst_duration;
            for i in 0..3 {
                self.spread_delay[i] = Random::get_float() * (bd0.length - 1) as f32;
            }
        }
        self.rand_lp.set_f_q(FreqApprox::Fast, self.distortion[v] * 0.4, 1.0);

        let mut buffer = core::mem::take(&mut self.buffer);
        for f in in_out.iter_mut() {
            let mut c = self.engine.start::<Float32>(&mut buffer);
            self.burst_time -= 1.0;
            let burst_gain = if self.burst_time > 0.0 { 1.0 } else { 0.0 };
            let mut random = Random::get_float() * 2.0 - 1.0;
            c.read_value(random, burst_gain);
            let comb_fb = 0.6 - self.burst_comb * 0.4;
            let mut comb_del = self.burst_comb * bc.length as f32;
            if comb_del <= 1.0 {
                comb_del = 1.0;
            }
            c.interpolate_hermite(bc, comb_del, comb_fb);
            c.write(bc, 0, 1.0);
            let mut burst = 0.0;
            c.write_to(&mut burst);
            c.load(self.burst_lp.process(FilterMode::LowPass, burst));
            c.write_to(&mut burst);
            c.load(burst);
            c.read_value(f.l, 1.0);
            c.write(bd0, 0, 0.0);
            c.load(burst);
            c.read_value(f.r, 1.0);
            c.write(bd1, 0, 0.0);

            let v = self.v();
            let mut amplitude = self.distortion[v];
            amplitude = 1.0 - amplitude;
            amplitude *= 0.3;
            amplitude *= amplitude;
            random *= amplitude;
            random = self.rand_lp.process(FilterMode::LowPass, random);
            random = self.rand_hp.process(FilterMode::HighPass, random);

            let not_voice = if self.voice == 0 { 1.0 } else { 0.0 };
            let voice_f = self.voice as f32;
            let sd = self.spread_delay;
            self.comb(&mut c, bd0, c00, 0.0, 0, 0, not_voice, random);
            self.comb(&mut c, bd0, c10, sd[0], 1, 0, not_voice, random);
            self.comb(&mut c, bd0, c20, sd[1], 2, 0, not_voice, random);
            self.comb(&mut c, bd0, c30, sd[2], 3, 0, not_voice, random);
            self.comb(&mut c, bd1, c01, 0.0, 0, 1, voice_f, random);
            self.comb(&mut c, bd1, c11, sd[0], 1, 1, voice_f, random);
            self.comb(&mut c, bd1, c21, sd[1], 2, 1, voice_f, random);
            self.comb(&mut c, bd1, c31, sd[2], 3, 1, voice_f, random);

            let st = self.stereo;
            let sep = self.separation;
            let n0 = 1.0 + 0.5 * self.narrow[0];
            let n1 = 1.0 + 0.5 * self.narrow[1];
            // `0.25 * stereo_` is a double literal upstream in this one term.
            let c21_l = (n1 as f64 * (0.25f32 as f64 + 0.25 * st as f64)) as f32;
            c.read(c00, 0, n0 * 0.25 * (1.0 - st) * (1.0 - sep));
            c.read(c10, 0, n0 * (0.25 + 0.25 * st) * (1.0 - sep));
            c.read(c20, 0, n0 * (0.25 * (1.0 - st)) * (1.0 - sep));
            c.read(c30, 0, n0 * (0.25 + 0.25 * st) * (1.0 - sep));
            c.read(c01, 0, n1 * (0.25 + 0.25 * st));
            c.read(c11, 0, n1 * 0.25 * (1.0 - st));
            c.read(c21, 0, c21_l);
            c.read(c31, 0, n1 * 0.25 * (1.0 - st));
            c.write_value(&mut f.l, 0.0);

            c.read(c00, 0, n0 * (0.25 + 0.25 * st));
            c.read(c10, 0, n0 * 0.25 * (1.0 - st));
            c.read(c20, 0, n0 * (0.25 + 0.25 * st));
            c.read(c30, 0, n0 * 0.25 * (1.0 - st));
            c.read(c01, 0, n1 * 0.25 * (1.0 - st) * (1.0 - sep));
            c.read(c11, 0, n1 * (0.25 + 0.25 * st) * (1.0 - sep));
            c.read(c21, 0, n1 * 0.25 * (1.0 - st) * (1.0 - sep));
            c.read(c31, 0, n1 * (0.25 + 0.25 * st) * (1.0 - sep));
            c.write_value(&mut f.r, 0.0);
        }
        self.buffer = buffer;
    }
}

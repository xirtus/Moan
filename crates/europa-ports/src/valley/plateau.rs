// SPDX-License-Identifier: GPL-3.0-or-later
//! Glacier Mesa: port of Valley `Plateau` (ValleyRackFree 2.x, Copyright (C) 2020 Valley Audio
//! Soft, Dale Johnson, GPL-3.0-or-later). A Dattorro (1997) plate reverb with pre-delay, input
//! and tank damping, modulated tank allpasses, hold (freeze), clear and a "tuned" size mode.
//!
//! Upstream quirks kept on purpose: the tank never runs above a 44.1 kHz time base, its damping
//! filters and LFOs always assume 44.1 kHz, and the decay CV rescale adds 0.1 to the knob.

use super::dsp::{tanh_drive, AllpassFilter, InterpDelay, LinearEnvelope, OnePoleHp, OnePoleLp, TriSawLfo};
use super::origin;
use crate::dsp::{clamp, powf_std, rescale};
use crate::rack::{ModuleIo, ModuleSpec, ParamSpec, ProcessArgs, RackModule};

const DATTORRO_SR: f64 = 29761.0;

// ---------------------------------------------------------------------------------------------
// Dattorro1997Tank

const L_APF1: f64 = 672.0;
const L_DELAY1: f64 = 4453.0;
const L_APF2: f64 = 1800.0;
const L_DELAY2: f64 = 3720.0;
const R_APF1: f64 = 908.0;
const R_DELAY1: f64 = 4217.0;
const R_APF2: f64 = 2656.0;
const R_DELAY2: f64 = 3163.0;
const OUTPUT_TAPS: [i64; 7] = [266, 2974, 1913, 1996, 1990, 187, 1066];
const MAX_DIFFUSION: f64 = 0.7;
const LFO_MAX_EXCURSION: f64 = 16.0;
const LFO_FREQS: [f64; 4] = [0.10, 0.150, 0.120, 0.180];
const MIN_TIME_SCALE: f64 = 0.0001;

struct Tank {
    time_padding: f64,
    scaled: [f64; 8], // L apf1, L delay1, L apf2, L delay2, R apf1, R delay1, R apf2, R delay2
    taps: [i64; 7],
    max_sample_rate: f64,
    sample_rate: f64,
    sr_scale: f64,
    max_time_scale: f64,
    time_scale: f64,
    decay_param: f64,
    decay: f64,
    lfo_excursion: f64,
    frozen: bool,
    fade: f64,
    fade_step: f64,
    fade_dir: f64,
    lfo: [TriSawLfo; 4],
    left_sum: f64,
    right_sum: f64,
    l_apf1: AllpassFilter,
    l_delay1: InterpDelay,
    l_hicut: OnePoleLp,
    l_locut: OnePoleHp,
    l_apf2: AllpassFilter,
    l_delay2: InterpDelay,
    r_apf1: AllpassFilter,
    r_delay1: InterpDelay,
    r_hicut: OnePoleLp,
    r_locut: OnePoleHp,
    r_apf2: AllpassFilter,
    r_delay2: InterpDelay,
    l_dc: OnePoleHp,
    r_dc: OnePoleHp,
}

impl Tank {
    fn new(init_sr: f64, max_lfo_depth: f64, max_time_scale: f64) -> Self {
        let sr = 44100.0;
        let mut t = Tank {
            time_padding: max_lfo_depth,
            scaled: [L_APF1, L_DELAY1, L_APF2, L_DELAY2, R_APF1, R_DELAY1, R_APF2, R_DELAY2],
            taps: [0; 7],
            // Upstream never stores the constructor's max sample rate, so it stays 44.1 kHz.
            max_sample_rate: 44100.0,
            sample_rate: sr,
            sr_scale: sr / DATTORRO_SR,
            max_time_scale,
            time_scale: 1.0,
            decay_param: 0.0,
            decay: 0.0,
            lfo_excursion: 0.0,
            frozen: false,
            fade: 1.0,
            fade_step: 1.0 / (0.002 * sr),
            fade_dir: 1.0,
            lfo: Default::default(),
            left_sum: 0.0,
            right_sum: 0.0,
            l_apf1: AllpassFilter::default(),
            l_delay1: InterpDelay::new(512, 0),
            l_hicut: OnePoleLp::default(),
            l_locut: OnePoleHp::default(),
            l_apf2: AllpassFilter::default(),
            l_delay2: InterpDelay::new(512, 0),
            r_apf1: AllpassFilter::default(),
            r_delay1: InterpDelay::new(512, 0),
            r_hicut: OnePoleLp::default(),
            r_locut: OnePoleHp::default(),
            r_apf2: AllpassFilter::default(),
            r_delay2: InterpDelay::new(512, 0),
            l_dc: OnePoleHp::default(),
            r_dc: OnePoleHp::default(),
        };
        t.set_sample_rate(init_sr);
        t.l_dc.set_cutoff(20.0);
        t.r_dc.set_cutoff(20.0);
        for (l, f) in t.lfo.iter_mut().zip(LFO_FREQS) {
            l.set_frequency(f);
            l.set_rev_point(0.5);
        }
        t
    }

    fn tick_apf_modulation(&mut self) {
        let e = self.lfo_excursion;
        let v = self.lfo[0].process() * e + self.scaled[0];
        self.l_apf1.delay.set_delay_time(v);
        let v = self.lfo[1].process() * e + self.scaled[2];
        self.l_apf2.delay.set_delay_time(v);
        let v = self.lfo[2].process() * e + self.scaled[4];
        self.r_apf1.delay.set_delay_time(v);
        let v = self.lfo[3].process() * e + self.scaled[6];
        self.r_apf2.delay.set_delay_time(v);
    }

    fn process(&mut self, left_in: f64, right_in: f64) -> (f64, f64) {
        self.tick_apf_modulation();
        self.decay = if self.frozen { 1.0 } else { self.decay_param };
        let fade = self.fade;
        let decay = self.decay;

        self.left_sum += left_in;
        self.right_sum += right_in;

        self.l_apf1.input = self.left_sum;
        self.l_delay1.input = self.l_apf1.process();
        self.l_delay1.process();
        self.l_hicut.input = self.l_delay1.output;
        self.l_locut.input = self.l_hicut.process();
        self.l_apf2.input = (self.l_delay1.output * (1.0 - fade) + self.l_locut.process() * fade) * decay;
        self.l_delay2.input = self.l_apf2.process();
        self.l_delay2.process();

        self.r_apf1.input = self.right_sum;
        self.r_delay1.input = self.r_apf1.process();
        self.r_delay1.process();
        self.r_hicut.input = self.r_delay1.output;
        self.r_locut.input = self.r_hicut.process();
        self.r_apf2.input = (self.r_delay1.output * (1.0 - fade) + self.r_locut.process() * fade) * decay;
        self.r_delay2.input = self.r_apf2.process();
        self.r_delay2.process();

        self.right_sum = self.l_delay2.output * decay;
        self.left_sum = self.r_delay2.output * decay;

        let t = &self.taps;
        let mut l = self.l_apf1.output;
        l += self.l_delay1.tap(t[0]);
        l += self.l_delay1.tap(t[1]);
        l -= self.l_apf2.delay.tap(t[2]);
        l += self.l_delay2.tap(t[3]);
        l -= self.r_delay1.tap(t[4]);
        l -= self.r_apf2.delay.tap(t[5]);
        l -= self.r_delay2.tap(t[6]);
        self.l_dc.input = l;

        let mut r = self.r_apf1.output;
        r += self.r_delay1.tap(t[0]);
        r += self.r_delay1.tap(t[1]);
        r -= self.r_apf2.delay.tap(t[2]);
        r += self.r_delay2.tap(t[3]);
        r -= self.l_delay1.tap(t[4]);
        r -= self.l_apf2.delay.tap(t[5]);
        r -= self.l_delay2.tap(t[6]);
        self.r_dc.input = r;

        let out = (self.l_dc.process() * 0.5, self.r_dc.process() * 0.5);

        self.fade += self.fade_step * self.fade_dir;
        self.fade = if self.fade < 0.0 { 0.0 } else if self.fade > 1.0 { 1.0 } else { self.fade };
        out
    }

    fn freeze(&mut self, f: bool) {
        self.frozen = f;
        if f {
            self.fade_dir = -1.0;
            self.decay = 1.0;
        } else {
            self.fade_dir = 1.0;
            self.decay = self.decay_param;
        }
    }

    fn set_sample_rate(&mut self, sr: f64) {
        let mut s = sr;
        if s > self.max_sample_rate {
            s = self.max_sample_rate;
        }
        if s < 1.0 {
            s = 1.0;
        }
        self.sample_rate = s;
        self.sr_scale = s / DATTORRO_SR;
        self.fade_step = 1.0 / s;
        self.l_dc.set_sample_rate(s);
        self.r_dc.set_sample_rate(s);
        for (d, k) in self.taps.iter_mut().zip(OUTPUT_TAPS) {
            *d = (k as f64 * self.sr_scale) as i64;
        }
        let ts = self.time_scale;
        self.set_time_scale(ts);
        self.init_delays();
        self.clear();
    }

    fn init_delays(&mut self) {
        let max_tap = *self.taps.iter().max().unwrap() as f64;
        let (srs, mts, pad) = (self.sr_scale, self.max_time_scale, self.time_padding);
        let calc = |t: f64| (srs * (t * mts + max_tap + pad)) as i64;
        self.l_apf1 = AllpassFilter::new(calc(L_APF1), 0, 0.0);
        self.l_delay1 = InterpDelay::new(calc(L_DELAY1) as u64, 0);
        self.l_apf2 = AllpassFilter::new(calc(L_APF2), 0, 0.0);
        self.l_delay2 = InterpDelay::new(calc(L_DELAY2) as u64, 0);
        self.r_apf1 = AllpassFilter::new(calc(R_APF1), 0, 0.0);
        self.r_delay1 = InterpDelay::new(calc(R_DELAY1) as u64, 0);
        self.r_apf2 = AllpassFilter::new(calc(R_APF2), 0, 0.0);
        self.r_delay2 = InterpDelay::new(calc(R_DELAY2) as u64, 0);
    }

    fn set_time_scale(&mut self, ts: f64) {
        self.time_scale = if ts < MIN_TIME_SCALE { MIN_TIME_SCALE } else { ts };
        let f = self.time_scale * self.sr_scale;
        let base = [L_APF1, L_DELAY1, L_APF2, L_DELAY2, R_APF1, R_DELAY1, R_APF2, R_DELAY2];
        for (s, b) in self.scaled.iter_mut().zip(base) {
            *s = b * f;
        }
        self.l_delay1.set_delay_time(self.scaled[1]);
        self.l_delay2.set_delay_time(self.scaled[3]);
        self.r_delay1.set_delay_time(self.scaled[5]);
        self.r_delay2.set_delay_time(self.scaled[7]);
    }

    fn set_decay(&mut self, d: f64) {
        self.decay_param = if d > 1.0 { 1.0 } else if d < 0.0 { 0.0 } else { d };
    }

    fn set_mod_speed(&mut self, s: f64) {
        for (l, f) in self.lfo.iter_mut().zip(LFO_FREQS) {
            l.set_frequency(f * s);
        }
    }

    fn set_mod_depth(&mut self, d: f64) {
        self.lfo_excursion = d * LFO_MAX_EXCURSION * self.sr_scale;
    }

    fn set_mod_shape(&mut self, s: f64) {
        for l in self.lfo.iter_mut() {
            l.set_rev_point(s);
        }
    }

    fn set_high_cut(&mut self, f: f64) {
        self.l_hicut.set_cutoff(f);
        self.r_hicut.set_cutoff(f);
    }

    fn set_low_cut(&mut self, f: f64) {
        self.l_locut.set_cutoff(f);
        self.r_locut.set_cutoff(f);
    }

    fn set_diffusion(&mut self, d: f64) {
        let d1 = (d - 0.0) / (10.0 - 0.0) * (MAX_DIFFUSION - 0.0) + 0.0;
        self.l_apf1.set_gain(-d1);
        self.l_apf2.set_gain(d1);
        self.r_apf1.set_gain(-d1);
        self.r_apf2.set_gain(d1);
    }

    fn clear(&mut self) {
        self.l_apf1.clear();
        self.l_delay1.clear();
        self.l_hicut.clear();
        self.l_locut.clear();
        self.l_apf2.clear();
        self.l_delay2.clear();
        self.r_apf1.clear();
        self.r_delay1.clear();
        self.r_hicut.clear();
        self.r_locut.clear();
        self.r_apf2.clear();
        self.r_delay2.clear();
        self.l_dc.clear();
        self.r_dc.clear();
        self.left_sum = 0.0;
        self.right_sum = 0.0;
    }
}

// ---------------------------------------------------------------------------------------------
// Dattorro (input section + tank)

const IN_APF_TIMES: [i64; 4] = [141, 107, 379, 277];

#[inline]
fn pitch_to_freq(p: f64) -> f64 {
    440.0 * libm::pow(2.0, p - 5.0)
}

struct Dattorro {
    pre_delay_time: f64,
    sample_rate: f64,
    scale: f64,
    left_out: f64,
    right_out: f64,
    input_low_cut: f64,
    input_high_cut: f64,
    diffuse_input: f64,
    l_in_dc: OnePoleHp,
    r_in_dc: OnePoleHp,
    input_lpf: OnePoleLp,
    input_hpf: OnePoleHp,
    pre_delay: InterpDelay,
    in_apf: [AllpassFilter; 4],
    tank: Tank,
}

impl Dattorro {
    fn new(init_max_sr: f64, max_lfo_depth: f64, max_time_scale: f64) -> Self {
        let tank = Tank::new(init_max_sr, max_lfo_depth, max_time_scale);
        let scale = init_max_sr / DATTORRO_SR;
        let ap = |k: usize, g: f64| {
            let t = IN_APF_TIMES[k] as f64;
            AllpassFilter::new((8.0 * t * scale) as i64, (t * scale) as i64, g)
        };
        let mut d = Dattorro {
            pre_delay_time: 0.0,
            sample_rate: init_max_sr,
            scale,
            left_out: 0.0,
            right_out: 0.0,
            input_low_cut: 0.0,
            input_high_cut: 10000.0,
            diffuse_input: 0.0,
            l_in_dc: OnePoleHp::default(),
            r_in_dc: OnePoleHp::default(),
            input_lpf: OnePoleLp::new(22000.0),
            input_hpf: OnePoleHp::new(0.0),
            pre_delay: InterpDelay::new(192010, 0),
            in_apf: [ap(0, 0.75), ap(1, 0.75), ap(2, 0.625), ap(3, 0.625)],
            tank,
        };
        d.l_in_dc.set_cutoff(20.0);
        d.r_in_dc.set_cutoff(20.0);
        d
    }

    fn process(&mut self, l: f64, r: f64) {
        self.l_in_dc.input = l;
        self.r_in_dc.input = r;
        self.input_lpf.set_cutoff(self.input_high_cut);
        self.input_hpf.set_cutoff(self.input_low_cut);
        self.input_lpf.input = self.l_in_dc.process() + self.r_in_dc.process();
        self.input_hpf.input = self.input_lpf.process();
        self.input_hpf.process();
        self.pre_delay.input = self.input_hpf.output;
        self.pre_delay.process();
        self.in_apf[0].input = self.pre_delay.output;
        self.in_apf[1].input = self.in_apf[0].process();
        self.in_apf[2].input = self.in_apf[1].process();
        self.in_apf[3].input = self.in_apf[2].process();
        let feed = self.pre_delay.output * (1.0 - self.diffuse_input) + self.in_apf[3].process() * self.diffuse_input;
        let (lo, ro) = self.tank.process(feed, feed);
        self.left_out = lo;
        self.right_out = ro;
    }

    fn clear(&mut self) {
        self.l_in_dc.clear();
        self.r_in_dc.clear();
        self.input_lpf.clear();
        self.input_hpf.clear();
        self.pre_delay.clear();
        for a in self.in_apf.iter_mut() {
            a.clear();
        }
        self.tank.clear();
    }

    fn set_time_scale(&mut self, ts: f64) {
        self.tank.set_time_scale(if ts < MIN_TIME_SCALE { MIN_TIME_SCALE } else { ts });
    }

    fn set_pre_delay(&mut self, t: f64) {
        self.pre_delay_time = t;
        self.pre_delay.set_delay_time(t * self.sample_rate);
    }

    fn set_sample_rate(&mut self, sr: f64) {
        self.sample_rate = sr;
        self.tank.set_sample_rate(sr);
        self.scale = sr / DATTORRO_SR;
        let p = self.pre_delay_time;
        self.set_pre_delay(p);
        for (a, t) in self.in_apf.iter_mut().zip(IN_APF_TIMES) {
            a.delay.set_delay_time(t as f64 * self.scale);
        }
        self.l_in_dc.set_sample_rate(sr);
        self.r_in_dc.set_sample_rate(sr);
        self.input_lpf.set_sample_rate(sr);
        self.input_hpf.set_sample_rate(sr);
        self.clear();
    }
}

// ---------------------------------------------------------------------------------------------
// Module

mod id {
    pub const DRY: usize = 0;
    pub const WET: usize = 1;
    pub const PRE_DELAY: usize = 2;
    pub const INPUT_LOW_DAMP: usize = 3;
    pub const INPUT_HIGH_DAMP: usize = 4;
    pub const SIZE: usize = 5;
    pub const DIFFUSION: usize = 6;
    pub const DECAY: usize = 7;
    pub const REVERB_HIGH_DAMP: usize = 8;
    pub const REVERB_LOW_DAMP: usize = 9;
    pub const MOD_SPEED: usize = 10;
    pub const MOD_SHAPE: usize = 11;
    pub const MOD_DEPTH: usize = 12;
    pub const FREEZE: usize = 13;
    pub const CLEAR: usize = 14;
    pub const FREEZE_TOGGLE: usize = 15;
    pub const DRY_CV: usize = 17;
    pub const WET_CV: usize = 18;
    pub const INPUT_LOW_DAMP_CV: usize = 19;
    pub const INPUT_HIGH_DAMP_CV: usize = 20;
    pub const SIZE_CV: usize = 21;
    pub const DIFFUSION_CV: usize = 22;
    pub const DECAY_CV: usize = 23;
    pub const REVERB_HIGH_DAMP_CV: usize = 24;
    pub const REVERB_LOW_DAMP_CV: usize = 25;
    pub const MOD_SPEED_CV: usize = 26;
    pub const MOD_SHAPE_CV: usize = 27;
    pub const MOD_DEPTH_CV: usize = 28;
    pub const TUNED: usize = 29;
    pub const DIFFUSE_INPUT: usize = 30;

    pub const IN_L: usize = 0;
    pub const IN_R: usize = 1;
    pub const IN_DRY: usize = 2;
    pub const IN_WET: usize = 3;
    pub const IN_PRE_DELAY: usize = 4;
    pub const IN_INPUT_LOW_DAMP: usize = 5;
    pub const IN_INPUT_HIGH_DAMP: usize = 6;
    pub const IN_SIZE: usize = 7;
    pub const IN_DIFFUSION: usize = 8;
    pub const IN_DECAY: usize = 9;
    pub const IN_REVERB_HIGH_DAMP: usize = 10;
    pub const IN_REVERB_LOW_DAMP: usize = 11;
    pub const IN_MOD_SPEED: usize = 12;
    pub const IN_MOD_SHAPE: usize = 13;
    pub const IN_MOD_DEPTH: usize = 14;
    pub const IN_FREEZE: usize = 15;
    pub const IN_CLEAR: usize = 16;

    pub const LIGHT_FREEZE: usize = 0;
    pub const LIGHT_CLEAR: usize = 1;
    pub const LIGHT_FREEZE_TOGGLE: usize = 2;
    pub const LIGHT_TUNED: usize = 3;
    pub const LIGHT_DIFFUSE: usize = 4;
}
use id::*;

pub static SPEC: ModuleSpec = ModuleSpec {
    id: "europa.glacier.mesa",
    name: "Glacier Mesa",
    family: "Glacier",
    description: "Lush stereo plate reverb (Dattorro tank) with hold, clear, tuned size and modulated diffusion",
    tags: &["reverb", "effect", "stereo"],
    hp: 26,
    params: &[
        ParamSpec::knob("Dry level", 0.0, 1.0, 1.0).unit("%", 0.0, 100.0, 0.0),
        ParamSpec::knob("Wet level", 0.0, 1.0, 0.5).unit("%", 0.0, 100.0, 0.0),
        ParamSpec::knob("Pre-delay", 0.0, 0.5, 0.0).unit("ms", 0.0, 1000.0, 0.0),
        ParamSpec::knob("Input low cut", 0.0, 10.0, 10.0).unit("Hz", 2.0, 13.75, 0.0),
        ParamSpec::knob("Input high cut", 0.0, 10.0, 10.0).unit("Hz", 2.0, 13.75, 0.0),
        ParamSpec::knob("Size", 0.0, 1.0, 0.5).unit("%", 0.0, 100.0, 0.0),
        ParamSpec::knob("Diffusion", 0.0, 10.0, 10.0).unit("%", 0.0, 10.0, 0.0),
        ParamSpec::knob("Decay", 0.1, 0.9999, 0.54995).unit("%", 0.0, 111.123_458, -11.112_346),
        ParamSpec::knob("Reverb high cut", 0.0, 10.0, 10.0).unit("Hz", 2.0, 13.75, 0.0),
        ParamSpec::knob("Reverb low cut", 0.0, 10.0, 10.0).unit("Hz", 2.0, 13.75, 0.0),
        ParamSpec::knob("Modulation rate", 0.0, 1.0, 0.0).unit("%", 0.0, 100.0, 0.0),
        ParamSpec::knob("Modulation shape", 0.0, 1.0, 0.5).unit("%", 0.0, 200.0, -100.0),
        ParamSpec::knob("Modulation depth", 0.0, 16.0, 0.5).unit("%", 0.0, 6.25, 0.0),
        ParamSpec::knob("Hold", 0.0, 1.0, 0.0),
        ParamSpec::switch("Clear", 0.0, 1.0, 0.0, &["Off", "On"]),
        ParamSpec::switch("Hold toggle", 0.0, 1.0, 0.0, &["Off", "On"]),
        ParamSpec::knob("Clear toggle (unused)", 0.0, 1.0, 0.0),
        ParamSpec::knob("Dry CV depth", -1.0, 1.0, 0.0).unit("x", 0.0, 1.0, 0.0),
        ParamSpec::knob("Wet CV depth", -1.0, 1.0, 0.0).unit("x", 0.0, 1.0, 0.0),
        ParamSpec::knob("Input low cut CV", -1.0, 1.0, 0.0).unit("x", 0.0, 1.0, 0.0),
        ParamSpec::knob("Input high cut CV", -1.0, 1.0, 0.0).unit("x", 0.0, 1.0, 0.0),
        ParamSpec::knob("Size CV", -1.0, 1.0, 0.0).unit("x", 0.0, 1.0, 0.0),
        ParamSpec::knob("Diffusion CV", -1.0, 1.0, 0.0).unit("x", 0.0, 1.0, 0.0),
        ParamSpec::knob("Decay CV", -1.0, 1.0, 0.0).unit("x", 0.0, 1.0, 0.0),
        ParamSpec::knob("Reverb high cut CV", -1.0, 1.0, 0.0).unit("x", 0.0, 1.0, 0.0),
        ParamSpec::knob("Reverb low cut CV", -1.0, 1.0, 0.0).unit("x", 0.0, 1.0, 0.0),
        ParamSpec::knob("Mod speed CV", -1.0, 1.0, 0.0).unit("x", 0.0, 1.0, 0.0),
        ParamSpec::knob("Mod shape CV", -1.0, 1.0, 0.0).unit("x", 0.0, 1.0, 0.0),
        ParamSpec::knob("Mod depth CV", -1.0, 1.0, 0.0).unit("x", 0.0, 1.0, 0.0),
        ParamSpec::switch("Tuned mode", 0.0, 1.0, 0.0, &["Off", "On"]),
        ParamSpec::switch("Diffuse input", 0.0, 1.0, 1.0, &["Off", "On"]),
    ],
    inputs: &[
        "Left",
        "Right",
        "Dry level CV",
        "Wet level CV",
        "Pre delay CV",
        "Input low cut CV",
        "Input high cut CV",
        "Size CV",
        "Diffusion CV",
        "Decay CV",
        "Reverb high cut CV",
        "Reverb low cut CV",
        "Mod. speed CV",
        "Mod. shape CV",
        "Mod. depth CV",
        "Hold",
        "Clear",
    ],
    outputs: &["Left", "Right"],
    lights: 5,
    origin: origin("Plateau"),
};

const PRE_DELAY_NORM_SENS: f32 = 0.1;
const PRE_DELAY_LOW_SENS: f32 = 0.05;
const SIZE_MIN: f32 = 0.0025;
const SIZE_MAX: f32 = 4.0;
const DECAY_MAX: f32 = 0.9999;
const MOD_SHAPE_MIN: f32 = 0.001;
const MOD_SHAPE_MAX: f32 = 0.999;
const MINUS_20DB: f32 = 0.1;
const MINUS_18DB: f32 = 0.125_892_54;
const SAT_PRE: f32 = 0.111;
const SAT_DRIVE: f32 = 0.95;
const SAT_POST: f32 = 9.999;

pub struct Plateau {
    wet: f32,
    dry: f32,
    pre_delay: f32,
    size: f32,
    diffusion: f32,
    decay: f32,
    input_sensitivity: f32,
    input_damp_low: f32,
    input_damp_high: f32,
    reverb_damp_low: f32,
    reverb_damp_high: f32,
    mod_speed: f32,
    mod_shape: f32,
    mod_depth: f32,
    freeze_button_state: bool,
    freeze_toggle: bool,
    freeze: bool,
    frozen: bool,
    pre_delay_cv_sens_state: i64,
    input_sensitivity_state: i64,
    soft_drive_output: bool,
    clear: bool,
    cleared: bool,
    fade_out: bool,
    fade_in: bool,
    left_input: f32,
    right_input: f32,
    reverb: Dattorro,
    envelope: LinearEnvelope,
    panel_style: i64,
    tuned: i32,
    diffuse_input: i32,
}

impl Default for Plateau {
    fn default() -> Self {
        let mut p = Plateau {
            wet: 0.5,
            dry: 1.0,
            pre_delay: 0.0,
            size: 1.0,
            diffusion: 1.0,
            decay: 0.0,
            input_sensitivity: MINUS_18DB,
            input_damp_low: 0.0,
            input_damp_high: 10.0,
            reverb_damp_low: 0.0,
            reverb_damp_high: 10.0,
            mod_speed: 0.1,
            mod_shape: 0.5,
            mod_depth: 0.0,
            freeze_button_state: false,
            freeze_toggle: false,
            freeze: false,
            frozen: false,
            pre_delay_cv_sens_state: 0,
            input_sensitivity_state: 0,
            soft_drive_output: false,
            clear: false,
            cleared: true,
            fade_out: false,
            fade_in: false,
            left_input: 0.0,
            right_input: 0.0,
            reverb: Dattorro::new(192000.0, 16.0, SIZE_MAX as f64),
            envelope: LinearEnvelope::default(),
            panel_style: 0,
            tuned: 0,
            diffuse_input: 1,
        };
        p.on_sample_rate_change(44100.0);
        p.envelope.set_time(0.004);
        p.envelope.value = 1.0;
        p
    }
}

impl Plateau {
    /// Hold state (for the panel).
    pub fn is_frozen(&self) -> bool {
        self.freeze
    }

    fn get_parameters(&mut self, io: &ModuleIo) {
        let p = |i: usize| io.params[i];
        let v = |i: usize| io.inputs[i].voltage(0);
        self.freeze_toggle = p(FREEZE_TOGGLE) > 0.0;
        self.tuned = if p(TUNED) > 0.5 { 1 } else { 0 };
        self.diffuse_input = p(DIFFUSE_INPUT) as i32;

        // Hold
        if (p(FREEZE) > 0.5 || v(IN_FREEZE) > 0.5) && !self.freeze_button_state {
            self.freeze = if self.freeze_toggle { !self.freeze } else { true };
            self.freeze_button_state = true;
        } else if p(FREEZE) <= 0.5 && v(IN_FREEZE) <= 0.5 && self.freeze_button_state {
            self.freeze = if self.freeze_toggle { self.freeze } else { false };
            self.freeze_button_state = false;
        }
        if self.freeze && !self.frozen {
            self.frozen = true;
            self.reverb.tank.freeze(true);
        } else if !self.freeze && self.frozen {
            self.frozen = false;
            self.reverb.tank.freeze(false);
        }

        // Clear
        if (p(CLEAR) > 0.5 || v(IN_CLEAR) > 0.5) && !self.clear && self.cleared {
            self.cleared = false;
            self.clear = true;
        } else if (p(CLEAR) <= 0.5 && v(IN_CLEAR) <= 0.5) && self.cleared {
            self.clear = false;
        }
        if self.clear {
            if !self.cleared && !self.fade_out && !self.fade_in {
                self.fade_out = true;
                self.envelope.set_start_end(1.0, 0.0);
                self.envelope.trigger();
            }
            if self.fade_out && self.envelope.just_finished {
                self.reverb.clear();
                self.fade_out = false;
                self.fade_in = true;
                self.envelope.set_start_end(0.0, 1.0);
                self.envelope.trigger();
            }
            if self.fade_in && self.envelope.just_finished {
                self.fade_in = false;
                self.cleared = true;
                self.envelope.value = 1.0;
            }
        }
        self.envelope.process();

        // CV
        let sens = if self.pre_delay_cv_sens_state == 1 { PRE_DELAY_LOW_SENS } else { PRE_DELAY_NORM_SENS };
        self.pre_delay = p(PRE_DELAY);
        self.pre_delay += 0.5 * (powf_std(2.0, v(IN_PRE_DELAY) * sens) - 1.0);

        self.size = v(IN_SIZE) * p(SIZE_CV) * 0.1;
        self.size += p(SIZE);
        if self.tuned != 0 {
            self.size = SIZE_MIN * powf_std(2.0, self.size * 5.0);
            self.size = clamp(self.size, SIZE_MIN, 2.5);
        } else {
            self.size *= self.size;
            self.size = rescale(self.size, 0.0, 1.0, 0.01, SIZE_MAX);
            self.size = clamp(self.size, 0.01, SIZE_MAX);
        }

        self.diffusion = v(IN_DIFFUSION) * p(DIFFUSION_CV);
        self.diffusion += p(DIFFUSION);
        self.diffusion = clamp(self.diffusion, 0.0, 10.0);

        self.decay = rescale(v(IN_DECAY) * p(DECAY_CV), 0.0, 10.0, 0.1, 0.999);
        self.decay += p(DECAY);
        self.decay = clamp(self.decay, 0.1, DECAY_MAX);
        self.decay = 1.0 - self.decay;
        self.decay = 1.0 - self.decay * self.decay;

        self.input_damp_low = v(IN_INPUT_LOW_DAMP) * p(INPUT_LOW_DAMP_CV);
        self.input_damp_low += p(INPUT_LOW_DAMP) + 5.0;
        self.input_damp_low = 10.0 - clamp(self.input_damp_low, 0.0, 10.0);

        self.input_damp_high = v(IN_INPUT_HIGH_DAMP) * p(INPUT_HIGH_DAMP_CV);
        self.input_damp_high += p(INPUT_HIGH_DAMP) + 5.0;
        self.input_damp_high = clamp(self.input_damp_high, 0.0, 10.0);

        self.reverb_damp_low = v(IN_REVERB_LOW_DAMP) * p(REVERB_LOW_DAMP_CV);
        self.reverb_damp_low += p(REVERB_LOW_DAMP) + 5.0;
        self.reverb_damp_low = 10.0 - clamp(self.reverb_damp_low, 0.0, 10.0);

        self.reverb_damp_high = v(IN_REVERB_HIGH_DAMP) * p(REVERB_HIGH_DAMP_CV);
        self.reverb_damp_high += p(REVERB_HIGH_DAMP) + 5.0;
        self.reverb_damp_high = clamp(self.reverb_damp_high, 0.0, 10.0);

        self.mod_speed = v(IN_MOD_SPEED) * p(MOD_SPEED_CV) * 0.1;
        self.mod_speed += p(MOD_SPEED);
        self.mod_speed = clamp(self.mod_speed, 0.0, 1.0);
        self.mod_speed *= self.mod_speed;
        self.mod_speed = self.mod_speed * 99.0 + 1.0;

        self.mod_shape = v(IN_MOD_SHAPE) * p(MOD_SHAPE_CV) * 0.1;
        self.mod_shape += p(MOD_SHAPE);
        self.mod_shape = rescale(self.mod_shape, 0.0, 1.0, MOD_SHAPE_MIN, MOD_SHAPE_MAX);
        self.mod_shape = clamp(self.mod_shape, MOD_SHAPE_MIN, MOD_SHAPE_MAX);

        self.mod_depth = v(IN_MOD_DEPTH) * p(MOD_DEPTH_CV);
        self.mod_depth = rescale(self.mod_depth, 0.0, 10.0, 0.0, 16.0);
        self.mod_depth += p(MOD_DEPTH);
        self.mod_depth = clamp(self.mod_depth, 0.0, 16.0);

        self.left_input = io.inputs[IN_L].voltage_sum();
        self.right_input = io.inputs[IN_R].voltage_sum();
        let (lc, rc) = (io.inputs[IN_L].is_connected(), io.inputs[IN_R].is_connected());
        if !lc && rc {
            self.left_input = self.right_input;
        } else if lc && !rc {
            self.right_input = self.left_input;
        }

        self.input_sensitivity = if self.input_sensitivity_state != 0 { MINUS_18DB } else { 1.0 };

        self.dry = v(IN_DRY) * p(DRY_CV);
        self.dry += p(DRY);
        self.dry = clamp(self.dry, 0.0, 1.0);

        self.wet = v(IN_WET) * p(WET_CV);
        self.wet += p(WET);
        self.wet = clamp(self.wet, 0.0, 1.0) * 10.0;
    }
}

impl RackModule for Plateau {
    fn spec(&self) -> &'static ModuleSpec {
        &SPEC
    }

    fn process(&mut self, io: &mut ModuleIo, _args: &ProcessArgs) {
        self.get_parameters(io);
        io.lights[LIGHT_FREEZE_TOGGLE] = if self.freeze_toggle { 1.0 } else { 0.0 };
        io.lights[LIGHT_FREEZE] = if self.freeze { 1.0 } else { 0.0 };
        io.lights[LIGHT_TUNED] = if self.tuned != 0 { 1.0 } else { 0.0 };
        io.lights[LIGHT_DIFFUSE] = if self.diffuse_input as f32 > 0.5 { 1.0 } else { 0.0 };
        io.lights[LIGHT_CLEAR] = if self.clear { 1.0 } else { 0.0 };

        let li = clamp(self.left_input, -10.0, 10.0);
        let ri = clamp(self.right_input, -10.0, 10.0);

        let r = &mut self.reverb;
        r.set_time_scale(self.size as f64);
        r.set_pre_delay(clamp(self.pre_delay, 0.0, 1.0) as f64);
        r.input_low_cut = pitch_to_freq(self.input_damp_low as f64);
        r.input_high_cut = pitch_to_freq(self.input_damp_high as f64);
        r.diffuse_input = if self.diffuse_input as f32 > 0.5 { 1.0 } else { 0.0 };
        r.tank.set_decay(self.decay as f64);
        r.tank.set_diffusion(self.diffusion as f64);
        r.tank.set_low_cut(pitch_to_freq(self.reverb_damp_low as f64));
        r.tank.set_high_cut(pitch_to_freq(self.reverb_damp_high as f64));
        r.tank.set_mod_speed(self.mod_speed as f64);
        r.tank.set_mod_depth(self.mod_depth as f64);
        r.tank.set_mod_shape(self.mod_shape as f64);

        let env = self.envelope.value;
        r.process((li * MINUS_20DB * self.input_sensitivity * env) as f64, (ri * MINUS_20DB * self.input_sensitivity * env) as f64);

        let mut lo = ((li * self.dry) as f64 + r.left_out * self.wet as f64 * env as f64) as f32;
        let mut ro = ((ri * self.dry) as f64 + r.right_out * self.wet as f64 * env as f64) as f32;

        if self.soft_drive_output {
            lo = tanh_drive(lo * SAT_PRE, SAT_DRIVE) * SAT_POST;
            ro = tanh_drive(ro * SAT_PRE, SAT_DRIVE) * SAT_POST;
            io.outputs[0].set_voltage(lo, 0);
            io.outputs[1].set_voltage(ro, 0);
        } else {
            io.outputs[0].set_voltage(clamp(lo, -10.0, 10.0), 0);
            io.outputs[1].set_voltage(clamp(ro, -10.0, 10.0), 0);
        }
    }

    fn on_sample_rate_change(&mut self, sample_rate: f32) {
        self.reverb.set_sample_rate(sample_rate as f64);
        self.envelope.set_sample_rate(sample_rate);
    }

    fn on_reset(&mut self, io: &mut ModuleIo) {
        io.params[FREEZE_TOGGLE] = 0.0;
        io.params[TUNED] = 0.0;
        io.params[DIFFUSE_INPUT] = 1.0;
    }

    #[cfg(feature = "std")]
    fn data_from_json(&mut self, _io: &mut ModuleIo, j: &serde_json::Value) {
        let b = |k: &str| j.get(k).and_then(|v| v.as_bool()).unwrap_or(false);
        let i = |k: &str| j.get(k).and_then(|v| v.as_i64()).unwrap_or(0);
        self.freeze = b("frozen");
        self.freeze_toggle = b("freezeToggle");
        self.panel_style = i("panelStyle");
        self.tuned = i("tuned") as i32;
        self.diffuse_input = i("diffuseInput") as i32;
        self.pre_delay_cv_sens_state = i("preDelayCVSens");
        self.input_sensitivity_state = i("inputSensitivity");
        self.soft_drive_output = i("outputSaturation") != 0;
    }

    #[cfg(feature = "std")]
    fn data_to_json(&self) -> Option<serde_json::Value> {
        Some(serde_json::json!({
            "frozen": self.freeze,
            "freezeToggle": self.freeze_toggle,
            "panelStyle": self.panel_style,
            "tuned": self.tuned,
            "diffuseInput": self.diffuse_input,
            "preDelayCVSens": self.pre_delay_cv_sens_state,
            "inputSensitivity": self.input_sensitivity_state,
            "outputSaturation": self.soft_drive_output as i64,
        }))
    }

    fn bypass_routes(&self) -> &'static [(usize, usize)] {
        &[(0, 0), (1, 1)]
    }
}

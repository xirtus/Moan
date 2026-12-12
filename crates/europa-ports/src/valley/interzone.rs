// SPDX-License-Identifier: GPL-3.0-or-later
//! Glacier Drift: port of Valley `Interzone` (Copyright (C) 2019 Dale Johnson, Valley Audio,
//! GPL-3.0-or-later): a polyphonic single-oscillator synth voice. Saw/pulse/sub VCO with
//! glide and PWM, white/pink noise, external input mixer, OTA ladder filter (2/4 pole) with
//! high-pass, looping ADSR, VCA, and a 7-wave LFO with sync and S+H.
//!
//! Upstream processes voices in SSE groups of four; lanes are processed as scalars here,
//! which rounds identically. Noise generators use `minstd_rand` seeded with 1 (upstream
//! seeds from `std::random_device`), so renders are reproducible.

use super::origin;
use super::ota::OtaFilter;
use crate::dsp::simdmath::pow_scalar_base;
use crate::dsp::{exp2_taylor5, ClockDivider, FREQ_C4};
use crate::rack::{ModuleIo, ModuleSpec, ParamSpec, ProcessArgs, RackModule};

type F4 = [f32; 4];

const TWO_PI: f64 = 2.0 * core::f64::consts::PI;

#[inline]
fn expf(x: f32) -> f32 {
    libm::exp(x as f64) as f32
}

#[inline]
fn powf(a: f32, b: f32) -> f32 {
    libm::pow(a as f64, b as f64) as f32
}

/// `valley::_mm_exp_ps`: 8th-order Taylor series.
#[inline]
pub(super) fn valley_exp(x: f32) -> f32 {
    let x2 = x * x;
    let x3 = x2 * x;
    let x4 = x2 * x2;
    let x5 = x2 * x3;
    let x6 = x2 * x4;
    let x7 = x2 * x5;
    let x8 = x2 * x6;
    let mut out = 1.0 + x;
    out += x2 * 0.5f64 as f32;
    out += x3 * 0.1666666667f64 as f32;
    out += x4 * 0.04166666667f64 as f32;
    out += x5 * 0.008333333333f64 as f32;
    out += x6 * 0.001388888889f64 as f32;
    out += x7 * 0.0001984126984f64 as f32;
    out + x8 * 0.0000248015873f64 as f32
}

/// `_mm_polyblep_ps`.
#[inline]
pub(super) fn polyblep(t: f32, dt: f32) -> f32 {
    let low = t < dt;
    let high = t > 1.0 - dt;
    let mut tt = t - if high { 1.0 } else { 0.0 };
    tt /= dt;
    let sq = tt * tt;
    let t2 = tt + tt;
    let y = if low { (t2 - sq) - 1.0 } else { 0.0 };
    if high {
        (t2 + sq) + 1.0
    } else {
        y
    }
}

#[inline]
pub(super) fn clampv(x: f32, lo: f32, hi: f32) -> f32 {
    // _mm_min_ps(_mm_max_ps(a, min), max)
    let m = if x > lo { x } else { lo };
    if m < hi {
        m
    } else {
        hi
    }
}

// ---------------------------------------------------------------------------------------------
// One-pole filters

#[derive(Clone, Copy)]
pub(super) struct VecOnePole {
    sample_rate: f32,
    inv_sr: f32,
    cutoff: f32,
    max_cutoff: f32,
    a: F4,
    b: F4,
    z: F4,
}

impl VecOnePole {
    pub(super) fn new() -> Self {
        let mut f = VecOnePole { sample_rate: 0.0, inv_sr: 0.0, cutoff: 0.0, max_cutoff: 0.0, a: [0.0; 4], b: [0.0; 4], z: [0.0; 4] };
        f.set_sample_rate(44100.0);
        f.set_cutoff_freq(f.sample_rate / 2.0);
        f
    }

    pub(super) fn set_sample_rate(&mut self, sr: f32) {
        self.sample_rate = sr;
        self.inv_sr = 1.0 / sr;
        self.max_cutoff = sr / 2.0 - 2.0;
        self.set_cutoff_freq(self.cutoff);
    }

    pub(super) fn set_cutoff_freq(&mut self, f: f32) {
        self.cutoff = if f > self.max_cutoff { self.max_cutoff } else { f };
        let b = expf((-TWO_PI * self.cutoff as f64 * self.inv_sr as f64) as f32);
        self.b = [b; 4];
        self.a = [1.0 - b; 4];
    }

    pub(super) fn set_cutoff_freq_vec(&mut self, f: &F4) {
        let k = (-TWO_PI * self.inv_sr as f64) as f32;
        for l in 0..4 {
            let fc = clampv(f[l], 1.0, self.max_cutoff) * k;
            self.b[l] = valley_exp(fc);
            self.a[l] = 1.0 - self.b[l];
        }
    }

    #[inline]
    pub(super) fn lp(&mut self, x: &F4) -> F4 {
        for l in 0..4 {
            self.z[l] = self.a[l] * x[l] + self.z[l] * self.b[l];
        }
        self.z
    }

    #[inline]
    pub(super) fn hp(&mut self, x: &F4) -> F4 {
        let mut o = [0.0; 4];
        for l in 0..4 {
            self.z[l] = self.a[l] * x[l] + self.z[l] * self.b[l];
            o[l] = x[l] - self.z[l];
        }
        o
    }
}

/// Double-precision `OnePoleLPFilter` (LFO slew). Keeps upstream's early return when the
/// cutoff is unchanged, including after a sample-rate change.
struct OnePoleLpD {
    input: f64,
    output: f64,
    inv_sr: f64,
    cutoff: f64,
    a: f64,
    b: f64,
    z: f64,
}

impl OnePoleLpD {
    fn new() -> Self {
        let mut f = OnePoleLpD { input: 0.0, output: 0.0, inv_sr: 1.0 / 44100.0, cutoff: 0.0, a: 0.0, b: 0.0, z: 0.0 };
        f.set_sample_rate(44100.0);
        f.set_cutoff_freq(22049.0);
        f
    }
    fn set_sample_rate(&mut self, sr: f64) {
        self.inv_sr = 1.0 / sr;
        let c = self.cutoff;
        self.set_cutoff_freq(c);
    }
    fn set_cutoff_freq(&mut self, c: f64) {
        if c == self.cutoff {
            return;
        }
        self.cutoff = c;
        self.b = expf((-TWO_PI * c * self.inv_sr) as f32) as f64;
        self.a = 1.0 - self.b;
    }
    fn process(&mut self) {
        self.z = self.a * self.input + self.z * self.b;
        self.output = self.z;
    }
}

// ---------------------------------------------------------------------------------------------
// Noise

/// libstdc++ `minstd_rand` + `uniform_real_distribution<float>(-1, 1)`.
#[derive(Clone, Copy)]
struct WhiteNoise {
    state: u32,
    value: f32,
}

impl WhiteNoise {
    fn new() -> Self {
        WhiteNoise { state: 1, value: 0.0 }
    }
    fn process(&mut self) -> f32 {
        self.state = ((self.state as u64 * 48271) % 2147483647) as u32;
        let sum = (self.state - 1) as f32;
        let mut r = sum / 2147483648.0f32;
        if r >= 1.0 {
            r = f32::from_bits(0x3f7f_ffff);
        }
        self.value = r * 2.0 + -1.0;
        self.value
    }
}

struct PinkNoise {
    white_gen: WhiteNoise,
    b: [f64; 7],
    a: [f64; 5],
    white: f64,
    pink: f64,
}

const PINK_ALPHA: [f64; 5] = [8.00135734209627, 46.88548507044182, 217.61558695916962, 939.80665948455472, 3276.10128392439381];

impl PinkNoise {
    fn new() -> Self {
        let mut p = PinkNoise { white_gen: WhiteNoise::new(), b: [0.0; 7], a: [0.0; 5], white: 0.0, pink: 0.0 };
        p.set_sample_rate(44100.0);
        p
    }
    fn set_sample_rate(&mut self, sr: f64) {
        self.b = [0.0; 7];
        self.white = 0.0;
        self.pink = 0.0;
        for i in 0..5 {
            let alpha = core::f64::consts::PI * 2.0 * PINK_ALPHA[i];
            self.a[i] = libm::sin(alpha / sr);
        }
    }
    fn process(&mut self) {
        let w = self.white_gen.process() as f64;
        self.white = w;
        let b = &mut self.b;
        let a = &self.a;
        b[0] = b[0] + (a[0] * ((w * 48.69991228070175) - b[0]));
        b[1] = b[1] + (a[1] * ((w * 11.23890718562874) - b[1]));
        b[2] = b[2] + (a[2] * ((w * 4.96296774193548) - b[2]));
        b[3] = b[3] + (a[3] * ((w * 2.32573483146067) - b[3]));
        b[4] = b[4] + (a[4] * ((w * 1.18433822222222) - b[4]));
        b[5] = -0.7616 * b[5] - w * 0.0168980;
        self.pink = b[0] + b[1] + b[2] + b[3] + b[4] + b[5] + b[6] + w * 0.5362;
        b[6] = w * 0.115926;
        self.pink *= 0.15;
    }
}

// ---------------------------------------------------------------------------------------------
// LFO

const LFO_SINE: usize = 0;
const LFO_TRI: usize = 1;
const LFO_SAW_UP: usize = 2;
const LFO_SAW_DOWN: usize = 3;
const LFO_SQUARE: usize = 4;
const LFO_SH: usize = 5;
const LFO_NOISE: usize = 6;

struct DLfo {
    out: [f32; 7],
    freq: f32,
    inv_sr: f32,
    step: f32,
    step_size: f32,
    sync_high: bool,
    trigger_high: bool,
    sh_triggered: bool,
    noise: WhiteNoise,
}

impl DLfo {
    fn new() -> Self {
        let mut l = DLfo {
            out: [0.0; 7],
            freq: 0.75,
            inv_sr: 1.0 / 44100.0,
            step: 0.0,
            step_size: 0.0,
            sync_high: false,
            trigger_high: false,
            sh_triggered: false,
            noise: WhiteNoise::new(),
        };
        l.set_sample_rate(44100.0);
        l.set_frequency(0.75);
        l.out[LFO_SH] = l.noise.value;
        l
    }
    fn set_frequency(&mut self, f: f32) {
        self.freq = f;
        self.step_size = self.freq * self.inv_sr;
    }
    fn set_sample_rate(&mut self, sr: f32) {
        self.inv_sr = 1.0 / sr;
        self.step_size = self.freq * self.inv_sr;
    }
    fn sync(&mut self, s: f32) {
        if s > 0.1 && !self.sync_high {
            self.sync_high = true;
            self.step = 0.0;
        }
        if s <= 0.1 && self.sync_high {
            self.sync_high = false;
        }
    }
    fn trigger(&mut self, s: f32) {
        if s > 0.1 && !self.trigger_high {
            self.trigger_high = true;
            self.out[LFO_SH] = self.noise.value;
        }
        if s <= 0.1 && self.trigger_high {
            self.trigger_high = false;
        }
    }
    fn process(&mut self) {
        const A: f32 = 1.27323954f64 as f32;
        const B: f32 = 0.405284735f64 as f32;
        let o = &mut self.out;
        o[LFO_TRI] = if self.step < 0.5 { self.step } else { 1.0 - self.step };
        o[LFO_TRI] = -(o[LFO_TRI] * 4.0 - 1.0);
        let x = ((o[LFO_TRI] * 0.5) as f64 * core::f64::consts::PI) as f32;
        let xx = x * x;
        o[LFO_SINE] = if x < 0.0 { A * x + B * xx } else { A * x - B * xx };
        o[LFO_SAW_UP] = self.step - 0.25;
        if o[LFO_SAW_UP] < 0.0 {
            o[LFO_SAW_UP] += 1.0;
        }
        o[LFO_SAW_UP] = o[LFO_SAW_UP] * 2.0 - 1.0;
        o[LFO_SAW_DOWN] = 1.0 - o[LFO_SAW_UP] - 1.0;
        o[LFO_SQUARE] = if o[LFO_SAW_UP] > 0.0 { 1.0 } else { -1.0 };
        o[LFO_NOISE] = self.noise.process();
        if o[LFO_SQUARE] > 0.5 && !self.sh_triggered {
            self.sh_triggered = true;
            o[LFO_SH] = self.noise.value;
        } else if o[LFO_SQUARE] < 0.5 {
            self.sh_triggered = false;
        }
        self.step += self.step_size;
        self.step -= if self.step > 1.0 { 1.0 } else { 0.0 };
    }
}

// ---------------------------------------------------------------------------------------------
// Looping ADSR

#[derive(Clone, Copy)]
struct LoopingAdsr {
    sustain: F4,
    env: F4,
    sample_time: f32,
    looping: bool,
    lambda_base: f32,
    min_time_scaled: f32,
    attacking: [bool; 4],
    sustaining: [bool; 4],
    attack_lambda: F4,
    decay_lambda: F4,
    release_lambda: F4,
    gated: [bool; 4],
    triggered: [bool; 4],
    latched: [bool; 4],
}

const ADSR_MIN_TIME: f32 = 1e-3;
const ADSR_MAX_TIME: f32 = 10.0;

impl LoopingAdsr {
    fn new() -> Self {
        LoopingAdsr {
            sustain: [0.0; 4],
            env: [0.0; 4],
            sample_time: 1.0 / 44100.0,
            looping: false,
            lambda_base: ADSR_MAX_TIME / ADSR_MIN_TIME,
            min_time_scaled: ADSR_MAX_TIME,
            attacking: [false; 4],
            sustaining: [false; 4],
            attack_lambda: [0.0; 4],
            decay_lambda: [0.0; 4],
            release_lambda: [0.0; 4],
            gated: [false; 4],
            triggered: [false; 4],
            latched: [false; 4],
        }
    }

    fn set_time_scale(&mut self, ts: f32) {
        let ts = ts.clamp(0.0, 10.0);
        self.min_time_scaled = ADSR_MIN_TIME * ts;
        let max = ADSR_MAX_TIME * ts;
        self.lambda_base = max / self.min_time_scaled;
    }

    fn set_adsr(&mut self, a: f32, d: f32, s: f32, r: f32) {
        let c = |x: f32| clampv(x, 0.0, 1.0);
        let (a, d, s, r) = (c(a), c(d), c(s), c(r));
        self.sustain = [s; 4];
        let al = pow_scalar_base(self.lambda_base, -a) / self.min_time_scaled;
        let dl = pow_scalar_base(self.lambda_base, -d) / self.min_time_scaled;
        let rl = pow_scalar_base(self.lambda_base, -r) / self.min_time_scaled;
        self.attack_lambda = [al; 4];
        self.decay_lambda = [dl; 4];
        self.release_lambda = [rl; 4];
    }

    fn process(&mut self, gate: &F4, trigger: &F4) {
        const EPS: f32 = 0.01;
        for l in 0..4 {
            let prev_gated = self.gated[l];
            self.gated[l] = gate[l] >= 1.0;
            if self.looping {
                if prev_gated || self.latched[l] {
                    self.gated[l] = true;
                }
                if self.sustaining[l] {
                    self.attacking[l] = true;
                }
            }
            let prev_trig = self.triggered[l];
            self.triggered[l] = trigger[l] >= 1.0;
            if !prev_trig && self.triggered[l] {
                self.latched[l] = true;
            }
            if self.gated[l] {
                self.latched[l] = false;
            }
            if self.triggered[l] {
                self.attacking[l] = true;
            }
            let target = if self.gated[l] {
                if self.attacking[l] {
                    1.2
                } else {
                    self.sustain[l]
                }
            } else if self.latched[l] {
                1.2
            } else {
                0.0
            };
            let lambda = if self.gated[l] || self.latched[l] {
                if self.attacking[l] {
                    self.attack_lambda[l]
                } else {
                    self.decay_lambda[l]
                }
            } else {
                self.release_lambda[l]
            };
            self.env[l] += (target - self.env[l]) * lambda * self.sample_time;
            if self.env[l] >= 1.0 {
                self.attacking[l] = false;
                self.latched[l] = false;
            }
            if !self.gated[l] {
                self.attacking[l] = true;
            }
            self.sustaining[l] = self.sustain[l] <= self.env[l] && self.env[l] < self.sustain[l] + EPS;
        }
    }
}

// ---------------------------------------------------------------------------------------------
// Oscillator

#[derive(Clone, Copy)]
struct DirectOsc {
    a: F4,
    phasor: F4,
    prev_phasor: F4,
    phase_shift: F4,
    frequency: F4,
    inv_sr: f32,
    step: F4,
    sub_step: F4,
    pwm: F4,
    saw: F4,
    pulse: F4,
    sub_saw: F4,
    sub_pulse: F4,
    hpf: [VecOnePole; 4],
    offset: F4,
    sub_limit: f32,
    sub_scale: f32,
    sub_offset_degree: f32,
    sub_width: F4,
    sub_width_offset: F4,
}

impl DirectOsc {
    fn new() -> Self {
        let mut hp = VecOnePole::new();
        hp.set_cutoff_freq(20.0);
        let mut o = DirectOsc {
            a: [0.0; 4],
            phasor: [0.0; 4],
            prev_phasor: [0.0; 4],
            phase_shift: [0.0; 4],
            frequency: [440.0; 4],
            inv_sr: 0.0,
            step: [0.0; 4],
            sub_step: [0.0; 4],
            pwm: [0.0; 4],
            saw: [0.0; 4],
            pulse: [0.0; 4],
            sub_saw: [0.0; 4],
            sub_pulse: [0.0; 4],
            hpf: [hp; 4],
            offset: [0.0; 4],
            sub_limit: 1.0,
            sub_scale: 1.0,
            sub_offset_degree: 0.0,
            sub_width: [0.5; 4],
            sub_width_offset: [0.0; 4],
        };
        o.set_sample_rate(44100.0);
        o.set_sub_octave(0);
        o
    }

    fn set_frequency(&mut self, f: &F4) {
        self.frequency = *f;
        for l in 0..4 {
            self.step[l] = self.frequency[l] * self.inv_sr;
            self.sub_step[l] = self.step[l].abs() * self.sub_scale;
        }
    }

    fn set_sample_rate(&mut self, sr: f32) {
        self.inv_sr = 1.0 / sr;
        let f = self.frequency;
        self.set_frequency(&f);
        for h in self.hpf.iter_mut() {
            h.set_sample_rate(sr);
        }
    }

    fn set_sub_width(&mut self, w: f32) {
        self.sub_width = [w; 4];
        self.sub_width_offset = [(w - 0.5) * 2.0; 4];
    }

    fn set_sub_octave(&mut self, octave: i32) {
        let (s, lim, deg) = match octave {
            0 => (0.25, 4.0, 0.25),
            1 => (0.5, 2.0, 0.5),
            2 => (0.75, 4.0, 0.75),
            3 => (1.0, 1.0, 0.0),
            4 => (1.5, 2.0, 0.5),
            5 => (2.0, 1.0, 0.0),
            6 => (4.0, 1.0, 0.0),
            _ => (1.0, 1.0, 0.0),
        };
        self.sub_scale = s;
        self.sub_limit = lim;
        self.sub_offset_degree = deg;
        for l in 0..4 {
            self.sub_step[l] = self.step[l] * self.sub_scale;
        }
    }

    fn process(&mut self) {
        let one = |c: bool| if c { 1.0f32 } else { 0.0 };
        for l in 0..4 {
            let mut a = self.a[l];
            a = a - one(a >= 1.0);
            a = a + one(a < 0.0);
            let mut ph = a + self.phase_shift[l];
            ph = ph - one(ph >= 1.0);
            ph = ph + one(ph < 0.0);
            self.phasor[l] = ph;
            let fly_back = (self.prev_phasor[l] - ph) >= 0.5;
            let fly_fwd = (ph - self.prev_phasor[l]) > 0.5;
            let adt = self.step[l].abs();

            let mut saw = ph * 2.0 - 1.0;
            saw = saw - polyblep(ph, adt);

            let pwm = self.pwm[l];
            let mut rev = ph + pwm;
            rev = rev - one(rev >= 1.0);
            rev = 1.0 - rev;
            let mut pulse = rev * 2.0 - 1.0;
            pulse = saw + (pulse - polyblep(rev, adt));
            pulse = pulse + (pwm - 0.5) * 2.0;

            let lim = self.sub_limit;
            let mut off = self.offset[l];
            off = off + one(fly_back);
            off = off - one(fly_fwd);
            off = off - if off == lim { lim } else { 0.0 };
            off = off + if off < 0.0 { lim } else { 0.0 };
            self.offset[l] = off;

            let mut sp = ph * self.sub_scale + off * self.sub_offset_degree;
            sp = sp - (sp as i32) as f32;
            let mut sub_saw = sp * 2.0 - 1.0;
            sub_saw = sub_saw - polyblep(sp, self.sub_step[l]);

            sp = sp + self.sub_width[l];
            sp = sp - (sp as i32) as f32;
            sp = 1.0 - sp;
            let mut sub_pulse = sp * 2.0 - 1.0;
            sub_pulse = sub_pulse - polyblep(sp, self.sub_step[l]);
            sub_pulse = sub_pulse + sub_saw;
            sub_pulse = sub_pulse + self.sub_width_offset[l];

            self.prev_phasor[l] = ph;
            self.a[l] = a + self.step[l];
            self.saw[l] = saw;
            self.pulse[l] = pulse;
            self.sub_saw[l] = sub_saw;
            self.sub_pulse[l] = sub_pulse;
        }
        let [h0, h1, h2, h3] = &mut self.hpf;
        self.saw = h0.hp(&self.saw);
        self.pulse = h1.hp(&self.pulse);
        self.sub_saw = h2.hp(&self.sub_saw);
        self.sub_pulse = h3.hp(&self.sub_pulse);
    }
}

// ---------------------------------------------------------------------------------------------
// Module

mod p {
    pub const OCTAVE: usize = 0;
    pub const COARSE: usize = 1;
    pub const FINE: usize = 2;
    pub const PITCH_MOD: usize = 3;
    pub const PITCH_MOD_ENV_POL: usize = 4;
    pub const PITCH_MOD_SOURCE: usize = 5;
    pub const PW: usize = 6;
    pub const PW_MOD: usize = 7;
    pub const PW_MOD_SOURCE: usize = 8;
    pub const PW_MOD_ENV_POL: usize = 9;
    pub const COARSE_MODE: usize = 10;
    pub const GLIDE: usize = 11;
    pub const SUB_OCTAVE: usize = 12;
    pub const SUB_WAVE: usize = 13;
    pub const NOISE_TYPE: usize = 14;
    pub const SAW_LEVEL: usize = 15;
    pub const PULSE_LEVEL: usize = 16;
    pub const SUB_LEVEL: usize = 17;
    pub const NOISE_LEVEL: usize = 18;
    pub const EXT_LEVEL: usize = 19;
    pub const FILTER_CUTOFF: usize = 20;
    pub const FILTER_Q: usize = 21;
    pub const FILTER_HPF: usize = 22;
    pub const FILTER_POLES: usize = 23;
    pub const FILTER_MOD: usize = 24;
    pub const FILTER_VOCT: usize = 25;
    pub const FILTER_ENV: usize = 26;
    pub const FILTER_ENV_POL: usize = 27;
    pub const FILTER_CV_1: usize = 28;
    pub const FILTER_CV_2: usize = 29;
    pub const LFO_RATE: usize = 30;
    pub const LFO_FINE: usize = 31;
    pub const LFO_SLEW: usize = 32;
    pub const LFO_WAVE: usize = 33;
    pub const ENV_ATTACK: usize = 34;
    pub const ENV_DECAY: usize = 35;
    pub const ENV_SUSTAIN: usize = 36;
    pub const ENV_RELEASE: usize = 37;
    pub const ENV_LENGTH: usize = 38;
    pub const ENV_CYCLE: usize = 39;
    pub const ENV_MANUAL: usize = 40;
    pub const VCA_SOURCE: usize = 41;
    pub const VCA_LEVEL_CV: usize = 42;
}

mod i {
    pub const VOCT_1: usize = 0;
    pub const VOCT_2: usize = 1;
    pub const PW_MOD: usize = 2;
    pub const GATE: usize = 3;
    pub const TRIG: usize = 4;
    pub const EXT: usize = 5;
    pub const CUTOFF_1: usize = 6;
    pub const CUTOFF_2: usize = 7;
    pub const RES: usize = 8;
    pub const _FILTER: usize = 9;
    pub const LFO_RATE: usize = 10;
    pub const LFO_TRIG: usize = 11;
    pub const LFO_SYNC: usize = 12;
    pub const VCA_LEVEL_CV: usize = 13;
}

mod o {
    pub const SAW: usize = 0;
    pub const PULSE: usize = 1;
    pub const SUB: usize = 2;
    pub const MIX: usize = 3;
    pub const FILTER: usize = 4;
    pub const VCA: usize = 5;
    pub const LFO_SINE: usize = 6;
    pub const ENV_POS: usize = 13;
    pub const ENV_NEG: usize = 14;
}

pub static SPEC: ModuleSpec = ModuleSpec {
    id: "europa.glacier.drift",
    name: "Glacier Drift",
    family: "Glacier",
    description: "Polyphonic synth voice: saw/pulse/sub VCO with glide and PWM, noise, OTA ladder filter with high-pass, looping ADSR, VCA and a 7-wave LFO",
    tags: &["synth voice", "oscillator", "filter", "envelope", "lfo", "polyphonic"],
    hp: 30,
    params: &[
        ParamSpec::switch("Octave", -2.0, 2.0, 0.0, &["32'", "16'", "8'", "4'", "2'"]),
        ParamSpec::knob("Coarse tune", 0.0, 2.0, 1.0).unit(" semitones", 0.0, 12.0, -12.0),
        ParamSpec::knob("Fine tune", -0.0833333, 0.0833333, 0.0),
        ParamSpec::knob("Pitch mod depth", 0.0, 1.0, 0.0).unit(" oct", 0.0, 1.0, 0.0),
        ParamSpec::switch("Pitch mod envelope polarity", 0.0, 1.0, 1.0, &["Negative", "Positive"]),
        ParamSpec::switch("Pitch mod source", 0.0, 1.0, 0.0, &["LFO", "Envelope"]),
        ParamSpec::knob("Pulse width", 0.5, 0.0, 0.5).unit("% duty cycle", 0.0, 100.0, 0.0),
        ParamSpec::knob("PWM depth", 0.0, 0.5, 0.0).unit("%", 0.0, 200.0, 0.0),
        ParamSpec::switch("PWM source", 0.0, 2.0, 1.0, &["External", "LFO", "Envelope"]),
        ParamSpec::switch("PWM envelope polarity", 0.0, 1.0, 0.0, &["Negative", "Positive"]),
        ParamSpec::switch("Coarse tune quantisation", 0.0, 1.0, 0.0, &["Continuous", "Semitone"]),
        ParamSpec::knob("Glide", 0.0, 1.0, 0.0).unit("%", 0.0, 100.0, 0.0),
        ParamSpec::knob("Sub wave octave", 0.0, 6.0, 3.0),
        ParamSpec::switch("Sub wave type", 0.0, 2.0, 1.0, &["Pulse", "Square", "Saw"]),
        ParamSpec::switch("Noise type", 0.0, 1.0, 0.0, &["White", "Pink"]),
        ParamSpec::knob("Saw level", 0.0, 1.0, 0.8).unit("%", 0.0, 100.0, 0.0),
        ParamSpec::knob("Pulse level", 0.0, 1.0, 0.0).unit("%", 0.0, 100.0, 0.0),
        ParamSpec::knob("Sub level", 0.0, 1.0, 0.0).unit("%", 0.0, 100.0, 0.0),
        ParamSpec::knob("Noise level", 0.0, 1.0, 0.0).unit("%", 0.0, 100.0, 0.0),
        ParamSpec::knob("External input level", 0.0, 1.0, 0.0).unit("%", 0.0, 100.0, 0.0),
        ParamSpec::knob("Filter cutoff", 0.0, 10.0, 10.0).unit("%", 0.0, 10.0, 0.0),
        ParamSpec::knob("Filter resonance", 0.0, 10.0, 0.0).unit("%", 0.0, 10.0, 0.0),
        ParamSpec::knob("High-pass cutoff", 0.0, 10.0, 0.0).unit("%", 0.0, 10.0, 0.0),
        ParamSpec::switch("Filter poles", 0.0, 1.0, 1.0, &["2", "4"]),
        ParamSpec::knob("Filter LFO depth", 0.0, 1.0, 0.0).unit("%", 0.0, 100.0, 0.0),
        ParamSpec::knob("Filter keyboard tracking", 0.0, 1.0, 0.0).unit("%", 0.0, 100.0, 0.0),
        ParamSpec::knob("Filter envelope depth", 0.0, 1.0, 0.0).unit("%", 0.0, 100.0, 0.0),
        ParamSpec::switch("Filter envelope polarity", 0.0, 1.0, 1.0, &["Negative", "Positive"]),
        ParamSpec::knob("Filter cutoff CV 1 depth", -1.0, 1.0, 0.0),
        ParamSpec::knob("Filter cutoff CV 2 depth", -1.0, 1.0, 0.0),
        ParamSpec::knob("LFO rate", 0.0, 11.0, 0.0).unit("%", 0.0, 9.090909, 0.0),
        ParamSpec::knob("LFO fine tune", -0.5, 0.5, 0.0),
        ParamSpec::knob("LFO slew", 0.0, 1.0, 0.0).unit("%", 0.0, 100.0, 0.0),
        ParamSpec::switch("LFO wave", 0.0, 6.0, 0.0, &["Sine", "Triangle", "Saw up", "Saw down", "Square", "Sample & hold", "Noise"]),
        ParamSpec::knob("Attack", 0.0, 1.0, 0.0).unit("%", 0.0, 100.0, 0.0),
        ParamSpec::knob("Decay", 0.0, 1.0, 0.0).unit("%", 0.0, 100.0, 0.0),
        ParamSpec::knob("Sustain", 0.0, 1.0, 1.0).unit("%", 0.0, 100.0, 0.0),
        ParamSpec::knob("Release", 0.0, 1.0, 0.0).unit("%", 0.0, 100.0, 0.0),
        ParamSpec::switch("Envelope time scale", 0.0, 1.0, 0.0, &["Short", "Long"]),
        ParamSpec::switch("Envelope loop", 0.0, 1.0, 0.0, &["Single gate", "Cycle"]),
        ParamSpec::switch("Envelope manual gate", 0.0, 1.0, 0.0, &["Off", "On"]),
        ParamSpec::switch("VCA source", 0.0, 1.0, 0.0, &["Envelope", "Gate"]),
        ParamSpec::knob("VCA level CV depth", -1.0, 1.0, 0.0),
    ],
    inputs: &[
        "V/oct 1",
        "V/oct 2",
        "Pulse width modulation",
        "Gate",
        "Trigger",
        "Mixer external",
        "Filter cutoff CV 1",
        "Filter cutoff CV 2",
        "Filter resonance CV",
        "Filter external",
        "LFO rate CV",
        "LFO S&H trigger",
        "LFO sync",
        "VCA level CV",
    ],
    outputs: &[
        "Saw",
        "Pulse",
        "Sub",
        "Mixer",
        "Filter",
        "VCA",
        "LFO sine",
        "LFO triangle",
        "LFO saw up",
        "LFO saw down",
        "LFO pulse",
        "LFO sample & hold",
        "LFO noise",
        "Envelope +",
        "Envelope −",
    ],
    lights: 2,
    origin: origin("Interzone"),
};

const GROUPS: usize = 4;

pub struct Interzone {
    cv_divider: ClockDivider,
    // per-block params
    pitch_param: f32,
    pulse_width: f32,
    pwm_depth: f32,
    pwm_env_pol: f32,
    pwm_source: f32,
    sub_octave: i32,
    saw_level: f32,
    pulse_level: f32,
    sub_level: f32,
    noise_level: f32,
    ext_level: f32,
    filter_cv1_depth: f32,
    filter_cv2_depth: f32,
    filter_lfo_depth: f32,
    filter_env_param: f32,
    filter_env_pol: f32,
    filter_cutoff_param: f32,
    filter_q_param: f32,
    filter_mode: i32,
    filter_key_track: f32,
    vca_cv_param: f32,

    glide: [VecOnePole; GROUPS],
    osc: [DirectOsc; GROUPS],
    filter: [[OtaFilter; 4]; GROUPS],
    filter_last_cutoff: [F4; GROUPS],
    highpass: [VecOnePole; GROUPS],
    output_level: [F4; GROUPS],
    lfo: DLfo,
    pink: PinkNoise,
    lfo_slew: OnePoleLpD,
    gate_slew: [VecOnePole; GROUPS],
    env: [LoopingAdsr; GROUPS],
    panel_style: i64,
    /// No sample processed yet: upstream constructs at the engine rate, so the first rate
    /// change re-runs the constructor's LFO-slew setup (its cutoff setter skips unchanged values).
    fresh: bool,
}

impl Default for Interzone {
    fn default() -> Self {
        let mut gate_slew = VecOnePole::new();
        gate_slew.set_cutoff_freq(90.0);
        let mut m = Interzone {
            cv_divider: ClockDivider::new(16),
            pitch_param: 0.0,
            pulse_width: 0.0,
            pwm_depth: 0.0,
            pwm_env_pol: 0.0,
            pwm_source: 0.0,
            sub_octave: 0,
            saw_level: 0.0,
            pulse_level: 0.0,
            sub_level: 0.0,
            noise_level: 0.0,
            ext_level: 0.0,
            filter_cv1_depth: 0.0,
            filter_cv2_depth: 0.0,
            filter_lfo_depth: 0.0,
            filter_env_param: 0.0,
            filter_env_pol: 0.0,
            filter_cutoff_param: 0.0,
            filter_q_param: 0.0,
            filter_mode: 0,
            filter_key_track: 0.0,
            vca_cv_param: 0.0,
            glide: [VecOnePole::new(); GROUPS],
            osc: [DirectOsc::new(); GROUPS],
            filter: [[OtaFilter::default(); 4]; GROUPS],
            filter_last_cutoff: [[f32::NAN; 4]; GROUPS],
            highpass: [VecOnePole::new(); GROUPS],
            output_level: [[0.0; 4]; GROUPS],
            lfo: DLfo::new(),
            pink: PinkNoise::new(),
            lfo_slew: OnePoleLpD::new(),
            gate_slew: [gate_slew; GROUPS],
            env: [LoopingAdsr::new(); GROUPS],
            panel_style: 0,
            fresh: true,
        };
        m.lfo_slew.set_cutoff_freq(14000.0);
        m
    }
}

impl Interzone {
    fn get_params(&mut self, io: &ModuleIo) {
        let p = |k: usize| io.params[k];
        self.lfo.set_frequency(0.1 * powf(2.0, p(p::LFO_RATE) + p(p::LFO_FINE) + io.inputs[i::LFO_RATE].voltage(0)));
        self.lfo_slew.set_cutoff_freq((1760.0 * powf(2.0, (p(p::LFO_SLEW) * 2.0) * -6.0)) as f64);
        let glide = 330.0 * powf(2.0, (p(p::GLIDE) * 2.0) * -7.0);
        let mut pitch = if p(p::COARSE_MODE) > 0.5 {
            ((((p(p::COARSE) + 0.04) * 12.0) as i32) as f32) * 0.0833333
        } else {
            p(p::COARSE)
        };
        pitch -= 1.0;
        pitch += (p(p::OCTAVE) as i32) as f32 + p(p::FINE);
        self.pitch_param = pitch;
        self.pulse_width = p(p::PW);
        self.pwm_depth = p(p::PW_MOD);
        self.pwm_env_pol = p(p::PW_MOD_ENV_POL) * -2.0 + 1.0;
        self.pwm_source = p(p::PW_MOD_SOURCE);
        self.sub_octave = p(p::SUB_OCTAVE) as i32;
        self.saw_level = p(p::SAW_LEVEL);
        self.pulse_level = p(p::PULSE_LEVEL);
        self.sub_level = p(p::SUB_LEVEL);
        self.noise_level = p(p::NOISE_LEVEL);
        self.ext_level = p(p::EXT_LEVEL);
        self.filter_cv1_depth = p(p::FILTER_CV_1);
        self.filter_cv2_depth = p(p::FILTER_CV_2);
        let d = p(p::FILTER_MOD);
        self.filter_lfo_depth = (d * d) * 5.0;
        self.filter_env_param = p(p::FILTER_ENV) * 10.0;
        self.filter_env_pol = p(p::FILTER_ENV_POL) * 2.0 - 1.0;
        self.filter_cutoff_param = p(p::FILTER_CUTOFF);
        self.filter_q_param = p(p::FILTER_Q);
        self.filter_mode = p(p::FILTER_POLES) as i32;
        self.filter_key_track = p(p::FILTER_VOCT);
        let hpf = 440.0 * powf(2.0, p(p::FILTER_HPF) - 5.0);
        self.vca_cv_param = p(p::VCA_LEVEL_CV) * 0.1;
        let looping = p(p::ENV_CYCLE) > 0.5;
        let ts = if p(p::ENV_LENGTH) > 0.5 { 10.0 } else { 1.0 };
        for g in 0..GROUPS {
            self.glide[g].set_cutoff_freq(glide);
            self.env[g].set_adsr(p(p::ENV_ATTACK), p(p::ENV_DECAY), p(p::ENV_SUSTAIN), p(p::ENV_RELEASE));
            self.env[g].looping = looping;
            self.env[g].set_time_scale(ts);
            self.highpass[g].set_cutoff_freq_vec(&[hpf; 4]);
        }
    }
}

#[inline]
fn poly4(io: &ModuleIo, port: usize, start: usize) -> F4 {
    let p = &io.inputs[port];
    [p.poly_voltage(start), p.poly_voltage(start + 1), p.poly_voltage(start + 2), p.poly_voltage(start + 3)]
}

impl RackModule for Interzone {
    fn spec(&self) -> &'static ModuleSpec {
        &SPEC
    }

    fn on_sample_rate_change(&mut self, sr: f32) {
        self.lfo.set_sample_rate(sr);
        if self.fresh {
            self.lfo_slew = OnePoleLpD::new();
            self.lfo_slew.set_sample_rate(sr as f64);
            self.lfo_slew.set_cutoff_freq(14000.0);
        } else {
            self.lfo_slew.set_sample_rate(sr as f64);
        }
        self.pink.set_sample_rate(sr as f64);
        for g in 0..GROUPS {
            self.osc[g].set_sample_rate(sr);
            for f in self.filter[g].iter_mut() {
                f.set_sample_rate(sr);
            }
            self.highpass[g].set_sample_rate(sr);
            self.env[g].sample_time = 1.0 / sr;
            self.gate_slew[g].set_sample_rate(sr);
            self.glide[g].set_sample_rate(sr);
        }
    }

    fn process(&mut self, io: &mut ModuleIo, _args: &ProcessArgs) {
        self.fresh = false;
        let voices = io.inputs[i::VOCT_1].channels().max(io.inputs[i::VOCT_2].channels()).max(1);
        let groups = libm::ceil((voices as f32 / 4.0) as f64).max(1.0) as usize;
        for k in [o::SAW, o::PULSE, o::SUB, o::MIX, o::FILTER, o::VCA, o::ENV_POS, o::ENV_NEG] {
            io.outputs[k].set_channels(voices);
        }

        if self.cv_divider.process() {
            self.get_params(io);
        }

        // ---- getCV
        let prm = |k: usize| io.params[k];
        self.lfo.sync(io.inputs[i::LFO_SYNC].voltage(0));
        self.lfo.trigger(io.inputs[i::LFO_TRIG].voltage(0));
        self.lfo.process();
        let wave = (prm(p::LFO_WAVE) as i32).clamp(0, 6) as usize;
        self.lfo_slew.input = self.lfo.out[wave] as f64;
        self.lfo_slew.process();
        let lfo_value = if prm(p::LFO_SLEW) > 0.0001 { self.lfo_slew.output as f32 } else { self.lfo_slew.input as f32 };
        io.lights[0] = lfo_value;
        self.pink.process();
        let noise = if prm(p::NOISE_TYPE) > 0.5 { self.pink.pink as f32 } else { self.lfo.out[LFO_NOISE] };

        let manual = prm(p::ENV_MANUAL);
        let gate_level = if io.inputs[i::GATE].voltage_sum() + manual > 0.5 { 1.0 } else { 0.0 };
        io.lights[1] = clampv(gate_level, 0.0, 1.0);
        let pm_env_pol = prm(p::PITCH_MOD_ENV_POL) * 2.0 - 1.0;
        let pm_from_env = prm(p::PITCH_MOD_SOURCE) > 0.5;
        let pm_param = prm(p::PITCH_MOD) * prm(p::PITCH_MOD);
        let sub_width = if prm(p::SUB_WAVE) < 1.0 { 0.75 } else { 0.5 };
        let vca_from_gate = prm(p::VCA_SOURCE) > 0.5;

        for g in 0..groups {
            let start = g * 4;
            let v1 = poly4(io, i::VOCT_1, start);
            let v2 = poly4(io, i::VOCT_2, start);
            let mut pitch = [0.0f32; 4];
            for l in 0..4 {
                pitch[l] = v1[l] + v2[l];
            }
            let mut gate = poly4(io, i::GATE, start);
            if g == 0 {
                gate[0] += manual;
                for l in 1..4 {
                    gate[l] += 0.0;
                }
            } else {
                for l in 0..4 {
                    gate[l] += 0.0;
                }
            }
            let trig = poly4(io, i::TRIG, start);
            self.gate_slew[g].lp(&gate);
            self.env[g].process(&gate, &trig);
            let vca_cv = poly4(io, i::VCA_LEVEL_CV, start);
            let env = self.env[g].env;
            let gz = self.gate_slew[g].z;
            for l in 0..4 {
                let lvl = if vca_from_gate { gz[l] } else { env[l] };
                self.output_level[g][l] = clampv(lvl + vca_cv[l] * self.vca_cv_param, 0.0, 1.0);
                if start + l < 16 {
                    io.outputs[o::ENV_POS].voltages[start + l] = env[l] * 10.0;
                    io.outputs[o::ENV_NEG].voltages[start + l] = env[l] * -10.0;
                }
            }
            let pitch = self.glide[g].lp(&pitch);
            let cv1 = poly4(io, i::CUTOFF_1, start);
            let cv2 = poly4(io, i::CUTOFF_2, start);
            let res = poly4(io, i::RES, start);
            let pwm_in = poly4(io, i::PW_MOD, start);
            let mut freq = [0.0f32; 4];
            let mut cutoff = [0.0f32; 4];
            let mut q = [0.0f32; 4];
            for l in 0..4 {
                let c1 = cv1[l] * self.filter_cv1_depth;
                let c2 = cv2[l] * self.filter_cv2_depth;
                let mut c = self.filter_cutoff_param + (c1 + c2);
                c = c + pitch[l] * self.filter_key_track;
                c = c + lfo_value * self.filter_lfo_depth;
                c = c + (env[l] * self.filter_env_pol) * self.filter_env_param;
                cutoff[l] = c;
                q[l] = self.filter_q_param + res[l];
                let mut pm = if pm_from_env { env[l] * pm_env_pol } else { lfo_value };
                pm = pm * pm_param;
                let pt = pitch[l] + self.pitch_param;
                let rp = pt + pm;
                freq[l] = FREQ_C4 * exp2_taylor5(rp + 30.0) / 1073741824.0;
            }
            self.osc[g].set_frequency(&freq);
            self.osc[g].set_sub_octave(self.sub_octave);
            for l in 0..4 {
                let ext = pwm_in[l] * -0.1;
                let lfo_pwm = lfo_value * -0.5 - 0.5;
                let env_pwm = env[l] * self.pwm_env_pol;
                let mut pwm = if self.pwm_source == 1.0 { lfo_pwm } else { ext };
                if self.pwm_source == 2.0 {
                    pwm = env_pwm;
                }
                pwm = pwm * self.pwm_depth;
                pwm = pwm + self.pulse_width;
                self.osc[g].pwm[l] = clampv(pwm, 0.0, 0.5);
            }
            self.osc[g].set_sub_width(sub_width);
            for l in 0..4 {
                let f = &mut self.filter[g][l];
                if cutoff[l].to_bits() != self.filter_last_cutoff[g][l].to_bits() {
                    self.filter_last_cutoff[g][l] = cutoff[l];
                    f.set_cutoff(cutoff[l]);
                }
                f.set_q(q[l]);
                f.set_mode(self.filter_mode);
            }
        }

        // ---- tickSynth
        let sub_saw = prm(p::SUB_WAVE) > 1.0;
        for g in 0..groups {
            let start = g * 4;
            self.osc[g].process();
            let ext = poly4(io, i::EXT, start);
            let osc = &self.osc[g];
            let mut mix = [0.0f32; 4];
            let mut fin = [0.0f32; 4];
            let mut sub = [0.0f32; 4];
            for l in 0..4 {
                sub[l] = if sub_saw { osc.sub_saw[l] } else { osc.sub_pulse[l] };
                let mut m = osc.saw[l] * self.saw_level;
                m = m + osc.pulse[l] * self.pulse_level;
                m = m + sub[l] * self.sub_level;
                m = m + noise * self.noise_level;
                m = m + ext[l] * self.ext_level;
                mix[l] = m;
                fin[l] = m * 2.0 + noise * 8e-5;
            }
            let mut fout = [0.0f32; 4];
            for l in 0..4 {
                fout[l] = self.filter[g][l].process(fin[l]) * 5.0;
            }
            let fo = self.highpass[g].hp(&fout);
            let osc = &self.osc[g];
            for l in 0..4 {
                let c = start + l;
                let out = clampv(fo[l] * self.output_level[g][l], -10.0, 10.0);
                io.outputs[o::SAW].voltages[c] = osc.saw[l] * 5.0;
                io.outputs[o::PULSE].voltages[c] = osc.pulse[l] * 5.0;
                io.outputs[o::SUB].voltages[c] = sub[l] * 5.0;
                io.outputs[o::MIX].voltages[c] = mix[l];
                io.outputs[o::FILTER].voltages[c] = fo[l];
                io.outputs[o::VCA].voltages[c] = out;
            }
        }
        for k in 0..6 {
            io.outputs[o::LFO_SINE + k].set_voltage(self.lfo.out[k] * 5.0, 0);
        }
        io.outputs[o::LFO_SINE + 6].set_voltage(noise * 5.0, 0);
    }

    #[cfg(feature = "std")]
    fn data_from_json(&mut self, _io: &mut ModuleIo, j: &serde_json::Value) {
        self.panel_style = j.get("panelStyle").and_then(|v| v.as_i64()).unwrap_or(0);
    }

    #[cfg(feature = "std")]
    fn data_to_json(&self) -> Option<serde_json::Value> {
        Some(serde_json::json!({ "panelStyle": self.panel_style }))
    }
}

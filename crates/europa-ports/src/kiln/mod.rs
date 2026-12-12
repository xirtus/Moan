// SPDX-License-Identifier: GPL-3.0-or-later
//! **Kiln** family: drum voices, a swing clock, a drum pattern sequencer and a shaped envelope.
//! Ports of WSTD-Drums (CC0-1.0, Wasted Audio; a fork of DrumKit by Jerry Sievert, CC0-1.0,
//! https://github.com/SVModular/DrumKit), including its SynthDevKit helpers (CC0) and Nigel
//! Redmon's EarLevel ADSR (free to use and modify). Patches saved with either plugin slug load.
//! Upstream quirks are kept on purpose so old patches sound the same.

pub mod baronial;
pub mod gnome;
pub mod marionette;
pub mod sampler;
pub mod samples;
pub mod sbd;
pub mod sequencer;

use crate::rack::{ModuleIo, Origin};

pub(crate) const WSTD: Origin = Origin { plugin: "WSTD-Drums", model: "", license: "CC0-1.0", copyright: "Wasted Audio; DrumKit by Jerry Sievert" };

/// `float x → uint8/int8/uint16` as x86 compiles it (truncate through int32).
#[inline]
pub(crate) fn cvtt(x: f32) -> i32 {
    if x.is_nan() || !(-2147483648.0..2147483648.0).contains(&x) {
        i32::MIN
    } else {
        x as i32
    }
}

/// SynthDevKit `CV`: rising-edge detector with a level threshold.
#[derive(Clone, Copy)]
pub(crate) struct Cv {
    threshold: f32,
    triggered: bool,
    last_triggered: bool,
}

impl Cv {
    pub(crate) const fn new(threshold: f32) -> Self {
        Cv { threshold, triggered: false, last_triggered: false }
    }
    pub(crate) fn update(&mut self, v: f32) {
        if v >= self.threshold {
            if !self.triggered {
                self.triggered = true;
            }
        } else {
            self.triggered = false;
        }
    }
    pub(crate) fn new_trigger(&mut self) -> bool {
        if self.triggered && !self.last_triggered {
            self.last_triggered = true;
            return true;
        }
        self.last_triggered = self.triggered;
        false
    }
}

/// One recorded drum hit (raw little-endian f32 at 44.1 kHz).
pub struct DrumSample {
    pub pitch: f32,
    pub bytes: &'static [u8],
}

impl DrumSample {
    pub fn len(&self) -> usize {
        self.bytes.len() / 4
    }
    pub fn is_empty(&self) -> bool {
        self.len() == 0
    }
    #[inline]
    pub fn get(&self, i: usize) -> f32 {
        let b = &self.bytes[4 * i..4 * i + 4];
        f32::from_le_bytes([b[0], b[1], b[2], b[3]])
    }
}

/// `SampleManagerContext` + `SampleManager::step`: linear-interpolated playback at a speed.
#[derive(Clone, Copy)]
pub(crate) struct SampleCtx {
    pub(crate) pos: f64,
    pub(crate) sample: Option<&'static DrumSample>,
}

impl Default for SampleCtx {
    fn default() -> Self {
        SampleCtx { pos: -1.0, sample: None }
    }
}

impl SampleCtx {
    pub(crate) fn reset(&mut self) {
        self.pos = 0.0;
    }
    pub(crate) fn step(&mut self, tune: f32, sample_rate: f32) -> f32 {
        let Some(s) = self.sample else { return 0.0 };
        let len = s.len() as u64;
        if self.pos < 0.0 || self.pos + tune as f64 >= len as f64 {
            return 0.0;
        }
        let sr = sample_rate as u32;
        let adjust = (44100.0f64 / sr as f64) * tune as f64;
        self.pos += adjust;
        let (mantissa, characteristic) = libm::modf(self.pos);
        let c = characteristic as u64;
        if c == 0 {
            return 0.0;
        }
        if mantissa == 0.0 {
            return s.get(c as usize - 1);
        }
        let f1 = s.get(c as usize - 1);
        let f2 = s.get(c as usize);
        (f1 as f64 + (f2 - f1) as f64 * mantissa) as f32
    }
}

/// The modules' shared `paramValue`: knob plus CV (10 V spans the range), clamped.
#[inline]
pub(crate) fn param_value(io: &ModuleIo, param: usize, input: usize, low: f32, high: f32) -> f32 {
    let mut current = io.params[param];
    if io.inputs[input].is_connected() {
        current += (io.inputs[input].voltages[0] / 10.0) * (high - low);
    }
    current.clamp(low, high)
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Stage {
    Attack,
    Decay,
    Sustain,
    Release,
    Off,
}

/// DrumKit `Envelope`: AD-S-R with fixed sustain time and linear or sine-curved segments.
#[derive(Clone, Copy)]
pub(crate) struct Envelope {
    attack_time: u64,
    decay_time: u64,
    sustain_time: u64,
    sustain_level: f32,
    release_time: u64,
    last_value: f32,
    final_attack: f32,
    attack_pos: u64,
    decay_pos: u64,
    sustain_pos: u64,
    release_pos: u64,
    current: Stage,
    pub(crate) attack_curved: bool,
    pub(crate) decay_curved: bool,
    pub(crate) release_curved: bool,
}

impl Default for Envelope {
    fn default() -> Self {
        Envelope {
            attack_time: 0,
            decay_time: 0,
            sustain_time: 0,
            sustain_level: 0.0,
            release_time: 0,
            last_value: 0.0,
            final_attack: 0.0,
            attack_pos: 0,
            decay_pos: 0,
            sustain_pos: 0,
            release_pos: 0,
            current: Stage::Off,
            attack_curved: false,
            decay_curved: false,
            release_curved: false,
        }
    }
}

/// `sinf(p * 0.5 * M_PI)` with the double-precision argument rounded to float, as upstream.
#[inline]
fn quarter_sin(p: f32) -> f32 {
    libm::sin((p as f64 * 0.5 * core::f64::consts::PI) as f32 as f64) as f32
}

impl Envelope {
    /// Times are in samples; upstream converts `float` seconds × rate to `uint64_t`.
    pub(crate) fn set_attack_time(&mut self, t: f32) {
        self.attack_time = t as u64;
    }
    pub(crate) fn set_decay_time(&mut self, t: f32) {
        self.decay_time = t as u64;
    }
    pub(crate) fn set_sustain_time(&mut self, t: f32) {
        self.sustain_time = t as u64;
    }
    pub(crate) fn set_release_time(&mut self, t: f32) {
        self.release_time = t as u64;
    }
    pub(crate) fn set_sustain_level(&mut self, l: f32) {
        self.sustain_level = l;
    }
    pub(crate) fn trigger(&mut self) {
        self.current = Stage::Attack;
        self.attack_pos = 0;
        self.decay_pos = 0;
        self.sustain_pos = 0;
        self.release_pos = 0;
        self.last_value = 0.0;
    }
    pub(crate) fn step(&mut self) -> f32 {
        self.last_value = match self.current {
            Stage::Attack => self.attack_value(),
            Stage::Decay => self.decay_value(),
            Stage::Sustain => self.sustain_value(),
            Stage::Release => self.release_value(),
            Stage::Off => 0.0,
        };
        self.last_value
    }
    fn attack_value(&mut self) -> f32 {
        if self.attack_pos >= self.attack_time {
            return self.last_value;
        }
        let p = (self.attack_pos + 1) as f32 / self.attack_time as f32;
        let r = if self.attack_curved { quarter_sin(p) } else { p };
        self.attack_pos += 1;
        if self.attack_pos >= self.attack_time {
            self.final_attack = r;
            self.current = Stage::Decay;
        }
        r
    }
    fn decay_value(&mut self) -> f32 {
        if self.decay_pos >= self.decay_time {
            return self.last_value;
        }
        let r = if self.final_attack < self.sustain_level {
            self.final_attack
        } else if self.decay_curved {
            let p = (self.decay_pos + 1) as f32 / self.decay_time as f32;
            (1.0 - quarter_sin(p) * (1.0 - self.sustain_level)).abs()
        } else {
            let p = (self.decay_time - self.decay_pos - 1) as f32 / self.decay_time as f32;
            p * (self.final_attack - self.sustain_level) + self.sustain_level
        };
        self.decay_pos += 1;
        if self.decay_pos >= self.decay_time {
            self.current = Stage::Sustain;
        }
        r
    }
    fn sustain_value(&mut self) -> f32 {
        if self.sustain_pos >= self.sustain_time {
            return self.last_value;
        }
        self.sustain_pos += 1;
        if self.sustain_pos >= self.sustain_time {
            self.current = Stage::Release;
        }
        self.sustain_level
    }
    fn release_value(&mut self) -> f32 {
        if self.release_pos >= self.release_time {
            return 0.0;
        }
        let r = if self.release_curved {
            let p = (self.release_pos + 1) as f32 / self.release_time as f32;
            (1.0 - quarter_sin(p) * self.sustain_level).abs() - (1.0 - self.sustain_level)
        } else {
            let p = (self.release_time - self.release_pos - 1) as f32 / self.release_time as f32;
            p * self.sustain_level
        };
        self.release_pos += 1;
        if self.release_pos >= self.release_time {
            self.current = Stage::Off;
        }
        r
    }
}

/// DrumKit `LowFrequencyOscillator` (only the parts the drums use; random skip is off).
#[derive(Clone, Copy)]
pub(crate) struct Lfo {
    phase: f32,
    freq: f32,
    shift_val: f32,
}

impl Default for Lfo {
    fn default() -> Self {
        Lfo { phase: 0.0, freq: 1.0, shift_val: 0.0 }
    }
}

impl Lfo {
    pub(crate) fn set_frequency(&mut self, f: f32) {
        self.freq = f;
    }
    pub(crate) fn step(&mut self, dt: f32) {
        // shift is 0: the very first step only bumps the shift counter
        if self.shift_val <= 0.0 {
            self.shift_val += 1.0;
            return;
        }
        let d = (self.freq * dt).min(0.5);
        self.phase += d;
        if self.phase >= 1.0 {
            self.phase -= 1.0;
        }
    }
    pub(crate) fn sin(&self) -> f32 {
        libm::sin((2.0 * core::f64::consts::PI * self.phase as f64) as f32 as f64) as f32
    }
    pub(crate) fn sqr(&self) -> f32 {
        if self.phase < 0.5 {
            1.0
        } else {
            -1.0
        }
    }
}

/// EarLevel Engineering ADSR (Nigel Redmon, 2012): exponential segments with target ratios.
#[derive(Clone, Copy)]
pub(crate) struct EarAdsr {
    state: u8,
    output: f32,
    attack_rate: f32,
    decay_rate: f32,
    release_rate: f32,
    attack_coef: f32,
    decay_coef: f32,
    release_coef: f32,
    sustain_level: f32,
    target_ratio_a: f32,
    target_ratio_dr: f32,
    attack_base: f32,
    decay_base: f32,
    release_base: f32,
}

fn calc_coef(rate: f32, target_ratio: f32) -> f32 {
    if rate <= 0.0 {
        0.0
    } else {
        let tr = target_ratio as f64;
        libm::exp(-libm::log((1.0 + tr) / tr) / rate as f64) as f32
    }
}

impl Default for EarAdsr {
    fn default() -> Self {
        let mut a = EarAdsr {
            state: 0,
            output: 0.0,
            attack_rate: 0.0,
            decay_rate: 0.0,
            release_rate: 0.0,
            attack_coef: 0.0,
            decay_coef: 0.0,
            release_coef: 0.0,
            sustain_level: 0.0,
            target_ratio_a: 0.0,
            target_ratio_dr: 0.0,
            attack_base: 0.0,
            decay_base: 0.0,
            release_base: 0.0,
        };
        a.set_attack_rate(0.0);
        a.set_decay_rate(0.0);
        a.set_release_rate(0.0);
        a.set_sustain_level(1.0);
        a.set_target_ratio_a(0.3);
        a.set_target_ratio_dr(0.0001);
        a
    }
}

impl EarAdsr {
    pub(crate) fn set_attack_rate(&mut self, rate: f32) {
        self.attack_rate = rate;
        self.attack_coef = calc_coef(rate, self.target_ratio_a);
        self.attack_base = ((1.0 + self.target_ratio_a as f64) * (1.0 - self.attack_coef as f64)) as f32;
    }
    pub(crate) fn set_decay_rate(&mut self, rate: f32) {
        self.decay_rate = rate;
        self.decay_coef = calc_coef(rate, self.target_ratio_dr);
        self.decay_base = ((self.sustain_level - self.target_ratio_dr) as f64 * (1.0 - self.decay_coef as f64)) as f32;
    }
    pub(crate) fn set_release_rate(&mut self, rate: f32) {
        self.release_rate = rate;
        self.release_coef = calc_coef(rate, self.target_ratio_dr);
        self.release_base = (-self.target_ratio_dr as f64 * (1.0 - self.release_coef as f64)) as f32;
    }
    pub(crate) fn set_sustain_level(&mut self, level: f32) {
        self.sustain_level = level;
        self.decay_base = ((self.sustain_level - self.target_ratio_dr) as f64 * (1.0 - self.decay_coef as f64)) as f32;
    }
    fn set_target_ratio_a(&mut self, mut tr: f32) {
        if (tr as f64) < 0.000000001 {
            tr = 0.000000001;
        }
        self.target_ratio_a = tr;
        self.attack_coef = calc_coef(self.attack_rate, tr);
        self.attack_base = ((1.0 + tr as f64) * (1.0 - self.attack_coef as f64)) as f32;
    }
    fn set_target_ratio_dr(&mut self, mut tr: f32) {
        if (tr as f64) < 0.000000001 {
            tr = 0.000000001;
        }
        self.target_ratio_dr = tr;
        self.decay_coef = calc_coef(self.decay_rate, tr);
        self.release_coef = calc_coef(self.release_rate, tr);
        self.decay_base = ((self.sustain_level - tr) as f64 * (1.0 - self.decay_coef as f64)) as f32;
        self.release_base = (-tr as f64 * (1.0 - self.release_coef as f64)) as f32;
    }
    pub(crate) fn gate(&mut self, on: bool) {
        if on {
            self.state = 1;
        } else if self.state != 0 {
            self.state = 4;
        }
    }
    pub(crate) fn reset(&mut self) {
        self.state = 0;
        self.output = 0.0;
    }
    pub(crate) fn process(&mut self) -> f32 {
        match self.state {
            1 => {
                self.output = self.attack_base + self.output * self.attack_coef;
                if self.output >= 1.0 {
                    self.output = 1.0;
                    self.state = 2;
                }
            }
            2 => {
                self.output = self.decay_base + self.output * self.decay_coef;
                if self.output <= self.sustain_level {
                    self.output = self.sustain_level;
                    self.state = 3;
                }
            }
            4 => {
                self.output = self.release_base + self.output * self.release_coef;
                if self.output <= 0.0 {
                    self.output = 0.0;
                    self.state = 0;
                }
            }
            _ => {}
        }
        self.output
    }
}

/// `std::mt19937`.
pub(crate) struct Mt19937 {
    mt: [u32; 624],
    idx: usize,
}

impl Mt19937 {
    pub(crate) fn new(seed: u32) -> Self {
        let mut mt = [0u32; 624];
        mt[0] = seed;
        for i in 1..624 {
            mt[i] = 1812433253u32.wrapping_mul(mt[i - 1] ^ (mt[i - 1] >> 30)).wrapping_add(i as u32);
        }
        Mt19937 { mt, idx: 624 }
    }
    pub(crate) fn next_u32(&mut self) -> u32 {
        if self.idx >= 624 {
            for i in 0..624 {
                let y = (self.mt[i] & 0x8000_0000) | (self.mt[(i + 1) % 624] & 0x7fff_ffff);
                let mut v = self.mt[(i + 397) % 624] ^ (y >> 1);
                if y & 1 != 0 {
                    v ^= 0x9908_b0df;
                }
                self.mt[i] = v;
            }
            self.idx = 0;
        }
        let mut y = self.mt[self.idx];
        self.idx += 1;
        y ^= y >> 11;
        y ^= (y << 7) & 0x9d2c_5680;
        y ^= (y << 15) & 0xefc6_0000;
        y ^= y >> 18;
        y
    }
    /// libstdc++ `uniform_real_distribution<double>(a, b)` (two 32-bit draws per value).
    pub(crate) fn uniform(&mut self, a: f64, b: f64) -> f64 {
        let lo = self.next_u32() as f64;
        let hi = self.next_u32() as f64;
        let mut r = (lo + hi * 4294967296.0) / 18446744073709551616.0;
        if r >= 1.0 {
            r = 1.0 - f64::EPSILON / 2.0;
        }
        r * (b - a) + a
    }
}

/// SynthDevKit `PinkNoise` (Paul Kellet's filter). Upstream seeds from `std::random_device`;
/// we use the generator's default seed so renders repeat.
pub(crate) struct PinkNoise {
    mt: Mt19937,
    f: [f32; 7],
}

impl Default for PinkNoise {
    fn default() -> Self {
        PinkNoise { mt: Mt19937::new(5489), f: [0.0; 7] }
    }
}

impl PinkNoise {
    pub(crate) fn step_value(&mut self) -> f32 {
        let white = self.mt.uniform(-1.0, 1.0) as f32;
        let f = &mut self.f;
        f[0] = 0.99886 * f[0] + 0.0555179 * white;
        f[1] = 0.99332 * f[1] + 0.0750759 * white;
        f[2] = 0.96900 * f[2] + 0.1538520 * white;
        f[3] = 0.86650 * f[3] + 0.3104856 * white;
        f[4] = 0.55000 * f[4] + 0.5329522 * white;
        f[5] = (-0.7616f64 * f[5] as f64 - (0.0168980f32 * white) as f64) as f32;
        let mut out = f[0] + f[1] + f[2] + f[3] + f[4] + f[5] + f[6] + white * 0.5362;
        out *= 0.55;
        f[6] = white * 0.115926;
        out
    }
}

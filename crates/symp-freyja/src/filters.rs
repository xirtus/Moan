// SPDX-License-Identifier: GPL-3.0-or-later
//! Filters, ported from Odin 2's `Source/audio/Filters` (Will Pirkle style VA designs).

use crate::math::{db_to_gain, fast_cos, fast_tan, fast_tanh, odin_pitch_shift, DcBlocker};
use core::f64::consts::PI;

pub const FILTER_FC_MIN: f64 = 20.0;
pub const FILTER_FC_MAX: f64 = 20_000.0;
const ENV_MOD_SEMITONES_MAX: f32 = 64.0;
const FREQ_MOD_RANGE_SEMITONES: f32 = 64.0;

/// Modulation inputs Odin feeds filters through pointers.
#[derive(Clone, Copy, Debug, Default)]
pub struct FilterMods {
    pub freq: f32,
    pub res: f32,
    pub saturation: f32,
    pub env: f32,
    pub vel: f32,
    pub kbd: f32,
    /// Formant/SEM transition modulation.
    pub transition: f32,
}

/// Odin `OdinFilterBase`: shared cutoff modulation and overdrive.
#[derive(Clone, Debug)]
pub struct FilterBase {
    pub freq_base: f64,
    pub midi_note: i32,
    pub midi_velocity: i32,
    pub kbd_amount: f32,
    pub vel_amount: f32,
    pub env_amount: f32,
    pub env_value: f32,
    pub overdrive: f32,
    sr: f64,
    one_over_sr: f64,
    pub(crate) freq_modded: f64,
}

impl Default for FilterBase {
    fn default() -> Self {
        FilterBase {
            freq_base: 10_000.0,
            midi_note: 0,
            midi_velocity: 0,
            kbd_amount: 0.0,
            vel_amount: 0.0,
            env_amount: 0.0,
            env_value: 0.0,
            overdrive: 0.0,
            sr: 48_000.0,
            one_over_sr: 1.0 / 48_000.0,
            freq_modded: 10_000.0,
        }
    }
}

impl FilterBase {
    pub fn set_sample_rate(&mut self, sr: f64) {
        self.sr = sr;
        self.one_over_sr = 1.0 / sr;
    }
    pub(crate) fn update(&mut self, m: &FilterMods) {
        let kbd = (self.kbd_amount + m.kbd).max(0.0);
        let vel = (self.vel_amount + m.vel).max(0.0);
        self.freq_modded = self.freq_base;
        if m.freq + kbd + self.env_amount + m.env + vel != 0.0 {
            self.freq_modded *= odin_pitch_shift(
                m.freq * FREQ_MOD_RANGE_SEMITONES
                    + kbd * self.midi_note as f32
                    + (self.env_value * (self.env_amount + m.env) + vel * self.midi_velocity as f32 / 127.0)
                        * ENV_MOD_SEMITONES_MAX,
            );
        }
        self.freq_modded = self.freq_modded.clamp(FILTER_FC_MIN, FILTER_FC_MAX);
    }
    #[inline]
    fn overdrive(&self, x: f64, sat_mod: f32, tanh_factor: f64) -> f64 {
        let od = (self.overdrive + 2.0 * sat_mod).max(0.0);
        if od > 0.01 && od < 1.0 {
            x * (1.0 - od as f64) + od as f64 * fast_tanh(tanh_factor * x)
        } else if od >= 1.0 {
            fast_tanh(tanh_factor * od as f64 * x)
        } else {
            x
        }
    }
    /// Bilinear prewarped integrator gain g.
    #[inline]
    fn g(&self) -> f64 {
        let wd = 2.0 * PI * self.freq_modded;
        let wa = 2.0 * self.sr * fast_tan(wd * self.one_over_sr * 0.5);
        wa * self.one_over_sr * 0.5
    }
}

/// Odin `VAOnePoleFilter`.
#[derive(Clone, Copy, Debug)]
pub struct OnePole {
    pub alpha: f64,
    pub beta: f64,
    pub gamma: f64,
    pub delta: f64,
    pub epsilon: f64,
    pub a0: f64,
    pub feedback: f64,
    pub lowpass: bool,
    pub(crate) z1: f64,
}

impl Default for OnePole {
    fn default() -> Self {
        OnePole { alpha: 1.0, beta: 0.0, gamma: 1.0, delta: 0.0, epsilon: 0.0, a0: 1.0, feedback: 0.0, lowpass: true, z1: 0.0 }
    }
}

impl OnePole {
    pub fn reset(&mut self) {
        self.z1 = 0.0;
        self.feedback = 0.0;
    }
    #[inline]
    pub fn feedback_output(&self) -> f64 {
        self.beta * (self.z1 + self.feedback * self.delta)
    }
    /// Standalone use (noise oscillator): set cutoff directly.
    pub fn set_cutoff(&mut self, freq: f64, sr: f64) {
        let wd = 2.0 * PI * freq;
        let t = 1.0 / sr;
        let wa = (2.0 / t) * libm::tan(wd * t / 2.0);
        let g = wa * t / 2.0;
        self.alpha = g / (1.0 + g);
    }
    #[inline]
    pub fn tick(&mut self, xn: f64) -> f64 {
        let xn = xn * self.gamma + self.feedback + self.epsilon * self.feedback_output();
        let vn = (self.a0 * xn - self.z1) * self.alpha;
        let lpf = vn + self.z1;
        self.z1 = vn + lpf;
        if self.lowpass {
            lpf
        } else {
            xn - lpf
        }
    }
}

/// Ladder output taps: LP4, LP2, BP4, BP2, HP4, HP2.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum LadderMode {
    Lp4 = 0,
    Lp2 = 1,
    Bp4 = 2,
    Bp2 = 3,
    Hp4 = 4,
    Hp2 = 5,
}

/// Odin `LadderFilter`: 4 one-pole stages in zero-delay feedback.
#[derive(Clone, Debug)]
pub struct Ladder {
    pub base: FilterBase,
    lpf: [OnePole; 4],
    mode: LadderMode,
    last_freq: f64,
    k: f64,
    k_modded: f64,
    gamma: f64,
    alpha0: f64,
    taps: [f64; 5],
}

impl Default for Ladder {
    fn default() -> Self {
        Ladder {
            base: FilterBase::default(),
            lpf: [OnePole::default(); 4],
            mode: LadderMode::Lp4,
            last_freq: -1.0,
            k: 0.0,
            k_modded: 0.0,
            gamma: 0.0,
            alpha0: 1.0,
            taps: [0.0, 0.0, 0.0, 0.0, 1.0],
        }
    }
}

impl Ladder {
    pub fn set_sample_rate(&mut self, sr: f64) {
        self.base.set_sample_rate(sr);
        self.last_freq = -1.0;
    }
    pub fn reset(&mut self) {
        self.lpf.iter_mut().for_each(|f| f.reset());
    }
    pub fn set_res(&mut self, r: f64) {
        self.k = 3.88 * r;
        self.last_freq = -1.0;
    }
    pub fn set_mode(&mut self, m: LadderMode) {
        self.mode = m;
        self.last_freq = -1.0;
    }
    pub fn update(&mut self, m: &FilterMods) {
        self.base.update(m);
        if self.last_freq == self.base.freq_modded && m.res == 0.0 {
            return;
        }
        self.last_freq = self.base.freq_modded;
        self.k_modded = (self.k + 4.0 * m.res as f64).clamp(0.0, 3.88);
        let g = self.base.g();
        let gg = g / (1.0 + g);
        for f in &mut self.lpf {
            f.alpha = gg;
        }
        self.lpf[0].beta = gg * gg * gg / (1.0 + g);
        self.lpf[1].beta = gg * gg / (1.0 + g);
        self.lpf[2].beta = gg / (1.0 + g);
        self.lpf[3].beta = 1.0 / (1.0 + g);
        self.gamma = gg * gg * gg * gg;
        self.alpha0 = 1.0 / (1.0 + self.k_modded * self.gamma);
        self.taps = match self.mode {
            LadderMode::Lp4 => [0.0, 0.0, 0.0, 0.0, 1.0],
            LadderMode::Lp2 => [0.0, 0.0, 1.0, 0.0, 0.0],
            LadderMode::Bp4 => [0.0, 0.0, 4.0, -8.0, 4.0],
            LadderMode::Bp2 => [0.0, 2.0, -2.0, 0.0, 0.0],
            LadderMode::Hp4 => [1.0, -4.0, 6.0, -4.0, 1.0],
            LadderMode::Hp2 => [1.0, -2.0, 1.0, 0.0, 0.0],
        };
    }
    #[inline]
    pub fn tick(&mut self, xn: f64, m: &FilterMods) -> f64 {
        let sigma: f64 = self.lpf.iter().map(|f| f.feedback_output()).sum();
        let u = (xn - self.k_modded * sigma) * self.alpha0;
        let l1 = self.lpf[0].tick(u);
        let l2 = self.lpf[1].tick(l1);
        let l3 = self.lpf[2].tick(l2);
        let l4 = self.lpf[3].tick(l3);
        let t = &self.taps;
        let y = t[0] * u + t[1] * l1 + t[2] * l2 + t[3] * l3 + t[4] * l4;
        self.base.overdrive(y, m.saturation, 3.5)
    }
}

/// Odin `DiodeFilter`: diode ladder with coupled stages.
#[derive(Clone, Debug)]
pub struct Diode {
    pub base: FilterBase,
    lpf: [OnePole; 4],
    last_freq: f64,
    k: f64,
    gamma: f64,
    sg: [f64; 4],
}

impl Default for Diode {
    fn default() -> Self {
        Diode { base: FilterBase::default(), lpf: [OnePole::default(); 4], last_freq: -1.0, k: 0.0, gamma: 0.0, sg: [0.0; 4] }
    }
}

impl Diode {
    pub fn set_sample_rate(&mut self, sr: f64) {
        self.base.set_sample_rate(sr);
        self.last_freq = -1.0;
    }
    pub fn reset(&mut self) {
        self.lpf.iter_mut().for_each(|f| f.reset());
    }
    pub fn set_res(&mut self, r: f64) {
        self.k = 16.0 * r;
    }
    pub fn update(&mut self, m: &FilterMods) {
        self.base.update(m);
        if self.last_freq == self.base.freq_modded {
            return;
        }
        self.last_freq = self.base.freq_modded;
        let wd = 2.0 * 3.141_592_653 * self.base.freq_modded;
        let wa = 2.0 * self.base.sr * fast_tan(wd * self.base.one_over_sr * 0.5);
        let g = wa * self.base.one_over_sr / 2.0;
        let g4 = 0.5 * g / (1.0 + g);
        let g3 = 0.5 * g / (1.0 + g - 0.5 * g * g4);
        let g2 = 0.5 * g / (1.0 + g - 0.5 * g * g3);
        let g1 = g / (1.0 + g - g * g2);
        self.gamma = g4 * g3 * g2 * g1;
        self.sg = [g4 * g3 * g2, g4 * g3, g4, 1.0];
        let gg = g / (1.0 + g);
        let l = &mut self.lpf;
        for f in l.iter_mut() {
            f.alpha = gg;
        }
        l[0].beta = 1.0 / (1.0 + g - g * g2);
        l[1].beta = 1.0 / (1.0 + g - 0.5 * g * g3);
        l[2].beta = 1.0 / (1.0 + g - 0.5 * g * g4);
        l[3].beta = 1.0 / (1.0 + g);
        l[0].delta = g;
        l[1].delta = 0.5 * g;
        l[2].delta = 0.5 * g;
        l[3].delta = 0.0;
        l[0].gamma = 1.0 + g1 * g2;
        l[1].gamma = 1.0 + g2 * g3;
        l[2].gamma = 1.0 + g3 * g4;
        l[3].gamma = 1.0;
        l[0].epsilon = g2;
        l[1].epsilon = g3;
        l[2].epsilon = g4;
        l[3].epsilon = 0.0;
        l[0].a0 = 1.0;
        l[1].a0 = 0.5;
        l[2].a0 = 0.5;
        l[3].a0 = 0.5;
    }
    #[inline]
    pub fn tick(&mut self, xn: f64, m: &FilterMods) -> f64 {
        let l = &mut self.lpf;
        l[3].feedback = 0.0;
        l[2].feedback = l[3].feedback_output();
        l[1].feedback = l[2].feedback_output();
        l[0].feedback = l[1].feedback_output();
        let sigma = self.sg[0] * l[0].feedback_output()
            + self.sg[1] * l[1].feedback_output()
            + self.sg[2] * l[2].feedback_output()
            + self.sg[3] * l[3].feedback_output();
        let k = ((self.k + m.res as f64 * 16.0) as f32).clamp(0.0, 16.0) as f64;
        let xn = xn * (1.0 + 0.3 * k as f32) as f64;
        let u = (xn - k * sigma) / (1.0 + k * self.gamma);
        let a = l[0].tick(u);
        let b = l[1].tick(a);
        let c = l[2].tick(b);
        let y = l[3].tick(c);
        self.base.overdrive(y, m.saturation, 3.5)
    }
}

/// Odin `Korg35Filter` (Sallen-Key MS-20 style), lowpass or highpass.
#[derive(Clone, Debug)]
pub struct Korg35 {
    pub base: FilterBase,
    lpf1: OnePole,
    lpf2: OnePole,
    hpf1: OnePole,
    hpf2: OnePole,
    last_freq: f64,
    k: f64,
    k_modded: f64,
    alpha: f64,
    lowpass: bool,
}

impl Default for Korg35 {
    fn default() -> Self {
        let hp = OnePole { lowpass: false, ..OnePole::default() };
        Korg35 {
            base: FilterBase::default(),
            lpf1: OnePole::default(),
            lpf2: OnePole::default(),
            hpf1: hp,
            hpf2: hp,
            last_freq: -1.0,
            k: 0.01,
            k_modded: 0.01,
            alpha: 0.0,
            lowpass: true,
        }
    }
}

impl Korg35 {
    pub fn set_sample_rate(&mut self, sr: f64) {
        self.base.set_sample_rate(sr);
        self.last_freq = -1.0;
    }
    pub fn reset(&mut self) {
        self.lpf1.reset();
        self.lpf2.reset();
        self.hpf1.reset();
        self.hpf2.reset();
    }
    pub fn set_lowpass(&mut self, lp: bool) {
        self.lowpass = lp;
        self.last_freq = -1.0;
    }
    pub fn set_res(&mut self, r: f64) {
        self.k = r * 1.95 + 0.01;
        self.last_freq = -1.0;
    }
    pub fn update(&mut self, m: &FilterMods) {
        self.base.update(m);
        if self.base.freq_modded == self.last_freq && m.res == 0.0 {
            return;
        }
        self.last_freq = self.base.freq_modded;
        let wd = 2.0 * 3.141_592_653 * self.base.freq_modded;
        let wa = 2.0 * self.base.sr * fast_tan(wd * self.base.one_over_sr * 0.5);
        let g = wa * self.base.one_over_sr * 0.5;
        let gg = g / (1.0 + g);
        self.lpf1.alpha = gg;
        self.lpf2.alpha = gg;
        self.hpf1.alpha = gg;
        self.hpf2.alpha = gg;
        self.k_modded = (self.k + m.res as f64 * 2.0).clamp(0.01, 1.96);
        let k = self.k_modded;
        self.alpha = 1.0 / (1.0 - k * gg + k * gg * gg);
        if self.lowpass {
            self.lpf2.beta = (k - k * gg) / (1.0 + g);
            self.hpf1.beta = -1.0 / (1.0 + g);
        } else {
            self.hpf2.beta = -1.0 * gg / (1.0 + g);
            self.lpf1.beta = 1.0 / (1.0 + g);
        }
    }
    #[inline]
    pub fn tick(&mut self, xn: f64, m: &FilterMods) -> f64 {
        let mut y;
        if self.lowpass {
            let y1 = self.lpf1.tick(xn);
            let s35 = self.lpf2.feedback_output() + self.hpf1.feedback_output();
            let u = self.alpha * (y1 + s35);
            y = self.k_modded * self.lpf2.tick(u);
            self.hpf1.tick(y);
        } else {
            let y1 = self.hpf1.tick(xn);
            let s35 = self.hpf2.feedback_output() + self.lpf1.feedback_output();
            let u = self.alpha * (y1 + s35);
            y = self.k_modded * u;
            let h = self.hpf2.tick(y);
            self.lpf1.tick(h);
        }
        y /= self.k_modded;
        self.base.overdrive(y, m.saturation, 3.0)
    }
}

/// Odin `SEMFilter12`: 2-pole state variable with LP-notch-HP transition.
#[derive(Clone, Debug)]
pub struct Sem12 {
    pub base: FilterBase,
    pub transition: f64,
    resonance: f64,
    res_modded: f64,
    alpha: f64,
    alpha0: f64,
    rho: f64,
    last_freq: f64,
    z1: f64,
    z2: f64,
}

impl Default for Sem12 {
    fn default() -> Self {
        Sem12 {
            base: FilterBase::default(),
            transition: -1.0,
            resonance: 0.5,
            res_modded: 0.5,
            alpha: 1.0,
            alpha0: 1.0,
            rho: 1.0,
            last_freq: -1.0,
            z1: 0.0,
            z2: 0.0,
        }
    }
}

impl Sem12 {
    pub fn set_sample_rate(&mut self, sr: f64) {
        self.base.set_sample_rate(sr);
        self.last_freq = -1.0;
    }
    pub fn reset(&mut self) {
        self.z1 = 0.0;
        self.z2 = 0.0;
    }
    pub fn set_res(&mut self, r: f64) {
        self.resonance = 24.5 * r * r * r * r + 0.5;
        self.last_freq = -1.0;
    }
    pub fn update(&mut self, m: &FilterMods) {
        self.base.update(m);
        if self.base.freq_modded == self.last_freq && m.res == 0.0 {
            return;
        }
        self.last_freq = self.base.freq_modded;
        let wd = 2.0 * PI * self.base.freq_modded;
        let wa = 2.0 * self.base.sr * fast_tan(wd * self.base.one_over_sr * 0.5);
        let g = wa * self.base.one_over_sr * 0.5;
        self.res_modded = (self.resonance + m.res as f64 * 24.5).clamp(0.5, 25.0);
        let r = 1.0 / (2.0 * self.res_modded);
        self.alpha0 = 1.0 / (1.0 + 2.0 * r * g + g * g);
        self.alpha = g;
        self.rho = 2.0 * r + g;
    }
    #[inline]
    pub fn tick(&mut self, xn: f64, m: &FilterMods) -> f64 {
        let hpf = self.alpha0 * (xn - self.rho * self.z1 - self.z2);
        let bpf = self.alpha * hpf + self.z1;
        let lpf = self.alpha * bpf + self.z2;
        let r = 1.0 / (2.0 * self.res_modded);
        let bsf = xn - 2.0 * r * bpf;
        self.z1 = self.alpha * hpf + bpf;
        self.z2 = self.alpha * bpf + lpf;
        let t = ((self.transition as f32) + m.transition * 2.0).clamp(-1.0, 1.0) as f64;
        if t < 0.0 {
            (1.0 + t) * bsf - t * lpf
        } else {
            t * hpf + (1.0 - t) * bsf
        }
    }
}

pub const COMB_FC_MIN: f32 = 40.0;
pub const COMB_BUFFER_LENGTH: usize = (192_000.0 / 40.0 * 1.1) as usize;

/// Odin `CombFilter` (also the base of its flanger).
#[derive(Clone, Debug)]
pub struct Comb {
    pub midi_note: i32,
    pub midi_velocity: i32,
    pub kbd_amount: f32,
    pub vel_amount: f32,
    pub env_amount: f32,
    pub env_value: f32,
    pub fb_low: f32,
    pub fb_high: f32,
    buf: [f32; COMB_BUFFER_LENGTH],
    w: usize,
    positive: f32,
    reset_smoothing: bool,
    delay_control: f64,
    delay_smooth: f64,
    pub feedback: f32,
    sr: f32,
    dc: DcBlocker,
}

impl Default for Comb {
    fn default() -> Self {
        Comb {
            midi_note: 0,
            midi_velocity: 0,
            kbd_amount: 0.0,
            vel_amount: 0.0,
            env_amount: 0.0,
            env_value: 0.0,
            fb_low: 0.0,
            fb_high: 1.0,
            buf: [0.0; COMB_BUFFER_LENGTH],
            w: 0,
            positive: 1.0,
            reset_smoothing: false,
            delay_control: 1.0 / 2000.0,
            delay_smooth: 1.0 / 2000.0,
            feedback: 0.0,
            sr: 48_000.0,
            dc: DcBlocker::default(),
        }
    }
}

impl Comb {
    pub fn set_sample_rate(&mut self, sr: f32) {
        self.sr = sr;
        self.dc.set_sample_rate(sr);
    }
    pub fn set_positive(&mut self, p: bool) {
        self.positive = if p { 1.0 } else { -1.0 };
    }
    pub fn set_freq(&mut self, f: f32) {
        self.delay_control = 1.0 / f.max(COMB_FC_MIN) as f64;
    }
    /// Set delay time directly in seconds (flanger).
    pub fn set_delay_time(&mut self, t: f64) {
        self.delay_control = t;
    }
    pub fn reset(&mut self) {
        self.w = 0;
        self.buf.fill(0.0);
        self.dc.reset();
        self.delay_smooth = self.delay_control;
        self.reset_smoothing = true;
    }
    #[inline]
    pub fn tick(&mut self, input: f32, m: &FilterMods) -> f32 {
        if self.reset_smoothing {
            self.delay_smooth = self.delay_control;
            self.reset_smoothing = false;
        }
        self.delay_smooth = (self.delay_smooth - self.delay_control) * 0.999 + self.delay_control;
        let mut d = self.delay_smooth as f32;
        if m.freq + self.vel_amount + m.vel + self.env_amount + m.env != 0.0 || self.kbd_amount + m.kbd != 0.0 {
            d *= odin_pitch_shift(
                ((-m.freq) - self.env_value * (self.env_amount + m.env)
                    - (self.vel_amount + m.vel) * self.midi_velocity as f32 / 127.0)
                    * 48.0
                    - self.midi_note as f32 * (self.kbd_amount + m.kbd),
            ) as f32;
        }
        d = d.min(1.0 / COMB_FC_MIN);
        let ri = self.w as f32 - d * self.sr;
        let mut t = libm::floorf(ri) as i64;
        let mut n = t + 1;
        let frac = ri - t as f32;
        let len = COMB_BUFFER_LENGTH as i64;
        while t < 0 {
            t += len;
        }
        while n < 0 {
            n += len;
        }
        while n >= len {
            n -= len;
        }
        let out = (1.0 - frac) * self.buf[t as usize] + frac * self.buf[n as usize];
        let fb = (self.feedback + m.res).clamp(self.fb_low, self.fb_high);
        self.buf[self.w] = input + out * fb * self.positive;
        self.w += 1;
        if self.w >= COMB_BUFFER_LENGTH {
            self.w = 0;
        }
        let ret = (input + out) * 0.5;
        self.dc.tick(ret as f64);
        ret
    }
}

const RESONATOR_GAIN: f64 = 0.08;

/// Odin `BiquadResonator`.
#[derive(Clone, Copy, Debug)]
pub struct Resonator {
    a1: f64,
    a2: f64,
    z1: f64,
    z2: f64,
    radius: f64,
    freq: f64,
    one_over_sr: f64,
}

impl Default for Resonator {
    fn default() -> Self {
        Resonator { a1: 0.0, a2: 0.0, z1: 0.0, z2: 0.0, radius: 0.996, freq: 2000.0, one_over_sr: 1.0 / 48_000.0 }
    }
}

impl Resonator {
    pub fn set_sample_rate(&mut self, sr: f32) {
        self.one_over_sr = 1.0 / sr as f64;
        self.recalc();
    }
    pub fn set_frequency(&mut self, f: f32) {
        self.freq = f as f64;
        self.recalc();
    }
    fn recalc(&mut self) {
        self.a1 = -2.0 * self.radius * fast_cos(2.0 * PI * self.freq * self.one_over_sr);
        self.a2 = self.radius * self.radius;
    }
    pub fn reset(&mut self) {
        self.z1 = 0.0;
        self.z2 = 0.0;
    }
    #[inline]
    pub fn tick(&mut self, x: f64) -> f64 {
        let left = x - self.z2 * self.a2 - self.z1 * self.a1;
        let out = -RESONATOR_GAIN * self.z2 + RESONATOR_GAIN * left;
        self.z2 = self.z1;
        self.z1 = left;
        out
    }
}

const FORMANTS: [[f32; 2]; 8] = [
    [1000.0, 1400.0], // A
    [500.0, 2300.0],  // E
    [320.0, 3200.0],  // I
    [500.0, 1000.0],  // O
    [320.0, 800.0],   // U
    [700.0, 1800.0],  // Ä
    [500.0, 1500.0],  // Ö
    [320.0, 1650.0],  // Ü
];

/// Odin `FormantFilter`: two resonators gliding between vowels on parabolas.
#[derive(Clone, Debug)]
pub struct Formant {
    pub base: FilterBase,
    pub transition: f32,
    left: usize,
    right: usize,
    p: [f32; 6],
    gain_comp: f32,
    r1: Resonator,
    r2: Resonator,
}

impl Default for Formant {
    fn default() -> Self {
        let mut f = Formant {
            base: FilterBase::default(),
            transition: 0.0,
            left: 0,
            right: 1,
            p: [0.0; 6],
            gain_comp: 1.0,
            r1: Resonator::default(),
            r2: Resonator::default(),
        };
        f.update_parabolas();
        f
    }
}

impl Formant {
    pub fn set_sample_rate(&mut self, sr: f32) {
        self.base.set_sample_rate(sr as f64);
        self.r1.set_sample_rate(sr);
        self.r2.set_sample_rate(sr);
        let (m, b) = if sr < 88_200.0 {
            let m = -11.0 / 44_100.0;
            (m, -44_100.0 * m)
        } else {
            let m = (-18.0 - -11.0) / (192_600.0 - 88_200.0);
            (m, -11.0 - 88_200.0 * m)
        };
        self.gain_comp = db_to_gain(m * sr + b);
    }
    pub fn reset(&mut self) {
        self.r1.reset();
        self.r2.reset();
    }
    pub fn set_vowels(&mut self, left: usize, right: usize) {
        self.left = left.min(7);
        self.right = right.min(7);
        self.update_parabolas();
    }
    fn update_parabolas(&mut self) {
        for i in 0..2 {
            let f0 = FORMANTS[self.left][i];
            let f1 = FORMANTS[self.right][i];
            let f2 = f0 * libm::powf(f1 / f0, 0.5);
            self.p[i * 3] = 2.0 * f1 - 4.0 * f2 + 2.0 * f0;
            self.p[i * 3 + 1] = 4.0 * f2 - 3.0 * f0 - f1;
            self.p[i * 3 + 2] = f0;
        }
    }
    pub fn update(&mut self, m: &FilterMods) {
        let b = &self.base;
        let vel = (b.vel_amount + m.vel).max(0.0);
        let t = (self.transition + m.transition + vel * b.midi_velocity as f32 / 127.0 + (b.env_amount + m.env) * b.env_value)
            .clamp(0.0, 1.0);
        let p = &self.p;
        self.r1.set_frequency(p[0] * t * t + p[1] * t + p[2]);
        self.r2.set_frequency(p[3] * t * t + p[4] * t + p[5]);
    }
    #[inline]
    pub fn tick(&mut self, x: f64) -> f64 {
        let out = self.r1.tick(self.r2.tick(x));
        out * self.gain_comp as f64 * 0.35
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn rms_through<F: FnMut(f64) -> f64>(freq: f64, sr: f64, mut f: F) -> f64 {
        let mut acc = 0.0;
        let n = (sr * 0.5) as usize;
        for i in 0..n {
            let y = f(libm::sin(2.0 * PI * freq * i as f64 / sr));
            if i > n / 2 {
                acc += y * y;
            }
        }
        libm::sqrt(acc / (n / 2) as f64)
    }

    #[test]
    fn ladder_lowpass_attenuates_highs() {
        let m = FilterMods::default();
        let mut lo = Ladder::default();
        lo.set_sample_rate(48_000.0);
        lo.base.freq_base = 500.0;
        lo.update(&m);
        let low = rms_through(100.0, 48_000.0, |x| lo.tick(x, &m));
        let mut hi = Ladder::default();
        hi.set_sample_rate(48_000.0);
        hi.base.freq_base = 500.0;
        hi.update(&m);
        let high = rms_through(8_000.0, 48_000.0, |x| hi.tick(x, &m));
        assert!(low > 0.5 && high < 0.01, "low {low} high {high}");
    }

    #[test]
    fn diode_and_korg_are_stable_at_full_resonance() {
        let m = FilterMods::default();
        let mut d = Diode::default();
        d.set_sample_rate(44_100.0);
        d.set_res(1.0);
        d.base.freq_base = 2_000.0;
        d.update(&m);
        let mut k = Korg35::default();
        k.set_sample_rate(44_100.0);
        k.set_res(1.0);
        k.base.freq_base = 2_000.0;
        k.update(&m);
        for i in 0..44_100 {
            let x = if i < 10 { 1.0 } else { 0.0 };
            assert!(d.tick(x, &m).abs() < 50.0);
            assert!(k.tick(x, &m).abs() < 50.0);
        }
    }
}

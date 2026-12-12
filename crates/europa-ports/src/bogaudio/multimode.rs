// SPDX-License-Identifier: GPL-3.0-or-later
//! Bogaudio `MultimodeFilter` (Butterworth / Chebyshev LP, HP, BP, BR up to 16 poles), with the
//! Rack SIMD `Biquad4` cascade (Copyright (C) 2021 Matt Demanett, GPL-3.0-or-later).
//!
//! The complex arithmetic follows what GCC/libstdc++/glibc do for `std::complex<float>`:
//! float multiply, float divide evaluated in double (`__divsc3`), glibc `csqrtf` and `hypotf`.

use core::f64::consts::PI;
use core::ops::{Add, Mul, Neg, Sub};

use super::dsp::powf;

// ------------------------------------------------------------------------------------------------
// complex<float>

#[derive(Clone, Copy, Debug, Default, PartialEq)]
pub struct C32 {
    pub re: f32,
    pub im: f32,
}

#[inline]
fn c(re: f32, im: f32) -> C32 {
    C32 { re, im }
}

impl Add for C32 {
    type Output = C32;
    fn add(self, o: C32) -> C32 {
        c(self.re + o.re, self.im + o.im)
    }
}
impl Sub for C32 {
    type Output = C32;
    fn sub(self, o: C32) -> C32 {
        c(self.re - o.re, self.im - o.im)
    }
}
impl Neg for C32 {
    type Output = C32;
    fn neg(self) -> C32 {
        c(-self.re, -self.im)
    }
}
impl Mul for C32 {
    type Output = C32;
    fn mul(self, o: C32) -> C32 {
        c(self.re * o.re - self.im * o.im, self.re * o.im + self.im * o.re)
    }
}
impl C32 {
    #[inline]
    fn scale(self, k: f32) -> C32 {
        c(self.re * k, self.im * k)
    }
    #[inline]
    fn sub_re(self, k: f32) -> C32 {
        c(self.re - k, self.im)
    }
    #[inline]
    fn conj(self) -> C32 {
        c(self.re, -self.im)
    }
    /// `__divsc3` (GCC >= 12): naive formula in double.
    fn div(self, o: C32) -> C32 {
        let (a, b, cc, d) = (self.re as f64, self.im as f64, o.re as f64, o.im as f64);
        let denom = cc * cc + d * d;
        c(((a * cc + b * d) / denom) as f32, ((b * cc - a * d) / denom) as f32)
    }
    fn abs(self) -> f32 {
        hypotf(self.re, self.im)
    }
    /// glibc `csqrtf` for finite input.
    fn sqrt(self) -> C32 {
        let (re, im) = (self.re, self.im);
        if im == 0.0 {
            if re < 0.0 {
                return c(0.0, libm::copysignf(libm::sqrtf(-re), im));
            }
            return c(libm::fabsf(libm::sqrtf(re)), libm::copysignf(0.0, im));
        }
        if re == 0.0 {
            let r = if libm::fabsf(im) >= 2.0 * f32::MIN_POSITIVE {
                libm::sqrtf(0.5 * libm::fabsf(im))
            } else {
                0.5 * libm::sqrtf(2.0 * libm::fabsf(im))
            };
            return c(r, libm::copysignf(r, im));
        }
        let (mut x, mut y) = (re, im);
        let mut scale = 0i32;
        if libm::fabsf(x) > f32::MAX / 4.0 {
            scale = 1;
            x = libm::scalbnf(x, -2);
            y = libm::scalbnf(y, -2);
        } else if libm::fabsf(y) > f32::MAX / 4.0 {
            scale = 1;
            if libm::fabsf(x) >= 4.0 * f32::MIN_POSITIVE {
                x = libm::scalbnf(x, -2);
            } else {
                x = 0.0;
            }
            y = libm::scalbnf(y, -2);
        } else if libm::fabsf(x) < 2.0 * f32::MIN_POSITIVE && libm::fabsf(y) < 2.0 * f32::MIN_POSITIVE {
            scale = -((f32::MANTISSA_DIGITS as i32 + 1) / 2);
            x = libm::scalbnf(x, -2 * scale);
            y = libm::scalbnf(y, -2 * scale);
        }
        let d = hypotf(x, y);
        let (r, s);
        if x > 0.0 {
            r = libm::sqrtf(0.5 * (d + x));
            if scale == 1 && libm::fabsf(y) < 1.0 {
                let s0 = y / r;
                let rr = libm::scalbnf(r, scale);
                return c(rr, libm::copysignf(s0, im));
            }
            s = 0.5 * (y / r);
        } else {
            s = libm::sqrtf(0.5 * (d - x));
            if scale == 1 && libm::fabsf(y) < 1.0 {
                let r0 = libm::fabsf(y / s);
                let ss = libm::scalbnf(s, scale);
                return c(r0, libm::copysignf(ss, im));
            }
            r = libm::fabsf(0.5 * (y / s));
        }
        let (r, s) = if scale != 0 { (libm::scalbnf(r, scale), libm::scalbnf(s, scale)) } else { (r, s) };
        c(r, libm::copysignf(s, im))
    }
}

/// glibc `hypotf` (computed in double).
#[inline]
fn hypotf(x: f32, y: f32) -> f32 {
    let (dx, dy) = (x as f64, y as f64);
    libm::sqrt(dx * dx + dy * dy) as f32
}

// ------------------------------------------------------------------------------------------------
// Biquad4 / BiquadBank (RACK_SIMD layout)

#[derive(Clone, Copy, Debug, Default)]
pub struct Biquad4 {
    a0: [f32; 4],
    a1: [f32; 4],
    a2: [f32; 4],
    b1: [f32; 4],
    b2: [f32; 4],
    x: [[f32; 4]; 3],
    y: [[f32; 4]; 3],
    disable: bool,
    output_index: usize,
}

impl Biquad4 {
    fn new() -> Self {
        Biquad4 { output_index: 3, ..Default::default() }
    }
    fn set_params(&mut self, i: usize, a0: f32, a1: f32, a2: f32, b0: f32, b1: f32, b2: f32) {
        let ib0 = (1.0 / b0 as f64) as f32;
        self.a0[i] = a0 * ib0;
        self.a1[i] = a1 * ib0;
        self.a2[i] = a2 * ib0;
        self.b1[i] = b1 * ib0;
        self.b2[i] = b2 * ib0;
    }
    fn reset(&mut self) {
        self.x = [[0.0; 4]; 3];
        self.y = [[0.0; 4]; 3];
    }
    fn set_n(&mut self, n: usize, min_delay: bool) {
        for i in n..4 {
            self.set_params(i, 1.0, 0.0, 0.0, 1.0, 0.0, 0.0);
        }
        self.output_index = if min_delay { n - 1 } else { 3 };
    }
    #[inline]
    fn next(&mut self, sample: f32) -> f32 {
        if self.disable {
            return sample;
        }
        self.x[2] = self.x[1];
        self.x[1] = self.x[0];
        self.x[0] = [sample, self.y[0][0], self.y[0][1], self.y[0][2]];
        self.y[2] = self.y[1];
        self.y[1] = self.y[0];
        let mut y0 = [0.0f32; 4];
        for l in 0..4 {
            y0[l] = ((self.a0[l] * self.x[0][l]) + (self.a1[l] * self.x[1][l]) + (self.a2[l] * self.x[2][l])) - ((self.b1[l] * self.y[1][l]) + (self.b2[l] * self.y[2][l]));
        }
        self.y[0] = y0;
        y0[self.output_index]
    }
}

/// `BiquadBank<float, N>` for N = 4, 8 or 16 (N/4 `Biquad4`s).
#[derive(Clone, Debug)]
pub struct BiquadBank<const Q: usize> {
    b: [Biquad4; Q],
}

impl<const Q: usize> BiquadBank<Q> {
    fn new() -> Self {
        BiquadBank { b: [Biquad4::new(); Q] }
    }
    fn set_params(&mut self, i: usize, a0: f32, a1: f32, a2: f32, b0: f32, b1: f32, b2: f32) {
        self.b[i / 4].set_params(i % 4, a0, a1, a2, b0, b1, b2);
    }
    pub fn reset(&mut self) {
        for b in self.b.iter_mut() {
            b.reset();
        }
    }
    fn set_n(&mut self, n: usize, min_delay: bool) {
        if Q == 1 {
            self.b[0].set_n(n, min_delay);
            return;
        }
        for i in 0..n / 4 {
            self.b[i].set_n(4, false);
        }
        if n % 4 != 0 {
            self.b[n / 4].set_n(n % 4, min_delay);
        }
        for i in 0..Q {
            self.b[i].disable = 4 * i >= n;
        }
    }
    #[inline]
    fn next(&mut self, mut sample: f32) -> f32 {
        for b in self.b.iter_mut() {
            sample = b.next(sample);
        }
        sample
    }
}

// ------------------------------------------------------------------------------------------------
// MultimodeDesigner / MultimodeBase

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum FilterType {
    Unknown,
    Butterworth,
    Chebyshev,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Mode {
    Unknown,
    Lowpass,
    Highpass,
    Bandpass,
    Bandreject,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum BandwidthMode {
    Unknown,
    Linear,
    Pitch,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum DelayMode {
    Unknown,
    Fixed,
    Minimum,
}

pub const MIN_FREQUENCY: f32 = 3.0;
pub const MAX_FREQUENCY: f32 = 21000.0;
pub const MIN_QBW: f32 = 0.0;
pub const MIN_BW_LINEAR: f32 = 10.0;
pub const MAX_BW_LINEAR: f32 = 5000.0;
pub const MIN_BW_PITCH: f32 = 1.0 / (1.0 * 12.0 * 100.0 / 25.0);
pub const MAX_BW_PITCH: f32 = 2.0;

#[derive(Clone, Copy, Debug, Default)]
struct Pole {
    p: C32,
    x: f32,
    y: f32,
    pc: C32,
    p2: C32,
    i2p: C32,
    i2pc: C32,
    r: f32,
}

impl Pole {
    fn new(re: f32, im: f32, x: f32, y: f32) -> Self {
        let p = c(re, im);
        let pc = p.conj();
        Pole { p, x, y, pc, p2: p * p, i2p: c(1.0, 0.0).div(p.scale(2.0)), i2pc: c(1.0, 0.0).div(pc.scale(2.0)), r: p.abs() }
    }
}

/// `MultimodeBase<N>`: designer + biquad bank + output gain. `Q` = N / 4.
#[derive(Clone, Debug)]
pub struct MultimodeFilter<const Q: usize> {
    sample_rate: f32,
    half_2pi_st: f32,
    ftype: FilterType,
    mode: Mode,
    n_poles: i32,
    frequency: f32,
    qbw: f32,
    bandwidth_mode: BandwidthMode,
    delay_mode: DelayMode,
    poles: [Pole; 8],
    n_biquads: usize,
    biquads: BiquadBank<Q>,
    out_gain: f32,
}

pub type MultimodeFilter4 = MultimodeFilter<1>;
pub type MultimodeFilter8 = MultimodeFilter<2>;
pub type MultimodeFilter16 = MultimodeFilter<4>;

impl<const Q: usize> Default for MultimodeFilter<Q> {
    fn default() -> Self {
        MultimodeFilter {
            sample_rate: 44100.0,
            half_2pi_st: 0.0,
            ftype: FilterType::Unknown,
            mode: Mode::Unknown,
            n_poles: 0,
            frequency: -1.0,
            qbw: -1.0,
            bandwidth_mode: BandwidthMode::Unknown,
            delay_mode: DelayMode::Unknown,
            poles: [Pole::default(); 8],
            n_biquads: 0,
            biquads: BiquadBank::new(),
            out_gain: 1.0,
        }
    }
}

impl<const Q: usize> MultimodeFilter<Q> {
    pub fn effective_minimum_frequency(&self) -> f32 {
        MIN_FREQUENCY * libm::fmaxf(1.0, libm::roundf(self.sample_rate / 44100.0))
    }
    #[inline]
    pub fn next(&mut self, sample: f32) -> f32 {
        self.out_gain * self.biquads.next(sample)
    }
    pub fn reset(&mut self) {
        self.biquads.reset();
    }

    #[allow(clippy::too_many_arguments)]
    pub fn set_params(&mut self, sample_rate: f32, ftype: FilterType, poles: i32, mode: Mode, frequency: f32, qbw: f32, bwm: BandwidthMode, dm: DelayMode) {
        let mut frequency = libm::fmaxf(frequency, self.effective_minimum_frequency());
        frequency = libm::fminf(frequency, 0.49 * sample_rate);
        let repole = self.ftype != ftype || self.mode != mode || self.n_poles != poles || (ftype == FilterType::Chebyshev && (mode == Mode::Lowpass || mode == Mode::Highpass) && self.qbw != qbw);
        let redesign = repole || self.frequency != frequency || self.qbw != qbw || self.sample_rate != sample_rate || self.bandwidth_mode != bwm || self.delay_mode != dm;
        self.sample_rate = sample_rate;
        self.half_2pi_st = (PI * (1.0 / sample_rate) as f64) as f32;
        self.ftype = ftype;
        self.n_poles = poles;
        self.mode = mode;
        self.frequency = frequency;
        self.qbw = qbw;
        self.bandwidth_mode = bwm;
        self.delay_mode = dm;
        let n = poles;

        if repole {
            let np = (n / 2 + (n % 2 == 1) as i32) as usize;
            match ftype {
                FilterType::Butterworth => {
                    let mut j = np as i32 - 1;
                    for k in 1..=np as i32 {
                        let a = (((2 * k + n - 1) as f32 as f64 * PI) / (2 * n) as f32 as f64) as f32;
                        let re = cosf32(a);
                        let im = sinf32(a);
                        self.poles[j as usize] = Pole::new(-re, im, re + re, re * re + im * im);
                        j -= 1;
                    }
                    self.out_gain = 1.0;
                }
                FilterType::Chebyshev => {
                    let mut ripple: f32 = 3.0;
                    if mode == Mode::Lowpass || mode == Mode::Highpass {
                        ripple += libm::fmaxf(0.0, 6.0 * qbw);
                    }
                    let mut e = ripple / 10.0;
                    e = powf(10.0, e);
                    e -= 1.0;
                    e = libm::sqrtf(e);
                    let ef = (libm::asinh((1.0 / e) as f64) as f32) / n as f32;
                    let efr = -(libm::sinh(ef as f64) as f32);
                    let efi = libm::cosh(ef as f64) as f32;
                    let mut j = np as i32 - 1;
                    for k in 1..=np as i32 {
                        let a = (((2 * k - 1) as f32 as f64 * PI) / (2 * n) as f32 as f64) as f32;
                        let re = efr * sinf32(a);
                        let im = efi * cosf32(a);
                        self.poles[j as usize] = Pole::new(-re, im, re + re, re * re + im * im);
                        j -= 1;
                    }
                    self.out_gain = (1.0 / (e as f64 * libm::pow(2.0, (n - 1) as f32 as f64))) as f32;
                }
                FilterType::Unknown => {}
            }
        }

        if !redesign {
            return;
        }
        let min_delay = self.delay_mode == DelayMode::Minimum;
        match self.mode {
            Mode::Lowpass | Mode::Highpass => {
                self.n_biquads = (n / 2 + n % 2) as usize;
                self.biquads.set_n(self.n_biquads, min_delay);
                let iq: f32 = 0.8 - 0.6 * self.qbw;
                let wa = tanf32(self.frequency * self.half_2pi_st);
                let wa2 = wa * wa;
                let mut ni = 0usize;
                let mut nb = self.n_biquads;
                if self.mode == Mode::Lowpass {
                    if n % 2 == 1 {
                        ni += 1;
                        nb -= 1;
                        let wap = wa * self.poles[0].p.re;
                        self.biquads.set_params(0, wa, wa, 0.0, wap + 1.0, wap - 1.0, 0.0);
                    }
                    let (a0, a1, a2) = (wa2, wa2 + wa2, wa2);
                    for i in 0..nb {
                        let pole = self.poles[ni + i];
                        let ywa2 = pole.y * wa2;
                        let ywa21 = ywa2 + 1.0;
                        let x = (((i == nb / 2) as u8 as f32 * (iq - 1.0)) + 1.0) * pole.x;
                        let xwa = x * wa;
                        let b0 = ywa21 - xwa;
                        let b1 = -2.0 + (ywa2 + ywa2);
                        let b2 = ywa21 + xwa;
                        self.biquads.set_params(ni + i, a0, a1, a2, b0, b1, b2);
                    }
                } else {
                    if n % 2 == 1 {
                        ni += 1;
                        nb -= 1;
                        let rp = self.poles[0].p.re;
                        self.biquads.set_params(0, 1.0, -1.0, 0.0, wa + rp, wa - rp, 0.0);
                    }
                    let (a0, a1, a2) = (1.0f32, -2.0f32, 1.0f32);
                    for i in 0..nb {
                        let pole = self.poles[ni + i];
                        let wa2y = wa2 + pole.y;
                        let x = (((i == nb / 2) as u8 as f32 * (iq - 1.0)) + 1.0) * pole.x;
                        let xwa = x * wa;
                        let b0 = wa2y - xwa;
                        let b1 = (wa2 + wa2) - (pole.y + pole.y);
                        let b2 = wa2y + xwa;
                        self.biquads.set_params(ni + i, a0, a1, a2, b0, b1, b2);
                    }
                }
            }
            Mode::Bandpass | Mode::Bandreject => {
                self.n_biquads = (((n / 2) * 2) + (n % 2)) as usize;
                self.biquads.set_n(self.n_biquads, min_delay);
                let f = self.frequency;
                let (wdl, wdh) = match self.bandwidth_mode {
                    BandwidthMode::Linear => {
                        let bw = libm::fmaxf(MIN_BW_LINEAR, MAX_BW_LINEAR * self.qbw);
                        let wdl = libm::fmaxf(MIN_FREQUENCY, f - 0.5 * bw);
                        let wdh = libm::fminf(MAX_FREQUENCY, libm::fmaxf(wdl + 10.0, f + 0.5 * bw));
                        (wdl, wdh)
                    }
                    _ => {
                        let bw = libm::fmaxf(MIN_BW_PITCH, MAX_BW_PITCH * self.qbw);
                        let wdl = libm::fmaxf(MIN_FREQUENCY, powf(2.0, -bw) * f);
                        let wdh = libm::fminf(MAX_FREQUENCY, libm::fmaxf(wdl + 10.0, powf(2.0, bw) * f));
                        (wdl, wdh)
                    }
                };
                let wal = tanf32(wdl * self.half_2pi_st);
                let wah = tanf32(wdh * self.half_2pi_st);
                let w = wah - wal;
                let w2 = w * w;
                let w02 = wah * wal;
                let mut ni = 0usize;
                let mut nb = self.n_biquads;
                if self.mode == Mode::Bandpass {
                    let (a0, a1, a2) = (w, 0.0f32, -w);
                    if n % 2 == 1 {
                        ni += 1;
                        nb -= 1;
                        let wp = w * self.poles[0].p.re;
                        self.biquads.set_params(0, a0, a1, a2, 1.0 + wp + w02, -2.0 + (w02 + w02), 1.0 - wp + w02);
                    }
                    let mut i = 0;
                    while i < nb {
                        let pole = self.poles[ni + i / 2];
                        let x = pole.p2.scale(w2).sub_re(4.0 * w02).sqrt();
                        let xc = x.conj();
                        let wp = pole.p.scale(w);
                        let wpc = pole.pc.scale(w);
                        let y1 = (x - wp).scale(0.5);
                        let y1c = (xc - wpc).scale(0.5);
                        let y2 = (-x - wp).scale(0.5);
                        let y2c = (-xc - wpc).scale(0.5);
                        let cf1a = -(y1 + y1c);
                        let cf2a = y1 * y1c;
                        let cf1b = -(y2 + y2c);
                        let cf2b = y2 * y2c;
                        let (f1a, f1b, f2a, f2b) = (cf1a.re, cf1b.re, cf2a.re, cf2b.re);
                        self.biquads.set_params(ni + i, a0, a1, a2, 1.0 + f1a + f2a, -2.0 + (f2a + f2a), 1.0 - f1a + f2a);
                        self.biquads.set_params(ni + i + 1, a0, a1, a2, 1.0 + f1b + f2b, -2.0 + (f2b + f2b), 1.0 - f1b + f2b);
                        i += 2;
                    }
                } else {
                    let a0 = 1.0 + w02;
                    let a1 = -2.0 + (w02 + w02);
                    let a2 = a0;
                    if n % 2 == 1 {
                        ni += 1;
                        nb -= 1;
                        let rp = self.poles[0].p.re;
                        let rpw02 = rp * w02;
                        self.biquads.set_params(0, a0, a1, a2, rp + w + rpw02, -2.0 * rp + (rpw02 + rpw02), rp - w + rpw02);
                    }
                    let mut i = 0;
                    while i < nb {
                        let pole = self.poles[ni + i / 2];
                        let mut x = pole.p2.scale(-4.0 * w02);
                        x = c(x.re + w2, x.im);
                        x = x.sqrt();
                        let xc = x.conj();
                        let y1 = x.sub_re(w) * pole.i2p;
                        let y1c = xc.sub_re(w) * pole.i2pc;
                        let y2 = (-x).sub_re(w) * pole.i2p;
                        let y2c = (-xc).sub_re(w) * pole.i2pc;
                        let r = pole.r;
                        let cf1a = -((y1 + y1c).scale(r));
                        let cf2a = y1.scale(r) * y1c;
                        let cf1b = -((y2 + y2c).scale(r));
                        let cf2b = y2.scale(r) * y2c;
                        let (f1a, f1b, f2a, f2b) = (cf1a.re, cf1b.re, cf2a.re, cf2b.re);
                        self.biquads.set_params(ni + i, a0, a1, a2, r + f1a + f2a, -2.0 * r + (f2a + f2a), r - f1a + f2a);
                        self.biquads.set_params(ni + i + 1, a0, a1, a2, r + f1b + f2b, -2.0 * r + (f2b + f2b), r - f1b + f2b);
                        i += 2;
                    }
                }
            }
            Mode::Unknown => {}
        }
    }
}

#[inline]
fn cosf32(x: f32) -> f32 {
    libm::cos(x as f64) as f32
}
#[inline]
fn sinf32(x: f32) -> f32 {
    libm::sin(x as f64) as f32
}
#[inline]
fn tanf32(x: f32) -> f32 {
    libm::tan(x as f64) as f32
}

// ------------------------------------------------------------------------------------------------
// VCF module

use alloc::boxed::Box;
use alloc::vec::Vec;

use super::base::{BgImpl, Ctx};
use super::dsp::{self, SlewLimiter};
use super::origin;
use crate::rack::{ModuleIo, ModuleSpec, ParamSpec, ProcessArgs};

pub static VCF_SPEC: ModuleSpec = ModuleSpec {
    id: "europa.meridian.vcf",
    name: "Meridian Multimode VCF",
    family: "Meridian",
    description: "Butterworth lowpass / highpass / bandpass / band-reject filter with 1-12 pole slope",
    tags: &["filter", "vcf", "poly"],
    hp: 10,
    params: &[
        ParamSpec::knob("Center/cutoff frequency", 0.0, 1.0, 0.22361),
        ParamSpec::knob("Frequency CV attenuation", -1.0, 1.0, 0.0).unit("%", 0.0, 100.0, 0.0),
        ParamSpec::knob("FM", 0.0, 1.0, 0.0).unit("%", 0.0, 100.0, 0.0),
        ParamSpec::knob("Resonance / bandwidth", 0.0, 1.0, 0.0).unit("%", 0.0, 100.0, 0.0),
        ParamSpec::switch("Mode", 0.0, 3.0, 0.0, &["Lowpass", "Highpass", "Bandpass", "Band reject"]).snapped(),
        ParamSpec::knob("Slope", 0.0, 1.0, 0.522233),
    ],
    inputs: &["Cutoff CV", "Frequency modulation", "Pitch (1V/octave)", "Signal", "Resonance CV", "Slope CV"],
    outputs: &["Signal"],
    lights: 0,
    origin: origin("Bogaudio-VCF"),
};

const VCF_MAX_FREQUENCY: f32 = 20000.0;
const N_FILTERS: usize = 12;

struct VcfEngine {
    filters: Vec<MultimodeFilter16>,
    gains: [f32; N_FILTERS],
    gain_sls: [SlewLimiter; N_FILTERS],
    sample_rate: f32,
    frequency_sl: SlewLimiter,
    final_hp: MultimodeFilter4,
}

impl VcfEngine {
    fn new(sr: f32) -> Self {
        let mut e = VcfEngine {
            filters: (0..N_FILTERS).map(|_| MultimodeFilter16::default()).collect(),
            gains: [0.0; N_FILTERS],
            gain_sls: [SlewLimiter::default(); N_FILTERS],
            sample_rate: sr,
            frequency_sl: SlewLimiter::default(),
            final_hp: MultimodeFilter4::default(),
        };
        e.sample_rate_change(sr);
        e
    }
    fn sample_rate_change(&mut self, sr: f32) {
        self.sample_rate = sr;
        self.frequency_sl.set_params(sr, 0.5, dsp::frequency_to_semitone(VCF_MAX_FREQUENCY - MIN_FREQUENCY));
        self.final_hp.set_params(sr, FilterType::Butterworth, 2, Mode::Highpass, 80.0, MIN_QBW, BandwidthMode::Linear, DelayMode::Minimum);
        for s in self.gain_sls.iter_mut() {
            s.set_params(sr, 50.0, 1.0);
        }
    }
    fn reset(&mut self) {
        for f in self.filters.iter_mut() {
            f.reset();
        }
    }
    fn set_params(&mut self, mut slope: f32, mode: Mode, frequency: f32, qbw: f32, bwm: BandwidthMode) {
        let st = self.frequency_sl.next(dsp::frequency_to_semitone(frequency));
        let frequency = dsp::clamp(dsp::semitone_to_frequency(st), MIN_FREQUENCY, VCF_MAX_FREQUENCY);
        self.gains = [0.0; N_FILTERS];
        let i;
        let mut j: Option<usize> = None;
        if slope >= 1.0 {
            i = N_FILTERS - 1;
            self.gains[i] = 1.0;
        } else {
            slope *= (N_FILTERS - 1) as f32;
            let r = libm::fmodf(slope, 1.0);
            i = dsp::f2i32(slope) as usize;
            self.gains[i] = 1.0 - r;
            j = Some(i + 1);
            self.gains[i + 1] = r;
        }
        let sr = self.sample_rate;
        self.filters[i].set_params(sr, FilterType::Butterworth, i as i32 + 1, mode, frequency, qbw, bwm, DelayMode::Fixed);
        if let Some(j) = j {
            self.filters[j].set_params(sr, FilterType::Butterworth, j as i32 + 1, mode, frequency, qbw, bwm, DelayMode::Fixed);
        }
    }
    fn next(&mut self, sample: f32) -> f32 {
        let mut out = 0.0f32;
        for i in 0..N_FILTERS {
            let g = self.gain_sls[i].next(self.gains[i]);
            if g > 0.0 {
                out += g * self.filters[i].next(sample);
            }
        }
        self.final_hp.next(out)
    }
}

pub struct VcfM {
    mode: Mode,
    pub bandwidth_mode: BandwidthMode,
    engines: Vec<Option<Box<VcfEngine>>>,
}

impl Default for VcfM {
    fn default() -> Self {
        VcfM { mode: Mode::Unknown, bandwidth_mode: BandwidthMode::Pitch, engines: Vec::new() }
    }
}

impl BgImpl for VcfM {
    fn spec(&self) -> &'static ModuleSpec {
        &VCF_SPEC
    }
    fn bypass_routes(&self) -> &'static [(usize, usize)] {
        &[(3, 0)]
    }
    fn sample_rate_change(&mut self, ctx: &Ctx, _io: &mut ModuleIo) {
        for c in 0..ctx.channels {
            self.engines[c].as_mut().unwrap().sample_rate_change(ctx.sample_rate);
        }
    }
    fn active(&self, io: &ModuleIo) -> bool {
        io.outputs[0].is_connected()
    }
    fn channels(&self, io: &ModuleIo) -> usize {
        io.inputs[3].channels()
    }
    fn add_channel(&mut self, ctx: &Ctx, _io: &mut ModuleIo, c: usize) {
        if self.engines.len() <= c {
            self.engines.resize_with(c + 1, || None);
        }
        self.engines[c] = Some(Box::new(VcfEngine::new(ctx.sample_rate)));
    }
    fn remove_channel(&mut self, _ctx: &Ctx, _io: &mut ModuleIo, c: usize) {
        self.engines[c] = None;
    }
    fn modulate(&mut self, ctx: &Ctx, io: &mut ModuleIo) {
        let mode = match 1 + dsp::f2i32(io.params[4]).min(4).max(0) {
            1 => Mode::Lowpass,
            2 => Mode::Highpass,
            3 => Mode::Bandpass,
            4 => Mode::Bandreject,
            _ => Mode::Unknown,
        };
        if self.mode != mode {
            self.mode = mode;
            for c in 0..ctx.channels {
                self.engines[c].as_mut().unwrap().reset();
            }
        }
    }
    fn modulate_channel(&mut self, _ctx: &Ctx, io: &mut ModuleIo, c: usize) {
        let mut slope = dsp::clamp(io.params[5], 0.0, 1.0);
        if io.inputs[5].is_connected() {
            slope *= dsp::clamp(io.inputs[5].poly_voltage(c) / 10.0, 0.0, 1.0);
        }
        slope *= slope;
        let mut q = dsp::clamp(io.params[3], 0.0, 1.0);
        if io.inputs[4].is_connected() {
            q *= dsp::clamp(io.inputs[4].poly_voltage(c) / 10.0, 0.0, 1.0);
        }
        let mut f = dsp::clamp(io.params[0], 0.0, 1.0);
        if io.inputs[0].is_connected() {
            let mut fcv = dsp::clamp(io.inputs[0].poly_voltage(c) / 5.0, -1.0, 1.0);
            fcv *= dsp::clamp(io.params[1], -1.0, 1.0);
            f = dsp::fmax(0.0, f + fcv);
        }
        f *= f;
        f *= VCF_MAX_FREQUENCY;
        if io.inputs[2].is_connected() {
            let pitch = dsp::clamp(io.inputs[2].poly_voltage(c), -5.0, 5.0);
            f += dsp::cv_to_frequency(pitch);
        }
        if io.inputs[1].is_connected() {
            let mut fm = io.inputs[1].poly_voltage(c);
            fm *= dsp::clamp(io.params[2], 0.0, 1.0);
            let pitch_cv = dsp::frequency_to_cv(dsp::fmax(MIN_FREQUENCY, f));
            f = dsp::cv_to_frequency(pitch_cv + fm);
        }
        f = dsp::clamp(f, MIN_FREQUENCY, VCF_MAX_FREQUENCY);
        let (mode, bwm) = (self.mode, self.bandwidth_mode);
        self.engines[c].as_mut().unwrap().set_params(slope, mode, f, q, bwm);
    }
    fn process_all(&mut self, ctx: &Ctx, io: &mut ModuleIo, _args: &ProcessArgs) {
        io.outputs[0].set_channels(ctx.channels);
    }
    fn process_channel(&mut self, _ctx: &Ctx, io: &mut ModuleIo, _args: &ProcessArgs, c: usize) {
        let v = io.inputs[3].voltage(c);
        let out = self.engines[c].as_mut().unwrap().next(v);
        io.outputs[0].set_voltage(out, c);
    }
    #[cfg(feature = "std")]
    fn save(&self, root: &mut serde_json::Map<alloc::string::String, serde_json::Value>) {
        match self.bandwidth_mode {
            BandwidthMode::Linear => {
                root.insert("bandwidthMode".into(), "linear".into());
            }
            BandwidthMode::Pitch => {
                root.insert("bandwidthMode".into(), "pitched".into());
            }
            BandwidthMode::Unknown => {}
        }
    }
    #[cfg(feature = "std")]
    fn load(&mut self, _io: &mut ModuleIo, root: &serde_json::Value) {
        if let Some(v) = root.get("bandwidthMode") {
            self.bandwidth_mode = if v.as_str() == Some("linear") { BandwidthMode::Linear } else { BandwidthMode::Pitch };
        }
    }
}

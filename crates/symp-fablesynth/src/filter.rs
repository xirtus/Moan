// SPDX-License-Identifier: GPL-3.0-only
//! Dual per-voice filter (Cytomic ZDF-SVF, tuned Comb, Vowel/Formant) + 2x oversampled ADAA tanh drive.
//! Rust port of `DriveOs.h`, `FilterCore`, `FilterState`, `setupFilter`, `runFilter` in `Engine.cpp`.

use std::f64::consts::PI;

pub const COMB_MIN_CAPACITY: usize = 4;
pub const DRIVE_OS_COEF: [f64; 5] = [
    0.058131122888383423,
    0.21191463147606193,
    0.4170395803350932,
    0.63844438482644794,
    0.87095859811277021,
];
pub const DRIVE_OS_INPUT_LIMIT: f64 = 16.0;
pub const DRIVE_OS_RAMP_SEC: f64 = 0.004;
const ADAA_FADE_WIDTH: f64 = 0.1;

const VOWELS: [[f64; 3]; 5] = [
    [730.0, 1090.0, 2440.0],
    [530.0, 1840.0, 2480.0],
    [390.0, 1990.0, 2550.0],
    [570.0, 840.0, 2410.0],
    [440.0, 1020.0, 2240.0],
];
const F_AMPS: [f64; 3] = [1.0, 0.55, 0.32];

#[inline]
pub fn flush_denormal(x: f64) -> f64 {
    if x.abs() < 1.0e-24 {
        0.0
    } else {
        x
    }
}

#[inline]
pub fn flush_state(x: f64) -> f64 {
    if x.is_finite() {
        flush_denormal(x)
    } else {
        0.0
    }
}

#[inline]
pub fn lcosh(z: f64) -> f64 {
    let a = z.abs();
    a + (-2.0 * a).exp().ln_1p() - std::f64::consts::LN_2
}

#[derive(Clone, Copy, Debug, Default)]
pub struct DriveOsAllpass {
    x1: f64,
    y1: f64,
}

impl DriveOsAllpass {
    #[inline]
    pub fn process(&mut self, a: f64, x: f64) -> f64 {
        let y = flush_denormal(a * (x - self.y1) + self.x1);
        self.x1 = flush_denormal(x);
        self.y1 = y;
        y
    }
}

#[derive(Clone, Copy, Debug, Default)]
pub struct DriveOs2 {
    u0: [DriveOsAllpass; 3],
    u1: [DriveOsAllpass; 2],
    d0: [DriveOsAllpass; 3],
    d1: [DriveOsAllpass; 2],
    dprev: f64,
    pub xp: f64,
    pub w: f64,
}

impl DriveOs2 {
    pub fn reset(&mut self) {
        *self = Self::default();
    }

    #[inline]
    fn clamp_in(x: f64) -> f64 {
        if x.is_finite() {
            x.clamp(-DRIVE_OS_INPUT_LIMIT, DRIVE_OS_INPUT_LIMIT)
        } else {
            0.0
        }
    }

    #[inline]
    fn interpolate(&mut self, x: f64) -> (f64, f64) {
        let a = self.u0[0].process(DRIVE_OS_COEF[0], x);
        let b = self.u0[1].process(DRIVE_OS_COEF[2], a);
        let y0 = self.u0[2].process(DRIVE_OS_COEF[4], b);
        let c = self.u1[0].process(DRIVE_OS_COEF[1], x);
        let y1 = self.u1[1].process(DRIVE_OS_COEF[3], c);
        (y0, y1)
    }

    #[inline]
    fn decimate(&mut self, e: f64, o: f64) -> f64 {
        let a0 = self.d0[0].process(DRIVE_OS_COEF[0], e);
        let a1 = self.d0[1].process(DRIVE_OS_COEF[2], a0);
        let a = self.d0[2].process(DRIVE_OS_COEF[4], a1);
        let b0 = self.d1[0].process(DRIVE_OS_COEF[1], o);
        let b = self.d1[1].process(DRIVE_OS_COEF[3], b0);
        let out = 0.5 * (a + self.dprev);
        self.dprev = flush_denormal(b);
        out
    }

    #[inline]
    pub fn run<F>(&mut self, x: f64, engage: bool, sat_on: bool, m: f64, w_step: f64, mut sat: F) -> f64
    where
        F: FnMut(f64, f64) -> f64,
    {
        let target = if engage { 1.0 } else { 0.0 };
        if self.w < target {
            self.w = target.min(self.w + w_step);
        } else if self.w > target {
            self.w = target.max(self.w - w_step);
        }
        if self.w <= 0.0 && !engage {
            self.xp = Self::clamp_in(x);
            return x;
        }
        let (u0, u1) = self.interpolate(x);
        let a0 = Self::clamp_in(u0);
        let a1 = Self::clamp_in(u1);
        let (mut o0, mut o1) = (a0, a1);
        if sat_on {
            o0 = a0 + m * (sat(a0, self.xp) - a0);
            o1 = a1 + m * (sat(a1, a0) - a1);
        }
        self.xp = a1;
        let y = self.decimate(o0, o1);
        if self.w >= 1.0 {
            y
        } else {
            x + self.w * (y - x)
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct FilterCore {
    pub ftype: i32,
    pub two_pole: bool,
    pub svf: [f64; 8],
    pub fmt: [f64; 12],
    pub os_l: DriveOs2,
    pub os_r: DriveOs2,
    pub drive: f64,
    pub drive_mix: f64,
    pub drive_mix_target: f64,
    pub cut_sm: f64,
    pub cut_log_sm: f64,
    pub k1: f64,
    pub k2: f64,
    pub k1_prev: f64,
    pub k2_prev: f64,
    pub cut_target: f64,
    pub cut_prev: f64,
    pub comb_len: f64,
    pub comb_fb: f64,
    pub comb_len_prev: f64,
    pub comb_w: usize,
    pub fmt_freq: [f64; 3],
    pub fmt_freq_prev: [f64; 3],
    pub fmt_k: f64,
    pub fmt_k_prev: f64,
    pub famp: [f64; 3],
}

impl Default for FilterCore {
    fn default() -> Self {
        Self {
            ftype: 0,
            two_pole: false,
            svf: [0.0; 8],
            fmt: [0.0; 12],
            os_l: DriveOs2::default(),
            os_r: DriveOs2::default(),
            drive: 0.0,
            drive_mix: 0.0,
            drive_mix_target: 0.0,
            cut_sm: 0.0,
            cut_log_sm: -1.0,
            k1: 0.0,
            k2: 0.0,
            k1_prev: -1.0,
            k2_prev: -1.0,
            cut_target: 0.0,
            cut_prev: -1.0,
            comb_len: 2.0,
            comb_fb: 0.0,
            comb_len_prev: -1.0,
            comb_w: 0,
            fmt_freq: [730.0, 1090.0, 2440.0],
            fmt_freq_prev: [-1.0, -1.0, -1.0],
            fmt_k: 0.5,
            fmt_k_prev: -1.0,
            famp: [0.0; 3],
        }
    }
}

impl FilterCore {
    pub fn reset(&mut self) {
        self.svf.fill(0.0);
        self.fmt.fill(0.0);
        self.comb_w = 0;
        self.cut_sm = 0.0;
        self.cut_log_sm = -1.0;
        self.os_l.reset();
        self.os_r.reset();
        self.drive_mix = 0.0;
        self.drive_mix_target = 0.0;
        self.cut_prev = -1.0;
        self.k1_prev = -1.0;
        self.k2_prev = -1.0;
        self.comb_len_prev = -1.0;
        self.fmt_freq_prev = [-1.0, -1.0, -1.0];
        self.fmt_k_prev = -1.0;
    }
}

#[derive(Clone, Debug, Default)]
pub struct FilterState {
    pub c: FilterCore,
    pub old: FilterCore,
    pub comb_l: Vec<f32>,
    pub comb_r: Vec<f32>,
    pub comb_mask: usize,
}

impl FilterState {
    pub fn prepare(&mut self, comb_capacity: usize) {
        let mut cap = COMB_MIN_CAPACITY;
        let need = COMB_MIN_CAPACITY.max(comb_capacity);
        while cap < need {
            cap <<= 1;
        }
        self.comb_l.resize(cap, 0.0);
        self.comb_r.resize(cap, 0.0);
        self.comb_mask = cap - 1;
        self.reset();
    }

    pub fn reset(&mut self) {
        self.c.reset();
        self.old.reset();
        self.comb_l.fill(0.0);
        self.comb_r.fill(0.0);
    }
}

#[inline]
fn rd_h(d: &[f32], im1: usize, i0: usize, i1: usize, i2: usize, f: f64) -> f64 {
    let ym1 = d[im1] as f64;
    let y0 = d[i0] as f64;
    let y1 = d[i1] as f64;
    let y2 = d[i2] as f64;
    let c1 = 0.5 * (y1 - ym1);
    let c2 = ym1 - 2.5 * y0 + 2.0 * y1 - 0.5 * y2;
    let c3 = 0.5 * (y2 - ym1) + 1.5 * (y0 - y1);
    ((c3 * f + c2) * f + c1) * f + y0
}

#[allow(clippy::too_many_arguments)]
pub fn setup_filter(
    fs: &mut FilterCore,
    base: usize,
    ftype: i32,
    base_cutoff: f64,
    note: i32,
    e2: f64,
    m_cut: f64,
    pm: &[f64],
    sr: f64,
    cut_coef: f64,
    comb_capacity: usize,
) {
    use crate::params::{FLT_DRIVE, FLT_ENV, FLT_KEY, FLT_RES};
    fs.ftype = ftype;
    let req_drive = pm[base + FLT_DRIVE];
    fs.drive = if req_drive.is_finite() {
        req_drive.clamp(0.0, 1.0)
    } else {
        0.0
    };
    fs.drive_mix_target = (fs.drive / ADAA_FADE_WIDTH).clamp(0.0, 1.0);

    let mut fc = base_cutoff
        * 2.0_f64.powf(
            pm[base + FLT_ENV] * 4.0 * e2
                + (pm[base + FLT_KEY] * ((note - 60) as f64)) / 12.0
                + m_cut * 5.0,
        );
    if !fc.is_finite() {
        fc = 20.0;
    }
    fc = fc.clamp(20.0, sr * 0.45);
    let fc_log = fc.log2();
    if fs.cut_log_sm < 0.0 {
        fs.cut_log_sm = fc_log;
    }
    fs.cut_log_sm += (fc_log - fs.cut_log_sm) * cut_coef;
    let cut = fs.cut_log_sm.exp2().clamp(20.0, sr * 0.45);
    fs.cut_sm = cut;
    fs.cut_target = cut;
    let res = pm[base + FLT_RES].clamp(0.0, 0.999);

    if ftype <= 4 {
        fs.two_pole = ftype == 1;
        if fs.two_pole {
            let r2 = res * res;
            let res_t = res + 0.0035 * r2 * r2;
            let kk = 2.0 - 1.93 * res_t;
            fs.k1 = (0.5 * kk * kk).max(0.002);
            fs.k2 = 2.0;
        } else {
            fs.k1 = 2.0 - 1.93 * res;
            fs.k2 = fs.k1;
        }
    } else if ftype == 5 {
        let len = (sr / cut).clamp(2.0, (comb_capacity as f64) - 3.0);
        fs.comb_len = len;
        fs.comb_fb = res * 0.97;
    } else {
        let norm = ((cut / 20.0).ln() / 1000.0_f64.ln()).clamp(0.0, 0.999);
        let pos = norm * 4.0;
        let vi = (pos as usize).min(3);
        let fr = pos - (vi as f64);
        let q = 2.0 + res * 22.0;
        fs.fmt_k = 1.0 / q;
        for j in 0..3 {
            let f = VOWELS[vi][j] + (VOWELS[vi + 1][j] - VOWELS[vi][j]) * fr;
            fs.fmt_freq[j] = f.clamp(20.0, sr * 0.45);
            fs.famp[j] = F_AMPS[j];
        }
    }
}

#[allow(clippy::too_many_arguments)]
pub fn run_filter(
    comb_l: &mut [f32],
    comb_r: &mut [f32],
    comb_mask: usize,
    c: &mut FilterCore,
    write_comb: bool,
    in_l: &[f32],
    in_r: &[f32],
    out_l: &mut [f32],
    out_r: &mut [f32],
    n: usize,
    sr: f64,
    force_engage_os: bool,
) {
    let drive = c.drive;
    let mix0 = c.drive_mix;
    let mix1 = c.drive_mix_target;
    let sat_on = mix0 > 0.0 || mix1 > 0.0;
    let engage = sat_on || force_engage_os;

    let mut dg = 1.0;
    let mut dcomp = 1.0;
    let mut k_f = 1.0;
    let mut fp_l = 0.0;
    let mut fp_r = 0.0;
    if sat_on {
        dg = 1.0 + drive * 7.0;
        dcomp = 1.0 / dg.powf(0.55);
        k_f = dcomp / dg;
        fp_l = lcosh(dg * c.os_l.xp);
        fp_r = lcosh(dg * c.os_r.xp);
    }
    let tiny = 1.0e-5 / dg;
    let w_step = 1.0 / (DRIVE_OS_RAMP_SEC * sr);
    for i in 0..n {
        let m = mix0 + (mix1 - mix0) * (((i + 1) as f64) / (n as f64));
        out_l[i] = c.os_l.run(in_l[i] as f64, engage, sat_on, m, w_step, |a, xpv| {
            let dx = a - xpv;
            let fa = lcosh(dg * a);
            let r = if dx.abs() <= tiny {
                dcomp * (dg * 0.5 * (a + xpv)).tanh()
            } else {
                (k_f * (fa - fp_l)) / dx
            };
            fp_l = fa;
            r
        }) as f32;
        out_r[i] = c.os_r.run(in_r[i] as f64, engage, sat_on, m, w_step, |a, xpv| {
            let dx = a - xpv;
            let fa = lcosh(dg * a);
            let r = if dx.abs() <= tiny {
                dcomp * (dg * 0.5 * (a + xpv)).tanh()
            } else {
                (k_f * (fa - fp_r)) / dx
            };
            fp_r = fa;
            r
        }) as f32;
    }
    c.drive_mix = mix1;

    let ftype = c.ftype;
    if ftype <= 4 {
        let k11 = c.k1;
        let k21 = c.k2;
        let k10 = if c.k1_prev > 0.0 { c.k1_prev } else { k11 };
        let k20 = if c.k2_prev > 0.0 { c.k2_prev } else { k21 };
        let c1c = c.cut_target;
        let log_c1 = c1c.max(20.0).log2();
        let log_c0 = if c.cut_prev > 0.0 {
            c.cut_prev.max(20.0).log2()
        } else {
            log_c1
        };
        let f_arr = &mut c.svf;
        let mut at = 0usize;
        while at < n {
            let m = 8.min(n - at);
            let frac = ((at + m) as f64) / (n as f64);
            let cut = (log_c0 + (log_c1 - log_c0) * frac)
                .exp2()
                .clamp(20.0, sr * 0.45);
            let k1 = k10 + (k11 - k10) * frac;
            let k2 = k20 + (k21 - k20) * frac;
            let g_c = ((PI * cut) / sr).tan();
            let a1 = 1.0 / (1.0 + g_c * (g_c + k1));
            let a2 = g_c * a1;
            let a3 = g_c * a2;
            let b1 = 1.0 / (1.0 + g_c * (g_c + k2));
            let b2 = g_c * b1;
            let b3 = g_c * b2;

            for ch in 0..2 {
                let buf = if ch == 0 {
                    &mut out_l[at..at + m]
                } else {
                    &mut out_r[at..at + m]
                };
                let o1 = ch * 2;
                let mut ic1 = f_arr[o1];
                let mut ic2 = f_arr[o1 + 1];
                for sample in buf.iter_mut() {
                    let x = *sample as f64;
                    let v3 = x - ic2;
                    let v1 = a1 * ic1 + a2 * v3;
                    let v2 = ic2 + a2 * ic1 + a3 * v3;
                    ic1 = 2.0 * v1 - ic1;
                    ic2 = 2.0 * v2 - ic2;
                    let y = match ftype {
                        0 | 1 => v2,
                        2 => k1 * v1,
                        3 => x - k1 * v1 - v2,
                        _ => x - k1 * v1,
                    };
                    *sample = y as f32;
                }
                f_arr[o1] = flush_state(ic1);
                f_arr[o1 + 1] = flush_state(ic2);
            }

            if c.two_pole {
                for ch in 0..2 {
                    let buf = if ch == 0 {
                        &mut out_l[at..at + m]
                    } else {
                        &mut out_r[at..at + m]
                    };
                    let o1 = 4 + ch * 2;
                    let mut ic1 = f_arr[o1];
                    let mut ic2 = f_arr[o1 + 1];
                    for sample in buf.iter_mut() {
                        let x = *sample as f64;
                        let v3 = x - ic2;
                        let v1 = b1 * ic1 + b2 * v3;
                        let v2 = ic2 + b2 * ic1 + b3 * v3;
                        ic1 = 2.0 * v1 - ic1;
                        ic2 = 2.0 * v2 - ic2;
                        *sample = v2 as f32;
                    }
                    f_arr[o1] = flush_state(ic1);
                    f_arr[o1 + 1] = flush_state(ic2);
                }
            }
            at += 8;
        }
        c.cut_prev = c1c;
        c.k1_prev = k11;
        c.k2_prev = k21;
    } else if ftype == 5 {
        let comb_cap = comb_l.len();
        if comb_cap < COMB_MIN_CAPACITY || !comb_cap.is_power_of_two() {
            return;
        }
        let mask = comb_mask;
        let max_len = (comb_cap as f64) - 3.0;
        let len1 = c.comb_len.clamp(2.0, max_len);
        let len0 = if c.comb_len_prev > 0.0 && c.comb_len_prev.is_finite() {
            c.comb_len_prev.clamp(2.0, max_len)
        } else {
            len1
        };
        let d_len = (len1 - len0) / (n as f64);
        let fb = c.comb_fb;
        let g0 = 1.0 - fb;
        let mut w = c.comb_w & mask;
        for i in 0..n {
            let len = (len0 + d_len * ((i + 1) as f64)).clamp(2.0, max_len);
            let rd = (w as f64) - len;
            let i_base = rd.floor() as isize;
            let frac = rd - (i_base as f64);
            let im1 = ((i_base - 1) as usize) & mask;
            let i0 = (i_base as usize) & mask;
            let i1 = ((i_base + 1) as usize) & mask;
            let i2 = ((i_base + 2) as usize) & mask;
            let d_l = rd_h(comb_l, im1, i0, i1, i2, frac);
            let d_r = rd_h(comb_r, im1, i0, i1, i2, frac);
            let y_l = flush_state(g0 * (out_l[i] as f64) + fb * d_l);
            let y_r = flush_state(g0 * (out_r[i] as f64) + fb * d_r);
            if write_comb {
                comb_l[w] = y_l as f32;
                comb_r[w] = y_r as f32;
            }
            out_l[i] = y_l as f32;
            out_r[i] = y_r as f32;
            w = (w + 1) & mask;
        }
        c.comb_w = w;
        c.comb_len_prev = len1;
    } else {
        let fa = c.famp;
        let z = &mut c.fmt;
        let k1 = c.fmt_k;
        let k0 = if c.fmt_k_prev > 0.0 { c.fmt_k_prev } else { k1 };
        let mut log_f0 = [0.0_f64; 3];
        let mut log_f1 = [0.0_f64; 3];
        for j in 0..3 {
            log_f1[j] = c.fmt_freq[j].max(20.0).log2();
            log_f0[j] = if c.fmt_freq_prev[j] > 0.0 {
                c.fmt_freq_prev[j].max(20.0).log2()
            } else {
                log_f1[j]
            };
        }
        let mut at = 0usize;
        while at < n {
            let m = 8.min(n - at);
            let frac = ((at + m) as f64) / (n as f64);
            let k = k0 + (k1 - k0) * frac;
            let mut a1 = [0.0_f64; 3];
            let mut a2 = [0.0_f64; 3];
            let mut a3 = [0.0_f64; 3];
            for j in 0..3 {
                let f0 = (log_f0[j] + (log_f1[j] - log_f0[j]) * frac)
                    .exp2()
                    .clamp(20.0, sr * 0.45);
                let g = ((PI * f0) / sr).tan();
                a1[j] = 1.0 / (1.0 + g * (g + k));
                a2[j] = g * a1[j];
                a3[j] = g * a2[j];
            }
            for ch in 0..2 {
                let buf = if ch == 0 {
                    &mut out_l[at..at + m]
                } else {
                    &mut out_r[at..at + m]
                };
                let zb = ch * 6;
                let (mut ic1_0, mut ic2_0) = (z[zb], z[zb + 1]);
                let (mut ic1_1, mut ic2_1) = (z[zb + 2], z[zb + 3]);
                let (mut ic1_2, mut ic2_2) = (z[zb + 4], z[zb + 5]);
                for sample in buf.iter_mut() {
                    let x = *sample as f64;
                    let mut v3 = x - ic2_0;
                    let mut v1 = a1[0] * ic1_0 + a2[0] * v3;
                    let mut v2 = ic2_0 + a2[0] * ic1_0 + a3[0] * v3;
                    ic1_0 = 2.0 * v1 - ic1_0;
                    ic2_0 = 2.0 * v2 - ic2_0;
                    let mut acc = 0.04 * x + fa[0] * (k * v1);

                    v3 = x - ic2_1;
                    v1 = a1[1] * ic1_1 + a2[1] * v3;
                    v2 = ic2_1 + a2[1] * ic1_1 + a3[1] * v3;
                    ic1_1 = 2.0 * v1 - ic1_1;
                    ic2_1 = 2.0 * v2 - ic2_1;
                    acc += fa[1] * (k * v1);

                    v3 = x - ic2_2;
                    v1 = a1[2] * ic1_2 + a2[2] * v3;
                    v2 = ic2_2 + a2[2] * ic1_2 + a3[2] * v3;
                    ic1_2 = 2.0 * v1 - ic1_2;
                    ic2_2 = 2.0 * v2 - ic2_2;
                    acc += fa[2] * (k * v1);

                    *sample = (acc * 0.8) as f32;
                }
                z[zb] = flush_state(ic1_0);
                z[zb + 1] = flush_state(ic2_0);
                z[zb + 2] = flush_state(ic1_1);
                z[zb + 3] = flush_state(ic2_1);
                z[zb + 4] = flush_state(ic1_2);
                z[zb + 5] = flush_state(ic2_2);
            }
            at += 8;
        }
        c.fmt_k_prev = k1;
        c.fmt_freq_prev = c.fmt_freq;
    }
}

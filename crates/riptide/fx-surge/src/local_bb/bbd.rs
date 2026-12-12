// SPDX-License-Identifier: GPL-3.0-or-later
//! Port of the ChowDSP BBD emulation used by the Surge XT ensemble effect:
//! `dsp/effects/chowdsp/bbd_utils/{BBDDelayLine.{h,cpp},BBDFilterBank.h,BBDNonlin.h}`,
//! `dsp/effects/chowdsp/shared/wdf_sse.h` and `dsp/utilities/SSEComplex.h`.
//! Copyright Jatin Chowdhury (ChowDSP) and the Surge Synth Team, GPL-3.0-or-later.
//! `omega2` is from `chowdsp/shared/omega.h`, Copyright (C) 2019 Stefano D'Angelo, MIT licence
//! (see NOTICE.md).
//!
//! The SSE code runs four independent lanes; here every lane op is done element-wise on
//! `[f32; 4]` so the arithmetic order matches.
// TODO(dedupe): move to core::bb

use alloc::boxed::Box;
use alloc::vec;
#[allow(unused_imports)]
use symp_riptide_core::util::*;

type V4 = [f32; 4];

#[inline]
fn vsum(x: V4) -> f32 {
    (x[0] + x[2]) + (x[1] + x[3])
}

/// Padé sin as in `fastsinSSE` (op order of the SIMD version).
#[inline]
fn fastsin_sse(x: f32) -> f32 {
    let x2 = x * x;
    let num = -1.0
        * (x * ((x2 * (1640635920.0f32 + x2 * ((x2 * 479249.0f32) - 52785432.0f32)))
            - 11511339840.0f32));
    let den = 11511339840.0f32 + x2 * (277920720.0f32 + x2 * (3177720.0f32 + x2 * 18361.0f32));
    num / den
}

/// Padé cos as in `fastcosSSE`.
#[inline]
fn fastcos_sse(x: f32) -> f32 {
    let x2 = x * x;
    let num = 39251520.0f32 - x2 * (18471600.0f32 + x2 * ((14615.0f32 * x2) - 1075032.0f32));
    let den = 39251520.0f32 + x2 * (1154160.0f32 + x2 * (16632.0f32 + x2 * 127.0f32));
    num / den
}

#[derive(Clone, Copy, Debug, Default, PartialEq)]
struct Cpx {
    re: f32,
    im: f32,
}

impl Cpx {
    const fn new(re: f32, im: f32) -> Self {
        Self { re, im }
    }
    #[inline]
    fn scale(self, s: f32) -> Cpx {
        Cpx::new(self.re * s, self.im * s)
    }
    /// libc++ `std::complex<float>` division (scaled, as `operator/`).
    fn div(self, o: Cpx) -> Cpx {
        // straightforward formula; the inputs here are well-conditioned constants
        let d = o.re as f64 * o.re as f64 + o.im as f64 * o.im as f64;
        Cpx::new(
            ((self.re as f64 * o.re as f64 + self.im as f64 * o.im as f64) / d) as f32,
            ((self.im as f64 * o.re as f64 - self.re as f64 * o.im as f64) / d) as f32,
        )
    }
    fn exp(self) -> Cpx {
        let m = self.re.exp();
        Cpx::new(m * self.im.cos(), m * self.im.sin())
    }
    fn arg(self) -> f32 {
        self.im.atan2(self.re)
    }
    fn abs(self) -> f32 {
        {
            let (r, i) = (self.re as f64, self.im as f64);
            (r * r + i * i).sqrt() as f32
        }
    }
    /// libc++ `std::pow(complex<float>, float)` = exp(y * log z).
    fn powf(self, y: f32) -> Cpx {
        if self.re == 0.0 && self.im == 0.0 {
            return Cpx::default();
        }
        let r = (y * self.abs().ln()).exp();
        let th = y * self.arg();
        Cpx::new(r * th.cos(), r * th.sin())
    }
}

/// SIMD complex quad (`SSEComplex`).
#[derive(Clone, Copy, Debug, Default)]
struct CQuad {
    r: V4,
    i: V4,
}

impl CQuad {
    fn from_fn(f: impl Fn(usize) -> Cpx) -> Self {
        let mut q = CQuad::default();
        for k in 0..4 {
            let c = f(k);
            q.r[k] = c.re;
            q.i[k] = c.im;
        }
        q
    }
    #[inline]
    fn get(&self, k: usize) -> Cpx {
        Cpx::new(self.r[k], self.i[k])
    }
    #[inline]
    fn mul_real(&self, o: &CQuad) -> V4 {
        let mut v = [0.0; 4];
        for k in 0..4 {
            v[k] = self.r[k] * o.r[k] - self.i[k] * o.i[k];
        }
        v
    }
    #[inline]
    fn mul(&self, o: &CQuad) -> CQuad {
        let mut q = CQuad::default();
        for k in 0..4 {
            q.r[k] = self.r[k] * o.r[k] - self.i[k] * o.i[k];
            q.i[k] = self.r[k] * o.i[k] + self.i[k] * o.r[k];
        }
        q
    }
    #[inline]
    fn scale(&self, s: f32) -> CQuad {
        let mut q = *self;
        for k in 0..4 {
            q.r[k] *= s;
            q.i[k] *= s;
        }
        q
    }
    #[inline]
    fn add(&self, o: &CQuad) -> CQuad {
        let mut q = *self;
        for k in 0..4 {
            q.r[k] += o.r[k];
            q.i[k] += o.i[k];
        }
        q
    }
    /// `fast_complex_pow(angle, b)` = `fastExp(angle * b)`: a unit phasor (upstream approximation).
    fn fast_pow(angle: &V4, b: f32) -> CQuad {
        let mut q = CQuad::default();
        for k in 0..4 {
            let a = angle[k] * b;
            q.r[k] = fastcos_sse(a);
            q.i[k] = fastsin_sse(a);
        }
        q
    }
}

const I_FILT_ROOT: [Cpx; 4] = [
    Cpx::new(-10329.2715, -329.848),
    Cpx::new(-10329.2715, 329.848),
    Cpx::new(366.990557, -1811.4318),
    Cpx::new(366.990557, 1811.4318),
];
const I_FILT_POLE: [Cpx; 4] = [
    Cpx::new(-55482.0, -25082.0),
    Cpx::new(-55482.0, 25082.0),
    Cpx::new(-26292.0, -59437.0),
    Cpx::new(-26292.0, 59437.0),
];
const O_FILT_ROOT: [Cpx; 4] = [
    Cpx::new(-11256.0, -99566.0),
    Cpx::new(-11256.0, 99566.0),
    Cpx::new(-13802.0, -24606.0),
    Cpx::new(-13802.0, 24606.0),
];
const O_FILT_POLE: [Cpx; 4] = [
    Cpx::new(-51468.0, -21437.0),
    Cpx::new(-51468.0, 21437.0),
    Cpx::new(-26276.0, -59699.0),
    Cpx::new(-26276.0, 59699.0),
];

const G_INIT: CQuad = CQuad {
    r: [1.0; 4],
    i: [0.0; 4],
};

struct InputFilterBank {
    x: CQuad,
    gcalc: CQuad,
    roots: CQuad,
    poles: CQuad,
    pole_corr: CQuad,
    pole_corr_angle: V4,
    aplus: CQuad,
    ts: f32,
    gcoef: CQuad,
}

impl InputFilterBank {
    fn new(ts: f32) -> Self {
        Self {
            x: CQuad::default(),
            gcalc: G_INIT,
            roots: CQuad::from_fn(|k| I_FILT_ROOT[k]),
            poles: CQuad::from_fn(|k| I_FILT_POLE[k]),
            pole_corr: CQuad::default(),
            pole_corr_angle: [0.0; 4],
            aplus: CQuad::default(),
            ts,
            gcoef: CQuad::default(),
        }
    }
    fn set_freq(&mut self, freq: f32) {
        const ORIGINAL_CUTOFF: f32 = 9900.0;
        let ff = freq / ORIGINAL_CUTOFF;
        let root_corr = self.roots.scale(ff);
        let (poles, ts) = (self.poles, self.ts);
        self.pole_corr = CQuad::from_fn(|k| poles.get(k).scale(ff).scale(ts).exp());
        for k in 0..4 {
            self.pole_corr_angle[k] = self.pole_corr.get(k).arg();
        }
        self.gcoef = root_corr.scale(self.ts);
    }
    fn set_time(&mut self, tn: f32) {
        let pc = self.pole_corr;
        self.gcalc = self.gcoef.mul(&CQuad::from_fn(|k| pc.get(k).powf(tn)));
    }
    #[inline]
    fn set_delta(&mut self, delta: f32) {
        self.aplus = CQuad::fast_pow(&self.pole_corr_angle, delta);
    }
    #[inline]
    fn calc_g(&mut self) {
        self.gcalc = self.aplus.mul(&self.gcalc);
    }
    #[inline]
    fn process(&mut self, u: f32) {
        self.x = self.pole_corr.mul(&self.x).add(&CQuad {
            r: [u; 4],
            i: [0.0; 4],
        });
    }
}

struct OutputFilterBank {
    x: CQuad,
    gcalc: CQuad,
    gcoef: CQuad,
    poles: CQuad,
    pole_corr: CQuad,
    pole_corr_angle: V4,
    aplus: CQuad,
    ts: f32,
    amult: CQuad,
}

impl OutputFilterBank {
    fn new(ts: f32) -> Self {
        Self {
            x: CQuad::default(),
            gcalc: G_INIT,
            gcoef: CQuad::from_fn(|k| O_FILT_ROOT[k].div(O_FILT_POLE[k])),
            poles: CQuad::from_fn(|k| O_FILT_POLE[k]),
            pole_corr: CQuad::default(),
            pole_corr_angle: [0.0; 4],
            aplus: CQuad::default(),
            ts,
            amult: CQuad::default(),
        }
    }
    fn calc_h0(&self) -> f32 {
        -1.0 * vsum(self.gcoef.r)
    }
    fn set_freq(&mut self, freq: f32) {
        const ORIGINAL_CUTOFF: f32 = 9500.0;
        let ff = freq / ORIGINAL_CUTOFF;
        let (poles, ts) = (self.poles, self.ts);
        self.pole_corr = CQuad::from_fn(|k| poles.get(k).scale(ff).scale(ts).exp());
        for k in 0..4 {
            self.pole_corr_angle[k] = self.pole_corr.get(k).arg();
        }
        self.amult = self.gcoef.mul(&self.pole_corr);
    }
    fn set_time(&mut self, tn: f32) {
        let pc = self.pole_corr;
        self.gcalc = self
            .amult
            .mul(&CQuad::from_fn(|k| pc.get(k).powf(1.0 - tn)));
    }
    #[inline]
    fn set_delta(&mut self, delta: f32) {
        self.aplus = CQuad::fast_pow(&self.pole_corr_angle, -delta);
    }
    #[inline]
    fn calc_g(&mut self) {
        self.gcalc = self.aplus.mul(&self.gcalc);
    }
    #[inline]
    fn process(&mut self, u: &CQuad) {
        self.x = self.pole_corr.mul(&self.x).add(u);
    }
}

/// `BBDDelayLine<STAGES>` (stage count chosen at construction).
pub struct BbdDelayLine {
    stages: usize,
    fs: f32,
    ts: f32,
    ts_bbd: f32,
    input_filter: InputFilterBank,
    output_filter: OutputFilterBank,
    h0: f32,
    buffer: Box<[f32]>,
    buffer_ptr: usize,
    y_bbd_old: f32,
    tn: f32,
    even_on: bool,
}

impl BbdDelayLine {
    pub fn new(stages: usize) -> Self {
        let fs = 48000.0f32;
        let ts = 1.0 / fs;
        Self {
            stages,
            fs,
            ts,
            ts_bbd: ts,
            input_filter: InputFilterBank::new(ts),
            output_filter: OutputFilterBank::new(ts),
            h0: 1.0,
            buffer: vec![0.0f32; stages].into_boxed_slice(),
            buffer_ptr: 0,
            y_bbd_old: 0.0,
            tn: 0.0,
            even_on: true,
        }
    }

    pub fn prepare(&mut self, sample_rate: f64) {
        self.even_on = true;
        self.fs = sample_rate as f32;
        self.ts = 1.0 / self.fs;
        self.buffer_ptr = 0;
        self.buffer.fill(0.0);
        self.tn = 0.0;
        self.input_filter = InputFilterBank::new(self.ts);
        self.output_filter = OutputFilterBank::new(self.ts);
        self.h0 = self.output_filter.calc_h0();
    }

    pub fn set_filter_freq(&mut self, freq_hz: f32) {
        self.input_filter.set_freq(freq_hz);
        self.input_filter.set_time(self.tn);
        self.output_filter.set_freq(freq_hz);
        self.output_filter.set_time(self.tn);
    }

    #[inline]
    pub fn set_delay_time(&mut self, delay_sec: f32) {
        let clock_rate_hz = (2.0 * self.stages as f32) / delay_sec;
        self.ts_bbd = 1.0 / clock_rate_hz;
        let double_ts = 2.0 * self.ts_bbd;
        self.input_filter.set_delta(double_ts);
        self.output_filter.set_delta(double_ts);
    }

    #[inline]
    pub fn process(&mut self, u: f32) -> f32 {
        let mut x_out_accum = CQuad::default();
        while self.tn < self.ts {
            if self.even_on {
                self.input_filter.calc_g();
                let sum = vsum(self.input_filter.gcalc.mul_real(&self.input_filter.x));
                self.buffer[self.buffer_ptr] = sum;
                self.buffer_ptr += 1;
                if self.buffer_ptr >= self.stages {
                    self.buffer_ptr = 0;
                }
            } else {
                let y_bbd = self.buffer[self.buffer_ptr];
                let delta = y_bbd - self.y_bbd_old;
                self.y_bbd_old = y_bbd;
                self.output_filter.calc_g();
                x_out_accum = x_out_accum.add(&self.output_filter.gcalc.scale(delta));
            }
            self.even_on = !self.even_on;
            self.tn += self.ts_bbd;
        }
        self.tn -= self.ts;
        self.input_filter.process(u);
        self.output_filter.process(&x_out_accum);
        let sum = vsum(x_out_accum.r);
        self.h0 * self.y_bbd_old + sum
    }
}

/// `chowdsp::Omega::omega2` (Stefano D'Angelo, MIT).
#[inline]
fn omega2(x: f32) -> f32 {
    const X1: f32 = -3.684303659906469;
    const X2: f32 = 1.972967391708859;
    const A: f32 = 9.451797158780131e-3;
    const B: f32 = 1.126446405111627e-1;
    const C: f32 = 4.451353886588814e-1;
    const D: f32 = 5.836596684310648e-1;
    if x < X1 {
        0.0
    } else if x > X2 {
        x
    } else {
        D + x * (C + x * (B + x * A))
    }
}

/// The `bbdNonlinLUT` table (`NonlinLUT{-5, 5, 1 << 16}`).
struct NonlinLut {
    table: Box<[f32]>,
    offset: f32,
    scale: f32,
}

impl NonlinLut {
    fn new(min: f32, max: f32, n_points: usize) -> Self {
        let offset = min;
        let scale = n_points as f32 / (max - min);
        let mut table = vec![0.0f32; n_points].into_boxed_slice();
        for (i, t) in table.iter_mut().enumerate() {
            let x = i as f32 / scale + offset;
            *t = (2.0e-9 * x.abs().powf(0.33) as f64) as f32;
        }
        Self {
            table,
            offset,
            scale,
        }
    }
    #[inline]
    fn lookup(&self, x: f32) -> f32 {
        // upstream indexes out of bounds outside [-5, 5); clamp instead
        let idx = ((x - self.offset) * self.scale).max(0.0) as usize;
        let idx = idx.min(self.table.len() - 1);
        let sgn = ((0.0 < x) as i32 - (x < 0.0) as i32) as f32;
        sgn * self.table[idx]
    }
}

#[derive(Clone, Copy, Default)]
struct Wave {
    a: f32,
    b: f32,
}

#[derive(Clone, Copy, Default)]
struct Cap {
    w: Wave,
    z: f32,
    r: f32,
    g: f32,
    b_coef: f32,
    a_coef: f32,
}

impl Cap {
    fn new(c: f32, fs: f32, alpha: f32) -> Self {
        let r = 1.0 / (((1.0 + alpha) * c) * fs);
        Self {
            w: Wave::default(),
            z: 0.0,
            r,
            g: 1.0 / r,
            b_coef: (1.0 - alpha) / 2.0,
            a_coef: (1.0 + alpha) / 2.0,
        }
    }
    #[inline]
    fn incident(&mut self, x: f32) {
        self.w.a = x;
        self.z = x;
    }
    #[inline]
    fn reflected(&mut self) -> f32 {
        self.w.b = self.b_coef * self.w.b + self.a_coef * self.z;
        self.w.b
    }
    #[inline]
    fn voltage(&self) -> f32 {
        (self.w.a + self.w.b) * 0.5
    }
}

#[derive(Clone, Copy, Default)]
struct Adaptor {
    w: Wave,
    r: f32,
    g: f32,
    p1: f32,
    p2: f32,
}

impl Adaptor {
    fn parallel(g1: f32, g2: f32) -> Self {
        let g = g1 + g2;
        Self {
            w: Wave::default(),
            r: 1.0 / g,
            g,
            p1: g1 / g,
            p2: g2 / g,
        }
    }
    fn series(r1: f32, r2: f32) -> Self {
        let r = r1 + r2;
        Self {
            w: Wave::default(),
            r,
            g: 1.0 / r,
            p1: r1 / r,
            p2: r2 / r,
        }
    }
}

/// One lane of the BBD output stage WDF (`BBDNonlin`): tube-ish plate model.
#[derive(Clone, Copy, Default)]
struct NonlinLane {
    // leaves
    rgk: Wave, // Resistor 2.7k (b = 0)
    vin: Wave, // ResistiveVoltageSource 1e-9
    vs: f32,
    inv: Wave, // PolarityInverter(vin)
    cgk: Cap,
    cgp: Cap,
    cpk: Cap,
    isrc: Wave, // ResistiveCurrentSource 1e9
    is_r: f32,
    is: f32,
    // adaptors
    p1: Adaptor, // Parallel(cpk, isrc)
    s1: Adaptor, // Series(cgp, p1)
    p2: Adaptor, // Parallel(cgk, s1)
    p3: Adaptor, // Parallel(inv, p2)
    s2: Adaptor, // Series(rgk, p3)
    // diode
    d: Wave,
    d_next_r_is: f32,
    d_log_val: f32,
    vp: f32,
}

const DIODE_IS: f32 = 1.0e-10;
const DIODE_VT: f32 = 0.02585;

impl NonlinLane {
    fn new(fs: f32) -> Self {
        const ALPHA: f32 = 0.4;
        let rgk_r = 2.7e3f32;
        let vin_r = 1.0e-9f32;
        let is_r = 1.0e9f32;
        let cgk = Cap::new(1.6e-12, fs, ALPHA);
        let cgp = Cap::new(1.7e-12, fs, ALPHA);
        let cpk = Cap::new(0.33e-12, fs, ALPHA);
        let p1 = Adaptor::parallel(cpk.g, 1.0 / is_r);
        let s1 = Adaptor::series(cgp.r, p1.r);
        let p2 = Adaptor::parallel(cgk.g, s1.g);
        let inv_g = 1.0 / vin_r;
        let p3 = Adaptor::parallel(inv_g, p2.g);
        let s2 = Adaptor::series(rgk_r, p3.r);
        let one_over_vt = (1.0 / DIODE_VT as f64) as f32;
        let next_r_is = s2.r * DIODE_IS;
        let log_val = (next_r_is * one_over_vt).ln();
        Self {
            cgk,
            cgp,
            cpk,
            is_r,
            p1,
            s1,
            p2,
            p3,
            s2,
            d_next_r_is: next_r_is,
            d_log_val: log_val,
            ..Default::default()
        }
    }

    #[inline]
    fn s2_reflected(&mut self) -> f32 {
        self.rgk.b = 0.0;
        // P3
        self.vin.b = self.vs;
        self.inv.b = 0.0 - self.vin.b;
        let c = self.cgk.reflected();
        let cp = self.cgp.reflected();
        let ck = self.cpk.reflected();
        self.isrc.b = 2.0 * (self.is_r * self.is);
        self.p1.w.b = self.p1.p1 * ck + self.p1.p2 * self.isrc.b;
        self.s1.w.b = 0.0 - (cp + self.p1.w.b);
        self.p2.w.b = self.p2.p1 * c + self.p2.p2 * self.s1.w.b;
        self.p3.w.b = self.p3.p1 * self.inv.b + self.p3.p2 * self.p2.w.b;
        self.s2.w.b = 0.0 - (self.rgk.b + self.p3.w.b);
        self.s2.w.b
    }

    #[inline]
    fn s2_incident(&mut self, x: f32) {
        // S2 = Series(rgk, p3)
        let sum = x + (self.rgk.b + self.p3.w.b);
        self.rgk.a = self.rgk.b - self.s2.p1 * sum;
        let x3 = self.p3.w.b - self.s2.p2 * sum;
        self.s2.w.a = x;
        // P3 = Parallel(inv, p2)
        let d3 = self.p2.w.b - self.inv.b;
        let xi = x3 + d3 * self.p3.p2;
        let x2 = x3 + d3 * (0.0 - self.p3.p1);
        self.p3.w.a = x3;
        self.inv.a = xi;
        self.vin.a = 0.0 - xi;
        // P2 = Parallel(cgk, s1)
        let d2 = self.s1.w.b - self.cgk.w.b;
        self.cgk.incident(x2 + d2 * self.p2.p2);
        let xs1 = x2 + d2 * (0.0 - self.p2.p1);
        self.p2.w.a = x2;
        // S1 = Series(cgp, p1)
        let sum1 = xs1 + (self.cgp.w.b + self.p1.w.b);
        self.cgp.incident(self.cgp.w.b - self.s1.p1 * sum1);
        let xp1 = self.p1.w.b - self.s1.p2 * sum1;
        self.s1.w.a = xs1;
        // P1 = Parallel(cpk, isrc)
        let d1 = self.isrc.b - self.cpk.w.b;
        self.cpk.incident(xp1 + d1 * self.p1.p2);
        self.isrc.a = xp1 + d1 * (0.0 - self.p1.p1);
        self.p1.w.a = xp1;
    }

    #[inline]
    fn diode_reflected(&mut self) -> f32 {
        let one_over_vt = (1.0 / DIODE_VT as f64) as f32;
        let mut b = self.d_log_val + (self.d.a + self.d_next_r_is) * one_over_vt;
        b = omega2(b);
        b = self.d.a + (2.0 * self.d_next_r_is - 2.0 * (DIODE_VT * b));
        self.d.b = b;
        b
    }
}

/// `BBDNonlin`: the BBD output-buffer saturation (four lanes).
pub struct BbdNonlin {
    lanes: [NonlinLane; 4],
    lut: NonlinLut,
    drive: f32,
}

impl Default for BbdNonlin {
    fn default() -> Self {
        Self::new()
    }
}

impl BbdNonlin {
    pub fn new() -> Self {
        Self {
            lanes: [NonlinLane::new(48000.0); 4],
            lut: NonlinLut::new(-5.0, 5.0, 1 << 16),
            drive: 1.0,
        }
    }

    pub fn reset(&mut self, sample_rate: f32) {
        for l in self.lanes.iter_mut() {
            let d = l.d;
            *l = NonlinLane::new(sample_rate);
            l.d = d; // the diode node is not rebuilt upstream
        }
    }

    pub fn set_drive(&mut self, d: f32) {
        self.drive = d;
    }

    #[inline]
    pub fn process_sample(&mut self, vg: [f32; 4]) -> [f32; 4] {
        let mut out = [0.0f32; 4];
        for k in 0..4 {
            let lane = &mut self.lanes[k];
            lane.vs = vg[k];
            let input = 0.1 * vg[k] - 0.001 * lane.vp;
            lane.is = self.lut.lookup(input);
            let r = lane.s2_reflected();
            lane.d.a = r;
            let db = lane.diode_reflected();
            lane.s2_incident(db);
            lane.vp = lane.cpk.voltage();
            let a1 = lane.vp * self.drive;
            let a2 = vg[k] * (1.0 - self.drive);
            out[k] = a1 + a2;
        }
        out
    }
}

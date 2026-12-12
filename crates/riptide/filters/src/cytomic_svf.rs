// SPDX-License-Identifier: GPL-3.0-or-later
//! Andy Simper's (Cytomic) trapezoidal SVF for up to four channels: port of sst-filters
//! `CytomicSVF.h` (including `CytomicSVFGainAt` / `CytomicSVFGainProfile`). Copyright 2019-2025
//! the Surge Synth Team, GPL-3.0-or-later.
//!
//! Upstream quirk kept: the stereo `set_coeff_stereo` loads the bell/shelf amplitudes into the
//! lanes swapped (lane 0, the left channel, gets the right amplitude and vice versa), exactly as
//! `SIMD_MM(set_ps)(0, 0, ampL, ampR)` does upstream.

use crate::local_bb::*;
#[allow(unused_imports)]
use symp_riptide_core::util::*;

#[repr(u32)]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Mode {
    Lowpass,
    Highpass,
    Bandpass,
    Notch,
    Peak,
    Allpass,
    Bell,
    LowShelf,
    HighShelf,
}

/// `sst::filters::CytomicSVF` (4 lanes).
#[derive(Clone, Debug)]
pub struct CytomicSVF {
    pub ic1eq: F4,
    pub ic2eq: F4,
    pub g: F4,
    pub k: F4,
    pub gk: F4,
    pub a1: F4,
    pub a2: F4,
    pub a3: F4,
    pub m0: F4,
    pub m1: F4,
    pub m2: F4,
    pub da1: F4,
    pub da2: F4,
    pub da3: F4,
    pub dm0: F4,
    pub dm1: F4,
    pub dm2: F4,
    first_block: bool,
}

impl Default for CytomicSVF {
    fn default() -> Self {
        Self::new()
    }
}

const ONE: F4 = F4::splat(1.0);
const TWO: F4 = F4::splat(2.0);

impl CytomicSVF {
    pub fn new() -> Self {
        CytomicSVF {
            ic1eq: F4::ZERO,
            ic2eq: F4::ZERO,
            g: F4::ZERO,
            k: F4::ZERO,
            gk: F4::ZERO,
            a1: F4::ZERO,
            a2: F4::ZERO,
            a3: F4::ZERO,
            m0: F4::ZERO,
            m1: F4::ZERO,
            m2: F4::ZERO,
            da1: F4::ZERO,
            da2: F4::ZERO,
            da3: F4::ZERO,
            dm0: F4::ZERO,
            dm1: F4::ZERO,
            dm2: F4::ZERO,
            first_block: true,
        }
    }

    /// Clear the integrators.
    pub fn init(&mut self) {
        self.ic1eq = F4::ZERO;
        self.ic2eq = F4::ZERO;
    }

    /// `setCoeff(mode, freq, res, srInv, bellShelfAmp)`: freq in Hz, res 0..1, `bell_shelf_amp`
    /// is linear (Cytomic's 10^(dB/40) is left to the caller).
    pub fn set_coeff(&mut self, mode: Mode, freq: f32, res: f32, sr_inv: f32, bell_shelf_amp: f32) {
        let conorm = clampf(freq * sr_inv, 0.0, 0.499); // stable until nyquist
        let res = clampf(res, 0.0, 0.98);
        let amp = if bell_shelf_amp < 0.001 {
            0.001
        } else {
            bell_shelf_amp
        };
        self.g = F4::splat(fasttan((PI * conorm as f64) as f32));
        self.k = F4::splat((2.0 - 2.0 * res as f64) as f32);
        if mode == Mode::Bell {
            self.k = self.k / F4::splat(amp);
        }
        self.set_coeff_post_gk(mode, F4::splat(amp));
    }

    /// Stereo `setCoeff` (lanes 0 = L, 1 = R; lanes 2, 3 zero as upstream).
    #[allow(clippy::too_many_arguments)]
    pub fn set_coeff_stereo(
        &mut self,
        mode: Mode,
        freq_l: f32,
        freq_r: f32,
        res_l: f32,
        res_r: f32,
        sr_inv: f32,
        amp_l: f32,
        amp_r: f32,
    ) {
        let co_l = PI * clampf(freq_l * sr_inv, 0.0, 0.499) as f64;
        let co_r = PI * clampf(freq_r * sr_inv, 0.0, 0.499) as f64;
        self.g = F4::set_ps(0.0, 0.0, co_r as f32, co_l as f32).map(fasttan);
        let res = F4::set_ps(0.0, 0.0, clampf(res_r, 0.0, 0.98), clampf(res_l, 0.0, 0.98));
        let m = |a: f32| if a < 0.001 { 0.001 } else { a };
        // swapped lanes, as upstream
        let amp = F4::set_ps(0.0, 0.0, m(amp_l), m(amp_r));
        self.k = TWO - TWO * res;
        if mode == Mode::Bell {
            self.k = self.k / amp;
        }
        self.set_coeff_post_gk(mode, amp);
    }

    /// `setCoeff(std::array<Mode, 4>, ...)`: a mode per lane over a shared cutoff.
    pub fn set_coeff_modes(
        &mut self,
        modes: [Mode; 4],
        freq: f32,
        res: f32,
        sr_inv: f32,
        bell_shelf_amp: f32,
    ) {
        let conorm = clampf(freq * sr_inv, 0.0, 0.499);
        let res = clampf(res, 0.0, 0.98);
        let amp = if bell_shelf_amp < 0.001 {
            0.001
        } else {
            bell_shelf_amp
        };
        self.g = F4::splat(fasttan((PI * conorm as f64) as f32));
        let kbase = 2.0f32 - 2.0f32 * res;
        let mut kl = [0.0f32; 4];
        for i in 0..4 {
            kl[i] = if modes[i] == Mode::Bell {
                kbase / amp
            } else {
                kbase
            };
        }
        self.k = F4(kl);
        self.set_coeff_post_gk_modes(modes, F4::splat(amp));
    }

    /// `setCoeffQuadBandpass`: four bandpasses at four cutoffs.
    pub fn set_coeff_quad_bandpass(&mut self, freq: &[f32; 4], res: f32, sr_inv: f32) {
        let mut co = [0.0f32; 4];
        for i in 0..4 {
            co[i] = clampf(freq[i] * sr_inv, 0.0, 0.499);
        }
        self.g = (F4::splat(PI as f32) * F4(co)).map(fasttan);
        self.k = TWO - TWO * F4::splat(clampf(res, 0.0, 0.98));
        self.gk = self.g + self.k;
        self.a1 = ONE / (ONE + self.g * self.gk);
        self.a2 = self.g * self.a1;
        self.a3 = self.g * self.a2;
        self.m0 = F4::ZERO;
        self.m1 = ONE;
        self.m2 = F4::ZERO;
    }

    fn set_a(&mut self) {
        self.gk = self.g + self.k;
        self.a1 = ONE / (ONE + self.g * self.gk);
        self.a2 = self.g * self.a1;
        self.a3 = self.g * self.a2;
    }

    fn set_coeff_post_gk(&mut self, mode: Mode, a: F4) {
        self.set_a();
        let k = self.k;
        let (m0, m1, m2) = match mode {
            Mode::Lowpass => (F4::ZERO, F4::ZERO, ONE),
            Mode::Bandpass => (F4::ZERO, ONE, F4::ZERO),
            Mode::Highpass => (ONE, F4::ZERO - k, F4::splat(-1.0)),
            Mode::Notch => (ONE, F4::ZERO - k, F4::ZERO),
            Mode::Peak => (ONE, F4::ZERO - k, F4::splat(-2.0)),
            Mode::Allpass => (ONE, F4::splat(-2.0) * k, F4::ZERO),
            Mode::Bell => (ONE, k * (a * a - ONE), F4::ZERO),
            Mode::LowShelf => (ONE, k * (a - ONE), a * a - ONE),
            Mode::HighShelf => (a * a, (k * (ONE - a)) * a, ONE - a * a),
        };
        self.m0 = m0;
        self.m1 = m1;
        self.m2 = m2;
    }

    fn set_coeff_post_gk_modes(&mut self, modes: [Mode; 4], a4: F4) {
        self.set_a();
        let (mut l0, mut l1, mut l2) = ([0.0f32; 4], [0.0f32; 4], [0.0f32; 4]);
        for i in 0..4 {
            let kv = self.k[i];
            let a = a4[i];
            let (x0, x1, x2) = match modes[i] {
                Mode::Lowpass => (0.0, 0.0, 1.0),
                Mode::Bandpass => (0.0, 1.0, 0.0),
                Mode::Highpass => (1.0, -kv, -1.0),
                Mode::Notch => (1.0, -kv, 0.0),
                Mode::Peak => (1.0, -kv, -2.0),
                Mode::Allpass => (1.0, -2.0 * kv, 0.0),
                Mode::Bell => (1.0, kv * (a * a - 1.0), 0.0),
                Mode::LowShelf => (1.0, kv * (a - 1.0), a * a - 1.0),
                Mode::HighShelf => (a * a, a * kv * (1.0 - a), 1.0 - a * a),
            };
            l0[i] = x0;
            l1[i] = x1;
            l2[i] = x2;
        }
        self.m0 = F4(l0);
        self.m1 = F4(l1);
        self.m2 = F4(l2);
    }

    /// Copy another filter's coefficients (and ramps).
    pub fn fetch_coeffs(&mut self, that: &CytomicSVF) {
        self.g = that.g;
        self.k = that.k;
        self.gk = that.gk;
        self.a1 = that.a1;
        self.a2 = that.a2;
        self.a3 = that.a3;
        self.da1 = that.da1;
        self.da2 = that.da2;
        self.da3 = that.da3;
        self.m0 = that.m0;
        self.m1 = that.m1;
        self.m2 = that.m2;
    }

    /// `stepSSE`.
    #[inline]
    pub fn step4(&mut self, vin: F4) -> F4 {
        let v3 = vin - self.ic2eq;
        let v1 = self.a1 * self.ic1eq + self.a2 * v3;
        let v2 = self.ic2eq + (self.a2 * self.ic1eq + self.a3 * v3);
        self.ic1eq = TWO * v1 - self.ic1eq;
        self.ic2eq = TWO * v2 - self.ic2eq;
        self.m0 * vin + (self.m1 * v1 + self.m2 * v2)
    }

    /// `step(that, V)`.
    #[inline]
    pub fn step(&mut self, v: &mut f32) {
        *v = self.step4(F4::set_ps(0.0, 0.0, 0.0, *v))[0];
    }

    /// `step(that, L, R)`.
    #[inline]
    pub fn step_stereo(&mut self, l: &mut f32, r: &mut f32) {
        let o = self.step4(F4::set_ps(0.0, 0.0, *r, *l));
        *l = o[0];
        *r = o[1];
    }

    /// `step(that, A, B, C, D)`.
    #[inline]
    pub fn step_quad(&mut self, v: &mut [f32; 4]) {
        *v = self.step4(F4(*v)).0;
    }

    fn ramp(&mut self, block_size: usize, prior: [F4; 6]) {
        let mut prior = prior;
        if self.first_block {
            prior = [self.a1, self.a2, self.a3, self.m0, self.m1, self.m2];
            self.first_block = false;
        }
        let obs = F4::splat(1.0f32 / block_size as f32);
        self.da1 = (self.a1 - prior[0]) * obs;
        self.a1 = prior[0];
        self.da2 = (self.a2 - prior[1]) * obs;
        self.a2 = prior[1];
        self.da3 = (self.a3 - prior[2]) * obs;
        self.a3 = prior[2];
        self.dm0 = (self.m0 - prior[3]) * obs;
        self.m0 = prior[3];
        self.dm1 = (self.m1 - prior[4]) * obs;
        self.m1 = prior[4];
        self.dm2 = (self.m2 - prior[5]) * obs;
        self.m2 = prior[5];
    }

    fn prior(&self) -> [F4; 6] {
        [self.a1, self.a2, self.a3, self.m0, self.m1, self.m2]
    }

    /// `setCoeffForBlock<blockSize>(mode, ...)`: ramp to the new coefficients over the block.
    pub fn set_coeff_for_block(
        &mut self,
        block_size: usize,
        mode: Mode,
        freq: f32,
        res: f32,
        sr_inv: f32,
        bell_shelf_amp: f32,
    ) {
        let p = self.prior();
        self.set_coeff(mode, freq, res, sr_inv, bell_shelf_amp);
        self.ramp(block_size, p);
    }

    #[allow(clippy::too_many_arguments)]
    pub fn set_coeff_for_block_stereo(
        &mut self,
        block_size: usize,
        mode: Mode,
        freq_l: f32,
        freq_r: f32,
        res_l: f32,
        res_r: f32,
        sr_inv: f32,
        amp_l: f32,
        amp_r: f32,
    ) {
        let p = self.prior();
        self.set_coeff_stereo(mode, freq_l, freq_r, res_l, res_r, sr_inv, amp_l, amp_r);
        self.ramp(block_size, p);
    }

    pub fn set_coeff_for_block_quad_bandpass(
        &mut self,
        block_size: usize,
        freq: &[f32; 4],
        res: f32,
        sr_inv: f32,
    ) {
        let p = self.prior();
        self.set_coeff_quad_bandpass(freq, res, sr_inv);
        self.ramp(block_size, p);
    }

    pub fn retain_coeff_for_block(&mut self) {
        self.da1 = F4::ZERO;
        self.da2 = F4::ZERO;
        self.da3 = F4::ZERO;
        self.dm0 = F4::ZERO;
        self.dm1 = F4::ZERO;
        self.dm2 = F4::ZERO;
    }

    #[inline(always)]
    fn advance(&mut self) {
        self.a1 = self.a1 + self.da1;
        self.a2 = self.a2 + self.da2;
        self.a3 = self.a3 + self.da3;
        self.m1 = self.m1 + self.dm1;
        self.m2 = self.m2 + self.dm2;
        self.m0 = self.m0 + self.dm0;
    }

    pub fn process_block_step(&mut self, l: &mut f32) {
        self.step(l);
        self.advance();
    }
    pub fn process_block_step_stereo(&mut self, l: &mut f32, r: &mut f32) {
        self.step_stereo(l, r);
        self.advance();
    }
    pub fn process_block_step_quad(&mut self, v: &mut [f32; 4]) {
        self.step_quad(v);
        self.advance();
    }

    pub fn process_block(&mut self, input: &[f32], out: &mut [f32]) {
        for (o, i) in out.iter_mut().zip(input) {
            *o = *i;
            self.process_block_step(o);
        }
    }

    pub fn process_block_stereo(
        &mut self,
        in_l: &[f32],
        in_r: &[f32],
        out_l: &mut [f32],
        out_r: &mut [f32],
    ) {
        let n = in_l.len().min(in_r.len()).min(out_l.len()).min(out_r.len());
        for k in 0..n {
            let (mut a, mut b) = (in_l[k], in_r[k]);
            self.process_block_step_stereo(&mut a, &mut b);
            out_l[k] = a;
            out_r[k] = b;
        }
    }

    /// `processBlockQuad`: one input into four lanes.
    pub fn process_block_quad(&mut self, input: &[f32], out: [&mut [f32]; 4]) {
        let [oa, ob, oc, od] = out;
        for k in 0..input.len() {
            let mut v = [input[k]; 4];
            self.process_block_step_quad(&mut v);
            oa[k] = v[0];
            ob[k] = v[1];
            oc[k] = v[2];
            od[k] = v[3];
        }
    }
}

// ------------------------------------------------------------------------------------------------
// analytic response (CytomicSVFGainAt)
// ------------------------------------------------------------------------------------------------

#[derive(Clone, Copy, Debug)]
struct C64(f64, f64);
impl C64 {
    fn add(self, o: C64) -> C64 {
        C64(self.0 + o.0, self.1 + o.1)
    }
    fn mul(self, o: C64) -> C64 {
        C64(self.0 * o.0 - self.1 * o.1, self.0 * o.1 + self.1 * o.0)
    }
    fn scale(self, s: f64) -> C64 {
        C64(self.0 * s, self.1 * s)
    }
    fn addr(self, s: f64) -> C64 {
        C64(self.0 + s, self.1)
    }
    fn div(self, o: C64) -> C64 {
        let d = o.0 * o.0 + o.1 * o.1;
        C64(
            (self.0 * o.0 + self.1 * o.1) / d,
            (self.1 * o.0 - self.0 * o.1) / d,
        )
    }
    fn abs(self) -> f64 {
        (self.0 * self.0 + self.1 * self.1).sqrt()
    }
}

/// `CytomicSVFGainAt`: analytic magnitude at `at_frequency` Hz (evaluated at 48 kHz, as
/// upstream).
pub fn cytomic_svf_gain_at(
    mode: Mode,
    cutoff: f32,
    res: f32,
    bell_shelf_amp: f32,
    at_frequency: f32,
) -> f32 {
    let sr_inv = 1.0f64 / 48000.0;
    let c = cutoff as f64 * sr_inv;
    let g = (PI * c).tan();
    let w = 2.0 * PI * at_frequency as f64 * sr_inv;
    let z = C64(w.cos(), w.sin());
    let k = (2.0f32 - 2.0 * res) as f64;
    let zp1 = z.addr(1.0);
    let zm1 = z.addr(-1.0);
    let zp1_sqrd = zp1.mul(zp1);
    let zm1_sqrd = zm1.mul(zm1);
    let m1p_zsqrd = z.mul(z).addr(-1.0);
    let den_std = zm1_sqrd
        .add(zp1_sqrd.scale(g * g))
        .add(m1p_zsqrd.scale(g * k));

    let r = match mode {
        Mode::Lowpass => zp1_sqrd.scale(g * g).div(den_std),
        Mode::Bandpass => m1p_zsqrd.scale(g).div(den_std),
        Mode::Highpass => zm1_sqrd.div(den_std),
        Mode::Notch => zm1_sqrd.add(zp1_sqrd.scale(g * g)).div(den_std),
        Mode::Peak => {
            let n1 = z.scale(g - 1.0).addr(1.0 + g);
            let n2 = z.scale(1.0 + g).addr(-1.0 + g);
            n1.mul(n2).div(den_std)
        }
        Mode::Allpass => C64(1.0, 0.0),
        Mode::Bell => {
            let a = bell_shelf_amp as f64;
            let m0 = 1.0;
            let m1 = (-1.0 + a * a) * k / a;
            let num = m1p_zsqrd.scale(g * k * m0).add(
                zp1.scale(g)
                    .mul(zm1.scale(m1))
                    .add(zm1_sqrd.add(zp1_sqrd.scale(g * g)).scale(m0))
                    .scale(a),
            );
            let den = m1p_zsqrd
                .scale(g * k)
                .add(zm1_sqrd.add(zp1_sqrd.scale(g * g)).scale(a));
            num.div(den)
        }
        Mode::LowShelf => {
            let a = bell_shelf_amp as f64;
            let m0 = 1.0;
            let m1 = (-1.0 + a) * k;
            let m2 = -1.0 + a * a;
            let num = zm1_sqrd
                .scale(a * m0)
                .add(zp1_sqrd.scale(g * g * (m0 + m2)))
                .add(m1p_zsqrd.scale(a.sqrt() * g * (k * m0 + m1)));
            let den = zm1_sqrd
                .scale(a)
                .add(zp1_sqrd.scale(g * g))
                .add(m1p_zsqrd.scale(a.sqrt() * g * k));
            num.div(den)
        }
        Mode::HighShelf => {
            let a = bell_shelf_amp as f64;
            let sa = a.sqrt();
            let m0 = a * a;
            let m1 = -(-1.0 + a) * a * k;
            let m2 = 1.0 - a * a;
            let np1 = zp1.scale(sa * g);
            let np2 = zm1.scale(m1).add(zp1.scale(sa * g * m2));
            let np3 = zm1_sqrd
                .add(zp1_sqrd.scale(a * g * g))
                .add(m1p_zsqrd.scale(sa * g * k));
            let num = np1.mul(np2).add(np3.scale(m0));
            let den = zm1_sqrd
                .add(zp1_sqrd.scale(a * g * g))
                .add(m1p_zsqrd.scale(sa * g * k));
            num.div(den)
        }
    };
    r.abs() as f32
}

/// `CytomicSVFGainProfile`: `freq_out.len()` points from 10 Hz to 15 kHz (log-ish spacing).
pub fn cytomic_svf_gain_profile(
    mode: Mode,
    cutoff: f32,
    res: f32,
    bell_shelf_amp: f32,
    freq_out: &mut [f32],
    gain_out: &mut [f32],
) {
    let n = freq_out.len().min(gain_out.len());
    let lo_freq = 10.0f32;
    let d_freq = 15000.0f32 - lo_freq;
    for i in 0..n {
        let n2 = 2.0f64.powf(i as f64 * 1.0 / (n as f64 - 1.0));
        let freq = lo_freq as f64 + (n2 - 1.0) * d_freq as f64;
        freq_out[i] = freq as f32;
        gain_out[i] = cytomic_svf_gain_at(mode, cutoff, res, bell_shelf_amp, freq as f32);
    }
}

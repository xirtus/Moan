// SPDX-License-Identifier: GPL-3.0-or-later
//! Port of Surge XT `dsp/effects/VocoderEffect.{h,cpp}` and `dsp/filters/VectorizedSVFilter.{h,cpp}`.
//! Copyright the Surge Synth Team; Vember Audio (pre-2018).
//!
//! Parameter groups: Input (0-2), Filter Bank (3-7), Carrier/Modulator (8-10), Output (11).
//! The modulator is read from `Storage::audio_in` (the non-oversampled audio input).

use core::f64::consts::PI;
use symp_riptide_core::consts::*;
use symp_riptide_core::ctrltypes::Ct;
use symp_riptide_core::fx::{reset_ctrltypes, Effect, EffectStatics, FxCtx};
use symp_riptide_core::params::Parameter;
use symp_riptide_core::storage::Storage;
#[allow(unused_imports)]
use symp_riptide_core::util::*;

use crate::local_bb::lipol::LipolPsBlock;

pub const VOC_INPUT_GAIN: usize = 0;
pub const VOC_INPUT_GATE: usize = 1;
pub const VOC_ENVFOLLOW: usize = 2;
pub const VOC_Q: usize = 3;
pub const VOC_SHIFT: usize = 4;
pub const VOC_NUM_BANDS: usize = 5;
pub const VOC_MINFREQ: usize = 6;
pub const VOC_MAXFREQ: usize = 7;
pub const VOC_MOD_INPUT: usize = 8;
pub const VOC_MOD_RANGE: usize = 9;
pub const VOC_MOD_CENTER: usize = 10;
pub const VOC_MIX: usize = 11;

pub const VIM_MONO: i32 = 0;
pub const VIM_LEFT: i32 = 1;
pub const VIM_RIGHT: i32 = 2;
pub const VIM_STEREO: i32 = 3;

pub const N_VOCODER_BANDS: usize = 20;
const VOC_VECTOR_SIZE: usize = N_VOCODER_BANDS >> 2;

const VOCODER_FREQ_VSM201: [f32; N_VOCODER_BANDS] = [
    180.0, 219.0, 266.0, 324.0, 394.0, 480.0, 584.0, 711.0, 865.0, 1053.0, 1281.0, 1559.0, 1898.0,
    2309.0, 2810.0, 3420.0, 4162.0, 5064.0, 6163.0, 7500.0,
];

type V4 = [f32; 4];

/// `VectorizedSVFilter`: four 2x-cascaded Chamberlin SVF bandpasses.
#[derive(Clone, Copy, Default)]
struct VectorizedSvFilter {
    l1: V4,
    b1: V4,
    l2: V4,
    b2: V4,
    f1: V4,
    f2: V4,
    q: V4,
}

impl VectorizedSvFilter {
    fn calc_f(omega: f32) -> f32 {
        (2.0 * (PI * omega as f64).sin()) as f32
    }

    fn set_coeff(&mut self, omega: &[f32; 4], qval: f32, spread: f32) {
        let qv = 1.0 / qval;
        for i in 0..4 {
            self.f1[i] = Self::calc_f(omega[i] * (1.0 - spread));
            self.f2[i] = Self::calc_f(omega[i] * (1.0 + spread));
            self.q[i] = qv;
        }
    }

    fn copy_coeff(&mut self, o: &VectorizedSvFilter) {
        self.f1 = o.f1;
        self.f2 = o.f2;
        self.q = o.q;
    }

    #[inline]
    fn calc_bpf(&mut self, input: V4) -> V4 {
        let mut out = [0.0; 4];
        for i in 0..4 {
            self.l1[i] = self.f1[i] * self.b1[i] + self.l1[i];
            let h1 = (input[i] * self.q[i] - self.l1[i]) - self.q[i] * self.b1[i];
            self.b1[i] = self.f1[i] * h1 + self.b1[i];
            self.l2[i] = self.f2[i] * self.b2[i] + self.l2[i];
            let h2 = (self.b1[i] * self.q[i] - self.l2[i]) - self.q[i] * self.b2[i];
            self.b2[i] = self.f2[i] * h2 + self.b2[i];
            out[i] = self.b2[i];
        }
        out
    }
}

#[inline]
fn vsum(x: V4) -> f32 {
    (x[0] + x[2]) + (x[1] + x[3])
}

pub struct VocoderEffect {
    carrier_l: [VectorizedSvFilter; VOC_VECTOR_SIZE],
    carrier_r: [VectorizedSvFilter; VOC_VECTOR_SIZE],
    modulator: [VectorizedSvFilter; VOC_VECTOR_SIZE],
    modulator_r: [VectorizedSvFilter; VOC_VECTOR_SIZE],
    env_f: [V4; VOC_VECTOR_SIZE],
    env_fr: [V4; VOC_VECTOR_SIZE],
    gain: LipolPsBlock,
    gain_r: LipolPsBlock,
    modulator_mode: i32,
    wet: f32,
    bi: usize,
    active_bands: i32,
    ringout: i32,
    pending_init: bool,
}

pub fn default_min_freq() -> f32 {
    12.0 * (VOCODER_FREQ_VSM201[0] / 440.0).ln() / 2.0f32.ln()
}
pub fn default_max_freq() -> f32 {
    12.0 * (VOCODER_FREQ_VSM201[N_VOCODER_BANDS - 1] / 440.0).ln() / 2.0f32.ln()
}

impl VocoderEffect {
    pub fn new(_storage: &Storage) -> Self {
        let mut s = Self {
            carrier_l: Default::default(),
            carrier_r: Default::default(),
            modulator: Default::default(),
            modulator_r: Default::default(),
            env_f: [[0.0; 4]; VOC_VECTOR_SIZE],
            env_fr: [[0.0; 4]; VOC_VECTOR_SIZE],
            gain: LipolPsBlock::new(),
            gain_r: LipolPsBlock::new(),
            modulator_mode: 0,
            wet: 1.0,
            bi: 0,
            active_bands: N_VOCODER_BANDS as i32,
            ringout: 0,
            pending_init: false,
        };
        s.gain.set_blocksize(BLOCK_SIZE);
        s.gain_r.set_blocksize(BLOCK_SIZE);
        s
    }

    fn setvars(&mut self, ctx: &FxCtx, _init: bool) {
        let fx = &ctx.fx;
        let s = ctx.storage;
        // upstream reads the int through pd_float (always 0); harmless as both paths set equal coeffs
        self.modulator_mode = fx.i(VOC_MOD_INPUT);
        self.wet = fx.f(VOC_MIX);
        let mut freq = [0.0f32; 4];
        let mut freq_m = [0.0f32; 4];
        let q = 20.0 * (1.0 + 0.5 * fx.f(VOC_Q));
        let spread = 0.4 / q;

        self.active_bands = fx.i(VOC_NUM_BANDS);
        // FIXME (upstream) - adjust the UI to be chunks of 4
        self.active_bands -= self.active_bands % 4;
        let ab = self.active_bands;

        // We need to clamp these in reasonable ranges
        let mut flo = limit_range(fx.f(VOC_MINFREQ), -36.0, 36.0);
        let mut fhi = limit_range(fx.f(VOC_MAXFREQ), 0.0, 60.0);
        if flo > fhi {
            core::mem::swap(&mut flo, &mut fhi);
        }
        let df = (fhi - flo) / (ab - 1) as f32;
        let hzlo = 440.0 * 2.0f32.powf(flo / 12.0);
        let dhz = 2.0f32.powf(df / 12.0);
        let mut fb = hzlo;
        let mut mb = fb;
        let mut mdhz = dhz;
        let mut sep_mod = false;
        let mc = fx.f(VOC_MOD_CENTER);
        let mx = fx.f(VOC_MOD_RANGE);
        if mc != 0.0 || mx != 0.0 {
            sep_mod = true;
            let f_dist = fhi - flo;
            let f_dist_half = f_dist / 2.0;
            // that 0.3 is a tuning choice about how far we can move center
            let m_mid = f_dist_half as f64 + flo as f64 + 0.3 * mc as f64 * f_dist_half as f64;
            // as is that 0.7
            let m_lo = m_mid - f_dist_half as f64 * (1.0 + 0.7 * mx as f64);
            let mut d_m = f_dist_half as f64 * 2.0 * (1.0 + 0.7 * mx as f64) / (ab - 1) as f64;
            let m_hi = m_lo + d_m * (ab - 1) as f64;
            if m_hi > 60.0 {
                d_m = (60.0 - m_lo) / (ab - 1) as f64;
            }
            mb = (440.0 * 2.0f32.powf((m_lo / 12.0) as f32) as f64) as f32;
            mdhz = 2.0f32.powf((d_m / 12.0) as f32);
        }

        let mut i = 0;
        while i < ab && (i as usize) < N_VOCODER_BANDS {
            freq[(i & 3) as usize] = fb * s.samplerate_inv;
            freq_m[(i & 3) as usize] = mb * s.samplerate_inv;
            if (i & 3) == 3 {
                let j = (i >> 2) as usize;
                self.carrier_l[j].set_coeff(&freq, q, spread);
                let cl = self.carrier_l[j];
                self.carrier_r[j].copy_coeff(&cl);
                if sep_mod {
                    self.modulator[j].set_coeff(&freq_m, q, spread);
                    if self.modulator_mode == VIM_STEREO {
                        self.modulator_r[j].set_coeff(&freq_m, q, spread);
                    } else {
                        let m = self.modulator[j];
                        self.modulator_r[j].copy_coeff(&m);
                    }
                } else {
                    let cr = self.carrier_r[j];
                    self.modulator[j].copy_coeff(&cl);
                    self.modulator_r[j].copy_coeff(&cr);
                }
            }
            fb *= dhz;
            mb *= mdhz;
            i += 1;
        }
    }
}

impl Effect for VocoderEffect {
    fn init(&mut self, ctx: &FxCtx) {
        self.setvars(ctx, true);
    }

    fn process(
        &mut self,
        ctx: &FxCtx,
        data_l: &mut [f32; BLOCK_SIZE],
        data_r: &mut [f32; BLOCK_SIZE],
    ) {
        if self.pending_init {
            self.pending_init = false;
            self.init(ctx);
        }
        let s = ctx.storage;
        let fx = &ctx.fx;
        self.bi = (self.bi + 1) & 0x3f;
        if self.bi == 0 {
            self.setvars(ctx, false);
        }
        self.modulator_mode = fx.i(VOC_MOD_INPUT);
        self.wet = fx.f(VOC_MIX);
        let env_f_rate = 0.001 * 2.0f32.powf(4.0 * fx.f(VOC_ENVFOLLOW));

        // the left channel variables are used for mono when stereo is disabled
        let mut mod_in = [0.0f32; BLOCK_SIZE];
        let mut mod_in_r = [0.0f32; BLOCK_SIZE];
        if self.modulator_mode == VIM_MONO {
            for k in 0..BLOCK_SIZE {
                mod_in[k] = s.audio_in[0][k] + s.audio_in[1][k];
            }
        } else {
            mod_in = s.audio_in[0];
            mod_in_r = s.audio_in[1];
        }

        let gain = fx.f(VOC_INPUT_GAIN) + 24.0;
        self.gain.set_target_smoothed(s.db_to_linear(gain));
        self.gain.multiply_block(&mut mod_in);
        self.gain_r.set_target_smoothed(s.db_to_linear(gain));
        self.gain_r.multiply_block(&mut mod_in_r);

        let rate = env_f_rate;
        let ratem1 = 1.0 - env_f_rate;
        let gate = s.db_to_linear(fx.f(VOC_INPUT_GATE) + gain);
        let gate_level = gate * gate;
        const MAX_LEVEL: f32 = 6.0;
        let nvec = ((self.active_bands >> 2).max(0) as usize).min(VOC_VECTOR_SIZE);
        let in_mul = 1.0 - self.wet;

        let env = |e: &mut V4, m: V4| -> V4 {
            let mut o = [0.0; 4];
            for i in 0..4 {
                let mut v = (m[i] * m[i]).min(MAX_LEVEL);
                if !(v >= gate_level) {
                    v = 0.0;
                }
                e[i] = e[i] * ratem1 + rate * v;
                // vSqrtFast = rcp(rsqrt(x)): computed exactly
                o[i] = e[i].sqrt();
            }
            o
        };

        let mm = self.modulator_mode;
        if mm == VIM_MONO || mm == VIM_LEFT || mm == VIM_RIGHT {
            let input = if mm == VIM_RIGHT { &mod_in_r } else { &mod_in };
            for k in 0..BLOCK_SIZE {
                let inp = [input[k]; 4];
                let (l, r) = (data_l[k], data_r[k]);
                let mut lsum = [0.0f32; 4];
                let mut rsum = [0.0f32; 4];
                for j in 0..nvec {
                    let m = self.modulator[j].calc_bpf(inp);
                    let m = env(&mut self.env_f[j], m);
                    let cl = self.carrier_l[j].calc_bpf([l * m[0], l * m[1], l * m[2], l * m[3]]);
                    let cr = self.carrier_r[j].calc_bpf([r * m[0], r * m[1], r * m[2], r * m[3]]);
                    for i in 0..4 {
                        lsum[i] += cl[i];
                        rsum[i] += cr[i];
                    }
                }
                data_l[k] = data_l[k] * in_mul + self.wet * vsum(lsum) * 4.0;
                data_r[k] = data_r[k] * in_mul + self.wet * vsum(rsum) * 4.0;
            }
        } else if mm == VIM_STEREO {
            for k in 0..BLOCK_SIZE {
                let in_l = [mod_in[k]; 4];
                let in_r = [mod_in_r[k]; 4];
                let (l, r) = (data_l[k], data_r[k]);
                let mut lsum = [0.0f32; 4];
                let mut rsum = [0.0f32; 4];
                for j in 0..nvec {
                    let ml = self.modulator[j].calc_bpf(in_l);
                    let mr = self.modulator_r[j].calc_bpf(in_r);
                    let ml = env(&mut self.env_f[j], ml);
                    let mr = env(&mut self.env_fr[j], mr);
                    let cl =
                        self.carrier_l[j].calc_bpf([l * ml[0], l * ml[1], l * ml[2], l * ml[3]]);
                    let cr =
                        self.carrier_r[j].calc_bpf([r * mr[0], r * mr[1], r * mr[2], r * mr[3]]);
                    for i in 0..4 {
                        lsum[i] += cl[i];
                        rsum[i] += cr[i];
                    }
                }
                data_l[k] = data_l[k] * in_mul + self.wet * vsum(lsum) * 4.0;
                data_r[k] = data_r[k] * in_mul + self.wet * vsum(rsum) * 4.0;
            }
        }
    }

    fn suspend(&mut self) {
        self.pending_init = true;
    }

    fn get_ringout_decay(&self) -> i32 {
        500
    }
    fn ringout_mut(&mut self) -> &mut i32 {
        &mut self.ringout
    }
}

impl EffectStatics for VocoderEffect {
    fn init_ctrltypes(p: &mut [Parameter; N_FX_PARAMS]) {
        reset_ctrltypes(p);
        p[VOC_INPUT_GAIN].set_type_with_label(Ct::decibel, "Gain");
        p[VOC_INPUT_GATE].set_type_with_label(Ct::decibel_attenuation_large, "Gate");
        p[VOC_ENVFOLLOW].set_type_with_label(Ct::percent, "Env Follow");
        p[VOC_Q].set_type_with_label(Ct::percent_bipolar, "Q");
        p[VOC_NUM_BANDS].set_type_with_label(Ct::vocoder_bandcount, "Bands");
        p[VOC_MINFREQ].set_type_with_label(Ct::freq_vocoder_low, "Min Frequency");
        p[VOC_MAXFREQ].set_type_with_label(Ct::freq_vocoder_high, "Max Frequency");
        p[VOC_MOD_INPUT].set_type_with_label(Ct::vocoder_modulator_mode, "Input");
        p[VOC_MOD_RANGE].set_type_with_label(Ct::percent_bipolar, "Range");
        p[VOC_MOD_CENTER].set_type_with_label(Ct::percent_bipolar, "Center");
        p[VOC_MIX].set_type_with_label(Ct::percent, "Mix");
        // VOC_SHIFT is unused (ct_none)
    }

    fn init_default_values(p: &mut [Parameter; N_FX_PARAMS]) {
        p[VOC_INPUT_GAIN].val.f = 0.0;
        p[VOC_INPUT_GATE].val.f = -96.0;
        p[VOC_ENVFOLLOW].val.f = 0.0;
        p[VOC_Q].val.f = 0.0;
        p[VOC_NUM_BANDS].val.i = N_VOCODER_BANDS as i32;
        p[VOC_MINFREQ].val.f = default_min_freq();
        p[VOC_MAXFREQ].val.f = default_max_freq();
        p[VOC_MOD_RANGE].val.f = 0.0;
        p[VOC_MOD_CENTER].val.f = 0.0;
        p[VOC_MOD_INPUT].val.i = 0;
        p[VOC_MIX].val.f = 1.0;
    }

    fn handle_streaming_mismatches(p: &mut [Parameter; N_FX_PARAMS], srev: i32, _crev: i32) {
        if srev <= 10 {
            p[VOC_NUM_BANDS].val.i = N_VOCODER_BANDS as i32;
            p[VOC_MINFREQ].val.f = default_min_freq();
            p[VOC_MAXFREQ].val.f = default_max_freq();
            p[VOC_MOD_RANGE].val.f = 0.0;
            p[VOC_MOD_CENTER].val.f = 0.0;
            p[VOC_MOD_INPUT].val.i = 0;
            p[VOC_MIX].val.f = 1.0;
        }
    }
}

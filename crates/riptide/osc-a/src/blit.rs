// SPDX-License-Identifier: GPL-3.0-or-later
//! `AbstractBlitOscillator` shared state: port of Surge XT `dsp/oscillators/OscillatorBase.h`
//! and the `AbstractBlitOscillator` parts of `ClassicOscillator.cpp`.
//! Copyright 2018-2026 the Surge Synth Team; 2004-2018 Claes Johanson / Vember Audio.
//! GPL-3.0-or-later.
use crate::local_bb::{DriftLfo, UnisonSetup};
use symp_riptide_core::consts::*;
use symp_riptide_core::storage::Storage;

/// Length of the BLIT oscillator ring buffers (`OB_LENGTH + FIRipol_N`).
pub const OBUF_LEN: usize = OB_LENGTH + FIRIPOL_N;

/// Fields of Surge's `AbstractBlitOscillator` (minus the `Oscillator` base, which each
/// oscillator carries itself).
#[derive(Clone)]
pub struct BlitBase {
    pub oscbuffer: [f32; OBUF_LEN],
    pub oscbuffer_r: [f32; OBUF_LEN],
    pub dcbuffer: [f32; OBUF_LEN],
    /// `osc_out`, `osc_out2`, `osc_outR`, `osc_out2R` (only lane 0 of the SSE registers is used).
    pub osc_out: f32,
    pub osc_out2: f32,
    pub osc_out_r: f32,
    pub osc_out2_r: f32,
    pub integrator_hpf: f32,
    pub pitchmult: f32,
    pub pitchmult_inv: f32,
    pub bufpos: usize,
    pub n_unison: i32,
    pub out_attenuation: f32,
    pub out_attenuation_inv: f32,
    pub detune_bias: f32,
    pub detune_offset: f32,
    pub oscstate: [f32; MAX_UNISON],
    pub syncstate: [f32; MAX_UNISON],
    pub rate: [f32; MAX_UNISON],
    pub drift_lfo: [DriftLfo; MAX_UNISON],
    pub pan_l: [f32; MAX_UNISON],
    pub pan_r: [f32; MAX_UNISON],
    pub state: [i32; MAX_UNISON],
}

impl BlitBase {
    /// `AbstractBlitOscillator::AbstractBlitOscillator`.
    pub fn new(storage: &Storage) -> Self {
        let mut integrator_hpf = 1.0f32 - 2.0f32 * 20.0f32 * storage.samplerate_inv;
        integrator_hpf *= integrator_hpf;
        BlitBase {
            oscbuffer: [0.0; OBUF_LEN],
            oscbuffer_r: [0.0; OBUF_LEN],
            dcbuffer: [0.0; OBUF_LEN],
            osc_out: 0.0,
            osc_out2: 0.0,
            osc_out_r: 0.0,
            osc_out2_r: 0.0,
            integrator_hpf,
            pitchmult: 0.0,
            pitchmult_inv: 0.0,
            bufpos: 0,
            n_unison: 1,
            out_attenuation: 1.0,
            out_attenuation_inv: 1.0,
            detune_bias: 1.0,
            detune_offset: 0.0,
            oscstate: [0.0; MAX_UNISON],
            syncstate: [0.0; MAX_UNISON],
            rate: [0.0; MAX_UNISON],
            drift_lfo: [DriftLfo::new(); MAX_UNISON],
            pan_l: [0.0; MAX_UNISON],
            pan_r: [0.0; MAX_UNISON],
            state: [0; MAX_UNISON],
        }
    }

    /// `AbstractBlitOscillator::prepare_unison` (with `UnisonSetup<float>`).
    pub fn prepare_unison(&mut self, voices: i32) {
        let us = UnisonSetup::new(voices);
        self.out_attenuation_inv = us.attenuation_inv() as f32;
        self.out_attenuation = 1.0f32 / self.out_attenuation_inv;
        self.detune_bias = us.detune_bias() as f32;
        self.detune_offset = us.detune_offset() as f32;
        for v in 0..voices {
            let (l, r) = us.pan_law_f32(v);
            self.pan_l[v as usize] = l;
            self.pan_r[v as usize] = r;
        }
    }

    /// The windowed-sinc impulse convolution shared by the BLIT oscillators: adds
    /// `g * (sinctable[m+k] + lipol * dsinctable[m+k])` into the buffers at `bufpos + delay`.
    #[inline]
    pub fn convolve(
        &mut self,
        storage: &Storage,
        delay: usize,
        m: usize,
        lipol: f32,
        g: f32,
        g_r: f32,
        stereo: bool,
    ) {
        let st = &storage.sinc.sinctable;
        let base = self.bufpos + delay;
        if stereo {
            for k in 0..FIRIPOL_N {
                let s = st[m + k] + st[m + k + FIRIPOL_N] * lipol;
                self.oscbuffer[base + k] += s * g;
                self.oscbuffer_r[base + k] += s * g_r;
            }
        } else {
            for k in 0..FIRIPOL_N {
                let s = st[m + k] + st[m + k + FIRIPOL_N] * lipol;
                self.oscbuffer[base + k] += s * g;
            }
        }
    }

    /// The block epilogue: clear the consumed part of the ring, advance `bufpos`, and on
    /// wrap copy the FIR overlap tail to the front.
    pub fn advance_buffers(&mut self, stereo: bool, with_dc: bool) {
        let bp = self.bufpos;
        self.oscbuffer[bp..bp + BLOCK_SIZE_OS].fill(0.0);
        if stereo {
            self.oscbuffer_r[bp..bp + BLOCK_SIZE_OS].fill(0.0);
        }
        if with_dc {
            self.dcbuffer[bp..bp + BLOCK_SIZE_OS].fill(0.0);
        }
        self.bufpos = (self.bufpos + BLOCK_SIZE_OS) & (OB_LENGTH - 1);

        // each block overlap FIRipol_N samples into the next (due to impulses not being wrapped
        // around the block edges copy the overlapping samples to the new block position
        if self.bufpos == 0 {
            for k in 0..FIRIPOL_N {
                self.oscbuffer[k] = self.oscbuffer[OB_LENGTH + k];
                self.oscbuffer[OB_LENGTH + k] = 0.0;
                if with_dc {
                    self.dcbuffer[k] = self.dcbuffer[OB_LENGTH + k];
                    self.dcbuffer[OB_LENGTH + k] = 0.0;
                }
                if stereo {
                    self.oscbuffer_r[k] = self.oscbuffer_r[OB_LENGTH + k];
                    self.oscbuffer_r[OB_LENGTH + k] = 0.0;
                }
            }
        }
    }
}

/// Surge `mech::rcp` is `_mm_rcp_ss`, a ~12-bit hardware estimate whose exact bits differ
/// between Intel, AMD and ARM (simde/NEON). We use the exact reciprocal instead.
#[inline]
pub fn rcp(x: f32) -> f32 {
    1.0 / x
}

/// `(unsigned int)(float)` conversion as used for the BLIT phase position.
#[inline]
pub fn f2u(x: f32) -> u32 {
    x as u32
}

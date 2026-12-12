// SPDX-License-Identifier: GPL-3.0-or-later
//! FM2 oscillator: port of Surge XT `src/common/dsp/oscillators/FM2Oscillator.cpp/.h`
//! (Copyright 2018-2026 the Surge Synth Team; 2004-2018 Claes Johanson / Vember Audio).
//!
//! A carrier phase-modulated by two ratio-locked sine modulators (with a shared Hz offset and
//! phase) plus self-feedback.

use crate::local_bb::*;
use symp_riptide_core::consts::*;
use symp_riptide_core::ctrltypes::Ct;
use symp_riptide_core::osc::{OscCtx, Oscillator, OscillatorStatics};
use symp_riptide_core::params::{sid, Parameter};
use symp_riptide_core::storage::Storage;
#[allow(unused_imports)]
use symp_riptide_core::util::*;

pub const FM2_M1AMOUNT: usize = 0;
pub const FM2_M1RATIO: usize = 1;
pub const FM2_M2AMOUNT: usize = 2;
pub const FM2_M2RATIO: usize = 3;
pub const FM2_M12OFFSET: usize = 4;
pub const FM2_M12PHASE: usize = 5;
pub const FM2_FEEDBACK: usize = 6;

#[inline]
fn calcmd(x: f64) -> f64 {
    x * x * x * 8.0 * PI_F64
}

pub struct Fm2Oscillator {
    output: [f32; BLOCK_SIZE_OS],
    output_r: [f32; BLOCK_SIZE_OS],
    phase: f64,
    oldout1: f64,
    oldout2: f64,
    omega_prior: f64,
    omega_prior_valid: bool,
    rm1: SurgeQuadrOscRamped,
    rm2: SurgeQuadrOscRamped,
    drift_lfo: DriftLfo,
    fb_val: f32,
    fb_mode: i32,
    fm_depth: LagF64,
    rel_mod_depth1: LagF64,
    rel_mod_depth2: LagF64,
    feedback_depth: LagF64,
    phase_offset: LagF64,
}

impl Fm2Oscillator {
    pub fn new(_storage: &Storage) -> Self {
        Fm2Oscillator {
            output: [0.0; BLOCK_SIZE_OS],
            output_r: [0.0; BLOCK_SIZE_OS],
            phase: 0.0,
            oldout1: 0.0,
            oldout2: 0.0,
            omega_prior: 0.0,
            omega_prior_valid: false,
            rm1: SurgeQuadrOscRamped::new(),
            rm2: SurgeQuadrOscRamped::new(),
            drift_lfo: DriftLfo::new(),
            fb_val: 0.0,
            fb_mode: 0,
            fm_depth: LagF64::new(),
            rel_mod_depth1: LagF64::new(),
            rel_mod_depth2: LagF64::new(),
            feedback_depth: LagF64::new(),
            phase_offset: LagF64::new(),
        }
    }

    #[inline]
    fn pitch_to_omega(storage: &Storage, x: f32) -> f64 {
        2.0 * PI_F64 * MIDI_0_FREQ * storage.note_to_pitch(x) as f64 * storage.dsamplerate_os_inv
    }

    fn process_block_internal(
        &mut self,
        ctx: &OscCtx,
        mode: i32,
        pitch: f32,
        drift: f32,
        stereo: bool,
        fm: Option<&[f32; BLOCK_SIZE_OS]>,
        fmdepth: f32,
    ) {
        let st = ctx.storage;
        let o = &ctx.osc;
        let driftlfo = self.drift_lfo.next(st) * drift;
        let omega = PI_F64.min(Self::pitch_to_omega(st, pitch + driftlfo));

        // Ramp the carrier's phase increment across the block, centered on this block's omega,
        // so that pitch modulation doesn't put sidebands at the block rate. See SineOscillator
        // for why the ramp is centered. The modulators are ramped the same way inside
        // SurgeQuadrOscRamped.
        if !self.omega_prior_valid {
            self.omega_prior = omega;
            self.omega_prior_valid = true;
        }
        let omega_step = (omega - self.omega_prior) * BLOCK_SIZE_OS_INV as f64;
        let mut omega_curr = omega - omega_step * 0.5 * (BLOCK_SIZE_OS - 1) as f64;
        self.omega_prior = omega;

        let sh = o.p(FM2_M12OFFSET).get_extended(o.f(FM2_M12OFFSET)) as f64 * st.dsamplerate_inv;
        self.fb_val = o.p(FM2_FEEDBACK).get_extended(o.f(FM2_FEEDBACK));

        let base = Self::pitch_to_omega(st, pitch + driftlfo);
        self.rm1
            .set_rate(PI_F64.min(base * o.static_i(FM2_M1RATIO) as f64 + sh) as f32);
        self.rm2
            .set_rate(PI_F64.min(base * o.static_i(FM2_M2RATIO) as f64 - sh) as f32);

        let d1 = o.f(FM2_M1AMOUNT) as f64;
        let d2 = o.f(FM2_M2AMOUNT) as f64;
        self.rel_mod_depth1.new_value(calcmd(d1));
        self.rel_mod_depth2.new_value(calcmd(d2));
        self.feedback_depth.new_value(self.fb_val.abs() as f64);
        self.phase_offset
            .new_value(2.0 * PI_F64 * o.f(FM2_M12PHASE) as f64);
        if fm.is_some() {
            self.fm_depth
                .new_value(32.0 * PI_F64 * fmdepth as f64 * fmdepth as f64 * fmdepth as f64);
        }

        for k in 0..BLOCK_SIZE_OS {
            self.rm1.process();
            self.rm2.process();

            let avg = if mode == 1 {
                (self.oldout1 + self.oldout2) / 2.0
            } else {
                self.oldout1
            };
            let fb_amt = if self.fb_val < 0.0 {
                avg * avg * self.feedback_depth.v
            } else {
                avg * self.feedback_depth.v
            };

            let mut out = (self.phase
                + self.rel_mod_depth1.v * self.rm1.r as f64
                + self.rel_mod_depth2.v * self.rm2.r as f64
                + fb_amt
                + self.phase_offset.v) as f32;
            if let Some(m) = fm {
                out = (out as f64 + self.fm_depth.v * m[k] as f64) as f32;
            }

            self.oldout2 = self.oldout1;
            self.oldout1 = out.sin() as f64;
            self.output[k] = self.oldout1 as f32;

            self.phase += omega_curr;
            omega_curr += omega_step;
            if self.phase > 2.0 * PI_F64 {
                self.phase -= 2.0 * PI_F64;
            }

            self.rel_mod_depth1.process();
            self.rel_mod_depth2.process();
            self.feedback_depth.process();
            self.phase_offset.process();
            if fm.is_some() {
                self.fm_depth.process();
            }
        }

        if stereo {
            self.output_r = self.output;
        }
    }
}

impl Oscillator for Fm2Oscillator {
    fn init(&mut self, ctx: &OscCtx, _pitch: f32, is_display: bool, nonzero_init_drift: bool) {
        let st = ctx.storage;
        let o = &ctx.osc;
        self.phase = if is_display || o.retrigger() {
            0.0
        } else {
            2.0 * PI_F64 * st.rand_01() as f64 - PI_F64
        };
        self.oldout1 = 0.0;
        self.oldout2 = 0.0;
        self.drift_lfo.init(nonzero_init_drift, st);
        self.omega_prior_valid = false;
        self.fb_val = 0.0;
        self.fb_mode = 0;
        let ph = (o.f(FM2_M12PHASE) as f64 + self.phase) * 2.0 * PI_F64;
        self.rm1.set_phase(ph as f32);
        self.rm2.set_phase(ph as f32);
        self.phase =
            -ph.sin() * (calcmd(o.f(FM2_M1AMOUNT) as f64) + calcmd(o.f(FM2_M2AMOUNT) as f64)) - ph;
    }

    fn process_block(
        &mut self,
        ctx: &OscCtx,
        pitch: f32,
        drift: f32,
        stereo: bool,
        fm: Option<&[f32; BLOCK_SIZE_OS]>,
        fm_depth: f32,
    ) {
        self.fb_mode = ctx.osc.p(FM2_FEEDBACK).deform_type;
        let mode = if self.fb_mode == 0 { 0 } else { 1 };
        self.process_block_internal(ctx, mode, pitch, drift, stereo, fm, fm_depth);
    }

    fn output(&self) -> &[f32; BLOCK_SIZE_OS] {
        &self.output
    }
    fn output_r(&self) -> &[f32; BLOCK_SIZE_OS] {
        &self.output_r
    }
}

impl OscillatorStatics for Fm2Oscillator {
    fn init_ctrltypes(params: &mut [Parameter], _scene: usize, _oscnum: usize) {
        let p = &mut params[sid::OSC_P0..sid::OSC_P0 + N_OSC_PARAMS];
        p[FM2_M1AMOUNT].set_type_with_label(Ct::percent, "M1 Amount");
        p[FM2_M1RATIO].set_type_with_label(Ct::fmratio_int, "M1 Ratio");
        p[FM2_M2AMOUNT].set_type_with_label(Ct::percent, "M2 Amount");
        p[FM2_M2RATIO].set_type_with_label(Ct::fmratio_int, "M2 Ratio");
        p[FM2_M12OFFSET].set_type_with_label(Ct::freq_fm2_offset, "M1/2 Offset");
        p[FM2_M12PHASE].set_type_with_label(Ct::percent, "M1/2 Phase");
        p[FM2_FEEDBACK].set_type_with_label(Ct::osc_feedback_negative, "Feedback");
    }

    fn init_default_values(params: &mut [Parameter]) {
        let p = &mut params[sid::OSC_P0..sid::OSC_P0 + N_OSC_PARAMS];
        p[FM2_M1AMOUNT].val.f = 0.0;
        p[FM2_M1RATIO].val.i = 1;
        p[FM2_M2AMOUNT].val.f = 0.0;
        p[FM2_M2RATIO].val.i = 1;
        p[FM2_M12OFFSET].val.f = 0.0;
        p[FM2_M12PHASE].val.f = 0.0;
        p[FM2_FEEDBACK].val.f = 0.0;
    }

    fn handle_streaming_mismatches(
        params: &mut [Parameter],
        streaming_revision: i32,
        _current_revision: i32,
    ) {
        if streaming_revision <= 12 {
            params[sid::OSC_P0 + FM2_FEEDBACK].set_type(Ct::osc_feedback);
        }
        if streaming_revision <= 15 {
            params[sid::OSC_RETRIGGER].val.i = 1;
        }
        if streaming_revision <= 21 {
            params[sid::OSC_P0 + FM2_FEEDBACK].deform_type = 0;
        }
        if streaming_revision <= 23 {
            params[sid::OSC_P0 + FM2_M12OFFSET].extend_range = false;
        }
    }
}

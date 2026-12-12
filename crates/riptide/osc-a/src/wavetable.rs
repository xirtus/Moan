// SPDX-License-Identifier: GPL-3.0-or-later
//! Wavetable oscillator: port of Surge XT `dsp/oscillators/WavetableOscillator.cpp/.h`
//! (an `AbstractBlitOscillator`). Copyright 2018-2026 the Surge Synth Team; 2004-2018 Claes
//! Johanson / Vember Audio. GPL-3.0-or-later.
//!
//! Each table sample is emitted as a band-limited step (windowed-sinc impulse of the level
//! change) at its exact sub-sample time, then integrated with a leaky keytracked integrator.
//! Mip-mapped tables are chosen from the playback rate. Morph scans frames (Continuous mode
//! interpolates between frames, the pre-1.4 "legacy" deform matches XT 1.3.4 and earlier);
//! samples (`IS_SAMPLE` tables) play frame after frame, per unison voice, with an optional
//! loop/play count.
use crate::blit::{f2u, rcp, BlitBase};
use crate::local_bb::{clampi, modff, LagF32, LipolPs};
use symp_riptide_core::consts::*;
use symp_riptide_core::ctrltypes::Ct;
use symp_riptide_core::osc::{OscCtx, Oscillator, OscillatorStatics};
use symp_riptide_core::params::{sid, Parameter};
use symp_riptide_core::storage::Storage;
#[allow(unused_imports)]
use symp_riptide_core::util::*;
use symp_riptide_core::wavetable::{wtflags, Wavetable, MAX_MIPMAP_LEVELS};

pub const WT_MORPH: usize = 0;
pub const WT_SKEWV: usize = 1;
pub const WT_SATURATE: usize = 2;
pub const WT_FORMANT: usize = 3;
pub const WT_SKEWH: usize = 4;
pub const WT_UNISON_DETUNE: usize = 5;
pub const WT_UNISON_VOICES: usize = 6;

/// `FeatureDeform` on the Morph parameter's `deform_type`.
pub const XT_134_EARLIER: i32 = 0;
pub const XT_14: i32 = 1 << 0;

/// `SampleUnisonDeform` on the Unison Voices parameter's `deform_type`: what the count means
/// once the wavetable is a sample.
pub const UNISON_VOICES: i32 = 0;
pub const SAMPLE_PLAY_COUNT: i32 = 1;

/// Play count meaning "never stop". Above MAX_UNISON so the whole count range stays literal.
pub const INFINITE_SAMPLELOOP: i32 = MAX_UNISON as i32 + 1;

const HPF_CYCLE_LOSS: f32 = 0.99;

pub const SAMPLES_FOR_DISPLAY: usize = 60;
/// Hard-coded horizontal-skew phase response used by the display (`skewHPhaseResponse`).
pub static SKEW_H_PHASE_RESPONSE: [f64; SAMPLES_FOR_DISPLAY] = [
    0.00, 0.00, 0.01, 0.02, 0.03, 0.03, 0.04, 0.05, 0.06, 0.07, 0.07, 0.08, 0.09, 0.10, 0.11, 0.11,
    0.12, 0.13, 0.14, 0.15, 0.15, 0.16, 0.17, 0.18, 0.19, 0.19, 0.20, 0.21, 0.22, 0.23, 0.23, 0.24,
    0.25, 0.26, 0.27, 0.27, 0.28, 0.29, 0.30, 0.31, 0.32, 0.32, 0.33, 0.34, 0.35, 0.36, 0.37, 0.38,
    0.39, 0.40, 0.41, 0.43, 0.44, 0.46, 0.49, 0.54, 0.70, 0.84, 0.92, 0.97,
];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum DeformSel {
    Legacy,
    Continuous,
    #[allow(dead_code)]
    Morph,
}

#[allow(dead_code)]
pub struct WavetableOscillator {
    output: [f32; BLOCK_SIZE_OS],
    output_r: [f32; BLOCK_SIZE_OS],
    b: BlitBase,
    drift: f32,

    li_hpf: LipolPs,
    li_dc: LipolPs,
    li_integratormult: LipolPs,
    deform_selected: DeformSel,
    first_run: bool,
    oscpitch: [f32; MAX_UNISON],
    dc: f32,
    dc_uni: [f32; MAX_UNISON],
    last_level: [f32; MAX_UNISON],
    pitch: f32,
    mipmap: [i32; MAX_UNISON],
    mipmap_ofs: [i32; MAX_UNISON],
    fm_depth: LagF32,
    hpf_coeff: LagF32,
    integrator_mult: LagF32,
    l_hskew: LagF32,
    l_vskew: LagF32,
    l_clip: LagF32,
    l_shape: LagF32,
    formant_t: f32,
    formant_last: f32,
    pitch_last: f32,
    pitch_t: f32,
    /// Frame position, per unison voice (a sample advances each voice through the table on its
    /// own). A wavetable has one position from Morph written to every sounding voice.
    tableipol: [f32; MAX_UNISON],
    last_tableipol: [f32; MAX_UNISON],
    hskew: f32,
    last_hskew: f32,
    tableid: [i32; MAX_UNISON],
    last_tableid: i32,
    fm_delay: usize,
    nointerp: i32,
    fm_mul_inv: f32,
    /// Plays remaining for sample-mode playback, per voice.
    sampleloop: [i32; MAX_UNISON],
    deform_type: i32,
}

/// Read `TableF32WeakPointers[level][table][index]` with the table/level clamped into range,
/// so a stale index after a table swap cannot read out of bounds (C++ would read garbage).
#[inline]
fn tab(wt: &Wavetable, level: i32, table: i32, index: i32) -> f32 {
    let nl = wt.f32_offsets.len() as i32;
    let l = clampi(level, 0, nl - 1) as usize;
    let t = clampi(table, 0, wt.n_tables as i32 - 1) as usize;
    let s = wt.table_f32(l, t);
    let i = index as usize;
    if i < s.len() {
        s[i]
    } else {
        0.0
    }
}

#[inline]
fn wt_usable(wt: Option<&Wavetable>) -> Option<&Wavetable> {
    match wt {
        Some(w) if w.size > 0 && w.n_tables > 0 && !w.f32_offsets.is_empty() => Some(w),
        _ => None,
    }
}

impl WavetableOscillator {
    pub fn new(storage: &Storage) -> Self {
        WavetableOscillator {
            output: [0.0; BLOCK_SIZE_OS],
            output_r: [0.0; BLOCK_SIZE_OS],
            b: BlitBase::new(storage),
            drift: 0.0,
            li_hpf: LipolPs::new(),
            li_dc: LipolPs::new(),
            li_integratormult: LipolPs::new(),
            deform_selected: DeformSel::Continuous,
            first_run: true,
            oscpitch: [0.0; MAX_UNISON],
            dc: 0.0,
            dc_uni: [0.0; MAX_UNISON],
            last_level: [0.0; MAX_UNISON],
            pitch: 0.0,
            mipmap: [0; MAX_UNISON],
            mipmap_ofs: [0; MAX_UNISON],
            fm_depth: LagF32::new(true),
            hpf_coeff: LagF32::new(true),
            integrator_mult: LagF32::new(true),
            l_hskew: LagF32::new(true),
            l_vskew: LagF32::new(true),
            l_clip: LagF32::new(true),
            l_shape: LagF32::new(true),
            formant_t: 0.0,
            formant_last: 0.0,
            pitch_last: 0.0,
            pitch_t: 0.0,
            tableipol: [0.0; MAX_UNISON],
            last_tableipol: [0.0; MAX_UNISON],
            hskew: 0.0,
            last_hskew: 0.0,
            tableid: [0; MAX_UNISON],
            last_tableid: 0,
            fm_delay: 0,
            nointerp: 0,
            fm_mul_inv: 1.0,
            sampleloop: [0; MAX_UNISON],
            deform_type: XT_14,
        }
    }

    fn read_deform_type(&mut self, ctx: &OscCtx) {
        self.deform_type = ctx.osc.p(WT_MORPH).deform_type;
    }

    fn select_deform(&mut self) {
        self.deform_selected = if self.deform_type == XT_134_EARLIER {
            DeformSel::Legacy
        } else {
            DeformSel::Continuous
        };
    }

    fn get_morph(&self, ctx: &OscCtx) -> f32 {
        if self.deform_type == XT_134_EARLIER {
            self.l_shape.v
        } else {
            limit_range(
                self.l_shape.v + (ctx.osc.f(WT_MORPH) - ctx.osc.static_f(WT_MORPH)),
                0.0,
                1.0,
            )
        }
    }

    #[inline]
    fn distort_level(&self, x: f32) -> f32 {
        let a = self.l_vskew.v * 0.5;
        let clip = self.l_clip.v;
        let x = x - a * x * x + a;
        limit_range(x * (1.0 - clip) + clip * x * x * x, -1.0, 1.0)
    }

    fn update_lagvals(&mut self, ctx: &OscCtx, is_init: bool) {
        let o = &ctx.osc;
        let storage = ctx.storage;
        self.l_vskew
            .new_value(limit_range(o.f(WT_SKEWV), -1.0, 1.0));
        self.l_hskew
            .new_value(limit_range(o.f(WT_SKEWH), -1.0, 1.0));
        let a = limit_range(o.f(WT_SATURATE), 0.0, 1.0);
        self.l_clip.new_value(-8.0 * a * a * a);

        if self.deform_type == XT_134_EARLIER {
            self.l_shape.new_value(o.f(WT_MORPH));
        } else {
            // Surge reads the unmodulated scene copy here; that is the static parameter value.
            self.l_shape.new_value(o.static_f(WT_MORPH));
        }

        self.formant_t = o.f(WT_FORMANT).max(0.0);

        let invt = (1.0f64).min(
            (8.175798915 * storage.note_to_pitch_tuningctr(self.pitch_t) as f64)
                * storage.dsamplerate_os_inv,
        ) as f32;
        let hpf2 = self.b.integrator_hpf.min(HPF_CYCLE_LOSS.powf(4.0 * invt));

        self.hpf_coeff.new_value(hpf2);
        self.integrator_mult.new_value(invt);

        self.li_hpf.set_target(hpf2);

        if is_init {
            self.hpf_coeff.instantize();
            self.integrator_mult.instantize();
            self.l_shape.instantize();
            self.l_vskew.instantize();
            self.l_hskew.instantize();
            self.l_clip.instantize();
            self.formant_last = self.formant_t;
        }
    }

    /// Interpolation mode for XT 1.3.4 and earlier patches.
    fn deform_legacy(&self, wt: &Wavetable, block_pos: f32, voice: usize) -> f32 {
        let tblip_ipol =
            (1.0 - block_pos) * self.last_tableipol[voice] + block_pos * self.tableipol[voice];
        // in Continuous Morph mode tblip_ipol gives us position between current and next frame;
        // when not in Continuous Morph mode, we don't interpolate so this position is zero
        let lipol = (1 - self.nointerp) as f32 * tblip_ipol;
        let m = self.mipmap[voice];
        let st = self.b.state[voice];
        tab(wt, m, self.tableid[voice], st) * (1.0 - lipol)
            + tab(wt, m, self.tableid[voice] + 1 - self.nointerp, st) * lipol
    }

    fn deform_continuous(&self, wt: &Wavetable, block_pos: f32, voice: usize) -> f32 {
        let block_pos = if self.nointerp != 0 { 1.0 } else { block_pos };
        let tblip_ipol =
            (1.0 - block_pos) * self.last_tableipol[voice] + block_pos * self.tableipol[voice];

        let temp_table_id = tblip_ipol.floor() as i32;
        let target_table_id = (temp_table_id + 1).min(wt.n_tables as i32 - 1);

        let interpolation_proc = (tblip_ipol - temp_table_id as f32) * (1 - self.nointerp) as f32;

        let m = self.mipmap[voice];
        let st = self.b.state[voice];
        tab(wt, m, temp_table_id, st) * (1.0 - interpolation_proc)
            + tab(wt, m, target_table_id, st) * interpolation_proc
    }

    /// `deformMorph`: present upstream but never selected.
    #[allow(dead_code)]
    fn deform_morph(&self, wt: &Wavetable, block_pos: f32, voice: usize) -> f32 {
        let mut frames = [self.last_tableipol[voice], self.tableipol[voice]];
        let m = self.mipmap[voice];
        let st = self.b.state[voice];
        for f in frames.iter_mut() {
            let actual_frame = f.floor() as i32;
            let proc_ = *f - f.floor();
            let d = (actual_frame + 1).min(wt.n_tables as i32 - 1);
            *f = tab(wt, m, actual_frame, st) * (1.0 - proc_) + tab(wt, m, d, st) * proc_;
        }
        frames[0] * (1.0 - block_pos) + frames[1] * block_pos
    }

    fn convolute(&mut self, ctx: &OscCtx, wt: &Wavetable, voice: usize, fm: bool, stereo: bool) {
        let storage = ctx.storage;
        let o = &ctx.osc;
        let block_pos = self.b.oscstate[voice] * BLOCK_SIZE_OS_INV * self.b.pitchmult_inv;

        let mut detune: f64 = (self.drift * self.b.drift_lfo[voice].val()) as f64;
        if self.b.n_unison > 1 {
            detune += (o.p(WT_UNISON_DETUNE).get_extended(o.f(WT_UNISON_DETUNE))
                * (self.b.detune_bias * voice as f32 + self.b.detune_offset))
                as f64;
        }

        let p24 = (1u32 << 24) as f32;
        let ipos: u32 = if fm {
            f2u(p24 * (self.b.oscstate[voice] * self.b.pitchmult_inv * self.fm_mul_inv))
        } else {
            f2u(p24 * (self.b.oscstate[voice] * self.b.pitchmult_inv))
        };

        let is_sample = wt.flags & wtflags::IS_SAMPLE != 0;

        if self.b.state[voice] == 0 {
            self.formant_last = self.formant_t;
            self.last_hskew = self.hskew;
            self.hskew = self.l_hskew.v;

            let mut padding_loop = 4;
            let mut padding_end = 1;

            if self.deform_type == XT_134_EARLIER {
                padding_loop = 3 - self.nointerp;
                padding_end = 2 - self.nointerp;
            }

            if is_sample {
                self.tableid[voice] += 1;
                if self.tableid[voice] > wt.n_tables as i32 - padding_loop {
                    if self.sampleloop[voice] < INFINITE_SAMPLELOOP {
                        self.sampleloop[voice] -= 1;
                    }

                    if self.sampleloop[voice] > 0 {
                        self.tableid[voice] = 0;
                    } else {
                        self.tableid[voice] = wt.n_tables as i32 - padding_end;
                        self.b.oscstate[voice] = 100000000000.0; // rather large number
                        return;
                    }
                }

                if self.deform_type != XT_134_EARLIER {
                    self.tableipol[voice] = self.tableid[voice] as f32;
                    self.last_tableipol[voice] = self.tableid[voice] as f32;
                }
            }
        }

        // The mipmap level depends only on pitch, but init cannot compute it, and with
        // retrigger off a voice starts at a random state and so skips the state == 0 block on
        // its first convolute. Recompute it on first_run too (issue #7570).
        if self.b.state[voice] == 0 || self.first_run {
            let ts = wt.size;
            let a = wt.dt * self.b.pitchmult_inv;
            const WTBIAS: f32 = 1.8;
            let max_level = (MAX_MIPMAP_LEVELS as i32 - 1).min(wt.f32_offsets.len() as i32 - 1);

            self.mipmap[voice] = 0;
            while self.mipmap[voice] < max_level
                && (ts >> (self.mipmap[voice] + 1)) >= 2
                && a * ((1 << self.mipmap[voice]) as f32) < 0.5f32 * WTBIAS
            {
                self.mipmap[voice] += 1;
            }

            self.mipmap_ofs[voice] = 0;
            for i in 0..self.mipmap[voice] {
                self.mipmap_ofs[voice] += ts >> i;
            }
        }

        // init seeds state anywhere in the full table, so on first_run it can lie beyond the
        // mipmapped table. Mask it here.
        let wtsize = wt.size >> self.mipmap[voice];
        self.b.state[voice] &= wtsize - 1;

        // generate pulse
        let mut delay = ((ipos >> 24) & 0x3f) as usize;
        if fm {
            delay = self.fm_delay;
        }

        let m = (((ipos >> 16) & 0xff) as usize) * (FIRIPOL_N << 1);
        let lipol = (ipos & 0xffff) as i32 as f32;

        let wt_inc = 1i32 << self.mipmap[voice];
        let mut dt = wt.dt * wt_inc as f32;

        // add time until next statechange
        let mut tempt: f32;
        if o.p(WT_UNISON_DETUNE).absolute {
            // See the comment in ClassicOscillator at the absolute treatment
            tempt = storage.note_to_pitch_inv_ignoring_tuning(
                (detune * storage.note_to_pitch_inv_ignoring_tuning(self.pitch_t) as f64 * 16.0
                    / 0.9443) as f32,
            );
            if (tempt as f64) < 0.1 {
                tempt = 0.1;
            }
        } else {
            tempt = storage.note_to_pitch_inv_tuningctr(detune as f32);
        }

        let mut xt = (self.b.state[voice] as f32 + 0.5f32) * dt;
        // 1 + a.*(1 - 2.*x + (2.*x-1).^3).*sqrt(27/4) = 1 + 4*x*a*(x-1)*(2x-1)
        let taylorscale = (27.0f32 / 4.0f32).sqrt();
        xt = 1.0f32
            + self.hskew * 4.0f32 * xt * (xt - 1.0f32) * (2.0f32 * xt - 1.0f32) * taylorscale;

        let ft = block_pos * self.formant_t + (1.0f32 - block_pos) * self.formant_last;
        let formant = storage.note_to_pitch_tuningctr(-ft);
        dt *= formant * xt;

        if self.b.state[voice] >= wtsize - 1 {
            dt += 1.0 - formant;
        }
        let t = dt * tempt;

        let raw = match self.deform_selected {
            DeformSel::Legacy => self.deform_legacy(wt, block_pos, voice),
            DeformSel::Continuous => self.deform_continuous(wt, block_pos, voice),
            DeformSel::Morph => self.deform_morph(wt, block_pos, voice),
        };
        let newlevel = self.distort_level(raw);

        let mut g = newlevel - self.last_level[voice];
        let mut g_r = 0.0f32;
        self.last_level[voice] = newlevel;

        g *= self.b.out_attenuation;
        if stereo {
            g_r = g * self.b.pan_r[voice];
            g *= self.b.pan_l[voice];
        }

        self.b.convolve(storage, delay, m, lipol, g, g_r, stereo);

        self.b.rate[voice] = t;

        self.b.oscstate[voice] += self.b.rate[voice];
        self.b.oscstate[voice] = self.b.oscstate[voice].max(0.0);
        self.b.state[voice] = (self.b.state[voice] + 1) & ((wt.size >> self.mipmap[voice]) - 1);
    }

    /// Surge `processSamplesForDisplay` (the `real == false` path draws the static display
    /// curve: saturate/skew-V, formant, and the hard coded skew-H phase response).
    pub fn process_samples_for_display(&self, ctx: &OscCtx, samples: &mut [f32], real: bool) {
        let size = samples.len();
        if real {
            samples.fill(0.0);
            return;
        }
        for s in samples.iter_mut() {
            *s = self.distort_level(*s);
        }
        let fval = ctx.osc.static_f(WT_FORMANT);
        if fval > 0.0 {
            let mult = 2f64.powf(fval as f64 * 0.08333333333333333) as f32;
            for i in 0..size {
                let pos = limit_range(i as f32 * mult, 0.0, size as f32 - 1.0);
                let from = pos.floor() as i32;
                let to = clampi(from + 1, 0, size as i32 - 1);
                let proc_ = pos - from as f32;
                samples[i] = samples[from as usize] * (1.0 - proc_) + samples[to as usize] * proc_;
            }
        }
        let skv = ctx.osc.static_f(WT_SKEWH);
        let skew_h = (skv.abs() as f64).powf(0.8) as f32;
        if skew_h != 0.0 {
            let mut tmp = [0.0f32; SAMPLES_FOR_DISPLAY];
            let n = size.min(SAMPLES_FOR_DISPLAY);
            tmp[..n].copy_from_slice(&samples[..n]);
            for i in 0..n {
                let from = i as f32;
                let mut to = (SKEW_H_PHASE_RESPONSE[i] * (SAMPLES_FOR_DISPLAY - 1) as f64) as f32;
                if skv < 0.0 {
                    to = ((SAMPLES_FOR_DISPLAY - 1) as f64
                        - SKEW_H_PHASE_RESPONSE[(SAMPLES_FOR_DISPLAY - 1) - i]
                            * (SAMPLES_FOR_DISPLAY - 1) as f64) as f32;
                }
                let from_sample_f =
                    (from as f64 * (1.0 - skew_h as f64) + to as f64 * skew_h as f64) as f32;
                let from_sample = from_sample_f as i32;
                let to_sample = clampi(from_sample + 1, 0, n as i32 - 1);
                let perc = from_sample_f - from_sample as f32;
                samples[i] = tmp[from_sample.max(0) as usize] * (1.0 - perc)
                    + tmp[to_sample as usize] * perc;
            }
        }
    }
}

impl Oscillator for WavetableOscillator {
    fn init(&mut self, ctx: &OscCtx, pitch: f32, is_display: bool, nonzero_init_drift: bool) {
        let storage = ctx.storage;
        let o = &ctx.osc;
        self.read_deform_type(ctx);

        self.first_run = true;
        self.b.osc_out = 0.0;
        self.b.osc_out_r = 0.0;
        self.b.bufpos = 0;

        let rate = 0.05f32;
        self.l_shape.set_rate(rate);
        self.l_clip.set_rate(rate);
        self.l_vskew.set_rate(rate);
        self.l_hskew.set_rate(rate);

        self.b.n_unison = limit_range_i(o.static_i(WT_UNISON_VOICES), 1, MAX_UNISON as i32);

        let wt = wt_usable(o.wavetable);
        let (flags, n_tables, size) = match wt {
            Some(w) => (w.flags, w.n_tables as i32, w.size),
            None => (0, 1, 1),
        };
        let is_sample = flags & wtflags::IS_SAMPLE != 0;

        let mut playcount = 1;
        if is_sample {
            if o.p(WT_UNISON_VOICES).deform_type == SAMPLE_PLAY_COUNT {
                // The voice count is a play count instead, so the oscillator runs one voice.
                playcount = self.b.n_unison;
                self.b.n_unison = 1;
            }
            // An explicit loop flag overrides the count rather than adding to it
            if flags & wtflags::LOOP_SAMPLE != 0 {
                playcount = INFINITE_SAMPLELOOP;
            }
        }

        if is_display {
            self.b.n_unison = 1;
        }

        self.b.prepare_unison(self.b.n_unison);

        self.b.oscbuffer.fill(0.0);
        self.b.oscbuffer_r.fill(0.0);
        self.last_level.fill(0.0);

        self.pitch_last = pitch;
        self.pitch_t = pitch;
        self.update_lagvals(ctx, true);

        // nointerp adjusts the tableid range so that it scans the whole wavetable rather than
        // wavetable from first to second to last frame
        self.nointerp = if o.p(WT_MORPH).extend_range { 0 } else { 1 };

        let mut shape = if self.deform_type == XT_134_EARLIER {
            o.static_f(WT_MORPH)
        } else {
            self.get_morph(ctx)
        };

        shape *= (n_tables as f32 - 1.0f32 + self.nointerp as f32) * 0.99999f32;
        let (mut t_ipol, intpart) = modff(shape);
        if self.deform_type != XT_134_EARLIER {
            t_ipol = shape;
        }
        let mut t_id = clampi(intpart as i32, 0, (n_tables - 2 + self.nointerp).max(0));
        // last_tableipol deliberately keeps the morph-derived value even though tableipol is
        // zeroed for a sample, which is what the original scalar code did
        let t_last_ipol = t_ipol;
        self.last_tableid = t_id;

        self.select_deform();

        self.hskew = 0.0;
        self.last_hskew = 0.0;

        if is_sample {
            // Morph is the start point offset for a sample: the frame it lands on is where
            // playback begins, and the -1 is what the first advance in convolute cancels out
            t_ipol = 0.0;
            t_id -= 1;
        }

        for i in 0..MAX_UNISON {
            self.tableipol[i] = t_ipol;
            self.last_tableipol[i] = t_last_ipol;
            self.tableid[i] = t_id;
            self.sampleloop[i] = playcount;
        }

        for i in 0..self.b.n_unison as usize {
            if o.retrigger() || is_display {
                self.b.oscstate[i] = 0.0;
                self.b.state[i] = 0;
            } else {
                // Start at a random position in the table rather than delaying the first step
                // by a random amount (#7570). One draw per voice, as before.
                let drand = storage.rand_01();
                self.b.oscstate[i] = 0.0;
                if is_sample {
                    // A sample is not periodic: it starts at the top.
                    self.b.state[i] = 0;
                } else {
                    self.b.state[i] = ((drand * size as f32) as i32) & (size - 1);
                }
            }

            self.last_level[i] = 0.0;
            self.mipmap[i] = 0;
            self.mipmap_ofs[i] = 0;
            self.b.drift_lfo[i].init(storage, nonzero_init_drift);
        }
    }

    fn process_block(
        &mut self,
        ctx: &OscCtx,
        pitch0: f32,
        drift: f32,
        stereo: bool,
        fm: Option<&[f32; BLOCK_SIZE_OS]>,
        depth: f32,
    ) {
        let storage = ctx.storage;
        let o = &ctx.osc;
        let Some(wt) = wt_usable(o.wavetable) else {
            self.output.fill(0.0);
            self.output_r.fill(0.0);
            return;
        };

        self.read_deform_type(ctx);

        self.pitch_last = self.pitch_t;
        self.pitch_t = pitch0.min(148.0);
        self.b.pitchmult_inv = (1.0f64).max(
            storage.dsamplerate_os
                * (1.0 / 8.175798915)
                * storage.note_to_pitch_inv(self.pitch_t) as f64,
        ) as f32;
        // This must be a real division, reciprocal-approximation is not precise enough
        self.b.pitchmult = 1.0f32 / self.b.pitchmult_inv;
        self.drift = drift;
        self.nointerp = if o.p(WT_MORPH).extend_range { 0 } else { 1 };

        self.update_lagvals(ctx, false);
        self.l_shape.process();
        self.l_vskew.process();
        self.l_hskew.process();
        self.l_clip.process();

        let n_unison = self.b.n_unison as usize;
        let n_tables = wt.n_tables as i32;

        // TableID-range may have changed in the meantime, check it! In sample mode every
        // sounding voice has to be checked and reset.
        let mut out_of_range = n_tables == 1;
        let mut i = 0;
        while i < n_unison && !out_of_range {
            out_of_range = self.tableid[i] >= n_tables;
            i += 1;
        }

        if out_of_range {
            self.last_tableid = 0;
            for i in 0..n_unison {
                self.tableipol[i] = 0.0;
                self.last_tableipol[i] = 0.0;
                self.tableid[i] = 0;
            }
        } else if wt.flags & wtflags::IS_SAMPLE != 0 {
            for i in 0..n_unison {
                if self.deform_type == XT_134_EARLIER {
                    self.tableipol[i] = 0.0;
                    self.last_tableipol[i] = 0.0;
                } else {
                    self.tableipol[i] = self.tableid[i] as f32;
                    self.last_tableipol[i] = self.tableid[i] as f32;
                }
            }
        } else {
            // A wavetable has one frame position for the whole oscillator (from Morph), worked
            // out once here and written to each sounding voice.
            let mut t_last_ipol = self.tableipol[0];
            self.last_tableid = self.tableid[0];

            let mut shape = self.get_morph(ctx);
            shape *= (n_tables as f32 - 1.0f32 + self.nointerp as f32) * 0.99999f32;
            let (frac, intpart) = modff(shape);
            let mut t_ipol = if self.deform_type == XT_134_EARLIER {
                frac
            } else {
                shape
            };
            let mut t_id = clampi(intpart as i32, 0, n_tables - 2 + self.nointerp);

            self.select_deform();

            if self.deform_type == XT_134_EARLIER {
                if t_id > self.last_tableid {
                    if t_last_ipol != 1.0 {
                        t_id = self.last_tableid;
                        t_ipol = 1.0;
                    } else {
                        t_last_ipol = 0.0;
                    }
                } else if t_id < self.last_tableid {
                    if t_last_ipol != 0.0 {
                        t_id = self.last_tableid;
                        t_ipol = 0.0;
                    } else {
                        t_last_ipol = 1.0;
                    }
                }
            }

            for i in 0..n_unison {
                self.tableipol[i] = t_ipol;
                self.last_tableipol[i] = t_last_ipol;
                self.tableid[i] = t_id;
            }
        }

        if let Some(master_osc) = fm {
            for l in 0..n_unison {
                self.b.drift_lfo[l].next(storage);
            }
            for s in 0..BLOCK_SIZE_OS {
                let fmmul = limit_range(1.0 + depth * master_osc[s], 0.1, 1.9);
                let a = self.b.pitchmult * fmmul;
                self.fm_delay = s;
                for l in 0..n_unison {
                    while self.b.oscstate[l] < a {
                        self.fm_mul_inv = rcp(fmmul);
                        self.convolute(ctx, wt, l, true, stereo);
                    }
                    self.b.oscstate[l] -= a;
                }
            }
        } else {
            let a = BLOCK_SIZE_OS as f32 * self.b.pitchmult;
            for l in 0..n_unison {
                self.b.drift_lfo[l].next(storage);
                while self.b.oscstate[l] < a {
                    self.convolute(ctx, wt, l, false, stereo);
                }
                self.b.oscstate[l] -= a;
            }
        }

        let mut hpfblock = [0.0f32; BLOCK_SIZE_OS];
        self.li_hpf.store_block(&mut hpfblock);

        let bp = self.b.bufpos;
        for k in 0..BLOCK_SIZE_OS {
            let hpf = hpfblock[k];
            let ob = self.b.oscbuffer[bp + k];
            let a = self.b.osc_out * hpf;
            self.b.osc_out = a + ob;
            self.output[k] = self.b.osc_out;

            if stereo {
                let ob = self.b.oscbuffer_r[bp + k];
                let a = self.b.osc_out_r * hpf;
                self.b.osc_out_r = a + ob;
                self.output_r[k] = self.b.osc_out_r;
            }
        }

        self.b.advance_buffers(stereo, false);
        self.first_run = false;
    }

    fn output(&self) -> &[f32; BLOCK_SIZE_OS] {
        &self.output
    }
    fn output_r(&self) -> &[f32; BLOCK_SIZE_OS] {
        &self.output_r
    }
}

impl OscillatorStatics for WavetableOscillator {
    fn init_ctrltypes(params: &mut [Parameter], _scene: usize, _oscnum: usize) {
        let p = &mut params[sid::OSC_P0..sid::OSC_P0 + N_OSC_PARAMS];
        p[WT_MORPH].set_type_with_label(Ct::countedset_percent_extendable_wtdeform, "Morph");
        p[WT_SKEWV].set_type_with_label(Ct::percent_bipolar, "Skew Vertical");
        p[WT_SATURATE].set_type_with_label(Ct::percent, "Saturate");
        p[WT_FORMANT].set_type_with_label(Ct::syncpitch, "Formant");
        p[WT_SKEWH].set_type_with_label(Ct::percent_bipolar, "Skew Horizontal");
        // Dynamic name/deactivation in Surge: see `sample_unison_name` / `sample_unison_detune_deact`.
        p[WT_UNISON_DETUNE].set_type_with_label(Ct::oscspread, "Unison Detune");
        p[WT_UNISON_VOICES].set_type_with_label(Ct::osccount_or_playcount, "Unison Voices");
    }
    fn init_default_values(params: &mut [Parameter]) {
        let p = &mut params[sid::OSC_P0..sid::OSC_P0 + N_OSC_PARAMS];
        p[WT_MORPH].val.f = 0.0;
        p[WT_MORPH].extend_range = true;
        p[WT_MORPH].deform_type = XT_14;
        p[WT_SKEWV].val.f = 0.0;
        p[WT_SATURATE].val.f = 0.0;
        p[WT_FORMANT].val.f = 0.0;
        p[WT_SKEWH].val.f = 0.0;
        p[WT_UNISON_DETUNE].val.f = 0.1;
        p[WT_UNISON_VOICES].val.i = 1;
    }
    fn handle_streaming_mismatches(
        params: &mut [Parameter],
        streaming_revision: i32,
        _current: i32,
    ) {
        let p = &mut params[sid::OSC_P0..sid::OSC_P0 + N_OSC_PARAMS];
        if streaming_revision <= 16 {
            p[WT_MORPH].extend_range = true;
        }
        if streaming_revision <= 25 {
            p[WT_MORPH].deform_type = XT_134_EARLIER;
        }
    }
}

/// Surge `unisonIsPlayCount`: the oscillator's wavetable is a sample and the Unison Voices
/// deform is SAMPLE_PLAY_COUNT (shared with the Window oscillator, whose voice count is also
/// `osccount_or_playcount`).
pub fn unison_is_play_count(params: &[Parameter], wt: Option<&Wavetable>) -> bool {
    let Some(w) = wt else { return false };
    if w.flags & wtflags::IS_SAMPLE == 0 {
        return false;
    }
    for q in &params[sid::OSC_P0..sid::OSC_P0 + N_OSC_PARAMS] {
        if q.ctrltype == Ct::osccount_or_playcount {
            return q.deform_type == SAMPLE_PLAY_COUNT;
        }
    }
    false
}

/// Surge `SampleUnisonDynamicName`: display name of the unison voices / detune parameter.
pub fn sample_unison_name(p: &Parameter, play_count: bool) -> &'static str {
    if p.ctrltype == Ct::oscspread {
        if play_count {
            "N/A"
        } else {
            "Unison Detune"
        }
    } else if play_count {
        "Loop Count"
    } else {
        "Unison Voices"
    }
}

/// Surge `SampleUnisonDetuneDeact`: in play count mode the oscillator runs a single voice, so
/// there is nothing to detune.
pub fn sample_unison_detune_deact(params: &[Parameter], wt: Option<&Wavetable>) -> bool {
    unison_is_play_count(params, wt)
}

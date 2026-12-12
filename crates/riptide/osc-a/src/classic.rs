// SPDX-License-Identifier: GPL-3.0-or-later
//! Classic oscillator: port of Surge XT `dsp/oscillators/ClassicOscillator.cpp/.h` (with the
//! `AbstractBlitOscillator` of `OscillatorBase.h`). Copyright 2018-2026 the Surge Synth Team;
//! 2004-2018 Claes Johanson / Vember Audio. GPL-3.0-or-later.
//!
//! ## Overview (from the upstream source)
//!
//! The AbstractBlitOscillator handles a model where an oscillator generates an impulse buffer,
//! but requires pitch tuning, drift, FM, and DAC emulation. The oscillator has a phase pointer
//! (`oscstate`) which indicates where we are in the internal stream. At any given moment we can
//! generate the next chunk of samples for our frequency (`convolute`) and store them in a
//! buffer. `convolute` generates a fixed amount of phase space coverage, so at higher
//! frequency we need to convolute more often. Rather than "output = zero-order samples of
//! underlyer", we do `output += (change in underlyer) x (windowed sinc)`, with the impulse
//! aligned to its exact sub-sample position using a 256-step sinc table plus its derivative
//! for a first order Taylor correction. Finally a keytracked integrator HPF, the DC ramp and
//! the global Character filter are applied and the buffer pointer advances.
use crate::blit::{f2u, rcp, BlitBase};
use crate::local_bb::{CharacterFilterF32, LagF32, LipolPs};
use symp_riptide_core::consts::*;
use symp_riptide_core::ctrltypes::Ct;
use symp_riptide_core::osc::{OscCtx, Oscillator, OscillatorStatics};
use symp_riptide_core::params::{sid, Parameter};
use symp_riptide_core::storage::Storage;
#[allow(unused_imports)]
use symp_riptide_core::util::*;

pub const CO_SHAPE: usize = 0;
pub const CO_WIDTH1: usize = 1;
pub const CO_WIDTH2: usize = 2;
pub const CO_MAINSUBMIX: usize = 3;
pub const CO_SYNC: usize = 4;
pub const CO_UNISON_DETUNE: usize = 5;
pub const CO_UNISON_VOICES: usize = 6;

/// One segment of the SuperOscillator four segment cycle (shared by `convolute` and `init`).
///
/// Given the segment index and the shape parameters, it reports the impulse height at the
/// start of the segment, the level just after that impulse, the level the DC ramp reaches by
/// the end of the segment, and the segment length as a fraction of the period t. The four
/// durations sum to 2, so a full cycle lasts 2 * t.
#[derive(Clone, Copy, Debug)]
struct ClassicSegment {
    g: f32,
    start_level: f32,
    end_level: f32,
    duration_factor: f32,
}

#[inline]
fn classic_segment(state: i32, level: f32, wf: f32, sub: f32, pw: f32, pw2: f32) -> ClassicSegment {
    let (g, duration_factor) = match state & 3 {
        0 => {
            // the height of the first impulse of the cycle is absolute rather than incremental
            let tg = ((1.0 + wf) * 0.5f32 + (1.0 - pw) * (-wf)) * (1.0 - sub)
                + 0.5f32 * sub * (2.0f32 - pw2);
            (tg - level, pw * pw2)
        }
        1 => (wf * (1.0f32 - sub) - sub, (1.0f32 - pw) * (2.0f32 - pw2)),
        2 => (1.0f32 - sub, pw * (2.0f32 - pw2)),
        _ => (wf * (1.0f32 - sub) + sub, (1.0f32 - pw) * pw2),
    };
    let start_level = level + g;
    let end_level = start_level - duration_factor * (1.0f32 + wf) * (1.0f32 - sub);
    ClassicSegment {
        g,
        start_level,
        end_level,
        duration_factor,
    }
}

// 290 samples to fall by 50% (British)  (Is probably a 2-pole HPF)
// 202 samples (American)
const HPF_CYCLE_LOSS: f32 = 0.995;

pub struct ClassicOscillator {
    output: [f32; BLOCK_SIZE_OS],
    output_r: [f32; BLOCK_SIZE_OS],
    b: BlitBase,
    drift: f32,
    /// Global patch Character (0 warm, 1 neutral, 2 bright). Surge reads
    /// `storage->getPatch().character` in `init`; core has no field for it yet, so the engine
    /// sets it here (defaults to 1, the patch default).
    pub character: i32,

    first_run: bool,
    dc: f32,
    dc_uni: [f32; MAX_UNISON],
    elapsed_time: [f32; MAX_UNISON],
    last_level: [f32; MAX_UNISON],
    pwidth: [f32; MAX_UNISON],
    pwidth2: [f32; MAX_UNISON],
    start_level: [f32; MAX_UNISON],
    pitch: f32,
    li_hpf: LipolPs,
    li_dc: LipolPs,
    l_pw: LagF32,
    l_pw2: LagF32,
    l_shape: LagF32,
    l_sub: LagF32,
    l_sync: LagF32,
    fm_delay: usize,
    fm_mul_inv: f32,
    char_filt: CharacterFilterF32,
}

impl ClassicOscillator {
    pub fn new(storage: &Storage) -> Self {
        ClassicOscillator {
            output: [0.0; BLOCK_SIZE_OS],
            output_r: [0.0; BLOCK_SIZE_OS],
            b: BlitBase::new(storage),
            drift: 0.0,
            character: 1,
            first_run: true,
            dc: 0.0,
            dc_uni: [0.0; MAX_UNISON],
            elapsed_time: [0.0; MAX_UNISON],
            last_level: [0.0; MAX_UNISON],
            pwidth: [0.0; MAX_UNISON],
            pwidth2: [0.0; MAX_UNISON],
            start_level: [0.0; MAX_UNISON],
            pitch: 0.0,
            li_hpf: LipolPs::new(),
            li_dc: LipolPs::new(),
            l_pw: LagF32::new(true),
            l_pw2: LagF32::new(true),
            l_shape: LagF32::new(true),
            l_sub: LagF32::new(true),
            l_sync: LagF32::new(true),
            fm_delay: 0,
            fm_mul_inv: 1.0,
            char_filt: CharacterFilterF32::new(),
        }
    }

    pub fn set_character(&mut self, c: i32) {
        self.character = c;
    }

    fn update_lagvals(&mut self, ctx: &OscCtx, is_init: bool) {
        let o = &ctx.osc;
        let storage = ctx.storage;
        self.l_sync.new_value(o.f(CO_SYNC).max(0.0));
        self.l_pw
            .new_value(limit_range(o.f(CO_WIDTH1), 0.001, 0.999));
        self.l_pw2
            .new_value(limit_range(o.f(CO_WIDTH2), 0.001, 0.999));
        self.l_shape
            .new_value(limit_range(o.f(CO_SHAPE), -1.0, 1.0));
        self.l_sub
            .new_value(limit_range(o.f(CO_MAINSUBMIX), 0.0, 1.0));

        // keytracked highpass filter that deforms the mathematically perfect BLIT waveforms
        let pp = storage.note_to_pitch_tuningctr(self.pitch + self.l_sync.v);
        let invt =
            (4.0f64 * (1.0f64).min(8.175798915 * pp as f64 * storage.dsamplerate_os_inv)) as f32;
        let hpf2 = self.b.integrator_hpf.min(HPF_CYCLE_LOSS.powf(invt));

        self.li_hpf.set_target(hpf2);

        if is_init {
            self.l_pw.instantize();
            self.l_pw2.instantize();
            self.l_shape.instantize();
            self.l_sub.instantize();
            self.l_sync.instantize();
            self.li_dc.instantize();
            self.li_hpf.instantize();
        }
    }

    fn convolute(&mut self, ctx: &OscCtx, voice: usize, fm: bool, stereo: bool) {
        let storage = ctx.storage;
        let o = &ctx.osc;
        let detune_p = o.p(CO_UNISON_DETUNE);

        // Detune by a combination of the LFO drift and the unison voice spread.
        let mut detune = self.drift * self.b.drift_lfo[voice].val();
        if self.b.n_unison > 1 {
            detune += detune_p.get_extended(o.f(CO_UNISON_DETUNE))
                * (self.b.detune_bias * voice as f32 + self.b.detune_offset);
        }

        let wf = self.l_shape.v;
        let sub = self.l_sub.v;
        let p24 = (1u32 << 24) as f32;

        // ipos is a value between 0 and 2^24 indicating how far along in oscstate (phase space
        // for our state) we are
        let ipos: u32;

        if self.l_sync.v > 0.0 && self.b.syncstate[voice] < self.b.oscstate[voice] {
            ipos = if fm {
                f2u(p24 * (self.b.syncstate[voice] * self.b.pitchmult_inv * self.fm_mul_inv))
            } else {
                f2u(p24 * (self.b.syncstate[voice] * self.b.pitchmult_inv))
            };

            let t = if !detune_p.absolute {
                storage.note_to_pitch_inv_tuningctr(detune) * 2.0
            } else {
                // Copy the mysterious * 2 and drop the +sync
                storage.note_to_pitch_inv_ignoring_tuning(
                    ((detune * storage.note_to_pitch_inv_ignoring_tuning(self.pitch) * 16.0) as f64
                        / 0.9443) as f32,
                ) * 2.0
            };

            self.b.state[voice] = 0;
            self.last_level[voice] +=
                self.dc_uni[voice] * (self.b.oscstate[voice] - self.b.syncstate[voice]);

            self.b.oscstate[voice] = self.b.syncstate[voice];
            self.b.syncstate[voice] += t;
            self.b.syncstate[voice] = self.b.syncstate[voice].max(0.0);
        } else {
            ipos = if fm {
                f2u(p24 * (self.b.oscstate[voice] * self.b.pitchmult_inv * self.fm_mul_inv))
            } else {
                f2u(p24 * (self.b.oscstate[voice] * self.b.pitchmult_inv))
            };
        }

        // delay is the number of samples ahead of bufpos that oscstate implies at current
        // pitch. Basically the 'integer part' of the position.
        let delay: usize = if fm {
            self.fm_delay
        } else {
            ((ipos >> 24) & 0x3f) as usize
        };

        // m and lipol128 are the integer and fractional part of the number of 256ths that our
        // current position places us at. lipolui16 ranges 0..0xffff and multiplies the
        // sinctable derivative block, which is pre-scaled down by 65536.
        let m = (((ipos >> 16) & 0xff) as usize) * (FIRIPOL_N << 1);
        let lipol = (ipos & 0xffff) as i32 as f32;

        let sync = self.l_sync.v.min((12.0 + 72.0 + 72.0) - self.pitch);
        let mut t: f32;

        if detune_p.absolute {
            // See the long comment in the upstream ClassicOscillator.cpp: this maps the spread
            // to Hz; 0.9443 is empirically determined so that the regtests exactly match the
            // display frequency.
            t = storage.note_to_pitch_inv_ignoring_tuning(
                ((detune * storage.note_to_pitch_inv_ignoring_tuning(self.pitch) * 16.0) as f64
                    / 0.9443
                    + sync as f64) as f32,
            );

            // With extended range and low frequencies we can have an implied negative
            // frequency; cut that off by setting a lower bound here.
            if (t as f64) < 0.01 {
                t = 0.01;
            }
        } else {
            t = storage.note_to_pitch_inv_tuningctr(detune + sync);
        }

        let t_inv = rcp(t);
        let mut g: f32;
        let mut g_r: f32 = 0.0;

        // This is the SuperOscillator state machine; basically a 4-impulse cycle to generate
        // squares, saws, and subs.
        if self.b.state[voice] == 0 {
            // the pulse widths are latched for the whole cycle at its first impulse
            self.pwidth[voice] = self.l_pw.v;
            self.pwidth2[voice] = 2.0 * self.l_pw2.v;
        }

        let seg = classic_segment(
            self.b.state[voice],
            self.last_level[voice],
            wf,
            sub,
            self.pwidth[voice],
            self.pwidth2[voice],
        );

        g = seg.g;
        self.last_level[voice] = seg.end_level;

        g *= self.b.out_attenuation;

        if stereo {
            g_r = g * self.b.pan_r[voice];
            g *= self.b.pan_l[voice];
        }

        self.b.convolve(storage, delay, m, lipol, g, g_r, stereo);

        let olddc = self.dc_uni[voice];
        self.dc_uni[voice] = t_inv * (1.0 + wf) * (1.0 - sub);
        self.b.dcbuffer[self.b.bufpos + FIROFFSET + delay] += self.dc_uni[voice] - olddc;

        self.b.rate[voice] = t * seg.duration_factor;

        self.b.oscstate[voice] += self.b.rate[voice];
        self.b.oscstate[voice] = self.b.oscstate[voice].max(0.0);
        self.b.state[voice] = (self.b.state[voice] + 1) & 3;
    }
}

impl Oscillator for ClassicOscillator {
    fn init(&mut self, ctx: &OscCtx, pitch: f32, is_display: bool, nonzero_init_drift: bool) {
        let storage = ctx.storage;
        let o = &ctx.osc;
        self.first_run = true;
        self.char_filt.init(storage, self.character);

        self.b.osc_out = 0.0;
        self.b.osc_out2 = 0.0;
        self.b.osc_out_r = 0.0;
        self.b.osc_out2_r = 0.0;
        self.b.bufpos = 0;
        self.dc = 0.0;

        let rate = 0.05f32;
        self.l_pw.set_rate(rate);
        self.l_pw2.set_rate(rate);
        self.l_shape.set_rate(rate);
        self.l_sub.set_rate(rate);
        self.l_sync.set_rate(rate);

        self.b.n_unison = limit_range_i(o.static_i(CO_UNISON_VOICES), 1, MAX_UNISON as i32);
        if is_display {
            self.b.n_unison = 1;
        }
        self.b.prepare_unison(self.b.n_unison);

        self.b.oscbuffer.fill(0.0);
        self.b.oscbuffer_r.fill(0.0);
        self.b.dcbuffer.fill(0.0);
        self.last_level.fill(0.0);
        self.elapsed_time.fill(0.0);

        self.pitch = pitch;
        self.update_lagvals(ctx, true);

        let detune_p = o.p(CO_UNISON_DETUNE);
        for i in 0..self.b.n_unison as usize {
            if o.retrigger() || is_display {
                self.b.oscstate[i] = 0.0;
                self.b.syncstate[i] = 0.0;
                self.last_level[i] = 0.0;
                self.start_level[i] = 0.0;
                self.dc_uni[i] = 0.0;
                self.b.state[i] = 0;
                self.pwidth[i] = limit_range(self.l_pw.v, 0.001, 0.999);
                self.pwidth2[i] = 2.0 * self.l_pw2.v;
            } else {
                // Start the voice at a random point inside the cycle, carrying the state it
                // would have had if it had been running (issue #7570). Pick a uniform point in
                // the cycle, replay the four segment bookkeeping up to the segment holding it,
                // and hand the voice over ready for the next convolute.
                let detune: f64 = (detune_p.get_extended(o.f(CO_UNISON_DETUNE))
                    * (self.b.detune_bias * i as f32 + self.b.detune_offset))
                    as f64;

                // Mirror convolute's non-absolute t, sync included; the absolute branch seeds
                // from the unsynced period.
                let t: f32 = if detune_p.absolute {
                    storage.note_to_pitch_inv_tuningctr(detune as f32)
                } else {
                    let sync = self.l_sync.v.min((12.0 + 72.0 + 72.0) - pitch);
                    storage.note_to_pitch_inv_tuningctr((detune + sync as f64) as f32)
                };

                let pw = limit_range(self.l_pw.v, 0.001, 0.999);
                let pw2 = 2.0 * self.l_pw2.v;
                let wf = self.l_shape.v;
                let sub = self.l_sub.v;

                // The four segment durations sum to 2 * t
                let cycle = 2.0f32 * t;

                // One draw per voice, so the rest of the random sequence is unchanged
                let drand = storage.rand_01();
                let phase: f32;
                let mut leader_left = 0.0f32;

                if self.l_sync.v > 0.0 {
                    // With sync on, the cycle that matters for phase is the leader's. Draw the
                    // phase over the whole leader cycle, count down to the next reset from
                    // there, and place the follower where it would be after that many of its
                    // own cycles.
                    let leader_cycle = 2.0f32 * storage.note_to_pitch_inv_tuningctr(detune as f32);
                    let leader_phase = drand * leader_cycle;
                    leader_left = (leader_cycle - leader_phase).max(0.0);
                    phase = leader_phase % cycle;
                } else {
                    phase = drand * cycle;
                }

                let dcu = (1.0f32 + wf) * (1.0f32 - sub) * rcp(t);
                let mut level = 0.0f32;
                let mut lvl_start = 0.0f32;
                let mut acc = 0.0f32;
                let mut seg = 0.0f32;
                let mut s = 0i32;

                for step in 0..4 {
                    let sg = classic_segment(s, level, wf, sub, pw, pw2);
                    seg = t * sg.duration_factor;
                    lvl_start = sg.start_level;
                    level = sg.end_level;

                    // Break on the last segment whatever the comparison says (rand_01 can
                    // return 1.0 and the float sum of durations can land a step short).
                    if step == 3 || acc + seg >= phase {
                        break;
                    }
                    acc += seg;
                    s = (s + 1) & 3;
                }

                let elapsed = phase - acc;
                let frac = if seg > 0.0 {
                    limit_range(elapsed / seg, 0.0, 1.0)
                } else {
                    0.0
                };

                self.b.oscstate[i] = (seg - elapsed).max(0.0);
                self.b.syncstate[i] = if self.l_sync.v > 0.0 {
                    leader_left
                } else {
                    self.b.oscstate[i]
                };
                self.last_level[i] = level;

                // The level runs linearly from just after the impulse to last_level
                self.start_level[i] = lvl_start + (level - lvl_start) * frac;

                self.dc_uni[i] = dcu;
                self.b.dcbuffer[self.b.bufpos + FIROFFSET] += dcu;
                self.b.state[i] = (s + 1) & 3;
                self.pwidth[i] = pw;
                self.pwidth2[i] = pw2;
            }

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
        self.pitch = pitch0.min(148.0);
        self.drift = drift;
        self.b.pitchmult_inv = (1.0f64).max(
            storage.dsamplerate_os
                * (1.0f32 / 8.175798915f32) as f64
                * storage.note_to_pitch_inv(self.pitch) as f64,
        ) as f32;
        // This must be a real division, reciprocal approximation is not precise enough
        self.b.pitchmult = 1.0f32 / self.b.pitchmult_inv;

        // init chose a start phase for each voice but could not seed the shared integrator,
        // because how much level a voice contributes depends on the stereo flag, which only
        // arrives here. Do it on the first block (issue #7570).
        if self.first_run {
            let mut s_l = 0.0f32;
            let mut s_r = 0.0f32;
            for u in 0..self.b.n_unison as usize {
                let v = self.start_level[u] * self.b.out_attenuation;
                if stereo {
                    s_l += v * self.b.pan_l[u];
                    s_r += v * self.b.pan_r[u];
                } else {
                    s_l += v;
                }
            }
            self.b.osc_out = s_l;
            self.b.osc_out_r = s_r;
        }

        // And step all my internal parameters
        self.update_lagvals(ctx, false);
        self.l_pw.process();
        self.l_pw2.process();
        self.l_shape.process();
        self.l_sub.process();
        self.l_sync.process();

        let n_unison = self.b.n_unison as usize;
        if let Some(master_osc) = fm {
            for l in 0..n_unison {
                self.b.drift_lfo[l].next(storage);
            }
            for s in 0..BLOCK_SIZE_OS {
                let fmmul = limit_range(1.0 + depth * master_osc[s], 0.1, 1.9);
                let a = self.b.pitchmult * fmmul;
                self.fm_delay = s;
                for l in 0..n_unison {
                    while (self.l_sync.v > 0.0 && self.b.syncstate[l] < a) || self.b.oscstate[l] < a
                    {
                        self.fm_mul_inv = rcp(fmmul);
                        self.convolute(ctx, l, true, stereo);
                    }
                    self.b.oscstate[l] -= a;
                    if self.l_sync.v > 0.0 {
                        self.b.syncstate[l] -= a;
                    }
                }
            }
        } else {
            // The amount of phase space we need to cover is the oversample block size * the
            // wavelength
            let a = BLOCK_SIZE_OS as f32 * self.b.pitchmult;
            for l in 0..n_unison {
                self.b.drift_lfo[l].next(storage);
                while (self.l_sync.v > 0.0 && self.b.syncstate[l] < a) || self.b.oscstate[l] < a {
                    self.convolute(ctx, l, false, stereo);
                }
                self.b.oscstate[l] -= a;
                if self.l_sync.v > 0.0 {
                    self.b.syncstate[l] -= a;
                }
            }
        }

        let mut hpfblock = [0.0f32; BLOCK_SIZE_OS];
        self.li_hpf.store_block(&mut hpfblock);

        let mut mdc = self.dc;
        let oa = self.b.out_attenuation * self.b.pitchmult;
        let char_b0 = self.char_filt.coef_b0;
        let char_b1 = self.char_filt.coef_b1;
        let char_a1 = self.char_filt.coef_a1;
        let bp = self.b.bufpos;

        for k in 0..BLOCK_SIZE_OS {
            let dcb = self.b.dcbuffer[bp + k];
            let hpf = hpfblock[k];
            let mut ob = self.b.oscbuffer[bp + k];

            // a = prior output * HPF value
            let a = self.b.osc_out * hpf;
            // mdc += DC level
            mdc += dcb;
            // output buffer += DC * out attenuation
            ob -= mdc * oa;
            let last_osc_out = self.b.osc_out;
            self.b.osc_out = a + ob;

            // character filter (hifalloff/neutral/boost):
            // out2 = out2 * char_a1 + out * char_b0 + last_out * char_b1
            self.b.osc_out2 =
                self.b.osc_out2 * char_a1 + (self.b.osc_out * char_b0 + last_osc_out * char_b1);
            self.output[k] = self.b.osc_out2;

            if stereo {
                let mut ob = self.b.oscbuffer_r[bp + k];
                let a = self.b.osc_out_r * hpf;
                ob -= mdc * oa;
                let last_osc_out_r = self.b.osc_out_r;
                self.b.osc_out_r = a + ob;
                self.b.osc_out2_r = self.b.osc_out2_r * char_a1
                    + (self.b.osc_out_r * char_b0 + last_osc_out_r * char_b1);
                self.output_r[k] = self.b.osc_out2_r;
            }
        }

        self.dc = mdc;
        self.b.advance_buffers(stereo, true);
        self.first_run = false;
    }

    fn output(&self) -> &[f32; BLOCK_SIZE_OS] {
        &self.output
    }
    fn output_r(&self) -> &[f32; BLOCK_SIZE_OS] {
        &self.output_r
    }
}

impl OscillatorStatics for ClassicOscillator {
    fn init_ctrltypes(params: &mut [Parameter], _scene: usize, _oscnum: usize) {
        let p = &mut params[sid::OSC_P0..sid::OSC_P0 + N_OSC_PARAMS];
        p[CO_SHAPE].set_type_with_label(Ct::percent_bipolar, "Shape");
        p[CO_WIDTH1].set_type_with_label(Ct::percent, "Width 1");
        p[CO_WIDTH1].val_default.f = 0.5;
        p[CO_WIDTH2].set_type_with_label(Ct::percent, "Width 2");
        p[CO_WIDTH2].val_default.f = 0.5;
        p[CO_MAINSUBMIX].set_type_with_label(Ct::percent, "Sub Mix");
        p[CO_SYNC].set_type_with_label(Ct::syncpitch, "Sync");
        p[CO_UNISON_DETUNE].set_type_with_label(Ct::oscspread, "Unison Detune");
        p[CO_UNISON_VOICES].set_type_with_label(Ct::osccount, "Unison Voices");
    }
    fn init_default_values(params: &mut [Parameter]) {
        let p = &mut params[sid::OSC_P0..sid::OSC_P0 + N_OSC_PARAMS];
        p[CO_SHAPE].val.f = 0.0;
        p[CO_WIDTH1].val.f = 0.5;
        p[CO_WIDTH2].val.f = 0.5;
        p[CO_MAINSUBMIX].val.f = 0.0;
        p[CO_SYNC].val.f = 0.0;
        p[CO_UNISON_DETUNE].val.f = 0.1;
        p[CO_UNISON_VOICES].val.i = 1;
    }
}

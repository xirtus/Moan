// SPDX-License-Identifier: GPL-3.0-or-later
//! S&H Noise oscillator: port of Surge XT
//! `src/common/dsp/oscillators/SampleAndHoldOscillator.cpp/.h` and the
//! `AbstractBlitOscillator` base it uses (`OscillatorBase.h`, `ClassicOscillator.cpp`)
//! (Copyright 2018-2026 the Surge Synth Team; 2004-2018 Claes Johanson / Vember Audio).
//!
//! A band-limited (BLIT, windowed-sinc impulse) sample & hold of correlated random values.

use crate::local_bb::*;
use symp_riptide_core::consts::*;
use symp_riptide_core::ctrltypes::Ct;
use symp_riptide_core::osc::{OscCtx, Oscillator, OscillatorStatics};
use symp_riptide_core::params::{sid, Parameter};
use symp_riptide_core::storage::Storage;
#[allow(unused_imports)]
use symp_riptide_core::util::*;

pub const SHN_CORRELATION: usize = 0;
pub const SHN_WIDTH: usize = 1;
pub const SHN_LOWCUT: usize = 2;
pub const SHN_HIGHCUT: usize = 3;
pub const SHN_SYNC: usize = 4;
pub const SHN_UNISON_DETUNE: usize = 5;
pub const SHN_UNISON_VOICES: usize = 6;

// const float integrator_hpf = 0.9992144f;		// 44.1 kHz
// const float integrator_hpf = 0.9982f;		// 44.1 kHz	 Magic Moog freq
// const float integrator_hpf = 0.999f; (unused: shadowed by the base-class member)
// 290 samples to fall 50% (British) (is probably a 2-pole HPF)
// 202 samples (American)
// pow(ln(0.5)/(samplerate/50hz)
const HPF_CYCLE_LOSS: f32 = 0.995;

const OB_SIZE: usize = OB_LENGTH + FIRIPOL_N;

pub struct SampleAndHoldOscillator {
    output: [f32; BLOCK_SIZE_OS],
    output_r: [f32; BLOCK_SIZE_OS],
    // AbstractBlitOscillator
    oscbuffer: [f32; OB_SIZE],
    oscbuffer_r: [f32; OB_SIZE],
    dcbuffer: [f32; OB_SIZE],
    osc_out: f32,
    osc_out_r: f32,
    integrator_hpf: f32,
    pitchmult: f32,
    pitchmult_inv: f32,
    bufpos: usize,
    n_unison: usize,
    out_attenuation: f32,
    out_attenuation_inv: f32,
    detune_bias: f32,
    detune_offset: f32,
    oscstate: [f32; MAX_UNISON],
    syncstate: [f32; MAX_UNISON],
    rate: [f32; MAX_UNISON],
    drift_lfo: [DriftLfo; MAX_UNISON],
    pan_l: [f32; MAX_UNISON],
    pan_r: [f32; MAX_UNISON],
    state: [i32; MAX_UNISON],
    drift: f32,
    // SampleAndHoldOscillator
    li_hpf: LipolPs,
    first_run: bool,
    dc: f32,
    last_level: [f32; MAX_UNISON],
    last_level2: [f32; MAX_UNISON],
    pwidth: [f32; MAX_UNISON],
    // Random start phase (0..1 of the leader cycle) and held level each voice draws in ::init.
    // They are turned into oscillator state on the first ::process_block, after prepare_block
    // has worked out the periods and level compensation the voice will run at, and where the
    // stereo flag needed to seed the shared integrator first arrives.
    start_phase: [f32; MAX_UNISON],
    start_level: [f32; MAX_UNISON],
    seed_start_phase: bool,
    pitch: f32,
    l_pw: LagF64,
    l_shape: LagF64,
    l_smooth: LagF64,
    l_sub: LagF64,
    l_sync: LagF64,
    fm_delay: usize,
    fm_mul_inv: f32,
    // Everything convolute() needs that only changes once per block, see prepare_block()
    t_follower: [f32; MAX_UNISON],
    t_leader: [f32; MAX_UNISON],
    level_comp: [f32; MAX_UNISON],
    wf_base: f32,
    one_minus_wf_abs: f32,
    rcp_one_minus_wf_abs: f32,
    pw_target: f32,
    p24pmi: f32,
    economy: bool,
    rng: MinStdRand,
    lp: BiquadFilter,
    hp: BiquadFilter,
}

impl SampleAndHoldOscillator {
    pub fn new(storage: &Storage) -> Self {
        let mut ihpf = 1.0f32 - 2.0f32 * 20.0f32 * storage.samplerate_inv;
        ihpf *= ihpf;
        SampleAndHoldOscillator {
            output: [0.0; BLOCK_SIZE_OS],
            output_r: [0.0; BLOCK_SIZE_OS],
            oscbuffer: [0.0; OB_SIZE],
            oscbuffer_r: [0.0; OB_SIZE],
            dcbuffer: [0.0; OB_SIZE],
            osc_out: 0.0,
            osc_out_r: 0.0,
            integrator_hpf: ihpf,
            pitchmult: 1.0,
            pitchmult_inv: 1.0,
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
            drift: 0.0,
            li_hpf: LipolPs::new(false),
            first_run: true,
            dc: 0.0,
            last_level: [0.0; MAX_UNISON],
            last_level2: [0.0; MAX_UNISON],
            pwidth: [0.0; MAX_UNISON],
            start_phase: [0.0; MAX_UNISON],
            start_level: [0.0; MAX_UNISON],
            seed_start_phase: false,
            pitch: 0.0,
            l_pw: LagF64::new(),
            l_shape: LagF64::new(),
            l_smooth: LagF64::new(),
            l_sub: LagF64::new(),
            l_sync: LagF64::new(),
            fm_delay: 0,
            fm_mul_inv: 1.0,
            t_follower: [0.0; MAX_UNISON],
            t_leader: [0.0; MAX_UNISON],
            level_comp: [1.0; MAX_UNISON],
            wf_base: 0.0,
            one_minus_wf_abs: 1.0,
            rcp_one_minus_wf_abs: 1.0,
            pw_target: 0.5,
            p24pmi: 0.0,
            economy: false,
            rng: MinStdRand::new(1),
            lp: BiquadFilter::new(),
            hp: BiquadFilter::new(),
        }
    }

    /// Reseed the noise generator (C++ `rng = std::minstd_rand(seed)`); for reference tests.
    #[doc(hidden)]
    pub fn set_rng_seed(&mut self, seed: u32) {
        self.rng = MinStdRand::new(seed);
    }

    /// `AbstractBlitOscillator::prepare_unison`.
    fn prepare_unison(&mut self, voices: usize) {
        let us = UnisonSetup::new(voices as i32);
        self.out_attenuation_inv = us.attenuation_inv();
        self.out_attenuation = 1.0f32 / self.out_attenuation_inv;
        self.detune_bias = us.detune_bias();
        self.detune_offset = us.detune_offset();
        for v in 0..voices {
            let (l, r) = us.pan_law(v as i32);
            self.pan_l[v] = l;
            self.pan_r[v] = r;
        }
    }

    fn update_lagvals(&mut self, ctx: &OscCtx, is_init: bool) {
        let st = ctx.storage;
        let o = &ctx.osc;
        self.l_sync.new_value(0.0f32.max(o.f(SHN_SYNC)) as f64);
        self.l_pw
            .new_value(limit_range(o.f(SHN_WIDTH), 0.001, 0.999) as f64);
        self.l_shape.new_value(o.f(SHN_CORRELATION) as f64);
        self.l_smooth.new_value(o.f(SHN_LOWCUT) as f64);
        self.l_sub.new_value(o.f(SHN_HIGHCUT) as f64);

        let pp = st.note_to_pitch_tuningctr((self.pitch as f64 + self.l_sync.v) as f32);
        let invt = (4.0f64 * (1.0f64).min(8.175798915 * pp as f64 * st.dsamplerate_os_inv)) as f32;
        // TODO: Make a lookup table
        // In C++ this `integrator_hpf` is the AbstractBlitOscillator member ((1 - 40/sr)^2), which
        // shadows the file-scope `const float integrator_hpf = 0.999f`.
        let hpf2 = self.integrator_hpf.min(HPF_CYCLE_LOSS.powf(invt));
        self.li_hpf.set_target(hpf2);

        if is_init {
            self.l_pw.instantize();
            self.l_shape.instantize();
            self.l_smooth.instantize();
            self.l_sub.instantize();
            self.l_sync.instantize();
        }
    }

    fn prepare_block(&mut self, ctx: &OscCtx) {
        let st = ctx.storage;
        let o = &ctx.osc;
        self.economy = o.p(SHN_SYNC).deform_type != 0;
        let absolute = o.p(SHN_UNISON_DETUNE).absolute;
        let spread = if self.n_unison > 1 {
            o.p(SHN_UNISON_DETUNE).get_extended(o.f(SHN_UNISON_DETUNE))
        } else {
            0.0
        };
        // Economy Mode: no voice runs more than four impulses per oversampled sample. Past that
        // point every extra impulse only lowers the in-band level (3 dB per octave), so the
        // level drop is applied directly instead of being paid for in convolutions
        let tmin = 0.5f32 * self.pitchmult;

        for v in 0..self.n_unison {
            let mut detune = self.drift * self.drift_lfo[v].val();
            if self.n_unison > 1 {
                detune += spread * (self.detune_bias * v as f32 + self.detune_offset);
            }
            let mut t: f32;
            let tm: f32;
            if absolute {
                // see the comment in ClassicOscillator in the absolute branch
                let ad = (detune * st.note_to_pitch_inv_ignoring_tuning(self.pitch) * 16.0) as f64
                    / 0.9443;
                tm = st.note_to_pitch_inv_ignoring_tuning(ad as f32) * 2.0;
                t = st.note_to_pitch_inv_ignoring_tuning((ad + self.l_sync.v) as f32);
                if (t as f64) < 0.01 {
                    t = 0.01;
                }
            } else {
                tm = st.note_to_pitch_inv_tuningctr(detune) * 2.0;
                t = st.note_to_pitch_inv_tuningctr((detune as f64 + self.l_sync.v) as f32);
            }
            let mut lc = 1.0f32;
            if self.economy && t < tmin {
                lc = (t / tmin).sqrt();
                t = tmin;
            }
            self.t_follower[v] = t;
            self.t_leader[v] = tm;
            self.level_comp[v] = lc;
        }

        self.wf_base = (self.l_shape.v * 0.8) as f32;
        self.one_minus_wf_abs = 1.0 - self.wf_base.abs();
        // C++ uses the SSE reciprocal approximation `_mm_rcp_ss` (mech::rcp), whose precision is
        // CPU-dependent; we use the exact reciprocal.
        self.rcp_one_minus_wf_abs = 1.0 / self.one_minus_wf_abs;
        self.pw_target = self.l_pw.v as f32;
        self.p24pmi = (1u32 << 24) as f32 * self.pitchmult_inv;
    }

    fn convolute(&mut self, sinctable: &[f32], voice: usize, fm: bool, stereo: bool) {
        let mut invertcorrelation = 1.0f32;
        let ipos: u32;
        if self.syncstate[voice] < self.oscstate[voice] {
            ipos = if fm {
                (self.p24pmi * self.syncstate[voice] * self.fm_mul_inv) as u32
            } else {
                (self.p24pmi * self.syncstate[voice]) as u32
            };
            if self.state[voice] == 1 {
                invertcorrelation = -1.0;
            }
            self.state[voice] = 0;
            self.oscstate[voice] = self.syncstate[voice];
            self.syncstate[voice] += self.t_leader[voice];
            self.syncstate[voice] = 0.0f32.max(self.syncstate[voice]);
        } else {
            ipos = if fm {
                (self.p24pmi * self.oscstate[voice] * self.fm_mul_inv) as u32
            } else {
                (self.p24pmi * self.oscstate[voice]) as u32
            };
        }

        let delay = if fm {
            self.fm_delay as u32
        } else {
            (ipos >> 24) & 0x3f
        };
        let m = (((ipos >> 16) & 0xff) as usize) * (FIRIPOL_N << 1);
        let lipol = (ipos & 0xffff) as f32;

        let t = self.t_follower[voice];
        let wf = self.wf_base * invertcorrelation;
        let rand11 = self.rng.uniform_f32(-1.0, 1.0);
        // the correlation recursion runs on the uncompensated level
        let mut randt = rand11 * self.one_minus_wf_abs - wf * self.last_level2[voice];
        randt *= self.rcp_one_minus_wf_abs;
        randt = 0.5f32.min((-0.5f32).max(randt));
        self.last_level2[voice] = randt;
        randt *= self.level_comp[voice];

        if self.state[voice] == 0 {
            self.pwidth[voice] = self.pw_target;
        }

        let mut g = randt - self.last_level[voice];
        self.last_level[voice] = randt;
        g *= self.out_attenuation;
        let base = self.bufpos + delay as usize;
        if stereo {
            let g_r = g * self.pan_r[voice];
            g *= self.pan_l[voice];
            for k in 0..FIRIPOL_N {
                let s = sinctable[m + k] + sinctable[m + k + FIRIPOL_N] * lipol;
                self.oscbuffer[base + k] += s * g;
                self.oscbuffer_r[base + k] += s * g_r;
            }
        } else {
            for k in 0..FIRIPOL_N {
                let s = sinctable[m + k] + sinctable[m + k + FIRIPOL_N] * lipol;
                self.oscbuffer[base + k] += s * g;
            }
        }

        if (self.state[voice] & 1) != 0 {
            self.rate[voice] = (t as f64 * (1.0 - self.pwidth[voice] as f64)) as f32;
        } else {
            self.rate[voice] = t * self.pwidth[voice];
        }
        self.oscstate[voice] += self.rate[voice];
        self.oscstate[voice] = 0.0f32.max(self.oscstate[voice]);
        self.state[voice] = (self.state[voice] + 1) & 1;
    }

    fn apply_filter(&mut self, ctx: &OscCtx) {
        let st = ctx.storage;
        let lc = ctx.osc.p(SHN_LOWCUT);
        let hc = ctx.osc.p(SHN_HIGHCUT);
        if !lc.deactivated {
            let pv = limit_range(ctx.osc.f(SHN_LOWCUT), lc.val_min.f, lc.val_max.f);
            self.hp.coeff_hp(
                BiquadFilter::calc_omega(st, pv as f64 / 12.0) / OSC_OVERSAMPLING as f64,
                0.707,
            );
        }
        if !hc.deactivated {
            let pv = limit_range(ctx.osc.f(SHN_HIGHCUT), hc.val_min.f, hc.val_max.f);
            self.lp.coeff_lp2b(
                BiquadFilter::calc_omega(st, pv as f64 / 12.0) / OSC_OVERSAMPLING as f64,
                0.707,
            );
        }
        for k in (0..BLOCK_SIZE_OS).step_by(BLOCK_SIZE) {
            if !lc.deactivated {
                self.hp.process_block_stereo(
                    &mut self.output[k..k + BLOCK_SIZE],
                    &mut self.output_r[k..k + BLOCK_SIZE],
                );
            }
            if !hc.deactivated {
                self.lp.process_block_stereo(
                    &mut self.output[k..k + BLOCK_SIZE],
                    &mut self.output_r[k..k + BLOCK_SIZE],
                );
            }
        }
    }
}

impl Oscillator for SampleAndHoldOscillator {
    fn init(&mut self, ctx: &OscCtx, pitch: f32, is_display: bool, nonzero_init_drift: bool) {
        let st = ctx.storage;
        let o = &ctx.osc;
        self.first_run = true;
        self.osc_out = 0.0;
        self.osc_out_r = 0.0;
        self.bufpos = 0;
        self.dc = 0.0;

        let rate = 0.05f64;
        self.l_pw.set_rate(rate);
        self.l_shape.set_rate(rate);
        self.l_sub.set_rate(rate);
        self.l_sync.set_rate(rate);

        self.n_unison = limit_range_i(o.static_i(SHN_UNISON_VOICES), 1, MAX_UNISON as i32) as usize;
        if is_display {
            self.n_unison = 1;
            self.rng = MinStdRand::new(2);
        } else {
            self.rng = MinStdRand::seed_i32(st.rand());
        }
        self.prepare_unison(self.n_unison);

        self.oscbuffer.fill(0.0);
        self.oscbuffer_r.fill(0.0);
        self.last_level = [0.0; MAX_UNISON];
        self.last_level2 = [0.0; MAX_UNISON];

        self.pitch = pitch;
        self.update_lagvals(ctx, true);

        let retrig = o.retrigger();
        self.seed_start_phase = !(retrig || is_display);

        for i in 0..self.n_unison {
            if retrig || is_display {
                self.oscstate[i] = 0.0;
                self.syncstate[i] = 0.0;
                self.last_level[i] = 0.0;
                self.start_level[i] = 0.0;
                self.pwidth[i] = self.l_pw.v.clamp(0.001, 0.999) as f32;
            } else {
                // Start partway through a held value rather than delaying the first step by a
                // random amount (#7570). Draw a phase and a level here, and let the first
                // process_block place the voice, once prepare_block has the periods.
                self.start_phase[i] = st.rand_01();
                self.start_level[i] = st.rand_01() - 0.5;
                // placeholders until the first ::process_block replaces them
                self.oscstate[i] = 0.0;
                self.syncstate[i] = 0.0;
                self.last_level[i] = 0.0;
                self.pwidth[i] = self.l_pw.v.clamp(0.001, 0.999) as f32;
            }
            self.state[i] = 0;
            self.drift_lfo[i].init(nonzero_init_drift, st);
        }

        self.hp.coeff_instantize();
        self.lp.coeff_instantize();
        self.hp.coeff_hp(
            BiquadFilter::calc_omega(st, o.p(SHN_LOWCUT).val.f as f64 / 12.0)
                / OSC_OVERSAMPLING as f64,
            0.707,
        );
        self.lp.coeff_lp2b(
            BiquadFilter::calc_omega(st, o.p(SHN_HIGHCUT).val.f as f64 / 12.0)
                / OSC_OVERSAMPLING as f64,
            0.707,
        );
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
        let st = ctx.storage;
        let sinctable: &[f32] = &st.sinc.sinctable;
        self.pitch = 148.0f32.min(pitch0);
        self.drift = drift;
        self.pitchmult_inv = (1.0f64)
            .max(st.dsamplerate_os * (1.0 / 8.175798915) * st.note_to_pitch_inv(self.pitch) as f64)
            as f32;
        // This must be a real division, reciprocal-approximation is not precise enough
        self.pitchmult = 1.0f32 / self.pitchmult_inv;

        self.update_lagvals(ctx, false);
        self.l_pw.process();
        self.l_shape.process();
        self.l_smooth.process();
        self.l_sub.process();
        self.l_sync.process();

        for l in 0..self.n_unison {
            self.drift_lfo[l].next(st);
        }

        self.prepare_block(ctx);

        // ::init drew a start phase and a held level for each voice. Turn them into state here,
        // after prepare_block, so the voice is placed using the same periods and Economy Mode
        // level compensation it is about to run at, and seed the shared integrator, which needs
        // the stereo flag that only arrives here. See #7570.
        if self.first_run {
            self.first_run = false;
            let mut s_l = 0.0f32;
            let mut s_r = 0.0f32;
            for u in 0..self.n_unison {
                if self.seed_start_phase {
                    let t = self.t_follower[u];
                    let pw = self.pw_target;
                    let phase: f32;
                    if self.l_sync.v > 0.0 {
                        // As in ClassicOscillator: with sync on, the phase is drawn over the
                        // leader cycle, syncstate counts down to the next leader reset, and the
                        // follower sits where it would be after that many of its own cycles.
                        let leader_phase = self.start_phase[u] * self.t_leader[u];
                        self.syncstate[u] = 0.0f32.max(self.t_leader[u] - leader_phase);
                        phase = leader_phase % t;
                    } else {
                        phase = self.start_phase[u] * t;
                    }
                    // One follower cycle is two segments: t * pw after a state 0 impulse, then
                    // t * (1 - pw) after a state 1 impulse. oscstate is the time left in the
                    // current segment and state is the one the next impulse starts.
                    if phase < t * pw {
                        self.oscstate[u] = t * pw - phase;
                        self.state[u] = 1;
                    } else {
                        self.oscstate[u] = 0.0f32.max(t - phase);
                        self.state[u] = 0;
                    }
                    if !(self.l_sync.v > 0.0) {
                        self.syncstate[u] = self.oscstate[u];
                    }
                    // the correlation recursion runs on the uncompensated level, as in convolute
                    self.last_level2[u] = self.start_level[u];
                    self.start_level[u] *= self.level_comp[u];
                    self.last_level[u] = self.start_level[u];
                    self.pwidth[u] = pw;
                }
                let v = self.start_level[u] * self.out_attenuation;
                if stereo {
                    s_l += v * self.pan_l[u];
                    s_r += v * self.pan_r[u];
                } else {
                    s_l += v;
                }
            }
            self.osc_out = s_l;
            self.osc_out_r = s_r;
        }

        if let Some(master) = fm {
            for s in 0..BLOCK_SIZE_OS {
                let fmmul = limit_range(1.0 + depth * master[s], 0.1, 1.9);
                let a = self.pitchmult * fmmul;
                self.fm_delay = s;
                for l in 0..self.n_unison {
                    while self.oscstate[l] < a {
                        // C++: mech::rcp (approximate); exact here
                        self.fm_mul_inv = 1.0 / fmmul;
                        self.convolute(sinctable, l, true, stereo);
                    }
                    self.oscstate[l] -= a;
                    if self.l_sync.v > 0.0 {
                        self.syncstate[l] -= a;
                    }
                }
            }
        } else {
            let a = BLOCK_SIZE_OS as f32 * self.pitchmult;
            for l in 0..self.n_unison {
                while self.syncstate[l] < a || self.oscstate[l] < a {
                    self.convolute(sinctable, l, false, stereo);
                }
                self.oscstate[l] -= a;
                if self.l_sync.v > 0.0 {
                    self.syncstate[l] -= a;
                }
            }
        }

        let mut hpfblock = [0.0f32; BLOCK_SIZE_OS];
        self.li_hpf.store_block(&mut hpfblock);
        let mdc = self.dc;
        let oa = self.out_attenuation * self.pitchmult;
        for k in 0..BLOCK_SIZE_OS {
            let hpf = hpfblock[k];
            let ob = self.oscbuffer[self.bufpos + k];
            let a = self.osc_out * hpf;
            let ob = ob - mdc * oa;
            self.osc_out = a + ob;
            self.output[k] = self.osc_out;
            if stereo {
                let ob = self.oscbuffer_r[self.bufpos + k];
                let a = self.osc_out_r * hpf;
                let ob = ob - mdc * oa;
                self.osc_out_r = a + ob;
                self.output_r[k] = self.osc_out_r;
            }
        }
        self.dc = mdc;

        let bp = self.bufpos;
        self.oscbuffer[bp..bp + BLOCK_SIZE_OS].fill(0.0);
        if stereo {
            self.oscbuffer_r[bp..bp + BLOCK_SIZE_OS].fill(0.0);
        }
        self.dcbuffer[bp..bp + BLOCK_SIZE_OS].fill(0.0);

        self.bufpos = (self.bufpos + BLOCK_SIZE_OS) & (OB_LENGTH - 1);

        // each block overlap FIRipol_N samples into the next (due to impulses not being wrapped
        // around the block edges copy the overlapping samples to the new block position
        if self.bufpos == 0 {
            for k in 0..FIRIPOL_N {
                self.oscbuffer[k] = self.oscbuffer[OB_LENGTH + k];
                self.oscbuffer[OB_LENGTH + k] = 0.0;
                if stereo {
                    self.oscbuffer_r[k] = self.oscbuffer_r[OB_LENGTH + k];
                    self.oscbuffer_r[OB_LENGTH + k] = 0.0;
                }
            }
        }

        self.apply_filter(ctx);
    }

    fn output(&self) -> &[f32; BLOCK_SIZE_OS] {
        &self.output
    }
    fn output_r(&self) -> &[f32; BLOCK_SIZE_OS] {
        &self.output_r
    }
}

impl OscillatorStatics for SampleAndHoldOscillator {
    fn init_ctrltypes(params: &mut [Parameter], _scene: usize, _oscnum: usize) {
        let p = &mut params[sid::OSC_P0..sid::OSC_P0 + N_OSC_PARAMS];
        p[SHN_CORRELATION].set_type_with_label(Ct::percent_bipolar, "Correlation");
        p[SHN_WIDTH].set_type_with_label(Ct::percent, "Width");
        p[SHN_WIDTH].val_default.f = 0.5;
        p[SHN_LOWCUT].set_type_with_label(Ct::freq_audible_deactivatable_hp, "Low Cut");
        p[SHN_HIGHCUT].set_type_with_label(Ct::freq_audible_deactivatable_lp, "High Cut");
        p[SHN_SYNC].set_type_with_label(Ct::syncpitch_deformable, "Sync");
        p[SHN_UNISON_DETUNE].set_type_with_label(Ct::oscspread, "Unison Detune");
        p[SHN_UNISON_VOICES].set_type_with_label(Ct::osccount, "Unison Voices");
    }

    fn init_default_values(params: &mut [Parameter]) {
        let p = &mut params[sid::OSC_P0..sid::OSC_P0 + N_OSC_PARAMS];
        p[SHN_CORRELATION].val.f = 0.0;
        p[SHN_WIDTH].val.f = 0.5;
        // low cut at the bottom
        p[SHN_LOWCUT].val.f = p[SHN_LOWCUT].val_min.f;
        p[SHN_LOWCUT].deactivated = true;
        // high cut at the top
        p[SHN_HIGHCUT].val.f = p[SHN_HIGHCUT].val_max.f;
        p[SHN_HIGHCUT].deactivated = true;
        p[SHN_SYNC].val.f = 0.0;
        p[SHN_SYNC].deform_type = 1; // Economy Mode on
        p[SHN_UNISON_DETUNE].val.f = 0.1;
        p[SHN_UNISON_VOICES].val.i = 1;
    }

    fn handle_streaming_mismatches(
        params: &mut [Parameter],
        streaming_revision: i32,
        _current_revision: i32,
    ) {
        let p = &mut params[sid::OSC_P0..sid::OSC_P0 + N_OSC_PARAMS];
        if streaming_revision <= 12 {
            p[SHN_LOWCUT].val.f = p[SHN_LOWCUT].val_min.f; // low cut at the bottom
            p[SHN_LOWCUT].deactivated = true;
            p[SHN_HIGHCUT].val.f = p[SHN_HIGHCUT].val_max.f; // high cut at the top
            p[SHN_SYNC].deactivated = true;
        }
        // Economy Mode arrived while revision 31 was current, so older patches load with it off
        if streaming_revision < 31 {
            p[SHN_SYNC].deform_type = 0;
        }
    }
}

// SPDX-License-Identifier: GPL-3.0-or-later
//! String oscillator: port of Surge XT `src/common/dsp/oscillators/StringOscillator.cpp/.h`
//! (Copyright 2018-2026 the Surge Synth Team).
//!
//! String oscillator is a self-oscillating delay with various filters and feedback options.
//!
//! The basic circuit is
//!
//! At init:
//! - Excite the delay line with an input. In 'chirp' mode this is only pre-play and in
//!   'continuous' mode it is scaled by the amplitude during play
//!
//! At runtime:
//! - run two delay lines seeded the same and take two taps, tap1 and tap2, and create an output
//!   which is (1-mix) * tap1 + mix * tap2
//! - create a feedback signal fb* tap + excitation in each line
//! - run that feedback signal through a tone filter in each line
//! - drive that feedback signal and run it through a soft clipper in each line
//! - write that feedback signal to the head of the delay line
//!
//! The two 16384-sample delay lines live inside the oscillator (about 131 KB) instead of coming
//! from Surge's memory pool, so construction never allocates.

use crate::local_bb::*;
use symp_riptide_core::consts::*;
use symp_riptide_core::ctrltypes::Ct;
use symp_riptide_core::osc::{OscCtx, Oscillator, OscillatorStatics};
use symp_riptide_core::params::{sid, Parameter};
use symp_riptide_core::storage::Storage;
#[allow(unused_imports)]
use symp_riptide_core::util::*;

pub const STR_EXCITER_MODE: usize = 0;
pub const STR_EXCITER_LEVEL: usize = 1;
pub const STR_STR1_DECAY: usize = 2;
pub const STR_STR2_DECAY: usize = 3;
pub const STR_STR2_DETUNE: usize = 4;
pub const STR_STR_BALANCE: usize = 5;
pub const STR_STIFFNESS: usize = 6;

/// `exciter_modes`
pub mod exciter {
    pub const BURST_NOISE: i32 = 0;
    pub const BURST_PINK_NOISE: i32 = 1;
    pub const BURST_SINE: i32 = 2;
    pub const BURST_TRI: i32 = 3;
    pub const BURST_RAMP: i32 = 4;
    pub const BURST_SQUARE: i32 = 5;
    pub const BURST_SWEEP: i32 = 6;
    pub const CONSTANT_NOISE: i32 = 7;
    pub const CONSTANT_PINK_NOISE: i32 = 8;
    pub const CONSTANT_SINE: i32 = 9;
    pub const CONSTANT_TRI: i32 = 10;
    pub const CONSTANT_RAMP: i32 = 11;
    pub const CONSTANT_SQUARE: i32 = 12;
    pub const CONSTANT_SWEEP: i32 = 13;
    pub const CONSTANT_AUDIOIN: i32 = 14;
    pub const CONSTANT_SCENE_A_IN: i32 = 15;
}
use exciter::*;

/// `deform_modes`
pub mod deform {
    pub const OS_ONEX: i32 = 1 << 1;
    pub const OS_TWOX: i32 = 1 << 2;
    pub const OS_ALL: i32 = OS_ONEX | OS_TWOX;
    pub const INTERP_ZOH: i32 = 1 << 3;
    pub const INTERP_LIN: i32 = 1 << 4;
    pub const INTERP_SINC: i32 = 1 << 5;
    pub const INTERP_ALL: i32 = INTERP_ZOH | INTERP_LIN | INTERP_SINC;
    pub const FILTER_FIXED: i32 = 1 << 6;
    pub const FILTER_KEYTRACK: i32 = 1 << 7;
    pub const FILTER_COMPENSATE: i32 = 1 << 8;
    pub const FILTER_ALL: i32 = FILTER_FIXED | FILTER_KEYTRACK | FILTER_COMPENSATE;
}
use deform::*;

pub const STRINGOSC_EXCITATIONS_COUNT: i32 = 16;

pub fn stringosc_excitation_name(i: i32) -> &'static str {
    match i {
        BURST_NOISE => "Burst Noise",
        BURST_PINK_NOISE => "Burst Pink Noise",
        BURST_SINE => "Burst Sine",
        BURST_RAMP => "Burst Ramp",
        BURST_TRI => "Burst Triangle",
        BURST_SQUARE => "Burst Square",
        BURST_SWEEP => "Burst Sweep",
        CONSTANT_NOISE => "Constant Noise",
        CONSTANT_PINK_NOISE => "Constant Pink Noise",
        CONSTANT_SINE => "Constant Sine",
        CONSTANT_TRI => "Constant Triangle",
        CONSTANT_RAMP => "Constant Ramp",
        CONSTANT_SQUARE => "Constant Square",
        CONSTANT_SWEEP => "Constant Sweep",
        CONSTANT_AUDIOIN => "Audio In",
        CONSTANT_SCENE_A_IN => "Scene A",
        _ => "Unknown",
    }
}

pub const MAX_OVERSAMPLE: usize = 2;
const COMB: usize = 16384;
type DelayLine = SseSincDelayLine<COMB, { COMB + FIRIPOL_N }>;

pub struct StringOscillator {
    output: [f32; BLOCK_SIZE_OS],
    output_r: [f32; BLOCK_SIZE_OS],
    pub phase1: f32,
    pub phase2: f32,
    keep_phase_on_init: bool,
    examp: LagF32,
    tap: [LagF32; 2],
    t2level: LagF32,
    feedback: [LagF32; 2],
    tone: LagF32,
    fmdepth: LagF32,
    delay_line: [DelayLine; 2],
    drift_lfo: [DriftLfo; 2],
    char_filt: CharacterFilter,
    gen: MinStdRand,
    dust_buffer: [[f32; BLOCK_SIZE_OS * MAX_OVERSAMPLE]; 2],
    lp: BiquadFilter,
    hp: BiquadFilter,
    noise_lp: BiquadFilter,
    halfband: HalfRateFilter,
    /// Patch "Character" (Surge `storage->getPatch().character`), read at `init`. 1 = neutral.
    pub character: i32,
}

impl StringOscillator {
    pub const DUSTPOS: f32 = 0.998;
    pub const DUSTNEG: f32 = 1.0 - Self::DUSTPOS;

    pub fn new(_storage: &Storage) -> Self {
        StringOscillator {
            output: [0.0; BLOCK_SIZE_OS],
            output_r: [0.0; BLOCK_SIZE_OS],
            phase1: 0.0,
            phase2: 0.0,
            keep_phase_on_init: false,
            examp: LagF32::new(),
            tap: [LagF32::new(); 2],
            t2level: LagF32::new(),
            feedback: [LagF32::new(); 2],
            tone: LagF32::new(),
            fmdepth: LagF32::new(),
            delay_line: [DelayLine::new(), DelayLine::new()],
            drift_lfo: [DriftLfo::new(); 2],
            char_filt: CharacterFilter::new(),
            gen: MinStdRand::new(1),
            dust_buffer: [[0.0; BLOCK_SIZE_OS * MAX_OVERSAMPLE]; 2],
            lp: BiquadFilter::new(),
            hp: BiquadFilter::new(),
            noise_lp: BiquadFilter::new(),
            halfband: HalfRateFilter::new(6, true),
            character: 1,
        }
    }

    #[inline]
    fn urd(&mut self) -> f32 {
        self.gen.canonical_f32()
    }

    fn get_oversample_level(ctx: &OscCtx) -> usize {
        if ctx.osc.p(STR_EXCITER_LEVEL).deform_type & OS_TWOX != 0 {
            2
        } else {
            1
        }
    }

    fn fill_dust_buffer(&mut self, ctx: &OscCtx) {
        for i in 0..BLOCK_SIZE_OS * Self::get_oversample_level(ctx) {
            let mut v0 = self.urd() * 2.0 - 1.0;
            let mut v1 = self.urd() * 2.0 - 1.0;
            self.noise_lp.process_sample_nolag(&mut v0, &mut v1);
            self.dust_buffer[0][i] = (v0 as f64 * 1.7) as f32;
            self.dust_buffer[1][i] = (v1 as f64 * 1.7) as f32;
        }
    }

    pub fn pitch_adjustment_for_stiffness(ctx: &OscCtx) -> f32 {
        let filter_mode = ctx.osc.p(STR_STIFFNESS).deform_type & FILTER_ALL;
        if filter_mode & FILTER_COMPENSATE == 0 {
            return 0.0;
        }
        let tv = limit_range(ctx.osc.f(STR_STIFFNESS), -1.0, 1.0);
        // I just whacked at it in a tuner at levels and came up with this. These are pitch
        // shifts so basically i ran A/69/440 into a tuner with the burst chirp and saw how far
        // we were off in frequency at 0, 25, 50 etc... then converted to notes using 12TET
        const RETUNES_NEG: [f32; 5] = [-0.0591202, -0.122405, -0.225738, -0.406056, -0.7590243];
        const RETUNES_POS: [f32; 5] = [0.02752047, 0.09026062, 0.31, 0.615, 0.87];
        let (retunes, fidx) = if tv < 0.0 {
            (&RETUNES_NEG, limit_range(-4.0 * tv, 0.0, 4.0))
        } else {
            (&RETUNES_POS, limit_range(4.0 * tv, 0.0, 4.0))
        };
        let idx = limit_range_i(fidx as i32, 0, 3) as usize;
        let frac = fidx - idx as f32;
        let res = retunes[idx] * (1.0 - frac) + retunes[idx + 1] * frac;
        -res
    }

    fn configure_lp_and_hp_from_tone(&mut self, ctx: &OscCtx, pitch: f32) {
        let st = ctx.storage;
        let filter_mode = ctx.osc.p(STR_STIFFNESS).deform_type & FILTER_ALL;
        self.tone
            .new_value(limit_range(ctx.osc.f(STR_STIFFNESS), -1.0, 1.0));

        let clo = 10.0f32;
        let mut cmidhi = 60.0f32;
        let cmid = 100.0f32;
        let mut chi = -70.0f32;
        let mut hp_cutoff = chi;
        let mut lp_cutoff = cmid;

        if filter_mode & FILTER_FIXED != 0 {
            if self.tone.v > 0.0 {
                // OK so cool scale the HP cutoff
                let tv = self.tone.v;
                hp_cutoff = tv * (cmidhi - chi) + chi;
            } else {
                let tv = -self.tone.v;
                lp_cutoff = tv * (clo - cmid) + cmid;
            }
        } else {
            // If you change this you also need to recallibrate the tuning corrections!
            if self.tone.v > 0.0 {
                // We want a smaller range but chi stays the same so cmidhi - chi = 60 + 70 = 130
                // and we want about 60% to knock us out so
                cmidhi = 10.0;
                chi = -70.0;
                let tv = self.tone.v;
                hp_cutoff = tv * (cmidhi - chi) + chi + pitch - 60.0;
            } else {
                let tv = -self.tone.v;
                lp_cutoff = pitch - 40.0 * tv;
            }
        }
        let os = (OSC_OVERSAMPLING * Self::get_oversample_level(ctx)) as f64;
        // Inefficient - copy coefficients later
        self.lp.coeff_lp(
            BiquadFilter::calc_omega(st, (lp_cutoff as f64 / 12.0) - 2.0) * os,
            0.707,
        );
        self.hp.coeff_hp(
            BiquadFilter::calc_omega(st, (hp_cutoff as f64 / 12.0) - 2.0) * os,
            0.707,
        );
    }

    #[inline]
    fn read_delay(&self, sinctable: &[f32], t: usize, interp_mode: i32, v: f32, prev: f32) -> f32 {
        match interp_mode {
            INTERP_SINC => self.delay_line[t].read(sinctable, v),
            INTERP_LIN => self.delay_line[t].read_linear(v),
            INTERP_ZOH => self.delay_line[t].read_zoh(v),
            // (no case matches: the C++ leaves the previous value)
            _ => prev,
        }
    }

    fn process_block_internal<const OS: usize>(
        &mut self,
        ctx: &OscCtx,
        mode: i32,
        pitch: f32,
        drift: f32,
        stereo: bool,
        fm: Option<&[f32; BLOCK_SIZE_OS]>,
        fmdepth_v: f32,
    ) {
        let st = ctx.storage;
        let o = &ctx.osc;
        let sinctable: &[f32] = &st.sinc.sinctable;

        let mut lfodetune = drift * self.drift_lfo[0].next(st);
        let pitchadj = Self::pitch_adjustment_for_stiffness(ctx);
        let pitch_t = 148.0f32.min(pitch + lfodetune + pitchadj);
        let mut pitchmult_inv = (((FIRIPOL_N >> 1) + 1) as f64)
            .max(st.dsamplerate_os * (1.0 / 8.175798915) * st.note_to_pitch_inv(pitch_t) as f64);
        let d0 = limit_range(o.f(STR_EXCITER_LEVEL), 0.0, 1.0);

        if mode >= CONSTANT_NOISE {
            self.examp.new_value(d0 * d0 * d0 * d0);
        } else if d0 < 0.1 {
            // 5.6234 = powf(0.1, 0.25) * 10 to match it where powf(d0, 0.25) starts below
            self.examp.new_value((d0 as f64 * 5.6234) as f32);
        } else {
            self.examp.new_value(d0.powf(0.25));
        }

        let mut dp1 = MIDI_0_FREQ * st.note_to_pitch(pitch_t) as f64 * st.dsamplerate_os_inv;

        // (the C++ advances the second drift LFO but never uses the value for string 2)
        lfodetune = drift * self.drift_lfo[1].next(st);
        let _ = lfodetune;

        let mut dp2: f64;
        let mut pitchmult2_inv: f64;
        let p2off = o.p(STR_STR2_DETUNE).get_extended(o.f(STR_STR2_DETUNE));

        if o.p(STR_STR2_DETUNE).absolute {
            let pitch2_t = 148.0f32.min(pitch + pitchadj);
            let mut frequency = MIDI_0_FREQ * st.note_to_pitch(pitch2_t) as f64;
            let fac = if o.p(STR_STR2_DETUNE).extend_range {
                12 * 16
            } else {
                16
            };
            let detune = o.f(STR_STR2_DETUNE) * fac as f32;
            frequency = 10.0f64.max(frequency + detune as f64);
            pitchmult2_inv = 1.0f64.max(st.dsamplerate_os / frequency);
            dp2 = frequency * st.dsamplerate_os_inv;
        } else {
            let pitch2_t = 148.0f32.min(pitch + p2off + pitchadj);
            pitchmult2_inv = 1.0f64.max(
                st.dsamplerate_os * (1.0 / 8.175798915) * st.note_to_pitch_inv(pitch2_t) as f64,
            );
            dp2 = MIDI_0_FREQ * st.note_to_pitch(pitch2_t) as f64 * st.dsamplerate_os_inv;
        }

        dp1 /= OS as f64;
        dp2 /= OS as f64;

        pitchmult_inv = pitchmult_inv.min((COMB - 100) as f64);
        pitchmult2_inv = pitchmult2_inv.min((COMB - 100) as f64);

        self.tap[0].new_value(pitchmult_inv as f32);
        self.tap[1].new_value(pitchmult2_inv as f32);

        self.t2level
            .new_value((0.5 * limit_range(o.f(STR_STR_BALANCE), -1.0, 1.0) as f64 + 0.5) as f32);

        for s in 0..2 {
            let pi = if s == 0 {
                STR_STR1_DECAY
            } else {
                STR_STR2_DECAY
            };
            let mut fbp = limit_range(o.f(pi), 0.0, 1.0);
            if o.p(pi).extend_range {
                fbp = 2.0 * fbp - 1.0;
                let absfbp = fbp.abs();
                let sgn = if fbp < 0.0 { -1.0f32 } else { 1.0f32 };
                if absfbp < 0.2 {
                    // go from 0.85 to 0.95
                    self.feedback[s].new_value(sgn * (0.85 + (0.5 * absfbp)));
                } else {
                    // go from 0.95 to 1.0
                    self.feedback[s].new_value(sgn * (0.9375 + (0.0625 * absfbp)));
                }
            } else if fbp < 0.2 {
                self.feedback[s].new_value(0.85 + (0.5 * fbp));
            } else {
                self.feedback[s].new_value(0.9375 + (0.0625 * fbp));
            }
        }

        // fmdepthV basically goes 0 -> 16 so lets push it 0,1 for now
        let fv = fmdepth_v as f64 / 16.0;
        self.fmdepth.new_value(fv as f32);

        self.configure_lp_and_hp_from_tone(ctx, pitch);

        let mut val = [0.0f32; 2];
        let mut fb_no_out_val = [0.0f32; 2];
        let mut fbv = [0.0f32; 2];

        if mode == CONSTANT_PINK_NOISE {
            self.fill_dust_buffer(ctx);
        }

        let interp_mode = o.p(STR_EXCITER_LEVEL).deform_type & INTERP_ALL;

        let mut os_out = [0.0f32; BLOCK_SIZE_OS * MAX_OVERSAMPLE];

        let dps = [dp1 as f32, dp2 as f32];
        let two_pi = 2.0 * PI_F64;

        for i in 0..BLOCK_SIZE_OS * OS {
            for t in 0..2 {
                let mut v = self.tap[t].v;
                let dp = dps[t];
                if let Some(m) = fm {
                    // The C++ reads master_osc[i] for i up to 2 * BLOCK_SIZE_OS at 2x
                    // oversampling, past the end of the modulator's output block (into its right
                    // channel). We hold each modulator sample for OS positions instead.
                    let mv = m[i / OS];
                    v *= fastexp(limit_range(self.fmdepth.v * mv * 3.0, -6.0, 4.0));
                }
                v *= OS as f32;

                val[t] = self.read_delay(sinctable, t, interp_mode, v, val[t]);

                fb_no_out_val[t] = 0.0;

                let phs = if t == 0 { self.phase1 } else { self.phase2 };
                let mut nphs = phs;
                let advance = |p: &mut f32| {
                    *p += dp;
                    if *p > 1.0 {
                        *p -= 1.0;
                    }
                };

                // Add continuous excitation
                match mode {
                    CONSTANT_NOISE => {
                        let r = self.urd();
                        val[t] += self.examp.v * (r * 2.0 - 1.0);
                    }
                    CONSTANT_PINK_NOISE => {
                        let ds1 = self.examp.v * self.dust_buffer[t][i];
                        val[t] += ds1;
                    }
                    CONSTANT_RAMP => {
                        let rn = 0.707 * (phs * 2.0 - 1.0) as f64;
                        val[t] = (val[t] as f64 + self.examp.v as f64 * rn) as f32;
                        advance(&mut nphs);
                    }
                    CONSTANT_TRI => {
                        let tri = if phs < 0.5 {
                            phs * 4.0 - 1.0
                        } else {
                            (1.0 - phs) * 4.0 - 1.0
                        };
                        let rn = 0.707 * tri as f64;
                        val[t] = (val[t] as f64 + self.examp.v as f64 * rn) as f32;
                        advance(&mut nphs);
                    }
                    CONSTANT_SWEEP => {
                        let mut sv = 1.0f32;
                        if phs != 0.0 {
                            sv = (two_pi / phs as f64).sin() as f32;
                        }
                        val[t] = (val[t] as f64 + self.examp.v as f64 * 0.707 * sv as f64) as f32;
                        advance(&mut nphs);
                    }
                    CONSTANT_SINE => {
                        let sv = (two_pi * phs as f64).sin() as f32;
                        val[t] = (val[t] as f64 + self.examp.v as f64 * 0.707 * sv as f64) as f32;
                        advance(&mut nphs);
                    }
                    CONSTANT_SQUARE => {
                        let rn = 0.707 * if phs > 0.5 { 1.0 } else { -1.0 };
                        val[t] = (val[t] as f64 + self.examp.v as f64 * rn) as f32;
                        advance(&mut nphs);
                    }
                    CONSTANT_AUDIOIN => {
                        // in OS case on audio in do a simple ZOH for now. (The C++ audio_in is at
                        // the oversampled rate; ours is at the base rate, so hold each sample
                        // for 2 * OS positions.)
                        fb_no_out_val[t] =
                            self.examp.v * st.audio_in[t][i / (OSC_OVERSAMPLING * OS)];
                    }
                    CONSTANT_SCENE_A_IN => {
                        // only meaningful in scene B; scene A osc menu hides this entry
                        fb_no_out_val[t] = self.examp.v * st.audio_otherscene[t][i / OS];
                    }
                    _ => {
                        // We should do something else with amplitude here
                        val[t] *= self.examp.v;
                    }
                }
                if t == 0 {
                    self.phase1 = nphs;
                } else {
                    self.phase2 = nphs;
                }

                // precautionary hard clip
                fbv[t] = limit_range(val[t] + fb_no_out_val[t], -1.0, 1.0);
            }

            let (lpv0, lpv1) = self.lp.process_sample_stereo(fbv[0], fbv[1]);
            let (hpv0, hpv1) = self.hp.process_sample_stereo(fbv[0], fbv[1]);
            let lpv = [lpv0, lpv1];
            let hpv = [hpv0, hpv1];

            for t in 0..2 {
                let mut filtv = if self.tone.v > 0.0 { hpv[t] } else { lpv[t] };
                if filtv.abs() < 1e-16 {
                    filtv = 0.0;
                }
                self.delay_line[t].write(filtv * self.feedback[t].v);
            }

            let mut out = val[0] + self.t2level.v * (val[1] - val[0]);
            // softclip the output
            out = (out as f64 * (1.5 - 0.5 * (out * out) as f64)) as f32;

            self.tap[0].process();
            self.tap[1].process();
            self.t2level.process();
            self.feedback[0].process();
            self.feedback[1].process();
            self.tone.process();
            self.examp.process();
            self.fmdepth.process();

            if OS == 1 {
                self.output[i] = out;
                self.output_r[i] = out;
            } else {
                os_out[i] = out;
            }
        }

        if OS == 2 {
            let n = BLOCK_SIZE_OS * OS;
            self.halfband.process_block_d2(
                &os_out,
                &os_out,
                n,
                &mut self.output,
                &mut self.output_r,
            );
        }

        if self.char_filt.do_filter {
            if stereo {
                self.char_filt
                    .process_block_stereo(&mut self.output, &mut self.output_r);
            } else {
                self.char_filt.process_block(&mut self.output);
            }
        }
    }
}

impl Oscillator for StringOscillator {
    fn init(&mut self, ctx: &OscCtx, pitch: f32, is_display: bool, nzi: bool) {
        let st = ctx.storage;
        let o = &ctx.osc;

        // (the C++ clears only the first half of the dust buffer)
        self.dust_buffer[0].fill(0.0);

        self.gen = if is_display {
            MinStdRand::new(8675309)
        } else {
            MinStdRand::seed_i32(st.rand())
        };

        let os_level = Self::get_oversample_level(ctx);

        let pitch_t = 148.0f32.min(pitch);
        let mut pitchmult_inv = 1.0f64
            .max(st.dsamplerate_os * (1.0 / 8.175798915) * st.note_to_pitch_inv(pitch_t) as f64);
        let p2off = o.p(STR_STR2_DETUNE).get_extended(o.f(STR_STR2_DETUNE));
        let mut pitchmult2_inv: f64;

        if o.p(STR_STR2_DETUNE).absolute {
            let pitch2_t = 148.0f32.min(pitch);
            let mut frequency = MIDI_0_FREQ * st.note_to_pitch(pitch2_t) as f64;
            let fac = if o.p(STR_STR2_DETUNE).extend_range {
                12 * 16
            } else {
                16
            };
            let detune = o.f(STR_STR2_DETUNE) * fac as f32;
            frequency = 10.0f64.max(frequency + detune as f64);
            pitchmult2_inv = 1.0f64.max(st.dsamplerate_os / frequency);
        } else {
            let pitch2_t = 148.0f32.min(pitch + p2off);
            pitchmult2_inv = 1.0f64.max(
                st.dsamplerate_os * (1.0 / 8.175798915) * st.note_to_pitch_inv(pitch2_t) as f64,
            );
        }

        pitchmult_inv = pitchmult_inv.min((COMB - 100) as f64);
        pitchmult2_inv = pitchmult2_inv.min((COMB - 100) as f64);

        self.noise_lp.coeff_lp2b(
            BiquadFilter::calc_omega(st, 0.0) * OSC_OVERSAMPLING as f64,
            0.9,
        );
        for _ in 0..3 {
            self.fill_dust_buffer(ctx);
        }

        self.tap[0].start_value(pitchmult_inv as f32);
        self.tap[1].start_value(pitchmult2_inv as f32);
        self.t2level
            .start_value((0.5 * limit_range(o.f(STR_STR_BALANCE), -1.0, 1.0) as f64 + 0.5) as f32);

        // we need a big prefill to support the delay line for FM
        let prefill = (10.0 * pitchmult_inv.max(pitchmult2_inv) * os_level as f64).floor() as i32;

        for i in 0..2 {
            self.delay_line[i].clear();
            self.drift_lfo[i].init(nzi, st);
        }

        let mode = o.static_i(STR_EXCITER_MODE);

        if !self.keep_phase_on_init {
            self.phase1 = 0.0;
            self.phase2 = 0.0;
            if !o.retrigger() && !is_display {
                self.phase1 = self.urd();
                self.phase2 = self.urd();
            }
        }

        let r1 = 1.0 / (pitchmult_inv * os_level as f64);
        let r2 = 1.0 / (pitchmult2_inv * os_level as f64);
        let mut d0 = limit_range(o.f(STR_EXCITER_LEVEL), 0.0, 1.0);
        d0 *= d0 * d0 * d0;

        let mut dustrp = BLOCK_SIZE_OS;
        self.configure_lp_and_hp_from_tone(ctx, pitch);

        let two_pi = 2.0 * PI_F64;
        // phase += r (float += double) is evaluated in double and stored back as float
        let step = |p: &mut f32, r: f64, wrap: bool| {
            *p = (*p as f64 + r) as f32;
            if wrap && *p > 1.0 {
                *p -= 1.0;
            }
        };

        for _ in 0..prefill {
            let mut dlv = [0.0f32; 2];
            let (p1, p2) = (self.phase1, self.phase2);
            match mode {
                BURST_SINE | CONSTANT_SINE => {
                    if mode == BURST_SINE {
                        d0 = 1.0;
                    }
                    dlv[0] = (0.707 * d0 as f64 * (two_pi * p1 as f64).sin()) as f32;
                    dlv[1] = (0.707 * d0 as f64 * (two_pi * p2 as f64).sin()) as f32;
                    step(&mut self.phase1, r1, false);
                    step(&mut self.phase2, r2, false);
                }
                BURST_TRI | CONSTANT_TRI => {
                    if mode == BURST_TRI {
                        d0 = 1.0;
                    }
                    // phase is 0,1 so tri is
                    let t1 = if p1 < 0.5 {
                        p1 * 4.0 - 1.0
                    } else {
                        (1.0 - p1) * 4.0 - 1.0
                    };
                    let t2 = if p2 < 0.5 {
                        p2 * 4.0 - 1.0
                    } else {
                        (1.0 - p2) * 4.0 - 1.0
                    };
                    dlv[0] = (0.707 * d0 as f64 * t1 as f64) as f32;
                    dlv[1] = (0.707 * d0 as f64 * t2 as f64) as f32;
                    step(&mut self.phase1, r1, true);
                    step(&mut self.phase2, r2, true);
                }
                BURST_SQUARE | CONSTANT_SQUARE => {
                    if mode == BURST_SQUARE {
                        d0 = 1.0;
                    }
                    let s1 = if p1 > 0.5 { 1.0 } else { -1.0 };
                    let s2 = if p2 > 0.5 { 1.0 } else { -1.0 };
                    dlv[0] = (0.707 * d0 as f64 * s1) as f32;
                    dlv[1] = (0.707 * d0 as f64 * s2) as f32;
                    step(&mut self.phase1, r1, true);
                    step(&mut self.phase2, r2, true);
                }
                BURST_RAMP | CONSTANT_RAMP => {
                    if mode == BURST_RAMP {
                        d0 = 1.0;
                    }
                    dlv[0] = (0.707 * d0 as f64 * (p1 * 2.0 - 1.0) as f64) as f32;
                    dlv[1] = (0.707 * d0 as f64 * (p2 * 2.0 - 1.0) as f64) as f32;
                    step(&mut self.phase1, r1, true);
                    step(&mut self.phase2, r2, true);
                }
                BURST_SWEEP | CONSTANT_SWEEP => {
                    if mode == BURST_SWEEP {
                        d0 = 1.0;
                    }
                    dlv[0] = if p1 == 0.0 {
                        (0.707 * d0 as f64) as f32
                    } else {
                        (0.707 * d0 as f64 * (two_pi / p1 as f64).sin()) as f32
                    };
                    dlv[1] = if p2 == 0.0 {
                        (0.707 * d0 as f64) as f32
                    } else {
                        (0.707 * d0 as f64 * (two_pi / p2 as f64).sin()) as f32
                    };
                    step(&mut self.phase1, r1, true);
                    step(&mut self.phase2, r2, true);
                }
                CONSTANT_AUDIOIN | CONSTANT_SCENE_A_IN => {}
                BURST_PINK_NOISE | CONSTANT_PINK_NOISE => {
                    if mode == BURST_PINK_NOISE {
                        d0 = 1.0;
                    }
                    if dustrp >= BLOCK_SIZE_OS {
                        dustrp = 0;
                        self.fill_dust_buffer(ctx);
                    }
                    dlv[0] = d0 * self.dust_buffer[0][dustrp];
                    dlv[1] = d0 * self.dust_buffer[1][dustrp];
                    dustrp += 1;
                }
                _ => {
                    // burst_noise, constant_noise and anything else
                    if mode == BURST_NOISE {
                        d0 = 1.0;
                    }
                    let a = self.urd();
                    dlv[0] = d0 * (a * 2.0 - 1.0);
                    let b = self.urd();
                    dlv[1] = d0 * (b * 2.0 - 1.0);
                }
            }

            let (l0, l1) = self.lp.process_sample_stereo(dlv[0], dlv[1]);
            let (h0, h1) = self.hp.process_sample_stereo(dlv[0], dlv[1]);
            let lpt = [l0, l1];
            let hpt = [h0, h1];
            for t in 0..2 {
                let w = if self.tone.v < 0.0 { lpt[t] } else { hpt[t] };
                self.delay_line[t].write(w);
            }
        }

        self.char_filt.init(self.character, st);
    }

    fn retrigger(&mut self, ctx: &OscCtx, pitch: f32, nonzero_init_drift: bool, reset_phase: bool) {
        self.keep_phase_on_init = !reset_phase;
        self.init(ctx, pitch, false, nonzero_init_drift);
        self.keep_phase_on_init = false;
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
        let mode = ctx.osc.static_i(STR_EXCITER_MODE);
        if !(0..STRINGOSC_EXCITATIONS_COUNT).contains(&mode) {
            return;
        }
        let oss = ctx.osc.p(STR_EXCITER_LEVEL).deform_type & OS_ALL;
        if oss & OS_ONEX != 0 {
            self.process_block_internal::<1>(ctx, mode, pitch, drift, stereo, fm, fm_depth);
        } else {
            self.process_block_internal::<2>(ctx, mode, pitch, drift, stereo, fm, fm_depth);
        }
    }

    fn output(&self) -> &[f32; BLOCK_SIZE_OS] {
        &self.output
    }
    fn output_r(&self) -> &[f32; BLOCK_SIZE_OS] {
        &self.output_r
    }
}

impl OscillatorStatics for StringOscillator {
    fn init_ctrltypes(params: &mut [Parameter], scene: usize, _oscnum: usize) {
        let p = &mut params[sid::OSC_P0..sid::OSC_P0 + N_OSC_PARAMS];
        p[STR_EXCITER_MODE].set_type_with_label(Ct::stringosc_excitation_model, "Exciter");
        p[STR_EXCITER_LEVEL]
            .set_type_with_label(Ct::percent_with_string_deform_hook, "Exciter Level");
        p[STR_EXCITER_LEVEL].val_default.f = 1.0;
        p[STR_STR1_DECAY].set_type_with_label(
            Ct::percent_with_extend_to_bipolar_static_default,
            "String 1 Decay",
        );
        p[STR_STR1_DECAY].val_default.f = 0.95;
        p[STR_STR2_DECAY].set_type_with_label(
            Ct::percent_with_extend_to_bipolar_static_default,
            "String 2 Decay",
        );
        p[STR_STR2_DECAY].val_default.f = 0.95;
        p[STR_STR2_DETUNE].set_type_with_label(Ct::oscspread_bipolar, "String 2 Detune");
        p[STR_STR_BALANCE].set_type_with_label(Ct::percent_bipolar_stringbal, "String Balance");
        p[STR_STIFFNESS]
            .set_type_with_label(Ct::percent_bipolar_with_string_filter_hook, "Stiffness");

        // Scene A In is only valid in scene B; trim the menu range in scene A
        if scene != 1 {
            p[STR_EXCITER_MODE].val_max.i = CONSTANT_AUDIOIN;
        }
    }

    fn init_default_values(params: &mut [Parameter]) {
        let p = &mut params[sid::OSC_P0..sid::OSC_P0 + N_OSC_PARAMS];
        p[STR_EXCITER_MODE].val.i = 0;
        p[STR_EXCITER_LEVEL].val.f = 1.0;
        p[STR_EXCITER_LEVEL].deform_type = OS_ONEX | INTERP_SINC;
        p[STR_STR1_DECAY].val.f = 0.95;
        p[STR_STR1_DECAY].extend_range = false;
        p[STR_STR2_DECAY].val.f = 0.95;
        p[STR_STR2_DECAY].extend_range = false;
        p[STR_STR2_DETUNE].val.f = 0.1;
        p[STR_STR2_DETUNE].extend_range = false;
        p[STR_STR_BALANCE].val.f = 0.0;
        p[STR_STIFFNESS].val.f = 0.0;
        p[STR_STIFFNESS].deform_type = FILTER_FIXED;
    }

    fn handle_streaming_mismatches(
        params: &mut [Parameter],
        streaming_revision: i32,
        _current_revision: i32,
    ) {
        let p = &mut params[sid::OSC_P0..sid::OSC_P0 + N_OSC_PARAMS];
        if streaming_revision <= 18 {
            p[STR_EXCITER_LEVEL].deform_type = OS_ONEX | INTERP_SINC;
            p[STR_STIFFNESS].deform_type = FILTER_FIXED;
            p[STR_STR1_DECAY].extend_range = false;
            p[STR_STR2_DECAY].extend_range = false;
        }
    }
}

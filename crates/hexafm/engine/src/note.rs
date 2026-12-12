// SPDX-License-Identifier: GPL-3.0-or-later
//! One DX7 voice. Port of MSFA `dx7note.cc` (Copyright 2016-2017 Google Inc. / Pascal Gauthier,
//! Apache-2.0) and Dexed's controller model (`controllers.h`, `porta.cpp` by Jean Pierre Cimalando,
//! Apache-2.0).

use crate::core::{self, Buses, EngineKind, OpParams};
use crate::env::Env;
use crate::pitchenv::PitchEnv;
use crate::tables::{SrCtx, Tables};

const FEEDBACK_BITDEPTH: i32 = 8;

const COARSEMUL: [i32; 32] = [
    -16777216, 0, 16777216, 26591258, 33554432, 38955489, 43368474, 47099600, 50331648, 53182516, 55732705,
    58039632, 60145690, 62083076, 63876816, 65546747, 67108864, 68576247, 69959732, 71268397, 72509921,
    73690858, 74816848, 75892776, 76922906, 77910978, 78860292, 79773775, 80654032, 81503396, 82323963, 83117622,
];

const VELOCITY_DATA: [u8; 64] = [
    0, 70, 86, 97, 106, 114, 121, 126, 132, 138, 142, 148, 152, 156, 160, 163, 166, 170, 173, 174, 178, 181, 184,
    186, 189, 190, 194, 196, 198, 200, 202, 205, 206, 209, 211, 214, 216, 218, 220, 222, 224, 225, 227, 229, 230,
    232, 233, 235, 237, 238, 240, 241, 242, 243, 244, 246, 246, 248, 249, 250, 251, 252, 253, 254,
];

const EXP_SCALE_DATA: [u8; 33] = [
    0, 1, 2, 3, 4, 5, 6, 7, 8, 9, 11, 14, 16, 19, 23, 27, 33, 39, 47, 56, 66, 80, 94, 110, 126, 142, 158, 174, 190,
    206, 222, 238, 250,
];

const PITCHMODSENSTAB: [u8; 8] = [0, 10, 20, 33, 55, 92, 153, 255];
const AMPMODSENSTAB: [u32; 4] = [0, 4342338, 7171437, 16777216];

/// (1 << 24) * (log2(440) - 69/12)
pub const LOGFREQ_BASE: i32 = 50857777;
const SEMI_STEP: i32 = (1 << 24) / 12;

#[inline]
fn midinote_to_logfreq(note: i32) -> i32 {
    LOGFREQ_BASE + SEMI_STEP * note
}

fn logfreq_round2semi(freq: i32) -> i32 {
    let rem = (freq - LOGFREQ_BASE) % SEMI_STEP;
    freq - rem
}

fn osc_freq(midinote: i32, mode: i32, coarse: i32, fine: i32, detune: i32) -> i32 {
    if mode == 0 {
        let mut logfreq = midinote_to_logfreq(midinote);
        // "could use more precision, closer enough for now. those numbers comes from my DX7" (Dexed)
        let detune_ratio = 0.0209 * libm::exp(-0.396 * ((logfreq as f32) / (1 << 24) as f32) as f64) / 7.0;
        logfreq = (logfreq as f64 + detune_ratio * logfreq as f64 * (detune - 7) as f64) as i32;
        logfreq += COARSEMUL[(coarse & 31) as usize];
        if fine != 0 {
            logfreq += libm::floor(24204406.323123 * libm::log(1.0 + 0.01 * fine as f64) + 0.5) as i32;
        }
        logfreq
    } else {
        let mut logfreq = (4458616 * ((coarse & 3) * 100 + fine)) >> 3;
        logfreq += if detune > 7 { 13457 * (detune - 7) } else { 0 };
        logfreq
    }
}

fn scale_velocity(velocity: i32, sensitivity: i32) -> i32 {
    let v = velocity.clamp(0, 127);
    let vel_value = VELOCITY_DATA[(v >> 1) as usize] as i32 - 239;
    ((sensitivity * vel_value + 7) >> 3) << 4
}

fn scale_rate(midinote: i32, sensitivity: i32) -> i32 {
    let x = (midinote / 3 - 7).clamp(0, 31);
    (sensitivity * x) >> 3
}

fn scale_curve(group: i32, depth: i32, curve: i32) -> i32 {
    let mut scale = if curve == 0 || curve == 3 {
        (group * depth * 329) >> 12
    } else {
        let raw = EXP_SCALE_DATA[group.clamp(0, 32) as usize] as i32;
        (raw * depth * 329) >> 15
    };
    if curve < 2 {
        scale = -scale;
    }
    scale
}

fn scale_level(midinote: i32, break_pt: i32, left_depth: i32, right_depth: i32, left_curve: i32, right_curve: i32) -> i32 {
    let offset = midinote - break_pt - 17;
    if offset >= 0 {
        scale_curve((offset + 1) / 3, right_depth, right_curve)
    } else {
        scale_curve(-(offset - 1) / 3, left_depth, left_curve)
    }
}

/// Modulation routing of one controller source (wheel, foot, breath, aftertouch).
#[derive(Clone, Copy, Debug, Default)]
pub struct FmMod {
    pub range: i32,
    pub pitch: bool,
    pub amp: bool,
    pub eg: bool,
}

/// Dexed `Controllers`.
#[derive(Clone, Copy, Debug)]
pub struct Controllers {
    /// Pitch bend in Q24/octave, already scaled by the bend range.
    pub bend: i32,
    pub amp_mod: i32,
    pub pitch_mod: i32,
    pub eg_mod: i32,
    pub aftertouch_cc: i32,
    pub breath_cc: i32,
    pub foot_cc: i32,
    pub modwheel_cc: i32,
    pub portamento_enable: bool,
    pub portamento_cc: i32,
    pub portamento_gliss: bool,
    pub master_tune: i32,
    pub wheel: FmMod,
    pub foot: FmMod,
    pub breath: FmMod,
    pub at: FmMod,
}

impl Default for Controllers {
    fn default() -> Self {
        let mut c = Controllers {
            bend: 0,
            amp_mod: 0,
            pitch_mod: 0,
            eg_mod: 127,
            aftertouch_cc: 0,
            breath_cc: 0,
            foot_cc: 0,
            modwheel_cc: 0,
            portamento_enable: false,
            portamento_cc: 0,
            portamento_gliss: false,
            master_tune: 0,
            wheel: FmMod { range: 50, pitch: true, amp: false, eg: false },
            foot: FmMod::default(),
            breath: FmMod::default(),
            at: FmMod { range: 50, pitch: false, amp: true, eg: false },
        };
        c.refresh();
        c
    }
}

impl Controllers {
    fn apply(&mut self, cc: i32, m: FmMod) {
        let range = (0.01f64 * m.range as f64) as f32;
        let total = (cc as f32 * range) as i32;
        if m.amp {
            self.amp_mod = self.amp_mod.max(total);
        }
        if m.pitch {
            self.pitch_mod = self.pitch_mod.max(total);
        }
        if m.eg {
            self.eg_mod = self.eg_mod.max(total);
        }
    }

    pub fn refresh(&mut self) {
        self.amp_mod = 0;
        self.pitch_mod = 0;
        self.eg_mod = 0;
        let (w, b, f, a) = (self.wheel, self.breath, self.foot, self.at);
        self.apply(self.modwheel_cc, w);
        self.apply(self.breath_cc, b);
        self.apply(self.foot_cc, f);
        self.apply(self.aftertouch_cc, a);
        if !(w.eg || f.eg || b.eg || a.eg) {
            self.eg_mod = 127;
        }
    }
}

/// Snapshot used by the UI (envelope stages and operator amplitudes).
#[derive(Clone, Copy, Debug, Default)]
pub struct VoiceStatus {
    pub amp: [u32; 6],
    pub amp_step: [i8; 6],
    pub pitch_step: i8,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct Dx7Note {
    initialised: bool,
    env: [Env; 6],
    params: [OpParams; 6],
    pitchenv: PitchEnv,
    basepitch: [i32; 6],
    fb_buf: [i32; 2],
    fb_shift: i32,
    ampmodsens: [u32; 6],
    op_mode: [i32; 6],
    op_switch: u8,
    ampmoddepth: i32,
    algorithm: usize,
    pitchmoddepth: i32,
    pitchmodsens: i32,
    porta_curpitch: [i32; 6],
}

impl Dx7Note {
    fn op_setup(patch: &[u8; 156], op: usize, midinote: i32, velocity: i32) -> ([i32; 4], [i32; 4], i32, i32) {
        let off = op * 21;
        let p = |i: usize| patch[off + i] as i32;
        let rates = [p(0), p(1), p(2), p(3)];
        let levels = [p(4), p(5), p(6), p(7)];
        let mut outlevel = Env::scaleoutlevel(p(16));
        outlevel += scale_level(midinote, p(8), p(9), p(10), p(11), p(12));
        outlevel = outlevel.min(127);
        outlevel <<= 5;
        outlevel += scale_velocity(velocity, p(15));
        outlevel = outlevel.max(0);
        let rate_scaling = scale_rate(midinote, p(13));
        (rates, levels, outlevel, rate_scaling)
    }

    fn globals(&mut self, patch: &[u8; 156]) {
        self.algorithm = (patch[134] & 31) as usize;
        let feedback = (patch[135] & 7) as i32;
        self.fb_shift = if feedback != 0 { FEEDBACK_BITDEPTH - feedback } else { 16 };
        self.pitchmoddepth = (patch[139].min(99) as i32 * 165) >> 6;
        self.pitchmodsens = PITCHMODSENSTAB[(patch[143] & 7) as usize] as i32;
        self.ampmoddepth = (patch[140].min(99) as i32 * 165) >> 6;
        self.op_switch = patch[155];
    }

    pub fn init(&mut self, patch: &[u8; 156], midinote: i32, velocity: i32, ctx: &SrCtx) {
        self.initialised = true;
        for op in 0..6 {
            let (r, l, ol, rs) = Self::op_setup(patch, op, midinote, velocity);
            self.env[op].init(&r, &l, ol, rs, ctx.env_sr_mult);
            let off = op * 21;
            let mode = patch[off + 17] as i32;
            let freq = osc_freq(midinote, mode, patch[off + 18] as i32, patch[off + 19] as i32, patch[off + 20] as i32);
            self.op_mode[op] = mode;
            self.basepitch[op] = freq;
            self.porta_curpitch[op] = freq;
            self.ampmodsens[op] = AMPMODSENSTAB[(patch[off + 14] & 3) as usize];
        }
        let r = [patch[126] as i32, patch[127] as i32, patch[128] as i32, patch[129] as i32];
        let l = [patch[130] as i32, patch[131] as i32, patch[132] as i32, patch[133] as i32];
        self.pitchenv.set(&r, &l, ctx.pitchenv_unit);
        self.globals(patch);
    }

    /// Live patch edit while the note sounds (Dexed `Dx7Note::update`).
    pub fn update(&mut self, patch: &[u8; 156], midinote: i32, velocity: i32) {
        for op in 0..6 {
            let off = op * 21;
            let mode = patch[off + 17] as i32;
            self.basepitch[op] = osc_freq(midinote, mode, patch[off + 18] as i32, patch[off + 19] as i32, patch[off + 20] as i32);
            self.ampmodsens[op] = AMPMODSENSTAB[(patch[off + 14] & 3) as usize];
            self.op_mode[op] = mode;
            let (r, l, ol, rs) = Self::op_setup(patch, op, midinote, velocity);
            self.env[op].update(&r, &l, ol, rs);
        }
        self.globals(patch);
    }

    pub fn init_portamento(&mut self, src: &Dx7Note) {
        self.porta_curpitch = src.porta_curpitch;
    }

    #[allow(clippy::too_many_arguments)]
    pub fn compute(&mut self, kind: EngineKind, t: &Tables, ctx: &SrCtx, b: &mut Buses, lfo_val: i32, lfo_delay: i32, c: &Controllers) {
        // ==== PITCH ====
        let pmd: u32 = (self.pitchmoddepth as u32).wrapping_mul(lfo_delay as u32);
        let senslfo: i32 = self.pitchmodsens.wrapping_mul(lfo_val - (1 << 23));
        let pmod_1 = (((pmd as i64) * (senslfo as i64)) >> 39) as i32;
        let pmod_1 = pmod_1.wrapping_abs();
        let pmod_2 = (((c.pitch_mod as i64) * (senslfo as i64)) >> 14) as i32;
        let pmod_2 = pmod_2.wrapping_abs();
        let mut pitch_mod = pmod_1.max(pmod_2);
        pitch_mod = self.pitchenv.getsample() + pitch_mod * if senslfo < 0 { -1 } else { 1 };
        let pitch_base = c.bend + c.master_tune;
        pitch_mod += pitch_base;

        // ==== AMP MOD ====
        let lfo_val = (1 << 24) - lfo_val;
        let mut amod_1 = (((self.ampmoddepth as i64) * (lfo_delay as i64)) >> 8) as u32;
        amod_1 = (((amod_1 as i64) * (lfo_val as i64)) >> 24) as u32;
        let amod_2 = (((c.amp_mod as i64) * (lfo_val as i64)) >> 7) as u32;
        let mut amd_mod = amod_1.max(amod_2);
        let amod_3 = ((c.eg_mod + 1) << 17) as u32;
        amd_mod = ((1u32 << 24).wrapping_sub(amod_3)).max(amd_mod);

        let porta_rate = if c.portamento_enable {
            let i = c.portamento_cc.clamp(0, 127) as usize;
            if c.portamento_gliss { ctx.porta_gliss[i] } else { ctx.porta_rates[i] }
        } else {
            ctx.porta_rates[0]
        };

        // ==== OP RENDER ====
        for op in 0..6 {
            if self.op_switch & (1 << op) == 0 {
                self.env[op].getsample();
                self.params[op].level_in = 0;
                continue;
            }
            let mut basepitch = self.basepitch[op];
            if self.op_mode[op] != 0 {
                self.params[op].freq = ctx.freq(basepitch + pitch_base);
            } else {
                if self.porta_curpitch[op] != self.basepitch[op] {
                    basepitch = self.porta_curpitch[op];
                    if c.portamento_gliss {
                        basepitch = logfreq_round2semi(basepitch);
                    }
                    let cur = self.porta_curpitch[op];
                    let dst = self.basepitch[op];
                    let up = cur < dst;
                    let mut np = cur + if up { porta_rate } else { -porta_rate };
                    if (up && np > dst) || (!up && np < dst) {
                        np = dst;
                    }
                    self.porta_curpitch[op] = np;
                }
                self.params[op].freq = ctx.freq(basepitch + pitch_mod);
            }
            let mut level = self.env[op].getsample();
            if self.ampmodsens[op] != 0 {
                let sensamp = (((amd_mod as u64) * (self.ampmodsens[op] as u64)) >> 24) as u32;
                let pt = libm::exp((sensamp as f32 / 262144.0) as f64 * 0.07 + 12.2) as u32;
                let ldiff = (((level as u32 as u64) * ((pt as u64) << 4)) >> 28) as u32;
                level = (level as u32).wrapping_sub(ldiff) as i32;
            }
            self.params[op].level_in = level;
        }
        core::render(kind, t, b, &mut self.params, self.algorithm, &mut self.fb_buf, self.fb_shift);
    }

    pub fn keyup(&mut self) {
        for e in self.env.iter_mut() {
            e.keydown(false);
        }
        self.pitchenv.keydown(false);
    }

    pub fn is_playing(&self) -> bool {
        if !self.initialised {
            return false;
        }
        (0..6).any(|i| core::is_carrier(self.algorithm, i) && self.env[i].is_active())
    }

    pub fn transfer_state(&mut self, src: &Dx7Note) {
        for i in 0..6 {
            self.env[i].transfer(&src.env[i]);
            self.params[i].gain_out = src.params[i].gain_out;
            self.params[i].phase = src.params[i].phase;
        }
    }

    pub fn transfer_signal(&mut self, src: &Dx7Note) {
        for i in 0..6 {
            self.params[i].gain_out = src.params[i].gain_out;
            self.params[i].phase = src.params[i].phase;
        }
    }

    pub fn transfer_phase(&mut self, src: &Dx7Note) {
        for i in 0..6 {
            self.params[i].phase = src.params[i].phase;
        }
    }

    pub fn osc_sync(&mut self) {
        for p in self.params.iter_mut() {
            p.gain_out = 0;
            p.phase = 0;
        }
    }

    pub fn status(&self, t: &Tables) -> VoiceStatus {
        let mut s = VoiceStatus::default();
        for i in 0..6 {
            s.amp[i] = t.exp2(self.params[i].level_in - (14 << 24)) as u32;
            s.amp_step[i] = self.env[i].stage() as i8;
        }
        s.pitch_step = self.pitchenv.stage() as i8;
        s
    }
}

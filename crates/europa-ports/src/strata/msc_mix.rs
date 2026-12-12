// SPDX-License-Identifier: GPL-3.0-or-later
//! Strata Four: port of mscHack `Mix_4_0_4` (Copyright (c) 2017 Mark Schack, MIT licence,
//! https://github.com/mschack/VCV-Rack-Plugins): four stereo channels with 3-band SVF EQ,
//! pan, four aux sends (pre/post fader) and four stereo aux returns, mute/solo with
//! click-free fades and a soft start.
//!
//! Upstream keeps mute, solo and pre-fader as panel buttons outside the parameter list and
//! starts processing only once its panel exists. Here the panel always exists, and those
//! buttons are extra toggle parameters after upstream's 61, so saved patches still map.

use crate::rack::{ModuleIo, ModuleSpec, Origin, ParamSpec, ProcessArgs, RackModule};

const NCH: usize = 8;
const NIN: usize = 4;
const NAUX: usize = 4;

const P_LEVEL_OUT: usize = 0;
const P_CHLVL: usize = 1;
const P_CHPAN: usize = P_CHLVL + NCH;
const P_CHEQHI: usize = P_CHPAN + NCH;
const P_CHEQMD: usize = P_CHEQHI + NCH;
const P_CHEQLO: usize = P_CHEQMD + NCH;
const P_CHAUX: usize = P_CHEQLO + NCH;
const P_AUXLVL: usize = P_CHAUX + (NCH - 4) * NAUX;
const N_UPSTREAM: usize = P_AUXLVL + NAUX; // 61
const P_MUTE: usize = N_UPSTREAM;
const P_SOLO: usize = P_MUTE + NCH;
const P_PREFADER: usize = P_SOLO + NIN;
const N_PARAMS: usize = P_PREFADER + NIN;

const IN_LEFT: usize = 0;
const IN_RIGHT: usize = IN_LEFT + NCH;
const IN_LEVELCV: usize = IN_RIGHT + NCH;
const IN_PANCV: usize = IN_LEVELCV + NIN;

const OUT_AUXL: usize = 2;
const OUT_AUXR: usize = OUT_AUXL + NAUX;

const FADE_MULT: f32 = 0.0005;
const STARTUP_FADE_INC: f32 = 0.00001;
const START_DELAY_COUNT: i32 = 40000;
const MULTI: f32 = 0.333_333_33;

const IDLE: u8 = 0;
const INC: u8 = 1;
const DEC: u8 = 2;

const PARAMS: [ParamSpec; N_PARAMS] = {
    let mut a = [ParamSpec::knob("", 0.0, 1.0, 0.0); N_PARAMS];
    a[P_LEVEL_OUT] = ParamSpec::knob("Main level", 0.0, 1.0, 0.5);
    let names = ["Ch1", "Ch2", "Ch3", "Ch4", "Return 1", "Return 2", "Return 3", "Return 4"];
    let _ = names;
    let mut i = 0;
    while i < NCH {
        a[P_CHLVL + i] = ParamSpec::knob("Level", 0.0, 1.0, 0.0);
        a[P_CHPAN + i] = ParamSpec::knob("Pan", -1.0, 1.0, 0.0);
        a[P_CHEQHI + i] = ParamSpec::knob("EQ high", 0.0, 1.0, 0.5);
        a[P_CHEQMD + i] = ParamSpec::knob("EQ mid", 0.0, 1.0, 0.5);
        a[P_CHEQLO + i] = ParamSpec::knob("EQ low", 0.0, 1.0, 0.5);
        a[P_MUTE + i] = ParamSpec::switch("Mute", 0.0, 1.0, 0.0, &["Off", "On"]);
        i += 1;
    }
    let mut k = 0;
    while k < NIN * NAUX {
        a[P_CHAUX + k] = ParamSpec::knob("Aux send", 0.0, 1.0, 0.0);
        k += 1;
    }
    let mut x = 0;
    while x < NAUX {
        a[P_AUXLVL + x] = ParamSpec::knob("Aux send level", 0.0, 1.0, 0.0);
        x += 1;
    }
    let mut s = 0;
    while s < NIN {
        a[P_SOLO + s] = ParamSpec::switch("Solo", 0.0, 1.0, 0.0, &["Off", "On"]);
        a[P_PREFADER + s] = ParamSpec::switch("Aux sends pre-fader", 0.0, 1.0, 0.0, &["Post", "Pre"]);
        s += 1;
    }
    a
};

pub static SPEC: ModuleSpec = ModuleSpec {
    id: "europa.strata.four",
    name: "Strata Four",
    family: "Strata",
    description: "Four stereo channels with 3-band EQ, pan, mute/solo, four aux sends and four stereo returns",
    tags: &["mixer", "stereo", "equalizer"],
    hp: 25,
    params: &PARAMS,
    inputs: &[
        "Ch1 left", "Ch2 left", "Ch3 left", "Ch4 left", "Return 1 left", "Return 2 left", "Return 3 left", "Return 4 left",
        "Ch1 right", "Ch2 right", "Ch3 right", "Ch4 right", "Return 1 right", "Return 2 right", "Return 3 right", "Return 4 right",
        "Ch1 level CV", "Ch2 level CV", "Ch3 level CV", "Ch4 level CV",
        "Ch1 pan CV", "Ch2 pan CV", "Ch3 pan CV", "Ch4 pan CV",
    ],
    outputs: &[
        "Main left", "Main right",
        "Aux 1 left", "Aux 2 left", "Aux 3 left", "Aux 4 left",
        "Aux 1 right", "Aux 2 right", "Aux 3 right", "Aux 4 right",
    ],
    lights: 0,
    origin: Origin { plugin: "mscHack", model: "Mix_4_0_4", license: "MIT", copyright: "Copyright (c) 2017 Mark Schack" },
};

/// Widget-computed EQ resonator frequency (`m_Freq`), with upstream's float/double mix.
fn eq_freq() -> f32 {
    let fx = (3.141592 * ((0.025f32 as f64) * 0.026315789473684210526315789473684) * 2.0 * 3.141592) as f32;
    let fx2 = fx * fx;
    let fx3 = fx2 * fx;
    let fx5 = fx3 * fx2;
    let fx7 = fx5 * fx2;
    (2.0 * (fx as f64 - (fx3 as f64 * 0.16666666666666666666666666666667) + (fx5 as f64 * 0.0083333333333333333333333333333333)
        - (fx7 as f64 * 0.0001984126984126984126984126984127))) as f32
}

pub struct MscMix {
    startup_fade: f32,
    start_count: i32,
    mute: [bool; NCH],
    mute_fade: [f32; NCH],
    fade_state: [u8; NCH],
    solo: [bool; NCH],
    pre_fader: [bool; NIN],
    lp1: [[f32; 2]; NCH],
    bp1: [[f32; 2]; NCH],
    freq: f32,
    group_pre_mute: bool,
    gain_x2: bool,
    aux_ignore_solo: bool,
}

impl Default for MscMix {
    fn default() -> Self {
        let mut m = MscMix {
            startup_fade: 0.0,
            start_count: START_DELAY_COUNT,
            mute: [false; NCH],
            mute_fade: [0.0; NCH],
            fade_state: [IDLE; NCH],
            solo: [false; NCH],
            pre_fader: [false; NIN],
            lp1: [[0.0; 2]; NCH],
            bp1: [[0.0; 2]; NCH],
            freq: eq_freq(),
            group_pre_mute: true,
            gain_x2: false,
            aux_ignore_solo: false,
        };
        m.reset_state();
        m
    }
}

impl MscMix {
    /// Upstream `onReset` (run by the panel once it exists).
    fn reset_state(&mut self) {
        self.startup_fade = 0.0;
        self.start_count = START_DELAY_COUNT;
        for ch in 0..NCH {
            self.fade_state[ch] = IDLE;
            self.mute[ch] = false;
            self.solo[ch] = false;
            self.mute_fade[ch] = 1.0;
        }
    }

    fn mute_solo(&mut self, index: usize, is_mute: bool, on: bool) {
        if is_mute {
            self.mute[index] = on;
            if self.solo[index] {
                self.solo[index] = false;
            }
            self.fade_state[index] = if self.mute[index] { DEC } else { INC };
        } else {
            self.solo[index] = on;
            if self.mute[index] {
                self.mute[index] = false;
            }
        }
        let soloing = (0..NCH - NAUX).any(|i| self.solo[i]);
        if soloing {
            for i in 0..NCH {
                if i >= NCH - NAUX {
                    self.fade_state[i] = if self.aux_ignore_solo && !self.mute[i] { INC } else { DEC };
                } else {
                    self.fade_state[i] = if !self.solo[i] { DEC } else { INC };
                }
            }
        } else {
            for i in 0..NCH {
                self.fade_state[i] = if !self.mute[i] { INC } else { DEC };
            }
        }
    }

    fn eq(&mut self, ch: usize, l: &mut f32, r: &mut f32, hp_in: f32, mp_in: f32, lp_in: f32) {
        let rez = 1.0f32;
        let f = self.freq;
        let mut input = [*l, *r];
        let mut out = [0.0f32; 2];
        for i in 0..2 {
            let lp1 = &mut self.lp1[ch][i];
            let bp1 = &mut self.bp1[ch][i];
            input[i] = (input[i] as f64 + 0.000000001) as f32;
            *lp1 = *lp1 + f * *bp1;
            let mut hp1 = input[i] - *lp1 - rez * *bp1;
            *bp1 = f * hp1 + *bp1;
            let mut lowpass = *lp1;
            let mut highpass = hp1;
            let mut bandpass = *bp1;
            *lp1 = *lp1 + f * *bp1;
            hp1 = input[i] - *lp1 - rez * *bp1;
            *bp1 = f * hp1 + *bp1;
            lowpass = lowpass + *lp1;
            highpass = highpass + hp1;
            bandpass = bandpass + *bp1;
            input[i] = (input[i] as f64 - 0.000000001) as f32;
            *lp1 = *lp1 + f * *bp1;
            hp1 = input[i] - *lp1 - rez * *bp1;
            *bp1 = f * hp1 + *bp1;
            lowpass = (lowpass + *lp1) * MULTI;
            highpass = (highpass + hp1) * MULTI;
            bandpass = (bandpass + *bp1) * MULTI;
            out[i] = (highpass * hp_in) + (lowpass * lp_in) + (bandpass * mp_in);
        }
        *l = out[0];
        *r = out[1];
    }

    fn sync_buttons(&mut self, io: &mut ModuleIo) {
        for ch in 0..NCH {
            io.params[P_MUTE + ch] = if self.mute[ch] { 1.0 } else { 0.0 };
        }
        for ch in 0..NIN {
            io.params[P_SOLO + ch] = if self.solo[ch] { 1.0 } else { 0.0 };
            io.params[P_PREFADER + ch] = if self.pre_fader[ch] { 1.0 } else { 0.0 };
        }
    }
}

impl RackModule for MscMix {
    fn spec(&self) -> &'static ModuleSpec {
        &SPEC
    }

    fn on_reset(&mut self, io: &mut ModuleIo) {
        self.reset_state();
        self.sync_buttons(io);
    }

    fn process(&mut self, io: &mut ModuleIo, _args: &ProcessArgs) {
        // Panel buttons (toggle params) -> upstream button callbacks.
        for ch in 0..NCH {
            let on = io.params[P_MUTE + ch] > 0.5;
            if on != self.mute[ch] {
                self.mute_solo(ch, true, on);
                self.sync_buttons(io);
            }
        }
        for ch in 0..NIN {
            let on = io.params[P_SOLO + ch] > 0.5;
            if on != self.solo[ch] {
                self.mute_solo(ch, false, on);
                self.sync_buttons(io);
            }
            self.pre_fader[ch] = io.params[P_PREFADER + ch] > 0.5;
        }

        if self.start_count != 0 {
            self.start_count -= 1;
            if self.start_count != 0 {
                return;
            }
        }
        if self.startup_fade < 1.0 {
            self.startup_fade += STARTUP_FADE_INC;
        } else {
            self.startup_fade = 1.0;
        }
        let levelmult = if self.gain_x2 { 1.5f32 } else { 1.0 };
        let p = |k: usize| io.params[k];
        let (mut mix_l, mut mix_r) = (0.0f32, 0.0f32);
        let mut aux_l = [0.0f32; NAUX];
        let mut aux_r = [0.0f32; NAUX];
        for ch in 0..NCH {
            let is_aux = ch >= NIN;
            let active = io.inputs[IN_LEFT + ch].is_connected() || io.inputs[IN_RIGHT + ch].is_connected();
            if !active {
                continue;
            }
            let flevel = if !is_aux {
                ((p(P_CHLVL + ch) * levelmult) * (io.inputs[IN_LEVELCV + ch].normal_voltage(10.0, 0) / 10.0)).clamp(0.0, levelmult)
            } else {
                p(P_CHLVL + ch) * levelmult
            };
            let (mut in_l, mut in_r) = (0.0f32, 0.0f32);
            let mono = !io.inputs[IN_RIGHT + ch].is_connected();
            if !mono {
                in_r = io.inputs[IN_RIGHT + ch].voltage_sum();
            }
            if io.inputs[IN_LEFT + ch].is_connected() {
                in_l = io.inputs[IN_LEFT + ch].voltage_sum();
                if mono {
                    in_r = in_l;
                }
            }
            if self.fade_state[ch] == DEC {
                self.mute_fade[ch] -= FADE_MULT;
                if self.mute_fade[ch] <= 0.0 {
                    self.mute_fade[ch] = 0.0;
                    self.fade_state[ch] = IDLE;
                }
            } else if self.fade_state[ch] == INC {
                self.mute_fade[ch] += FADE_MULT;
                if self.mute_fade[ch] >= 1.0 {
                    self.mute_fade[ch] = 1.0;
                    self.fade_state[ch] = IDLE;
                }
            }
            self.eq(ch, &mut in_l, &mut in_r, p(P_CHEQHI + ch), p(P_CHEQMD + ch), p(P_CHEQLO + ch));
            in_l *= 2.0;
            in_r *= 2.0;
            let pan = if !is_aux {
                (p(P_CHPAN + ch) + (io.inputs[IN_PANCV + ch].normal_voltage(0.0, 0) / 5.0)).clamp(-1.0, 1.0)
            } else {
                p(P_CHPAN + ch)
            };
            if pan <= 0.0 {
                in_r = (in_r as f64 * (1.0 + pan as f64)) as f32;
            } else {
                in_l = (in_l as f64 * (1.0 - pan as f64)) as f32;
            }
            if !is_aux && self.pre_fader[ch] {
                for a in 0..NAUX {
                    aux_l[a] += in_l * p(P_CHAUX + ch * 4 + a);
                    aux_r[a] += in_r * p(P_CHAUX + ch * 4 + a);
                }
            }
            in_l *= flevel;
            in_r *= flevel;
            if !self.group_pre_mute {
                in_l *= self.mute_fade[ch];
                in_r *= self.mute_fade[ch];
            }
            if self.group_pre_mute {
                in_l *= self.mute_fade[ch];
                in_r *= self.mute_fade[ch];
            }
            if !is_aux && !self.pre_fader[ch] {
                for a in 0..NAUX {
                    aux_l[a] += in_l * p(P_CHAUX + ch * 4 + a);
                    aux_r[a] += in_r * p(P_CHAUX + ch * 4 + a);
                }
            }
            mix_l += in_l;
            mix_r += in_r;
        }
        mix_l = mix_l * p(P_LEVEL_OUT);
        mix_r = mix_r * p(P_LEVEL_OUT);
        for a in 0..NAUX {
            io.outputs[OUT_AUXL + a].set_voltage(aux_l[a] * p(P_AUXLVL + a) * self.startup_fade, 0);
            io.outputs[OUT_AUXR + a].set_voltage(aux_r[a] * p(P_AUXLVL + a) * self.startup_fade, 0);
        }
        io.outputs[0].set_voltage(mix_l * self.startup_fade, 0);
        io.outputs[1].set_voltage(mix_r * self.startup_fade, 0);
    }

    #[cfg(feature = "std")]
    fn data_to_json(&self) -> Option<serde_json::Value> {
        Some(serde_json::json!({
            "m_bMuteStates": self.mute,
            "m_bSoloStates": self.solo,
            "m_bGroupPreMute": [self.group_pre_mute],
            "m_bGainLevelx2": [self.gain_x2],
            "m_bPreFader": self.pre_fader,
            "m_bAuxIgnoreSolo": [self.aux_ignore_solo],
        }))
    }

    #[cfg(feature = "std")]
    fn data_from_json(&mut self, io: &mut ModuleIo, j: &serde_json::Value) {
        fn bools(j: &serde_json::Value, k: &str, out: &mut [bool]) {
            if let Some(a) = j.get(k).and_then(|v| v.as_array()) {
                for (o, v) in out.iter_mut().zip(a.iter()) {
                    *o = v.as_bool().unwrap_or(false);
                }
            }
        }
        bools(j, "m_bMuteStates", &mut self.mute);
        bools(j, "m_bSoloStates", &mut self.solo);
        let mut one = [self.group_pre_mute];
        bools(j, "m_bGroupPreMute", &mut one);
        self.group_pre_mute = one[0];
        one = [self.gain_x2];
        bools(j, "m_bGainLevelx2", &mut one);
        self.gain_x2 = one[0];
        bools(j, "m_bPreFader", &mut self.pre_fader);
        one = [self.aux_ignore_solo];
        bools(j, "m_bAuxIgnoreSolo", &mut one);
        self.aux_ignore_solo = one[0];
        for ch in 0..NCH {
            if self.mute[ch] {
                self.mute_solo(ch, true, true);
            } else if self.solo[ch] {
                self.mute_solo(ch, false, true);
            }
        }
        self.sync_buttons(io);
    }
}

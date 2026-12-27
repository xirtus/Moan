// SPDX-License-Identifier: GPL-3.0-only
//! Canonical parameter definitions for FableSynth WT-1.
//! Rust port of `Params.h` / `Params.cpp`.

use std::sync::OnceLock;
use symp_model::ParamSpec;

pub const TABLE_NAMES: &[&str] = &["PRIME", "BLOOM", "PULSE", "VOX", "CHIME", "GLITCH"];
pub const MAX_USER_TABLES: usize = 16;

pub const FILTER_TYPES: &[&str] = &["LP 12", "LP 24", "BP 12", "HP 12", "NOTCH", "COMB", "VOWEL"];
pub const FILTER_ROUTES: &[&str] = &["SERIAL", "PARALLEL", "SPLIT"];
pub const LFO_SHAPES: &[&str] = &["SINE", "TRI", "SAW", "SQR", "S&H", "CUSTOM"];
pub const LFO_CUSTOM: i32 = 5;
pub const LFO_MAX_POINTS: usize = 16;
pub const LFO_HOLD: f32 = 2.0;
pub const LFO_DIVS: &[&str] = &[
    "1/1", "1/2", "1/4", "1/4.", "1/4T", "1/8", "1/8.", "1/8T", "1/16", "1/16T", "1/32",
];

#[inline]
pub fn lfo_div_factor(i: i32) -> f64 {
    const F: [f64; 11] = [
        0.25,
        0.5,
        1.0,
        2.0 / 3.0,
        1.5,
        2.0,
        4.0 / 3.0,
        3.0,
        4.0,
        6.0,
        8.0,
    ];
    let idx = i.clamp(0, (F.len() - 1) as i32) as usize;
    F[idx]
}

pub const SUB_SHAPES: &[&str] = &["SINE", "SQR"];
pub const WARP_MODES: &[&str] = &[
    "OFF", "SYNC", "SYNC WIN", "BEND", "ASYM", "PWM", "MIRROR", "QUANTIZE", "FM", "AM", "RM",
];

pub const WARP_OFF: i32 = 0;
pub const WARP_SYNC: i32 = 1;
pub const WARP_SYNCWIN: i32 = 2;
pub const WARP_BEND: i32 = 3;
pub const WARP_ASYM: i32 = 4;
pub const WARP_PWM: i32 = 5;
pub const WARP_MIRROR: i32 = 6;
pub const WARP_QUANT: i32 = 7;
pub const WARP_FM: i32 = 8;
pub const WARP_AM: i32 = 9;
pub const WARP_RM: i32 = 10;

#[inline]
pub const fn warp_neutral(mode: i32) -> f32 {
    if mode == WARP_BEND || mode == WARP_ASYM {
        0.5
    } else {
        0.0
    }
}

pub const REVERB_TYPES: &[&str] = &["ROOM", "PLATE"];
pub const NOISE_TYPES: &[&str] = &["WHITE", "PINK"];
pub const MOD_SOURCES: &[&str] = &[
    "—",
    "LFO 1",
    "LFO 2",
    "MOD ENV",
    "VELO",
    "NOTE",
    "LFO 3",
    "LFO 4",
    "MOD ENV 2",
    "MACRO 1",
    "MACRO 2",
    "MACRO 3",
    "MACRO 4",
    "MOD WHL",
    "AFTERTCH",
    "RANDOM",
];
pub const NUM_MOD_SOURCES: usize = 16;
pub const MACRO_COUNT: usize = 4;
pub const ENV_MODELS: &[&str] = &["CLASSIC", "CURVE"];
pub const KEY_CHANNELS: usize = 5;
pub const KICK_CHANNEL: usize = 4;
pub const SC_SOURCES: &[&str] = &["OFF", "KICK", "TRACK 1", "TRACK 2", "TRACK 3", "TRACK 4"];

#[inline]
pub const fn sc_key_channel(sc: i32) -> i32 {
    if sc == 1 {
        KICK_CHANNEL as i32
    } else if sc >= 2 && sc <= 5 {
        sc - 2
    } else {
        -1
    }
}

pub const MOD_POLARITY: &[&str] = &["SRC", "UNI", "BI"];

#[inline]
pub const fn source_bipolar(src: i32) -> bool {
    src == 1 || src == 2 || src == 5 || src == 6 || src == 7
}

#[inline]
pub const fn route_bipolar(src: i32, pol: i32) -> bool {
    if pol == 1 {
        false
    } else if pol == 2 {
        true
    } else {
        source_bipolar(src)
    }
}

#[inline]
pub const fn polarize(x: f64, src: i32, pol: i32) -> f64 {
    let bi = route_bipolar(src, pol);
    if bi == source_bipolar(src) {
        x
    } else if bi {
        x * 2.0 - 1.0
    } else {
        (x + 1.0) * 0.5
    }
}

#[inline]
pub const fn aux_scale(x: f64, aux: i32) -> f64 {
    if aux != 0 {
        if source_bipolar(aux) {
            (x + 1.0) * 0.5
        } else {
            x
        }
    } else {
        1.0
    }
}

#[inline]
pub fn route_curve(x: f64, c: f64, bipolar: bool) -> f64 {
    if c.abs() < 1e-3 {
        return x;
    }
    let k = c.clamp(-1.0, 1.0) * 6.0;
    let f = if bipolar { x.abs() } else { x.max(0.0) }.min(1.0);
    let y = (k * f).exp_m1() / k.exp_m1();
    if bipolar && x < 0.0 {
        -y
    } else {
        y
    }
}

pub const MOD_DESTS: &[&str] = &[
    "—",
    "A POS",
    "B POS",
    "F1 CUT",
    "PITCH",
    "AMP",
    "PAN",
    "A LVL",
    "B LVL",
    "F2 CUT",
    "F2 RES",
    "A DETUNE",
    "A SPREAD",
    "A PAN",
    "B DETUNE",
    "B SPREAD",
    "B PAN",
    "F1 RES",
    "F1 DRIVE",
    "F1 ENV",
    "F1 KEY",
    "F2 DRIVE",
    "F2 ENV",
    "F2 KEY",
    "SUB LVL",
    "NOISE LVL",
    "A BLEND",
    "B BLEND",
    "A WARP",
    "B WARP",
    "LFO1 RATE",
    "LFO2 RATE",
    "LFO3 RATE",
    "LFO4 RATE",
    "AMP ATK",
    "AMP DEC",
    "AMP REL",
    "MENV ATK",
    "MENV DEC",
    "MENV REL",
    "MENV2 ATK",
    "MENV2 DEC",
    "MENV2 REL",
    "DRIVE AMT",
    "DRIVE MIX",
    "CHORUS MIX",
    "DELAY FDBK",
    "DELAY MIX",
    "REVERB MIX",
    "MOD 1 AMT",
    "MOD 2 AMT",
    "MOD 3 AMT",
    "MOD 4 AMT",
    "MOD 5 AMT",
    "MOD 6 AMT",
    "MOD 7 AMT",
    "MOD 8 AMT",
    "MOD 9 AMT",
    "MOD 10 AMT",
    "MOD 11 AMT",
    "MOD 12 AMT",
    "MOD 13 AMT",
    "MOD 14 AMT",
    "MOD 15 AMT",
    "MOD 16 AMT",
];

pub const NUM_MOD_DESTS: usize = 65;
pub const DST_ROUTE_AMT: i32 = 49;

#[inline]
pub const fn dst_route_slot(dst: i32) -> i32 {
    if dst >= DST_ROUTE_AMT && dst < DST_ROUTE_AMT + 16 {
        dst - DST_ROUTE_AMT + 1
    } else {
        0
    }
}

// Field offsets
pub const OSC_ON: usize = 0;
pub const OSC_TABLE: usize = 1;
pub const OSC_POS: usize = 2;
pub const OSC_OCT: usize = 3;
pub const OSC_SEMI: usize = 4;
pub const OSC_FINE: usize = 5;
pub const OSC_UNISON: usize = 6;
pub const OSC_DETUNE: usize = 7;
pub const OSC_SPREAD: usize = 8;
pub const OSC_LEVEL: usize = 9;
pub const OSC_PAN: usize = 10;
pub const OSC_BLEND: usize = 11;
pub const OSC_NFIELDS: usize = 12;

pub const FLT_ON: usize = 0;
pub const FLT_TYPE: usize = 1;
pub const FLT_CUTOFF: usize = 2;
pub const FLT_RES: usize = 3;
pub const FLT_DRIVE: usize = 4;
pub const FLT_ENV: usize = 5;
pub const FLT_KEY: usize = 6;
pub const FLT_NFIELDS: usize = 7;

pub const MAT_SRC: usize = 0;
pub const MAT_DST: usize = 1;
pub const MAT_AMT: usize = 2;
pub const MAT_NFIELDS: usize = 3;

pub const MOD_MATRIX_SIZE: usize = 16;

pub const LFO_SHAPE: usize = 0;
pub const LFO_RATE: usize = 1;
pub const LFO_SYNC: usize = 2;
pub const LFO_SYNCRATE: usize = 3;
pub const LFO_RISE: usize = 4;
pub const LFO_PHASE: usize = 5;
pub const LFO_RETRIG: usize = 6;
pub const LFO_NFIELDS: usize = 7;

pub const LFOX_ONESHOT: usize = 0;
pub const LFOX_COUNT: usize = 1;
pub const LFOX_POINTS: usize = 2;
pub const LFOX_NFIELDS: usize = LFOX_POINTS + 3 * LFO_MAX_POINTS;

pub const ENVX_MODEL: usize = 0;
pub const ENVX_HOLD: usize = 1;
pub const ENVX_AC: usize = 2;
pub const ENVX_DC: usize = 3;
pub const ENVX_RC: usize = 4;
pub const ENVX_NFIELDS: usize = 5;

// Flat parameter indices (exact match to C++ Pid enum)
pub const OSCA_BASE: usize = 0;
pub const OSCB_BASE: usize = OSCA_BASE + OSC_NFIELDS; // 12
pub const SUB_ON: usize = OSCB_BASE + OSC_NFIELDS; // 24
pub const SUB_SHAPE: usize = SUB_ON + 1;
pub const SUB_OCT: usize = SUB_ON + 2;
pub const SUB_LEVEL: usize = SUB_ON + 3;
pub const NOISE_ON: usize = SUB_ON + 4; // 28
pub const NOISE_TYPE: usize = NOISE_ON + 1;
pub const NOISE_LEVEL: usize = NOISE_ON + 2;
pub const FILTER1_BASE: usize = NOISE_ON + 3; // 31
pub const FILTER_ROUTE: usize = FILTER1_BASE + FLT_NFIELDS; // 38
pub const FILTER2_BASE: usize = FILTER_ROUTE + 1; // 39
pub const ENV1_BASE: usize = FILTER2_BASE + FLT_NFIELDS; // 46
pub const ENV2_BASE: usize = ENV1_BASE + 4; // 50
pub const LFO1_BASE: usize = ENV2_BASE + 4; // 54
pub const LFO2_BASE: usize = LFO1_BASE + LFO_NFIELDS; // 61
pub const MAT1_BASE: usize = LFO2_BASE + LFO_NFIELDS; // 68
pub const FXDRIVE_ON: usize = MAT1_BASE + MOD_MATRIX_SIZE * MAT_NFIELDS; // 116
pub const FXDRIVE_AMT: usize = FXDRIVE_ON + 1;
pub const FXDRIVE_MIX: usize = FXDRIVE_ON + 2;
pub const FXCHORUS_ON: usize = FXDRIVE_ON + 3;
pub const FXCHORUS_RATE: usize = FXCHORUS_ON + 1;
pub const FXCHORUS_DEPTH: usize = FXCHORUS_ON + 2;
pub const FXCHORUS_MIX: usize = FXCHORUS_ON + 3;
pub const FXDELAY_ON: usize = FXCHORUS_ON + 4;
pub const FXDELAY_TIME: usize = FXDELAY_ON + 1;
pub const FXDELAY_FB: usize = FXDELAY_ON + 2;
pub const FXDELAY_MIX: usize = FXDELAY_ON + 3;
pub const FXREVERB_ON: usize = FXDELAY_ON + 4;
pub const FXREVERB_SIZE: usize = FXREVERB_ON + 1;
pub const FXREVERB_MIX: usize = FXREVERB_ON + 2;
pub const FXCOMP_ON: usize = FXREVERB_ON + 3;
pub const FXCOMP_THR: usize = FXCOMP_ON + 1;
pub const FXCOMP_GAIN: usize = FXCOMP_ON + 2;
pub const FXEQ_ON: usize = FXCOMP_ON + 3;
pub const FXEQ_LOW: usize = FXEQ_ON + 1;
pub const FXEQ_MID: usize = FXEQ_ON + 2;
pub const FXEQ_MFREQ: usize = FXEQ_ON + 3;
pub const FXEQ_HIGH: usize = FXEQ_ON + 4;
pub const MASTER_VOLUME: usize = FXEQ_ON + 5;
pub const MASTER_GLIDE: usize = MASTER_VOLUME + 1;
pub const SEQ_BPM: usize = MASTER_GLIDE + 1;
pub const SEQ_SWING: usize = SEQ_BPM + 1;
pub const SEQ_GATE: usize = SEQ_BPM + 2;
pub const SEQ_ROOT: usize = SEQ_BPM + 3;
pub const FXOTT_ON: usize = SEQ_ROOT + 1;
pub const FXOTT_DEPTH: usize = FXOTT_ON + 1;
pub const FXOTT_TIME: usize = FXOTT_ON + 2;
pub const FXOTT_UP: usize = FXOTT_ON + 3;
pub const FXOTT_DOWN: usize = FXOTT_ON + 4;
pub const FXEQLFREQ: usize = FXOTT_ON + 5;
pub const FXEQM2FREQ: usize = FXEQLFREQ + 1;
pub const FXEQHFREQ: usize = FXEQLFREQ + 2;
pub const FXEQMID2: usize = FXEQLFREQ + 3;
pub const FXEQLQ: usize = FXEQLFREQ + 4;
pub const FXEQLTYPE: usize = FXEQLFREQ + 5;
pub const FXEQLON: usize = FXEQLFREQ + 6;
pub const FXEQMQ: usize = FXEQLFREQ + 7;
pub const FXEQMTYPE: usize = FXEQLFREQ + 8;
pub const FXEQMON: usize = FXEQLFREQ + 9;
pub const FXEQM2Q: usize = FXEQLFREQ + 10;
pub const FXEQM2TYPE: usize = FXEQLFREQ + 11;
pub const FXEQM2ON: usize = FXEQLFREQ + 12;
pub const FXEQHQ: usize = FXEQLFREQ + 13;
pub const FXEQHTYPE: usize = FXEQLFREQ + 14;
pub const FXEQHON: usize = FXEQLFREQ + 15;
pub const FXDELAY_TONE: usize = FXEQHON + 1;
pub const FXDELAY_SAT: usize = FXDELAY_TONE + 1;
pub const FXDELAY_WOW: usize = FXDELAY_TONE + 2;
pub const FXDELAY_FLUTTER: usize = FXDELAY_TONE + 3;
pub const FXDELAY_WIDTH: usize = FXDELAY_TONE + 4;
pub const FXDELAY_MODE: usize = FXDELAY_TONE + 5;
pub const FXDELAY_SYNC: usize = FXDELAY_TONE + 6;
pub const FXDELAY_DIV: usize = FXDELAY_TONE + 7;
pub const FXCOMP_ATT: usize = FXDELAY_DIV + 1;
pub const FXCOMP_REL: usize = FXCOMP_ATT + 1;
pub const FXCOMP_RATIO: usize = FXCOMP_ATT + 2;
pub const FXDRIVE_TONE: usize = FXCOMP_ATT + 3;
pub const FXDRIVE_TYPE: usize = FXCOMP_ATT + 4;
pub const FXCRUSH_ON: usize = FXDRIVE_TYPE + 1;
pub const FXCRUSH_BITS: usize = FXCRUSH_ON + 1;
pub const FXCRUSH_RATE: usize = FXCRUSH_ON + 2;
pub const FXCRUSH_CHAOS: usize = FXCRUSH_ON + 3;
pub const FXCRUSH_MIX: usize = FXCRUSH_ON + 4;
pub const FXRESO_ON: usize = FXCRUSH_MIX + 1;
pub const FXRESO_NOTE: usize = FXRESO_ON + 1;
pub const FXRESO_CHORD: usize = FXRESO_ON + 2;
pub const FXRESO_DECAY: usize = FXRESO_ON + 3;
pub const FXRESO_MIX: usize = FXRESO_ON + 4;
pub const FXSHIFT_ON: usize = FXRESO_MIX + 1;
pub const FXSHIFT_HZ: usize = FXSHIFT_ON + 1;
pub const FXSHIFT_FB: usize = FXSHIFT_ON + 2;
pub const FXSHIFT_SPREAD: usize = FXSHIFT_ON + 3;
pub const FXSHIFT_MIX: usize = FXSHIFT_ON + 4;
pub const FXSPRAY_ON: usize = FXSHIFT_MIX + 1;
pub const FXSPRAY_PITCH: usize = FXSPRAY_ON + 1;
pub const FXSPRAY_DENSITY: usize = FXSPRAY_ON + 2;
pub const FXSPRAY_SCATTER: usize = FXSPRAY_ON + 3;
pub const FXSPRAY_MIX: usize = FXSPRAY_ON + 4;
pub const FXGLITCH_ON: usize = FXSPRAY_MIX + 1;
pub const FXGLITCH_DIV: usize = FXGLITCH_ON + 1;
pub const FXGLITCH_CHANCE: usize = FXGLITCH_ON + 2;
pub const FXGLITCH_DRIFT: usize = FXGLITCH_ON + 3;
pub const FXGLITCH_MIX: usize = FXGLITCH_ON + 4;
pub const MATPOL1: usize = FXGLITCH_MIX + 1;
pub const LFO3_BASE: usize = MATPOL1 + MOD_MATRIX_SIZE;
pub const LFO4_BASE: usize = LFO3_BASE + LFO_NFIELDS;
pub const ENV3_BASE: usize = LFO4_BASE + LFO_NFIELDS;
pub const MACRO1: usize = ENV3_BASE + 4;
pub const MACRO2: usize = MACRO1 + 1;
pub const MACRO3: usize = MACRO1 + 2;
pub const MACRO4: usize = MACRO1 + 3;
pub const PERF_MODWHEEL: usize = MACRO4 + 1;
pub const PERF_AFTERTOUCH: usize = PERF_MODWHEEL + 1;
pub const MATAUX1: usize = PERF_AFTERTOUCH + 1;
pub const ENVX1_BASE: usize = MATAUX1 + MOD_MATRIX_SIZE;
pub const MASTER_MONO: usize = ENVX1_BASE + 3 * ENVX_NFIELDS;
pub const MASTER_LEGATO: usize = MASTER_MONO + 1;
pub const FXCOMP_SC: usize = MASTER_LEGATO + 1;
pub const FXCOMP_SCHP: usize = FXCOMP_SC + 1;
pub const OSCA_WARP: usize = FXCOMP_SCHP + 1;
pub const OSCA_WARPAMT: usize = OSCA_WARP + 1;
pub const OSCB_WARP: usize = OSCA_WARPAMT + 1;
pub const OSCB_WARPAMT: usize = OSCB_WARP + 1;
pub const FXREVERB_TYPE: usize = OSCB_WARPAMT + 1;
pub const FXREVERB_DAMP: usize = FXREVERB_TYPE + 1;
pub const MATCRV1: usize = FXREVERB_DAMP + 1;
pub const LFOX1_BASE: usize = MATCRV1 + MOD_MATRIX_SIZE;
pub const NUM_PARAMS: usize = LFOX1_BASE + 4 * LFOX_NFIELDS;

#[inline]
pub const fn osc_base(i: usize) -> usize {
    if i == 0 {
        OSCA_BASE
    } else {
        OSCB_BASE
    }
}

#[inline]
pub const fn warp_base(i: usize) -> usize {
    if i == 0 {
        OSCA_WARP
    } else {
        OSCB_WARP
    }
}

#[inline]
pub const fn flt_base(i: usize) -> usize {
    if i == 0 {
        FILTER1_BASE
    } else {
        FILTER2_BASE
    }
}

#[inline]
pub const fn mat_base(s: usize) -> usize {
    MAT1_BASE + (s - 1) * MAT_NFIELDS
}

#[inline]
pub const fn lfox_base(n: usize) -> usize {
    LFOX1_BASE + (n - 1) * LFOX_NFIELDS
}

#[inline]
pub const fn envx_base(n: usize) -> usize {
    ENVX1_BASE + (n - 1) * ENVX_NFIELDS
}

pub const DST_NONE: i32 = -1;
pub const DST_PITCH: i32 = -2;
pub const DST_AMP: i32 = -3;
pub const DST_PAN: i32 = -4;

pub const fn dst_target(dst: i32) -> i32 {
    match dst {
        0 => DST_NONE,
        1 => (OSCA_BASE + OSC_POS) as i32,
        2 => (OSCB_BASE + OSC_POS) as i32,
        3 => (FILTER1_BASE + FLT_CUTOFF) as i32,
        4 => DST_PITCH,
        5 => DST_AMP,
        6 => DST_PAN,
        7 => (OSCA_BASE + OSC_LEVEL) as i32,
        8 => (OSCB_BASE + OSC_LEVEL) as i32,
        9 => (FILTER2_BASE + FLT_CUTOFF) as i32,
        10 => (FILTER2_BASE + FLT_RES) as i32,
        11 => (OSCA_BASE + OSC_DETUNE) as i32,
        12 => (OSCA_BASE + OSC_SPREAD) as i32,
        13 => (OSCA_BASE + OSC_PAN) as i32,
        14 => (OSCB_BASE + OSC_DETUNE) as i32,
        15 => (OSCB_BASE + OSC_SPREAD) as i32,
        16 => (OSCB_BASE + OSC_PAN) as i32,
        17 => (FILTER1_BASE + FLT_RES) as i32,
        18 => (FILTER1_BASE + FLT_DRIVE) as i32,
        19 => (FILTER1_BASE + FLT_ENV) as i32,
        20 => (FILTER1_BASE + FLT_KEY) as i32,
        21 => (FILTER2_BASE + FLT_DRIVE) as i32,
        22 => (FILTER2_BASE + FLT_ENV) as i32,
        23 => (FILTER2_BASE + FLT_KEY) as i32,
        24 => SUB_LEVEL as i32,
        25 => NOISE_LEVEL as i32,
        26 => (OSCA_BASE + OSC_BLEND) as i32,
        27 => (OSCB_BASE + OSC_BLEND) as i32,
        28 => OSCA_WARPAMT as i32,
        29 => OSCB_WARPAMT as i32,
        30 => (LFO1_BASE + LFO_RATE) as i32,
        31 => (LFO2_BASE + LFO_RATE) as i32,
        32 => (LFO3_BASE + LFO_RATE) as i32,
        33 => (LFO4_BASE + LFO_RATE) as i32,
        34 => ENV1_BASE as i32,
        35 => (ENV1_BASE + 1) as i32,
        36 => (ENV1_BASE + 3) as i32,
        37 => ENV2_BASE as i32,
        38 => (ENV2_BASE + 1) as i32,
        39 => (ENV2_BASE + 3) as i32,
        40 => ENV3_BASE as i32,
        41 => (ENV3_BASE + 1) as i32,
        42 => (ENV3_BASE + 3) as i32,
        43 => FXDRIVE_AMT as i32,
        44 => FXDRIVE_MIX as i32,
        45 => FXCHORUS_MIX as i32,
        46 => FXDELAY_FB as i32,
        47 => FXDELAY_MIX as i32,
        48 => FXREVERB_MIX as i32,
        _ => {
            let slot = dst_route_slot(dst);
            if slot != 0 {
                (mat_base(slot as usize) + MAT_AMT) as i32
            } else {
                DST_NONE
            }
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Curve {
    Lin,
    Log,
    Int,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    Float,
    Bool,
    Enum,
}

#[derive(Clone, Debug)]
pub struct ParamInfo {
    pub id: usize,
    pub pid: String,
    pub group: &'static str,
    pub label: &'static str,
    pub min: f32,
    pub max: f32,
    pub def: f32,
    pub curve: Curve,
    pub kind: Kind,
    pub unit: &'static str,
    pub hidden: bool,
}

fn push_p(
    v: &mut Vec<ParamInfo>,
    id: usize,
    pid: impl Into<String>,
    group: &'static str,
    label: &'static str,
    min: f32,
    max: f32,
    def: f32,
    curve: Curve,
    kind: Kind,
    unit: &'static str,
    hidden: bool,
) {
    v.push(ParamInfo {
        id,
        pid: pid.into(),
        group,
        label,
        min,
        max,
        def,
        curve,
        kind,
        unit,
        hidden,
    });
}

fn add_osc(v: &mut Vec<ParamInfo>, pre: &str, group: &'static str, base: usize, def_on: f32, def_table: f32) {
    let max_tbl = (TABLE_NAMES.len() + MAX_USER_TABLES - 1) as f32;
    push_p(v, base + OSC_ON, format!("{pre}.on"), group, "ON", 0.0, 1.0, def_on, Curve::Int, Kind::Bool, "", false);
    push_p(v, base + OSC_TABLE, format!("{pre}.table"), group, "TABLE", 0.0, max_tbl, def_table, Curve::Int, Kind::Enum, "", false);
    push_p(v, base + OSC_POS, format!("{pre}.pos"), group, "POS", 0.0, 1.0, 0.0, Curve::Lin, Kind::Float, "", false);
    push_p(v, base + OSC_OCT, format!("{pre}.oct"), group, "OCT", -3.0, 3.0, 0.0, Curve::Int, Kind::Float, "oct", false);
    push_p(v, base + OSC_SEMI, format!("{pre}.semi"), group, "SEMI", -12.0, 12.0, 0.0, Curve::Int, Kind::Float, "st", false);
    push_p(v, base + OSC_FINE, format!("{pre}.fine"), group, "FINE", -100.0, 100.0, 0.0, Curve::Int, Kind::Float, "ct", false);
    push_p(v, base + OSC_UNISON, format!("{pre}.unison"), group, "UNI", 1.0, 16.0, 1.0, Curve::Int, Kind::Float, "", false);
    push_p(v, base + OSC_DETUNE, format!("{pre}.detune"), group, "DETUNE", 0.0, 1.0, 0.2, Curve::Lin, Kind::Float, "", false);
    push_p(v, base + OSC_SPREAD, format!("{pre}.spread"), group, "SPREAD", 0.0, 1.0, 0.6, Curve::Lin, Kind::Float, "", false);
    push_p(v, base + OSC_BLEND, format!("{pre}.blend"), group, "BLEND", 0.0, 1.0, 1.0, Curve::Lin, Kind::Float, "", false);
    push_p(v, base + OSC_LEVEL, format!("{pre}.level"), group, "LEVEL", 0.0, 1.0, 0.75, Curve::Lin, Kind::Float, "", false);
    push_p(v, base + OSC_PAN, format!("{pre}.pan"), group, "PAN", -1.0, 1.0, 0.0, Curve::Lin, Kind::Float, "", false);
}

fn add_filter(v: &mut Vec<ParamInfo>, pre: &str, group: &'static str, base: usize, def_on: f32, def_type: f32, def_cut: f32) {
    let max_ft = (FILTER_TYPES.len() - 1) as f32;
    push_p(v, base + FLT_ON, format!("{pre}.on"), group, "ON", 0.0, 1.0, def_on, Curve::Int, Kind::Bool, "", false);
    push_p(v, base + FLT_TYPE, format!("{pre}.type"), group, "TYPE", 0.0, max_ft, def_type, Curve::Int, Kind::Enum, "", false);
    push_p(v, base + FLT_CUTOFF, format!("{pre}.cutoff"), group, "CUTOFF", 20.0, 20000.0, def_cut, Curve::Log, Kind::Float, "Hz", false);
    push_p(v, base + FLT_RES, format!("{pre}.res"), group, "RES", 0.0, 1.0, 0.18, Curve::Lin, Kind::Float, "", false);
    push_p(v, base + FLT_DRIVE, format!("{pre}.drive"), group, "DRIVE", 0.0, 1.0, 0.0, Curve::Lin, Kind::Float, "", false);
    push_p(v, base + FLT_ENV, format!("{pre}.env"), group, "ENV", -1.0, 1.0, 0.0, Curve::Lin, Kind::Float, "", false);
    push_p(v, base + FLT_KEY, format!("{pre}.key"), group, "KEY", 0.0, 1.0, 0.0, Curve::Lin, Kind::Float, "", false);
}

fn add_lfo(v: &mut Vec<ParamInfo>, pre: &str, group: &'static str, base: usize, def_rate: f32) {
    push_p(v, base + LFO_SHAPE, format!("{pre}.shape"), group, "SHAPE", 0.0, (LFO_SHAPES.len() - 1) as f32, 0.0, Curve::Int, Kind::Enum, "", false);
    push_p(v, base + LFO_RATE, format!("{pre}.rate"), group, "RATE", 0.02, 30.0, def_rate, Curve::Log, Kind::Float, "Hz", false);
    push_p(v, base + LFO_SYNC, format!("{pre}.sync"), group, "SYNC", 0.0, 1.0, 0.0, Curve::Int, Kind::Bool, "", false);
    push_p(v, base + LFO_SYNCRATE, format!("{pre}.syncrate"), group, "DIV", 0.0, (LFO_DIVS.len() - 1) as f32, 2.0, Curve::Int, Kind::Enum, "", false);
    push_p(v, base + LFO_RISE, format!("{pre}.rise"), group, "RISE", 0.0, 5.0, 0.0, Curve::Lin, Kind::Float, "s", false);
    push_p(v, base + LFO_PHASE, format!("{pre}.phase"), group, "PHASE", 0.0, 1.0, 0.0, Curve::Lin, Kind::Float, "", false);
    push_p(v, base + LFO_RETRIG, format!("{pre}.retrig"), group, "RETRIG", 0.0, 1.0, 1.0, Curve::Int, Kind::Bool, "", false);
}

fn build_param_infos() -> Vec<ParamInfo> {
    let mut v = Vec::with_capacity(NUM_PARAMS);
    add_osc(&mut v, "oscA", "OSC A", OSCA_BASE, 1.0, 0.0);
    add_osc(&mut v, "oscB", "OSC B", OSCB_BASE, 0.0, 1.0);

    push_p(&mut v, SUB_ON, "sub.on", "SUB", "ON", 0.0, 1.0, 0.0, Curve::Int, Kind::Bool, "", false);
    push_p(&mut v, SUB_SHAPE, "sub.shape", "SUB", "SHAPE", 0.0, 1.0, 0.0, Curve::Int, Kind::Enum, "", false);
    push_p(&mut v, SUB_OCT, "sub.oct", "SUB", "OCT", -2.0, -1.0, -1.0, Curve::Int, Kind::Float, "oct", false);
    push_p(&mut v, SUB_LEVEL, "sub.level", "SUB", "LEVEL", 0.0, 1.0, 0.5, Curve::Lin, Kind::Float, "", false);

    push_p(&mut v, NOISE_ON, "noise.on", "NOISE", "ON", 0.0, 1.0, 0.0, Curve::Int, Kind::Bool, "", false);
    push_p(&mut v, NOISE_TYPE, "noise.type", "NOISE", "TYPE", 0.0, 1.0, 0.0, Curve::Int, Kind::Enum, "", false);
    push_p(&mut v, NOISE_LEVEL, "noise.level", "NOISE", "LEVEL", 0.0, 1.0, 0.25, Curve::Lin, Kind::Float, "", false);

    add_filter(&mut v, "filter", "FILTER 1", FILTER1_BASE, 1.0, 1.0, 9000.0);
    push_p(&mut v, FILTER_ROUTE, "filter.route", "FILTER 1", "ROUTE", 0.0, 2.0, 0.0, Curve::Int, Kind::Enum, "", false);
    add_filter(&mut v, "filter2", "FILTER 2", FILTER2_BASE, 0.0, 0.0, 2000.0);

    push_p(&mut v, ENV1_BASE, "env1.a", "ENV 1", "ATK", 0.001, 8.0, 0.004, Curve::Log, Kind::Float, "s", false);
    push_p(&mut v, ENV1_BASE + 1, "env1.d", "ENV 1", "DEC", 0.005, 10.0, 0.25, Curve::Log, Kind::Float, "s", false);
    push_p(&mut v, ENV1_BASE + 2, "env1.s", "ENV 1", "SUS", 0.0, 1.0, 0.8, Curve::Lin, Kind::Float, "", false);
    push_p(&mut v, ENV1_BASE + 3, "env1.r", "ENV 1", "REL", 0.005, 12.0, 0.3, Curve::Log, Kind::Float, "s", false);

    push_p(&mut v, ENV2_BASE, "env2.a", "ENV 2", "ATK", 0.001, 8.0, 0.01, Curve::Log, Kind::Float, "s", false);
    push_p(&mut v, ENV2_BASE + 1, "env2.d", "ENV 2", "DEC", 0.005, 10.0, 0.35, Curve::Log, Kind::Float, "s", false);
    push_p(&mut v, ENV2_BASE + 2, "env2.s", "ENV 2", "SUS", 0.0, 1.0, 0.0, Curve::Lin, Kind::Float, "", false);
    push_p(&mut v, ENV2_BASE + 3, "env2.r", "ENV 2", "REL", 0.005, 12.0, 0.3, Curve::Log, Kind::Float, "s", false);

    add_lfo(&mut v, "lfo1", "LFO 1", LFO1_BASE, 2.0);
    add_lfo(&mut v, "lfo2", "LFO 2", LFO2_BASE, 5.0);

    for n in 1..=MOD_MATRIX_SIZE {
        let base = mat_base(n);
        push_p(&mut v, base + MAT_SRC, format!("mat{n}.src"), "MOD MATRIX", "SRC", 0.0, (MOD_SOURCES.len() - 1) as f32, 0.0, Curve::Int, Kind::Enum, "", false);
        push_p(&mut v, base + MAT_DST, format!("mat{n}.dst"), "MOD MATRIX", "DST", 0.0, (MOD_DESTS.len() - 1) as f32, 0.0, Curve::Int, Kind::Enum, "", false);
        push_p(&mut v, base + MAT_AMT, format!("mat{n}.amt"), "MOD MATRIX", "AMT", -1.0, 1.0, 0.0, Curve::Lin, Kind::Float, "", false);
    }

    push_p(&mut v, FXDRIVE_ON, "fx.drive.on", "FX DRIVE", "ON", 0.0, 1.0, 0.0, Curve::Int, Kind::Bool, "", false);
    push_p(&mut v, FXDRIVE_AMT, "fx.drive.amt", "FX DRIVE", "AMOUNT", 0.0, 1.0, 0.3, Curve::Lin, Kind::Float, "", false);
    push_p(&mut v, FXDRIVE_MIX, "fx.drive.mix", "FX DRIVE", "MIX", 0.0, 1.0, 1.0, Curve::Lin, Kind::Float, "", false);

    push_p(&mut v, FXCHORUS_ON, "fx.chorus.on", "FX CHORUS", "ON", 0.0, 1.0, 0.0, Curve::Int, Kind::Bool, "", false);
    push_p(&mut v, FXCHORUS_RATE, "fx.chorus.rate", "FX CHORUS", "RATE", 0.05, 8.0, 0.6, Curve::Log, Kind::Float, "Hz", false);
    push_p(&mut v, FXCHORUS_DEPTH, "fx.chorus.depth", "FX CHORUS", "DEPTH", 0.0, 1.0, 0.5, Curve::Lin, Kind::Float, "", false);
    push_p(&mut v, FXCHORUS_MIX, "fx.chorus.mix", "FX CHORUS", "MIX", 0.0, 1.0, 0.5, Curve::Lin, Kind::Float, "", false);

    push_p(&mut v, FXDELAY_ON, "fx.delay.on", "FX DELAY", "ON", 0.0, 1.0, 0.0, Curve::Int, Kind::Bool, "", false);
    push_p(&mut v, FXDELAY_TIME, "fx.delay.time", "FX DELAY", "TIME", 0.02, 1.5, 0.36, Curve::Log, Kind::Float, "s", false);
    push_p(&mut v, FXDELAY_FB, "fx.delay.fb", "FX DELAY", "FDBK", 0.0, 0.92, 0.35, Curve::Lin, Kind::Float, "", false);
    push_p(&mut v, FXDELAY_MIX, "fx.delay.mix", "FX DELAY", "MIX", 0.0, 1.0, 0.3, Curve::Lin, Kind::Float, "", false);

    push_p(&mut v, FXREVERB_ON, "fx.reverb.on", "FX REVERB", "ON", 0.0, 1.0, 0.0, Curve::Int, Kind::Bool, "", false);
    push_p(&mut v, FXREVERB_SIZE, "fx.reverb.size", "FX REVERB", "SIZE", 0.0, 1.0, 0.5, Curve::Lin, Kind::Float, "", false);
    push_p(&mut v, FXREVERB_MIX, "fx.reverb.mix", "FX REVERB", "MIX", 0.0, 1.0, 0.3, Curve::Lin, Kind::Float, "", false);

    push_p(&mut v, FXCOMP_ON, "fx.comp.on", "FX COMP", "ON", 0.0, 1.0, 1.0, Curve::Int, Kind::Bool, "", false);
    push_p(&mut v, FXCOMP_THR, "fx.comp.thr", "FX COMP", "THRESH", -40.0, 0.0, -18.0, Curve::Lin, Kind::Float, "dB", false);
    push_p(&mut v, FXCOMP_GAIN, "fx.comp.gain", "FX COMP", "MAKEUP", 0.0, 12.0, 4.0, Curve::Lin, Kind::Float, "dB", false);

    push_p(&mut v, FXEQ_ON, "fx.eq.on", "FX EQ", "ON", 0.0, 1.0, 0.0, Curve::Int, Kind::Bool, "", false);
    push_p(&mut v, FXEQ_LOW, "fx.eq.low", "FX EQ", "LOW", -15.0, 15.0, 0.0, Curve::Lin, Kind::Float, "dB", false);
    push_p(&mut v, FXEQ_MID, "fx.eq.mid", "FX EQ", "MID", -15.0, 15.0, 0.0, Curve::Lin, Kind::Float, "dB", false);
    push_p(&mut v, FXEQ_MFREQ, "fx.eq.mfreq", "FX EQ", "M FREQ", 20.0, 20000.0, 900.0, Curve::Log, Kind::Float, "Hz", false);
    push_p(&mut v, FXEQ_HIGH, "fx.eq.high", "FX EQ", "HIGH", -15.0, 15.0, 0.0, Curve::Lin, Kind::Float, "dB", false);

    push_p(&mut v, MASTER_VOLUME, "master.volume", "MASTER", "OUTPUT", 0.0, 1.0, 0.75, Curve::Lin, Kind::Float, "", false);
    push_p(&mut v, MASTER_GLIDE, "master.glide", "MASTER", "GLIDE", 0.0, 0.5, 0.0, Curve::Lin, Kind::Float, "s", false);

    push_p(&mut v, SEQ_BPM, "seq.bpm", "SEQ", "BPM", 60.0, 200.0, 120.0, Curve::Int, Kind::Float, "bpm", false);
    push_p(&mut v, SEQ_SWING, "seq.swing", "SEQ", "SWING", 0.0, 1.0, 0.0, Curve::Lin, Kind::Float, "", false);
    push_p(&mut v, SEQ_GATE, "seq.gate", "SEQ", "GATE", 0.1, 0.98, 0.55, Curve::Lin, Kind::Float, "", false);
    push_p(&mut v, SEQ_ROOT, "seq.root", "SEQ", "ROOT", 24.0, 72.0, 48.0, Curve::Int, Kind::Float, "", false);

    push_p(&mut v, FXOTT_ON, "fx.ott.on", "FX OTT", "ON", 0.0, 1.0, 0.0, Curve::Int, Kind::Bool, "", false);
    push_p(&mut v, FXOTT_DEPTH, "fx.ott.depth", "FX OTT", "DEPTH", 0.0, 1.0, 0.35, Curve::Lin, Kind::Float, "", false);
    push_p(&mut v, FXOTT_TIME, "fx.ott.time", "FX OTT", "TIME", 0.01, 10.0, 1.0, Curve::Log, Kind::Float, "", false);
    push_p(&mut v, FXOTT_UP, "fx.ott.up", "FX OTT", "UPWARD", 0.0, 2.0, 1.0, Curve::Lin, Kind::Float, "", false);
    push_p(&mut v, FXOTT_DOWN, "fx.ott.down", "FX OTT", "DOWNWARD", 0.0, 2.0, 1.0, Curve::Lin, Kind::Float, "", false);

    push_p(&mut v, FXEQLFREQ, "fx.eq.lfreq", "FX EQ", "LOW FREQ", 20.0, 20000.0, 120.0, Curve::Log, Kind::Float, "Hz", false);
    push_p(&mut v, FXEQM2FREQ, "fx.eq.m2freq", "FX EQ", "MID 2 FREQ", 20.0, 20000.0, 2500.0, Curve::Log, Kind::Float, "Hz", false);
    push_p(&mut v, FXEQHFREQ, "fx.eq.hfreq", "FX EQ", "HIGH FREQ", 20.0, 20000.0, 6000.0, Curve::Log, Kind::Float, "Hz", false);
    push_p(&mut v, FXEQMID2, "fx.eq.mid2", "FX EQ", "MID 2", -15.0, 15.0, 0.0, Curve::Lin, Kind::Float, "dB", false);
    push_p(&mut v, FXEQLQ, "fx.eq.lq", "FX EQ", "LOW Q", 0.2, 12.0, 0.70710678, Curve::Log, Kind::Float, "", false);
    push_p(&mut v, FXEQLTYPE, "fx.eq.ltype", "FX EQ", "LOW TYPE", 0.0, 2.0, 0.0, Curve::Int, Kind::Enum, "", false);
    push_p(&mut v, FXEQLON, "fx.eq.lon", "FX EQ", "LOW ON", 0.0, 1.0, 1.0, Curve::Int, Kind::Bool, "", false);
    push_p(&mut v, FXEQMQ, "fx.eq.mq", "FX EQ", "MID Q", 0.2, 12.0, 0.9, Curve::Log, Kind::Float, "", false);
    push_p(&mut v, FXEQMTYPE, "fx.eq.mtype", "FX EQ", "MID TYPE", 0.0, 2.0, 1.0, Curve::Int, Kind::Enum, "", false);
    push_p(&mut v, FXEQMON, "fx.eq.mon", "FX EQ", "MID ON", 0.0, 1.0, 1.0, Curve::Int, Kind::Bool, "", false);
    push_p(&mut v, FXEQM2Q, "fx.eq.m2q", "FX EQ", "MID 2 Q", 0.2, 12.0, 0.9, Curve::Log, Kind::Float, "", false);
    push_p(&mut v, FXEQM2TYPE, "fx.eq.m2type", "FX EQ", "MID 2 TYPE", 0.0, 2.0, 1.0, Curve::Int, Kind::Enum, "", false);
    push_p(&mut v, FXEQM2ON, "fx.eq.m2on", "FX EQ", "MID 2 ON", 0.0, 1.0, 1.0, Curve::Int, Kind::Bool, "", false);
    push_p(&mut v, FXEQHQ, "fx.eq.hq", "FX EQ", "HIGH Q", 0.2, 12.0, 0.70710678, Curve::Log, Kind::Float, "", false);
    push_p(&mut v, FXEQHTYPE, "fx.eq.htype", "FX EQ", "HIGH TYPE", 0.0, 2.0, 2.0, Curve::Int, Kind::Enum, "", false);
    push_p(&mut v, FXEQHON, "fx.eq.hon", "FX EQ", "HIGH ON", 0.0, 1.0, 1.0, Curve::Int, Kind::Bool, "", false);

    push_p(&mut v, FXDELAY_TONE, "fx.delay.tone", "FX DELAY", "TONE", 400.0, 12000.0, 4500.0, Curve::Log, Kind::Float, "Hz", false);
    push_p(&mut v, FXDELAY_SAT, "fx.delay.sat", "FX DELAY", "SAT", 0.0, 1.0, 0.2, Curve::Lin, Kind::Float, "", false);
    push_p(&mut v, FXDELAY_WOW, "fx.delay.wow", "FX DELAY", "WOW", 0.0, 1.0, 0.18, Curve::Lin, Kind::Float, "", false);
    push_p(&mut v, FXDELAY_FLUTTER, "fx.delay.flutter", "FX DELAY", "FLUTTER", 0.0, 1.0, 0.12, Curve::Lin, Kind::Float, "", false);
    push_p(&mut v, FXDELAY_WIDTH, "fx.delay.width", "FX DELAY", "WIDTH", 0.0, 1.0, 1.0, Curve::Lin, Kind::Float, "", false);
    push_p(&mut v, FXDELAY_MODE, "fx.delay.mode", "FX DELAY", "MODE", 0.0, 1.0, 0.0, Curve::Int, Kind::Enum, "", false);
    push_p(&mut v, FXDELAY_SYNC, "fx.delay.sync", "FX DELAY", "SYNC", 0.0, 1.0, 0.0, Curve::Int, Kind::Bool, "", false);
    push_p(&mut v, FXDELAY_DIV, "fx.delay.div", "FX DELAY", "DIV", 0.0, 5.0, 3.0, Curve::Int, Kind::Enum, "", false);

    push_p(&mut v, FXCOMP_ATT, "fx.comp.att", "FX COMP", "ATTACK", 0.0001, 0.1, 0.003, Curve::Log, Kind::Float, "s", false);
    push_p(&mut v, FXCOMP_REL, "fx.comp.rel", "FX COMP", "RELEASE", 0.01, 2.0, 0.25, Curve::Log, Kind::Float, "s", false);
    push_p(&mut v, FXCOMP_RATIO, "fx.comp.ratio", "FX COMP", "RATIO", 1.0, 20.0, 4.0, Curve::Log, Kind::Float, "", false);
    push_p(&mut v, FXDRIVE_TONE, "fx.drive.tone", "FX DRIVE", "TONE", -1.0, 1.0, 0.0, Curve::Lin, Kind::Float, "", false);
    push_p(&mut v, FXDRIVE_TYPE, "fx.drive.type", "FX DRIVE", "TYPE", 0.0, 2.0, 0.0, Curve::Int, Kind::Enum, "", false);

    // LAB FX
    push_p(&mut v, FXCRUSH_ON, "fx.crush.on", "LAB FX", "ON", 0.0, 1.0, 0.0, Curve::Int, Kind::Bool, "", false);
    push_p(&mut v, FXCRUSH_BITS, "fx.crush.bits", "LAB FX", "BITS", 1.0, 16.0, 6.0, Curve::Lin, Kind::Float, "", false);
    push_p(&mut v, FXCRUSH_RATE, "fx.crush.rate", "LAB FX", "RATE", 200.0, 48000.0, 6000.0, Curve::Log, Kind::Float, "Hz", false);
    push_p(&mut v, FXCRUSH_CHAOS, "fx.crush.chaos", "LAB FX", "CHAOS", 0.0, 1.0, 0.2, Curve::Lin, Kind::Float, "", false);
    push_p(&mut v, FXCRUSH_MIX, "fx.crush.mix", "LAB FX", "MIX", 0.0, 1.0, 1.0, Curve::Lin, Kind::Float, "", false);

    push_p(&mut v, FXRESO_ON, "fx.reso.on", "LAB FX", "ON", 0.0, 1.0, 0.0, Curve::Int, Kind::Bool, "", false);
    push_p(&mut v, FXRESO_NOTE, "fx.reso.note", "LAB FX", "NOTE", 24.0, 84.0, 48.0, Curve::Int, Kind::Float, "", false);
    push_p(&mut v, FXRESO_CHORD, "fx.reso.chord", "LAB FX", "CHORD", 0.0, 5.0, 2.0, Curve::Int, Kind::Enum, "", false);
    push_p(&mut v, FXRESO_DECAY, "fx.reso.decay", "LAB FX", "DECAY", 0.0, 1.0, 0.7, Curve::Lin, Kind::Float, "", false);
    push_p(&mut v, FXRESO_MIX, "fx.reso.mix", "LAB FX", "MIX", 0.0, 1.0, 0.5, Curve::Lin, Kind::Float, "", false);

    push_p(&mut v, FXSHIFT_ON, "fx.shift.on", "LAB FX", "ON", 0.0, 1.0, 0.0, Curve::Int, Kind::Bool, "", false);
    push_p(&mut v, FXSHIFT_HZ, "fx.shift.hz", "LAB FX", "SHIFT", -1000.0, 1000.0, 60.0, Curve::Lin, Kind::Float, "Hz", false);
    push_p(&mut v, FXSHIFT_FB, "fx.shift.fb", "LAB FX", "SPIRAL", 0.0, 0.9, 0.5, Curve::Lin, Kind::Float, "", false);
    push_p(&mut v, FXSHIFT_SPREAD, "fx.shift.spread", "LAB FX", "SPREAD", 0.0, 1.0, 0.5, Curve::Lin, Kind::Float, "", false);
    push_p(&mut v, FXSHIFT_MIX, "fx.shift.mix", "LAB FX", "MIX", 0.0, 1.0, 0.5, Curve::Lin, Kind::Float, "", false);

    push_p(&mut v, FXSPRAY_ON, "fx.spray.on", "LAB FX", "ON", 0.0, 1.0, 0.0, Curve::Int, Kind::Bool, "", false);
    push_p(&mut v, FXSPRAY_PITCH, "fx.spray.pitch", "LAB FX", "PITCH", -24.0, 24.0, 12.0, Curve::Int, Kind::Float, "st", false);
    push_p(&mut v, FXSPRAY_DENSITY, "fx.spray.density", "LAB FX", "DENSITY", 1.0, 40.0, 12.0, Curve::Log, Kind::Float, "", false);
    push_p(&mut v, FXSPRAY_SCATTER, "fx.spray.scatter", "LAB FX", "SCATTER", 0.0, 1.0, 0.4, Curve::Lin, Kind::Float, "", false);
    push_p(&mut v, FXSPRAY_MIX, "fx.spray.mix", "LAB FX", "MIX", 0.0, 1.0, 0.45, Curve::Lin, Kind::Float, "", false);

    push_p(&mut v, FXGLITCH_ON, "fx.glitch.on", "LAB FX", "ON", 0.0, 1.0, 0.0, Curve::Int, Kind::Bool, "", false);
    push_p(&mut v, FXGLITCH_DIV, "fx.glitch.div", "LAB FX", "DIV", 0.0, 4.0, 2.0, Curve::Int, Kind::Enum, "", false);
    push_p(&mut v, FXGLITCH_CHANCE, "fx.glitch.chance", "LAB FX", "CHANCE", 0.0, 1.0, 0.35, Curve::Lin, Kind::Float, "", false);
    push_p(&mut v, FXGLITCH_DRIFT, "fx.glitch.drift", "LAB FX", "DRIFT", -1.0, 1.0, 0.0, Curve::Lin, Kind::Float, "", false);
    push_p(&mut v, FXGLITCH_MIX, "fx.glitch.mix", "LAB FX", "MIX", 0.0, 1.0, 1.0, Curve::Lin, Kind::Float, "", false);

    for n in 1..=MOD_MATRIX_SIZE {
        push_p(&mut v, MATPOL1 + n - 1, format!("mat{n}.pol"), "MOD MATRIX", "POL", 0.0, (MOD_POLARITY.len() - 1) as f32, 0.0, Curve::Int, Kind::Enum, "", false);
    }

    add_lfo(&mut v, "lfo3", "LFO 3", LFO3_BASE, 1.0);
    add_lfo(&mut v, "lfo4", "LFO 4", LFO4_BASE, 0.5);

    push_p(&mut v, ENV3_BASE, "env3.a", "ENV 3", "ATK", 0.001, 8.0, 0.01, Curve::Log, Kind::Float, "s", false);
    push_p(&mut v, ENV3_BASE + 1, "env3.d", "ENV 3", "DEC", 0.005, 10.0, 0.35, Curve::Log, Kind::Float, "s", false);
    push_p(&mut v, ENV3_BASE + 2, "env3.s", "ENV 3", "SUS", 0.0, 1.0, 0.0, Curve::Lin, Kind::Float, "", false);
    push_p(&mut v, ENV3_BASE + 3, "env3.r", "ENV 3", "REL", 0.005, 12.0, 0.3, Curve::Log, Kind::Float, "s", false);

    for n in 1..=MACRO_COUNT {
        let lbl: &'static str = match n {
            1 => "MACRO 1",
            2 => "MACRO 2",
            3 => "MACRO 3",
            _ => "MACRO 4",
        };
        push_p(&mut v, MACRO1 + n - 1, format!("macro{n}"), "MACROS", lbl, 0.0, 1.0, 0.0, Curve::Lin, Kind::Float, "", false);
    }

    push_p(&mut v, PERF_MODWHEEL, "perf.modwheel", "MASTER", "MOD WHL", 0.0, 1.0, 0.0, Curve::Lin, Kind::Float, "", false);
    push_p(&mut v, PERF_AFTERTOUCH, "perf.aftertouch", "MASTER", "AFTERTCH", 0.0, 1.0, 0.0, Curve::Lin, Kind::Float, "", false);

    for n in 1..=MOD_MATRIX_SIZE {
        push_p(&mut v, MATAUX1 + n - 1, format!("mat{n}.aux"), "MOD MATRIX", "AUX", 0.0, (MOD_SOURCES.len() - 1) as f32, 0.0, Curve::Int, Kind::Enum, "", false);
    }

    for n in 1..=3 {
        let e = format!("env{n}");
        let group: &'static str = match n {
            1 => "ENV 1",
            2 => "ENV 2",
            _ => "ENV 3",
        };
        let b = envx_base(n);
        push_p(&mut v, b + ENVX_MODEL, format!("{e}.model"), group, "MODEL", 0.0, 1.0, 0.0, Curve::Int, Kind::Enum, "", false);
        push_p(&mut v, b + ENVX_HOLD, format!("{e}.h"), group, "HOLD", 0.0, 8.0, 0.0, Curve::Lin, Kind::Float, "s", false);
        push_p(&mut v, b + ENVX_AC, format!("{e}.ac"), group, "A CRV", 0.0, 1.0, 0.5, Curve::Lin, Kind::Float, "", false);
        push_p(&mut v, b + ENVX_DC, format!("{e}.dc"), group, "D CRV", 0.0, 1.0, 0.67, Curve::Lin, Kind::Float, "", false);
        push_p(&mut v, b + ENVX_RC, format!("{e}.rc"), group, "R CRV", 0.0, 1.0, 0.67, Curve::Lin, Kind::Float, "", false);
    }

    push_p(&mut v, MASTER_MONO, "master.mono", "MASTER", "MONO", 0.0, 1.0, 0.0, Curve::Int, Kind::Bool, "", false);
    push_p(&mut v, MASTER_LEGATO, "master.legato", "MASTER", "LEGATO", 0.0, 1.0, 1.0, Curve::Int, Kind::Bool, "", false);

    push_p(&mut v, FXCOMP_SC, "fx.comp.sc", "FX COMP", "KEY", 0.0, (SC_SOURCES.len() - 1) as f32, 0.0, Curve::Int, Kind::Enum, "", false);
    push_p(&mut v, FXCOMP_SCHP, "fx.comp.schp", "FX COMP", "KEY HP", 20.0, 500.0, 20.0, Curve::Log, Kind::Float, "Hz", false);

    for i in 0..2 {
        let (o, group) = if i == 0 { ("oscA", "OSC A") } else { ("oscB", "OSC B") };
        push_p(&mut v, warp_base(i), format!("{o}.warp"), group, "WARP MODE", 0.0, (WARP_MODES.len() - 1) as f32, 0.0, Curve::Int, Kind::Enum, "", false);
        push_p(&mut v, warp_base(i) + 1, format!("{o}.warpamt"), group, "WARP", 0.0, 1.0, 0.0, Curve::Lin, Kind::Float, "", false);
    }

    push_p(&mut v, FXREVERB_TYPE, "fx.reverb.type", "FX REVERB", "TYPE", 0.0, (REVERB_TYPES.len() - 1) as f32, 0.0, Curve::Int, Kind::Enum, "", false);
    push_p(&mut v, FXREVERB_DAMP, "fx.reverb.damp", "FX REVERB", "DAMP", 0.0, 1.0, 0.5, Curve::Lin, Kind::Float, "", false);

    for n in 1..=MOD_MATRIX_SIZE {
        push_p(&mut v, MATCRV1 + n - 1, format!("mat{n}.crv"), "MOD MATRIX", "CURVE", -1.0, 1.0, 0.0, Curve::Lin, Kind::Float, "", false);
    }

    for n in 1..=4 {
        let l = format!("lfo{n}");
        let group: &'static str = match n {
            1 => "LFO 1",
            2 => "LFO 2",
            3 => "LFO 3",
            _ => "LFO 4",
        };
        let b = lfox_base(n);
        push_p(&mut v, b + LFOX_ONESHOT, format!("{l}.oneshot"), group, "ONE-SHOT", 0.0, 1.0, 0.0, Curve::Int, Kind::Bool, "", false);
        push_p(&mut v, b + LFOX_COUNT, format!("{l}.pn"), group, "POINTS", 0.0, LFO_MAX_POINTS as f32, 0.0, Curve::Int, Kind::Float, "", true);
        for k in 0..LFO_MAX_POINTS {
            let pt = format!("{l}.p{}", k + 1);
            let at = b + LFOX_POINTS + 3 * k;
            push_p(&mut v, at, format!("{pt}.x"), group, "X", 0.0, 1.0, 0.0, Curve::Lin, Kind::Float, "", true);
            push_p(&mut v, at + 1, format!("{pt}.y"), group, "Y", 0.0, 1.0, 0.5, Curve::Lin, Kind::Float, "", true);
            push_p(&mut v, at + 2, format!("{pt}.c"), group, "CURVE", -1.0, LFO_HOLD, 0.0, Curve::Lin, Kind::Float, "", true);
        }
    }

    v.sort_by_key(|info| info.id);
    debug_assert_eq!(v.len(), NUM_PARAMS);
    v
}

pub fn param_infos() -> &'static [ParamInfo] {
    static INFOS: OnceLock<Vec<ParamInfo>> = OnceLock::new();
    INFOS.get_or_init(build_param_infos)
}

pub fn symp_param_specs() -> &'static [ParamSpec] {
    static SPECS: OnceLock<Vec<ParamSpec>> = OnceLock::new();
    SPECS.get_or_init(|| {
        param_infos()
            .iter()
            .map(|p| {
                // Leak &'static str only once for the process lifetime (NUM_PARAMS ~ 400)
                let name: &'static str = Box::leak(format!("{} {}", p.group, p.label).into_boxed_str());
                ParamSpec::new(
                    p.id as u32,
                    name,
                    p.group,
                    p.min,
                    p.max,
                    p.def,
                    p.unit,
                    p.curve == Curve::Int,
                )
            })
            .collect()
    })
}

pub fn default_params() -> Vec<f32> {
    param_infos().iter().map(|p| p.def).collect()
}

pub fn id_from_string(pid: &str) -> Option<usize> {
    param_infos().iter().position(|p| p.pid == pid)
}

pub fn norm_to_value(d: &ParamInfo, n: f32) -> f32 {
    let n = n.clamp(0.0, 1.0);
    if d.curve == Curve::Log {
        d.min * (d.max / d.min).powf(n)
    } else {
        let v = d.min + (d.max - d.min) * n;
        if d.curve == Curve::Int {
            v.round()
        } else {
            v
        }
    }
}

pub fn value_to_norm(d: &ParamInfo, v: f32) -> f32 {
    if d.curve == Curve::Log {
        (v / d.min).ln() / (d.max / d.min).ln()
    } else {
        (v - d.min) / (d.max - d.min)
    }
}

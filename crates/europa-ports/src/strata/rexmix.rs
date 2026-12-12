// SPDX-License-Identifier: GPL-3.0-or-later
//! Strata Six: port of repelzen `rexmix` (Copyright (C) 2018 Joel Albert / wiqid,
//! GPL-3.0-or-later, https://github.com/wiqid/repelzen): six-channel stereo mixer with 3-band
//! EQ per channel, two send/return pairs, master EQ and LED meters.

use crate::dsp::{SchmittTrigger, VuMeter2};
use crate::rack::{ModuleIo, ModuleSpec, Origin, ParamSpec, ProcessArgs, RackModule};

const N: usize = 6;

const MASTER_GAIN: usize = 0;
const MASTER_EQ_LOW: usize = 1;
const MASTER_EQ_MID: usize = 2;
const MASTER_EQ_HIGH: usize = 3;
const GAIN: usize = 4;
const MUTE: usize = GAIN + N;
const EQ_LOW: usize = MUTE + N;
const EQ_MID: usize = EQ_LOW + N;
const EQ_HIGH: usize = EQ_MID + N;
const PAN: usize = EQ_HIGH + N;
const AUX1: usize = PAN + N;
const AUX2: usize = AUX1 + N;

const IN_CH: usize = 4;
const IN_GAIN: usize = IN_CH + N;
const IN_PAN: usize = IN_GAIN + N;

const MUTE_LIGHT: usize = 0;
const METER_L: usize = 6;
const METER_R: usize = 12;

const fn rep<const K: usize>(p: ParamSpec) -> [ParamSpec; K] {
    [p; K]
}

const PARAMS: [ParamSpec; 52] = {
    let mut a = rep::<52>(ParamSpec::knob("", 0.0, 1.0, 0.0));
    a[MASTER_GAIN] = ParamSpec::knob("Master gain", -60.0, 0.0, -30.0).unit(" dB", 0.0, 1.0, 0.0);
    a[MASTER_EQ_LOW] = ParamSpec::knob("Master EQ low", -10.0, 10.0, 0.0).unit(" dB", 0.0, 1.0, 0.0);
    a[MASTER_EQ_MID] = ParamSpec::knob("Master EQ mid", -7.0, 7.0, 0.0).unit(" dB", 0.0, 1.0, 0.0);
    a[MASTER_EQ_HIGH] = ParamSpec::knob("Master EQ high", -7.0, 7.0, 0.0).unit(" dB", 0.0, 1.0, 0.0);
    let mut i = 0;
    while i < N {
        a[GAIN + i] = ParamSpec::knob("Channel gain", -60.0, 0.0, -60.0).unit(" dB", 0.0, 1.0, 0.0);
        a[MUTE + i] = ParamSpec::button("Mute");
        a[EQ_LOW + i] = ParamSpec::knob("EQ low", -20.0, 20.0, 0.0).unit(" dB", 0.0, 1.0, 0.0);
        a[EQ_MID + i] = ParamSpec::knob("EQ mid", -12.5, 12.5, 0.0).unit(" dB", 0.0, 1.0, 0.0);
        a[EQ_HIGH + i] = ParamSpec::knob("EQ high", -15.0, 15.0, 0.0).unit(" dB", 0.0, 1.0, 0.0);
        a[PAN + i] = ParamSpec::knob("Pan", -1.0, 1.0, 0.0);
        a[AUX1 + i] = ParamSpec::knob("Send 1", 0.0, 1.0, 0.0);
        a[AUX2 + i] = ParamSpec::knob("Send 2", 0.0, 1.0, 0.0);
        i += 1;
    }
    a
};

pub static SPEC: ModuleSpec = ModuleSpec {
    id: "europa.strata.six",
    name: "Strata Six",
    family: "Strata",
    description: "Six-channel stereo mixer with 3-band EQ, pan, mute and two sends per channel, master EQ and meters",
    tags: &["mixer", "stereo", "equalizer"],
    hp: 28,
    params: &PARAMS,
    inputs: &[
        "Return 1 left", "Return 1 right", "Return 2 left", "Return 2 right",
        "Audio 1", "Audio 2", "Audio 3", "Audio 4", "Audio 5", "Audio 6",
        "Gain 1", "Gain 2", "Gain 3", "Gain 4", "Gain 5", "Gain 6",
        "Pan 1", "Pan 2", "Pan 3", "Pan 4", "Pan 5", "Pan 6",
    ],
    outputs: &["Left", "Right", "Send 1 left", "Send 1 right", "Send 2 left", "Send 2 right"],
    lights: 18,
    origin: Origin {
        plugin: "repelzen",
        model: "rexmix",
        license: "GPL-3.0-or-later",
        copyright: "Copyright (C) 2018 Joel Albert (wiqid)",
    },
};

/// RBJ biquad as in repelzen `aefilter.hpp` (single precision, direct form I).
#[derive(Clone, Copy, Default)]
struct Biquad {
    b0: f32,
    b1: f32,
    b2: f32,
    a1: f32,
    a2: f32,
}

#[derive(Clone, Copy, Default)]
struct BqState {
    x: [f32; 2],
    y: [f32; 2],
}

impl BqState {
    #[inline]
    fn process(&mut self, c: &Biquad, input: f32) -> f32 {
        let out = c.b0 * input + c.b1 * self.x[0] + c.b2 * self.x[1] - c.a1 * self.y[0] - c.a2 * self.y[1];
        self.x[1] = self.x[0];
        self.x[0] = input;
        self.y[1] = self.y[0];
        self.y[0] = out;
        out
    }
}

#[derive(Clone, Copy)]
enum EqType {
    LowShelf,
    HighShelf,
    Peaking,
}

#[inline]
fn w0_of(f: f32, sr: f32) -> f32 {
    (2.0 * core::f64::consts::PI * f as f64 / sr as f64) as f32
}

#[inline]
fn sinf(x: f32) -> f32 {
    libm::sinf(x)
}

#[inline]
fn cosf(x: f32) -> f32 {
    libm::cosf(x)
}

/// `AeFilter::setCutoff(f, q, AeHIGHPASS)`.
fn highpass(f: f32, q: f32, sr: f32) -> Biquad {
    let w0 = w0_of(f, sr);
    let alpha = sinf(w0) / (2.0 * q);
    let cs0 = cosf(w0);
    let a0 = 1.0 + alpha;
    Biquad {
        b0: (1.0 + cs0) / 2.0 / a0,
        b1: -(1.0 + cs0) / a0,
        b2: (1.0 + cs0) / 2.0 / a0,
        a1: -2.0 * cs0 / a0,
        a2: (1.0 - alpha) / a0,
    }
}

/// `AeEqualizer::setParams`.
fn equalizer(f: f32, q: f32, gain_db: f32, t: EqType, sr: f32) -> Biquad {
    let w0 = w0_of(f, sr);
    let alpha = sinf(w0) / (2.0 * q);
    let cs0 = cosf(w0);
    let a = libm::pow(10.0, (gain_db / 40.0) as f64) as f32;
    let sa = libm::sqrtf(a);
    match t {
        EqType::LowShelf => {
            let a0 = (a + 1.0) + (a - 1.0) * cs0 + 2.0 * sa * alpha;
            Biquad {
                b0: a * ((a + 1.0) - (a - 1.0) * cs0 + 2.0 * sa * alpha) / a0,
                b1: 2.0 * a * ((a - 1.0) - (a + 1.0) * cs0) / a0,
                b2: a * ((a + 1.0) - (a - 1.0) * cs0 - 2.0 * sa * alpha) / a0,
                a1: -2.0 * ((a - 1.0) + (a + 1.0) * cs0) / a0,
                a2: ((a + 1.0) + (a - 1.0) * cs0 - 2.0 * sa * alpha) / a0,
            }
        }
        EqType::HighShelf => {
            let a0 = (a + 1.0) - (a - 1.0) * cs0 + 2.0 * sa * alpha;
            Biquad {
                b0: a * ((a + 1.0) + (a - 1.0) * cs0 + 2.0 * sa * alpha) / a0,
                b1: -2.0 * a * ((a - 1.0) + (a + 1.0) * cs0) / a0,
                b2: a * ((a + 1.0) + (a - 1.0) * cs0 - 2.0 * sa * alpha) / a0,
                a1: 2.0 * ((a - 1.0) - (a + 1.0) * cs0) / a0,
                a2: ((a + 1.0) - (a - 1.0) * cs0 - 2.0 * sa * alpha) / a0,
            }
        }
        EqType::Peaking => {
            let a0 = 1.0 + alpha / a;
            Biquad {
                b0: (1.0 + alpha * a) / a0,
                b1: -2.0 * cs0 / a0,
                b2: (1.0 - alpha * a) / a0,
                a1: -2.0 * cs0 / a0,
                a2: (1.0 - alpha / a) / a0,
            }
        }
    }
}

#[derive(Clone, Copy, Default)]
struct Channel {
    eq: [Biquad; 3],
    st: [BqState; 5],
    last: [f32; 3],
    mute: bool,
}

pub struct RexMix {
    sr: f32,
    ch: [Channel; N],
    ch_hp: Biquad,
    ch_hs: Biquad,
    ma_eq: [Biquad; 3],
    ma_last: [f32; 3],
    ma_hp: Biquad,
    ma_hs: Biquad,
    ma_st: [[BqState; 2]; 5],
    meter: [VuMeter2; 2],
    light_div: u32,
    mute_trig: [SchmittTrigger; N],
}

impl Default for RexMix {
    fn default() -> Self {
        let mut m = RexMix {
            sr: 0.0,
            ch: [Channel { last: [-25.0; 3], ..Default::default() }; N],
            ch_hp: Biquad::default(),
            ch_hs: Biquad::default(),
            ma_eq: [Biquad::default(); 3],
            ma_last: [-25.0; 3],
            ma_hp: Biquad::default(),
            ma_hs: Biquad::default(),
            ma_st: [[BqState::default(); 2]; 5],
            meter: [VuMeter2::default(); 2],
            light_div: 0,
            mute_trig: [SchmittTrigger::default(); N],
        };
        m.set_sample_rate(44100.0);
        m
    }
}

impl RexMix {
    fn set_sample_rate(&mut self, sr: f32) {
        // Upstream computes these once at construction from the engine rate.
        self.sr = sr;
        self.ch_hp = highpass(35.0, 0.8, sr);
        self.ch_hs = equalizer(12000.0, 0.8, -5.0, EqType::HighShelf, sr);
        self.ma_hp = highpass(35.0, 0.8, sr);
        self.ma_hs = equalizer(12000.0, 0.8, -2.0, EqType::HighShelf, sr);
        // Force EQ recalculation at the new rate.
        for c in self.ch.iter_mut() {
            c.last = [-25.0; 3];
        }
        self.ma_last = [-25.0; 3];
    }
}

const CH_EQ: [(f32, f32, EqType); 3] = [(125.0, 0.45, EqType::LowShelf), (1200.0, 0.52, EqType::Peaking), (1800.0, 0.4, EqType::HighShelf)];
const MA_EQ: [(f32, f32, EqType); 3] = [(120.0, 0.45, EqType::LowShelf), (1300.0, 0.95, EqType::Peaking), (1700.0, 0.45, EqType::HighShelf)];

impl RackModule for RexMix {
    fn spec(&self) -> &'static ModuleSpec {
        &SPEC
    }

    fn on_sample_rate_change(&mut self, sr: f32) {
        self.set_sample_rate(sr);
    }

    fn process(&mut self, io: &mut ModuleIo, args: &ProcessArgs) {
        let p = |k: usize| io.params[k];
        let (mut out_l, mut out_r) = (0.0f32, 0.0f32);
        let (mut a1l, mut a1r, mut a2l, mut a2r) = (0.0f32, 0.0f32, 0.0f32, 0.0f32);
        let master = libm::pow(10.0, (p(MASTER_GAIN) / 20.0) as f64) as f32;
        let ret = |k: usize| io.inputs[k].normal_voltage(0.0, 0);
        let (r1l, r1r, r2l, r2r) = (ret(0), ret(1), ret(2), ret(3));
        for i in 0..N {
            let input = io.inputs[IN_CH + i].voltage_sum();
            if self.mute_trig[i].process(p(MUTE + i)) {
                self.ch[i].mute = !self.ch[i].mute;
                io.lights[MUTE_LIGHT + i] = if self.ch[i].mute { 1.0 } else { 0.0 };
            }
            if self.ch[i].mute {
                continue;
            }
            let mut gain = libm::pow(10.0, (p(GAIN + i) / 20.0) as f64) as f32;
            gain *= io.inputs[IN_GAIN + i].normal_voltage(10.0, 0) / 10.0;
            let pan = (p(PAN + i) + io.inputs[IN_PAN + i].voltage(0) / 5.0).clamp(-1.0, 1.0);
            let sr = self.sr;
            let c = &mut self.ch[i];
            for b in 0..3 {
                let g = p([EQ_LOW, EQ_MID, EQ_HIGH][b] + i);
                if g != c.last[b] {
                    let (f, q, t) = CH_EQ[b];
                    c.eq[b] = equalizer(f, q, g, t, sr);
                    c.last[b] = g;
                }
            }
            let mut out = c.st[0].process(&c.eq[0], input);
            out = c.st[1].process(&c.eq[1], out);
            out = c.st[2].process(&c.eq[2], out);
            out = c.st[3].process(&self.ch_hp, out);
            out = c.st[4].process(&self.ch_hs, out);
            let lg = if pan < 0.0 { gain } else { gain * (1.0 - pan) };
            let rg = if pan > 0.0 { gain } else { gain * (1.0 + pan) };
            out_l += out * lg;
            out_r += out * rg;
            a1l += out * lg * p(AUX1 + i);
            a1r += out * rg * p(AUX1 + i);
            a2l += out * lg * p(AUX2 + i);
            a2r += out * rg * p(AUX2 + i);
        }
        for b in 0..3 {
            let g = p([MASTER_EQ_LOW, MASTER_EQ_MID, MASTER_EQ_HIGH][b]);
            if self.ma_last[b] != g {
                self.ma_last[b] = g;
                let (f, q, t) = MA_EQ[b];
                self.ma_eq[b] = equalizer(f, q, g, t, self.sr);
            }
        }
        let coeffs = [self.ma_eq[0], self.ma_eq[1], self.ma_eq[2], self.ma_hp, self.ma_hs];
        for (k, c) in coeffs.iter().enumerate() {
            out_l = self.ma_st[k][0].process(c, out_l);
            out_r = self.ma_st[k][1].process(c, out_r);
        }
        out_l = (out_l + r1l + r2l) * master;
        out_r = (out_r + r1r + r2r) * master;
        let outs = [out_l, out_r, a1l, a1r, a2l, a2r];
        for (k, v) in outs.iter().enumerate() {
            io.outputs[k].set_voltage(*v, 0);
        }
        self.meter[0].process(args.sample_time, out_l / 5.0);
        self.meter[1].process(args.sample_time, out_r / 5.0);
        self.light_div += 1;
        if self.light_div >= 512 {
            self.light_div = 0;
            for i in 0..6 {
                let (lo, hi) = (-10.0 * (i + 1) as f32, -10.0 * i as f32);
                io.lights[METER_L + i] = self.meter[0].brightness(lo, hi);
                io.lights[METER_R + i] = self.meter[1].brightness(lo, hi);
            }
        }
    }

    #[cfg(feature = "std")]
    fn data_to_json(&self) -> Option<serde_json::Value> {
        // Upstream keeps mute state only in memory; we save it so patches reopen as left.
        Some(serde_json::json!({ "mutes": self.ch.iter().map(|c| c.mute).collect::<alloc::vec::Vec<_>>() }))
    }

    #[cfg(feature = "std")]
    fn data_from_json(&mut self, io: &mut ModuleIo, j: &serde_json::Value) {
        if let Some(a) = j.get("mutes").and_then(|v| v.as_array()) {
            for (i, m) in a.iter().take(N).enumerate() {
                self.ch[i].mute = m.as_bool().unwrap_or(false);
                io.lights[MUTE_LIGHT + i] = if self.ch[i].mute { 1.0 } else { 0.0 };
            }
        }
    }
}

// SPDX-License-Identifier: GPL-3.0-or-later
//! Meridian knob matrix mixers: ports of Bogaudio matrix_base, Matrix44 and Matrix81
//! (Copyright (C) 2021 Matt Demanett, GPL-3.0-or-later).

use alloc::vec::Vec;

use super::base::{BgImpl, Ctx};
use super::dsp::{self, SlewLimiter};
use super::origin;
use crate::rack::{ModuleIo, ModuleSpec, ParamSpec, ProcessArgs};

#[cfg(feature = "std")]
type JMap = serde_json::Map<alloc::string::String, serde_json::Value>;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Clipping {
    Soft = 0,
    Hard = 1,
    None = 2,
}

/// `MatrixBaseModule` + `MatrixModule` + `KnobMatrixModule` (no expanders attached).
pub struct KnobMatrix {
    ins: usize,
    outs: usize,
    pub clipping: Clipping,
    pub input_gain_db: f32,
    input_gain_level: f32,
    pub sum: bool,
    pub indicator_knobs: bool,
    pub unipolar: bool,
    param_values: Vec<f32>,
    sls: Vec<SlewLimiter>,
    in_active: [bool; 16],
    inv_active: f32,
    spec: &'static ModuleSpec,
}

impl KnobMatrix {
    pub fn new(ins: usize, outs: usize, spec: &'static ModuleSpec) -> Self {
        KnobMatrix {
            ins,
            outs,
            clipping: Clipping::Soft,
            input_gain_db: 0.0,
            input_gain_level: 1.0,
            sum: true,
            indicator_knobs: true,
            unipolar: false,
            param_values: alloc::vec![0.0; ins * outs],
            sls: alloc::vec![SlewLimiter::default(); ins * outs],
            in_active: [false; 16],
            inv_active: 0.0,
            spec,
        }
    }
}

impl BgImpl for KnobMatrix {
    fn spec(&self) -> &'static ModuleSpec {
        self.spec
    }
    fn sample_rate_change(&mut self, ctx: &Ctx, _io: &mut ModuleIo) {
        for s in self.sls.iter_mut() {
            s.set_params(ctx.sample_rate, 0.5, 1.0);
        }
    }
    fn channels(&self, io: &ModuleIo) -> usize {
        io.inputs[0].channels()
    }
    fn modulate(&mut self, _ctx: &Ctx, io: &mut ModuleIo) {
        self.input_gain_level = dsp::decibels_to_amplitude(self.input_gain_db);
        let mut active = 0;
        for i in 0..self.ins {
            self.in_active[i] = io.inputs[i].is_connected();
            if self.in_active[i] {
                active += 1;
            }
            for j in 0..self.outs {
                let ii = j * self.ins + i;
                let v = io.params[ii];
                self.param_values[ii] = self.sls[ii].next(v);
            }
        }
        self.inv_active = if !self.sum && active > 0 { 1.0 / active as f32 } else { 0.0 };
    }
    fn process_channel(&mut self, ctx: &Ctx, io: &mut ModuleIo, _args: &ProcessArgs, c: usize) {
        let mut inp = [0.0f32; 16];
        for i in 0..self.ins {
            if self.in_active[i] {
                inp[i] = io.inputs[i].poly_voltage(c) * self.input_gain_level;
            }
        }
        for i in 0..self.outs {
            if !io.outputs[i].is_connected() {
                continue;
            }
            let mut out = 0.0f32;
            for j in 0..self.ins {
                if self.in_active[j] {
                    let ii = i * self.ins + j;
                    out += inp[j] * self.param_values[ii] * 1.0;
                }
            }
            if !self.sum && self.inv_active > 0.0 {
                out *= self.inv_active;
            }
            match self.clipping {
                Clipping::Soft => out = dsp::saturate(out),
                Clipping::Hard => out = dsp::clamp(out, -12.0, 12.0),
                Clipping::None => {}
            }
            io.outputs[i].set_channels(ctx.channels);
            io.outputs[i].set_voltage(out, c);
        }
    }
    #[cfg(feature = "std")]
    fn save(&self, root: &mut JMap) {
        root.insert("clipping_mode".into(), (self.clipping as i64).into());
        root.insert("input_gain_db".into(), (self.input_gain_db as f64).into());
        root.insert("sum".into(), self.sum.into());
        root.insert("indicator_knobs".into(), self.indicator_knobs.into());
        root.insert("unipolar".into(), self.unipolar.into());
    }
    #[cfg(feature = "std")]
    fn load(&mut self, io: &mut ModuleIo, root: &serde_json::Value) {
        if let Some(v) = root.get("clipping_mode") {
            self.clipping = match dsp::json::int(v) {
                1 => Clipping::Hard,
                2 => Clipping::None,
                _ => Clipping::Soft,
            };
        }
        if let Some(v) = root.get("input_gain_db") {
            self.input_gain_db = dsp::clamp(dsp::json::real(v), -60.0, 6.0);
        }
        if let Some(v) = root.get("sum") {
            self.sum = v.as_bool() == Some(true);
        }
        if let Some(v) = root.get("indicator_knobs") {
            self.indicator_knobs = v.as_bool() == Some(true);
        }
        if let Some(v) = root.get("unipolar") {
            self.unipolar = v.as_bool() == Some(true);
            if self.unipolar {
                for i in 0..self.ins * self.outs {
                    io.params[i] = dsp::fmax(io.params[i], 0.0);
                }
            }
        }
    }
}

macro_rules! mix_knob {
    ($n:literal) => {
        ParamSpec::knob($n, -1.0, 1.0, 0.0).unit("%", 0.0, 100.0, 0.0)
    };
}

pub static MATRIX44_SPEC: ModuleSpec = ModuleSpec {
    id: "europa.meridian.matrix44",
    name: "Meridian Matrix 4x4",
    family: "Meridian",
    description: "4-in, 4-out bipolar knob matrix mixer",
    tags: &["mixer", "matrix", "poly"],
    hp: 10,
    params: &[
        mix_knob!("Mix 1A"),
        mix_knob!("Mix 2A"),
        mix_knob!("Mix 3A"),
        mix_knob!("Mix 4A"),
        mix_knob!("Mix 1B"),
        mix_knob!("Mix 2B"),
        mix_knob!("Mix 3B"),
        mix_knob!("Mix 4B"),
        mix_knob!("Mix 1C"),
        mix_knob!("Mix 2C"),
        mix_knob!("Mix 3C"),
        mix_knob!("Mix 4C"),
        mix_knob!("Mix 1D"),
        mix_knob!("Mix 2D"),
        mix_knob!("Mix 3D"),
        mix_knob!("Mix 4D"),
    ],
    inputs: &["Signal 1", "Signal 2", "Signal 3", "Signal 4"],
    outputs: &["Mix A", "Mix B", "Mix C", "Mix D"],
    lights: 0,
    origin: origin("Bogaudio-Matrix44"),
};

pub static MATRIX81_SPEC: ModuleSpec = ModuleSpec {
    id: "europa.meridian.matrix81",
    name: "Meridian Matrix 8x1",
    family: "Meridian",
    description: "8-in, 1-out bipolar knob mixer",
    tags: &["mixer", "matrix", "poly"],
    hp: 5,
    params: &[
        mix_knob!("Mix 1"),
        mix_knob!("Mix 2"),
        mix_knob!("Mix 3"),
        mix_knob!("Mix 4"),
        mix_knob!("Mix 5"),
        mix_knob!("Mix 6"),
        mix_knob!("Mix 7"),
        mix_knob!("Mix 8"),
    ],
    inputs: &["Signal 1", "Signal 2", "Signal 3", "Signal 4", "Signal 5", "Signal 6", "Signal 7", "Signal 8"],
    outputs: &["Mix"],
    lights: 0,
    origin: origin("Bogaudio-Matrix81"),
};

pub struct Matrix44M(pub KnobMatrix);
pub struct Matrix81M(pub KnobMatrix);

impl Default for Matrix44M {
    fn default() -> Self {
        Matrix44M(KnobMatrix::new(4, 4, &MATRIX44_SPEC))
    }
}
impl Default for Matrix81M {
    fn default() -> Self {
        Matrix81M(KnobMatrix::new(8, 1, &MATRIX81_SPEC))
    }
}

macro_rules! delegate {
    ($t:ty) => {
        impl BgImpl for $t {
            fn spec(&self) -> &'static ModuleSpec {
                self.0.spec()
            }
            fn sample_rate_change(&mut self, ctx: &Ctx, io: &mut ModuleIo) {
                self.0.sample_rate_change(ctx, io)
            }
            fn channels(&self, io: &ModuleIo) -> usize {
                self.0.channels(io)
            }
            fn modulate(&mut self, ctx: &Ctx, io: &mut ModuleIo) {
                self.0.modulate(ctx, io)
            }
            fn process_channel(&mut self, ctx: &Ctx, io: &mut ModuleIo, args: &ProcessArgs, c: usize) {
                self.0.process_channel(ctx, io, args, c)
            }
            #[cfg(feature = "std")]
            fn save(&self, root: &mut JMap) {
                self.0.save(root)
            }
            #[cfg(feature = "std")]
            fn load(&mut self, io: &mut ModuleIo, root: &serde_json::Value) {
                self.0.load(io, root)
            }
        }
    };
}
delegate!(Matrix44M);
delegate!(Matrix81M);

// SPDX-License-Identifier: GPL-3.0-or-later
//! Meridian 2D random walk: port of Bogaudio Walk2
//! (Copyright (C) 2021 Matt Demanett, GPL-3.0-or-later).

use alloc::collections::VecDeque;

use super::base::{BgImpl, Ctx, Trigger};
use super::dsp::{self, powf, RandomWalk, SlewLimiter};
use super::origin;
use crate::rack::{ModuleIo, ModuleSpec, ParamSpec, ProcessArgs};

#[cfg(feature = "std")]
type JMap = serde_json::Map<alloc::string::String, serde_json::Value>;

pub static WALK2_SPEC: ModuleSpec = ModuleSpec {
    id: "europa.meridian.walk2",
    name: "Meridian Wander XY",
    family: "Meridian",
    description: "Two-dimensional smoothed random walk with jump, sample & hold and track & hold",
    tags: &["random", "modulation", "xy"],
    hp: 14,
    params: &[
        ParamSpec::knob("Rate X", 0.0, 1.0, 0.1).unit("%", 0.0, 100.0, 0.0),
        ParamSpec::knob("Rate Y", 0.0, 1.0, 0.1).unit("%", 0.0, 100.0, 0.0),
        ParamSpec::knob("Offset X", -1.0, 1.0, 0.0).unit(" V", 0.0, 5.0, 0.0),
        ParamSpec::knob("Offset Y", -1.0, 1.0, 0.0).unit(" V", 0.0, 5.0, 0.0),
        ParamSpec::knob("Scale X", 0.0, 1.0, 1.0).unit("%", 0.0, 100.0, 0.0),
        ParamSpec::knob("Scale Y", 0.0, 1.0, 1.0).unit("%", 0.0, 100.0, 0.0),
        ParamSpec::switch("TRIG action", 0.0, 2.0, 0.0, &["Jump", "Sample & hold", "Track & hold"]),
    ],
    inputs: &["Offset X", "Scale X", "Rate X", "Offset Y", "Scale Y", "Rate Y", "Jump"],
    outputs: &["X", "Y", "Distance"],
    lights: 3,
    origin: origin("Bogaudio-Walk2"),
};

#[derive(Clone, Copy, PartialEq, Eq)]
enum JumpMode {
    Jump,
    SampleHold,
    TrackHold,
}

const HISTORY_POINTS: usize = 100;

pub struct Walk2M {
    history_steps: i32,
    history_step: i32,
    offset_x: f32,
    offset_y: f32,
    scale_x: f32,
    scale_y: f32,
    walk_x: RandomWalk,
    walk_y: RandomWalk,
    slew_x: SlewLimiter,
    slew_y: SlewLimiter,
    jump_trigger: Trigger,
    /// Display history (x, y), newest last.
    pub history: VecDeque<(f32, f32)>,
    jump_to: Option<(f32, f32)>,
    jump_mode: JumpMode,
    last_out_x: f32,
    last_out_y: f32,
    pub zoom_out: bool,
    pub draw_grid: bool,
    pub trace_color: i64,
}

impl Default for Walk2M {
    fn default() -> Self {
        Walk2M {
            history_steps: 1,
            history_step: 0,
            offset_x: 0.0,
            offset_y: 0.0,
            scale_x: 0.0,
            scale_y: 0.0,
            walk_x: RandomWalk::new(-5.0, 5.0, 1000.0, 0.5),
            walk_y: RandomWalk::new(-5.0, 5.0, 1000.0, 0.5),
            slew_x: SlewLimiter::default(),
            slew_y: SlewLimiter::default(),
            jump_trigger: Trigger::default(),
            history: core::iter::repeat((0.0, 0.0)).take(HISTORY_POINTS).collect(),
            jump_to: None,
            jump_mode: JumpMode::Jump,
            last_out_x: 0.0,
            last_out_y: 0.0,
            zoom_out: false,
            draw_grid: true,
            trace_color: 0,
        }
    }
}

impl Walk2M {
    /// Click-to-jump from the display (the panel's mouse handler in the original), volts -5..5.
    pub fn jump_to(&mut self, x: f32, y: f32) {
        self.jump_to = Some((dsp::clamp(x, -5.0, 5.0), dsp::clamp(y, -5.0, 5.0)));
    }
}

#[inline]
fn scale_rate(rate: f32) -> f32 {
    0.2 * powf(rate, 5.0)
}

impl BgImpl for Walk2M {
    fn spec(&self) -> &'static ModuleSpec {
        &WALK2_SPEC
    }
    fn reset(&mut self, _ctx: &Ctx, _io: &mut ModuleIo) {
        self.jump_trigger.reset();
    }
    fn sample_rate_change(&mut self, ctx: &Ctx, _io: &mut ModuleIo) {
        self.history_steps = dsp::f2i32((1.0 * ctx.sample_rate) / HISTORY_POINTS as f32);
    }
    fn modulate(&mut self, ctx: &Ctx, io: &mut ModuleIo) {
        let sr = ctx.sample_rate;
        // (rate param, rate in, offset param, offset in, scale param, scale in)
        for axis in 0..2 {
            let (rp, ri, op, oi, sp, si) = if axis == 0 { (0, 2, 2, 0, 4, 1) } else { (1, 5, 3, 3, 5, 4) };
            let mut rate = io.params[rp];
            if io.inputs[ri].is_connected() {
                rate *= dsp::clamp(io.inputs[ri].voltage(0) / 10.0, 0.0, 1.0);
            }
            rate = scale_rate(rate);
            let mut offset = io.params[op];
            if io.inputs[oi].is_connected() {
                offset *= dsp::clamp(io.inputs[oi].voltage(0) / 5.0, -1.0, 1.0);
            }
            offset *= 5.0;
            let mut scale = io.params[sp];
            if io.inputs[si].is_connected() {
                scale *= dsp::clamp(io.inputs[si].voltage(0) / 10.0, 0.0, 1.0);
            }
            let slew_ms = dsp::fmax((1.0 - rate) * 100.0, 0.0);
            if axis == 0 {
                self.walk_x.set_params(sr, rate);
                self.slew_x.set_params(sr, slew_ms, 10.0);
                self.offset_x = offset;
                self.scale_x = scale;
            } else {
                self.walk_y.set_params(sr, rate);
                self.slew_y.set_params(sr, slew_ms, 10.0);
                self.offset_y = offset;
                self.scale_y = scale;
            }
        }
        let jm = dsp::clamp(io.params[6], 0.0, 2.0);
        self.jump_mode = if jm > 1.5 {
            JumpMode::TrackHold
        } else if jm > 0.5 {
            JumpMode::SampleHold
        } else {
            JumpMode::Jump
        };
    }
    fn process_always(&mut self, _ctx: &Ctx, io: &mut ModuleIo, _args: &ProcessArgs) {
        io.lights[0] = (self.jump_mode == JumpMode::Jump) as u8 as f32;
        io.lights[1] = (self.jump_mode == JumpMode::SampleHold) as u8 as f32;
        io.lights[2] = (self.jump_mode == JumpMode::TrackHold) as u8 as f32;
    }
    fn process_all(&mut self, _ctx: &Ctx, io: &mut ModuleIo, _args: &ProcessArgs) {
        if let Some((x, y)) = self.jump_to.take() {
            self.last_out_x = x;
            self.walk_x.tell(x);
            self.last_out_y = y;
            self.walk_y.tell(y);
        }
        let triggered = self.jump_trigger.process(io.inputs[6].voltage(0));
        let mut out_x = self.walk_x.next();
        let mut out_y = self.walk_y.next();
        match self.jump_mode {
            JumpMode::Jump => {
                if triggered {
                    self.walk_x.jump();
                    self.walk_y.jump();
                }
            }
            JumpMode::TrackHold => {
                if self.jump_trigger.is_high() {
                    self.last_out_x = out_x;
                    self.last_out_y = out_y;
                } else {
                    out_x = self.last_out_x;
                    out_y = self.last_out_y;
                }
            }
            JumpMode::SampleHold => {
                if triggered {
                    self.last_out_x = out_x;
                    self.last_out_y = out_y;
                } else {
                    out_x = self.last_out_x;
                    out_y = self.last_out_y;
                }
            }
        }
        out_x = self.slew_x.next(out_x);
        out_x *= self.scale_x;
        out_x += self.offset_x;
        io.outputs[0].set_voltage(out_x, 0);
        out_y = self.slew_y.next(out_y);
        out_y *= self.scale_y;
        out_y += self.offset_y;
        io.outputs[1].set_voltage(out_y, 0);
        if io.outputs[2].is_connected() {
            io.outputs[2].set_voltage(libm::sqrtf(out_x * out_x + out_y * out_y) * 0.707107, 0);
        }
        if self.history_step == 0 {
            self.history.pop_front();
            self.history.push_back((out_x, out_y));
        }
        self.history_step += 1;
        self.history_step %= self.history_steps.max(1);
    }
    #[cfg(feature = "std")]
    fn save(&self, root: &mut JMap) {
        root.insert("zoom_out".into(), self.zoom_out.into());
        root.insert("grid".into(), self.draw_grid.into());
        root.insert("color".into(), self.trace_color.into());
    }
    #[cfg(feature = "std")]
    fn load(&mut self, _io: &mut ModuleIo, root: &serde_json::Value) {
        if let Some(v) = root.get("zoom_out") {
            self.zoom_out = v.as_bool() == Some(true);
        }
        if let Some(v) = root.get("grid") {
            self.draw_grid = v.as_bool() == Some(true);
        }
        if let Some(v) = root.get("color") {
            self.trace_color = dsp::json::int(v);
        }
    }
}

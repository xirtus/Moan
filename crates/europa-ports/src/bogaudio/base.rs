// SPDX-License-Identifier: GPL-3.0-or-later
//! Bogaudio's `BGModule` frame: modulation every ~2.5 ms, per-channel engines added and removed
//! as polyphony changes. Port of `src/module.cpp` (Copyright (C) 2021 Matt Demanett,
//! GPL-3.0-or-later).

use crate::dsp::digital::SchmittTrigger;
use crate::rack::{ModuleIo, ModuleSpec, ProcessArgs, RackModule};

pub const MAX_CHANNELS: usize = 16;

#[derive(Clone, Copy, Debug)]
pub struct Ctx {
    pub channels: usize,
    pub inverse_channels: f32,
    pub sample_rate: f32,
}

#[allow(unused_variables)]
pub trait BgImpl: Send {
    fn spec(&self) -> &'static ModuleSpec;
    fn reset(&mut self, ctx: &Ctx, io: &mut ModuleIo) {}
    fn sample_rate_change(&mut self, ctx: &Ctx, io: &mut ModuleIo) {}
    fn active(&self, io: &ModuleIo) -> bool {
        true
    }
    fn channels(&self, io: &ModuleIo) -> usize {
        1
    }
    fn channels_changed(&mut self, ctx: &Ctx, io: &mut ModuleIo, before: usize, after: usize) {}
    fn add_channel(&mut self, ctx: &Ctx, io: &mut ModuleIo, c: usize) {}
    fn remove_channel(&mut self, ctx: &Ctx, io: &mut ModuleIo, c: usize) {}
    fn modulate_always(&mut self, ctx: &Ctx, io: &mut ModuleIo) {}
    fn process_always(&mut self, ctx: &Ctx, io: &mut ModuleIo, args: &ProcessArgs) {}
    fn modulate(&mut self, ctx: &Ctx, io: &mut ModuleIo) {}
    fn modulate_channel(&mut self, ctx: &Ctx, io: &mut ModuleIo, c: usize) {}
    fn process_all(&mut self, ctx: &Ctx, io: &mut ModuleIo, args: &ProcessArgs) {}
    fn process_channel(&mut self, ctx: &Ctx, io: &mut ModuleIo, args: &ProcessArgs, c: usize) {}
    fn post_process(&mut self, ctx: &Ctx, io: &mut ModuleIo, args: &ProcessArgs) {}
    fn post_process_always(&mut self, ctx: &Ctx, io: &mut ModuleIo, args: &ProcessArgs) {}
    #[cfg(feature = "std")]
    fn save(&self, root: &mut serde_json::Map<alloc::string::String, serde_json::Value>) {}
    #[cfg(feature = "std")]
    fn load(&mut self, io: &mut ModuleIo, root: &serde_json::Value) {}
    fn bypass_routes(&self) -> &'static [(usize, usize)] {
        &[]
    }
    fn params_prelude(&mut self, io: &mut ModuleIo) {}
}

/// Wraps a [`BgImpl`] with `BGModule::process`.
pub struct Bg<M: BgImpl> {
    pub m: M,
    pub ctx: Ctx,
    modulation_steps: i32,
    steps: i32,
    initialized: bool,
    pending_src: bool,
}

impl<M: BgImpl + Default> Default for Bg<M> {
    fn default() -> Self {
        Bg { m: M::default(), ctx: Ctx { channels: 0, inverse_channels: 0.0, sample_rate: 48000.0 }, modulation_steps: 100, steps: -1, initialized: false, pending_src: false }
    }
}

impl<M: BgImpl> Bg<M> {
    fn on_reset(&mut self, io: &mut ModuleIo) {
        self.steps = self.modulation_steps;
        self.m.reset(&self.ctx, io);
    }
    fn on_sample_rate_change(&mut self, io: &mut ModuleIo) {
        self.modulation_steps = crate::bogaudio::dsp::f2i32(self.ctx.sample_rate * (2.5 / 1000.0));
        self.steps = self.modulation_steps;
        self.m.sample_rate_change(&self.ctx, io);
    }
}

impl<M: BgImpl> RackModule for Bg<M> {
    fn spec(&self) -> &'static ModuleSpec {
        self.m.spec()
    }
    fn on_sample_rate_change(&mut self, sample_rate: f32) {
        // Rack sends this before the first process; engines are added lazily, so no io is
        // needed (channels are 0 until the first modulation).
        self.ctx.sample_rate = sample_rate;
        self.modulation_steps = crate::bogaudio::dsp::f2i32(sample_rate * (2.5 / 1000.0));
        self.steps = self.modulation_steps;
        if self.initialized {
            self.pending_src = true;
        }
    }
    fn on_reset(&mut self, io: &mut ModuleIo) {
        self.on_reset(io);
    }
    fn process(&mut self, io: &mut ModuleIo, args: &ProcessArgs) {
        if self.pending_src {
            self.pending_src = false;
            self.m.sample_rate_change(&self.ctx, io);
        }
        if !self.initialized {
            self.initialized = true;
            self.on_reset(io);
            self.on_sample_rate_change(io);
        }
        let mut modulate_now = false;
        self.steps += 1;
        if self.steps >= self.modulation_steps {
            self.steps = 0;
            modulate_now = true;
            self.m.modulate_always(&self.ctx, io);
        }
        self.m.process_always(&self.ctx, io, args);
        if self.m.active(io) {
            if modulate_now {
                let mut before = self.ctx.channels;
                let now = self.m.channels(io).max(1);
                if before != now {
                    self.ctx.channels = now;
                    self.ctx.inverse_channels = 1.0 / now as f32;
                    self.m.channels_changed(&self.ctx, io, before, now);
                    if before < now {
                        while before < now {
                            self.m.add_channel(&self.ctx, io, before);
                            before += 1;
                        }
                    } else {
                        while now < before {
                            self.m.remove_channel(&self.ctx, io, before - 1);
                            before -= 1;
                        }
                    }
                }
                self.m.modulate(&self.ctx, io);
                for c in 0..self.ctx.channels {
                    self.m.modulate_channel(&self.ctx, io, c);
                }
            }
            self.m.process_all(&self.ctx, io, args);
            for c in 0..self.ctx.channels {
                self.m.process_channel(&self.ctx, io, args, c);
            }
            self.m.post_process(&self.ctx, io, args);
        }
        self.m.post_process_always(&self.ctx, io, args);
    }
    #[cfg(feature = "std")]
    fn data_from_json(&mut self, io: &mut ModuleIo, j: &serde_json::Value) {
        self.m.load(io, j);
    }
    #[cfg(feature = "std")]
    fn data_to_json(&self) -> Option<serde_json::Value> {
        let mut root = serde_json::Map::new();
        self.m.save(&mut root);
        Some(serde_json::Value::Object(root))
    }
    fn bypass_routes(&self) -> &'static [(usize, usize)] {
        self.m.bypass_routes()
    }
    fn params_from_json_prelude(&mut self, io: &mut ModuleIo) {
        self.m.params_prelude(io);
    }
}

/// Bogaudio `Trigger` (Schmitt, 0.1 / 1 V by default).
#[derive(Clone, Copy, Debug)]
pub struct Trigger {
    st: SchmittTrigger,
    high: f32,
    low: f32,
}

impl Default for Trigger {
    fn default() -> Self {
        Trigger { st: SchmittTrigger::default(), high: 1.0, low: 0.1 }
    }
}

impl Trigger {
    pub fn new(high: f32, low: f32) -> Self {
        Trigger { st: SchmittTrigger::default(), high, low }
    }
    #[inline]
    pub fn process(&mut self, x: f32) -> bool {
        self.st.process_th(x, self.low, self.high)
    }
    pub fn is_high(&self) -> bool {
        self.st.is_high()
    }
    pub fn reset(&mut self) {
        self.st.reset();
    }
}

/// Bogaudio `NegativeTrigger`.
#[derive(Clone, Copy, Debug)]
pub struct NegativeTrigger(Trigger);

impl Default for NegativeTrigger {
    fn default() -> Self {
        NegativeTrigger(Trigger::new(1.0, 0.1))
    }
}

impl NegativeTrigger {
    pub fn process(&mut self, x: f32) -> bool {
        self.0.process(-x)
    }
    pub fn is_high(&self) -> bool {
        self.0.is_high()
    }
    pub fn reset(&mut self) {
        self.0.reset();
    }
}

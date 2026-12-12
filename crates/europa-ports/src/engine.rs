// SPDX-License-Identifier: GPL-3.0-or-later
//! Patch engine with the exact frame timing of Cardinal (DISTRHO, GPL-3.0-or-later) or of
//! VCV Rack 2 (GPL-3.0-or-later), so imported patches sound as they do upstream.
//!
//! - [`Timing::Cardinal`]: terminal (host) inputs, then each module in patch order with its
//!   output cables copied right after it runs (cables to later modules have no delay, cables to
//!   earlier ones one sample), then terminal (host) outputs. One cable per input.
//! - [`Timing::Rack`]: every module runs, then every cable copies (one-sample delay on all
//!   cables); several cables into one input are summed ("stacked"), non-finite values become 0.

use alloc::boxed::Box;
use alloc::string::String;
use alloc::vec::Vec;

use crate::host::HostBlock;
use crate::rack::{ModuleIo, ProcessArgs, RackModule, PORT_MAX_CHANNELS};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Timing {
    #[default]
    Cardinal,
    Rack,
}

pub struct Slot {
    /// Upstream-style 53-bit module id (kept from imported patches).
    pub id: i64,
    pub module: Box<dyn RackModule>,
    pub io: ModuleIo,
    pub bypassed: bool,
    /// Editor position in (hp, row), from the patch.
    pub pos: (i32, i32),
    terminal: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Cable {
    pub id: i64,
    pub out_slot: usize,
    pub out_port: usize,
    pub in_slot: usize,
    pub in_port: usize,
    pub color: String,
}

pub struct Engine {
    pub slots: Vec<Slot>,
    cables: Vec<Cable>,
    /// Per slot, per output port: indices into `cables`.
    out_cables: Vec<Vec<Vec<usize>>>,
    pub timing: Timing,
    pub args: ProcessArgs,
    next_id: i64,
}

impl Engine {
    pub fn new(sample_rate: f32, timing: Timing) -> Self {
        Engine { slots: Vec::new(), cables: Vec::new(), out_cables: Vec::new(), timing, args: ProcessArgs::new(sample_rate), next_id: 1 }
    }

    pub fn cables(&self) -> &[Cable] {
        &self.cables
    }

    pub fn set_sample_rate(&mut self, sample_rate: f32) {
        self.args.sample_rate = sample_rate;
        self.args.sample_time = 1.0 / sample_rate;
        for s in &mut self.slots {
            s.module.on_sample_rate_change(sample_rate);
        }
    }

    fn fresh_id(&mut self, wanted: Option<i64>, taken: impl Fn(&Self, i64) -> bool) -> i64 {
        if let Some(id) = wanted {
            if id >= 0 && !taken(self, id) {
                self.next_id = self.next_id.max(id + 1);
                return id;
            }
        }
        while taken(self, self.next_id) {
            self.next_id += 1;
        }
        self.next_id += 1;
        self.next_id - 1
    }

    /// Add a module (already configured, e.g. by the importer). Fires the sample-rate event,
    /// as Rack's `addModule` does.
    pub fn add_module(&mut self, mut module: Box<dyn RackModule>, io: Option<ModuleIo>, id: Option<i64>) -> usize {
        let id = self.fresh_id(id, |e, i| e.slots.iter().any(|s| s.id == i));
        let io = io.unwrap_or_else(|| ModuleIo::new(module.spec()));
        module.on_sample_rate_change(self.args.sample_rate);
        let terminal = module.is_terminal();
        self.out_cables.push(alloc::vec![Vec::new(); io.outputs.len()]);
        self.slots.push(Slot { id, module, io, bypassed: false, pos: (0, 0), terminal });
        self.slots.len() - 1
    }

    pub fn slot_by_id(&self, id: i64) -> Option<usize> {
        self.slots.iter().position(|s| s.id == id)
    }

    /// Connect with Rack's rules: a newly connected port starts at 1 channel. In Cardinal timing an
    /// input takes one cable only.
    pub fn add_cable(&mut self, out_slot: usize, out_port: usize, in_slot: usize, in_port: usize, color: &str, id: Option<i64>) -> Option<i64> {
        let valid = self.slots.get(out_slot).is_some_and(|s| out_port < s.io.outputs.len())
            && self.slots.get(in_slot).is_some_and(|s| in_port < s.io.inputs.len());
        if !valid {
            return None;
        }
        let in_was = self.cables.iter().any(|c| c.in_slot == in_slot && c.in_port == in_port);
        if in_was && self.timing == Timing::Cardinal {
            return None;
        }
        let out_was = !self.out_cables[out_slot][out_port].is_empty();
        let id = self.fresh_id(id, |e, i| e.cables.iter().any(|c| c.id == i));
        self.cables.push(Cable { id, out_slot, out_port, in_slot, in_port, color: color.into() });
        if self.timing == Timing::Rack {
            // Rack sorts by input so stacked cables are grouped.
            self.cables.sort_by_key(|c| (c.in_slot, c.in_port));
        }
        self.rebuild_out_cables();
        if !in_was {
            self.slots[in_slot].io.inputs[in_port].channels = 1;
        }
        if !out_was {
            self.slots[out_slot].io.outputs[out_port].channels = 1;
        }
        Some(id)
    }

    pub fn remove_cable(&mut self, id: i64) -> bool {
        let Some(i) = self.cables.iter().position(|c| c.id == id) else { return false };
        let c = self.cables.remove(i);
        self.rebuild_out_cables();
        if !self.cables.iter().any(|x| x.in_slot == c.in_slot && x.in_port == c.in_port) {
            let p = &mut self.slots[c.in_slot].io.inputs[c.in_port];
            p.channels = 0;
            p.voltages = [0.0; PORT_MAX_CHANNELS];
        }
        if self.out_cables[c.out_slot][c.out_port].is_empty() {
            let p = &mut self.slots[c.out_slot].io.outputs[c.out_port];
            p.channels = 0;
            p.voltages = [0.0; PORT_MAX_CHANNELS];
        }
        true
    }

    /// Remove a module and its cables (Rack `Engine::removeModule`); later slots shift down.
    pub fn remove_module(&mut self, slot: usize) -> Option<Box<dyn RackModule>> {
        if slot >= self.slots.len() {
            return None;
        }
        let ids: Vec<i64> = self.cables.iter().filter(|c| c.in_slot == slot || c.out_slot == slot).map(|c| c.id).collect();
        for id in ids {
            self.remove_cable(id);
        }
        let s = self.slots.remove(slot);
        self.out_cables.remove(slot);
        for c in self.cables.iter_mut() {
            if c.in_slot > slot {
                c.in_slot -= 1;
            }
            if c.out_slot > slot {
                c.out_slot -= 1;
            }
        }
        self.rebuild_out_cables();
        Some(s.module)
    }

    fn rebuild_out_cables(&mut self) {
        for v in self.out_cables.iter_mut().flatten() {
            v.clear();
        }
        for (i, c) in self.cables.iter().enumerate() {
            self.out_cables[c.out_slot][c.out_port].push(i);
        }
    }

    /// Rack `Engine::bypassModule`: outputs are cleared to 0 V (1 channel if connected).
    pub fn set_bypassed(&mut self, slot: usize, bypassed: bool) {
        let s = &mut self.slots[slot];
        if s.bypassed == bypassed {
            return;
        }
        for o in &mut s.io.outputs {
            o.set_channels(0);
        }
        s.bypassed = bypassed;
    }

    fn process_slot(slot: &mut Slot, args: &ProcessArgs) {
        if !slot.bypassed {
            slot.module.process(&mut slot.io, args);
        } else {
            // Rack `Module::processBypass`
            for &(i, o) in slot.module.bypass_routes() {
                let input = slot.io.inputs[i];
                let ch = input.channels();
                let out = &mut slot.io.outputs[o];
                out.voltages[..ch].copy_from_slice(&input.voltages[..ch]);
                out.set_channels(ch);
            }
        }
    }

    /// Cardinal `Cable_step`.
    fn cable_step(slots: &mut [Slot], c: &Cable) {
        let src = slots[c.out_slot].io.outputs[c.out_port];
        let dst = &mut slots[c.in_slot].io.inputs[c.in_port];
        let ch = src.channels as usize;
        dst.voltages[..ch].copy_from_slice(&src.voltages[..ch]);
        for v in dst.voltages[ch..(dst.channels as usize).max(ch)].iter_mut() {
            *v = 0.0;
        }
        dst.channels = src.channels;
    }

    fn step_out_cables(&mut self, slot: usize) {
        for p in 0..self.out_cables[slot].len() {
            for k in 0..self.out_cables[slot][p].len() {
                let ci = self.out_cables[slot][p][k];
                Self::cable_step(&mut self.slots, &self.cables[ci]);
            }
        }
    }

    /// Rack `Engine_stepFrameCables`.
    fn step_cables_rack(&mut self) {
        let fin = |x: f32| if x.is_finite() { x } else { 0.0 };
        let mut first = 0;
        while first < self.cables.len() {
            let (is, ip) = (self.cables[first].in_slot, self.cables[first].in_port);
            let mut end = first + 1;
            while end < self.cables.len() && self.cables[end].in_slot == is && self.cables[end].in_port == ip {
                end += 1;
            }
            if end - first == 1 {
                let c = &self.cables[first];
                let src = self.slots[c.out_slot].io.outputs[c.out_port];
                let dst = &mut self.slots[is].io.inputs[ip];
                let ch = src.channels as usize;
                for k in 0..ch {
                    dst.voltages[k] = fin(src.voltages[k]);
                }
                for k in ch..(dst.channels as usize).max(ch) {
                    dst.voltages[k] = 0.0;
                }
                dst.channels = src.channels;
            } else {
                let ch = (first..end).map(|k| { let c = &self.cables[k]; self.slots[c.out_slot].io.outputs[c.out_port].channels }).max().unwrap_or(0);
                let old = self.slots[is].io.inputs[ip].channels;
                let mut acc = [0.0f32; PORT_MAX_CHANNELS];
                for k in first..end {
                    let c = &self.cables[k];
                    let src = &self.slots[c.out_slot].io.outputs[c.out_port];
                    if src.channels == 1 {
                        let v = fin(src.voltages[0]);
                        for a in acc.iter_mut().take(ch as usize) {
                            *a += v;
                        }
                    } else {
                        for j in 0..src.channels as usize {
                            acc[j] += fin(src.voltages[j]);
                        }
                    }
                }
                let dst = &mut self.slots[is].io.inputs[ip];
                let n = (ch.max(old)) as usize;
                dst.voltages[..n].copy_from_slice(&acc[..n]);
                dst.channels = ch;
            }
            first = end;
        }
    }

    /// One sample frame. `host` carries host audio/MIDI/transport for terminal modules; `k` is
    /// the frame's index within `host`'s block.
    pub fn step(&mut self, host: &mut HostBlock, k: usize) {
        let args = self.args;
        match self.timing {
            Timing::Cardinal => {
                for i in 0..self.slots.len() {
                    if self.slots[i].terminal {
                        self.param_map(i, host, k);
                        let s = &mut self.slots[i];
                        s.module.process_terminal_input(&mut s.io, &args, host, k, s.bypassed);
                        self.step_out_cables(i);
                    }
                }
                for i in 0..self.slots.len() {
                    if !self.slots[i].terminal {
                        // Non-terminal mappers (e.g. Console Macro Panel) write params from
                        // their own process() upstream; run their mapping right before it.
                        self.param_map(i, host, k);
                        Self::process_slot(&mut self.slots[i], &args);
                        self.step_out_cables(i);
                    }
                }
                for s in self.slots.iter_mut().filter(|s| s.terminal) {
                    s.module.process_terminal_output(&mut s.io, &args, host, k, s.bypassed);
                }
            }
            Timing::Rack => {
                for i in 0..self.slots.len() {
                    self.param_map(i, host, k);
                    let s = &mut self.slots[i];
                    if s.terminal {
                        s.module.process_terminal_input(&mut s.io, &args, host, k, s.bypassed);
                        s.module.process_terminal_output(&mut s.io, &args, host, k, s.bypassed);
                    } else {
                        Self::process_slot(s, &args);
                    }
                }
                self.step_cables_rack();
            }
        }
        self.args.frame += 1;
    }

    fn param_map(&mut self, i: usize, host: &HostBlock, k: usize) {
        if !self.slots[i].module.uses_param_map() {
            return;
        }
        let args = self.args;
        let (before, rest) = self.slots.split_at_mut(i);
        let (cur, after) = rest.split_first_mut().unwrap();
        let mut access = SlotParams { before, after };
        cur.module.process_param_map(&mut cur.io, &args, host, k, cur.bypassed, &mut access);
    }

    /// Run a whole host block (`host.frames` samples).
    pub fn process_block(&mut self, host: &mut HostBlock) {
        host.begin_block();
        for k in 0..host.frames {
            self.step(host, k);
            host.advance_frame();
        }
    }
}

struct SlotParams<'a> {
    before: &'a mut [Slot],
    after: &'a mut [Slot],
}

impl SlotParams<'_> {
    fn find(&self, id: i64) -> Option<&Slot> {
        self.before.iter().chain(self.after.iter()).find(|s| s.id == id)
    }
}

impl crate::rack::ParamAccess for SlotParams<'_> {
    fn param(&self, module_id: i64, param_id: usize) -> Option<(&'static crate::rack::ParamSpec, f32)> {
        let s = self.find(module_id)?;
        let spec = s.module.spec().params.get(param_id)?;
        Some((spec, *s.io.params.get(param_id)?))
    }
    fn set_param(&mut self, module_id: i64, param_id: usize, value: f32) {
        if let Some(s) = self.before.iter_mut().chain(self.after.iter_mut()).find(|s| s.id == module_id) {
            if let Some(p) = s.io.params.get_mut(param_id) {
                *p = value;
            }
        }
    }
}

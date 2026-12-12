// SPDX-License-Identifier: GPL-3.0-or-later
//! Host mapping terminal modules: host parameter → module param, MIDI CC → module param, and
//! host CV ports.
//!
//! Ported from Cardinal's HostParameters-Map, HostMIDI-Map and HostCV (plugins/Cardinal/src,
//! Copyright (C) 2021-2024 Filipe Coelho <falktx@falktx.com>, GPL-3.0-or-later; MIDI-Map adapted
//! by Cardinal from VCV Rack Core, Copyright (C) VCV). Renamed for EuropaRack.

use alloc::vec::Vec;

use crate::dsp::digital::ClockDivider;
use crate::dsp::filter::ExponentialFilter;
use crate::host::{HostBlock, HOST_PARAMETERS};
use crate::rack::{param_from_scaled, param_is_bounded, param_scaled_value, ModuleIo, ModuleSpec, Origin, ParamAccess, ParamSpec, ProcessArgs, RackModule};

#[inline]
fn d_is_equal(a: f32, b: f32) -> bool {
    libm::fabsf(a - b) < f32::EPSILON
}

/// A Rack `ParamHandle`: which module's which param (module id -1 = unmapped).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct ParamHandle {
    pub module_id: i64,
    pub param_id: usize,
}

impl Default for ParamHandle {
    fn default() -> Self {
        ParamHandle { module_id: -1, param_id: 0 }
    }
}

/// Mapped param → (spec, value) when it exists and is bounded.
fn target(access: &dyn ParamAccess, h: &ParamHandle) -> Option<(&'static ParamSpec, f32)> {
    if h.module_id < 0 {
        return None;
    }
    let (spec, v) = access.param(h.module_id, h.param_id)?;
    if !param_is_bounded(spec) {
        return None;
    }
    Some((spec, v))
}

// ------------------------------------------------------------------------------------------------
// Host parameters → module params

pub const MAX_MAPPED_PARAMS: usize = 64;

pub static PARAMS_MAP_SPEC: ModuleSpec = ModuleSpec {
    id: "europa.host.paramsmap",
    name: "Host Macro Map",
    family: "Host",
    description: "Maps Moan's automatable macros straight onto any knob in the patch",
    tags: &["host", "mapping", "automation"],
    hp: 11,
    params: &[],
    inputs: &[],
    outputs: &[],
    lights: 0,
    origin: Origin { plugin: "Cardinal", model: "HostParametersMap", license: "GPL-3.0-or-later", copyright: "Copyright (C) 2021-2024 Filipe Coelho" },
};

#[derive(Clone, Copy, Debug)]
pub struct HostParameterMapping {
    /// Host macro index, 255 = none.
    pub host_param_id: u8,
    pub inverted: bool,
    pub smooth: bool,
    pub handle: ParamHandle,
}

impl Default for HostParameterMapping {
    fn default() -> Self {
        HostParameterMapping { host_param_id: u8::MAX, inverted: false, smooth: true, handle: ParamHandle::default() }
    }
}

pub struct HostParamsMap {
    pub mappings: [HostParameterMapping; MAX_MAPPED_PARAMS],
    value_filters: [ExponentialFilter; MAX_MAPPED_PARAMS],
    filter_initialized: [bool; MAX_MAPPED_PARAMS],
    value_reached: [bool; MAX_MAPPED_PARAMS],
    pub num_mapped: u8,
    parameters_changed: [bool; HOST_PARAMETERS],
    parameter_values: [f32; HOST_PARAMETERS],
    first_run: bool,
    last_process_counter: u32,
}

impl Default for HostParamsMap {
    fn default() -> Self {
        let mut f = ExponentialFilter::default();
        f.set_tau(1.0 / 30.0);
        HostParamsMap {
            mappings: [HostParameterMapping::default(); MAX_MAPPED_PARAMS],
            value_filters: [f; MAX_MAPPED_PARAMS],
            filter_initialized: [false; MAX_MAPPED_PARAMS],
            value_reached: [false; MAX_MAPPED_PARAMS],
            num_mapped: 1,
            parameters_changed: [false; HOST_PARAMETERS],
            // Upstream copies the host's current values at construction; the first block after
            // load therefore sees no change.
            parameter_values: [0.0; HOST_PARAMETERS],
            first_run: true,
            last_process_counter: 0,
        }
    }
}

impl HostParamsMap {
    fn clear_maps(&mut self) {
        for id in 0..MAX_MAPPED_PARAMS {
            self.mappings[id].handle = ParamHandle::default();
            self.value_reached[id] = false;
            self.value_filters[id].reset();
            self.mappings[id].host_param_id = u8::MAX;
        }
        self.first_run = true;
        self.parameters_changed = [false; HOST_PARAMETERS];
    }
    /// Map slot `id` (UI "learn").
    pub fn learn(&mut self, id: usize, host_param: u8, module_id: i64, param_id: usize) {
        self.filter_initialized[id] = false;
        self.value_filters[id].reset();
        self.value_reached[id] = true;
        self.mappings[id].host_param_id = host_param;
        self.mappings[id].handle = ParamHandle { module_id, param_id };
        self.update_map_len();
    }
    pub fn clear_map(&mut self, id: usize) {
        self.mappings[id].host_param_id = u8::MAX;
        self.mappings[id].handle = ParamHandle::default();
        self.update_map_len();
    }
    fn update_map_len(&mut self) {
        let mut id = MAX_MAPPED_PARAMS as i32;
        loop {
            id -= 1;
            if id < 0 || self.mappings[id as usize].handle.module_id >= 0 {
                break;
            }
        }
        let mut n = (id + 1) as usize;
        if n < MAX_MAPPED_PARAMS {
            n += 1;
        }
        self.num_mapped = n as u8;
    }
}

impl RackModule for HostParamsMap {
    fn spec(&self) -> &'static ModuleSpec {
        &PARAMS_MAP_SPEC
    }
    fn process(&mut self, _io: &mut ModuleIo, _args: &ProcessArgs) {}
    fn is_terminal(&self) -> bool {
        true
    }
    fn uses_param_map(&self) -> bool {
        true
    }
    fn mapped_params(&self) -> Vec<(i64, usize)> {
        self.mappings[..self.num_mapped as usize].iter().filter(|m| m.handle.module_id >= 0).map(|m| (m.handle.module_id, m.handle.param_id)).collect()
    }
    fn on_reset(&mut self, _io: &mut ModuleIo) {
        self.last_process_counter = 0;
        self.clear_maps();
        self.num_mapped = 1;
    }
    fn process_param_map(&mut self, _io: &mut ModuleIo, args: &ProcessArgs, host: &HostBlock, _k: usize, bypassed: bool, access: &mut dyn ParamAccess) {
        if self.last_process_counter == host.process_counter {
            return;
        }
        self.last_process_counter = host.process_counter;
        if bypassed {
            return;
        }
        for i in 0..HOST_PARAMETERS {
            if d_is_equal(host.parameters[i], self.parameter_values[i]) {
                continue;
            }
            self.parameter_values[i] = host.parameters[i];
            self.parameters_changed[i] = true;
        }
        for id in 0..self.num_mapped as usize {
            let m = self.mappings[id];
            let Some((spec, v)) = target(access, &m.handle) else { continue };
            let hp = m.host_param_id as usize;
            if hp >= HOST_PARAMETERS {
                continue;
            }
            if !self.filter_initialized[id] {
                self.value_filters[id].out = param_scaled_value(spec, v);
                self.filter_initialized[id] = true;
                continue;
            }
            if self.parameters_changed[hp] && !self.first_run {
                self.value_reached[id] = false;
            } else if self.value_reached[id] {
                continue;
            }
            let value = 0.1 * if m.inverted { 10.0 - self.parameter_values[hp] } else { self.parameter_values[hp] };
            let f = &mut self.value_filters[id];
            if m.smooth && libm::fabsf(f.out - value) < 1.0 {
                if d_is_equal(f.process(args.sample_time * host.frames as f32, value), value) {
                    self.value_reached[id] = true;
                    continue;
                }
            } else {
                if d_is_equal(f.out, value) {
                    self.value_reached[id] = true;
                    continue;
                }
                f.out = value;
            }
            access.set_param(m.handle.module_id, m.handle.param_id, param_from_scaled(spec, f.out));
        }
        self.first_run = false;
        self.parameters_changed = [false; HOST_PARAMETERS];
    }
    #[cfg(feature = "std")]
    fn data_to_json(&self) -> Option<serde_json::Value> {
        let maps: Vec<serde_json::Value> = self.mappings[..self.num_mapped as usize]
            .iter()
            .map(|m| {
                serde_json::json!({
                    "hostParamId": m.host_param_id,
                    "inverted": m.inverted,
                    "smooth": m.smooth,
                    "moduleId": m.handle.module_id,
                    "paramId": m.handle.param_id,
                })
            })
            .collect();
        Some(serde_json::json!({ "maps": maps }))
    }
    #[cfg(feature = "std")]
    fn data_from_json(&mut self, _io: &mut ModuleIo, j: &serde_json::Value) {
        self.clear_maps();
        if let Some(maps) = j.get("maps").and_then(|m| m.as_array()) {
            for (id, m) in maps.iter().enumerate() {
                if id >= MAX_MAPPED_PARAMS {
                    break;
                }
                let (Some(hp), Some(inv), Some(sm), Some(mid), Some(pid)) = (m.get("hostParamId"), m.get("inverted"), m.get("smooth"), m.get("moduleId"), m.get("paramId")) else { continue };
                self.filter_initialized[id] = false;
                self.value_reached[id] = true;
                self.value_filters[id].reset();
                self.mappings[id].host_param_id = hp.as_i64().unwrap_or(255) as u8;
                self.mappings[id].inverted = inv.as_bool() == Some(true);
                self.mappings[id].smooth = sm.as_bool() == Some(true);
                let mid = mid.as_i64().unwrap_or(-1);
                let pid = pid.as_i64().unwrap_or(0);
                self.mappings[id].handle = if mid >= 0 { ParamHandle { module_id: mid, param_id: pid.max(0) as usize } } else { ParamHandle::default() };
            }
        }
        self.update_map_len();
    }
}

// ------------------------------------------------------------------------------------------------
// MIDI CC → module params

pub const MAX_MIDI_CONTROL: usize = 120;

pub static MIDI_MAP_SPEC: ModuleSpec = ModuleSpec {
    id: "europa.host.midimap",
    name: "MIDI Map",
    family: "Host",
    description: "Learns MIDI CCs from Moan's MIDI input and maps them onto knobs in the patch",
    tags: &["host", "midi", "mapping"],
    hp: 11,
    params: &[],
    inputs: &[],
    outputs: &[],
    lights: 0,
    origin: Origin { plugin: "Cardinal", model: "HostMIDIMap", license: "GPL-3.0-or-later", copyright: "Copyright (C) 2021-2024 Filipe Coelho; (C) VCV" },
};

pub struct HostMidiMap {
    event_pos: usize,
    event_frame: u32,
    last_process_counter: u32,
    pub channel: u8,
    bypassed: bool,
    pub smooth: bool,
    pub map_len: usize,
    pub ccs: [i32; MAX_MIDI_CONTROL],
    pub handles: [ParamHandle; MAX_MIDI_CONTROL],
    pub learning_id: i32,
    learned_cc: bool,
    learned_param: bool,
    values: [i8; MAX_MIDI_CONTROL],
    value_filters: [ExponentialFilter; MAX_MIDI_CONTROL],
    filter_initialized: [bool; MAX_MIDI_CONTROL],
    divider: ClockDivider,
}

impl Default for HostMidiMap {
    fn default() -> Self {
        let mut f = ExponentialFilter::default();
        f.set_tau(1.0 / 30.0);
        let mut m = HostMidiMap {
            event_pos: 0,
            event_frame: 0,
            last_process_counter: 0,
            channel: 0,
            bypassed: false,
            smooth: true,
            map_len: 0,
            ccs: [-1; MAX_MIDI_CONTROL],
            handles: [ParamHandle::default(); MAX_MIDI_CONTROL],
            learning_id: -1,
            learned_cc: false,
            learned_param: false,
            values: [-1; MAX_MIDI_CONTROL],
            value_filters: [f; MAX_MIDI_CONTROL],
            filter_initialized: [false; MAX_MIDI_CONTROL],
            divider: ClockDivider::new(32),
        };
        m.reset();
        m
    }
}

impl HostMidiMap {
    fn reset(&mut self) {
        self.event_pos = 0;
        self.event_frame = 0;
        self.last_process_counter = 0;
        self.channel = 0;
        self.smooth = true;
        self.learning_id = -1;
        self.learned_cc = false;
        self.learned_param = false;
        self.clear_maps();
        self.map_len = 1;
    }
    fn clear_maps(&mut self) {
        self.learning_id = -1;
        self.learned_cc = false;
        self.learned_param = false;
        for id in 0..MAX_MIDI_CONTROL {
            self.ccs[id] = -1;
            self.values[id] = -1;
            self.handles[id] = ParamHandle::default();
            self.value_filters[id].reset();
        }
    }
    pub fn set_channel(&mut self, channel: u8) {
        self.channel = channel;
        self.values = [-1; MAX_MIDI_CONTROL];
    }
    pub fn clear_map(&mut self, id: usize) {
        self.learning_id = -1;
        self.learned_cc = false;
        self.learned_param = false;
        self.ccs[id] = -1;
        self.values[id] = -1;
        self.handles[id] = ParamHandle::default();
        self.value_filters[id].reset();
        self.update_map_len();
    }
    pub fn enable_learn(&mut self, id: usize) {
        if self.learning_id == id as i32 {
            return;
        }
        self.ccs[id] = -1;
        self.learning_id = id as i32;
        self.learned_cc = false;
        self.learned_param = false;
    }
    pub fn learn_param(&mut self, id: usize, module_id: i64, param_id: usize) {
        self.handles[id] = ParamHandle { module_id, param_id };
        self.learned_param = true;
        self.maybe_commit_learn();
        self.update_map_len();
    }
    fn maybe_commit_learn(&mut self) {
        if self.learning_id < 0 || !self.learned_cc || !self.learned_param {
            return;
        }
        self.learned_cc = false;
        self.learned_param = false;
        loop {
            self.learning_id += 1;
            if self.learning_id >= MAX_MIDI_CONTROL as i32 {
                break;
            }
            let l = self.learning_id as usize;
            if self.ccs[l] < 0 || self.handles[l].module_id < 0 {
                return;
            }
        }
        self.learning_id = -1;
    }
    fn update_map_len(&mut self) {
        let mut id = MAX_MIDI_CONTROL as i32;
        loop {
            id -= 1;
            if id < 0 || self.ccs[id as usize] >= 0 || self.handles[id as usize].module_id >= 0 {
                break;
            }
        }
        self.map_len = (id + 1) as usize;
        if self.map_len < MAX_MIDI_CONTROL {
            self.map_len += 1;
        }
    }
}

impl RackModule for HostMidiMap {
    fn spec(&self) -> &'static ModuleSpec {
        &MIDI_MAP_SPEC
    }
    fn process(&mut self, _io: &mut ModuleIo, _args: &ProcessArgs) {}
    fn is_terminal(&self) -> bool {
        true
    }
    fn uses_param_map(&self) -> bool {
        true
    }
    fn mapped_params(&self) -> Vec<(i64, usize)> {
        self.handles[..self.map_len].iter().filter(|h| h.module_id >= 0).map(|h| (h.module_id, h.param_id)).collect()
    }
    fn on_reset(&mut self, _io: &mut ModuleIo) {
        self.reset();
    }
    fn process_param_map(&mut self, _io: &mut ModuleIo, args: &ProcessArgs, host: &HostBlock, _k: usize, bypassed: bool, access: &mut dyn ParamAccess) {
        if self.last_process_counter != host.process_counter {
            self.bypassed = bypassed;
            self.last_process_counter = host.process_counter;
            self.event_pos = 0;
            self.event_frame = 0;
        }
        if self.bypassed || !self.divider.process() {
            self.event_frame += 1;
            return;
        }
        while let Some(ev) = host.midi_in.get(self.event_pos) {
            if ev.frame > self.event_frame {
                break;
            }
            self.event_pos += 1;
            let data = ev.data;
            if self.channel != 0 && data[0] < 0xF0 && (data[0] & 0x0F) != self.channel - 1 {
                continue;
            }
            if (data[0] & 0xF0) != 0xB0 {
                continue;
            }
            if data[1] as usize >= MAX_MIDI_CONTROL {
                continue;
            }
            let cc = data[1] as usize;
            let value = data[2] as i8;
            if self.learning_id >= 0 && self.values[cc] != value {
                let l = self.learning_id as usize;
                self.ccs[l] = cc as i32;
                // Upstream indexes this flag by CC here (not by map slot).
                self.filter_initialized[cc] = false;
                self.value_filters[l].reset();
                self.learned_cc = true;
                self.maybe_commit_learn();
                self.update_map_len();
            }
            self.values[cc] = value;
        }
        self.event_frame += 1;

        for id in 0..self.map_len {
            let cc = self.ccs[id];
            if cc < 0 {
                continue;
            }
            let h = self.handles[id];
            let Some((spec, v)) = target(access, &h) else { continue };
            if !self.filter_initialized[id] {
                self.value_filters[id].out = param_scaled_value(spec, v);
                self.filter_initialized[id] = true;
                continue;
            }
            let cc = cc as usize;
            if self.values[cc] < 0 {
                continue;
            }
            let value = self.values[cc] as f32 / 127.0;
            let f = &mut self.value_filters[id];
            if self.smooth && libm::fabsf(f.out - value) < 1.0 {
                if d_is_equal(f.process(args.sample_time * self.divider.division as f32, value), value) {
                    self.values[cc] = -1;
                    continue;
                }
            } else {
                if d_is_equal(f.out, value) {
                    self.values[cc] = -1;
                    continue;
                }
                f.out = value;
            }
            access.set_param(h.module_id, h.param_id, param_from_scaled(spec, f.out));
        }
    }
    #[cfg(feature = "std")]
    fn data_to_json(&self) -> Option<serde_json::Value> {
        let maps: Vec<serde_json::Value> = (0..self.map_len)
            .map(|id| serde_json::json!({ "cc": self.ccs[id], "moduleId": self.handles[id].module_id, "paramId": self.handles[id].param_id }))
            .collect();
        Some(serde_json::json!({ "maps": maps, "smooth": self.smooth, "channel": self.channel }))
    }
    #[cfg(feature = "std")]
    fn data_from_json(&mut self, _io: &mut ModuleIo, j: &serde_json::Value) {
        self.clear_maps();
        if let Some(maps) = j.get("maps").and_then(|m| m.as_array()) {
            for (i, m) in maps.iter().enumerate() {
                let (Some(cc), Some(mid), Some(pid)) = (m.get("cc"), m.get("moduleId"), m.get("paramId")) else { continue };
                if i >= MAX_MIDI_CONTROL {
                    continue;
                }
                self.ccs[i] = cc.as_i64().unwrap_or(-1) as i32;
                let mid = mid.as_i64().unwrap_or(-1);
                self.handles[i] = if mid >= 0 { ParamHandle { module_id: mid, param_id: pid.as_i64().unwrap_or(0).max(0) as usize } } else { ParamHandle::default() };
            }
        }
        self.update_map_len();
        if let Some(s) = j.get("smooth") {
            self.smooth = s.as_bool() == Some(true);
        }
        if let Some(c) = j.get("channel") {
            self.channel = c.as_i64().unwrap_or(0) as u8;
        }
    }
}

// ------------------------------------------------------------------------------------------------
// Host CV

pub static CV_SPEC: ModuleSpec = ModuleSpec {
    id: "europa.host.cv",
    name: "Host CV",
    family: "Host",
    description: "Ten CV ports each way between the patch and Moan (for DC-coupled hardware or other plugins)",
    tags: &["host", "cv"],
    hp: 8,
    params: &[
        ParamSpec::switch("Bipolar Inputs 1-5", 0.0, 1.0, 0.0, &["Off", "On"]),
        ParamSpec::switch("Bipolar Inputs 6-10", 0.0, 1.0, 0.0, &["Off", "On"]),
        ParamSpec::switch("Bipolar Outputs 1-5", 0.0, 1.0, 0.0, &["Off", "On"]),
        ParamSpec::switch("Bipolar Outputs 6-10", 0.0, 1.0, 0.0, &["Off", "On"]),
    ],
    inputs: &["CV 1", "CV 2", "CV 3", "CV 4", "CV 5", "CV 6", "CV 7", "CV 8", "CV 9", "CV 10"],
    outputs: &["CV 1", "CV 2", "CV 3", "CV 4", "CV 5", "CV 6", "CV 7", "CV 8", "CV 9", "CV 10"],
    lights: 0,
    origin: Origin { plugin: "Cardinal", model: "HostCV", license: "GPL-3.0-or-later", copyright: "Copyright (C) 2021-2024 Filipe Coelho" },
};

#[derive(Default)]
pub struct HostCv {
    bypassed: bool,
    data_frame: usize,
    last_process_counter: u32,
}

impl RackModule for HostCv {
    fn spec(&self) -> &'static ModuleSpec {
        &CV_SPEC
    }
    fn process(&mut self, _io: &mut ModuleIo, _args: &ProcessArgs) {}
    fn is_terminal(&self) -> bool {
        true
    }
    fn process_terminal_input(&mut self, io: &mut ModuleIo, _args: &ProcessArgs, host: &mut HostBlock, _k: usize, bypassed: bool) {
        if self.last_process_counter != host.process_counter {
            self.bypassed = bypassed;
            self.data_frame = 0;
            self.last_process_counter = host.process_counter;
        }
        let k = self.data_frame;
        if k >= host.frames {
            return;
        }
        if self.bypassed {
            for i in 0..10 {
                io.outputs[i].set_voltage(0.0, 0);
            }
            return;
        }
        if host.cv_in.len() < 10 {
            return;
        }
        let off1 = if io.params[2] > 0.1 { 5.0 } else { 0.0 };
        let off2 = if io.params[3] > 0.1 { 5.0 } else { 0.0 };
        for i in 0..10 {
            let off = if i < 5 { off1 } else { off2 };
            let v = host.cv_in[i].get(k).copied().unwrap_or(0.0);
            io.outputs[i].set_voltage(v - off, 0);
        }
    }
    fn process_terminal_output(&mut self, io: &mut ModuleIo, _args: &ProcessArgs, host: &mut HostBlock, _k: usize, _bypassed: bool) {
        if host.bypassed {
            return;
        }
        let k = self.data_frame;
        self.data_frame += 1;
        if k >= host.frames || self.bypassed || host.cv_out.len() < 10 {
            return;
        }
        let off1 = if io.params[0] > 0.1 { 5.0 } else { 0.0 };
        let off2 = if io.params[1] > 0.1 { 5.0 } else { 0.0 };
        for i in 0..10 {
            let off = if i < 5 { off1 } else { off2 };
            if let Some(s) = host.cv_out[i].get_mut(k) {
                *s += io.inputs[i].voltage(0) + off;
            }
        }
    }
}

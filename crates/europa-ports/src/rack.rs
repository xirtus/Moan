// SPDX-License-Identifier: GPL-3.0-or-later
//! Per-sample module contract with Rack engine semantics.
//!
//! Port behaviour follows VCV Rack's `engine/Port.hpp` (GPL-3.0-or-later, (c) VCV): a port has
//! 0..=16 channels, 0 meaning disconnected; a mono input is broadcast by `poly_voltage`.

use alloc::vec::Vec;

pub const PORT_MAX_CHANNELS: usize = 16;

/// One input or output jack.
#[derive(Clone, Copy, Debug)]
pub struct Port {
    pub voltages: [f32; PORT_MAX_CHANNELS],
    /// 0 = disconnected.
    pub channels: u8,
}

impl Default for Port {
    fn default() -> Self {
        Port { voltages: [0.0; PORT_MAX_CHANNELS], channels: 0 }
    }
}

impl Port {
    #[inline]
    pub fn voltage(&self, c: usize) -> f32 {
        self.voltages[c]
    }
    #[inline]
    pub fn set_voltage(&mut self, v: f32, c: usize) {
        self.voltages[c] = v;
    }
    /// Mono inputs are broadcast to every channel.
    #[inline]
    pub fn poly_voltage(&self, c: usize) -> f32 {
        if self.channels == 1 {
            self.voltages[0]
        } else {
            self.voltages[c]
        }
    }
    #[inline]
    pub fn normal_voltage(&self, normal: f32, c: usize) -> f32 {
        if self.is_connected() {
            self.voltages[c]
        } else {
            normal
        }
    }
    #[inline]
    pub fn normal_poly_voltage(&self, normal: f32, c: usize) -> f32 {
        if self.is_connected() {
            self.poly_voltage(c)
        } else {
            normal
        }
    }
    pub fn voltage_sum(&self) -> f32 {
        self.voltages[..self.channels as usize].iter().sum()
    }
    #[inline]
    pub fn channels(&self) -> usize {
        self.channels as usize
    }
    #[inline]
    pub fn is_connected(&self) -> bool {
        self.channels > 0
    }
    #[inline]
    pub fn is_monophonic(&self) -> bool {
        self.channels == 1
    }
    #[inline]
    pub fn is_polyphonic(&self) -> bool {
        self.channels > 1
    }
    /// Rack `setChannels`: no-op when disconnected, clears channels above `n`, 0 becomes 1.
    pub fn set_channels(&mut self, n: usize) {
        if self.channels == 0 {
            return;
        }
        for c in n..self.channels as usize {
            self.voltages[c] = 0.0;
        }
        self.channels = n.clamp(1, PORT_MAX_CHANNELS) as u8;
    }
}

/// Everything a module reads and writes each sample.
#[derive(Clone, Debug)]
pub struct ModuleIo {
    pub params: Vec<f32>,
    pub inputs: Vec<Port>,
    pub outputs: Vec<Port>,
    /// Light brightness, 0..=1 (UI only).
    pub lights: Vec<f32>,
}

impl ModuleIo {
    pub fn new(info: &ModuleSpec) -> Self {
        ModuleIo {
            params: info.params.iter().map(|p| p.default).collect(),
            inputs: alloc::vec![Port::default(); info.inputs.len()],
            outputs: alloc::vec![Port::default(); info.outputs.len()],
            lights: alloc::vec![0.0; info.lights],
        }
    }
    #[inline]
    pub fn param(&self, i: usize) -> f32 {
        self.params[i]
    }
    /// Rack `Light::setSmoothBrightness`.
    pub fn set_smooth_light(&mut self, i: usize, brightness: f32, delta_time: f32) {
        let b = &mut self.lights[i];
        if brightness < *b {
            *b += (brightness - *b) * 30.0 * delta_time;
        } else {
            *b = brightness;
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct ProcessArgs {
    pub sample_rate: f32,
    pub sample_time: f32,
    pub frame: i64,
}

impl ProcessArgs {
    pub fn new(sample_rate: f32) -> Self {
        ProcessArgs { sample_rate, sample_time: 1.0 / sample_rate, frame: 0 }
    }
}

/// How a parameter is shown: `display = base^value * multiplier + offset` when base != 0,
/// else `value * multiplier + offset` (Rack `ParamQuantity`).
#[derive(Clone, Copy, Debug)]
pub struct ParamSpec {
    pub name: &'static str,
    pub min: f32,
    pub max: f32,
    pub default: f32,
    pub unit: &'static str,
    pub display_base: f32,
    pub display_multiplier: f32,
    pub display_offset: f32,
    /// Integer steps (switches, selectors).
    pub snap: bool,
    /// Labels for switch positions.
    pub labels: &'static [&'static str],
}

impl ParamSpec {
    pub const fn knob(name: &'static str, min: f32, max: f32, default: f32) -> Self {
        ParamSpec {
            name,
            min,
            max,
            default,
            unit: "",
            display_base: 0.0,
            display_multiplier: 1.0,
            display_offset: 0.0,
            snap: false,
            labels: &[],
        }
    }
    pub const fn unit(mut self, unit: &'static str, base: f32, multiplier: f32, offset: f32) -> Self {
        self.unit = unit;
        self.display_base = base;
        self.display_multiplier = multiplier;
        self.display_offset = offset;
        self
    }
    pub const fn switch(name: &'static str, min: f32, max: f32, default: f32, labels: &'static [&'static str]) -> Self {
        let mut p = ParamSpec::knob(name, min, max, default);
        p.snap = true;
        p.labels = labels;
        p
    }
    pub const fn button(name: &'static str) -> Self {
        let mut p = ParamSpec::knob(name, 0.0, 1.0, 0.0);
        p.snap = true;
        p
    }
    pub const fn snapped(mut self) -> Self {
        self.snap = true;
        self
    }
    /// Value as shown to the user.
    pub fn display(&self, v: f32) -> f32 {
        if self.display_base < 0.0 {
            libm::logf(v) / libm::logf(-self.display_base) * self.display_multiplier + self.display_offset
        } else if self.display_base > 0.0 {
            libm::powf(self.display_base, v) * self.display_multiplier + self.display_offset
        } else {
            v * self.display_multiplier + self.display_offset
        }
    }
}

/// Where a port comes from upstream (licence bookkeeping and patch import).
#[derive(Clone, Copy, Debug)]
pub struct Origin {
    /// Upstream plugin slug.
    pub plugin: &'static str,
    /// Upstream module slug.
    pub model: &'static str,
    pub license: &'static str,
    pub copyright: &'static str,
}

/// Static description of a module.
#[derive(Clone, Copy, Debug)]
pub struct ModuleSpec {
    /// Our stable id, e.g. `"europa.core.vco"`.
    pub id: &'static str,
    /// Our display name.
    pub name: &'static str,
    /// EuropaRack family the module belongs to.
    pub family: &'static str,
    pub description: &'static str,
    pub tags: &'static [&'static str],
    pub hp: u8,
    pub params: &'static [ParamSpec],
    pub inputs: &'static [&'static str],
    pub outputs: &'static [&'static str],
    pub lights: usize,
    pub origin: Origin,
}

/// A ported module. `process` runs once per sample, exactly like Rack's `Module::process`.
pub trait RackModule: Send {
    fn spec(&self) -> &'static ModuleSpec;
    fn process(&mut self, io: &mut ModuleIo, args: &ProcessArgs);
    fn on_sample_rate_change(&mut self, _sample_rate: f32) {}
    fn on_reset(&mut self, _io: &mut ModuleIo) {}
    /// Upstream `dataFromJson`: module state saved in patches.
    #[cfg(feature = "std")]
    fn data_from_json(&mut self, _io: &mut ModuleIo, _json: &serde_json::Value) {}
    /// Upstream `dataToJson`.
    #[cfg(feature = "std")]
    fn data_to_json(&self) -> Option<serde_json::Value> {
        None
    }
    /// Upstream `onAdd` reading the module's patch storage folder (e.g. a user wavetable).
    #[cfg(feature = "std")]
    fn on_patch_storage(&mut self, _io: &mut ModuleIo, _file: &dyn Fn(&str) -> Option<Vec<u8>>) {}
    /// Runs before a saved patch's params are applied (upstream `paramsFromJson` overrides
    /// that give params missing from old patches a legacy value).
    fn params_from_json_prelude(&mut self, _io: &mut ModuleIo) {}
    /// Runs after a module is loaded from a patch saved by Rack `rack_version` (upstream
    /// `fromJson` migrations).
    fn after_from_json(&mut self, _io: &mut ModuleIo, _rack_version: &str) {}
    /// (input, output) pairs passed straight through while bypassed (upstream `configBypass`).
    fn bypass_routes(&self) -> &'static [(usize, usize)] {
        &[]
    }
    /// Host terminal modules (audio/MIDI/transport I/O) run before and after the patch.
    fn is_terminal(&self) -> bool {
        false
    }
    fn process_terminal_input(&mut self, _io: &mut ModuleIo, _args: &ProcessArgs, _host: &mut crate::host::HostBlock, _k: usize, _bypassed: bool) {}
    fn process_terminal_output(&mut self, _io: &mut ModuleIo, _args: &ProcessArgs, _host: &mut crate::host::HostBlock, _k: usize, _bypassed: bool) {}
    /// Modules that drive other modules' params (upstream `ParamHandle` users such as MIDI-Map)
    /// return true; the engine then calls [`RackModule::process_param_map`] right before
    /// [`RackModule::process_terminal_input`] each frame.
    fn uses_param_map(&self) -> bool {
        false
    }
    fn process_param_map(&mut self, _io: &mut ModuleIo, _args: &ProcessArgs, _host: &crate::host::HostBlock, _k: usize, _bypassed: bool, _params: &mut dyn ParamAccess) {}
    /// The (module id, param id) pairs this module maps, so editors can mark mapped knobs.
    fn mapped_params(&self) -> Vec<(i64, usize)> {
        Vec::new()
    }
}

/// Access to other modules' params by (module id, param id), with upstream `ParamQuantity`
/// semantics.
pub trait ParamAccess {
    /// The param's spec and current value, if that module and param exist.
    fn param(&self, module_id: i64, param_id: usize) -> Option<(&'static ParamSpec, f32)>;
    /// Sets the raw value (no clamping).
    fn set_param(&mut self, module_id: i64, param_id: usize, value: f32);
}

#[inline]
fn rescale(x: f32, x_min: f32, x_max: f32, y_min: f32, y_max: f32) -> f32 {
    y_min + (x - x_min) / (x_max - x_min) * (y_max - y_min)
}

/// `ParamQuantity::isBounded`.
pub fn param_is_bounded(p: &ParamSpec) -> bool {
    p.min.is_finite() && p.max.is_finite()
}

/// `ParamQuantity::getScaledValue`.
pub fn param_scaled_value(p: &ParamSpec, v: f32) -> f32 {
    rescale(v, p.min, p.max, 0.0, 1.0)
}

/// `ParamQuantity::setScaledValue` (clampSafe, snap) returning the value to store.
pub fn param_from_scaled(p: &ParamSpec, scaled: f32) -> f32 {
    let mut v = if param_is_bounded(p) { rescale(scaled, 0.0, 1.0, p.min, p.max) } else { scaled };
    let (a, b) = if p.min <= p.max { (p.min, p.max) } else { (p.max, p.min) };
    v = libm::fmaxf(libm::fminf(v, b), a);
    if p.snap {
        v = libm::roundf(v);
    }
    v
}

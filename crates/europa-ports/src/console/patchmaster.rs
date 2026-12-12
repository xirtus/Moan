// SPDX-License-Identifier: GPL-3.0-or-later
//! Console Macro Panel and Console Blank: ports of MindMeld `PatchMaster` and `PatchMasterBlank`
//! (Copyright 2019-2023 Marc Boulé and Steve Baker, GPL-3.0-or-later). Eight controller tiles
//! (knobs, faders, momentary / latched / radio buttons) and eight separators; each controller
//! drives up to four params anywhere in the patch, each with its own min/max range. Eco modes
//! (update every 4th / 128th sample) and "on changes only" are kept.
//!
//! Upstream writes the mapped params from `process()`; here that happens in
//! [`RackModule::process_param_map`], which the engine calls right before this module's
//! `process()`, so modules later in the patch see the new value in the same frame, as in Rack.
//! Tile editing, learning and radio presses are UI actions exposed as methods. Radio presses are
//! detected from the tile params at light rate (upstream: in the widget's `step()`). Lights are
//! computed at light rate here (upstream: in the widget). Not ported: Rack's global rule that
//! two handles cannot map the same param (the later one is dropped on load).

use alloc::string::String;
use alloc::vec::Vec;

use super::{origin, Refresh};
use crate::host::HostBlock;
use crate::host_map::ParamHandle;
use crate::rack::{param_from_scaled, param_is_bounded, ModuleIo, ModuleSpec, ParamAccess, ParamSpec, ProcessArgs, RackModule};
use crate::tempo::clocked::Trig;

pub const NUM_CTRL: usize = 8;
pub const NUM_SEP: usize = 8;
pub const NUM_TILES: usize = NUM_CTRL + NUM_SEP;

pub const TI_TYPE_MASK: u8 = 0x0F;
pub const TI_SIZE_MASK: u8 = 0x70;
pub const TI_VIS_MASK: u8 = 0x80;
pub const TT_UNUSED: u8 = 0x01;
pub const TT_KNOB_C: u8 = 0x02;
pub const TT_KNOB_L: u8 = 0x03;
pub const TT_BUTN_M: u8 = 0x04;
pub const TT_BUTN_N: u8 = 0x05;
pub const TT_BUTN_I: u8 = 0x06;
pub const TT_BUTN_RT: u8 = 0x07;
pub const TT_FADER_C: u8 = 0x08;
pub const TT_FADER_B: u8 = 0x09;
pub const TT_BLANK: u8 = 0x0A;
pub const TT_SEP: u8 = 0x0B;
pub const TT_BUTN_RL: u8 = 0x0C;
pub const TT_BUTN_MTL: u8 = 0x0D;
pub const TS_XSMALL: u8 = 0x10;
pub const TS_MEDIUM: u8 = 0x30;

pub fn is_knob(ti: u8) -> bool {
    let t = ti & TI_TYPE_MASK;
    (TT_KNOB_C..=TT_KNOB_L).contains(&t)
}
pub fn is_fader(ti: u8) -> bool {
    let t = ti & TI_TYPE_MASK;
    t == TT_FADER_C || t == TT_FADER_B
}
pub fn is_button(ti: u8) -> bool {
    let t = ti & TI_TYPE_MASK;
    (TT_BUTN_M..=TT_BUTN_RT).contains(&t) || t == TT_BUTN_RL || t == TT_BUTN_MTL
}
pub fn is_momentary(ti: u8) -> bool {
    let t = ti & TI_TYPE_MASK;
    t == TT_BUTN_M || t == TT_BUTN_RT || t == TT_BUTN_RL || t == TT_BUTN_MTL
}

pub mod l {
    pub const TILE: usize = 0;
    /// (tile * 4 + map) * 2 + {0 green, 1 red}
    pub const MAP: usize = 8;
}

const PARAMS: [ParamSpec; NUM_CTRL] = {
    let mut a = [ParamSpec::knob("Controller", 0.0, 1.0, 0.0); NUM_CTRL];
    a[0] = ParamSpec::knob("Controller 1", 0.0, 1.0, 0.0);
    a[1] = ParamSpec::knob("Controller 2", 0.0, 1.0, 0.0);
    a[2] = ParamSpec::knob("Controller 3", 0.0, 1.0, 0.0);
    a[3] = ParamSpec::knob("Controller 4", 0.0, 1.0, 0.0);
    a[4] = ParamSpec::knob("Controller 5", 0.0, 1.0, 0.0);
    a[5] = ParamSpec::knob("Controller 6", 0.0, 1.0, 0.0);
    a[6] = ParamSpec::knob("Controller 7", 0.0, 1.0, 0.0);
    a[7] = ParamSpec::knob("Controller 8", 0.0, 1.0, 0.0);
    a
};

pub static SPEC: ModuleSpec = ModuleSpec {
    id: "europa.console.macro_panel",
    name: "Console Macro Panel",
    family: "Console",
    description: "Eight labelled macro knobs, faders and buttons, each driving up to four params anywhere in the patch",
    tags: &["controller", "mapping", "utility"],
    hp: 4,
    params: &PARAMS,
    inputs: &[],
    outputs: &[],
    lights: NUM_CTRL + NUM_CTRL * 4 * 2,
    origin: origin("PatchMaster"),
};

#[derive(Clone, Copy)]
pub struct TileConfig {
    pub handles: [ParamHandle; 4],
    pub range_max: [f32; 4],
    pub range_min: [f32; 4],
    pub lit: u8,
}
impl Default for TileConfig {
    fn default() -> Self {
        TileConfig { handles: [ParamHandle::default(); 4], range_max: [1.0; 4], range_min: [0.0; 4], lit: 0 }
    }
}
impl TileConfig {
    fn init_all_except_handles(&mut self) {
        self.range_max = [1.0; 4];
        self.range_min = [0.0; 4];
        self.lit = 0;
    }
}

pub struct PatchMaster {
    pub misc_settings: [i8; 4],
    pub misc_settings2: [i8; 4],
    pub tile_infos: [u8; NUM_TILES],
    pub tile_names: Vec<String>,
    pub tile_configs: [TileConfig; NUM_CTRL],
    pub tile_settings: [i32; NUM_TILES],
    pub tile_orders: [i8; NUM_TILES],
    pub learning_id: i32,
    old_params: [f32; NUM_CTRL],
    refresh: Refresh,
    radio_triggers: [Trig; NUM_CTRL],
}

fn pack(b: [i8; 4]) -> i32 {
    i32::from_le_bytes([b[0] as u8, b[1] as u8, b[2] as u8, b[3] as u8])
}
fn unpack(v: i32) -> [i8; 4] {
    let b = v.to_le_bytes();
    [b[0] as i8, b[1] as i8, b[2] as i8, b[3] as i8]
}

impl Default for PatchMaster {
    fn default() -> Self {
        let mut m = PatchMaster {
            misc_settings: [0; 4],
            misc_settings2: [0; 4],
            tile_infos: [0; NUM_TILES],
            tile_names: Vec::new(),
            tile_configs: [TileConfig::default(); NUM_CTRL],
            tile_settings: [0; NUM_TILES],
            tile_orders: [-1; NUM_TILES],
            learning_id: -1,
            old_params: [-1.0; NUM_CTRL],
            refresh: Refresh(0),
            radio_triggers: [Trig::default(); NUM_CTRL],
        };
        m.reset();
        m
    }
}

impl PatchMaster {
    fn reset(&mut self) {
        self.misc_settings = [1, 1, 1, 0];
        self.misc_settings2 = [1, 0, 0, 0];
        self.tile_infos[0] = TT_KNOB_L | TS_MEDIUM | TI_VIS_MASK;
        self.tile_infos[1] = TT_BUTN_M | TS_MEDIUM | TI_VIS_MASK;
        for i in 2..NUM_CTRL {
            self.tile_infos[i] = TT_KNOB_L | TS_MEDIUM;
        }
        for i in NUM_CTRL..NUM_TILES {
            self.tile_infos[i] = TT_SEP | TS_XSMALL | TI_VIS_MASK;
        }
        self.tile_names = (0..NUM_TILES)
            .map(|n| match n {
                0 => "Controller 1".into(),
                1 => "Controller 2".into(),
                NUM_CTRL => "PatchMaster".into(),
                _ => "No name".into(),
            })
            .collect();
        for c in self.tile_configs.iter_mut() {
            c.init_all_except_handles();
        }
        for s in 0..NUM_TILES {
            self.tile_settings[s] = if s < NUM_CTRL { 6 } else { 0 };
        }
        self.tile_orders = [-1; NUM_TILES];
        self.tile_orders[0] = NUM_CTRL as i8;
        self.tile_orders[1] = 0;
        self.tile_orders[2] = 1;
        self.clear_maps();
        self.reset_non_json();
    }

    fn reset_non_json(&mut self) {
        self.learning_id = -1;
        self.old_params = [-1.0; NUM_CTRL];
    }

    fn clear_maps(&mut self) {
        self.learning_id = -1;
        for c in self.tile_configs.iter_mut() {
            c.handles = [ParamHandle::default(); 4];
        }
    }

    /// Map `tile`'s `map` slot (0..4) to a param; for the first map of a knob/fader the
    /// controller takes the target's current (scaled) value, as upstream `learnParam` does.
    pub fn learn(&mut self, io: &mut ModuleIo, tile: usize, map: usize, module_id: i64, param_id: usize, access: &dyn ParamAccess) {
        self.tile_configs[tile].handles[map] = ParamHandle { module_id, param_id };
        let ti = self.tile_infos[tile];
        if map == 0 && (is_knob(ti) || is_fader(ti)) {
            if let Some((spec, v)) = access.param(module_id, param_id) {
                if param_is_bounded(spec) {
                    io.params[tile] = crate::rack::param_scaled_value(spec, v);
                }
            }
        }
        self.learning_id = -1;
        self.old_params[tile] = -1.0;
    }

    pub fn clear_map(&mut self, tile: usize, map: usize) {
        self.learning_id = -1;
        self.tile_configs[tile].handles[map] = ParamHandle::default();
    }

    /// Set a map's range (0..1 each); forces a resend in "on changes only" mode.
    pub fn set_range(&mut self, tile: usize, map: usize, min: f32, max: f32) {
        self.tile_configs[tile].range_min[map] = min.clamp(0.0, 1.0);
        self.tile_configs[tile].range_max[map] = max.clamp(0.0, 1.0);
        self.old_params[tile] = -1.0;
    }

    /// Radio button at display order `tview` pressed: one-hot within its group.
    pub fn radio_pressed(&mut self, tview: usize) {
        let t = self.tile_orders[tview] as usize;
        self.tile_configs[t].lit = 1;
        self.old_params[t] = -1.0;
        let rt = self.tile_infos[t] & TI_TYPE_MASK;
        for tv2 in tview + 1..NUM_TILES {
            let t2 = self.tile_orders[tv2];
            if t2 == -1 {
                break;
            }
            if self.tile_infos[t2 as usize] & TI_TYPE_MASK == rt {
                // Separators are never radio tiles, so t2 < NUM_CTRL here.
                self.tile_configs[t2 as usize].lit = 0;
                self.old_params[t2 as usize] = -1.0;
            } else {
                break;
            }
        }
        for tv2 in (0..tview).rev() {
            let t2 = self.tile_orders[tv2];
            if t2 < 0 {
                break;
            }
            if self.tile_infos[t2 as usize] & TI_TYPE_MASK == rt {
                self.tile_configs[t2 as usize].lit = 0;
                self.old_params[t2 as usize] = -1.0;
            } else {
                break;
            }
        }
    }

    pub fn momentary_toggled_pressed(&mut self, tview: usize) {
        let t = self.tile_orders[tview] as usize;
        self.tile_configs[t].lit ^= 1;
    }

    fn sanitize_radios_of_type(&mut self, radio_type: u8) {
        let mut group_tile: i32 = -1;
        let mut has_lit = false;
        for o in 0..NUM_TILES {
            let t = self.tile_orders[o];
            if t == -1 {
                break;
            }
            let t = t as usize;
            let tctrl = self.tile_infos[t] & TI_TYPE_MASK;
            if tctrl == radio_type {
                if group_tile == -1 {
                    group_tile = t as i32;
                    has_lit = false;
                }
                if self.tile_configs[t].lit != 0 {
                    if has_lit {
                        self.tile_configs[t].lit = 0;
                        self.old_params[t] = -1.0;
                    } else {
                        has_lit = true;
                    }
                }
            } else {
                if group_tile != -1 && !has_lit {
                    self.tile_configs[group_tile as usize].lit = 1;
                    self.old_params[group_tile as usize] = -1.0;
                }
                group_tile = -1;
                has_lit = false;
                if t < NUM_CTRL && tctrl != TT_BUTN_RL && tctrl != TT_BUTN_RT && tctrl != TT_BUTN_MTL {
                    self.tile_configs[t].lit = 0;
                    self.old_params[t] = -1.0;
                }
            }
        }
        if group_tile != -1 && !has_lit {
            self.tile_configs[group_tile as usize].lit = 1;
            self.old_params[group_tile as usize] = -1.0;
        }
    }

    pub fn sanitize_radios(&mut self) {
        self.sanitize_radios_of_type(TT_BUTN_RT);
        self.sanitize_radios_of_type(TT_BUTN_RL);
    }
}

impl RackModule for PatchMaster {
    fn spec(&self) -> &'static ModuleSpec {
        &SPEC
    }

    fn on_reset(&mut self, _io: &mut ModuleIo) {
        self.reset();
    }

    fn uses_param_map(&self) -> bool {
        true
    }

    fn mapped_params(&self) -> Vec<(i64, usize)> {
        self.tile_configs.iter().flat_map(|c| c.handles.iter()).filter(|h| h.module_id >= 0).map(|h| (h.module_id, h.param_id)).collect()
    }

    fn process_param_map(&mut self, io: &mut ModuleIo, _args: &ProcessArgs, _host: &HostBlock, _k: usize, _bypassed: bool, access: &mut dyn ParamAccess) {
        let rc = self.refresh.0 as usize;
        for cc in 0..NUM_CTRL {
            if self.misc_settings[2] == 1 && (cc & 0x3) != (rc & 0x3) {
                continue;
            } else if self.misc_settings[2] == 2 && (cc & 0x7F) != (rc & 0x7F) {
                continue;
            } else if self.misc_settings2[0] != 0 && self.old_params[cc] == io.params[cc] {
                continue;
            }
            let mut pm_value = -10.0f32;
            for m in 0..4 {
                let h = self.tile_configs[cc].handles[m];
                if h.module_id < 0 {
                    continue;
                }
                let Some((spec, _)) = access.param(h.module_id, h.param_id) else { continue };
                if !param_is_bounded(spec) {
                    continue;
                }
                if pm_value == -10.0 {
                    let ty = self.tile_infos[cc] & TI_TYPE_MASK;
                    pm_value = if ty == TT_BUTN_RL {
                        if self.tile_configs[cc].lit != 0 { 1.0 } else { 0.0 }
                    } else if ty == TT_BUTN_RT {
                        if self.tile_configs[cc].lit != 0 { io.params[cc] } else { 0.0 }
                    } else {
                        io.params[cc]
                    };
                }
                let c = &self.tile_configs[cc];
                let scaled = c.range_min[m] + pm_value * (c.range_max[m] - c.range_min[m]);
                access.set_param(h.module_id, h.param_id, param_from_scaled(spec, scaled));
            }
            self.old_params[cc] = io.params[cc];
        }
    }

    fn process(&mut self, io: &mut ModuleIo, _args: &ProcessArgs) {
        if self.refresh.process_lights() {
            // Upstream does this in the widget's step().
            for tview in 0..NUM_TILES {
                let t = self.tile_orders[tview];
                if t < 0 {
                    break;
                }
                let t = t as usize;
                if t >= NUM_CTRL {
                    continue;
                }
                let ti = self.tile_infos[t];
                let tctrl = ti & TI_TYPE_MASK;
                if self.radio_triggers[t].process(io.params[t]) {
                    if tctrl == TT_BUTN_RT || tctrl == TT_BUTN_RL {
                        self.radio_pressed(tview);
                    } else if tctrl == TT_BUTN_MTL {
                        self.momentary_toggled_pressed(tview);
                    }
                }
                if ti & TI_VIS_MASK != 0 {
                    for m in 0..4 {
                        let id = (t * 4 + m) as i32;
                        let mapped = self.tile_configs[t].handles[m].module_id >= 0;
                        io.lights[l::MAP + (t * 4 + m) * 2] = if mapped && self.learning_id != id { 1.0 } else { 0.0 };
                        io.lights[l::MAP + (t * 4 + m) * 2 + 1] = if self.learning_id == id { 1.0 } else { 0.0 };
                    }
                    if is_button(ti) {
                        let lbv = if tctrl == TT_BUTN_RL || tctrl == TT_BUTN_RT || tctrl == TT_BUTN_MTL {
                            if self.tile_configs[t].lit != 0 { 1.0 } else { 0.0 }
                        } else if tctrl == TT_BUTN_I {
                            1.0 - io.params[t]
                        } else {
                            io.params[t]
                        };
                        io.lights[l::TILE + t] = lbv;
                    }
                }
            }
        }
    }

    #[cfg(feature = "std")]
    fn data_to_json(&self) -> Option<serde_json::Value> {
        let maps: Vec<serde_json::Value> = self
            .tile_configs
            .iter()
            .flat_map(|c| {
                (0..4).map(move |m| {
                    serde_json::json!({
                        "moduleId": c.handles[m].module_id,
                        "paramId": c.handles[m].param_id,
                        "rangeMax": c.range_max[m],
                        "rangeMin": c.range_min[m],
                    })
                })
            })
            .collect();
        Some(serde_json::json!({
            "miscSettings": pack(self.misc_settings),
            "miscSettings2": pack(self.misc_settings2),
            "tileInfos": self.tile_infos,
            "tileNames": self.tile_names,
            "maps": maps,
            "radioLits": self.tile_configs.iter().map(|c| c.lit).collect::<Vec<_>>(),
            "tileOrders": self.tile_orders,
            "tileSettings": self.tile_settings,
        }))
    }

    #[cfg(feature = "std")]
    fn data_from_json(&mut self, _io: &mut ModuleIo, j: &serde_json::Value) {
        // json_integer_value: 0 for non-integers.
        let int = |v: &serde_json::Value| v.as_i64().unwrap_or(0);
        self.clear_maps();
        if let Some(v) = j.get("miscSettings") {
            self.misc_settings = unpack(int(v) as i32);
        }
        if let Some(v) = j.get("miscSettings2") {
            self.misc_settings2 = unpack(int(v) as i32);
        }
        let arr = |k: &str| j.get(k).and_then(|v| v.as_array());
        if let Some(a) = arr("tileInfos") {
            for (i, v) in a.iter().take(NUM_TILES).enumerate() {
                self.tile_infos[i] = int(v) as u8;
            }
        }
        if let Some(a) = arr("tileNames") {
            for (i, v) in a.iter().take(NUM_TILES).enumerate() {
                self.tile_names[i] = v.as_str().unwrap_or("").into();
            }
        }
        if let Some(a) = arr("maps") {
            for (mi, mj) in a.iter().enumerate() {
                let (Some(mid), Some(pid), Some(rmax), Some(rmin)) = (mj.get("moduleId"), mj.get("paramId"), mj.get("rangeMax"), mj.get("rangeMin")) else { continue };
                // Upstream writes the ranges before its bounds check (out of bounds past 32 maps).
                if mi >= NUM_CTRL * 4 {
                    continue;
                }
                let c = &mut self.tile_configs[mi / 4];
                c.range_max[mi % 4] = rmax.as_f64().unwrap_or(0.0) as f32;
                c.range_min[mi % 4] = rmin.as_f64().unwrap_or(0.0) as f32;
                let module_id = int(mid);
                let param_id = int(pid) as i32;
                if module_id < 0 {
                    continue;
                }
                c.handles[mi % 4] = ParamHandle { module_id, param_id: param_id.max(0) as usize };
            }
        }
        if let Some(a) = arr("radioLits") {
            for (i, v) in a.iter().take(NUM_CTRL).enumerate() {
                self.tile_configs[i].lit = int(v) as u8;
            }
        }
        if let Some(a) = arr("tileOrders") {
            for (i, v) in a.iter().take(NUM_TILES).enumerate() {
                self.tile_orders[i] = int(v) as i8;
            }
        }
        if let Some(a) = arr("tileSettings") {
            for (i, v) in a.iter().take(NUM_TILES).enumerate() {
                self.tile_settings[i] = int(v) as i32;
            }
        }
        self.sanitize_radios();
        self.reset_non_json();
    }
}

// ------------------------------------------------------------------------------------------------

pub static BLANK_SPEC: ModuleSpec = ModuleSpec {
    id: "europa.console.blank",
    name: "Console Blank",
    family: "Console",
    description: "Spacer panel for Console Macro Panel layouts",
    tags: &["blank"],
    hp: 1,
    params: &[],
    inputs: &[],
    outputs: &[],
    lights: 0,
    origin: origin("PatchMasterBlank"),
};

#[derive(Default)]
pub struct PatchMasterBlank {
    pub face_plate: i64,
}

impl RackModule for PatchMasterBlank {
    fn spec(&self) -> &'static ModuleSpec {
        &BLANK_SPEC
    }
    fn process(&mut self, _io: &mut ModuleIo, _args: &ProcessArgs) {}
    #[cfg(feature = "std")]
    fn data_to_json(&self) -> Option<serde_json::Value> {
        Some(serde_json::json!({ "facePlate": self.face_plate }))
    }
    #[cfg(feature = "std")]
    fn data_from_json(&mut self, _io: &mut ModuleIo, j: &serde_json::Value) {
        if let Some(v) = j.get("facePlate") {
            self.face_plate = v.as_i64().unwrap_or(0);
        }
    }
}

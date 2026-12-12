// SPDX-License-Identifier: GPL-3.0-or-later
//! EuropaRack web studio engine. Runs inside an AudioWorklet: the JS side calls these C-ABI
//! functions on a single global studio. Strings and blobs cross through `ep_alloc` buffers;
//! JSON answers are left in a result buffer read with `ep_result_ptr` / `ep_result_len`.

use europa_ports::engine::{Engine, Timing};
use europa_ports::host::{HostBlock, MidiEvent};
use europa_ports::import::load_vcv;
use europa_ports::rack::{ModuleIo, ParamSpec};
use europa_ports::registry;
use serde_json::{json, Value};

pub const BLOCK: usize = 128;

pub struct Studio {
    pub engine: Engine,
    host: HostBlock,
    out: Vec<f32>,
    result: Vec<u8>,
    state: Vec<f32>,
    playing: bool,
    bpm: f64,
    tick: f64,
    bar: i32,
    beat: i32,
    frame: u64,
    reset_pending: bool,
    pub patch_name: String,
    pub notes: String,
}

impl Studio {
    pub fn new(sr: f32) -> Self {
        Studio {
            engine: Engine::new(sr, Timing::Cardinal),
            host: HostBlock::new(2, BLOCK, sr),
            out: vec![0.0; BLOCK * 2],
            result: Vec::new(),
            state: Vec::new(),
            playing: true,
            bpm: 120.0,
            tick: 0.0,
            bar: 1,
            beat: 1,
            frame: 0,
            reset_pending: true,
            patch_name: String::new(),
            notes: String::new(),
        }
    }

    pub fn sample_rate(&self) -> f32 {
        self.host.sample_rate
    }

    pub fn load(&mut self, bytes: &[u8]) -> Result<Value, String> {
        let sr = self.host.sample_rate;
        let p = load_vcv(bytes, sr)?;
        self.engine = p.engine;
        self.tick = 0.0;
        self.bar = 1;
        self.beat = 1;
        self.frame = 0;
        self.reset_pending = true;
        let missing: Vec<Value> = p.report.missing.iter().map(|((pl, m), n)| json!({"plugin": pl, "model": m, "count": n})).collect();
        Ok(json!({"missing": missing, "cablesDropped": p.report.cables_dropped}))
    }

    pub fn clear(&mut self) {
        self.engine = Engine::new(self.host.sample_rate, Timing::Cardinal);
    }

    fn transport(&mut self) {
        let t = &mut self.host.transport;
        let sr = self.host.sample_rate as f64;
        t.playing = self.playing;
        t.bbt_valid = true;
        t.beats_per_minute = self.bpm;
        t.ticks_per_frame = t.ticks_per_beat * self.bpm / 60.0 / sr;
        t.bar = self.bar;
        t.beat = self.beat;
        t.tick = self.tick;
        t.tick_clock = self.tick % t.ticks_per_clock;
        t.frame = self.frame;
        t.reset = self.reset_pending && self.playing;
        if self.playing {
            self.reset_pending = false;
            self.frame += BLOCK as u64;
            self.tick += t.ticks_per_frame * BLOCK as f64;
            while self.tick >= t.ticks_per_beat {
                self.tick -= t.ticks_per_beat;
                self.beat += 1;
                if self.beat as f32 > t.beats_per_bar {
                    self.beat = 1;
                    self.bar += 1;
                }
            }
        }
    }

    /// Run one 128-frame block; returns interleaved stereo.
    pub fn process(&mut self) -> &[f32] {
        for c in self.host.audio_out.iter_mut() {
            c.iter_mut().for_each(|x| *x = 0.0);
        }
        self.transport();
        self.engine.process_block(&mut self.host);
        self.host.midi_in.clear();
        for k in 0..BLOCK {
            let l = self.host.audio_out[0][k];
            let r = self.host.audio_out[1][k];
            self.out[2 * k] = if l.is_finite() { l.clamp(-1.0, 1.0) } else { 0.0 };
            self.out[2 * k + 1] = if r.is_finite() { r.clamp(-1.0, 1.0) } else { 0.0 };
        }
        &self.out
    }

    pub fn midi(&mut self, b0: u8, b1: u8, b2: u8) {
        self.host.midi_in.push(MidiEvent { frame: 0, data: [b0, b1, b2], len: 3 });
    }

    pub fn set_transport(&mut self, playing: bool, bpm: f64) {
        if playing && !self.playing {
            self.reset_pending = true;
        }
        self.playing = playing;
        if bpm > 0.0 {
            self.bpm = bpm;
        }
    }

    /// Live state for the UI: per slot, its params then its lights then one level per output
    /// (first channel, for cable glow), in slot order.
    pub fn snapshot(&mut self) -> &[f32] {
        self.state.clear();
        for s in &self.engine.slots {
            self.state.extend_from_slice(&s.io.params);
            self.state.extend_from_slice(&s.io.lights);
            self.state.extend(s.io.outputs.iter().map(|o| o.voltages[0]));
        }
        &self.state
    }

    pub fn describe(&self) -> Value {
        let modules: Vec<Value> = self
            .engine
            .slots
            .iter()
            .enumerate()
            .map(|(i, s)| {
                let sp = s.module.spec();
                let mut v = json!({
                    "slot": i,
                    "id": s.id,
                    "spec": sp.id,
                    "pos": [s.pos.0, s.pos.1],
                    "bypassed": s.bypassed,
                });
                if sp.id == "europa.host.notes" {
                    if let Some(d) = s.module.data_to_json() {
                        v["text"] = d.get("etext").or_else(|| d.get("text")).cloned().unwrap_or(Value::Null);
                    }
                }
                v
            })
            .collect();
        let cables: Vec<Value> = self
            .engine
            .cables()
            .iter()
            .map(|c| json!({"id": c.id, "out": [c.out_slot, c.out_port], "in": [c.in_slot, c.in_port], "color": c.color}))
            .collect();
        json!({"modules": modules, "cables": cables, "sampleRate": self.host.sample_rate})
    }

    pub fn add_module(&mut self, spec_id: &str, x: i32, row: i32) -> Option<usize> {
        let e = registry::by_id(spec_id)?;
        let m = (e.make)();
        let io = ModuleIo::new(m.spec());
        let slot = self.engine.add_module(m, Some(io), None);
        self.engine.slots[slot].pos = (x, row);
        Some(slot)
    }
}

/// Set host macro `i` (for tests and native hosts).
pub fn set_host_param(s: &mut Studio, i: usize, v: f32) {
    if let Some(p) = s.host.parameters.get_mut(i) {
        *p = v;
    }
}

fn param_kind(p: &ParamSpec) -> &'static str {
    if !p.labels.is_empty() {
        "switch"
    } else if p.snap && p.max - p.min <= 1.0 && p.min == 0.0 {
        "button"
    } else if p.snap {
        "stepped"
    } else {
        "knob"
    }
}

/// Every module we can build, with its panel description.
pub fn library() -> Value {
    let list: Vec<Value> = registry::MODULES
        .iter()
        .map(|e| {
            let s = e.spec;
            json!({
                "id": s.id, "name": s.name, "family": s.family, "description": s.description,
                "tags": s.tags, "hp": s.hp,
                "params": s.params.iter().map(|p| json!({
                    "name": p.name, "min": p.min, "max": p.max, "def": p.default, "unit": p.unit,
                    "base": p.display_base, "mult": p.display_multiplier, "offset": p.display_offset,
                    "kind": param_kind(p), "labels": p.labels,
                })).collect::<Vec<_>>(),
                "inputs": s.inputs, "outputs": s.outputs, "lights": s.lights,
                "origin": {"plugin": s.origin.plugin, "model": s.origin.model, "license": s.origin.license, "copyright": s.origin.copyright},
            })
        })
        .collect();
    Value::Array(list)
}

// ------------------------------------------------------------------------------------------------
// C ABI for the AudioWorklet (single-threaded, one studio).

static mut STUDIO: Option<Studio> = None;

#[allow(static_mut_refs)]
fn st() -> &'static mut Studio {
    unsafe { STUDIO.get_or_insert_with(|| Studio::new(48000.0)) }
}

fn set_result(v: &Value) -> usize {
    let s = st();
    s.result = serde_json::to_vec(v).unwrap_or_default();
    s.result.len()
}

#[no_mangle]
pub extern "C" fn ep_alloc(n: usize) -> *mut u8 {
    let mut v = Vec::<u8>::with_capacity(n.max(1));
    let p = v.as_mut_ptr();
    core::mem::forget(v);
    p
}

/// # Safety
/// `p` must come from `ep_alloc(n)`.
#[no_mangle]
pub unsafe extern "C" fn ep_free(p: *mut u8, n: usize) {
    drop(Vec::from_raw_parts(p, 0, n.max(1)));
}

#[no_mangle]
pub extern "C" fn ep_init(sr: f32) {
    unsafe {
        STUDIO = Some(Studio::new(sr));
    }
}

#[no_mangle]
pub extern "C" fn ep_result_ptr() -> *const u8 {
    st().result.as_ptr()
}

#[no_mangle]
pub extern "C" fn ep_result_len() -> usize {
    st().result.len()
}

#[no_mangle]
pub extern "C" fn ep_library() -> usize {
    set_result(&library())
}

/// # Safety
/// `p..p+n` must be readable.
#[no_mangle]
pub unsafe extern "C" fn ep_load(p: *const u8, n: usize) -> usize {
    let bytes = core::slice::from_raw_parts(p, n);
    let r = match st().load(bytes) {
        Ok(v) => json!({"ok": true, "report": v}),
        Err(e) => json!({"ok": false, "error": e}),
    };
    set_result(&r)
}

#[no_mangle]
pub extern "C" fn ep_clear() {
    st().clear();
}

#[no_mangle]
pub extern "C" fn ep_describe() -> usize {
    let d = st().describe();
    set_result(&d)
}

#[no_mangle]
pub extern "C" fn ep_process() -> *const f32 {
    st().process().as_ptr()
}

#[no_mangle]
pub extern "C" fn ep_snapshot() -> *const f32 {
    st().snapshot().as_ptr()
}

#[no_mangle]
pub extern "C" fn ep_snapshot_len() -> usize {
    st().state.len()
}

#[no_mangle]
pub extern "C" fn ep_set_param(slot: usize, i: usize, v: f32) {
    if let Some(s) = st().engine.slots.get_mut(slot) {
        if let Some(p) = s.io.params.get_mut(i) {
            *p = v;
        }
    }
}

#[no_mangle]
pub extern "C" fn ep_set_bypass(slot: usize, b: i32) {
    let e = &mut st().engine;
    if slot < e.slots.len() {
        e.set_bypassed(slot, b != 0);
    }
}

#[no_mangle]
pub extern "C" fn ep_midi(b0: u32, b1: u32, b2: u32) {
    st().midi(b0 as u8, b1 as u8, b2 as u8);
}

/// Host macro `i` (0..24), 0..1 like Cardinal's plugin parameters.
#[no_mangle]
pub extern "C" fn ep_host_param(i: usize, v: f32) {
    if let Some(p) = st().host.parameters.get_mut(i) {
        *p = v;
    }
}

#[no_mangle]
pub extern "C" fn ep_transport(playing: i32, bpm: f64) {
    st().set_transport(playing != 0, bpm);
}

/// # Safety
/// `p..p+n` must be a readable UTF-8 module id.
#[no_mangle]
pub unsafe extern "C" fn ep_add_module(p: *const u8, n: usize, x: i32, row: i32) -> i32 {
    let id = core::str::from_utf8(core::slice::from_raw_parts(p, n)).unwrap_or("");
    st().add_module(id, x, row).map(|s| s as i32).unwrap_or(-1)
}

#[no_mangle]
pub extern "C" fn ep_remove_module(slot: usize) -> i32 {
    st().engine.remove_module(slot).is_some() as i32
}

#[no_mangle]
pub extern "C" fn ep_move_module(slot: usize, x: i32, row: i32) {
    if let Some(s) = st().engine.slots.get_mut(slot) {
        s.pos = (x, row);
    }
}

/// # Safety
/// `cp..cp+cn` must be a readable UTF-8 colour string.
#[no_mangle]
pub unsafe extern "C" fn ep_add_cable(os: usize, op: usize, is: usize, ip: usize, cp: *const u8, cn: usize) -> f64 {
    let color = core::str::from_utf8(core::slice::from_raw_parts(cp, cn)).unwrap_or("#f3374b");
    st().engine.add_cable(os, op, is, ip, color, None).map(|id| id as f64).unwrap_or(-1.0)
}

#[no_mangle]
pub extern "C" fn ep_remove_cable(id: f64) -> i32 {
    st().engine.remove_cable(id as i64) as i32
}

#[no_mangle]
pub extern "C" fn ep_reset_module(slot: usize) {
    if let Some(s) = st().engine.slots.get_mut(slot) {
        let spec = s.module.spec();
        for (i, p) in spec.params.iter().enumerate() {
            s.io.params[i] = p.default;
        }
        s.module.on_reset(&mut s.io);
    }
}

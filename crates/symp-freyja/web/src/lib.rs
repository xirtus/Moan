// SPDX-License-Identifier: GPL-3.0-or-later
//! SYMP Freyja (faithful Odin 2 port) for the browser: a C-ABI surface over
//! [`symp_freyja::Freyja`], built as a WebAssembly module with no imports. The studio page runs
//! one instance in an AudioWorklet (the one you hear) and one on the main thread, which only
//! answers questions for the panel (preset contents, wavetable shapes) and never renders audio.
#![allow(clippy::missing_safety_doc)]
use std::fmt::Write;
use std::sync::Arc;

use symp_freyja::params::PARAMS;
use symp_freyja::patch::{self, OdinPatch, Var};
use symp_freyja::presets::FACTORY;
use symp_freyja::synth::INIT_PATCH;
use symp_freyja::tables::{WtBank, NUM_WAVETABLES, SUBTABLES, WT_LEN};
use symp_freyja::wt_maps::{map_chiptune, map_fm, map_vector, WT_2D, WT_NAMES};
use symp_freyja::{Freyja, MidiEvent};

pub const MAX_FRAMES: usize = 128;

struct State {
    inst: Freyja,
    bank: Arc<WtBank>,
    l: [f32; MAX_FRAMES],
    r: [f32; MAX_FRAMES],
    meta: String,
    io: Vec<u8>,
    preset: i32,
    sustain: bool,
}

static mut STATE: Option<Box<State>> = None;

#[allow(static_mut_refs)]
fn st() -> &'static mut State {
    unsafe { STATE.as_deref_mut().expect("fr_init first") }
}

fn esc(s: &str) -> String {
    s.replace('\\', "\\\\").replace('"', "\\\"")
}

fn num(x: f64) -> String {
    if x.is_finite() {
        format!("{}", x)
    } else {
        "0".into()
    }
}

fn build_meta() -> String {
    let mut m = String::from("{\"presets\":[");
    for (i, (cat, name, _)) in FACTORY.iter().enumerate() {
        let _ = write!(m, "{}[\"{}\",\"{}\"]", if i > 0 { "," } else { "" }, esc(cat), esc(name));
    }
    m.push_str("],\"params\":[");
    for (i, p) in PARAMS.iter().enumerate() {
        let _ = write!(m, "{}[\"{}\",{},{},{},{}]", if i > 0 { "," } else { "" }, p.0, p.3, p.4, p.5, p.6 as u8);
    }
    m.push_str("],\"wt2d\":[");
    for (i, row) in WT_2D.iter().enumerate() {
        let _ = write!(m, "{}[{},{},{},{}]", if i > 0 { "," } else { "" }, row[0], row[1], row[2], row[3]);
    }
    m.push_str("],\"wtNames\":[");
    for (i, n) in WT_NAMES.iter().enumerate() {
        let _ = write!(m, "{}\"{}\"", if i > 0 { "," } else { "" }, esc(n));
    }
    m.push_str("]}");
    m
}

/// Flatten a patch into {"id":value,...}: Odin's init patch first (older patches inherit it),
/// then every numeric property and parameter of the patch itself.
fn patch_json(p: &OdinPatch) -> String {
    let mut pairs: Vec<(String, f64)> = Vec::new();
    let mut put = |k: &str, v: f64| {
        if let Some(e) = pairs.iter_mut().find(|e| e.0 == k) {
            e.1 = v;
        } else {
            pairs.push((k.to_string(), v));
        }
    };
    let mut add = |p: &OdinPatch| {
        for node in ["draw", "osc", "fx", "lfo", "misc", "mod"] {
            if let Some(props) = p.node(node) {
                for (k, v) in props {
                    if let Some(n) = v.num() {
                        put(k, n);
                    }
                }
            }
        }
        for (id, v) in &p.params {
            put(id, *v as f64);
        }
    };
    if let Some(init) = patch::parse(INIT_PATCH) {
        add(&init);
    }
    add(p);
    let mut s = String::from("{");
    for (i, (k, v)) in pairs.iter().enumerate() {
        let _ = write!(s, "{}\"{}\":{}", if i > 0 { "," } else { "" }, esc(k), num(*v));
    }
    if let Some(Var::Str(n)) = p.prop("misc", "patch_name") {
        let _ = write!(s, ",\"_name\":\"{}\"", esc(n));
    }
    s.push('}');
    s
}

#[no_mangle]
pub extern "C" fn fr_init(sample_rate: f32) {
    let bank = Arc::new(WtBank::new(sample_rate));
    let inst = Freyja::with_bank(bank.clone(), sample_rate);
    unsafe {
        STATE = Some(Box::new(State {
            inst,
            bank,
            l: [0.0; MAX_FRAMES],
            r: [0.0; MAX_FRAMES],
            meta: build_meta(),
            io: Vec::new(),
            preset: -1,
            sustain: false,
        }));
    }
}

#[no_mangle]
pub extern "C" fn fr_meta_ptr() -> *const u8 {
    st().meta.as_ptr()
}
#[no_mangle]
pub extern "C" fn fr_meta_len() -> usize {
    st().meta.len()
}
#[no_mangle]
pub extern "C" fn fr_out_l() -> *const f32 {
    st().l.as_ptr()
}
#[no_mangle]
pub extern "C" fn fr_out_r() -> *const f32 {
    st().r.as_ptr()
}

#[no_mangle]
pub extern "C" fn fr_render(frames: usize) {
    let s = st();
    let n = frames.min(MAX_FRAMES);
    s.inst.render(&mut s.l[..n], &mut s.r[..n]);
}

#[no_mangle]
pub extern "C" fn fr_note_on(note: u32, vel: u32) {
    st().inst.handle_midi(MidiEvent::NoteOn { note: note.min(127) as u8, velocity: vel.clamp(1, 127) as u8 });
}
#[no_mangle]
pub extern "C" fn fr_note_off(note: u32) {
    st().inst.handle_midi(MidiEvent::NoteOff { note: note.min(127) as u8 });
}
/// Pitch wheel, -1..1.
#[no_mangle]
pub extern "C" fn fr_bend(norm: f32) {
    let v = ((norm.clamp(-1.0, 1.0) + 1.0) * 8192.0).round().clamp(0.0, 16383.0) as u16;
    st().inst.handle_midi(MidiEvent::PitchWheel(v));
}
#[no_mangle]
pub extern "C" fn fr_modwheel(v: u32) {
    st().inst.handle_midi(MidiEvent::ModWheel(v.min(127) as u8));
}
#[no_mangle]
pub extern "C" fn fr_aftertouch(v: u32) {
    st().inst.handle_midi(MidiEvent::ChannelPressure(v.min(127) as u8));
}
#[no_mangle]
pub extern "C" fn fr_sustain(on: u32) {
    let s = st();
    s.sustain = on != 0;
    s.inst.handle_midi(MidiEvent::Sustain(on != 0));
}
#[no_mangle]
pub extern "C" fn fr_panic() {
    st().inst.all_notes_off();
}
#[no_mangle]
pub extern "C" fn fr_bpm(bpm: f32) {
    st().inst.set_bpm(bpm);
}

/// Scratch buffer shared with JS (parameter ids in, patch files in, JSON out).
#[no_mangle]
pub extern "C" fn fr_io(len: usize) -> *mut u8 {
    let s = st();
    s.io.clear();
    s.io.resize(len, 0);
    s.io.as_mut_ptr()
}
#[no_mangle]
pub extern "C" fn fr_io_ptr() -> *const u8 {
    st().io.as_ptr()
}
#[no_mangle]
pub extern "C" fn fr_io_len() -> usize {
    st().io.len()
}

/// Copy the original Odin init patch into the I/O buffer.
#[no_mangle]
pub extern "C" fn fr_init_patch() -> usize {
    let s = st();
    s.io.clear();
    s.io.extend_from_slice(INIT_PATCH);
    s.io.len()
}

/// Set the parameter or patch property whose Odin id is in the io buffer.
#[no_mangle]
pub extern "C" fn fr_set(v: f32) {
    let s = st();
    if let Ok(id) = core::str::from_utf8(&s.io) {
        let id = id.to_string();
        s.inst.set(&id, v);
    }
}

/// Load factory preset `i`; io then holds the patch as flat JSON. Returns the JSON length.
#[no_mangle]
pub extern "C" fn fr_load_preset(i: usize) -> usize {
    let s = st();
    let Some((_, _, bytes)) = FACTORY.get(i) else { return 0 };
    s.inst.load_odin(bytes);
    s.preset = i as i32;
    let json = patch::parse(bytes).map(|p| patch_json(&p)).unwrap_or_default();
    s.io = json.into_bytes();
    s.io.len()
}

/// Flat JSON of factory preset `i` without loading it (for the panel's model). Returns length.
#[no_mangle]
pub extern "C" fn fr_preset_json(i: usize) -> usize {
    let s = st();
    let json = FACTORY.get(i).and_then(|(_, _, b)| patch::parse(b)).map(|p| patch_json(&p)).unwrap_or_default();
    s.io = json.into_bytes();
    s.io.len()
}

/// Load the `.odin` file placed in io. Returns the JSON length now in io, or 0 if unreadable.
#[no_mangle]
pub extern "C" fn fr_load_odin() -> usize {
    let s = st();
    let Some(p) = patch::parse(&s.io) else { return 0 };
    s.inst.load_patch(&p);
    s.preset = -1;
    s.io = patch_json(&p).into_bytes();
    s.io.len()
}

#[no_mangle]
pub extern "C" fn fr_preset() -> i32 {
    st().preset
}
#[no_mangle]
pub extern "C" fn fr_active_voices() -> usize {
    st().inst.active_voices()
}
#[no_mangle]
pub extern "C" fn fr_arp_step() -> i32 {
    st().inst.arp_step
}

/// One cycle (WT_LEN floats) of fixed wave `wt`, its fullest sub-table, for drawing.
#[no_mangle]
pub extern "C" fn fr_table(wt: usize) -> *const f32 {
    let s = st();
    s.bank.get(wt.min(NUM_WAVETABLES - 1), 0).as_ptr()
}
#[no_mangle]
pub extern "C" fn fr_table_len() -> usize {
    let _ = SUBTABLES;
    WT_LEN
}

/// Odin dropdown value -> table index. kind 0 = vector/PM, 1 = FM carrier/modulator, 2 = chiptune.
#[no_mangle]
pub extern "C" fn fr_map(kind: u32, input: i32) -> i32 {
    (match kind {
        0 => map_vector(input),
        1 => map_fm(input),
        _ => map_chiptune(input),
    }) as i32
}

const LFO_DATA: &[u8] = include_bytes!("../../data/lfo_tables.bin");
static mut LFO_BUF: [f32; WT_LEN] = [0.0; WT_LEN];

/// One cycle of the LFO waveform selector value `sel` (Odin's LFO dropdown), for drawing.
/// Sample & hold (7) and drawn waves come back as a sine; the panel draws those itself.
#[no_mangle]
#[allow(static_mut_refs)]
pub extern "C" fn fr_lfo_wave(sel: i32) -> *const f32 {
    let shape = if sel <= 6 { sel.max(0) } else if sel == 7 { 0 } else { sel - 1 };
    let s = st();
    let buf = unsafe { &mut LFO_BUF };
    let lfo = |i: usize, buf: &mut [f32; WT_LEN]| {
        for (k, v) in buf.iter_mut().enumerate() {
            let o = (i * WT_LEN + k) * 4;
            *v = if o + 4 <= LFO_DATA.len() { f32::from_le_bytes([LFO_DATA[o], LFO_DATA[o + 1], LFO_DATA[o + 2], LFO_DATA[o + 3]]) } else { 0.0 };
        }
    };
    match shape {
        1 => buf.copy_from_slice(s.bank.get(5, 0)),
        2 => buf.copy_from_slice(s.bank.get(6, 0)),
        3..=6 => lfo((shape + 6) as usize, buf),
        7..=15 => lfo((shape - 7) as usize, buf),
        _ => buf.copy_from_slice(s.bank.get(0, 0)),
    }
    buf.as_ptr()
}

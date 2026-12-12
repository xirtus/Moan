// SPDX-License-Identifier: GPL-3.0-only
//! SYMP Halcyon for the browser: a C-ABI surface over the engine, built as a
//! WebAssembly module with no imports and driven from an AudioWorklet by `studio/`.
#![allow(clippy::missing_safety_doc)]
use std::fmt::Write;
use symp_halcyon::{SympHalcyonEngine, NUM_PARAMS, PARAMS, VOICES};
use symp_model::{SympEvent, SympEventKind, SympInstrument};

pub const MAX_FRAMES: usize = 128;

struct State {
    inst: SympHalcyonEngine,
    out_l: [f32; MAX_FRAMES],
    out_r: [f32; MAX_FRAMES],
    events: Vec<SympEvent>,
    text: String,
    inbuf: Vec<u8>,
    levels: [f32; VOICES],
    params: [f32; NUM_PARAMS],
}

static mut STATE: Option<Box<State>> = None;

#[allow(static_mut_refs)]
fn st() -> &'static mut State {
    unsafe { STATE.as_deref_mut().expect("hc_init first") }
}

fn esc(s: &str) -> String { s.replace('\\', "\\\\").replace('"', "\\\"") }

#[no_mangle]
pub extern "C" fn hc_init(sr: f32) {
    unsafe {
        STATE = Some(Box::new(State {
            inst: SympHalcyonEngine::new(sr),
            out_l: [0.0; MAX_FRAMES],
            out_r: [0.0; MAX_FRAMES],
            events: Vec::with_capacity(256),
            text: String::with_capacity(4096),
            inbuf: Vec::new(),
            levels: [0.0; VOICES],
            params: [0.0; NUM_PARAMS],
        }));
    }
}

#[no_mangle] pub extern "C" fn hc_out_l() -> *const f32 { st().out_l.as_ptr() }
#[no_mangle] pub extern "C" fn hc_out_r() -> *const f32 { st().out_r.as_ptr() }
#[no_mangle] pub extern "C" fn hc_levels() -> *const f32 { let s = st(); s.levels = s.inst.voice_levels(); s.levels.as_ptr() }
#[no_mangle] pub extern "C" fn hc_num_params() -> u32 { NUM_PARAMS as u32 }

#[no_mangle]
pub extern "C" fn hc_note_on(note: u32, vel: f32) {
    st().events.push(SympEvent { sample_offset: 0, kind: SympEventKind::NoteOn { note: note.min(127) as u8, velocity: vel } });
}
#[no_mangle]
pub extern "C" fn hc_note_off(note: u32) {
    st().events.push(SympEvent { sample_offset: 0, kind: SympEventKind::NoteOff { note: note.min(127) as u8 } });
}
#[no_mangle]
pub extern "C" fn hc_bend(semis: f32) {
    st().events.push(SympEvent { sample_offset: 0, kind: SympEventKind::PitchBend { semitones: semis } });
}
#[no_mangle]
pub extern "C" fn hc_cc(cc: u32, value: f32) {
    st().events.push(SympEvent { sample_offset: 0, kind: SympEventKind::ControlChange { cc: cc as u8, value } });
}
#[no_mangle]
pub extern "C" fn hc_pressure(p: f32) {
    st().events.push(SympEvent { sample_offset: 0, kind: SympEventKind::ChannelPressure { pressure: p } });
}
#[no_mangle] pub extern "C" fn hc_set_param(id: u32, v: f32) { st().inst.set_param(id, v) }
#[no_mangle] pub extern "C" fn hc_get_param(id: u32) -> f32 { st().inst.get_param(id) }
#[no_mangle]
pub extern "C" fn hc_params() -> *const f32 {
    let s = st();
    for i in 0..NUM_PARAMS { s.params[i] = s.inst.get_param(i as u32); }
    s.params.as_ptr()
}
#[no_mangle] pub extern "C" fn hc_preset_count() -> u32 { st().inst.preset_count() as u32 }
#[no_mangle] pub extern "C" fn hc_load_preset(i: u32) { st().inst.load_preset(i as usize) }
#[no_mangle] pub extern "C" fn hc_current_preset() -> u32 { st().inst.current_preset() as u32 }

/// Reserve `len` bytes for a file the page copies in, then call `hc_import`.
#[no_mangle]
pub extern "C" fn hc_in_buf(len: u32) -> *mut u8 {
    let s = st();
    s.inbuf.clear();
    s.inbuf.resize(len as usize, 0);
    s.inbuf.as_mut_ptr()
}
/// Import every tone found in the buffer; returns how many.
#[no_mangle]
pub extern "C" fn hc_import() -> u32 {
    let s = st();
    let data = std::mem::take(&mut s.inbuf);
    let n = s.inst.import_sysex(&data);
    n as u32
}

/// JSON with params and preset names; returns pointer, length via `hc_text_len`.
#[no_mangle]
pub extern "C" fn hc_meta() -> *const u8 {
    let s = st();
    s.text.clear();
    s.text.push_str("{\"params\":[");
    for (i, p) in PARAMS.iter().enumerate() {
        let _ = write!(s.text, "{}{{\"id\":{},\"name\":\"{}\",\"min\":{},\"max\":{},\"def\":{},\"stepped\":{}}}",
            if i > 0 { "," } else { "" }, p.id, esc(p.name), p.min, p.max, p.default, p.is_stepped);
    }
    s.text.push_str("],\"presets\":[");
    for i in 0..s.inst.preset_count() {
        let _ = write!(s.text, "{}\"{}\"", if i > 0 { "," } else { "" }, esc(s.inst.preset_name(i)));
    }
    s.text.push_str("]}");
    s.text.as_ptr()
}
#[no_mangle] pub extern "C" fn hc_text_len() -> u32 { st().text.len() as u32 }

#[no_mangle]
pub extern "C" fn hc_process(frames: u32) {
    let s = st();
    let n = (frames as usize).min(MAX_FRAMES);
    let ev = std::mem::take(&mut s.events);
    s.inst.process(&ev, &mut s.out_l[..n], &mut s.out_r[..n]);
    s.events = ev;
    s.events.clear();
}

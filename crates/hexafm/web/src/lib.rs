// SPDX-License-Identifier: GPL-3.0-or-later
//! SYMP HexaFM for the browser: a C-ABI surface over [`symp_hexafm::HexaFm`], built as a
//! WebAssembly module with no imports and driven from an AudioWorklet by `studio/`.
//! All calls happen on the worklet thread.
#![allow(clippy::missing_safety_doc)]
use std::fmt::Write;

use symp_hexafm::{cart, HexaFm, Voice, PRESET_COUNT};
use symp_model::SympInstrument;

pub const MAX_FRAMES: usize = 128;

struct State {
    inst: HexaFm,
    out: [f32; MAX_FRAMES],
    meta: String,
    io: Vec<u8>,
    user: Vec<Voice>,
    status: [i32; 16],
}

static mut STATE: Option<Box<State>> = None;

#[allow(static_mut_refs)]
fn st() -> &'static mut State {
    unsafe { STATE.as_deref_mut().expect("hx_init first") }
}

fn esc(s: &str) -> String {
    s.replace('\\', "\\\\").replace('"', "\\\"")
}

fn build_meta(inst: &HexaFm) -> String {
    let mut m = String::from("{\"params\":[");
    for (i, p) in inst.param_specs().iter().enumerate() {
        let _ = write!(m, "{}{{\"id\":{},\"name\":\"{}\",\"group\":\"{}\",\"min\":{},\"max\":{},\"def\":{}}}", if i > 0 { "," } else { "" }, p.id, esc(p.name), esc(p.group), p.min, p.max, p.default);
    }
    m.push_str("],\"presets\":[");
    for i in 0..PRESET_COUNT {
        let pm = inst.preset_meta(i);
        let _ = write!(m, "{}[\"{}\",\"{}\"]", if i > 0 { "," } else { "" }, esc(pm.name), esc(pm.category));
    }
    m.push_str("]}");
    m
}

#[no_mangle]
pub extern "C" fn hx_init(sample_rate: f32) {
    let inst = HexaFm::new(sample_rate);
    let meta = build_meta(&inst);
    unsafe {
        STATE = Some(Box::new(State { inst, out: [0.0; MAX_FRAMES], meta, io: Vec::new(), user: Vec::new(), status: [0; 16] }));
    }
}

#[no_mangle]
pub extern "C" fn hx_meta_ptr() -> *const u8 {
    st().meta.as_ptr()
}
#[no_mangle]
pub extern "C" fn hx_meta_len() -> usize {
    st().meta.len()
}
#[no_mangle]
pub extern "C" fn hx_out() -> *const f32 {
    st().out.as_ptr()
}

#[no_mangle]
pub extern "C" fn hx_render(frames: usize) {
    let s = st();
    let n = frames.min(MAX_FRAMES);
    s.inst.render_mono(&mut s.out[..n]);
}

#[no_mangle]
pub extern "C" fn hx_note_on(note: u32, vel: u32) {
    st().inst.note_on(note.min(127) as u8, vel.min(127) as u8);
}
#[no_mangle]
pub extern "C" fn hx_note_off(note: u32) {
    st().inst.note_off(note.min(127) as u8);
}
#[no_mangle]
pub extern "C" fn hx_cc(cc: u32, value: u32) {
    st().inst.control_change(cc.min(127) as u8, value.min(127) as u8);
}
#[no_mangle]
pub extern "C" fn hx_bend(norm: f32) {
    st().inst.set_pitch_wheel(norm);
}
#[no_mangle]
pub extern "C" fn hx_aftertouch(v: u32) {
    st().inst.aftertouch(v.min(127) as u8);
}
#[no_mangle]
pub extern "C" fn hx_panic() {
    st().inst.panic();
}
#[no_mangle]
pub extern "C" fn hx_set_param(id: u32, v: f32) {
    st().inst.set_param(id, v);
}
#[no_mangle]
pub extern "C" fn hx_get_param(id: u32) -> f32 {
    st().inst.get_param(id)
}
#[no_mangle]
pub extern "C" fn hx_load_preset(i: usize) {
    st().inst.load_preset(i);
}
#[no_mangle]
pub extern "C" fn hx_preset() -> usize {
    st().inst.current_preset()
}
#[no_mangle]
pub extern "C" fn hx_active_voices() -> usize {
    st().inst.active_voices()
}
#[no_mangle]
pub extern "C" fn hx_peak() -> f32 {
    st().inst.peak()
}

/// Operator amplitudes (6, Q24-ish linear) + envelope stages (6) + pitch EG stage, for the UI.
#[no_mangle]
pub extern "C" fn hx_status() -> *const i32 {
    let s = st();
    let v = s.inst.voice_status();
    for i in 0..6 {
        s.status[i] = v.amp[i] as i32;
        s.status[6 + i] = v.amp_step[i] as i32;
    }
    s.status[12] = v.pitch_step as i32;
    s.status[13] = s.inst.active_voices() as i32;
    s.status.as_ptr()
}

/// Scratch buffer shared with JS for SysEx in and out.
#[no_mangle]
pub extern "C" fn hx_io(len: usize) -> *mut u8 {
    let s = st();
    s.io.clear();
    s.io.resize(len, 0);
    s.io.as_mut_ptr()
}
#[no_mangle]
pub extern "C" fn hx_io_len() -> usize {
    st().io.len()
}

/// Parse the SysEx placed in the io buffer into the user bank. Returns the voice count
/// (negative on error; -1 = not DX7 data).
#[no_mangle]
pub extern "C" fn hx_load_syx() -> i32 {
    let s = st();
    match cart::parse(&s.io) {
        Ok((v, _ok)) => {
            let n = v.len() as i32;
            s.user = v;
            if let Some(first) = s.user.first() {
                s.inst.set_voice(first);
            }
            n
        }
        Err(_) => -1,
    }
}

#[no_mangle]
pub extern "C" fn hx_user_voice(i: usize) {
    let s = st();
    if let Some(v) = s.user.get(i).copied() {
        s.inst.set_voice(&v);
    }
}

/// Copy the user bank's names (10 chars each, padded) into io; returns its length.
#[no_mangle]
pub extern "C" fn hx_user_names() -> usize {
    let s = st();
    let mut out = Vec::with_capacity(s.user.len() * 10);
    for v in &s.user {
        out.extend_from_slice(&v[145..155]);
    }
    s.io = out;
    s.io.len()
}

/// Write the edit buffer as a single-voice SysEx into io; returns its length.
#[no_mangle]
pub extern "C" fn hx_export_voice() -> usize {
    let s = st();
    s.io = cart::encode_single(s.inst.voice());
    s.io.len()
}

/// Rename the edit buffer from the first 10 bytes of io.
#[no_mangle]
pub extern "C" fn hx_set_name() {
    let s = st();
    let mut v = *s.inst.voice();
    for i in 0..10 {
        let c = s.io.get(i).copied().unwrap_or(b' ');
        v[145 + i] = if (32..127).contains(&c) { c } else { b' ' };
    }
    s.inst.set_voice(&v);
}

/// Pointer to the io scratch buffer (valid until the next hx_io call).
#[no_mangle]
pub extern "C" fn hx_io_ptr() -> *const u8 {
    st().io.as_ptr()
}

/// Pointer to the current 156-byte voice (bytes 145..155 are the name).
#[no_mangle]
pub extern "C" fn hx_voice_ptr() -> *const u8 {
    st().inst.voice().as_ptr()
}

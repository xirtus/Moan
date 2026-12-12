// SPDX-License-Identifier: GPL-3.0-or-later
//! SYMP Riptide for the browser: a C-ABI surface over [`symp_riptide::Riptide`], built as a
//! WebAssembly module with no imports, driven from an AudioWorklet by `studio/`.
//!
//! All calls happen on the worklet thread. Audio is rendered into two fixed 128-sample
//! buffers the page reads through `rt_out_l` / `rt_out_r`.
#![allow(clippy::missing_safety_doc)]
use std::fmt::Write;

use symp_model::SympInstrument;
use symp_riptide::Riptide;
use symp_riptide_core::consts::*;
use symp_riptide_core::params::{gid, sid, PData, ValType};

pub const MAX_FRAMES: usize = 128;

struct State {
    inst: Riptide,
    out_l: [f32; MAX_FRAMES],
    out_r: [f32; MAX_FRAMES],
    meta: String,
    telem: [f32; 16],
}

static mut STATE: Option<Box<State>> = None;

#[allow(static_mut_refs)]
fn st() -> &'static mut State {
    unsafe { STATE.as_deref_mut().expect("rt_init first") }
}

const OSC_NAMES: [&str; N_OSC_TYPES] = ["Classic", "Sine", "Wavetable", "S&H Noise", "Audio In", "FM3", "FM2", "Window", "Modern", "String", "Twist", "Alias"];
const FX_NAMES: [&str; N_FX_TYPES] = [
    "Off", "Delay", "Reverb 1", "Phaser", "Rotary", "Distortion", "EQ", "Freq Shift", "Conditioner", "Chorus", "Vocoder", "Reverb 2", "Flanger", "Ring Mod", "Airwindows", "Neuron", "Graphic EQ", "Resonator", "CHOW", "Exciter", "Ensemble", "Combulator", "Nimbus", "Tape", "Treemonster", "Waveshaper", "Mid-Side Tool", "Spring Reverb", "Bonsai", "Audio Input", "Floaty Delay", "Convolution",
];
const FILTER_CONFIGS: [&str; 8] = ["Serial 1", "Serial 2", "Serial 3", "Dual 1", "Dual 2", "Stereo", "Ring", "Wide"];
const PLAY_MODES: [&str; 6] = ["Poly", "Mono", "Mono ST", "Mono FP", "Mono ST+FP", "Latch"];
const FM_MODES: [&str; 4] = ["Off", "2 > 1", "3 > 2 > 1", "2 & 3 > 1"];

fn esc(s: &str) -> String {
    s.replace('\\', "\\\\").replace('"', "\\\"")
}

fn list(out: &mut String, key: &str, items: &[&str]) {
    let _ = write!(out, "\"{key}\":[");
    for (i, n) in items.iter().enumerate() {
        let _ = write!(out, "{}\"{}\"", if i > 0 { "," } else { "" }, esc(n));
    }
    out.push_str("],");
}

fn build_meta(inst: &Riptide) -> String {
    let mut m = String::from("{");
    m.push_str("\"params\":[");
    for (i, p) in inst.param_specs().iter().enumerate() {
        let _ = write!(
            m,
            "{}{{\"id\":{},\"name\":\"{}\",\"group\":\"{}\",\"min\":{},\"max\":{},\"def\":{},\"stepped\":{}}}",
            if i > 0 { "," } else { "" },
            p.id,
            esc(p.name),
            esc(p.group),
            p.min,
            p.max,
            p.default,
            p.is_stepped
        );
    }
    m.push_str("],\"presets\":[");
    for i in 0..inst.preset_count() {
        let pm = inst.preset_meta(i);
        let _ = write!(m, "{}{{\"name\":\"{}\",\"category\":\"{}\",\"author\":\"{}\"}}", if i > 0 { "," } else { "" }, esc(pm.name), esc(pm.category), esc(pm.author));
    }
    m.push_str("],");
    list(&mut m, "osc", &OSC_NAMES);
    list(&mut m, "fx", &FX_NAMES);
    list(&mut m, "filters", &symp_riptide_filters::config::FILTER_TYPE_NAMES);
    list(&mut m, "shapers", &symp_riptide_filters::waveshapers::WST_NAMES);
    list(&mut m, "configs", &FILTER_CONFIGS);
    list(&mut m, "playmodes", &PLAY_MODES);
    list(&mut m, "fm", &FM_MODES);
    let _ = write!(m, "\"sid\":{{\"osc0\":{},\"oscStride\":12,\"type\":{},\"octave\":{},\"pitch\":{},\"p0\":{},\"f1type\":{},\"f1sub\":{},\"f1cut\":{},\"f1res\":{},\"f1env\":{},\"f1kt\":{},\"f2type\":{},\"f2sub\":{},\"f2cut\":{},\"f2res\":{},\"f2env\":{},\"wstype\":{},\"wsdrive\":{},\"config\":{},\"feedback\":{},\"balance\":{},\"env0\":{},\"envStride\":8,\"lfo0\":{},\"lfoStride\":13,\"lvl\":[{},{},{},{},{},{}],\"mute\":[{},{},{},{},{},{}],\"volume\":{},\"pan\":{},\"width\":{},\"polymode\":{},\"porta\":{},\"fmswitch\":{},\"fmdepth\":{},\"drift\":{},\"noisecol\":{},\"send\":{}}},",
        sid::osc(0), sid::OSC_TYPE, sid::OSC_OCTAVE, sid::OSC_PITCH, sid::OSC_P0,
        sid::F1_TYPE, sid::F1_SUBTYPE, sid::F1_CUTOFF, sid::F1_RESONANCE, sid::F1_ENVMOD, sid::F1_KEYTRACK,
        sid::F2_TYPE, sid::F2_SUBTYPE, sid::F2_CUTOFF, sid::F2_RESONANCE, sid::F2_ENVMOD,
        sid::WS_TYPE, sid::WS_DRIVE, sid::FB_CONFIG, sid::FEEDBACK, sid::F_BALANCE,
        sid::env(0), sid::lfo(0),
        sid::LEVEL_O1, sid::LEVEL_O2, sid::LEVEL_O3, sid::LEVEL_RING12, sid::LEVEL_RING23, sid::LEVEL_NOISE,
        sid::MUTE_O1, sid::MUTE_O2, sid::MUTE_O3, sid::MUTE_RING12, sid::MUTE_RING23, sid::MUTE_NOISE,
        sid::VOLUME, sid::PAN, sid::WIDTH, sid::POLYMODE, sid::PORTAMENTO, sid::FM_SWITCH, sid::FM_DEPTH, sid::DRIFT, sid::NOISE_COLOUR, sid::SEND_LEVEL);
    let _ = write!(m, "\"gid\":{{\"volume\":{},\"fx0\":{},\"fxStride\":13,\"fxret\":{},\"scenemode\":{},\"active\":{}}}", gid::VOLUME, gid::fx(0), gid::FX_RETURN, gid::SCENEMODE, gid::SCENE_ACTIVE);
    m.push('}');
    m
}

#[no_mangle]
pub extern "C" fn rt_init(sample_rate: f32) {
    let inst = Riptide::with_library(sample_rate);
    let meta = build_meta(&inst);
    unsafe {
        STATE = Some(Box::new(State { inst, out_l: [0.0; MAX_FRAMES], out_r: [0.0; MAX_FRAMES], meta, telem: [0.0; 16] }));
    }
}

#[no_mangle]
pub extern "C" fn rt_meta_ptr() -> *const u8 {
    st().meta.as_ptr()
}
#[no_mangle]
pub extern "C" fn rt_meta_len() -> usize {
    st().meta.len()
}
#[no_mangle]
pub extern "C" fn rt_out_l() -> *const f32 {
    st().out_l.as_ptr()
}
#[no_mangle]
pub extern "C" fn rt_out_r() -> *const f32 {
    st().out_r.as_ptr()
}
#[no_mangle]
pub extern "C" fn rt_telemetry() -> *const f32 {
    st().telem.as_ptr()
}

/// Render `frames` (at most 128) into the output buffers.
#[no_mangle]
pub extern "C" fn rt_process(frames: usize) {
    let s = st();
    let n = frames.min(MAX_FRAMES);
    let (l, r) = (&mut s.out_l[..n], &mut s.out_r[..n]);
    s.inst.process(&[], l, r);
    let syn = s.inst.synth();
    s.telem[0] = syn.vu_peak[0];
    s.telem[1] = syn.vu_peak[1];
    s.telem[2] = (syn.voice_count(0) + syn.voice_count(1)) as f32;
    for i in 0..8 {
        s.telem[3 + i] = syn.macro01(i);
    }
}

#[no_mangle]
pub extern "C" fn rt_note_on(note: u32, velocity: f32) {
    let v = (velocity.clamp(0.0, 1.0) * 127.0).round().max(1.0) as i32;
    st().inst.synth_mut().play_note(0, (note & 127) as i32, v, 0, -1, -1);
}
#[no_mangle]
pub extern "C" fn rt_note_off(note: u32) {
    st().inst.synth_mut().release_note(0, (note & 127) as i32, 0, -1);
}
#[no_mangle]
pub extern "C" fn rt_all_notes_off() {
    st().inst.synth_mut().all_notes_off();
}
#[no_mangle]
pub extern "C" fn rt_panic() {
    st().inst.reset();
}
#[no_mangle]
pub extern "C" fn rt_cc(cc: u32, value01: f32) {
    st().inst.synth_mut().channel_controller(0, cc as i32, (value01.clamp(0.0, 1.0) * 127.0).round() as i32);
}
#[no_mangle]
pub extern "C" fn rt_pitch_bend(bipolar: f32) {
    st().inst.synth_mut().pitch_bend(0, (bipolar.clamp(-1.0, 1.0) * 8191.0) as i32);
}

#[no_mangle]
pub extern "C" fn rt_set_param(id: u32, v: f32) {
    st().inst.set_param(id, v);
}
#[no_mangle]
pub extern "C" fn rt_get_param(id: u32) -> f32 {
    st().inst.get_param(id)
}
#[no_mangle]
pub extern "C" fn rt_load_preset(i: usize) {
    st().inst.load_preset(i);
}
#[no_mangle]
pub extern "C" fn rt_current_preset() -> usize {
    st().inst.current_preset()
}

fn scene_ok(sc: u32, id: u32) -> bool {
    (sc as usize) < N_SCENES && (id as usize) < N_SCENE_PARAMS
}

/// Scene parameter as 0..1 over its range.
#[no_mangle]
pub extern "C" fn rt_scene_get01(sc: u32, id: u32) -> f32 {
    if !scene_ok(sc, id) {
        return 0.0;
    }
    st().inst.synth().patch.scenes[sc as usize][id as usize].get_value_f01()
}
#[no_mangle]
pub extern "C" fn rt_scene_set01(sc: u32, id: u32, v: f32) {
    if !scene_ok(sc, id) {
        return;
    }
    let syn = st().inst.synth_mut();
    let mut p = syn.patch.scenes[sc as usize][id as usize].clone();
    p.set_value_f01(v);
    syn.set_scene_param(sc as usize, id as usize, p.val);
}
/// Raw scene value (the float for float params, the integer otherwise).
#[no_mangle]
pub extern "C" fn rt_scene_raw(sc: u32, id: u32) -> f32 {
    if !scene_ok(sc, id) {
        return 0.0;
    }
    let p = &st().inst.synth().patch.scenes[sc as usize][id as usize];
    match p.valtype {
        ValType::Float => p.val.f,
        _ => p.val.i as f32,
    }
}
#[no_mangle]
pub extern "C" fn rt_scene_set_int(sc: u32, id: u32, v: i32) {
    if !scene_ok(sc, id) {
        return;
    }
    let syn = st().inst.synth_mut();
    let p = &syn.patch.scenes[sc as usize][id as usize];
    let v = v.clamp(p.val_min.i, p.val_max.i);
    syn.set_scene_param(sc as usize, id as usize, PData { i: v, f: 0.0 });
}
#[no_mangle]
pub extern "C" fn rt_set_osc_type(sc: u32, osc: u32, t: i32) {
    if (sc as usize) < N_SCENES && (osc as usize) < N_OSCS {
        st().inst.synth_mut().set_osc_type(sc as usize, osc as usize, OscType::from_i32(t));
    }
}
#[no_mangle]
pub extern "C" fn rt_set_fx_type(slot: u32, t: i32) {
    if (slot as usize) < N_FX_SLOTS {
        st().inst.synth_mut().set_fx_type(slot as usize, FxType::from_i32(t));
    }
}
#[no_mangle]
pub extern "C" fn rt_global_get01(id: u32) -> f32 {
    st().inst.synth().patch.globals.get(id as usize).map(|p| p.get_value_f01()).unwrap_or(0.0)
}
#[no_mangle]
pub extern "C" fn rt_global_raw(id: u32) -> f32 {
    match st().inst.synth().patch.globals.get(id as usize) {
        Some(p) if p.valtype == ValType::Float => p.val.f,
        Some(p) => p.val.i as f32,
        None => 0.0,
    }
}
#[no_mangle]
pub extern "C" fn rt_global_set01(id: u32, v: f32) {
    let syn = st().inst.synth_mut();
    if let Some(p) = syn.patch.globals.get(id as usize) {
        let mut p = p.clone();
        p.set_value_f01(v);
        syn.set_global_param(id as usize, p.val);
    }
}
/// Label of a scene parameter as the current oscillator / effect type names it.
#[no_mangle]
pub extern "C" fn rt_scene_label(sc: u32, id: u32, buf: *mut u8, cap: usize) -> usize {
    if !scene_ok(sc, id) || buf.is_null() {
        return 0;
    }
    let p = &st().inst.synth().patch.scenes[sc as usize][id as usize];
    let lbl = if p.label.is_empty() { p.name } else { p.label };
    let n = lbl.len().min(cap);
    unsafe { core::ptr::copy_nonoverlapping(lbl.as_ptr(), buf, n) };
    n
}
#[no_mangle]
pub extern "C" fn rt_scene_deactivated(sc: u32, id: u32) -> u32 {
    if !scene_ok(sc, id) {
        return 0;
    }
    st().inst.synth().patch.scenes[sc as usize][id as usize].deactivated as u32
}

/// Scratch buffer the page writes labels into.
static mut SCRATCH: [u8; 256] = [0; 256];
#[no_mangle]
#[allow(static_mut_refs)]
pub extern "C" fn rt_scratch() -> *mut u8 {
    unsafe { SCRATCH.as_mut_ptr() }
}

/// Label of a global parameter (effect slots name theirs per effect type). Empty when unused.
#[no_mangle]
pub extern "C" fn rt_global_label(id: u32, buf: *mut u8, cap: usize) -> usize {
    let Some(p) = st().inst.synth().patch.globals.get(id as usize) else { return 0 };
    if buf.is_null() {
        return 0;
    }
    let lbl = p.label;
    let n = lbl.len().min(cap);
    unsafe { core::ptr::copy_nonoverlapping(lbl.as_ptr(), buf, n) };
    n
}
#[no_mangle]
pub extern "C" fn rt_global_set_int(id: u32, v: i32) {
    let syn = st().inst.synth_mut();
    if let Some(p) = syn.patch.globals.get(id as usize) {
        let v = v.clamp(p.val_min.i, p.val_max.i);
        syn.set_global_param(id as usize, PData { i: v, f: 0.0 });
    }
}
#[no_mangle]
pub extern "C" fn rt_scene_bipolar(sc: u32, id: u32) -> u32 {
    if !scene_ok(sc, id) {
        return 0;
    }
    let p = &st().inst.synth().patch.scenes[sc as usize][id as usize];
    (p.valtype == ValType::Float && p.val_min.f < 0.0) as u32
}

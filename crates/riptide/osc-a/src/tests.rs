// SPDX-License-Identifier: GPL-3.0-or-later
//! Unit tests for the osc-a oscillators, plus a test-only port of Surge XT
//! `Wavetable::BuildWT` / `MipMapWT` (`dsp/Wavetable.cpp`, Copyright the Surge Synth Team /
//! Vember Audio, GPL-3.0-or-later) to build small wavetables with the exact upstream layout.
extern crate std;
use std::boxed::Box;
use std::vec;
use std::vec::Vec;

use crate::*;
use symp_riptide_core::consts::*;
use symp_riptide_core::ctrltypes::Ct;
use symp_riptide_core::osc::{OscCtx, Oscillator};
use symp_riptide_core::params::{build_scene_params, sid, OscParams, PData, Parameter};
use symp_riptide_core::storage::Storage;
use symp_riptide_core::wavetable::{wtflags, Wavetable, MAX_MIPMAP_LEVELS, MAX_SUBTABLES};

// ---------------------------------------------------------------------------------------------
// Test wavetable builder (port of Surge BuildWT / MipMapWT)
// ---------------------------------------------------------------------------------------------

const FIRIPOL_I16_N: usize = 8;
const FIROFFSET_I16: usize = 4;

const HRFILTER: [f32; 63] = [
    -9.637663112e-008,
    -2.216513622e-006,
    -1.200509132e-006,
    1.79627641e-005,
    1.773084477e-005,
    -5.898886593e-005,
    -8.980041457e-005,
    0.0001233910152,
    0.0002964516752,
    -0.0001573183545,
    -0.0007465034723,
    1.204636671e-018,
    0.001525280299,
    0.0006605535164,
    -0.002588451374,
    -0.002282966627,
    0.003618633142,
    0.005384810269,
    -0.003885820275,
    -0.01036664937,
    0.002154163085,
    0.0172905419,
    0.003383208299,
    -0.02569983155,
    -0.01536878385,
    0.03457865119,
    0.0387589559,
    -0.04251147807,
    -0.0895993337,
    0.04802387953,
    0.3125254214,
    0.4499996006,
    0.3125254214,
    0.04802387953,
    -0.0895993337,
    -0.04251147807,
    0.0387589559,
    0.03457865119,
    -0.01536878385,
    -0.02569983155,
    0.003383208299,
    0.0172905419,
    0.002154163085,
    -0.01036664937,
    -0.003885820275,
    0.005384810269,
    0.003618633142,
    -0.002282966627,
    -0.002588451374,
    0.0006605535164,
    0.001525280299,
    1.204636671e-018,
    -0.0007465034723,
    -0.0001573183545,
    0.0002964516752,
    0.0001233910152,
    -8.980041457e-005,
    -5.898886593e-005,
    1.773084477e-005,
    1.79627641e-005,
    -1.200509132e-006,
    -2.216513622e-006,
    -9.637663112e-008,
];
const HRFILTER_I16: [i64; 64] = [
    1, 33, -8, -48, 31, 72, -74, -92, 143, 95, -240, -66, 364, -14, -505, 168, 642, -416, -748,
    779, 782, -1279, -687, 1951, 375, -2874, 331, 4293, -1957, -7315, 7773, 31275, 31275, 7773,
    -7315, -1957, 4293, 331, -2874, 375, 1951, -687, -1279, 782, 779, -748, -416, 642, 168, -505,
    -14, 364, -66, -240, 95, 143, -92, -74, 72, 31, -48, -8, 33, 1,
];

fn required_wt_size(mut table_size: usize, table_count: usize) -> usize {
    let mut size = 0;
    let tc = table_count + 3;
    while table_size > 0 {
        size += tc * (table_size + FIROFFSET_I16 + FIRIPOL_I16_N);
        table_size >>= 1;
    }
    size
}

fn get_wt_index(
    wave_idx: usize,
    wave_size: usize,
    num_waves: usize,
    mip_map: usize,
    padding: usize,
) -> usize {
    let mut index = wave_idx * ((wave_size >> mip_map) + padding);
    let offset = num_waves * wave_size;
    for i in 0..mip_map {
        index += offset >> i;
        index += padding * num_waves;
    }
    index
}

pub enum WtData<'a> {
    F32(&'a [f32]),
    I16(&'a [i16]),
}

/// Surge `Wavetable::BuildWT(data, header, AppendSilence)` + `MipMapWT`.
pub fn build_wt(
    data: WtData,
    size: usize,
    tables: usize,
    flags: i32,
    append_silence: bool,
) -> Wavetable {
    let mut padding = 0usize;
    if append_silence {
        padding = 3;
    } else if flags & wtflags::IS_SAMPLE != 0 {
        let mut trailing = 0;
        while trailing < 3 && trailing < tables {
            let fi = tables - 1 - trailing;
            let silent = match &data {
                WtData::F32(d) => d[fi * size..(fi + 1) * size].iter().all(|&x| x == 0.0),
                WtData::I16(d) => d[fi * size..(fi + 1) * size].iter().all(|&x| x == 0),
            };
            if !silent {
                break;
            }
            trailing += 1;
        }
        padding = 3 - trailing;
    }
    let req = required_wt_size(size, tables).max(35000);
    let mut wt = Wavetable {
        ever_built: false,
        size: size as i32,
        n_tables: (tables + padding) as u32,
        size_po2: (32 - (size as u32).leading_zeros()) as i32 - 1,
        flags,
        dt: 1.0 / size as f32,
        f32_data: vec![0.0; req],
        i16_data: vec![0; req],
        f32_offsets: vec![[0u32; MAX_SUBTABLES]; MAX_MIPMAP_LEVELS],
        i16_offsets: vec![[0u32; MAX_SUBTABLES]; MAX_MIPMAP_LEVELS],
        name: "test".into(),
    };
    let n_tables = wt.n_tables as usize;
    for j in 0..n_tables {
        wt.f32_offsets[0][j] = get_wt_index(j, size, n_tables, 0, 0) as u32;
        wt.i16_offsets[0][j] = get_wt_index(j, size, n_tables, 0, FIRIPOL_I16_N) as u32;
    }
    for j in n_tables..3 {
        let mut s = size;
        let mut l = 0;
        while s > 0 && l < MAX_MIPMAP_LEVELS {
            wt.f32_offsets[l][j] = get_wt_index(j, size, n_tables, l, 0) as u32;
            s >>= 1;
            l += 1;
        }
    }
    for j in 0..tables {
        let fo = wt.f32_offsets[0][j] as usize;
        let io = wt.i16_offsets[0][j] as usize;
        match &data {
            WtData::I16(d) => {
                let scale = if flags & wtflags::INT16_IS_16 != 0 {
                    1.0f32 / (16384.0 * 2.0)
                } else {
                    1.0f32 / 16384.0
                };
                for i in 0..size {
                    let s = d[j * size + i];
                    wt.i16_data[io + FIROFFSET_I16 + i] = s;
                    wt.f32_data[fo + i] = s as f32 * scale;
                }
            }
            WtData::F32(d) => {
                for i in 0..size {
                    let f = d[j * size + i];
                    wt.f32_data[fo + i] = f;
                    wt.i16_data[io + FIROFFSET_I16 + i] =
                        ((f * 16384.0) as i32).clamp(-16384, 16383) as i16;
                }
            }
        }
    }
    for j in 0..tables {
        let io = wt.i16_offsets[0][j] as usize;
        for k in 0..FIROFFSET_I16 {
            wt.i16_data[io + size + FIROFFSET_I16 + k] = wt.i16_data[io + FIROFFSET_I16 + k];
        }
        for k in 0..FIROFFSET_I16 {
            wt.i16_data[io + k] = wt.i16_data[io + size + k];
        }
    }
    // MipMapWT
    let mut levels = 1;
    while (1 << levels) < size && levels < MAX_MIPMAP_LEVELS {
        levels += 1;
    }
    let ns = n_tables;
    for l in 1..levels {
        let psize = size >> (l - 1);
        let lsize = size >> l;
        for s in 0..ns {
            let fo = get_wt_index(s, size, n_tables, l, 0);
            let io = get_wt_index(s, size, n_tables, l, FIRIPOL_I16_N);
            wt.f32_offsets[l][s] = fo as u32;
            wt.i16_offsets[l][s] = io as u32;
            let pf = |wt: &Wavetable, t: usize, i: usize| {
                wt.f32_data[wt.f32_offsets[l - 1][t] as usize + i]
            };
            let pi = |wt: &Wavetable, t: usize, i: usize| {
                wt.i16_data[wt.i16_offsets[l - 1][t] as usize + i] as i64
            };
            for i in 0..lsize {
                let mut acc = 0.0f32;
                let mut ival: i64 = 0;
                if flags & wtflags::IS_SAMPLE != 0 {
                    for a in 0..63i32 {
                        let srcindex = ((i as i32) << 1) + a - 31;
                        let srctable = (s as i32 + srcindex / psize as i32).max(0) as usize;
                        let srcindex = (srcindex & (psize as i32 - 1)) as usize;
                        if srctable < ns {
                            acc += HRFILTER[a as usize] * pf(&wt, srctable, srcindex);
                            ival += HRFILTER_I16[a as usize]
                                * pi(&wt, srctable, srcindex + FIROFFSET_I16);
                        }
                    }
                } else {
                    for a in 0..63i32 {
                        let idx = ((((i as i32) << 1) + a - 31) & (psize as i32 - 1)) as usize;
                        acc += HRFILTER[a as usize] * pf(&wt, s, idx);
                    }
                    for a in 0..63i32 {
                        let idx = ((((i as i32) << 1) + a - 31) & (psize as i32 - 1)) as usize;
                        ival += HRFILTER_I16[a as usize] * pi(&wt, s, idx + FIROFFSET_I16);
                    }
                }
                wt.f32_data[fo + i] = acc;
                wt.i16_data[io + i + FIROFFSET_I16] = (ival >> 16).clamp(-32768, 32767) as i16;
            }
            let to_copy = FIROFFSET_I16.min(lsize);
            for k in 0..to_copy {
                wt.i16_data[io + lsize + FIROFFSET_I16 + k] = wt.i16_data[io + FIROFFSET_I16 + k];
            }
            for k in 0..to_copy {
                wt.i16_data[io + k] = wt.i16_data[io + lsize + k];
            }
        }
    }
    // offsets vectors are indexed by level; trim to the built levels
    wt.f32_offsets.truncate(levels);
    wt.i16_offsets.truncate(levels);
    wt.ever_built = true;
    wt
}

/// A 4-frame, 256-sample test wavetable: sine, triangle, saw, square.
pub fn test_wavetable() -> Wavetable {
    let size = 256;
    let mut d = vec![0.0f32; 4 * size];
    for i in 0..size {
        let x = i as f32 / size as f32;
        d[i] = (2.0 * core::f32::consts::PI * x).sin();
        d[size + i] = if x < 0.5 {
            4.0 * x - 1.0
        } else {
            3.0 - 4.0 * x
        };
        d[2 * size + i] = 2.0 * x - 1.0;
        d[3 * size + i] = if x < 0.5 { 0.9 } else { -0.9 };
    }
    build_wt(WtData::F32(&d), size, 4, 0, false)
}

/// A sample (IS_SAMPLE) wavetable: 8 frames of 64 samples of a decaying sine.
pub fn test_sample_wavetable(looped: bool) -> Wavetable {
    let size = 64;
    let frames = 8;
    let mut d = vec![0.0f32; frames * size];
    for i in 0..frames * size {
        d[i] = (i as f32 * 0.21).sin() * (1.0 - i as f32 / (frames * size) as f32);
    }
    let flags = wtflags::IS_SAMPLE | if looped { wtflags::LOOP_SAMPLE } else { 0 };
    build_wt(WtData::F32(&d), size, frames, flags, false)
}

/// A stand-in for Surge's `windows.wt`: 9 int16 windows of 1024 samples.
pub fn test_window_wt() -> Wavetable {
    let size = 1024;
    let mut d = vec![0i16; 9 * size];
    for w in 0..9 {
        for i in 0..size {
            let x = i as f64 / size as f64;
            let hann = 0.5 - 0.5 * (2.0 * core::f64::consts::PI * x).cos();
            let v = match w {
                0 => hann * 14175.0,
                6 => (2.0 * core::f64::consts::PI * x).sin() * 11585.0,
                7 => {
                    if x < 0.5 {
                        8192.0
                    } else {
                        -8192.0
                    }
                }
                8 => 8192.0,
                _ => hann.powf(1.0 + w as f64 * 0.5) * 12000.0,
            };
            d[w * size + i] = v as i16;
        }
    }
    build_wt(WtData::I16(&d), size, 9, wtflags::INT16, false)
}

// ---------------------------------------------------------------------------------------------
// Rig: one oscillator's parameters, a modulated localcopy, and a Storage
// ---------------------------------------------------------------------------------------------

struct Rig {
    storage: Box<Storage>,
    scene: Vec<Parameter>,
    lc: Vec<PData>,
    osc: usize,
}

impl Rig {
    fn new(t: OscType, sr: f32, scene_idx: usize) -> Rig {
        let mut storage = Storage::new(sr);
        storage.window_wt = test_window_wt();
        let mut scene = build_scene_params(scene_idx, 0);
        let osc = 0;
        let b = sid::osc(osc);
        scene[b + sid::OSC_TYPE].val.i = t as i32;
        for i in 0..N_OSC_PARAMS {
            scene[b + sid::OSC_P0 + i].set_type(Ct::none);
        }
        assert!(init_ctrltypes(t, &mut scene[b..b + 12], scene_idx, osc));
        assert!(init_default_values(t, &mut scene[b..b + 12]));
        let lc = scene.iter().map(|p| p.val).collect();
        Rig {
            storage,
            scene,
            lc,
            osc,
        }
    }
    fn base(&self) -> usize {
        sid::osc(self.osc)
    }
    fn p(&mut self, i: usize) -> &mut Parameter {
        let b = self.base();
        &mut self.scene[b + sid::OSC_P0 + i]
    }
    fn set_f(&mut self, i: usize, v: f32) {
        self.p(i).val.f = v;
        self.sync_lc();
    }
    fn set_i(&mut self, i: usize, v: i32) {
        self.p(i).val.i = v;
        self.sync_lc();
    }
    /// Set a modulated value only (localcopy), leaving the static param alone.
    fn mod_f(&mut self, i: usize, v: f32) {
        let id = self.scene[self.base() + sid::OSC_P0 + i].id_in_scene as usize;
        self.lc[id].f = v;
    }
    fn set_retrigger(&mut self, r: bool) {
        let b = self.base();
        self.scene[b + sid::OSC_RETRIGGER].val.i = r as i32;
    }
    fn sync_lc(&mut self) {
        for (i, p) in self.scene.iter().enumerate() {
            self.lc[i] = p.val;
        }
    }
    fn ctx<'a>(&'a self, wt: Option<&'a Wavetable>) -> OscCtx<'a> {
        let b = self.base();
        OscCtx {
            storage: &self.storage,
            osc: OscParams {
                params: &self.scene[b..b + 12],
                localcopy: &self.lc,
                extra_config: &[],
                wavetable: wt,
            },
        }
    }
}

fn render(
    o: &mut dyn Oscillator,
    rig: &Rig,
    wt: Option<&Wavetable>,
    pitch: f32,
    blocks: usize,
    stereo: bool,
    fm: Option<&[f32; BLOCK_SIZE_OS]>,
    fmdepth: f32,
) -> (Vec<f32>, Vec<f32>) {
    let ctx = rig.ctx(wt);
    o.init(&ctx, pitch, false, false);
    let mut l = Vec::new();
    let mut r = Vec::new();
    for _ in 0..blocks {
        o.process_block(&ctx, pitch, 0.0, stereo, fm, fmdepth);
        l.extend_from_slice(o.output());
        r.extend_from_slice(o.output_r());
    }
    (l, r)
}

fn assert_sane(x: &[f32], bound: f32, what: &str) {
    for (i, v) in x.iter().enumerate() {
        assert!(v.is_finite(), "{what}: non-finite sample {v} at {i}");
        assert!(
            v.abs() <= bound,
            "{what}: sample {v} at {i} exceeds {bound}"
        );
    }
}

fn rms(x: &[f32]) -> f32 {
    (x.iter().map(|v| v * v).sum::<f32>() / x.len() as f32).sqrt()
}

/// Fundamental frequency estimate (Hz) by counting hysteresis-gated upward crossings of the
/// DC-removed signal over the second half of `x` (sample rate `fs`).
fn estimate_freq(x: &[f32], fs: f32) -> f32 {
    let x = &x[x.len() / 2..];
    let mean = x.iter().sum::<f32>() / x.len() as f32;
    let peak = x.iter().map(|v| (v - mean).abs()).fold(0.0, f32::max);
    let th = 0.3 * peak;
    let mut armed = false;
    let mut first = None;
    let mut last = 0;
    let mut count = 0;
    for (i, &v) in x.iter().enumerate() {
        let v = v - mean;
        if v < -th {
            armed = true;
        }
        if armed && v > th {
            armed = false;
            if first.is_none() {
                first = Some(i);
            } else {
                count += 1;
                last = i;
            }
        }
    }
    let first = first.expect("no crossings");
    assert!(count > 2, "too few cycles");
    fs * count as f32 / (last - first) as f32
}

fn note_hz(n: f32) -> f32 {
    440.0 * 2f32.powf((n - 69.0) / 12.0)
}

const SRS: [f32; 3] = [44100.0, 48000.0, 96000.0];

// ---------------------------------------------------------------------------------------------
// Statics
// ---------------------------------------------------------------------------------------------

#[test]
fn statics_dispatch_and_defaults() {
    let mut scene = build_scene_params(0, 0);
    let b = sid::osc(0);
    for t in [
        OscType::Sine,
        OscType::Fm2,
        OscType::Twist,
        OscType::Alias,
        OscType::String,
        OscType::ShNoise,
        OscType::Fm3,
    ] {
        assert!(!init_ctrltypes(t, &mut scene[b..b + 12], 0, 0));
        assert!(!init_default_values(t, &mut scene[b..b + 12]));
        assert!(!handle_streaming_mismatches(
            t,
            &mut scene[b..b + 12],
            10,
            31
        ));
    }

    let r = Rig::new(OscType::Classic, 48000.0, 0);
    let p = |i: usize| &r.scene[b + sid::OSC_P0 + i];
    assert_eq!(p(0).ctrltype, Ct::percent_bipolar);
    assert_eq!(p(0).label, "Shape");
    assert_eq!(p(1).val_default.f, 0.5);
    assert_eq!(p(4).ctrltype, Ct::syncpitch);
    assert_eq!(p(5).ctrltype, Ct::oscspread);
    assert_eq!(p(5).val.f, 0.1);
    assert_eq!(p(6).ctrltype, Ct::osccount);
    assert_eq!(p(6).val.i, 1);

    let r = Rig::new(OscType::Modern, 48000.0, 0);
    let p = |i: usize| &r.scene[b + sid::OSC_P0 + i];
    assert_eq!(p(0).ctrltype, Ct::percent_bipolar_deactivatable);
    assert_eq!(p(0).val.f, 0.5);
    assert_eq!(p(2).ctrltype, Ct::modern_trimix);
    assert_eq!(p(5).val.f, 0.2);
    assert!(!p(0).deactivated && !p(1).deactivated && !p(2).deactivated);

    let mut r = Rig::new(OscType::Wavetable, 48000.0, 0);
    let p = |r: &Rig, i: usize| r.scene[b + sid::OSC_P0 + i].clone();
    assert_eq!(
        p(&r, 0).ctrltype,
        Ct::countedset_percent_extendable_wtdeform
    );
    assert!(p(&r, 0).extend_range);
    assert_eq!(p(&r, 0).deform_type, wavetable::XT_14);
    assert_eq!(p(&r, 6).ctrltype, Ct::osccount_or_playcount);
    r.p(0).extend_range = false;
    handle_streaming_mismatches(OscType::Wavetable, &mut r.scene[b..b + 12], 16, 31);
    assert!(p(&r, 0).extend_range);
    assert_eq!(p(&r, 0).deform_type, wavetable::XT_134_EARLIER);

    let mut r = Rig::new(OscType::Window, 48000.0, 0);
    assert_eq!(p(&r, 3).ctrltype, Ct::freq_audible_deactivatable_hp);
    assert!(p(&r, 3).deactivated && p(&r, 4).deactivated);
    assert_eq!(p(&r, 3).val.f, p(&r, 3).val_min.f);
    assert_eq!(p(&r, 4).val.f, p(&r, 4).val_max.f);
    assert_eq!(p(&r, 2).ctrltype, Ct::wt2window);
    handle_streaming_mismatches(OscType::Window, &mut r.scene[b..b + 12], 15, 31);
    assert_eq!(r.scene[b + sid::OSC_RETRIGGER].val.i, 1);

    let r = Rig::new(OscType::AudioInput, 48000.0, 0);
    assert_eq!(p(&r, 0).ctrltype, Ct::percent_bipolar_stereo);
    assert_eq!(p(&r, 2).ctrltype, Ct::none); // scene A has no scene A controls
    let r = Rig::new(OscType::AudioInput, 48000.0, 1);
    assert_eq!(p(&r, 2).ctrltype, Ct::percent_bipolar_stereo);
    assert_eq!(p(&r, 4).ctrltype, Ct::percent);
    assert_eq!(p(&r, 4).label, "Scene A Mix");

    let mut extra = [0.0f32; 16];
    assert_eq!(init_extra_config(OscType::Classic, &mut extra), Some(0));
    assert_eq!(init_extra_config(OscType::Sine, &mut extra), None);
}

#[test]
fn modern_streaming_reactivates() {
    let mut r = Rig::new(OscType::Modern, 48000.0, 0);
    let b = r.base();
    for i in 0..3 {
        r.p(i).deactivated = true;
    }
    handle_streaming_mismatches(OscType::Modern, &mut r.scene[b..b + 12], 29, 31);
    for i in 0..3 {
        assert!(!r.p(i).deactivated);
    }
}

// ---------------------------------------------------------------------------------------------
// Classic
// ---------------------------------------------------------------------------------------------

#[test]
fn classic_pitch_and_sanity_all_rates() {
    for &sr in &SRS {
        for shape in [-1.0f32, 0.0, 1.0] {
            let mut r = Rig::new(OscType::Classic, sr, 0);
            r.set_retrigger(true);
            r.set_f(classic::CO_SHAPE, shape);
            let mut o = ClassicOscillator::new(&r.storage);
            let (l, _) = render(&mut o, &r, None, 57.0, 400, false, None, 0.0);
            assert_sane(&l, 4.0, "classic");
            assert!(rms(&l) > 0.05, "classic silent at sr {sr} shape {shape}");
            let f = estimate_freq(&l, sr * 2.0);
            // shape +1 at 50% width is two saw ramps per cycle: an octave up
            let expect = if shape > 0.5 {
                2.0 * note_hz(57.0)
            } else {
                note_hz(57.0)
            };
            assert!(
                (f / expect - 1.0).abs() < 0.01,
                "classic freq {f} at sr {sr} shape {shape}"
            );
        }
    }
}

#[test]
fn classic_extremes() {
    let mut master = [0.0f32; BLOCK_SIZE_OS];
    for (i, m) in master.iter_mut().enumerate() {
        *m = (i as f32 * 0.3).sin();
    }
    for &sr in &SRS {
        for character in 0..3 {
            for &(shape, w1, w2, sub, sync, voices, absolute, ext) in &[
                (1.0f32, 0.0f32, 0.0f32, 1.0f32, 60.0f32, 16, false, false),
                (-1.0, 1.0, 1.0, 0.0, 0.0, 7, true, true),
                (0.3, 0.01, 0.99, 0.5, 30.0, 3, true, false),
                (-0.5, 0.999, 0.001, 0.2, 12.0, 2, false, true),
            ] {
                for &pitch in &[-30.0f32, 0.0, 60.0, 127.0, 160.0] {
                    for stereo in [false, true] {
                        for retrig in [false, true] {
                            for fm in [false, true] {
                                let mut r = Rig::new(OscType::Classic, sr, 0);
                                r.set_retrigger(retrig);
                                r.set_f(0, shape);
                                r.set_f(1, w1);
                                r.set_f(2, w2);
                                r.set_f(3, sub);
                                r.set_f(4, sync);
                                r.set_f(5, 1.0);
                                r.set_i(6, voices);
                                r.p(5).absolute = absolute;
                                r.p(5).extend_range = ext;
                                let mut o = ClassicOscillator::new(&r.storage);
                                o.set_character(character);
                                let (l, rr) = render(
                                    &mut o,
                                    &r,
                                    None,
                                    pitch,
                                    40,
                                    stereo,
                                    if fm { Some(&master) } else { None },
                                    0.8,
                                );
                                assert_sane(&l, 50.0, "classic extremes L");
                                if stereo {
                                    assert_sane(&rr, 50.0, "classic extremes R");
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

#[test]
fn classic_free_running_unison_starts_immediately() {
    // #7570: with retrigger off a voice starts mid-cycle, carrying its level, not silent.
    let mut r = Rig::new(OscType::Classic, 48000.0, 0);
    r.set_retrigger(false);
    r.set_i(6, 5);
    let mut o = ClassicOscillator::new(&r.storage);
    let (l, rr) = render(&mut o, &r, None, 40.0, 4, true, None, 0.0);
    assert_sane(&l, 8.0, "L");
    assert_sane(&rr, 8.0, "R");
    assert!(rms(&l[..BLOCK_SIZE_OS]) > 0.01);
}

// ---------------------------------------------------------------------------------------------
// Modern
// ---------------------------------------------------------------------------------------------

#[test]
fn modern_pitch_and_sanity_all_rates() {
    for &sr in &SRS {
        for (saw, pulse, tri) in [(1.0f32, 0.0f32, 0.0f32), (0.0, 1.0, 0.0), (0.0, 0.0, 1.0)] {
            let mut r = Rig::new(OscType::Modern, sr, 0);
            r.set_retrigger(true);
            r.set_f(0, saw);
            r.set_f(1, pulse);
            r.set_f(2, tri);
            let mut o = ModernOscillator::new(&r.storage);
            let (l, _) = render(&mut o, &r, None, 57.0, 400, false, None, 0.0);
            assert_sane(&l, 2.0, "modern");
            assert!(rms(&l) > 0.05, "modern silent sr {sr}");
            let f = estimate_freq(&l, sr * 2.0);
            assert!(
                (f / note_hz(57.0) - 1.0).abs() < 0.01,
                "modern freq {f} sr {sr} ({saw},{pulse},{tri})"
            );
        }
    }
}

#[test]
fn modern_all_modes_and_extremes() {
    let mut master = [0.0f32; BLOCK_SIZE_OS];
    for (i, m) in master.iter_mut().enumerate() {
        *m = (i as f32 * 0.37).sin();
    }
    for &sr in &SRS {
        for mt in 0..3 {
            for flags in [
                0,
                modern::MO_SUBONE,
                modern::MO_SUBONE | modern::MO_SUBSKIPSYNC,
                modern::MO_SUBONE | modern::MO_SUBDOWNTWO,
            ] {
                for &(sync, voices, deact) in
                    &[(0.0f32, 1, false), (24.0, 4, false), (60.0, 16, true)]
                {
                    for fm in [false, true] {
                        for stereo in [false, true] {
                            let mut r = Rig::new(OscType::Modern, sr, 0);
                            r.set_f(0, -2.0);
                            r.set_f(1, 2.0);
                            r.set_f(2, 1.0);
                            r.set_f(3, 0.0);
                            r.set_f(4, sync);
                            r.set_f(5, 1.0);
                            r.set_i(6, voices);
                            r.p(2).deform_type = mt | flags;
                            r.p(0).deactivated = deact;
                            r.p(1).deactivated = deact;
                            r.p(5).absolute = deact;
                            let mut o = ModernOscillator::new(&r.storage);
                            o.set_character(mt);
                            for &pitch in &[-20.0f32, 60.0, 130.0] {
                                let (l, rr) = render(
                                    &mut o,
                                    &r,
                                    None,
                                    pitch,
                                    30,
                                    stereo,
                                    if fm { Some(&master) } else { None },
                                    1.0,
                                );
                                assert_sane(&l, 40.0, "modern extremes L");
                                assert_sane(&rr, 40.0, "modern extremes R");
                            }
                        }
                    }
                }
            }
        }
    }
}

#[test]
fn modern_sub_octave_is_an_octave_down() {
    let mut r = Rig::new(OscType::Modern, 48000.0, 0);
    r.set_retrigger(true);
    r.set_f(0, 0.0);
    r.set_f(2, 1.0);
    r.p(2).deform_type = modern::MoMultitype::Square as i32 | modern::MO_SUBONE;
    let mut o = ModernOscillator::new(&r.storage);
    let (l, _) = render(&mut o, &r, None, 57.0, 400, false, None, 0.0);
    let f = estimate_freq(&l, 96000.0);
    assert!(
        (f / (note_hz(57.0) / 2.0) - 1.0).abs() < 0.01,
        "sub freq {f}"
    );
}

// ---------------------------------------------------------------------------------------------
// Wavetable
// ---------------------------------------------------------------------------------------------

#[test]
fn wavetable_layout_roundtrip() {
    let wt = test_wavetable();
    assert_eq!(wt.n_tables, 4);
    assert_eq!(wt.size_po2, 8);
    assert!((wt.table_f32(0, 2)[0] + 1.0).abs() < 1e-6);
    // the int16 copy is the i15 conversion, wrapped by FIRoffsetI16 on both sides
    let t = wt.table_i16(0, 2);
    assert_eq!(t[FIROFFSET_I16], -16384);
    assert_eq!(t[0], t[256]);
    assert_eq!(t[256 + FIROFFSET_I16], t[FIROFFSET_I16]);
    // mip level 1 halves the table
    assert!(wt.f32_offsets.len() >= 8);
    let s = test_sample_wavetable(false);
    assert_eq!(s.n_tables, 11); // 8 frames + 3 silent padding
    assert_eq!(local_bb::source_frame_count(&s), 8);
}

#[test]
fn wavetable_pitch_and_sanity_all_rates() {
    let wt = test_wavetable();
    for &sr in &SRS {
        for morph in [0.0f32, 0.34, 0.67, 1.0] {
            let mut r = Rig::new(OscType::Wavetable, sr, 0);
            r.set_retrigger(true);
            r.set_f(0, morph);
            let mut o = WavetableOscillator::new(&r.storage);
            let (l, _) = render(&mut o, &r, Some(&wt), 57.0, 400, false, None, 0.0);
            assert_sane(&l, 2.0, "wavetable");
            assert!(rms(&l) > 0.1, "wavetable silent sr {sr} morph {morph}");
            let f = estimate_freq(&l, sr * 2.0);
            assert!(
                (f / note_hz(57.0) - 1.0).abs() < 0.01,
                "wavetable freq {f} sr {sr} morph {morph}"
            );
        }
    }
}

#[test]
fn wavetable_sine_frame_is_clean() {
    // Morph 0 with extend (continuous) off: pure frame 0 = sine; check low distortion by
    // comparing against a fitted sine of the measured phase.
    let wt = test_wavetable();
    let mut r = Rig::new(OscType::Wavetable, 48000.0, 0);
    r.set_retrigger(true);
    r.p(0).extend_range = false;
    r.set_f(0, 0.0);
    let mut o = WavetableOscillator::new(&r.storage);
    let (l, _) = render(&mut o, &r, Some(&wt), 69.0, 200, false, None, 0.0);
    let x = &l[l.len() / 2..];
    // DFT magnitude at the fundamental vs everything else
    let fs = 96000.0f64;
    let f0 = 440.0f64;
    let n = x.len();
    let mut h = [0.0f64; 6];
    for (k, hk) in h.iter_mut().enumerate() {
        let w = 2.0 * core::f64::consts::PI * f0 * (k + 1) as f64 / fs;
        let (mut re, mut im) = (0.0, 0.0);
        for (i, &v) in x.iter().enumerate() {
            let win = 0.5 - 0.5 * (2.0 * core::f64::consts::PI * i as f64 / n as f64).cos();
            re += v as f64 * win * (w * i as f64).cos();
            im += v as f64 * win * (w * i as f64).sin();
        }
        *hk = (re * re + im * im).sqrt();
    }
    for k in 1..6 {
        assert!(
            h[k] < h[0] * 0.01,
            "harmonic {} too strong: {} vs {}",
            k + 1,
            h[k],
            h[0]
        );
    }
}

#[test]
fn wavetable_modes_and_extremes() {
    let wt = test_wavetable();
    let mut master = [0.0f32; BLOCK_SIZE_OS];
    for (i, m) in master.iter_mut().enumerate() {
        *m = (i as f32 * 0.41).sin();
    }
    for &sr in &SRS {
        for deform in [wavetable::XT_134_EARLIER, wavetable::XT_14] {
            for ext in [false, true] {
                for &(skv, sat, formant, skh, voices, absolute) in &[
                    (1.0f32, 1.0f32, 60.0f32, -1.0f32, 16, false),
                    (-1.0, 0.0, 0.0, 1.0, 3, true),
                    (0.5, 0.5, 30.0, 0.5, 1, false),
                ] {
                    for fm in [false, true] {
                        for stereo in [false, true] {
                            for retrig in [false, true] {
                                let mut r = Rig::new(OscType::Wavetable, sr, 0);
                                r.set_retrigger(retrig);
                                r.p(0).deform_type = deform;
                                r.p(0).extend_range = ext;
                                r.set_f(1, skv);
                                r.set_f(2, sat);
                                r.set_f(3, formant);
                                r.set_f(4, skh);
                                r.set_f(5, 1.0);
                                r.set_i(6, voices);
                                r.p(5).absolute = absolute;
                                let mut o = WavetableOscillator::new(&r.storage);
                                let ctx_pitches = [-40.0f32, 30.0, 100.0, 150.0];
                                for &pitch in &ctx_pitches {
                                    // sweep morph (modulated) across the block sequence
                                    r.sync_lc();
                                    let ctx = r.ctx(Some(&wt));
                                    o.init(&ctx, pitch, false, true);
                                    for blk in 0..30 {
                                        r.mod_f(0, (blk as f32 / 29.0) * 1.3 - 0.15);
                                        let c2 = r.ctx(Some(&wt));
                                        o.process_block(
                                            &c2,
                                            pitch,
                                            0.0,
                                            stereo,
                                            if fm { Some(&master) } else { None },
                                            1.0,
                                        );
                                        assert_sane(o.output(), 8.0, "wt L");
                                        if stereo {
                                            assert_sane(o.output_r(), 8.0, "wt R");
                                        }
                                    }
                                }
                            }
                        }
                    }
                }
            }
        }
    }
}

#[test]
fn wavetable_sample_playback_stops_and_loops() {
    for looped in [false, true] {
        let wt = test_sample_wavetable(looped);
        let mut r = Rig::new(OscType::Wavetable, 48000.0, 0);
        r.set_retrigger(false);
        r.set_i(6, 1);
        let mut o = WavetableOscillator::new(&r.storage);
        // frames are 64 samples; play at a pitch where one frame ~ 1 cycle; after the 8 frames
        // the one-shot must decay to silence, the looped one keeps going
        let (l, _) = render(&mut o, &r, Some(&wt), 60.0, 600, false, None, 0.0);
        assert_sane(&l, 4.0, "wt sample");
        let tail = &l[l.len() - 4 * BLOCK_SIZE_OS..];
        if looped {
            assert!(rms(tail) > 0.01, "looped sample went silent");
        } else {
            assert!(
                rms(tail) < 1e-3,
                "one-shot sample still sounding: {}",
                rms(tail)
            );
        }
        assert!(rms(&l[..20 * BLOCK_SIZE_OS]) > 0.01);
    }
    // play count deform: 3 plays then silence, single voice
    let wt = test_sample_wavetable(false);
    let mut r = Rig::new(OscType::Wavetable, 48000.0, 0);
    r.set_i(6, 3);
    r.p(6).deform_type = wavetable::SAMPLE_PLAY_COUNT;
    assert!(wavetable::unison_is_play_count(
        &r.scene[r.base()..r.base() + 12],
        Some(&wt)
    ));
    let mut o = WavetableOscillator::new(&r.storage);
    let (l, _) = render(&mut o, &r, Some(&wt), 60.0, 800, true, None, 0.0);
    assert_sane(&l, 4.0, "wt playcount");
    assert!(rms(&l[l.len() - 4 * BLOCK_SIZE_OS..]) < 1e-3);
}

#[test]
fn wavetable_missing_table_is_silent() {
    let r = Rig::new(OscType::Wavetable, 48000.0, 0);
    let mut o = WavetableOscillator::new(&r.storage);
    let (l, _) = render(&mut o, &r, None, 60.0, 4, false, None, 0.0);
    assert!(l.iter().all(|&v| v == 0.0));
}

// ---------------------------------------------------------------------------------------------
// Window
// ---------------------------------------------------------------------------------------------

#[test]
fn window_pitch_and_sanity_all_rates() {
    let wt = test_wavetable();
    for &sr in &SRS {
        let mut r = Rig::new(OscType::Window, sr, 0);
        r.set_retrigger(true);
        r.set_f(0, 0.0); // sine frame
        let mut o = WindowOscillator::new(&r.storage);
        let (l, _) = render(&mut o, &r, Some(&wt), 57.0, 400, false, None, 0.0);
        assert_sane(&l, 2.0, "window");
        assert!(rms(&l) > 0.05, "window silent sr {sr}: {}", rms(&l));
        let f = estimate_freq(&l, sr * 2.0);
        assert!(
            (f / note_hz(57.0) - 1.0).abs() < 0.01,
            "window freq {f} sr {sr}"
        );
    }
}

#[test]
fn window_modes_and_extremes() {
    let wt = test_wavetable();
    let mut master = [0.0f32; BLOCK_SIZE_OS];
    for (i, m) in master.iter_mut().enumerate() {
        *m = (i as f32 * 0.29).sin();
    }
    for &sr in &SRS {
        for win in 0..9 {
            for &(morph, formant, voices, filt, ext, absolute) in &[
                (0.0f32, 0.0f32, 1, false, false, false),
                (1.0, 60.0, 15, true, true, true),
                (0.5, -60.0, 16, true, false, false),
                (0.7, 24.0, 4, false, true, true),
            ] {
                for fm in [false, true] {
                    for stereo in [false, true] {
                        let mut r = Rig::new(OscType::Window, sr, 0);
                        r.set_f(0, morph);
                        r.set_f(1, formant);
                        r.set_i(2, win);
                        r.set_f(3, 20.0);
                        r.set_f(4, 40.0);
                        r.set_f(5, 1.0);
                        r.set_i(6, voices);
                        r.p(3).deactivated = !filt;
                        r.p(4).deactivated = !filt;
                        r.p(0).extend_range = ext;
                        r.p(5).absolute = absolute;
                        r.sync_lc();
                        let mut o = WindowOscillator::new(&r.storage);
                        for &pitch in &[-30.0f32, 60.0, 120.0] {
                            let (l, rr) = render(
                                &mut o,
                                &r,
                                Some(&wt),
                                pitch,
                                20,
                                stereo,
                                if fm { Some(&master) } else { None },
                                1.0,
                            );
                            assert_sane(&l, 8.0, "window L");
                            if stereo {
                                assert_sane(&rr, 8.0, "window R");
                            }
                        }
                    }
                }
            }
        }
    }
}

#[test]
fn window_sample_one_shot_finishes() {
    let wt = test_sample_wavetable(false);
    let mut r = Rig::new(OscType::Window, 48000.0, 0);
    r.set_retrigger(true);
    r.set_i(6, 2);
    r.p(6).deform_type = wavetable::SAMPLE_PLAY_COUNT;
    let mut o = WindowOscillator::new(&r.storage);
    let (l, _) = render(&mut o, &r, Some(&wt), 60.0, 400, false, None, 0.0);
    assert_sane(&l, 4.0, "window sample");
    assert!(rms(&l[..40 * BLOCK_SIZE_OS]) > 1e-3);
    assert!(
        l[l.len() - 4 * BLOCK_SIZE_OS..].iter().all(|&v| v == 0.0),
        "window one-shot still sounding"
    );
}

#[test]
fn window_without_window_table_is_silent() {
    let wt = test_wavetable();
    let mut r = Rig::new(OscType::Window, 48000.0, 0);
    r.storage.window_wt = Wavetable::default();
    let mut o = WindowOscillator::new(&r.storage);
    let (l, _) = render(&mut o, &r, Some(&wt), 60.0, 4, false, None, 0.0);
    assert!(l.iter().all(|&v| v == 0.0));
}

// ---------------------------------------------------------------------------------------------
// Audio input
// ---------------------------------------------------------------------------------------------

#[test]
fn audio_input_silence_gain_and_routing() {
    for &sr in &SRS {
        // silence in -> silence out (filters on too)
        let mut r = Rig::new(OscType::AudioInput, sr, 0);
        r.p(5).deactivated = false;
        r.p(6).deactivated = false;
        r.set_f(5, -20.0);
        r.set_f(6, 50.0);
        let mut o = AudioInputOscillator::new(&r.storage);
        let (l, rr) = render(&mut o, &r, None, 60.0, 8, true, None, 0.0);
        assert!(l.iter().chain(rr.iter()).all(|&v| v == 0.0));

        // constant input, default (0 dB, centered), filters off: mono sums both channels
        let mut r = Rig::new(OscType::AudioInput, sr, 0);
        for k in 0..BLOCK_SIZE {
            r.storage.audio_in[0][k] = 0.25;
            r.storage.audio_in[1][k] = -0.5;
        }
        let mut o = AudioInputOscillator::new(&r.storage);
        let (l, _) = render(&mut o, &r, None, 60.0, 2, false, None, 0.0);
        for v in l {
            assert!((v - (-0.25)).abs() < 1e-5, "{v}");
        }
        let (l, rr) = render(&mut o, &r, None, 60.0, 2, true, None, 0.0);
        assert!(l.iter().all(|&v| (v - 0.25).abs() < 1e-5));
        assert!(rr.iter().all(|&v| (v + 0.5).abs() < 1e-5));

        // channel hard left at +6 dB
        r.set_f(0, -1.0);
        r.set_f(1, 6.0);
        let (l, rr) = render(&mut o, &r, None, 60.0, 2, true, None, 0.0);
        let g = 10f32.powf(6.0 / 20.0) * 2.0;
        assert!(l.iter().all(|&v| (v - 0.25 * g).abs() < 1e-3), "{}", l[0]);
        assert!(rr.iter().all(|&v| v.abs() < 1e-6));

        // scene B mixing in scene A's output
        let mut r = Rig::new(OscType::AudioInput, sr, 1);
        for k in 0..BLOCK_SIZE_OS {
            r.storage.audio_otherscene[0][k] = 1.0;
            r.storage.audio_otherscene[1][k] = 1.0;
        }
        r.set_f(4, 1.0);
        let mut o = AudioInputOscillator::new(&r.storage);
        let (l, rr) = render(&mut o, &r, None, 60.0, 2, true, None, 0.0);
        assert!(l.iter().chain(rr.iter()).all(|&v| (v - 1.0).abs() < 1e-5));
        // same in scene A: no other scene mixing
        let mut r = Rig::new(OscType::AudioInput, sr, 0);
        r.storage.audio_otherscene = [[1.0; BLOCK_SIZE_OS]; 2];
        r.mod_f(4, 1.0);
        let mut o = AudioInputOscillator::new(&r.storage);
        let (l, _) = render(&mut o, &r, None, 60.0, 2, true, None, 0.0);
        assert!(l.iter().all(|&v| v == 0.0));
    }
}

#[test]
fn audio_input_filters_shape_spectrum() {
    // A low cut at ~ +30 semis above 440 (~2.5 kHz) should strongly attenuate a 100 Hz input.
    let sr = 48000.0;
    let mut r = Rig::new(OscType::AudioInput, sr, 0);
    r.p(5).deactivated = false;
    r.set_f(5, 30.0);
    let mut o = AudioInputOscillator::new(&r.storage);
    let ctx0 = r.ctx(None);
    o.init(&ctx0, 60.0, false, false);
    let mut out = Vec::new();
    let mut n = 0usize;
    for _ in 0..200 {
        for k in 0..BLOCK_SIZE {
            let v = (2.0 * core::f32::consts::PI * 100.0 * n as f32 / sr).sin();
            r.storage.audio_in[0][k] = v;
            r.storage.audio_in[1][k] = v;
            n += 1;
        }
        let ctx = r.ctx(None);
        o.process_block(&ctx, 60.0, 0.0, false, None, 0.0);
        out.extend_from_slice(o.output());
    }
    let tail = &out[out.len() / 2..];
    assert_sane(tail, 2.0, "audio in hp");
    assert!(rms(tail) < 0.05, "low cut did not attenuate: {}", rms(tail));
}

// ---------------------------------------------------------------------------------------------
// C++ reference comparison: renders the scenarios the upstream driver in
// /private/tmp/claude-501/riptide-ref/osc-a renders, same format. Run with
// OSCA_REF_SCENARIOS=<file> OSCA_REF_OUT=<dir> cargo test -- --ignored cpp_reference_dump
// ---------------------------------------------------------------------------------------------

#[test]
#[ignore]
fn cpp_reference_dump() {
    use std::io::Write;
    let (Ok(scen), Ok(outdir)) = (
        std::env::var("OSCA_REF_SCENARIOS"),
        std::env::var("OSCA_REF_OUT"),
    ) else {
        return;
    };
    let text = std::fs::read_to_string(scen).unwrap();
    let std4 = test_wavetable();
    let smp = test_sample_wavetable(false);
    let smpl = test_sample_wavetable(true);
    for line in text.lines() {
        if line.is_empty() || line.starts_with('#') {
            continue;
        }
        let t: Vec<&str> = line.split_whitespace().collect();
        let f = |i: usize| t[i].parse::<f32>().unwrap();
        let n = |i: usize| t[i].parse::<i32>().unwrap();
        let name = t[0];
        let ty = OscType::from_i32(n(1));
        let (sr, pitch, blocks, stereo, fm, fmdepth, drift) =
            (f(2), f(3), n(4), n(5) != 0, n(6) != 0, f(7), f(8));
        let (retrig, character, wtsel, scene) = (n(9) != 0, n(10), n(11), n(12) as usize);
        let mut r = Rig::new(ty, sr, scene);
        r.set_retrigger(retrig);
        for i in 0..7 {
            let p = r.p(i);
            if p.valtype == symp_riptide_core::params::ValType::Float {
                p.val.f = f(13 + i);
            } else {
                p.val.i = f(13 + i) as i32;
            }
            p.deform_type = n(20 + i);
            p.absolute = n(27 + i) != 0;
            p.extend_range = n(34 + i) != 0;
            p.deactivated = n(41 + i) != 0;
        }
        let audioin = n(48) != 0;
        r.sync_lc();
        let wt = match wtsel {
            1 => Some(&std4),
            2 => Some(&smp),
            3 => Some(&smpl),
            _ => None,
        };
        let mut o: Box<dyn Oscillator> = match ty {
            OscType::Classic => {
                let mut c = ClassicOscillator::new(&r.storage);
                c.set_character(character);
                Box::new(c)
            }
            OscType::Modern => {
                let mut c = ModernOscillator::new(&r.storage);
                c.set_character(character);
                Box::new(c)
            }
            OscType::Wavetable => Box::new(WavetableOscillator::new(&r.storage)),
            OscType::Window => Box::new(WindowOscillator::new(&r.storage)),
            OscType::AudioInput => Box::new(AudioInputOscillator::new(&r.storage)),
            _ => panic!("type"),
        };
        o.init(&r.ctx(wt), pitch, false, false);
        let mut master = [0.0f32; BLOCK_SIZE_OS];
        let mut out = std::fs::File::create(std::format!("{outdir}/{name}.f32")).unwrap();
        for b in 0..blocks as usize {
            for (k, m) in master.iter_mut().enumerate() {
                *m = (0.05 * (b * BLOCK_SIZE_OS + k) as f64).sin() as f32;
            }
            if audioin {
                for c in 0..2 {
                    for j in 0..BLOCK_SIZE {
                        let s = (b * BLOCK_SIZE + j) as f64;
                        r.storage.audio_in[c][j] =
                            (0.7 * (0.013 * s * (c + 1) as f64).sin()) as f32;
                    }
                    for k in 0..BLOCK_SIZE_OS {
                        r.storage.audio_otherscene[c][k] = (0.5
                            * (0.021 * (b * BLOCK_SIZE_OS + k) as f64 * (c + 1) as f64).sin())
                            as f32;
                    }
                }
            }
            let ctx = r.ctx(wt);
            o.process_block(
                &ctx,
                pitch,
                drift,
                stereo,
                if fm { Some(&master) } else { None },
                fmdepth,
            );
            let l = *o.output();
            let rr = if stereo { *o.output_r() } else { l };
            for v in l.iter().chain(rr.iter()) {
                out.write_all(&v.to_le_bytes()).unwrap();
            }
        }
    }
}

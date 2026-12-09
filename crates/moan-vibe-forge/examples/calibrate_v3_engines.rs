// SPDX-License-Identifier: GPL-3.0-only
//! Closed-loop multi-condition acoustic calibration driver for Moan SYMP V3 physical engines.
//!
//! Reads M1's `artifacts/calibration_targets.json` and cached clean-room 16/24-bit RIFF/PCM
//! reference WAVs, wraps `SympBowedV3Engine` (Violin & Cello), `SympWindsV3Engine`
//! (Tenor Sax & Concert Trumpet), and `SympUnsampledGrandEngine` (Concert Grand Piano)
//! via [`MultiConditionInstrument`], runs [`AcousticFitter::fit_multi`], and prints
//! copy-ready calibrated Rust constants for `bowed_v3.rs`, `winds_v3.rs`, and
//! `piano_pluck_v3.rs`.

use std::collections::BTreeMap;
use std::env;
use std::fs;
use std::path::{Path, PathBuf};

use moan_vibe_forge::acoustic_fitter::{
    compute_bloom_above_3f0_db, compute_hf_hiss_ratio_db, compute_hnr_db, AcousticFitter,
    ConditionTarget, FitConfig, FitParamSpec, MultiConditionInstrument, MultiConditionTarget,
};
use moan_vibe_forge::analyzer::analyze_timbre;
use serde_json::Value;
use symp_dsp::bowed_v3::{BowedInstrument, BowedV3Calibration, BowedV3Preset, SympBowedV3Engine};
use symp_dsp::piano_pluck_v3::{
    GrandV3Calibration, SympUnsampledGrandEngine, UnsampledGrandPreset,
};
use symp_dsp::winds_v3::{SympWindsV3Engine, WindsV3Calibration, WindsV3Model, WindsV3Preset};
use symp_dsp::{SympEvent, SympEventKind, SympInstrument};

const TARGET_SR: u32 = 48_000;

#[derive(Clone, Debug)]
struct RefClip {
    wav_path: PathBuf,
    midi: u8,
    f0_hz: f32,
    dynamic: String,
    is_phrase: bool,
}

#[derive(Clone, Debug)]
struct RenderConditionSpec {
    midi: u8,
    velocity: f32,
    cc11: f32,
    is_phrase: bool,
    second_midi: u8,
}

/// Minimal zero-dependency 16/24/32-bit RIFF/PCM (and 32-bit IEEE float) WAV reader.
fn read_wav_mono_48k(path: &Path) -> Result<Vec<f32>, String> {
    let bytes = fs::read(path).map_err(|e| format!("read {}: {e}", path.display()))?;
    if bytes.len() < 44 || &bytes[0..4] != b"RIFF" || &bytes[8..12] != b"WAVE" {
        return Err(format!("invalid RIFF/WAVE header in {}", path.display()));
    }

    let mut pos = 12usize;
    let mut audio_fmt = 1u16;
    let mut channels = 1u16;
    let mut sr = TARGET_SR;
    let mut bits_per_sample = 16u16;
    let mut data_slice: Option<&[u8]> = None;

    while pos + 8 <= bytes.len() {
        let chunk_id = &bytes[pos..pos + 4];
        let chunk_sz = u32::from_le_bytes([
            bytes[pos + 4],
            bytes[pos + 5],
            bytes[pos + 6],
            bytes[pos + 7],
        ]) as usize;
        let payload_start = pos + 8;
        let payload_end = payload_start.saturating_add(chunk_sz).min(bytes.len());
        if chunk_id == b"fmt " && payload_end >= payload_start + 16 {
            let p = &bytes[payload_start..payload_end];
            audio_fmt = u16::from_le_bytes([p[0], p[1]]);
            channels = u16::from_le_bytes([p[2], p[3]]).max(1);
            sr = u32::from_le_bytes([p[4], p[5], p[6], p[7]]).max(8_000);
            bits_per_sample = u16::from_le_bytes([p[14], p[15]]);
        } else if chunk_id == b"data" {
            data_slice = Some(&bytes[payload_start..payload_end]);
        }
        // RIFF chunks are padded to even byte boundaries
        pos = payload_start + chunk_sz + (chunk_sz & 1);
    }

    let data = data_slice.ok_or_else(|| format!("missing data chunk in {}", path.display()))?;
    let ch = channels as usize;
    let bytes_per_sample = (bits_per_sample as usize) / 8;
    if bytes_per_sample == 0 {
        return Err(format!("unsupported bits_per_sample={bits_per_sample}"));
    }
    let frame_stride = ch * bytes_per_sample;
    let frames = data.len() / frame_stride;
    let mut mono = Vec::with_capacity(frames);

    for f in 0..frames {
        let base = f * frame_stride;
        let mut sum = 0.0_f32;
        for c in 0..ch {
            let off = base + c * bytes_per_sample;
            let sample = match (audio_fmt, bits_per_sample) {
                (1, 16) => {
                    let v = i16::from_le_bytes([data[off], data[off + 1]]);
                    v as f32 / 32768.0
                }
                (1, 24) => {
                    let b0 = data[off] as i32;
                    let b1 = data[off + 1] as i32;
                    let b2 = (data[off + 2] as i8) as i32;
                    let v = b0 | (b1 << 8) | (b2 << 16);
                    v as f32 / 8_388_608.0
                }
                (1, 32) => {
                    let v = i32::from_le_bytes([
                        data[off],
                        data[off + 1],
                        data[off + 2],
                        data[off + 3],
                    ]);
                    v as f32 / 2_147_483_648.0
                }
                (3, 32) => f32::from_le_bytes([
                    data[off],
                    data[off + 1],
                    data[off + 2],
                    data[off + 3],
                ]),
                _ => {
                    return Err(format!(
                        "unsupported format={audio_fmt} bits={bits_per_sample} in {}",
                        path.display()
                    ))
                }
            };
            sum += sample;
        }
        mono.push(sum / ch as f32);
    }

    if sr != TARGET_SR && mono.len() > 2 {
        let out_len = ((mono.len() as f64) * (TARGET_SR as f64) / (sr as f64)).round() as usize;
        let mut resampled = Vec::with_capacity(out_len);
        for i in 0..out_len {
            let src = (i as f64) * (sr as f64) / (TARGET_SR as f64);
            let i0 = (src.floor() as usize).min(mono.len() - 1);
            let i1 = (i0 + 1).min(mono.len() - 1);
            let frac = (src - i0 as f64) as f32;
            resampled.push(mono[i0] + frac * (mono[i1] - mono[i0]));
        }
        mono = resampled;
    }

    Ok(mono)
}

fn prepare_active_clip(raw: &[f32], max_len: usize) -> Vec<f32> {
    if raw.is_empty() {
        return vec![0.0_f32; max_len.min(24_000)];
    }
    let hop = 128usize;
    let win = 512usize;
    let mut max_rms = 0.0_f32;
    let mut max_idx = 0usize;
    let mut rms_frames = Vec::new();
    let mut pos = 0usize;
    while pos + win <= raw.len() {
        let mut e = 0.0_f32;
        for &s in &raw[pos..pos + win] {
            e += s * s;
        }
        let r = (e / win as f32).sqrt();
        if r > max_rms {
            max_rms = r;
            max_idx = rms_frames.len();
        }
        rms_frames.push(r);
        pos += hop;
    }
    let start = if !rms_frames.is_empty() && max_rms > 1.0e-5 {
        let thresh = max_rms * 0.08;
        let mut s = max_idx;
        while s > 0 && rms_frames[s - 1] >= thresh {
            s -= 1;
        }
        (s * hop).saturating_sub(TARGET_SR as usize / 250)
    } else {
        0
    };
    let end = (start + max_len).min(raw.len());
    let mut slice = raw[start..end].to_vec();
    if slice.len() < 4096 {
        slice.resize(4096, 0.0);
    }
    normalize_rms_inplace(&mut slice, 0.16);
    slice
}

fn normalize_rms_inplace(buf: &mut [f32], target_rms: f32) {
    if buf.is_empty() {
        return;
    }
    let e: f64 = buf.iter().map(|&x| (x as f64) * (x as f64)).sum();
    let rms = (e / buf.len() as f64).sqrt() as f32;
    if rms > 1.0e-5 {
        let g = (target_rms / rms).clamp(0.05, 40.0);
        for s in buf.iter_mut() {
            *s = (*s * g).clamp(-1.0, 1.0);
        }
    }
}

#[inline]
fn lerp_param(lo: f32, hi: f32, norm: f32) -> f32 {
    lo + norm.clamp(0.0, 1.0) * (hi - lo)
}

#[inline]
fn inv_lerp_param(lo: f32, hi: f32, val: f32) -> f32 {
    if (hi - lo).abs() < 1.0e-9 {
        0.5
    } else {
        ((val - lo) / (hi - lo)).clamp(0.0, 1.0)
    }
}

fn parse_ref_clips(arr: &[Value]) -> Vec<RefClip> {
    arr.iter()
        .filter_map(|v| {
            let wav_path = PathBuf::from(v.get("wav_path")?.as_str()?);
            if !wav_path.exists() {
                return None;
            }
            let midi = v.get("midi").and_then(|x| x.as_u64()).unwrap_or(60) as u8;
            let f0_hz = v
                .get("f0_hz")
                .and_then(|x| x.as_f64())
                .unwrap_or_else(|| 440.0 * 2.0_f64.powf((midi as f64 - 69.0) / 12.0))
                as f32;
            let dynamic = v
                .get("dynamic")
                .and_then(|x| x.as_str())
                .unwrap_or("mf")
                .to_string();
            let is_phrase = v
                .get("is_phrase")
                .and_then(|x| x.as_bool())
                .unwrap_or(false);
            Some(RefClip {
                wav_path,
                midi,
                f0_hz,
                dynamic,
                is_phrase,
            })
        })
        .collect()
}

fn select_calibration_conditions(
    refs: &[RefClip],
    ideal_midis: &[u8],
) -> (
    Vec<ConditionTarget>,
    Vec<RenderConditionSpec>,
    Option<usize>,
    Option<usize>,
) {
    let singles: Vec<&RefClip> = refs.iter().filter(|r| !r.is_phrase).collect();
    let phrases: Vec<&RefClip> = refs.iter().filter(|r| r.is_phrase).collect();

    // Group singles by MIDI note to find matched-pitch pp & ff pairs
    let mut by_midi: BTreeMap<u8, BTreeMap<&str, &RefClip>> = BTreeMap::new();
    for r in &singles {
        by_midi
            .entry(r.midi)
            .or_default()
            .entry(r.dynamic.as_str())
            .or_insert(r);
    }

    let mut chosen_pair: Option<(u8, &RefClip, &RefClip)> = None;
    let mut best_dist = i32::MAX;
    for (&midi, dyns) in &by_midi {
        if let (Some(&pp), Some(&ff)) = (dyns.get("pp"), dyns.get("ff")) {
            let d = ideal_midis
                .iter()
                .map(|&m| (m as i32 - midi as i32).abs())
                .min()
                .unwrap_or(0);
            if d < best_dist {
                best_dist = d;
                chosen_pair = Some((midi, pp, ff));
            }
        }
    }

    let mut conds = Vec::new();
    let mut specs = Vec::new();
    let mut pp_idx = None;
    let mut ff_idx = None;

    if let Some((midi, pp, ff)) = chosen_pair {
        if let Ok(raw_pp) = read_wav_mono_48k(&pp.wav_path) {
            pp_idx = Some(conds.len());
            conds.push(ConditionTarget {
                name: format!("midi_{midi}_pp"),
                mono: prepare_active_clip(&raw_pp, 22_000),
                weight: 1.0,
                f0_hz: pp.f0_hz,
                is_phrase: false,
            });
            specs.push(RenderConditionSpec {
                midi,
                velocity: 0.34,
                cc11: 0.38,
                is_phrase: false,
                second_midi: midi,
            });
        }
        if let Ok(raw_ff) = read_wav_mono_48k(&ff.wav_path) {
            ff_idx = Some(conds.len());
            conds.push(ConditionTarget {
                name: format!("midi_{midi}_ff"),
                mono: prepare_active_clip(&raw_ff, 22_000),
                weight: 1.15,
                f0_hz: ff.f0_hz,
                is_phrase: false,
            });
            specs.push(RenderConditionSpec {
                midi,
                velocity: 0.96,
                cc11: 0.96,
                is_phrase: false,
                second_midi: midi,
            });
        }
    }

    // Add a contrasting pitch single note (e.g. upper register mf/ff)
    for &target_m in ideal_midis.iter().rev() {
        if let Some(clip) = singles
            .iter()
            .min_by_key(|c| (c.midi as i32 - target_m as i32).abs())
        {
            if chosen_pair.map(|(m, _, _)| m != clip.midi).unwrap_or(true) {
                if let Ok(raw) = read_wav_mono_48k(&clip.wav_path) {
                    let (vel, cc11) = match clip.dynamic.as_str() {
                        "pp" => (0.36, 0.42),
                        "ff" => (0.94, 0.95),
                        _ => (0.78, 0.80),
                    };
                    conds.push(ConditionTarget {
                        name: format!("midi_{}_{}", clip.midi, clip.dynamic),
                        mono: prepare_active_clip(&raw, 22_000),
                        weight: 0.95,
                        f0_hz: clip.f0_hz,
                        is_phrase: false,
                    });
                    specs.push(RenderConditionSpec {
                        midi: clip.midi,
                        velocity: vel,
                        cc11,
                        is_phrase: false,
                        second_midi: clip.midi,
                    });
                    break;
                }
            }
        }
    }

    // Add continuous phrasing / legato condition if available
    if let Some(phr) = phrases.first() {
        if let Ok(raw) = read_wav_mono_48k(&phr.wav_path) {
            let m2 = phr.midi.saturating_add(4).min(96);
            conds.push(ConditionTarget {
                name: format!("phrase_midi_{}", phr.midi),
                mono: prepare_active_clip(&raw, 36_000),
                weight: 0.90,
                f0_hz: phr.f0_hz,
                is_phrase: true,
            });
            specs.push(RenderConditionSpec {
                midi: phr.midi,
                velocity: 0.82,
                cc11: 0.84,
                is_phrase: true,
                second_midi: m2,
            });
        }
    }

    (conds, specs, pp_idx, ff_idx)
}

fn render_symp_condition(
    eng: &mut dyn SympInstrument,
    spec: &RenderConditionSpec,
    out_l: &mut [f32],
    out_r: &mut [f32],
) {
    eng.reset();
    let total = out_l.len().min(out_r.len());
    let block = 64usize;
    let legato_sample = total / 2;
    let mut pos = 0usize;

    while pos < total {
        let end = (pos + block).min(total);
        let mut evs: Vec<SympEvent> = Vec::new();
        if pos == 0 {
            evs.push(SympEvent {
                sample_offset: 0,
                kind: SympEventKind::ControlChange {
                    cc: 11,
                    value: spec.cc11,
                },
            });
            evs.push(SympEvent {
                sample_offset: 0,
                kind: SympEventKind::NoteOn {
                    note: spec.midi,
                    velocity: spec.velocity,
                },
            });
        }
        if spec.is_phrase && legato_sample >= pos && legato_sample < end {
            evs.push(SympEvent {
                sample_offset: (legato_sample - pos) as u32,
                kind: SympEventKind::NoteOn {
                    note: spec.second_midi,
                    velocity: (spec.velocity * 0.95).clamp(0.1, 1.0),
                },
            });
        }
        eng.process(&evs, &mut out_l[pos..end], &mut out_r[pos..end]);
        pos = end;
    }
    normalize_rms_inplace(&mut out_l[..total], 0.16);
    normalize_rms_inplace(&mut out_r[..total], 0.16);
}

// ============================================================================
// Instrument Multi-Condition Adapters
// ============================================================================

struct BowedCalibAdapter {
    inst: BowedInstrument,
    preset_idx: usize,
    specs_norm: Vec<FitParamSpec>,
    cond_specs: Vec<RenderConditionSpec>,
    engine: SympBowedV3Engine,
}

impl BowedCalibAdapter {
    fn new(
        inst: BowedInstrument,
        preset_idx: usize,
        cond_specs: Vec<RenderConditionSpec>,
    ) -> Self {
        let mut engine = SympBowedV3Engine::from_preset(TARGET_SR as f32, BowedV3Preset::ALL[preset_idx]);
        engine.set_param(7, 0.0); // disable vibrato LFO jitter during steady calibration
        engine.set_param(14, 0.12); // mild chamber space matching anechoic/close refs
        let specs_norm = vec![FitParamSpec::unit(); 9];
        Self {
            inst,
            preset_idx,
            specs_norm,
            cond_specs,
            engine,
        }
    }

    fn decode(&self, p: &[f32]) -> (BowedV3Calibration, f32, f32) {
        let mut cal = BowedV3Calibration::for_instrument(self.inst);
        let (
            bloom_lo,
            bloom_hi,
            bright_lo,
            bright_hi,
            damp_lo,
            damp_hi,
            hair_lo,
            hair_hi,
            trans_hi,
            ir_lo,
            ir_hi,
            modal_hi,
            sd_lo,
            sd_hi,
        ) = if self.inst == BowedInstrument::Cello {
            (1.05, 1.32, 0.70, 1.24, 1.04, 1.16, 4000.0, 4800.0, 0.068, 0.36, 0.48, 0.86, 0.36, 0.48)
        } else {
            (0.55, 1.45, 0.62, 1.45, 0.80, 1.38, 4200.0, 8600.0, 0.045, 0.24, 0.34, 0.88, 0.18, 0.42)
        };
        cal.bow_pressure_bloom = lerp_param(bloom_lo, bloom_hi, p[0]);
        cal.body_ir_mix = lerp_param(ir_lo, ir_hi, p[1]);
        cal.modal_body_mix = lerp_param(0.45, modal_hi, p[2]);
        cal.bridge_bright_scale = lerp_param(bright_lo, bright_hi, p[3]);
        cal.string_damp_scale = lerp_param(damp_lo, damp_hi, p[4]);
        cal.hair_compliance_hz = lerp_param(hair_lo, hair_hi, p[5]);
        cal.rosin_transient_gain = lerp_param(0.025, trans_hi, p[6]);
        let bow_pos = lerp_param(0.18, 0.42, p[7]);
        let str_damp = lerp_param(sd_lo, sd_hi, p[8]);
        (cal, bow_pos, str_damp)
    }

    fn encode_default(&self) -> Vec<f32> {
        let cal = BowedV3Calibration::for_instrument(self.inst);
        let pr = BowedV3Preset::ALL[self.preset_idx];
        let (
            bloom_lo,
            bloom_hi,
            bright_lo,
            bright_hi,
            damp_lo,
            damp_hi,
            hair_lo,
            hair_hi,
            trans_hi,
            ir_lo,
            ir_hi,
            modal_hi,
            sd_lo,
            sd_hi,
        ) = if self.inst == BowedInstrument::Cello {
            (1.05, 1.32, 0.70, 1.24, 1.04, 1.16, 4000.0, 4800.0, 0.068, 0.36, 0.48, 0.86, 0.36, 0.48)
        } else {
            (0.55, 1.45, 0.62, 1.45, 0.80, 1.38, 4200.0, 8600.0, 0.045, 0.24, 0.34, 0.88, 0.18, 0.42)
        };
        vec![
            inv_lerp_param(bloom_lo, bloom_hi, cal.bow_pressure_bloom),
            inv_lerp_param(ir_lo, ir_hi, cal.body_ir_mix),
            inv_lerp_param(0.45, modal_hi, cal.modal_body_mix),
            inv_lerp_param(bright_lo, bright_hi, cal.bridge_bright_scale),
            inv_lerp_param(damp_lo, damp_hi, cal.string_damp_scale),
            inv_lerp_param(hair_lo, hair_hi, cal.hair_compliance_hz),
            inv_lerp_param(0.025, trans_hi, cal.rosin_transient_gain),
            inv_lerp_param(0.18, 0.42, pr.bow_position),
            inv_lerp_param(sd_lo, sd_hi, pr.string_damping),
        ]
    }
}

impl MultiConditionInstrument for BowedCalibAdapter {
    fn param_count(&self) -> usize {
        self.specs_norm.len()
    }
    fn param_specs(&self) -> Vec<FitParamSpec> {
        self.specs_norm.clone()
    }
    fn initial_params(&self) -> Vec<f32> {
        self.encode_default()
    }
    fn render_condition(
        &mut self,
        params: &[f32],
        condition_idx: usize,
        out_l: &mut [f32],
        out_r: &mut [f32],
    ) {
        let (cal, bow_pos, str_damp) = self.decode(params);
        self.engine.load_preset(self.preset_idx);
        self.engine.set_calibration(cal);
        self.engine.set_param(5, bow_pos);
        self.engine.set_param(10, str_damp);
        self.engine.set_param(7, 0.0);
        self.engine.set_param(14, 0.12);
        let spec = &self.cond_specs[condition_idx];
        render_symp_condition(&mut self.engine, spec, out_l, out_r);
    }
}

struct WindsCalibAdapter {
    model: WindsV3Model,
    preset_idx: usize,
    specs_norm: Vec<FitParamSpec>,
    cond_specs: Vec<RenderConditionSpec>,
    engine: SympWindsV3Engine,
}

impl WindsCalibAdapter {
    fn new(
        model: WindsV3Model,
        preset_idx: usize,
        cond_specs: Vec<RenderConditionSpec>,
    ) -> Self {
        let mut engine = SympWindsV3Engine::from_preset(TARGET_SR as f32, preset_idx);
        engine.set_param(7, 0.0);
        engine.set_param(17, 0.10);
        Self {
            model,
            preset_idx,
            specs_norm: vec![FitParamSpec::unit(); 10],
            cond_specs,
            engine,
        }
    }

    fn decode(&self, p: &[f32]) -> (WindsV3Calibration, f32, f32) {
        let mut cal = WindsV3Calibration::for_model(self.model);
        if self.model == WindsV3Model::Trumpet {
            cal.viscothermal_damp_scale = lerp_param(0.95, 1.45, p[0]);
            cal.tonehole_cutoff_scale = lerp_param(0.95, 1.25, p[1]);
            cal.exciter_slope_scale = lerp_param(0.92, 1.06, p[2]);
            cal.shockwave_bloom_scale = lerp_param(1.05, 1.50, p[3]);
            cal.shockwave_threshold = lerp_param(0.15, 0.22, p[4]);
            cal.body_ir_mix = lerp_param(0.28, 0.44, p[5]);
            cal.formant_mix = lerp_param(0.55, 0.92, p[6]);
            let bore_flare = lerp_param(0.52, 0.85, p[7]);
            let tonehole = lerp_param(0.48, 0.82, p[8]);
            cal.refl_gain_scale = lerp_param(0.992, 1.004, p[9]);
            (cal, bore_flare, tonehole)
        } else {
            // TenorSax bounds per acoustic target range
            cal.viscothermal_damp_scale = lerp_param(0.76, 0.88, p[0]);
            cal.tonehole_cutoff_scale = lerp_param(1.04, 1.10, p[1]);
            cal.exciter_slope_scale = lerp_param(0.94, 1.06, p[2]);
            cal.shockwave_bloom_scale = lerp_param(0.75, 1.20, p[3]);
            cal.shockwave_threshold = lerp_param(0.24, 0.42, p[4]);
            cal.body_ir_mix = lerp_param(0.22, 0.28, p[5]);
            cal.formant_mix = lerp_param(0.42, 0.58, p[6]);
            let bore_flare = lerp_param(0.42, 0.68, p[7]);
            let tonehole = lerp_param(0.42, 0.65, p[8]);
            cal.refl_gain_scale = lerp_param(0.996, 1.005, p[9]);
            (cal, bore_flare, tonehole)
        }
    }

    fn encode_default(&self) -> Vec<f32> {
        let cal = WindsV3Calibration::for_model(self.model);
        let pr = WindsV3Preset::ALL[self.preset_idx];
        if self.model == WindsV3Model::Trumpet {
            vec![
                inv_lerp_param(0.95, 1.45, cal.viscothermal_damp_scale),
                inv_lerp_param(0.95, 1.25, cal.tonehole_cutoff_scale),
                inv_lerp_param(0.92, 1.06, cal.exciter_slope_scale),
                inv_lerp_param(1.05, 1.50, cal.shockwave_bloom_scale),
                inv_lerp_param(0.15, 0.22, cal.shockwave_threshold),
                inv_lerp_param(0.28, 0.44, cal.body_ir_mix),
                inv_lerp_param(0.55, 0.92, cal.formant_mix),
                inv_lerp_param(0.52, 0.85, pr.bore_flare),
                inv_lerp_param(0.48, 0.82, pr.tonehole_cutoff),
                inv_lerp_param(0.992, 1.004, cal.refl_gain_scale),
            ]
        } else {
            vec![
                inv_lerp_param(0.76, 0.88, cal.viscothermal_damp_scale),
                inv_lerp_param(1.04, 1.10, cal.tonehole_cutoff_scale),
                inv_lerp_param(0.94, 1.06, cal.exciter_slope_scale),
                inv_lerp_param(0.75, 1.20, cal.shockwave_bloom_scale),
                inv_lerp_param(0.24, 0.42, cal.shockwave_threshold),
                inv_lerp_param(0.22, 0.28, cal.body_ir_mix),
                inv_lerp_param(0.42, 0.58, cal.formant_mix),
                inv_lerp_param(0.42, 0.68, pr.bore_flare),
                inv_lerp_param(0.42, 0.65, pr.tonehole_cutoff),
                inv_lerp_param(0.996, 1.005, cal.refl_gain_scale),
            ]
        }
    }
}

impl MultiConditionInstrument for WindsCalibAdapter {
    fn param_count(&self) -> usize {
        self.specs_norm.len()
    }
    fn param_specs(&self) -> Vec<FitParamSpec> {
        self.specs_norm.clone()
    }
    fn initial_params(&self) -> Vec<f32> {
        self.encode_default()
    }
    fn render_condition(
        &mut self,
        params: &[f32],
        condition_idx: usize,
        out_l: &mut [f32],
        out_r: &mut [f32],
    ) {
        let (cal, bore_flare, tonehole) = self.decode(params);
        self.engine.load_preset(self.preset_idx);
        self.engine.set_calibration(cal);
        self.engine.set_param(10, bore_flare);
        self.engine.set_param(11, tonehole);
        self.engine.set_param(7, 0.0);
        self.engine.set_param(17, 0.10);
        let spec = &self.cond_specs[condition_idx];
        // Map cc11 directly to Breath Pressure for explicit pp/ff condition rendering
        self.engine.set_param(1, spec.cc11);
        render_symp_condition(&mut self.engine, spec, out_l, out_r);
    }
}

struct GrandCalibAdapter {
    specs_norm: Vec<FitParamSpec>,
    cond_specs: Vec<RenderConditionSpec>,
    engine: SympUnsampledGrandEngine,
}

impl GrandCalibAdapter {
    fn new(cond_specs: Vec<RenderConditionSpec>) -> Self {
        let mut engine =
            SympUnsampledGrandEngine::new(TARGET_SR as f32, UnsampledGrandPreset::concert_grand_9ft());
        engine.set_param(14, 0.12);
        Self {
            specs_norm: vec![FitParamSpec::unit(); 9],
            cond_specs,
            engine,
        }
    }

    fn decode(&self, p: &[f32]) -> (GrandV3Calibration, f32) {
        let mut cal = GrandV3Calibration::concert_grand();
        cal.hammer_stiffness_scale = lerp_param(0.95, 1.28, p[0]);
        cal.hammer_exponent_offset = lerp_param(-0.04, 0.12, p[1]);
        cal.hammer_damping_scale = lerp_param(0.82, 0.94, p[2]);
        cal.strike_position_scale = lerp_param(0.96, 1.03, p[3]);
        cal.brightness_scale = lerp_param(0.85, 1.18, p[4]);
        cal.vel_bright_floor = lerp_param(0.50, 0.84, p[5]);
        cal.vel_stiff_floor = lerp_param(0.52, 0.64, p[6]);
        cal.vel_stiff_slope = lerp_param(0.92, 1.08, p[7]);
        cal.body_ir_mix = lerp_param(0.25, 0.32, p[8]);
        let sb_mix = UnsampledGrandPreset::concert_grand_9ft().soundboard_mix;
        (cal, sb_mix)
    }

    fn encode_default(&self) -> Vec<f32> {
        let cal = GrandV3Calibration::concert_grand();
        vec![
            inv_lerp_param(0.95, 1.28, cal.hammer_stiffness_scale),
            inv_lerp_param(-0.04, 0.12, cal.hammer_exponent_offset),
            inv_lerp_param(0.82, 0.94, cal.hammer_damping_scale),
            inv_lerp_param(0.96, 1.03, cal.strike_position_scale),
            inv_lerp_param(0.85, 1.18, cal.brightness_scale),
            inv_lerp_param(0.50, 0.84, cal.vel_bright_floor),
            inv_lerp_param(0.52, 0.64, cal.vel_stiff_floor),
            inv_lerp_param(0.92, 1.08, cal.vel_stiff_slope),
            inv_lerp_param(0.25, 0.32, cal.body_ir_mix),
        ]
    }
}

impl MultiConditionInstrument for GrandCalibAdapter {
    fn param_count(&self) -> usize {
        self.specs_norm.len()
    }
    fn param_specs(&self) -> Vec<FitParamSpec> {
        self.specs_norm.clone()
    }
    fn initial_params(&self) -> Vec<f32> {
        self.encode_default()
    }
    fn render_condition(
        &mut self,
        params: &[f32],
        condition_idx: usize,
        out_l: &mut [f32],
        out_r: &mut [f32],
    ) {
        let (cal, sb_mix) = self.decode(params);
        self.engine.load_preset(0);
        self.engine.set_calibration(cal);
        self.engine.set_param(9, sb_mix);
        self.engine.set_param(14, 0.12);
        let spec = &self.cond_specs[condition_idx];
        render_symp_condition(&mut self.engine, spec, out_l, out_r);
    }
}

fn summarize_conditions(
    inst: &mut impl MultiConditionInstrument,
    params: &[f32],
    target: &MultiConditionTarget,
) {
    for (idx, cond) in target.conditions.iter().enumerate() {
        let n = cond.mono.len();
        let mut l = vec![0.0_f32; n];
        let mut r = vec![0.0_f32; n];
        inst.render_condition(params, idx, &mut l, &mut r);
        let mono: Vec<f32> = l.iter().zip(r.iter()).map(|(&a, &b)| 0.5 * (a + b)).collect();
        let mc = analyze_timbre(&mono, target.sample_rate);
        let mt = analyze_timbre(&cond.mono, target.sample_rate);
        let h_c = compute_hf_hiss_ratio_db(&mono, target.sample_rate);
        let h_t = compute_hf_hiss_ratio_db(&cond.mono, target.sample_rate);
        let hnr_c = compute_hnr_db(&mono, target.sample_rate);
        let hnr_t = compute_hnr_db(&cond.mono, target.sample_rate);
        println!(
            "    [{name}] centroid={c_hz:.1} Hz (ref {r_hz:.1}), hiss={hc:.1} dB (ref {ht:.1}), HNR={hnrc:.1} dB (ref {hnrt:.1})",
            name = cond.name,
            c_hz = mc.spectral_centroid_hz,
            r_hz = mt.spectral_centroid_hz,
            hc = h_c,
            ht = h_t,
            hnrc = hnr_c,
            hnrt = hnr_t,
        );
    }
    if let (Some(pp_i), Some(ff_i)) = (target.pp_condition_idx, target.ff_condition_idx) {
        let n_pp = target.conditions[pp_i].mono.len();
        let n_ff = target.conditions[ff_i].mono.len();
        let mut l_pp = vec![0.0_f32; n_pp];
        let mut r_pp = vec![0.0_f32; n_pp];
        let mut l_ff = vec![0.0_f32; n_ff];
        let mut r_ff = vec![0.0_f32; n_ff];
        inst.render_condition(params, pp_i, &mut l_pp, &mut r_pp);
        inst.render_condition(params, ff_i, &mut l_ff, &mut r_ff);
        let m_pp: Vec<f32> = l_pp.iter().zip(r_pp.iter()).map(|(&a, &b)| 0.5 * (a + b)).collect();
        let m_ff: Vec<f32> = l_ff.iter().zip(r_ff.iter()).map(|(&a, &b)| 0.5 * (a + b)).collect();
        let b = compute_bloom_above_3f0_db(
            &m_pp,
            &m_ff,
            target.conditions[pp_i].f0_hz,
            target.sample_rate,
        );
        println!(
            "    [pp->ff bloom >3*f0] synth={b:.2} dB (target {tgt:.2} dB)",
            tgt = target.target_bloom_db
        );
    }
}

fn verify_initial_params_roundtrip() {
    for (inst, p_idx, name) in [
        (BowedInstrument::Violin, 0usize, "Violin"),
        (BowedInstrument::Cello, 7usize, "Cello"),
    ] {
        let ad = BowedCalibAdapter::new(inst, p_idx, Vec::new());
        let p0 = ad.initial_params();
        let (cal_rt, bp_rt, sd_rt) = ad.decode(&p0);
        let cal_exp = BowedV3Calibration::for_instrument(inst);
        let pr_exp = BowedV3Preset::ALL[p_idx];
        assert!(
            (cal_rt.bridge_bright_scale - cal_exp.bridge_bright_scale).abs() < 1e-4
                && (cal_rt.bow_pressure_bloom - cal_exp.bow_pressure_bloom).abs() < 1e-4
                && (cal_rt.body_ir_mix - cal_exp.body_ir_mix).abs() < 1e-4
                && (bp_rt - pr_exp.bow_position).abs() < 1e-4
                && (sd_rt - pr_exp.string_damping).abs() < 1e-4,
            "{name} initial_params() clamped out of adapter bounds!"
        );
    }
    for (model, p_idx, name) in [
        (WindsV3Model::TenorSax, 0usize, "TenorSax"),
        (WindsV3Model::Trumpet, 7usize, "Trumpet"),
    ] {
        let ad = WindsCalibAdapter::new(model, p_idx, Vec::new());
        let p0 = ad.initial_params();
        let (cal_rt, bf_rt, th_rt) = ad.decode(&p0);
        let cal_exp = WindsV3Calibration::for_model(model);
        let pr_exp = WindsV3Preset::ALL[p_idx];
        assert!(
            (cal_rt.viscothermal_damp_scale - cal_exp.viscothermal_damp_scale).abs() < 1e-4
                && (cal_rt.exciter_slope_scale - cal_exp.exciter_slope_scale).abs() < 1e-4
                && (cal_rt.refl_gain_scale - cal_exp.refl_gain_scale).abs() < 1e-4
                && (bf_rt - pr_exp.bore_flare).abs() < 1e-4
                && (th_rt - pr_exp.tonehole_cutoff).abs() < 1e-4,
            "{name} initial_params() clamped out of adapter bounds!"
        );
    }
    let gnd = GrandCalibAdapter::new(Vec::new());
    let p0 = gnd.initial_params();
    let (cal_rt, _) = gnd.decode(&p0);
    let cal_exp = GrandV3Calibration::concert_grand();
    assert!(
        (cal_rt.hammer_stiffness_scale - cal_exp.hammer_stiffness_scale).abs() < 1e-4
            && (cal_rt.brightness_scale - cal_exp.brightness_scale).abs() < 1e-4
            && (cal_rt.vel_bright_floor - cal_exp.vel_bright_floor).abs() < 1e-4
            && (cal_rt.body_ir_mix - cal_exp.body_ir_mix).abs() < 1e-4,
        "ConcertGrand initial_params() clamped out of adapter bounds!"
    );
}

fn main() {
    let args: Vec<String> = env::args().collect();
    let mut targets_path = PathBuf::from("artifacts/calibration_targets.json");
    let mut max_evals = 95usize;
    let mut render_demos_dir: Option<PathBuf> = None;
    let mut skip_fit = false;
    let mut i = 1usize;
    while i < args.len() {
        match args[i].as_str() {
            "--targets" if i + 1 < args.len() => {
                targets_path = PathBuf::from(&args[i + 1]);
                i += 2;
            }
            "--evals" if i + 1 < args.len() => {
                max_evals = args[i + 1].parse().unwrap_or(95);
                i += 2;
            }
            "--render-demos" if i + 1 < args.len() => {
                render_demos_dir = Some(PathBuf::from(&args[i + 1]));
                i += 2;
            }
            "--no-fit" => {
                skip_fit = true;
                i += 1;
            }
            _ => i += 1,
        }
    }

    verify_initial_params_roundtrip();

    if skip_fit {
        if let Some(out_dir) = render_demos_dir {
            render_demo_check_wavs(&out_dir, None, None, None, None, None);
        }
        return;
    }

    let json_str = fs::read_to_string(&targets_path).unwrap_or_else(|e| {
        panic!("Failed to read {}: {e}", targets_path.display());
    });
    let root: Value = serde_json::from_str(&json_str).expect("valid calibration_targets.json");
    let insts = root
        .get("instruments")
        .and_then(|v| v.as_object())
        .expect("instruments map");

    let fitter = AcousticFitter::new(FitConfig {
        sample_rate: TARGET_SR,
        max_evaluations: max_evals,
        multi_starts: 2,
        initial_step: 0.22,
        min_step: 0.02,
        enable_nelder_mead: true,
        nelder_mead_iters: 20,
        seed: 0xCA11_B4A7_E300_0001,
        ..FitConfig::default()
    });

    println!("=== SYMP V3 Closed-Loop Multi-Condition Calibration ({}) ===", targets_path.display());

    let mut fit_vln: Option<(BowedV3Calibration, f32, f32)> = None;
    let mut fit_cel: Option<(BowedV3Calibration, f32, f32)> = None;
    let mut fit_sax: Option<(WindsV3Calibration, f32, f32)> = None;
    let mut fit_tpt: Option<(WindsV3Calibration, f32, f32)> = None;
    let mut fit_gnd: Option<GrandV3Calibration> = None;

    // 1. Solo Violin
    if let Some(vln_obj) = insts.get("violin") {
        let refs = parse_ref_clips(
            vln_obj
                .get("train_refs")
                .and_then(|v| v.as_array())
                .map(|a| a.as_slice())
                .unwrap_or(&[]),
        );
        let bloom_db = vln_obj
            .get("bloom_above_3f0_db")
            .and_then(|v| v.as_f64())
            .unwrap_or(9.38) as f32;
        let (conds, cspecs, pp_i, ff_i) = select_calibration_conditions(&refs, &[62, 69]);
        if !conds.is_empty() {
            let mut target = MultiConditionTarget::new(TARGET_SR, conds);
            target.pp_condition_idx = pp_i;
            target.ff_condition_idx = ff_i;
            target.target_bloom_db = bloom_db;
            target.bloom_weight = 0.24;
            let mut adapter = BowedCalibAdapter::new(BowedInstrument::Violin, 0, cspecs);
            let rep = fitter.fit_multi(&mut adapter, &target);
            let (cal, bow_pos, str_damp) = adapter.decode(&rep.best_params);
            println!(
                "\n[1/5 Violin] loss: {:.4} -> {:.4} ({:.1}% improvement, {} evals)",
                rep.initial_loss, rep.final_loss, rep.improvement_pct, rep.evaluations
            );
            summarize_conditions(&mut adapter, &rep.best_params, &target);
            println!("  CALIBRATED_VIOLIN = {cal:#?}, preset.bow_position={bow_pos:.4}, preset.string_damping={str_damp:.4}");
            fit_vln = Some((cal, bow_pos, str_damp));
        }
    }

    // 2. Solo Cello
    if let Some(cel_obj) = insts.get("cello") {
        let refs = parse_ref_clips(
            cel_obj
                .get("train_refs")
                .and_then(|v| v.as_array())
                .map(|a| a.as_slice())
                .unwrap_or(&[]),
        );
        let bloom_db = cel_obj
            .get("bloom_above_3f0_db")
            .and_then(|v| v.as_f64())
            .unwrap_or(2.13) as f32;
        let (conds, cspecs, pp_i, ff_i) = select_calibration_conditions(&refs, &[48, 57]);
        if !conds.is_empty() {
            let mut target = MultiConditionTarget::new(TARGET_SR, conds);
            target.pp_condition_idx = pp_i;
            target.ff_condition_idx = ff_i;
            target.target_bloom_db = bloom_db;
            target.bloom_weight = 0.24;
            let mut adapter = BowedCalibAdapter::new(BowedInstrument::Cello, 7, cspecs);
            let rep = fitter.fit_multi(&mut adapter, &target);
            let (cal, bow_pos, str_damp) = adapter.decode(&rep.best_params);
            println!(
                "\n[2/5 Cello] loss: {:.4} -> {:.4} ({:.1}% improvement, {} evals)",
                rep.initial_loss, rep.final_loss, rep.improvement_pct, rep.evaluations
            );
            summarize_conditions(&mut adapter, &rep.best_params, &target);
            println!("  CALIBRATED_CELLO = {cal:#?}, preset.bow_position={bow_pos:.4}, preset.string_damping={str_damp:.4}");
            fit_cel = Some((cal, bow_pos, str_damp));
        }
    }

    // 3. Tenor Saxophone
    if let Some(sax_obj) = insts.get("tenor_sax") {
        let refs = parse_ref_clips(
            sax_obj
                .get("train_refs")
                .and_then(|v| v.as_array())
                .map(|a| a.as_slice())
                .unwrap_or(&[]),
        );
        let bloom_db = sax_obj
            .get("bloom_above_3f0_db")
            .and_then(|v| v.as_f64())
            .unwrap_or(12.42) as f32;
        let (conds, cspecs, pp_i, ff_i) = select_calibration_conditions(&refs, &[57, 62]);
        if !conds.is_empty() {
            let mut target = MultiConditionTarget::new(TARGET_SR, conds);
            target.pp_condition_idx = pp_i;
            target.ff_condition_idx = ff_i;
            target.target_bloom_db = bloom_db;
            target.bloom_weight = 0.24;
            let mut adapter = WindsCalibAdapter::new(WindsV3Model::TenorSax, 0, cspecs);
            let rep = fitter.fit_multi(&mut adapter, &target);
            let (cal, flare, tonehole) = adapter.decode(&rep.best_params);
            println!(
                "\n[3/5 TenorSax] loss: {:.4} -> {:.4} ({:.1}% improvement, {} evals)",
                rep.initial_loss, rep.final_loss, rep.improvement_pct, rep.evaluations
            );
            summarize_conditions(&mut adapter, &rep.best_params, &target);
            println!("  CALIBRATED_TENOR_SAX = {cal:#?}, preset.bore_flare={flare:.4}, preset.tonehole_cutoff={tonehole:.4}");
            fit_sax = Some((cal, flare, tonehole));
        }
    }

    // 4. Concert Trumpet
    if let Some(tpt_obj) = insts.get("trumpet") {
        let refs = parse_ref_clips(
            tpt_obj
                .get("train_refs")
                .and_then(|v| v.as_array())
                .map(|a| a.as_slice())
                .unwrap_or(&[]),
        );
        let bloom_db = tpt_obj
            .get("bloom_above_3f0_db")
            .and_then(|v| v.as_f64())
            .unwrap_or(19.04) as f32;
        let (conds, cspecs, pp_i, ff_i) = select_calibration_conditions(&refs, &[60, 69]);
        if !conds.is_empty() {
            let mut target = MultiConditionTarget::new(TARGET_SR, conds);
            target.pp_condition_idx = pp_i;
            target.ff_condition_idx = ff_i;
            target.target_bloom_db = bloom_db;
            target.bloom_weight = 0.24;
            let mut adapter = WindsCalibAdapter::new(WindsV3Model::Trumpet, 7, cspecs);
            let rep = fitter.fit_multi(&mut adapter, &target);
            let (cal, flare, tonehole) = adapter.decode(&rep.best_params);
            println!(
                "\n[4/5 Trumpet] loss: {:.4} -> {:.4} ({:.1}% improvement, {} evals)",
                rep.initial_loss, rep.final_loss, rep.improvement_pct, rep.evaluations
            );
            summarize_conditions(&mut adapter, &rep.best_params, &target);
            println!("  CALIBRATED_TRUMPET = {cal:#?}, preset.bore_flare={flare:.4}, preset.tonehole_cutoff={tonehole:.4}");
            fit_tpt = Some((cal, flare, tonehole));
        }
    }

    // 5. Concert Grand Piano
    if let Some(pno_obj) = insts.get("piano") {
        let refs = parse_ref_clips(
            pno_obj
                .get("train_refs")
                .and_then(|v| v.as_array())
                .map(|a| a.as_slice())
                .unwrap_or(&[]),
        );
        let bloom_db = pno_obj
            .get("bloom_above_3f0_db")
            .and_then(|v| v.as_f64())
            .unwrap_or(7.58) as f32;
        let (conds, cspecs, pp_i, ff_i) = select_calibration_conditions(&refs, &[60, 72]);
        if !conds.is_empty() {
            let mut target = MultiConditionTarget::new(TARGET_SR, conds);
            target.pp_condition_idx = pp_i;
            target.ff_condition_idx = ff_i;
            target.target_bloom_db = bloom_db;
            target.bloom_weight = 0.24;
            let mut adapter = GrandCalibAdapter::new(cspecs);
            let rep = fitter.fit_multi(&mut adapter, &target);
            let (cal, sb_mix) = adapter.decode(&rep.best_params);
            println!(
                "\n[5/5 ConcertGrand] loss: {:.4} -> {:.4} ({:.1}% improvement, {} evals)",
                rep.initial_loss, rep.final_loss, rep.improvement_pct, rep.evaluations
            );
            summarize_conditions(&mut adapter, &rep.best_params, &target);
            println!("  CALIBRATED_GRAND = {cal:#?}, preset.soundboard_mix={sb_mix:.4}");
            fit_gnd = Some(cal);
        }
    }

    if let Some(out_dir) = render_demos_dir {
        render_demo_check_wavs(&out_dir, fit_vln, fit_cel, fit_sax, fit_tpt, fit_gnd);
    }
}

fn write_wav_i16_stereo_check(path: &Path, sr: u32, l: &[f32], r: &[f32]) {
    let n = l.len().min(r.len());
    let data_bytes = (n * 4) as u32;
    let mut buf = Vec::with_capacity(44 + data_bytes as usize);
    buf.extend_from_slice(b"RIFF");
    buf.extend_from_slice(&(36 + data_bytes).to_le_bytes());
    buf.extend_from_slice(b"WAVEfmt ");
    buf.extend_from_slice(&16u32.to_le_bytes());
    buf.extend_from_slice(&1u16.to_le_bytes());
    buf.extend_from_slice(&2u16.to_le_bytes());
    buf.extend_from_slice(&sr.to_le_bytes());
    buf.extend_from_slice(&(sr * 4).to_le_bytes());
    buf.extend_from_slice(&4u16.to_le_bytes());
    buf.extend_from_slice(&16u16.to_le_bytes());
    buf.extend_from_slice(b"data");
    buf.extend_from_slice(&data_bytes.to_le_bytes());

    let peak = l.iter().chain(r.iter()).fold(0.0f32, |acc, &x| acc.max(x.abs()));
    let gain = if peak > 1e-4 { (0.84 / peak).min(4.0) } else { 1.0 };
    for i in 0..n {
        let sl = ((l[i] * gain).clamp(-1.0, 1.0) * 32767.0).round() as i16;
        let sr_s = ((r[i] * gain).clamp(-1.0, 1.0) * 32767.0).round() as i16;
        buf.extend_from_slice(&sl.to_le_bytes());
        buf.extend_from_slice(&sr_s.to_le_bytes());
    }
    fs::write(path, buf).expect("write wav");
}

fn render_phrase_check(
    inst: &mut dyn SympInstrument,
    sr: f32,
    total_s: f32,
    notes: &[(f32, f32, u8, f32)],
    expr_swell: bool,
    sustain_pedal: bool,
) -> (Vec<f32>, Vec<f32>) {
    let total_frames = (sr * total_s) as usize;
    let mut out_l = vec![0.0f32; total_frames];
    let mut out_r = vec![0.0f32; total_frames];
    let block = 128usize;
    let mut pos = 0usize;
    while pos < total_frames {
        let end = (pos + block).min(total_frames);
        let mut evs: Vec<SympEvent> = Vec::new();
        if pos == 0 && sustain_pedal {
            evs.push(SympEvent {
                sample_offset: 0,
                kind: SympEventKind::ControlChange { cc: 64, value: 1.0 },
            });
        }
        if expr_swell {
            let t = pos as f32 / sr;
            let swell = 0.48 + 0.44 * (0.5 - 0.5 * (t * std::f32::consts::PI * 0.85).cos());
            evs.push(SympEvent {
                sample_offset: 0,
                kind: SympEventKind::ControlChange {
                    cc: 11,
                    value: swell.clamp(0.15, 0.98),
                },
            });
        }
        for &(start_s, dur_s, note, vel) in notes {
            let on_f = (start_s * sr) as usize;
            let off_f = ((start_s + dur_s) * sr) as usize;
            if on_f >= pos && on_f < end {
                evs.push(SympEvent {
                    sample_offset: (on_f - pos) as u32,
                    kind: SympEventKind::NoteOn { note, velocity: vel },
                });
            }
            if off_f >= pos && off_f < end {
                evs.push(SympEvent {
                    sample_offset: (off_f - pos) as u32,
                    kind: SympEventKind::NoteOff { note },
                });
            }
        }
        inst.process(&evs, &mut out_l[pos..end], &mut out_r[pos..end]);
        pos = end;
    }
    let e: f32 = out_l.iter().map(|x| x * x).sum::<f32>() / out_l.len().max(1) as f32;
    let pk = out_l.iter().fold(0.0f32, |a, &x| a.max(x.abs()));
    println!("  [render-check] pre-norm rms={:.4}, pk={pk:.4}", e.sqrt());
    (out_l, out_r)
}

fn render_demo_check_wavs(
    out_dir: &Path,
    fit_vln: Option<(BowedV3Calibration, f32, f32)>,
    fit_cel: Option<(BowedV3Calibration, f32, f32)>,
    fit_sax: Option<(WindsV3Calibration, f32, f32)>,
    fit_tpt: Option<(WindsV3Calibration, f32, f32)>,
    fit_gnd: Option<GrandV3Calibration>,
) {
    let sr = TARGET_SR as f32;
    fs::create_dir_all(out_dir).expect("mkdir render-check");

    let violin_melody = [
        (0.05, 0.85, 69, 0.78),
        (0.88, 0.65, 72, 0.82),
        (1.50, 0.95, 76, 0.88),
        (2.42, 0.60, 74, 0.80),
        (3.00, 1.35, 72, 0.76),
    ];
    let mut vln = SympBowedV3Engine::from_preset(sr, BowedV3Preset::ALL[0]);
    if let Some((cal, bp, sd)) = fit_vln {
        vln.set_calibration(cal);
        vln.set_param(5, bp);
        vln.set_param(10, sd);
    }
    let (l, r) = render_phrase_check(&mut vln, sr, 4.8, &violin_melody, true, false);
    write_wav_i16_stereo_check(&out_dir.join("01_bowed_v3_violin.wav"), TARGET_SR, &l, &r);

    let cello_melody = [
        (0.05, 0.90, 43, 0.80),
        (0.92, 0.70, 50, 0.84),
        (1.60, 0.95, 55, 0.88),
        (2.52, 0.65, 53, 0.82),
        (3.15, 1.25, 50, 0.78),
    ];
    let mut cel = SympBowedV3Engine::from_preset(sr, BowedV3Preset::ALL[7]);
    if let Some((cal, bp, sd)) = fit_cel {
        cel.set_calibration(cal);
        cel.set_param(5, bp);
        cel.set_param(10, sd);
    }
    let (l, r) = render_phrase_check(&mut cel, sr, 4.8, &cello_melody, true, false);
    write_wav_i16_stereo_check(&out_dir.join("02_bowed_v3_cello.wav"), TARGET_SR, &l, &r);

    let sax_lick = [
        (0.05, 0.55, 58, 0.75),
        (0.62, 0.45, 62, 0.82),
        (1.08, 0.50, 65, 0.86),
        (1.60, 0.35, 68, 0.90),
        (1.98, 0.65, 67, 0.84),
        (2.66, 1.35, 65, 0.78),
    ];
    let mut sax = SympWindsV3Engine::from_preset(sr, 0);
    if let Some((cal, bf, th)) = fit_sax {
        sax.set_calibration(cal);
        sax.set_param(10, bf);
        sax.set_param(11, th);
    }
    let (l, r) = render_phrase_check(&mut sax, sr, 4.5, &sax_lick, true, false);
    write_wav_i16_stereo_check(&out_dir.join("03_winds_v3_tenor_sax.wav"), TARGET_SR, &l, &r);

    let tpt_fanfare = [
        (0.05, 0.55, 60, 0.55),
        (0.65, 0.45, 67, 0.78),
        (1.15, 0.45, 72, 0.90),
        (1.65, 0.35, 76, 0.95),
        (2.05, 1.50, 79, 0.98),
    ];
    let mut tpt = SympWindsV3Engine::from_preset(sr, 7);
    if let Some((cal, bf, th)) = fit_tpt {
        tpt.set_calibration(cal);
        tpt.set_param(10, bf);
        tpt.set_param(11, th);
    }
    let (l, r) = render_phrase_check(&mut tpt, sr, 4.2, &tpt_fanfare, true, false);
    write_wav_i16_stereo_check(&out_dir.join("04_winds_v3_trumpet.wav"), TARGET_SR, &l, &r);

    let piano_notes = [
        (0.05, 1.8, 48, 0.74),
        (0.25, 1.6, 55, 0.68),
        (0.45, 1.4, 60, 0.72),
        (0.65, 1.2, 63, 0.76),
        (0.85, 1.0, 67, 0.80),
        (1.05, 1.8, 70, 0.82),
        (1.75, 1.8, 44, 0.76),
        (1.95, 1.6, 56, 0.70),
        (2.15, 1.4, 60, 0.74),
        (2.35, 1.6, 67, 0.84),
    ];
    let mut grand =
        SympUnsampledGrandEngine::new(sr, UnsampledGrandPreset::concert_grand_9ft());
    if let Some(cal) = fit_gnd {
        grand.set_calibration(cal);
    }
    let (l, r) = render_phrase_check(&mut grand, sr, 4.5, &piano_notes, false, true);
    write_wav_i16_stereo_check(&out_dir.join("05_unsampled_grand.wav"), TARGET_SR, &l, &r);
}

//! Acoustic calibration & voicing audit for SYMP Mono-D (Moog), Poly-5 Pro (Prophet-5/6),
//! and HexaFM 6 (DX7). Outputs a single JSON document to stdout.
//!
//! Run:
//!   CARGO_TARGET_DIR=/tmp/synth-tuner cargo run -p symp-dsp --release --example synth_calibration_audit

use std::f64::consts::PI;

use symp_dsp::analog::{MonoDPreset, SympMonoDEngine};
use symp_dsp::fm6_pro::SympFm6ProEngine;
use symp_dsp::poly5_pro::{p as p5, SympPoly5ProEngine};
use symp_model::{midi_note_to_hz, SympEvent, SympEventKind, SympInstrument};

const SR: f32 = 48_000.0;
const BLOCK: usize = 256;

fn fft_radix2(re: &mut [f64], im: &mut [f64]) {
    let n = re.len();
    debug_assert!(n.is_power_of_two());
    let mut j = 0usize;
    for i in 1..n {
        let mut bit = n >> 1;
        while j & bit != 0 {
            j ^= bit;
            bit >>= 1;
        }
        j ^= bit;
        if i < j {
            re.swap(i, j);
            im.swap(i, j);
        }
    }
    let mut len = 2;
    while len <= n {
        let ang = -2.0 * PI / (len as f64);
        let (wlen_re, wlen_im) = (ang.cos(), ang.sin());
        for i in (0..n).step_by(len) {
            let (mut w_re, mut w_im) = (1.0, 0.0);
            for k in 0..(len / 2) {
                let u_re = re[i + k];
                let u_im = im[i + k];
                let v_re = re[i + k + len / 2] * w_re - im[i + k + len / 2] * w_im;
                let v_im = re[i + k + len / 2] * w_im + im[i + k + len / 2] * w_re;
                re[i + k] = u_re + v_re;
                im[i + k] = u_im + v_im;
                re[i + k + len / 2] = u_re - v_re;
                im[i + k + len / 2] = u_im - v_im;
                let nw_re = w_re * wlen_re - w_im * wlen_im;
                let nw_im = w_re * wlen_im + w_im * wlen_re;
                w_re = nw_re;
                w_im = nw_im;
            }
        }
        len <<= 1;
    }
}

fn mag_spectrum(samples: &[f32], n_fft: usize) -> Vec<f64> {
    let start = samples.len().saturating_sub(n_fft);
    let slice = &samples[start..];
    let mut re = vec![0.0f64; n_fft];
    let mut im = vec![0.0f64; n_fft];
    let len = slice.len().min(n_fft);
    for i in 0..len {
        let w = 0.5 * (1.0 - (2.0 * PI * i as f64 / (len as f64 - 1.0)).cos());
        re[i] = slice[i] as f64 * w;
    }
    fft_radix2(&mut re, &mut im);
    let half = n_fft / 2;
    (0..=half).map(|k| (re[k] * re[k] + im[k] * im[k]).sqrt()).collect()
}

fn spectral_centroid_hz(mags: &[f64], sr: f64) -> f64 {
    let n_fft = (mags.len() - 1) * 2;
    let bin_hz = sr / n_fft as f64;
    let mut num = 0.0;
    let mut den = 0.0;
    for (k, &m) in mags.iter().enumerate().skip(1) {
        let p = m * m;
        num += (k as f64 * bin_hz) * p;
        den += p;
    }
    if den > 1e-20 { num / den } else { 0.0 }
}

fn dbfs(x: f64) -> f64 {
    if x <= 1e-9 { -180.0 } else { 20.0 * x.log10() }
}

fn render_mono(inst: &mut dyn SympInstrument, notes: &[u8], hold_secs: f32, rel_secs: f32) -> (Vec<f32>, f64, f64) {
    let hold_blocks = ((hold_secs * SR) as usize + BLOCK - 1) / BLOCK;
    let rel_blocks = ((rel_secs * SR) as usize + BLOCK - 1) / BLOCK;
    let on: Vec<SympEvent> = notes
        .iter()
        .map(|&n| SympEvent { sample_offset: 0, kind: SympEventKind::NoteOn { note: n, velocity: 0.85 } })
        .collect();
    let off: Vec<SympEvent> = notes
        .iter()
        .map(|&n| SympEvent { sample_offset: 0, kind: SympEventKind::NoteOff { note: n } })
        .collect();
    let mut l = vec![0.0f32; BLOCK];
    let mut r = vec![0.0f32; BLOCK];
    let mut mono = Vec::with_capacity((hold_blocks + rel_blocks) * BLOCK);
    let mut peak = 0.0f64;
    let mut sum_sq = 0.0f64;
    let mut count = 0usize;
    for b in 0..(hold_blocks + rel_blocks) {
        let ev: &[SympEvent] = if b == 0 {
            &on
        } else if b == hold_blocks {
            &off
        } else {
            &[]
        };
        inst.process(ev, &mut l, &mut r);
        for i in 0..BLOCK {
            let m = 0.5 * (l[i] + r[i]);
            let a = (l[i].abs().max(r[i].abs())) as f64;
            if a > peak { peak = a; }
            if b < hold_blocks {
                sum_sq += (m as f64) * (m as f64);
                count += 1;
            }
            mono.push(m);
        }
    }
    let rms = if count > 0 { (sum_sq / count as f64).sqrt() } else { 0.0 };
    (mono, rms, peak)
}

/// Measure harmonic-to-aliasing ratio (dB) on a sustained high note.
/// Returns (rms_dbfs, peak_dbfs, centroid_hz, aliasing_snr_db, max_alias_spur_db).
fn measure_aliasing(samples: &[f32], f0_hz: f64) -> (f64, f64, f64, f64, f64) {
    let n_fft = 16384;
    // Skip initial 150ms transient
    let skip = (0.15 * SR as f64) as usize;
    let steady = if samples.len() > skip + n_fft { &samples[skip..skip + n_fft] } else { samples };
    let peak = steady.iter().map(|s| s.abs() as f64).fold(0.0f64, f64::max);
    let rms = (steady.iter().map(|s| (*s as f64).powi(2)).sum::<f64>() / steady.len().max(1) as f64).sqrt();
    let mags = mag_spectrum(steady, n_fft);
    let centroid = spectral_centroid_hz(&mags, SR as f64);
    let bin_hz = SR as f64 / n_fft as f64;

    let mut is_harm = vec![false; mags.len()];
    // Exclude DC / sub-50Hz
    for k in 0..((50.0 / bin_hz) as usize).min(mags.len()) {
        is_harm[k] = true;
    }
    let mut h = 1usize;
    while (h as f64 * f0_hz) < (SR as f64 * 0.5) {
        let center = (h as f64 * f0_hz / bin_hz).round() as isize;
        for dk in -4..=4 {
            let idx = center + dk;
            if idx >= 0 && (idx as usize) < is_harm.len() {
                is_harm[idx as usize] = true;
            }
        }
        h += 1;
    }
    let mut harm_pow = 0.0f64;
    let mut alias_pow = 0.0f64;
    let mut fund_mag = 0.0f64;
    let mut max_alias_mag = 0.0f64;
    let f0_bin = (f0_hz / bin_hz).round() as usize;
    for k in f0_bin.saturating_sub(3)..=(f0_bin + 3).min(mags.len() - 1) {
        if mags[k] > fund_mag { fund_mag = mags[k]; }
    }
    for (k, &m) in mags.iter().enumerate() {
        let p = m * m;
        if is_harm[k] {
            if k >= ((50.0 / bin_hz) as usize) {
                harm_pow += p;
            }
        } else {
            alias_pow += p;
            if m > max_alias_mag { max_alias_mag = m; }
        }
    }
    let snr_db = if alias_pow > 1e-24 && harm_pow > 1e-24 {
        10.0 * (harm_pow / alias_pow).log10()
    } else {
        120.0
    };
    let spur_db = if fund_mag > 1e-12 && max_alias_mag > 1e-12 {
        20.0 * (max_alias_mag / fund_mag).log10()
    } else {
        -120.0
    };
    (dbfs(rms), dbfs(peak), centroid, snr_db, spur_db)
}

/// Measure dominant spectral peak (Hz) and prominence above median spectrum (dB).
fn resonant_peak(samples: &[f32]) -> (f64, f64, f64, f64) {
    let n_fft = 8192;
    let skip = (0.15 * SR as f64) as usize;
    let steady = if samples.len() > skip + n_fft { &samples[skip..skip + n_fft] } else { samples };
    let rms = (steady.iter().map(|s| (*s as f64).powi(2)).sum::<f64>() / steady.len().max(1) as f64).sqrt();
    let mags = mag_spectrum(steady, n_fft);
    let centroid = spectral_centroid_hz(&mags, SR as f64);
    let bin_hz = SR as f64 / n_fft as f64;
    let lo = (60.0 / bin_hz) as usize;
    let hi = ((18000.0 / bin_hz) as usize).min(mags.len() - 1);
    let mut best_k = lo;
    let mut best_m = 0.0f64;
    let mut vals: Vec<f64> = Vec::with_capacity(hi - lo + 1);
    for k in lo..=hi {
        vals.push(mags[k]);
        if mags[k] > best_m {
            best_m = mags[k];
            best_k = k;
        }
    }
    vals.sort_by(|a, b| a.partial_cmp(b).unwrap_or(std::cmp::Ordering::Equal));
    let med = vals[vals.len() / 2].max(1e-12);
    let prom_db = 20.0 * (best_m.max(1e-12) / med).log10();
    (dbfs(rms), centroid, best_k as f64 * bin_hz, prom_db)
}

fn esc(s: &str) -> String {
    s.replace('\\', "\\\\").replace('"', "\\\"")
}

fn audit_presets(inst: &mut dyn SympInstrument, notes: &[u8], hold_secs: f32) -> String {
    let mut entries = Vec::new();
    let n = inst.preset_count();
    for i in 0..n {
        inst.reset();
        inst.load_preset(i);
        let meta = inst.preset_meta(i);
        let (mono, rms, peak) = render_mono(inst, notes, hold_secs, 0.15);
        let hold_len = ((hold_secs * SR) as usize).min(mono.len());
        let mags = mag_spectrum(&mono[..hold_len], 8192);
        let centroid = spectral_centroid_hz(&mags, SR as f64);
        entries.push(format!(
            "{{\"index\":{},\"name\":\"{}\",\"category\":\"{}\",\"rms_dbfs\":{:.2},\"peak_lin\":{:.4},\"peak_dbfs\":{:.2},\"centroid_hz\":{:.1}}}",
            i, esc(meta.name), esc(meta.category), dbfs(rms), peak, dbfs(peak), centroid
        ));
    }
    format!("[{}]", entries.join(","))
}

fn main() {
    // 1. SympMonoDEngine (Moog Model D)
    let mut monod = SympMonoDEngine::new(SR, MonoDPreset::sub_bass_1971());
    let monod_presets = audit_presets(&mut monod, &[45], 0.55);

    // Mono-D aliasing probe (single sawtooth, wide open filter, zero reverb)
    let mut monod_alias = Vec::new();
    for &midi in &[84u8, 96u8] {
        monod.reset();
        monod.load_preset(1); // Fat Lead
        monod.set_param(0, 1.0); // Osc1
        monod.set_param(1, 0.0); // Osc2 off
        monod.set_param(2, 0.0); // Osc3 off
        monod.set_param(5, 18000.0); // Cutoff max
        monod.set_param(6, 0.0); // Res 0
        monod.set_param(7, 1.0); // Drive 1x
        monod.set_param(8, 0.0); // Env amt 0
        monod.set_param(13, 0.0); // Reverb 0
        let (mono, _, _) = render_mono(&mut monod, &[midi], 0.65, 0.05);
        let f0 = midi_note_to_hz(midi as f32) as f64;
        let (rms_db, pk_db, cent, snr, spur) = measure_aliasing(&mono, f0);
        monod_alias.push(format!(
            "{{\"midi\":{},\"f0_hz\":{:.2},\"rms_dbfs\":{:.2},\"peak_dbfs\":{:.2},\"centroid_hz\":{:.1},\"aliasing_snr_db\":{:.2},\"max_spur_db\":{:.2}}}",
            midi, f0, rms_db, pk_db, cent, snr, spur
        ));
    }

    // Mono-D filter cutoff & resonance sweep on A2 (MIDI 45 = 110 Hz)
    let mut monod_filter = Vec::new();
    for &cutoff in &[200.0f32, 600.0, 1500.0, 4000.0, 12000.0] {
        for &res in &[0.0f32, 0.55, 0.85, 0.96] {
            monod.reset();
            monod.load_preset(1);
            monod.set_param(0, 1.0);
            monod.set_param(1, 0.0);
            monod.set_param(2, 0.0);
            monod.set_param(5, cutoff);
            monod.set_param(6, res);
            monod.set_param(7, 1.2);
            monod.set_param(8, 0.0);
            monod.set_param(13, 0.0);
            let (mono, _, _) = render_mono(&mut monod, &[45], 0.55, 0.05);
            let (rms_db, cent, pk_hz, prom_db) = resonant_peak(&mono);
            monod_filter.push(format!(
                "{{\"cutoff_param\":{:.1},\"res_param\":{:.2},\"rms_dbfs\":{:.2},\"centroid_hz\":{:.1},\"peak_hz\":{:.1},\"prominence_db\":{:.2}}}",
                cutoff, res, rms_db, cent, pk_hz, prom_db
            ));
        }
    }

    // 2. SympPoly5ProEngine (Prophet-5/6 Pro)
    let mut poly5 = SympPoly5ProEngine::new(SR);
    let poly5_presets = audit_presets(&mut poly5, &[48, 55, 60], 0.45);

    // Poly-5 Pro aliasing probe (single Saw A, filter wide open, dry)
    let mut poly5_alias = Vec::new();
    for &midi in &[84u8, 96u8] {
        poly5.reset();
        poly5.load_preset(0);
        poly5.set_param(p5::POLYMOD_FILTER_ENV, 0.0);
        poly5.set_param(p5::POLYMOD_OSC_B, 0.0);
        poly5.set_param(p5::OSC_A_FREQ, 50.0);
        poly5.set_param(p5::OSC_A_SAW, 1.0);
        poly5.set_param(p5::OSC_A_PULSE, 0.0);
        poly5.set_param(p5::OSC_A_SYNC, 0.0);
        poly5.set_param(p5::MIX_OSC_A, 100.0);
        poly5.set_param(p5::MIX_OSC_B, 0.0);
        poly5.set_param(p5::MIX_NOISE, 0.0);
        poly5.set_param(p5::FILTER_CUTOFF, 100.0);
        poly5.set_param(p5::FILTER_RES, 0.0);
        poly5.set_param(p5::FILTER_ENV_AMT, 0.0);
        poly5.set_param(p5::AMP_ATTACK, 0.0);
        poly5.set_param(p5::AMP_SUSTAIN, 100.0);
        poly5.set_param(p5::ANALOG, 0.0);
        poly5.set_param(p5::DELAY_ON, 0.0);
        poly5.set_param(p5::MOD_WHEEL, 0.0);
        let (mono, _, _) = render_mono(&mut poly5, &[midi], 0.65, 0.05);
        let f0 = midi_note_to_hz(midi as f32) as f64;
        let (rms_db, pk_db, cent, snr, spur) = measure_aliasing(&mono, f0);
        poly5_alias.push(format!(
            "{{\"midi\":{},\"f0_hz\":{:.2},\"rms_dbfs\":{:.2},\"peak_dbfs\":{:.2},\"centroid_hz\":{:.1},\"aliasing_snr_db\":{:.2},\"max_spur_db\":{:.2}}}",
            midi, f0, rms_db, pk_db, cent, snr, spur
        ));
    }

    // Poly-5 Pro filter sweeps for both FilterVersion=0 (Rev3/4) and FilterVersion=1 (SSM Rev1/2)
    let mut poly5_filter = Vec::new();
    for &fv in &[0.0f32, 1.0f32] {
        for &cutoff in &[15.0f32, 35.0, 55.0, 75.0, 95.0] {
            for &res in &[0.0f32, 55.0, 85.0, 98.0] {
                poly5.reset();
                poly5.load_preset(0);
                poly5.set_param(p5::POLYMOD_FILTER_ENV, 0.0);
                poly5.set_param(p5::POLYMOD_OSC_B, 0.0);
                poly5.set_param(p5::OSC_A_FREQ, 50.0);
                poly5.set_param(p5::OSC_A_SAW, 1.0);
                poly5.set_param(p5::OSC_A_PULSE, 0.0);
                poly5.set_param(p5::OSC_A_SYNC, 0.0);
                poly5.set_param(p5::MIX_OSC_A, 100.0);
                poly5.set_param(p5::MIX_OSC_B, 0.0);
                poly5.set_param(p5::MIX_NOISE, 0.0);
                poly5.set_param(p5::FILTER_VERSION, fv);
                poly5.set_param(p5::FILTER_CUTOFF, cutoff);
                poly5.set_param(p5::FILTER_RES, res);
                poly5.set_param(p5::FILTER_ENV_AMT, 0.0);
                poly5.set_param(p5::FILTER_KEYBOARD, 0.0);
                poly5.set_param(p5::AMP_ATTACK, 0.0);
                poly5.set_param(p5::AMP_SUSTAIN, 100.0);
                poly5.set_param(p5::ANALOG, 0.0);
                poly5.set_param(p5::DELAY_ON, 0.0);
                poly5.set_param(p5::MOD_WHEEL, 0.0);
                let (mono, _, _) = render_mono(&mut poly5, &[45], 0.55, 0.05);
                let (rms_db, cent, pk_hz, prom_db) = resonant_peak(&mono);
                poly5_filter.push(format!(
                    "{{\"filter_version\":{},\"cutoff_param\":{:.1},\"res_param\":{:.1},\"rms_dbfs\":{:.2},\"centroid_hz\":{:.1},\"peak_hz\":{:.1},\"prominence_db\":{:.2}}}",
                    fv as u32, cutoff, res, rms_db, cent, pk_hz, prom_db
                ));
            }
        }
    }

    // 3. Fm6ProEngine (HexaFM 6 / DX7)
    let mut fm6 = SympFm6ProEngine::new(SR);
    let fm6_presets = audit_presets(&mut fm6, &[48, 55, 60], 0.50);

    println!(
        "{{\"monod\":{{\"presets\":{},\"aliasing\":[{}],\"filter_sweep\":[{}]}},\"poly5_pro\":{{\"presets\":{},\"aliasing\":[{}],\"filter_sweep\":[{}]}},\"fm6_pro\":{{\"presets\":{}}}}}",
        monod_presets,
        monod_alias.join(","),
        monod_filter.join(","),
        poly5_presets,
        poly5_alias.join(","),
        poly5_filter.join(","),
        fm6_presets
    );
}

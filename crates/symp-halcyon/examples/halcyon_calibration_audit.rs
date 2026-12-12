//! Acoustic calibration & voicing audit for SYMP Halcyon (JX-8P).
//! Outputs a single JSON document to stdout.
//!
//! Run:
//!   CARGO_TARGET_DIR=/tmp/synth-tuner cargo run -p symp-halcyon --release --example halcyon_calibration_audit

use std::f64::consts::PI;

use symp_halcyon::{pid, SympHalcyonEngine};
use symp_model::{midi_note_to_hz, SympEvent, SympEventKind, SympInstrument};

const SR: f32 = 48_000.0;
const BLOCK: usize = 256;

fn fft_radix2(re: &mut [f64], im: &mut [f64]) {
    let n = re.len();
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

fn render_mono(inst: &mut SympHalcyonEngine, notes: &[u8], hold_secs: f32, rel_secs: f32) -> (Vec<f32>, f64, f64) {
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
        let ev: &[SympEvent] = if b == 0 { &on } else if b == hold_blocks { &off } else { &[] };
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

fn measure_aliasing(samples: &[f32], f0_hz: f64) -> (f64, f64, f64, f64, f64) {
    let n_fft = 16384;
    let skip = (0.15 * SR as f64) as usize;
    let steady = if samples.len() > skip + n_fft { &samples[skip..skip + n_fft] } else { samples };
    let peak = steady.iter().map(|s| s.abs() as f64).fold(0.0f64, f64::max);
    let rms = (steady.iter().map(|s| (*s as f64).powi(2)).sum::<f64>() / steady.len().max(1) as f64).sqrt();
    let mags = mag_spectrum(steady, n_fft);
    let centroid = spectral_centroid_hz(&mags, SR as f64);
    let bin_hz = SR as f64 / n_fft as f64;

    let mut is_harm = vec![false; mags.len()];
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
            if k >= ((50.0 / bin_hz) as usize) { harm_pow += p; }
        } else {
            alias_pow += p;
            if m > max_alias_mag { max_alias_mag = m; }
        }
    }
    let snr_db = if alias_pow > 1e-24 && harm_pow > 1e-24 { 10.0 * (harm_pow / alias_pow).log10() } else { 120.0 };
    let spur_db = if fund_mag > 1e-12 && max_alias_mag > 1e-12 { 20.0 * (max_alias_mag / fund_mag).log10() } else { -120.0 };
    (dbfs(rms), dbfs(peak), centroid, snr_db, spur_db)
}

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

fn set_clean_saw(e: &mut SympHalcyonEngine) {
    e.reset();
    e.load_preset(0);
    e.set_param(pid::DCO1_RANGE as u32, 1.0); // 8'
    e.set_param(pid::DCO1_WAVE as u32, 3.0); // Saw
    e.set_param(pid::DCO1_TUNE as u32, 0.0);
    e.set_param(pid::DCO1_LFO as u32, 0.0);
    e.set_param(pid::DCO1_ENV as u32, 0.0);
    e.set_param(pid::MIX_DCO1 as u32, 127.0);
    e.set_param(pid::MIX_DCO2 as u32, 0.0);
    e.set_param(pid::MIX_ENV as u32, 0.0);
    e.set_param(pid::HPF as u32, 0.0);
    e.set_param(pid::VCF_LFO as u32, 0.0);
    e.set_param(pid::VCF_ENV as u32, 0.0);
    e.set_param(pid::VCF_KEY as u32, 0.0);
    e.set_param(pid::VCA_LEVEL as u32, 127.0);
    e.set_param(pid::VCA_MODE as u32, 0.0); // Gate
    e.set_param(pid::CHORUS as u32, 0.0);
    e.set_param(pid::ENV2_A as u32, 0.0);
    e.set_param(pid::ENV2_S as u32, 127.0);
}

fn main() {
    let mut e = SympHalcyonEngine::new(SR);
    let mut presets = Vec::new();
    for i in 0..e.preset_count() {
        e.reset();
        e.load_preset(i);
        let meta = e.preset_meta(i);
        let (mono, rms, peak) = render_mono(&mut e, &[48, 55, 60], 0.50, 0.15);
        let hold_len = ((0.50 * SR) as usize).min(mono.len());
        let mags = mag_spectrum(&mono[..hold_len], 8192);
        let centroid = spectral_centroid_hz(&mags, SR as f64);
        presets.push(format!(
            "{{\"index\":{},\"name\":\"{}\",\"category\":\"{}\",\"rms_dbfs\":{:.2},\"peak_lin\":{:.4},\"peak_dbfs\":{:.2},\"centroid_hz\":{:.1}}}",
            i, esc(meta.name), esc(meta.category), dbfs(rms), peak, dbfs(peak), centroid
        ));
    }

    let mut alias = Vec::new();
    for &midi in &[84u8, 96u8] {
        set_clean_saw(&mut e);
        e.set_param(pid::VCF_CUTOFF as u32, 127.0);
        e.set_param(pid::VCF_RES as u32, 0.0);
        let (mono, _, _) = render_mono(&mut e, &[midi], 0.65, 0.05);
        let f0 = midi_note_to_hz(midi as f32) as f64;
        let (rms_db, pk_db, cent, snr, spur) = measure_aliasing(&mono, f0);
        alias.push(format!(
            "{{\"midi\":{},\"f0_hz\":{:.2},\"rms_dbfs\":{:.2},\"peak_dbfs\":{:.2},\"centroid_hz\":{:.1},\"aliasing_snr_db\":{:.2},\"max_spur_db\":{:.2}}}",
            midi, f0, rms_db, pk_db, cent, snr, spur
        ));
    }

    let mut filter = Vec::new();
    for &cutoff in &[20.0f32, 45.0, 70.0, 95.0, 120.0] {
        for &res in &[0.0f32, 64.0, 105.0, 125.0] {
            set_clean_saw(&mut e);
            e.set_param(pid::VCF_CUTOFF as u32, cutoff);
            e.set_param(pid::VCF_RES as u32, res);
            let (mono, _, _) = render_mono(&mut e, &[45], 0.55, 0.05);
            let (rms_db, cent, pk_hz, prom_db) = resonant_peak(&mono);
            filter.push(format!(
                "{{\"cutoff_param\":{:.1},\"res_param\":{:.1},\"rms_dbfs\":{:.2},\"centroid_hz\":{:.1},\"peak_hz\":{:.1},\"prominence_db\":{:.2}}}",
                cutoff, res, rms_db, cent, pk_hz, prom_db
            ));
        }
    }

    println!(
        "{{\"halcyon\":{{\"presets\":[{}],\"aliasing\":[{}],\"filter_sweep\":[{}]}}}}",
        presets.join(","),
        alias.join(","),
        filter.join(",")
    );
}

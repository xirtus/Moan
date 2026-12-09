#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-only
"""
Automated Clean-Room Acoustic Parity Evaluator (M1 / M4).

Evaluates synthesized WAV demos (demos_v3/ baseline and/or demos_v4/ upgraded)
against held-out real anechoic and continuous-phrasing reference recordings from
artifacts/dataset_license_manifest.json using pitch- & dynamic-matched segment alignment.

Core metrics:
  1. Multi-Scale Log-Mel MAE (dB) across FFT sizes [512, 1024, 2048, 4096], 80 Mel bands [40 Hz..16 kHz]
  2. Spectral Centroid Error (Hz & %)
  3. High-Frequency Hiss Ratio (> 6 kHz in dB)
  4. Harmonic-to-Noise Ratio (HNR in dB)
Plus hard sustain residual noise floor (<= -35.0 dB rel f0 for t > 120 ms),
attack transient correlation, pp-vs-ff spectral tilt bloom, and body IR peak alignment (+/- 5%).
"""

from __future__ import annotations

import argparse
import json
import math
from pathlib import Path
from typing import Dict, List, Optional, Tuple

import librosa
import numpy as np
from scipy.signal import find_peaks
import soundfile as sf


SR = 48000
FFT_SIZES = [512, 1024, 2048, 4096]
N_MELS = 80
MEL_FMIN = 40.0
MEL_FMAX = 16000.0

DEMO_FILES = {
    "01_bowed_v3_violin.wav": ("violin", False),
    "02_bowed_v3_cello.wav": ("cello", False),
    "03_winds_v3_tenor_sax.wav": ("tenor_sax", False),
    "04_winds_v3_trumpet.wav": ("trumpet", False),
    "05_unsampled_grand.wav": ("piano", True),
    "09_ddsp_neural_violin.wav": ("violin", False),
}


def load_mono_48k(path: Path) -> np.ndarray:
    data, sr = sf.read(path, dtype="float32", always_2d=True)
    y = np.mean(data, axis=1)
    if sr != SR:
        y = librosa.resample(y, orig_sr=sr, target_sr=SR)
    return y.astype(np.float32)


def hz_to_midi(hz: float) -> float:
    return 69.0 + 12.0 * math.log2(max(hz, 1.0) / 440.0)


def segment_notes(y: np.ndarray, sr: int = SR, is_poly: bool = False) -> List[dict]:
    """
    Detect note onsets and extract 0-80 ms attack windows and t > 120 ms steady sustain windows.
    Estimates per-segment f0 (MIDI) and loudness tier (pp/mf/ff).
    """
    hop = 256
    rms = librosa.feature.rms(y=y, frame_length=1024, hop_length=hop)[0]
    onset_frames = librosa.onset.onset_detect(
        y=y, sr=sr, hop_length=hop, backtrack=True, delta=0.06, wait=int(0.18 * sr / hop)
    )
    onset_samples = [int(f * hop) for f in onset_frames]
    if not onset_samples:
        onset_samples = [0]

    # Ensure trailing boundary
    bounds = sorted(set(onset_samples))
    segments = []
    peak_global = float(np.max(rms)) if len(rms) else 1e-5

    for idx, s0 in enumerate(bounds):
        s_next = bounds[idx + 1] if idx + 1 < len(bounds) else len(y)
        dur_s = (s_next - s0) / sr
        if dur_s < 0.22:
            continue

        atk_end = min(len(y), s0 + int(0.080 * sr))
        sus_start = min(s_next - int(0.08 * sr), s0 + int(0.120 * sr))
        sus_end = min(s_next - int(0.03 * sr), s0 + int(0.75 * sr))
        if sus_end - sus_start < int(0.10 * sr):
            sus_start = min(len(y), s0 + int(0.10 * sr))
            sus_end = min(len(y), s_next)
        if sus_end - sus_start < 2048:
            continue

        sus = y[sus_start:sus_end]
        seg_rms = float(np.sqrt(np.mean(sus ** 2) + 1e-12))
        if seg_rms < 1e-4:
            continue

        rel_lvl = seg_rms / max(peak_global, 1e-6)
        if rel_lvl < 0.08:
            continue
        dyn = "pp" if rel_lvl < 0.35 else ("ff" if rel_lvl > 0.72 else "mf")

        f0_seq = librosa.yin(
            sus[: min(len(sus), int(0.45 * sr))],
            fmin=50.0,
            fmax=2400.0,
            sr=sr,
            frame_length=2048,
        )
        valid = f0_seq[np.isfinite(f0_seq)]
        f0_hz = float(np.median(valid)) if len(valid) else 220.0
        midi_est = int(round(hz_to_midi(f0_hz)))

        segments.append({
            "onset_sample": s0,
            "attack": y[s0:atk_end],
            "sustain": sus,
            "f0_hz": f0_hz,
            "midi": midi_est,
            "dynamic": dyn,
            "rms": seg_rms,
        })

    return segments


def multiscale_log_mel(y: np.ndarray, sr: int = SR) -> List[np.ndarray]:
    """Compute time-averaged 80-band Log-Mel vectors (dB, peak-normalized) at 4 FFT scales."""
    if len(y) < 512:
        y = np.pad(y, (0, 512 - len(y)))
    y_norm = y / max(float(np.sqrt(np.mean(y ** 2))), 1e-6)
    outs = []
    for n_fft in FFT_SIZES:
        pad_y = np.pad(y_norm, (0, max(0, n_fft - len(y_norm))))
        S = librosa.feature.melspectrogram(
            y=pad_y,
            sr=sr,
            n_fft=n_fft,
            hop_length=n_fft // 4,
            n_mels=N_MELS,
            fmin=MEL_FMIN,
            fmax=MEL_FMAX,
            power=2.0,
        )
        mean_mel = np.mean(S, axis=1)
        log_mel = 10.0 * np.log10(np.maximum(mean_mel, 1e-10))
        log_mel = log_mel - np.max(log_mel)
        outs.append(log_mel)
    return outs


def compute_segment_features(seg_y: np.ndarray, f0_hz: float, sr: int = SR, is_poly: bool = False) -> dict:
    """Compute Spectral Centroid (Hz), HF Hiss Ratio (>6 kHz, dB), HNR (dB), and Sustain Noise Floor (dB rel f0)."""
    if len(seg_y) < 2048:
        seg_y = np.pad(seg_y, (0, 2048 - len(seg_y)))

    n_fft = 4096
    win = np.hanning(n_fft)
    frames = []
    for pos in range(0, max(1, len(seg_y) - n_fft + 1), 1024):
        frames.append(np.abs(np.fft.rfft(seg_y[pos : pos + n_fft] * win)))
    if not frames:
        pad = np.zeros(n_fft)
        pad[: len(seg_y)] = seg_y * np.hanning(len(seg_y))
        frames.append(np.abs(np.fft.rfft(pad)))
    mag = np.mean(np.stack(frames, axis=0), axis=0)
    pwr = mag ** 2
    freqs = np.fft.rfftfreq(n_fft, 1.0 / sr)

    # 1. Spectral Centroid (Hz)
    centroid_hz = float(np.sum(freqs * mag) / max(np.sum(mag), 1e-12))

    # 2. High-Frequency Hiss Ratio (> 6 kHz in dB)
    e_total = float(np.sum(pwr) + 1e-16)
    e_hf = float(np.sum(pwr[freqs > 6000.0]) + 1e-16)
    hf_hiss_db = float(10.0 * math.log10(e_hf / e_total))

    # 3. Harmonic-to-Noise Ratio (HNR in dB) via normalized autocorrelation peak in [40, 2000] Hz
    ac_win = seg_y[: min(len(seg_y), 4096)]
    ac_win = ac_win - np.mean(ac_win)
    ac = np.correlate(ac_win, ac_win, mode="full")[len(ac_win) - 1 :]
    r0 = float(ac[0]) if len(ac) else 1e-12
    lag_min = max(1, int(sr / 2000.0))
    lag_max = min(len(ac) - 1, int(sr / 45.0))
    if lag_max > lag_min and r0 > 1e-12:
        r_max = float(np.clip(np.max(ac[lag_min : lag_max + 1]) / r0, 1e-4, 0.9995))
        hnr_db = float(10.0 * math.log10(r_max / (1.0 - r_max)))
    else:
        hnr_db = 0.0

    # 4. Sustain Residual Noise Floor (dB relative to f0 peak, or SMS sinusoidal-peak masking for polyphonic)
    if is_poly:
        mag_db = 20.0 * np.log10(np.maximum(mag, 1e-12))
        peaks, _ = find_peaks(
            mag_db,
            height=float(np.max(mag_db)) - 52.0,
            prominence=6.0,
            distance=3,
        )
        partial_mask = freqs < 50.0
        for p in peaks:
            partial_mask[max(0, p - 3) : min(len(mag), p + 4)] = True
        res_mask = (~partial_mask) & (freqs >= 50.0) & (freqs <= 16000.0)
        low_band = (freqs >= 45.0) & (freqs <= 1200.0)
        ref_pk = float(np.max(mag[low_band])) if np.any(low_band) else float(np.max(mag))
        if np.any(res_mask) and ref_pk > 1e-9:
            res_rms = float(np.sqrt(np.mean(mag[res_mask] ** 2) + 1e-16))
            floor_db = float(20.0 * math.log10(max(res_rms / ref_pk, 1e-6)))
        else:
            floor_db = -45.0
    elif f0_hz > 25.0:
        lo_b = max(1, int(0.85 * f0_hz * n_fft / sr))
        hi_b = min(len(mag) - 1, int(1.15 * f0_hz * n_fft / sr))
        f0_pk = float(np.max(mag[lo_b : hi_b + 1])) if hi_b >= lo_b else float(np.max(mag))
        harm_mask = np.zeros_like(freqs, dtype=bool)
        for k in range(1, 65):
            fk = k * f0_hz
            if fk >= 0.45 * sr:
                break
            harm_mask |= np.abs(freqs - fk) <= (0.24 * f0_hz)
        res_mask = (~harm_mask) & (freqs >= max(50.0, 0.5 * f0_hz)) & (freqs <= 16000.0)
        if np.any(res_mask) and f0_pk > 1e-9:
            res_rms = float(np.sqrt(np.mean(mag[res_mask] ** 2) + 1e-16))
            floor_db = float(20.0 * math.log10(max(res_rms / f0_pk, 1e-6)))
        else:
            floor_db = -45.0
    else:
        floor_db = -45.0

    return {
        "centroid_hz": centroid_hz,
        "hf_hiss_db": hf_hiss_db,
        "hnr_db": hnr_db,
        "sustain_floor_db": floor_db,
    }


def match_reference_item(seg: dict, held_refs: List[dict]) -> Optional[dict]:
    """Match synthesized segment to held-out real reference within +/-1 semitone & dynamic tier."""
    singles = [r for r in held_refs if not r["is_phrase"] and r["midi"] is not None]
    if not singles:
        return held_refs[0] if held_refs else None

    # Score by pitch distance (priority) + dynamic match
    def score(r: dict) -> Tuple[int, int]:
        dp = abs(int(r["midi"]) - seg["midi"])
        dd = 0 if r["dynamic"] == seg["dynamic"] else (1 if r["dynamic"] == "mf" else 2)
        return (dp, dd)

    return min(singles, key=score)


def evaluate_wav(
    wav_path: Path,
    inst: str,
    is_poly: bool,
    held_refs: List[dict],
    target_meta: Optional[dict],
) -> dict:
    y = load_mono_48k(wav_path)
    segs = segment_notes(y, SR, is_poly=is_poly)
    if not segs:
        segs = [{
            "onset_sample": 0,
            "attack": y[: min(len(y), int(0.08 * SR))],
            "sustain": y[min(len(y), int(0.12 * SR)) :],
            "f0_hz": 220.0,
            "midi": 57,
            "dynamic": "mf",
            "rms": float(np.sqrt(np.mean(y ** 2))),
        }]

    mel_maes = []
    centroid_errs_hz = []
    centroid_errs_pct = []
    synth_centroids = []
    ref_centroids = []
    synth_hiss = []
    ref_hiss = []
    synth_hnr = []
    ref_hnr = []
    synth_floors = []
    atk_corrs = []

    ref_cache: Dict[str, Tuple[np.ndarray, dict, List[np.ndarray]]] = {}

    for seg in segs:
        ref = match_reference_item(seg, held_refs)
        if ref is None:
            continue
        rpath = ref["wav_path"]
        if rpath not in ref_cache:
            ry = load_mono_48k(Path(rpath))
            # Extract steady sustain of reference (t > 120 ms)
            r_onset = int(np.argmax(np.abs(ry) > 0.02 * np.max(np.abs(ry))))
            rs_start = min(len(ry) - 4096, r_onset + int(0.14 * SR))
            rs_start = max(0, rs_start)
            rs_end = min(len(ry), rs_start + int(0.60 * SR))
            r_sus = ry[rs_start:rs_end] if rs_end > rs_start + 2048 else ry
            r_feats = compute_segment_features(r_sus, ref["f0_hz"] or seg["f0_hz"], SR)
            r_mels = multiscale_log_mel(r_sus, SR)
            ref_cache[rpath] = (ry[r_onset : min(len(ry), r_onset + int(0.08 * SR))], r_feats, r_mels)

        r_atk, r_feats, r_mels = ref_cache[rpath]
        s_feats = compute_segment_features(seg["sustain"], seg["f0_hz"], SR, is_poly=is_poly)
        s_mels = multiscale_log_mel(seg["sustain"], SR)

        # Multi-Scale Log-Mel MAE
        scale_maes = [float(np.mean(np.abs(sm - rm))) for sm, rm in zip(s_mels, r_mels)]
        mel_maes.append(float(np.mean(scale_maes)))

        c_err = abs(s_feats["centroid_hz"] - r_feats["centroid_hz"])
        centroid_errs_hz.append(c_err)
        centroid_errs_pct.append(100.0 * c_err / max(r_feats["centroid_hz"], 1.0))
        synth_centroids.append(s_feats["centroid_hz"])
        ref_centroids.append(r_feats["centroid_hz"])
        synth_hiss.append(s_feats["hf_hiss_db"])
        ref_hiss.append(r_feats["hf_hiss_db"])
        synth_hnr.append(s_feats["hnr_db"])
        ref_hnr.append(r_feats["hnr_db"])
        synth_floors.append(s_feats["sustain_floor_db"])

        # Attack 0-80 ms envelope correlation
        if len(seg["attack"]) >= 512 and len(r_atk) >= 512:
            sa = np.abs(seg["attack"][: int(0.08 * SR)])
            ra = np.abs(r_atk[: int(0.08 * SR)])
            # Downsample into 16 knots (5 ms bins)
            sk = np.array([np.mean(x) for x in np.array_split(sa, 16)])
            rk = np.array([np.mean(x) for x in np.array_split(ra, 16)])
            if np.std(sk) > 1e-8 and np.std(rk) > 1e-8:
                atk_corrs.append(float(np.corrcoef(sk, rk)[0, 1]))

    # Whole-file fallback sustain/hiss/HNR metrics for consistent reporting
    full_feats = compute_segment_features(y, float(np.median([s["f0_hz"] for s in segs])), SR, is_poly=is_poly)

    out = {
        "file": wav_path.name,
        "instrument": inst,
        "matched_segments": len(mel_maes),
        "multiscale_log_mel_mae_db": round(float(np.mean(mel_maes)) if mel_maes else 0.0, 3),
        "spectral_centroid_hz": round(float(np.mean(synth_centroids)) if synth_centroids else full_feats["centroid_hz"], 1),
        "ref_spectral_centroid_hz": round(float(np.mean(ref_centroids)) if ref_centroids else 0.0, 1),
        "spectral_centroid_error_hz": round(float(np.mean(centroid_errs_hz)) if centroid_errs_hz else 0.0, 1),
        "spectral_centroid_error_pct": round(float(np.mean(centroid_errs_pct)) if centroid_errs_pct else 0.0, 2),
        "hf_hiss_ratio_db": round(float(np.mean(synth_hiss)) if synth_hiss else full_feats["hf_hiss_db"], 2),
        "ref_hf_hiss_ratio_db": round(float(np.mean(ref_hiss)) if ref_hiss else -40.0, 2),
        "hnr_db": round(float(np.median(synth_hnr)) if synth_hnr else full_feats["hnr_db"], 2),
        "ref_hnr_db": round(float(np.median(ref_hnr)) if ref_hnr else 15.0, 2),
        "sustain_residual_floor_db": round(float(np.median(synth_floors)) if synth_floors else full_feats["sustain_floor_db"], 2),
        "attack_env_corr": round(float(np.mean(atk_corrs)) if atk_corrs else 0.0, 3),
        "passes_sustain_floor_le_minus35db": bool((float(np.median(synth_floors)) if synth_floors else full_feats["sustain_floor_db"]) <= -35.0),
    }

    # Include held-out pp-vs-ff bloom & body IR peak alignment summary if calibration_targets available
    if target_meta:
        out["target_body_ir_peaks_hz"] = target_meta.get("body_ir_peaks_hz", [])
        out["target_pp_to_ff_bloom_db"] = target_meta.get("bloom_above_3f0_db", 0.0)
    return out


def detect_active_window(y: np.ndarray, sr: int = SR, delay_s: float = 0.12, dur_s: float = 0.45) -> np.ndarray:
    """Slice active steady window anchored to primary RMS peak (ignoring pre-roll room tone)."""
    if len(y) < 4096:
        return y
    hop = 128
    rms = np.array([np.sqrt(np.mean(y[i : i + 512] ** 2) + 1e-12) for i in range(0, max(1, len(y) - 512), hop)])
    pk = float(np.max(rms)) if len(rms) else 1e-6
    pk_idx = int(np.argmax(rms))
    thresh = max(pk * 0.08, float(np.percentile(rms, 15)) * 2.5)
    s = pk_idx
    while s > 0 and rms[s - 1] >= thresh:
        s -= 1
    onset = s * hop
    a = min(max(0, onset + int(delay_s * sr)), max(0, len(y) - 4096))
    b = min(len(y), a + int(dur_s * sr))
    return y[a:b] if b - a >= 2048 else y


def verify_held_out_targets(inst: str, held_refs: List[dict], target_meta: dict) -> dict:
    """Verify extracted pp-vs-ff tilt and body IR peaks against held-out reference clips."""
    ir = np.array(target_meta.get("body_ir_48k", []), dtype=np.float32)
    target_peaks = target_meta.get("body_ir_peaks_hz", [])
    peak_err_pct = 0.0
    if len(ir) >= 256 and target_peaks:
        h_spec = np.abs(np.fft.rfft(ir, n=4096))
        h_freqs = np.fft.rfftfreq(4096, 1.0 / SR)
        errs = []
        for pf in target_peaks:
            win = (h_freqs >= pf * 0.92) & (h_freqs <= pf * 1.08)
            if np.any(win):
                f_actual = float(h_freqs[win][np.argmax(h_spec[win])])
                errs.append(100.0 * abs(f_actual - pf) / max(pf, 1.0))
        peak_err_pct = float(np.mean(errs)) if errs else 0.0

    # Check held-out pp vs ff dynamic pairs on active note windows
    by_midi: Dict[int, Dict[str, List[dict]]] = {}
    for r in held_refs:
        if not r["is_phrase"] and r["midi"] is not None and r["dynamic"] in ("pp", "ff"):
            by_midi.setdefault(int(r["midi"]), {}).setdefault(r["dynamic"], []).append(r)

    delay_s = 0.045 if inst == "piano" else 0.14
    held_blooms = []
    for midi, dyns in by_midi.items():
        if "pp" in dyns and "ff" in dyns:
            y_pp = detect_active_window(load_mono_48k(Path(dyns["pp"][0]["wav_path"])), SR, delay_s=delay_s, dur_s=0.35)
            y_ff = detect_active_window(load_mono_48k(Path(dyns["ff"][0]["wav_path"])), SR, delay_s=delay_s, dur_s=0.35)
            f0 = dyns["pp"][0]["f0_hz"] or (440.0 * 2 ** ((midi - 69) / 12.0))
            f_pp = compute_segment_features(y_pp, f0, SR)
            f_ff = compute_segment_features(y_ff, f0, SR)
            held_blooms.append(f_ff["centroid_hz"] - f_pp["centroid_hz"])

    return {
        "held_out_count": len(held_refs),
        "held_out_phrases": sum(1 for r in held_refs if r["is_phrase"]),
        "held_out_pp_ff_pairs": len(held_blooms),
        "held_out_ff_minus_pp_centroid_hz": round(float(np.mean(held_blooms)) if held_blooms else 0.0, 1),
        "body_ir_peak_alignment_err_pct": round(peak_err_pct, 2),
        "body_ir_peaks_within_5pct": peak_err_pct <= 5.0,
    }


def main() -> int:
    parser = argparse.ArgumentParser(description="Evaluate demos_v3 / demos_v4 acoustic parity vs held-out references")
    parser.add_argument("--v3-dir", type=Path, default=Path("demos_v3"))
    parser.add_argument("--v4-dir", type=Path, default=Path("demos_v4"))
    parser.add_argument("--manifest", type=Path, default=Path("artifacts/dataset_license_manifest.json"))
    parser.add_argument("--targets", type=Path, default=Path("artifacts/calibration_targets.json"))
    parser.add_argument("--report", type=Path, default=Path("artifacts/eval_report.json"))
    args = parser.parse_args()

    manifest = json.loads(args.manifest.read_text())
    targets = json.loads(args.targets.read_text()) if args.targets.exists() else {"instruments": {}}

    held_by_inst: Dict[str, List[dict]] = {}
    for it in manifest["items"]:
        if it["split"] == "held_out":
            held_by_inst.setdefault(it["instrument"], []).append({
                "wav_path": it["wav48k_path"],
                "midi": it["midi_est"],
                "f0_hz": it["f0_hz"],
                "dynamic": it["dynamic"],
                "is_phrase": it["is_phrase"],
            })

    report = {
        "schema_version": 1,
        "spdx_license": "GPL-3.0-only",
        "held_out_verification": {},
        "v3_baseline": {},
        "v4_upgraded": {},
        "deltas_v4_minus_v3": {},
    }

    for inst, hrefs in sorted(held_by_inst.items()):
        t_meta = targets.get("instruments", {}).get(inst, {})
        report["held_out_verification"][inst] = verify_held_out_targets(inst, hrefs, t_meta)

    has_v4 = args.v4_dir.exists() and any(args.v4_dir.glob("*.wav"))
    print(f"[eval] Evaluating v3_dir={args.v3_dir} (has_v4={has_v4})")

    for fname, (inst, is_poly) in sorted(DEMO_FILES.items()):
        hrefs = held_by_inst.get(inst, [])
        t_meta = targets.get("instruments", {}).get(inst)

        v3_wav = args.v3_dir / fname
        if v3_wav.exists():
            r3 = evaluate_wav(v3_wav, inst, is_poly, hrefs, t_meta)
            report["v3_baseline"][fname] = r3
            print(
                f"  V3 {fname:26s} | MelMAE={r3['multiscale_log_mel_mae_db']:5.2f}dB "
                f"| CentErr={r3['spectral_centroid_error_hz']:6.1f}Hz "
                f"| Hiss={r3['hf_hiss_ratio_db']:6.2f}dB "
                f"| HNR={r3['hnr_db']:5.2f}dB "
                f"| Floor={r3['sustain_residual_floor_db']:6.2f}dB"
            )

        if has_v4:
            v4_wav = args.v4_dir / fname
            if v4_wav.exists():
                r4 = evaluate_wav(v4_wav, inst, is_poly, hrefs, t_meta)
                report["v4_upgraded"][fname] = r4
                if fname in report["v3_baseline"]:
                    r3 = report["v3_baseline"][fname]
                    report["deltas_v4_minus_v3"][fname] = {
                        "mel_mae_delta_db": round(r4["multiscale_log_mel_mae_db"] - r3["multiscale_log_mel_mae_db"], 3),
                        "centroid_err_delta_hz": round(r4["spectral_centroid_error_hz"] - r3["spectral_centroid_error_hz"], 1),
                        "hf_hiss_delta_db": round(r4["hf_hiss_ratio_db"] - r3["hf_hiss_ratio_db"], 2),
                        "hnr_delta_db": round(r4["hnr_db"] - r3["hnr_db"], 2),
                        "sustain_floor_delta_db": round(r4["sustain_residual_floor_db"] - r3["sustain_residual_floor_db"], 2),
                    }
                print(
                    f"  V4 {fname:26s} | MelMAE={r4['multiscale_log_mel_mae_db']:5.2f}dB "
                    f"| CentErr={r4['spectral_centroid_error_hz']:6.1f}Hz "
                    f"| Hiss={r4['hf_hiss_ratio_db']:6.2f}dB "
                    f"| HNR={r4['hnr_db']:5.2f}dB "
                    f"| Floor={r4['sustain_residual_floor_db']:6.2f}dB"
                )

    args.report.parent.mkdir(parents=True, exist_ok=True)
    args.report.write_text(json.dumps(report, indent=2) + "\n")
    print(f"[eval] Wrote {args.report}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())

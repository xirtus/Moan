#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-only
"""
Offline Clean-Room Acoustic Target Extractor & Differentiable DDSP Trainer (M1).

Extracts from verified clean-room anechoic and continuous-phrasing datasets:
  1. Attack Transients (first 20-80 ms): 16-knot attack_pitch_cents (decaying to 0.0),
     attack_noise_burst, and attack_subharmonic (decaying to 0.0).
  2. Dynamic Spectral Tilt (pp vs ff at matched pitch): 16-band tilt_pp_to_ff (dB) and
     trained PyTorch 4->12->16 DDSP MLP decoder matching crates/symp-dsp/src/ddsp_neural.rs.
  3. Deconvolved Minimum-Phase Body/Bell/Soundboard Impulse Responses (512 taps @ 48 kHz,
     DC-blocked, ||h||_2 = 1.0) plus residual_lowpass_hz and 8 residual_bands.

Emits:
  - artifacts/weights/<inst>_v1.sympddsp  (1084-byte SDDS v1 blob)
  - artifacts/weights/<inst>_v2.sympddsp  (SDD2 v2 bundle)
  - artifacts/generated_ddsp_tables.rs    (intermediate static Rust const snapshot for M2)
  - artifacts/calibration_targets.json    (train/held-out refs & acoustic targets for M3)
"""

from __future__ import annotations

import argparse
import json
import math
import struct
from pathlib import Path
from typing import Dict, List, Optional, Tuple

import librosa
import numpy as np
import soundfile as sf
import torch
import torch.nn as nn
import torch.nn.functional as F
from scipy.signal import hilbert, find_peaks, savgol_filter


SR = 48000
HARMONICS = 64
IR_TAPS = 512
ATTACK_KNOTS = 16
TILT_BANDS = 16
RESIDUAL_BANDS = 8
HARMONIC_BAND_ANCHORS = [1.0, 2.0, 4.0, 7.5, 13.0, 22.0, 38.0, 64.0]

FLAGSHIP_INSTRUMENTS = ["violin", "cello", "tenor_sax", "trumpet", "piano"]

# Physical cutoff & expected resonance priors (for clean sub-bass DC/rumble rejection only)
INST_HP_HZ = {
    "violin": 165.0,
    "cello": 58.0,
    "tenor_sax": 88.0,
    "trumpet": 135.0,
    "piano": 28.0,
}

# Default macro parameters matching DDSP_PARAM_SPECS for MLP simulation
INST_MACROS = {
    "violin": {"rolloff": 0.36, "odd_even": 0.52, "formant": 0.05},
    "cello": {"rolloff": 0.48, "odd_even": 0.48, "formant": -0.18},
    "tenor_sax": {"rolloff": 0.42, "odd_even": 0.56, "formant": -0.06},
    "trumpet": {"rolloff": 0.30, "odd_even": 0.48, "formant": 0.14},
    "piano": {"rolloff": 0.44, "odd_even": 0.50, "formant": 0.00},
}


def detect_onset_sample(y: np.ndarray, sr: int = SR) -> int:
    """Detect note onset leading into the primary RMS peak (ignoring pre-roll room clicks)."""
    if len(y) < 1024:
        return 0
    hop = 128
    win = 512
    rms = np.array([
        np.sqrt(np.mean(y[i : i + win] ** 2) + 1e-12)
        for i in range(0, max(1, len(y) - win), hop)
    ])
    peak = float(np.max(rms)) if len(rms) else 1e-6
    if peak < 1e-5:
        return 0
    pk_idx = int(np.argmax(rms))
    # Walk backward from primary peak until envelope drops below -26 dB (0.05 * peak)
    # allowing up to 40 ms dip, or find the first crossing >= 0.15 * peak within 1.5s before peak
    floor_thresh = max(peak * 0.05, float(np.percentile(rms, 15)) * 2.5)
    start_f = pk_idx
    while start_f > 0 and rms[start_f - 1] >= floor_thresh:
        start_f -= 1
    # Check if there's an earlier sharp attack ramp within 250 ms before start_f
    lookback = max(0, start_f - int(0.08 * sr / hop))
    while start_f > lookback and rms[start_f - 1] >= peak * 0.025:
        start_f -= 1
    return max(0, start_f * hop)


def extract_steady_harmonics(
    y: np.ndarray, f0: float, sr: int = SR, n_harm: int = HARMONICS, is_percussive: bool = False
) -> Tuple[np.ndarray, float, np.ndarray]:
    """
    Phase-locked / narrowband harmonic amplitude extraction in steady state.
    Returns (amps[n_harm], residual_floor_db_rel_f0, residual_spectrum_mag).
    """
    if f0 <= 20.0 or len(y) < int(0.30 * sr):
        return np.zeros(n_harm), -40.0, np.zeros(513)

    onset = detect_onset_sample(y, sr)
    delay_s = 0.045 if is_percussive else 0.14
    dur_s = 0.32 if is_percussive else 0.55
    s_start = min(len(y) - int(0.20 * sr), onset + int(delay_s * sr))
    s_start = max(0, s_start)
    s_end = min(len(y), s_start + int(dur_s * sr))
    seg = y[s_start:s_end]
    if len(seg) < 4096:
        seg = y[max(0, len(y) - 4096) :]

    # Normalize local segment to unit peak for pitch-locked DFT
    n_fft = 8192
    hop = 1024
    win = np.hanning(n_fft)
    win_sum = np.sum(win) / 2.0

    # Refine f0 via parabolic peak interpolation around expected f0
    if len(seg) >= n_fft:
        spec0 = np.abs(np.fft.rfft(seg[:n_fft] * win))
    else:
        pad = np.zeros(n_fft)
        pad[: len(seg)] = seg * np.hanning(len(seg))
        spec0 = np.abs(np.fft.rfft(pad))

    freqs = np.fft.rfftfreq(n_fft, 1.0 / sr)
    lo_bin = max(1, int(0.88 * f0 * n_fft / sr))
    hi_bin = min(len(spec0) - 2, int(1.13 * f0 * n_fft / sr))
    if hi_bin > lo_bin:
        pk_bin = lo_bin + int(np.argmax(spec0[lo_bin : hi_bin + 1]))
        if 1 <= pk_bin < len(spec0) - 1:
            a, b, c = spec0[pk_bin - 1], spec0[pk_bin], spec0[pk_bin + 1]
            denom = a - 2 * b + c
            delta = 0.5 * (a - c) / denom if abs(denom) > 1e-12 else 0.0
            f0_ref = (pk_bin + np.clip(delta, -0.5, 0.5)) * sr / n_fft
        else:
            f0_ref = f0
    else:
        f0_ref = f0

    # Average power spectrum across steady frames
    frames = []
    for pos in range(0, max(1, len(seg) - n_fft + 1), hop):
        frames.append(np.abs(np.fft.rfft(seg[pos : pos + n_fft] * win)) / win_sum)
    if not frames:
        pad = np.zeros(n_fft)
        pad[: len(seg)] = seg
        frames.append(np.abs(np.fft.rfft(pad * win)) / win_sum)
    mag = np.median(np.stack(frames, axis=0), axis=0)

    amps = np.zeros(n_harm, dtype=np.float64)
    harmonic_mask = np.zeros_like(mag, dtype=bool)
    bw_bins = max(2, int(math.ceil(0.18 * f0_ref * n_fft / sr)))

    for k in range(1, n_harm + 1):
        fk = k * f0_ref
        if is_percussive:
            fk = fk * math.sqrt(1.0 + 0.00018 * k * k)
        if fk >= 0.45 * sr:
            break
        center = int(round(fk * n_fft / sr))
        local_bw = bw_bins if not is_percussive else max(bw_bins, int(math.ceil(0.32 * f0_ref * n_fft / sr)))
        b0 = max(1, center - local_bw)
        b1 = min(len(mag), center + local_bw + 1)
        amps[k - 1] = float(np.max(mag[b0:b1]))
        # Mark +/- 25% of f0 spacing around harmonic bin as harmonic energy
        comb_w = max(2, int(round(0.24 * f0_ref * n_fft / sr)))
        harmonic_mask[max(0, center - comb_w) : min(len(mag), center + comb_w + 1)] = True

    # Inter-harmonic residual RMS vs fundamental peak
    valid_res = (~harmonic_mask) & (freqs >= max(40.0, 0.5 * f0_ref)) & (freqs <= 16000.0)
    if np.any(valid_res) and amps[0] > 1e-8:
        res_rms = float(np.sqrt(np.mean(mag[valid_res] ** 2) + 1e-16))
        # Scale by spectral bin bandwidth ratio relative to sinusoid peak
        floor_db = float(20.0 * np.log10(max(res_rms / amps[0], 1e-6)))
        # Clamp unrealistic raw noise measurements caused by mic preamp noise vs clean notes
        floor_db = float(np.clip(floor_db, -65.0, -25.0))
    else:
        floor_db = -42.0

    # Downsampled 513-bin residual envelope
    res_mag = np.where(~harmonic_mask, mag, 0.0)
    res_env = np.interp(np.linspace(0, sr / 2, 513), freqs, res_mag)
    return amps, floor_db, res_env


def extract_attack_profile(records: List[dict]) -> Dict[str, List[float]]:
    """
    Extract 16-knot [0..80 ms] attack transients:
      - attack_pitch_cents (decays strictly to 0.0 at knot 15)
      - attack_noise_burst (normalized transient residual envelope)
      - attack_subharmonic (E(f0/2)/E(f0), decays strictly to 0.0 at knot 15)
    """
    pitch_curves = []
    burst_curves = []
    sub_curves = []

    for rec in records:
        if rec["is_phrase"] or rec["f0_hz"] < 55.0:
            continue
        y, sr = sf.read(rec["wav48k_path"], dtype="float32")
        onset = detect_onset_sample(y, sr)
        win_80 = int(0.080 * sr)
        steady_start = min(len(y) - int(0.15 * sr), onset + int(0.14 * sr))
        if onset + win_80 >= len(y) or steady_start <= onset + win_80:
            continue

        f0_nom = float(rec["f0_hz"])
        # Track 16 knots at 5 ms spacing using adaptive window (>= 2.5 periods for YIN)
        win_len = min(4096, max(int(0.020 * sr), int(math.ceil(2.5 * sr / max(f0_nom * 0.82, 30.0)))))
        n_fft = 4096

        p_cents = np.zeros(ATTACK_KNOTS, dtype=np.float64)
        burst = np.zeros(ATTACK_KNOTS, dtype=np.float64)
        subh = np.zeros(ATTACK_KNOTS, dtype=np.float64)

        # Steady harmonic RMS for normalization
        st_seg = y[steady_start : min(len(y), steady_start + int(0.14 * sr))]
        st_rms = float(np.sqrt(np.mean(st_seg ** 2) + 1e-12))

        # Steady f0 reference
        fmin_st = max(2.2 * sr / max(len(st_seg), 512), f0_nom * 0.82)
        f0_st = librosa.yin(
            st_seg,
            fmin=fmin_st,
            fmax=min(4000.0, max(fmin_st * 1.4, f0_nom * 1.25)),
            sr=sr,
            frame_length=min(len(st_seg), 4096),
        )
        f0_ref = float(np.median(f0_st[np.isfinite(f0_st)])) if len(f0_st) else f0_nom

        for k in range(ATTACK_KNOTS):
            t_center = onset + int((k * 0.005 + 0.004) * sr)
            a = max(0, t_center - win_len // 2)
            b = min(len(y), a + win_len)
            if b - a < 512:
                continue
            seg = y[a:b]
            pad = np.zeros(n_fft)
            pad[: len(seg)] = seg * np.hanning(len(seg))
            spec = np.abs(np.fft.rfft(pad))
            freqs = np.fft.rfftfreq(n_fft, 1.0 / sr)

            # 1) Pitch deviation via YIN (require clear harmonic fundamental energy vs broadband thump)
            fmin_loc = max(2.2 * sr / len(seg), f0_ref * 0.88)
            fmax_loc = min(4000.0, f0_ref * 1.14)
            b_f0_loc = (freqs >= 0.85 * f0_ref) & (freqs <= 1.15 * f0_ref)
            b_tot_loc = (freqs >= 40.0) & (freqs <= 6000.0)
            f0_ratio = float(np.max(spec[b_f0_loc]) / max(np.mean(spec[b_tot_loc]), 1e-9)) if np.any(b_f0_loc) else 0.0
            if len(seg) >= 512 and fmax_loc > fmin_loc * 1.05 and f0_ratio > 2.0:
                f_local = librosa.yin(
                    seg,
                    fmin=fmin_loc,
                    fmax=fmax_loc,
                    sr=sr,
                    frame_length=len(seg),
                )
                f_est = float(np.median(f_local[np.isfinite(f_local)])) if len(f_local) else f0_ref
                cents = 1200.0 * math.log2(max(f_est, 1.0) / max(f0_ref, 1.0))
                p_cents[k] = float(np.clip(cents, -45.0, 45.0))

            # 2) Subharmonic E(f0/2) / E(f0)
            b_f0 = (freqs >= 0.85 * f0_ref) & (freqs <= 1.15 * f0_ref)
            b_sub = (freqs >= 0.42 * f0_ref) & (freqs <= 0.58 * f0_ref)
            e_f0 = float(np.max(spec[b_f0])) if np.any(b_f0) else 1e-8
            e_sub = float(np.max(spec[b_sub])) if np.any(b_sub) else 0.0
            subh[k] = float(np.clip(e_sub / max(e_f0, 1e-6), 0.0, 0.8))

            # 3) Attack noise burst (energy above 2.5*f0 minus harmonic comb peaks)
            harm_mask = np.zeros_like(spec, dtype=bool)
            for h_idx in range(1, 32):
                fh = h_idx * f0_ref
                if fh > 0.45 * sr:
                    break
                harm_mask |= np.abs(freqs - fh) < (0.28 * f0_ref)
            res_mask = (~harm_mask) & (freqs >= 250.0) & (freqs <= 12000.0)
            res_e = float(np.sqrt(np.mean(spec[res_mask] ** 2) + 1e-14)) if np.any(res_mask) else 0.0
            burst[k] = res_e / max(st_rms, 1e-6)

        # Normalize burst curve relative to its own late tail so startup burst stands out cleanly
        if np.max(burst) > 1e-6:
            burst = burst / max(float(np.percentile(burst, 90)), 1e-6)
        pitch_curves.append(p_cents)
        burst_curves.append(burst)
        sub_curves.append(subh)

    if not pitch_curves:
        return {
            "attack_pitch_cents": [0.0] * ATTACK_KNOTS,
            "attack_noise_burst": [1.0 if i < 4 else 0.1 for i in range(ATTACK_KNOTS)],
            "attack_subharmonic": [0.0] * ATTACK_KNOTS,
        }

    med_pitch = np.median(np.stack(pitch_curves, axis=0), axis=0)
    med_burst = np.median(np.stack(burst_curves, axis=0), axis=0)
    med_sub = np.median(np.stack(sub_curves, axis=0), axis=0)

    # Smooth taper to strictly 0.0 by knot 15 (80 ms) for pitch glide and subharmonic
    taper = np.linspace(1.0, 0.0, ATTACK_KNOTS)
    taper[-1] = 0.0
    med_pitch = np.clip(med_pitch * taper, -95.0, 95.0)
    med_pitch[-1] = 0.0

    # Subtract late-attack subharmonic baseline so steady-state subharmonic decays strictly to 0.0
    sub_floor = float(np.min(med_sub[10:]))
    med_sub = np.clip((med_sub - sub_floor) * taper, 0.0, 1.0)
    med_sub[-1] = 0.0

    # Normalize burst peak into [0.0, 2.5] decaying toward sustain
    if np.max(med_burst) > 1e-6:
        med_burst = np.clip(med_burst / np.max(med_burst) * 1.45, 0.0, 3.5)
    # Emphasize true attack burst decay
    med_burst = np.clip(med_burst * np.linspace(1.0, 0.15, ATTACK_KNOTS), 0.0, 4.0)

    return {
        "attack_pitch_cents": [round(float(x), 4) for x in med_pitch],
        "attack_noise_burst": [round(float(x), 4) for x in med_burst],
        "attack_subharmonic": [round(float(x), 4) for x in med_sub],
    }


def extract_dynamic_tilt(inst: str, records: List[dict]) -> Dict[str, object]:
    """
    Pair same-pitch pp and ff notes and compute 16-band tilt_pp_to_ff (dB)
    capturing nonlinear harmonic bloom across dynamics.
    """
    is_perc = inst == "piano"
    by_midi: Dict[int, Dict[str, List[dict]]] = {}
    for r in records:
        if r["is_phrase"] or r["midi_est"] is None or r["dynamic"] not in ("pp", "ff"):
            continue
        by_midi.setdefault(int(r["midi_est"]), {}).setdefault(r["dynamic"], []).append(r)

    # 16 strictly-increasing log-spaced harmonic index bands over 1..64
    band_ranges = [
        (0, 1), (1, 2), (2, 3), (3, 4),
        (4, 5), (5, 7), (7, 9), (9, 12),
        (12, 15), (15, 19), (19, 24), (24, 30),
        (30, 38), (38, 46), (46, 55), (55, 64),
    ]

    band_deltas = []
    paired_notes = 0

    for midi, dyns in sorted(by_midi.items()):
        if "pp" not in dyns or "ff" not in dyns:
            continue
        pp_amps_list = []
        ff_amps_list = []
        f0_ref = float(dyns["pp"][0]["f0_hz"] or 220.0)
        for r in dyns["pp"][:2]:
            y, sr = sf.read(r["wav48k_path"], dtype="float32")
            amps, _, _ = extract_steady_harmonics(y, r["f0_hz"], sr, is_percussive=is_perc)
            if amps[0] > 1e-6:
                pp_amps_list.append(amps / amps[0])
        for r in dyns["ff"][:2]:
            y, sr = sf.read(r["wav48k_path"], dtype="float32")
            amps, _, _ = extract_steady_harmonics(y, r["f0_hz"], sr, is_percussive=is_perc)
            if amps[0] > 1e-6:
                ff_amps_list.append(amps / amps[0])

        if not pp_amps_list or not ff_amps_list:
            continue
        paired_notes += 1
        pp_rel = np.mean(pp_amps_list, axis=0)
        ff_rel = np.mean(ff_amps_list, axis=0)

        delta_16 = np.full(TILT_BANDS, np.nan, dtype=np.float64)
        for b, (k0, k1) in enumerate(band_ranges):
            if (k0 + 1) * f0_ref >= 0.42 * SR:
                continue
            e_pp = float(np.sqrt(np.mean(pp_rel[k0:k1] ** 2) + 1e-10))
            e_ff = float(np.sqrt(np.mean(ff_rel[k0:k1] ** 2) + 1e-10))
            if e_ff > 3e-5 or e_pp > 3e-5:
                delta_16[b] = float(np.clip(20.0 * math.log10(max(e_ff, 1e-5) / max(e_pp, 1e-5)), -18.0, 22.0))
        band_deltas.append(delta_16)

    if band_deltas:
        stacked = np.stack(band_deltas, axis=0)
        tilt = np.zeros(TILT_BANDS, dtype=np.float64)
        for b in range(TILT_BANDS):
            col = stacked[:, b]
            valid = col[np.isfinite(col)]
            tilt[b] = float(np.median(valid)) if len(valid) else (tilt[b - 1] if b > 0 else 0.0)
        tilt[0] = 0.0
        tilt = np.clip(savgol_filter(tilt, window_length=5, polyorder=2), -18.0, 22.0)
        tilt[0] = 0.0
    else:
        tilt = np.linspace(0.0, 9.0, TILT_BANDS)

    return {
        "tilt_pp_to_ff": [round(float(x), 4) for x in tilt],
        "paired_pitch_count": paired_notes,
        "bloom_above_3f0_db": round(float(np.mean(tilt[3:])), 3),
    }


def deconvolve_body_ir(
    inst: str, records: List[dict], ir_taps: int = IR_TAPS
) -> Tuple[np.ndarray, List[float], float, List[float]]:
    """
    Deconvolve pitch-invariant body/bell/soundboard spectral envelope across notes spanning
    the instrument's pitch range, reconstruct minimum-phase IR via real cepstrum,
    DC-block, window to `ir_taps` @ 48 kHz, and normalize ||h||_2 = 1.0.
    Returns (ir[ir_taps], peak_freqs_hz, residual_lowpass_hz, residual_bands[8]).
    """
    n_grid = 2049  # 0 .. 24 kHz
    freq_grid = np.linspace(0.0, SR * 0.5, n_grid)
    log_env_accum = np.zeros(n_grid, dtype=np.float64)
    weight_accum = np.zeros(n_grid, dtype=np.float64)
    floor_dbs = []
    res_envelopes = []

    singles = [r for r in records if not r["is_phrase"] and r["f0_hz"] > 25.0]
    # Sample up to 36 notes evenly across pitch & dynamics
    step = max(1, len(singles) // 36)
    for rec in singles[::step][:36]:
        y, sr = sf.read(rec["wav48k_path"], dtype="float32")
        f0 = float(rec["f0_hz"])
        amps, floor_db, res_env = extract_steady_harmonics(y, f0, sr, is_percussive=(inst == "piano"))
        if rec.get("rms_db", -20.0) > -42.0:
            floor_dbs.append(floor_db)
            res_envelopes.append(res_env)

        valid_k = np.where((amps > 1e-6) & ((np.arange(1, HARMONICS + 1) * f0) < 16000.0))[0]
        if len(valid_k) < 4:
            continue
        k_vals = (valid_k + 1).astype(np.float64)
        f_vals = k_vals * f0
        a_db = 20.0 * np.log10(amps[valid_k] / max(amps[0], 1e-8))

        # Fit smooth power-law source excitation slope a_db ~ c0 - 20*alpha*log10(k)
        X = np.vstack([np.ones_like(k_vals), np.log10(k_vals)]).T
        beta, _, _, _ = np.linalg.lstsq(X, a_db, rcond=None)
        source_db = beta[0] + beta[1] * np.log10(k_vals)
        residual_body_db = a_db - source_db

        # Interpolate residual body resonance curve onto dense linear freq_grid within this note's harmonic span
        mask = (freq_grid >= f_vals[0]) & (freq_grid <= min(16000.0, f_vals[-1]))
        if np.any(mask):
            interp_db = np.interp(freq_grid[mask], f_vals, residual_body_db)
            log_env_accum[mask] += interp_db
            weight_accum[mask] += 1.0

    covered = weight_accum > 0
    body_db = np.zeros(n_grid, dtype=np.float64)
    if np.any(covered):
        body_db[covered] = log_env_accum[covered] / weight_accum[covered]
        # Extrapolate edges cleanly
        idx_c = np.where(covered)[0]
        body_db[: idx_c[0]] = body_db[idx_c[0]] - np.linspace(8.0, 0.0, idx_c[0])
        if idx_c[-1] < n_grid - 1:
            tail_n = n_grid - 1 - idx_c[-1]
            body_db[idx_c[-1] + 1 :] = body_db[idx_c[-1]] - np.linspace(0.0, 14.0, tail_n)

    # Physical sub-bass HP rolloff & ultrasonic anti-hiss rolloff (>12 kHz)
    hp_hz = INST_HP_HZ.get(inst, 100.0)
    hp_mag = (freq_grid ** 2) / (freq_grid ** 2 + hp_hz ** 2 + 1e-6)
    lp_mag = 1.0 / (1.0 + (freq_grid / 12500.0) ** 4)
    body_db = savgol_filter(body_db, window_length=15, polyorder=2)
    body_db = np.clip(body_db, -18.0, 18.0)

    mag_spec = (10.0 ** (body_db / 20.0)) * hp_mag * lp_mag
    mag_spec[0] = 1e-4  # strict DC block
    mag_spec = np.maximum(mag_spec, 1e-4)

    # Minimum-phase reconstruction via real cepstrum (Hilbert transform of log magnitude)
    n_fft = (n_grid - 1) * 2
    full_log = np.concatenate([np.log(mag_spec), np.log(mag_spec[-2:0:-1])])
    min_phase = -np.imag(hilbert(full_log))
    spec_complex = np.concatenate([mag_spec, mag_spec[-2:0:-1]]) * np.exp(1j * min_phase)
    h_full = np.real(np.fft.ifft(spec_complex))

    # Window first `ir_taps` samples with raised-cosine tail fade (last 32 samples) to prevent truncation click
    h = h_full[:ir_taps].copy()
    fade = 32
    h[-fade:] *= 0.5 * (1.0 + np.cos(np.pi * np.arange(fade) / fade))
    # Remove any residual DC offset and unit-RMS normalize (||h||_2 = 1.0)
    h = h - np.mean(h)
    norm = float(np.sqrt(np.sum(h ** 2)))
    if norm > 1e-8:
        h = h / norm
    else:
        h[0] = 1.0

    # Find top resonant body/bell/soundboard peaks in [hp_hz, 7500 Hz]
    h_spec = np.abs(np.fft.rfft(h, n=4096))
    h_freqs = np.fft.rfftfreq(4096, 1.0 / SR)
    band = (h_freqs >= hp_hz * 0.9) & (h_freqs <= 7500.0)
    peaks, _ = find_peaks(h_spec[band], distance=6, prominence=0.018 * np.max(h_spec[band]))
    band_freqs = h_freqs[band]
    band_mags = h_spec[band]
    peak_list = sorted(
        [(float(band_mags[p]), float(band_freqs[p])) for p in peaks],
        key=lambda x: x[0],
        reverse=True,
    )
    peak_freqs_hz = sorted([round(f, 1) for _, f in peak_list[:5]])

    # Residual lowpass ceiling & 8-band residual spectrum
    mean_res = np.mean(res_envelopes, axis=0) if res_envelopes else np.exp(-np.linspace(0, 4, 513))
    cum_e = np.cumsum(mean_res ** 2)
    if cum_e[-1] > 1e-12:
        idx_92 = int(np.searchsorted(cum_e, 0.92 * cum_e[-1]))
        res_lp_hz = float(np.clip(idx_92 * (SR * 0.5 / 512.0), 1800.0, 5800.0))
    else:
        res_lp_hz = 3800.0

    band_edges = np.geomspace(80.0, res_lp_hz, RESIDUAL_BANDS + 1)
    r_freqs = np.linspace(0.0, SR * 0.5, 513)
    res_bands = []
    for b in range(RESIDUAL_BANDS):
        m = (r_freqs >= band_edges[b]) & (r_freqs <= band_edges[b + 1])
        val = float(np.sqrt(np.mean(mean_res[m] ** 2))) if np.any(m) else 0.0
        res_bands.append(val)
    max_rb = max(res_bands) if res_bands else 1.0
    if max_rb > 1e-9:
        res_bands = [round(float(np.clip(v / max_rb, 0.02, 1.5)), 4) for v in res_bands]
    else:
        res_bands = [0.5] * RESIDUAL_BANDS

    median_floor_db = float(np.median(floor_dbs)) if floor_dbs else -40.0
    return h.astype(np.float32), peak_freqs_hz, round(res_lp_hz, 1), res_bands, round(median_floor_db, 2)


class TorchDdspMlp(nn.Module):
    """Exact differentiable replica of Rust DdspMlpDecoder (4 -> 12 tanh -> 16 sigmoid)."""

    def __init__(self) -> None:
        super().__init__()
        self.fc1 = nn.Linear(4, 12)
        self.fc2 = nn.Linear(12, 16)
        nn.init.xavier_uniform_(self.fc1.weight, gain=1.0)
        nn.init.zeros_(self.fc1.bias)
        nn.init.xavier_uniform_(self.fc2.weight, gain=1.0)
        nn.init.zeros_(self.fc2.bias)

    def forward(self, inputs: torch.Tensor) -> torch.Tensor:
        x = torch.clamp(inputs, 0.0, 1.0) * 2.0 - 1.0
        h = torch.tanh(self.fc1(x))
        return torch.sigmoid(self.fc2(h))


def train_ddsp_mlp(
    inst: str,
    train_records: List[dict],
    body_ir: np.ndarray,
    epochs: int = 160,
) -> Tuple[dict, float]:
    """
    Train 4 -> 12 -> 16 PyTorch DDSP MLP against real training recordings using
    Multi-Scale Log-Harmonic + Log-Mel spectral loss (deterministic seed 42).
    """
    torch.manual_seed(42)
    np.random.seed(42)

    macros = INST_MACROS[inst]
    anchors = torch.tensor(HARMONIC_BAND_ANCHORS, dtype=torch.float32)
    k_vec = torch.arange(1, HARMONICS + 1, dtype=torch.float32)

    # Precompute target harmonic profiles & residual profiles from training notes
    examples = []
    singles = [r for r in train_records if not r["is_phrase"] and r["f0_hz"] > 25.0]
    for r in singles:
        y, sr = sf.read(r["wav48k_path"], dtype="float32")
        f0 = float(r["f0_hz"])
        amps, _, res_env = extract_steady_harmonics(y, f0, sr, is_percussive=(inst == "piano"))
        norm_e = float(np.sqrt(np.sum(amps ** 2) + 1e-12))
        if norm_e < 1e-6:
            continue
        amps_norm = amps / norm_e

        midi_est = 69.0 + 12.0 * math.log2(max(f0, 20.0) / 440.0)
        pitch_norm = float(np.clip((midi_est - 24.0) / 84.0, 0.0, 1.0))
        dyn_map = {"pp": 0.25, "mf": 0.62, "ff": 0.94}
        loudness = dyn_map.get(r["dynamic"], 0.62)
        expr = loudness
        bright = float(np.clip(0.32 + 0.55 * loudness, 0.0, 1.0))

        # 4 residual band targets matching NOISE_BAND_BASE_HZ low/mid/pres/air (bounded for quiet sustain)
        rf = np.linspace(0, SR * 0.5, 513)
        r_targets = []
        for lo, hi in [(80, 500), (500, 1800), (1800, 4200), (4200, 7500)]:
            m = (rf >= lo) & (rf <= hi)
            r_targets.append(float(np.mean(res_env[m])) if np.any(m) else 0.0)
        r_arr = np.array(r_targets, dtype=np.float32)
        if np.max(r_arr) > 1e-9:
            r_arr = np.clip(r_arr / np.max(r_arr) * 0.65, 0.05, 0.85)
        else:
            r_arr = np.array([0.2, 0.4, 0.3, 0.1], dtype=np.float32)

        examples.append({
            "x": [pitch_norm, loudness, expr, bright],
            "f0": f0,
            "amps": amps_norm.astype(np.float32),
            "res4": r_arr,
        })

    if not examples:
        raise RuntimeError(f"No valid training examples for {inst}")

    x_t = torch.tensor([e["x"] for e in examples], dtype=torch.float32)
    target_amps_t = torch.tensor(np.stack([e["amps"] for e in examples]), dtype=torch.float32)
    target_res_t = torch.tensor(np.stack([e["res4"] for e in examples]), dtype=torch.float32)
    f0_t = torch.tensor([e["f0"] for e in examples], dtype=torch.float32)

    # Precompute Mel filterbank over harmonic frequencies for Multi-Scale perceptual spectral loss
    mel_fb = torch.tensor(
        librosa.filters.mel(sr=SR, n_fft=2048, n_mels=40, fmin=40.0, fmax=16000.0),
        dtype=torch.float32,
    )
    fft_freqs = torch.linspace(0.0, SR * 0.5, 1025)

    # Body IR magnitude response at each example's harmonic frequencies
    ir_spec = np.abs(np.fft.rfft(body_ir, n=4096))
    ir_freqs = np.fft.rfftfreq(4096, 1.0 / SR)
    ir_at_harm = np.zeros((len(examples), HARMONICS), dtype=np.float32)
    nyq_mask = np.zeros((len(examples), HARMONICS), dtype=np.float32)
    for i, e in enumerate(examples):
        hf = np.arange(1, HARMONICS + 1) * e["f0"]
        ir_at_harm[i] = np.interp(hf, ir_freqs, ir_spec)
        nyq_mask[i] = (hf < 0.45 * SR).astype(np.float32)
    ir_harm_t = torch.tensor(ir_at_harm, dtype=torch.float32)
    nyq_mask_t = torch.tensor(nyq_mask, dtype=torch.float32)

    model = TorchDdspMlp()
    opt = torch.optim.Adam(model.parameters(), lr=0.04, weight_decay=1e-4)

    final_loss = 0.0
    for ep in range(epochs):
        opt.zero_grad()
        out = model(x_t)  # (B, 16)
        bands = out[:, 0:8]
        rolloff = 0.55 * macros["rolloff"] + 0.45 * out[:, 8]
        rolloff_exp = (0.45 + 2.35 * rolloff).unsqueeze(1)
        odd_even = 0.60 * macros["odd_even"] + 0.40 * out[:, 9]
        formant_scale = torch.pow(2.0, -(macros["formant"] + (out[:, 10] - 0.5) * 0.5)).unsqueeze(1)

        # Differentiable piecewise-linear interpolation over HARMONIC_BAND_ANCHORS
        k_eff = torch.clamp(k_vec.unsqueeze(0) * formant_scale, 1.0, 64.0)  # (B, 64)
        band_g = torch.zeros_like(k_eff)
        for idx in range(7):
            a, b = anchors[idx], anchors[idx + 1]
            t = torch.clamp((k_eff - a) / (b - a), 0.0, 1.0)
            in_seg = (k_eff >= a) & (k_eff <= b)
            seg_val = bands[:, idx : idx + 1] + t * (bands[:, idx + 1 : idx + 2] - bands[:, idx : idx + 1])
            band_g = torch.where(in_seg, seg_val, band_g)
        band_g = torch.where(k_eff <= anchors[0], bands[:, 0:1].expand_as(k_eff), band_g)
        band_g = torch.where(k_eff >= anchors[7], bands[:, 7:8].expand_as(k_eff), band_g)

        tilt_g = torch.pow(k_vec.unsqueeze(0), -rolloff_exp)
        odd_w = (0.45 + 1.10 * odd_even).unsqueeze(1)
        even_w = (1.55 - 1.10 * odd_even).unsqueeze(1)
        parity_g = torch.ones_like(k_eff)
        parity_g[:, 1::2] = even_w.expand(-1, HARMONICS // 2)
        parity_g[:, 2::2] = odd_w.expand(-1, HARMONICS // 2 - 1)

        raw_amps = band_g * tilt_g * parity_g * nyq_mask_t * ir_harm_t
        pred_amps = raw_amps / torch.sqrt(torch.sum(raw_amps ** 2, dim=1, keepdim=True) + 1e-8)

        # Multi-Scale Harmonic L1 + Log-Magnitude Spectral Loss + Residual Match
        l1_harm = F.l1_loss(pred_amps, target_amps_t)
        log_harm = F.l1_loss(torch.log10(pred_amps + 1e-4), torch.log10(target_amps_t + 1e-4))

        # Project harmonics into Mel-band space for perceptual spectral match
        # Soft Gaussian splat around each harmonic into 1025-bin grid
        harm_hz = k_vec.unsqueeze(0) * f0_t.unsqueeze(1)  # (B, 64)
        diff = (fft_freqs.view(1, 1, -1) - harm_hz.unsqueeze(2)) / 35.0
        splat = torch.exp(-0.5 * diff * diff)  # (B, 64, 1025)
        pred_spec = torch.einsum("bk,bkf->bf", pred_amps, splat)
        tgt_spec = torch.einsum("bk,bkf->bf", target_amps_t, splat)
        pred_mel = torch.matmul(pred_spec, mel_fb.T)
        tgt_mel = torch.matmul(tgt_spec, mel_fb.T)
        log_mel_loss = F.l1_loss(torch.log10(pred_mel + 1e-4), torch.log10(tgt_mel + 1e-4))

        res_loss = F.mse_loss(out[:, 12:16], target_res_t)
        reg_loss = 1e-4 * (torch.mean(model.fc1.weight ** 2) + torch.mean(model.fc2.weight ** 2))
        loss = 2.0 * l1_harm + 0.65 * log_harm + 1.2 * log_mel_loss + 0.8 * res_loss + reg_loss
        loss.backward()
        opt.step()

        # Clamp weights strictly inside Rust parser safety bounds [-128, 128] (tight [-12, 12])
        with torch.no_grad():
            for p in model.parameters():
                p.clamp_(-12.0, 12.0)
        final_loss = float(loss.item())

    with torch.no_grad():
        w1 = model.fc1.weight.detach().cpu().numpy().astype(np.float32)
        b1 = model.fc1.bias.detach().cpu().numpy().astype(np.float32)
        w2 = model.fc2.weight.detach().cpu().numpy().astype(np.float32)
        b2 = model.fc2.bias.detach().cpu().numpy().astype(np.float32)

    return {"w1": w1, "b1": b1, "w2": w2, "b2": b2}, round(final_loss, 5)


def serialize_v1(weights: dict) -> bytes:
    """Serialize 1084-byte SDDS v1 blob matching crates/symp-dsp/src/ddsp_neural.rs."""
    buf = bytearray()
    buf.extend(b"SDDS")
    buf.extend(struct.pack("<HBBBBBB", 1, 4, 12, 16, 0, 0, 0))
    for arr in (weights["w1"].ravel(), weights["b1"].ravel(), weights["w2"].ravel(), weights["b2"].ravel()):
        for v in arr:
            buf.extend(struct.pack("<f", float(v)))
    assert len(buf) == 1084, f"Expected 1084 bytes, got {len(buf)}"
    return bytes(buf)


def serialize_v2(
    weights: dict,
    attack: dict,
    tilt: dict,
    residual_lowpass_hz: float,
    residual_bands: List[float],
    body_ir: np.ndarray,
) -> bytes:
    """Serialize SDD2 v2 bundle matching SPEC.md §5.2 layout."""
    ir_taps = len(body_ir)
    assert 256 <= ir_taps <= 1024 and ir_taps % 4 == 0
    buf = bytearray()
    buf.extend(b"SDD2")
    buf.extend(struct.pack("<HHBBB5s", 2, ir_taps, ATTACK_KNOTS, TILT_BANDS, RESIDUAL_BANDS, b"\x00" * 5))
    assert len(buf) == 16

    for arr in (weights["w1"].ravel(), weights["b1"].ravel(), weights["w2"].ravel(), weights["b2"].ravel()):
        for v in arr:
            buf.extend(struct.pack("<f", float(v)))
    for v in attack["attack_pitch_cents"]:
        buf.extend(struct.pack("<f", float(v)))
    for v in attack["attack_noise_burst"]:
        buf.extend(struct.pack("<f", float(v)))
    for v in attack["attack_subharmonic"]:
        buf.extend(struct.pack("<f", float(v)))
    for v in tilt["tilt_pp_to_ff"]:
        buf.extend(struct.pack("<f", float(v)))
    buf.extend(struct.pack("<f", float(residual_lowpass_hz)))
    for v in residual_bands:
        buf.extend(struct.pack("<f", float(v)))
    for v in body_ir:
        buf.extend(struct.pack("<f", float(v)))
    return bytes(buf)


def format_rust_tables(results: Dict[str, dict]) -> str:
    """Generate clean-room intermediate static Rust const snapshot (for M2 reference only)."""
    lines = [
        "// SPDX-License-Identifier: GPL-3.0-only",
        "// Auto-generated offline snapshot from clean-room anechoic & continuous-phrasing datasets.",
        "// M2 embeds these static tables directly into crates/symp-dsp/src/ (never include!-d from artifacts/).",
        "",
    ]
    for inst in FLAGSHIP_INSTRUMENTS:
        r = results[inst]
        up = inst.upper()
        w = r["weights"]
        ir = r["body_ir"]
        lines.append(f"pub const {up}_IR_TAPS: usize = {len(ir)};")
        lines.append(f"pub const {up}_RESIDUAL_LP_HZ: f32 = {r['residual_lowpass_hz']:.1f};")
        lines.append(f"pub const {up}_ATTACK_PITCH_CENTS: [f32; 16] = [{', '.join(f'{x:.4f}' for x in r['attack']['attack_pitch_cents'])}];")
        lines.append(f"pub const {up}_ATTACK_NOISE_BURST: [f32; 16] = [{', '.join(f'{x:.4f}' for x in r['attack']['attack_noise_burst'])}];")
        lines.append(f"pub const {up}_ATTACK_SUBHARMONIC: [f32; 16] = [{', '.join(f'{x:.4f}' for x in r['attack']['attack_subharmonic'])}];")
        lines.append(f"pub const {up}_TILT_PP_TO_FF: [f32; 16] = [{', '.join(f'{x:.4f}' for x in r['tilt']['tilt_pp_to_ff'])}];")
        lines.append(f"pub const {up}_RESIDUAL_BANDS: [f32; 8] = [{', '.join(f'{x:.4f}' for x in r['residual_bands'])}];")
        ir_vals = ", ".join(f"{float(x):.6f}" for x in ir)
        lines.append(f"pub const {up}_BODY_IR_48K: [f32; {len(ir)}] = [{ir_vals}];")
        lines.append(f"pub const {up}_MLP_W1: [[f32; 4]; 12] = [")
        for row in w["w1"]:
            lines.append(f"    [{', '.join(f'{float(x):.6f}' for x in row)}],")
        lines.append("];")
        lines.append(f"pub const {up}_MLP_B1: [f32; 12] = [{', '.join(f'{float(x):.6f}' for x in w['b1'])}];")
        lines.append(f"pub const {up}_MLP_W2: [[f32; 12]; 16] = [")
        for row in w["w2"]:
            lines.append(f"    [{', '.join(f'{float(x):.6f}' for x in row)}],")
        lines.append("];")
        lines.append(f"pub const {up}_MLP_B2: [f32; 16] = [{', '.join(f'{float(x):.6f}' for x in w['b2'])}];")
        lines.append("")
    return "\n".join(lines)


def main() -> int:
    parser = argparse.ArgumentParser(description="Extract DDSP targets, attack curves, pp-ff tilt, and body IRs")
    parser.add_argument("--cache-dir", type=Path, default=Path.home() / ".cache/moan_acoustic/datasets")
    parser.add_argument("--manifest", type=Path, default=Path("artifacts/dataset_license_manifest.json"))
    parser.add_argument("--out-rust", type=Path, default=Path("artifacts/generated_ddsp_tables.rs"))
    parser.add_argument("--out-weights", type=Path, default=Path("artifacts/weights"))
    parser.add_argument("--out-targets", type=Path, default=Path("artifacts/calibration_targets.json"))
    args = parser.parse_args()

    manifest = json.loads(args.manifest.read_text())
    items = manifest["items"]

    # License gate safety verification
    for it in items:
        assert it.get("commercial_ok") is True and "urmp" not in it.get("source_id", "").lower()

    args.out_weights.mkdir(parents=True, exist_ok=True)
    args.out_rust.parent.mkdir(parents=True, exist_ok=True)
    args.out_targets.parent.mkdir(parents=True, exist_ok=True)

    results = {}
    calibration_targets = {
        "schema_version": 1,
        "spdx_license": "GPL-3.0-only",
        "sample_rate": SR,
        "ir_taps": IR_TAPS,
        "instruments": {},
    }

    for inst in FLAGSHIP_INSTRUMENTS:
        train_items = [r for r in items if r["instrument"] == inst and r["split"] == "train"]
        held_items = [r for r in items if r["instrument"] == inst and r["split"] == "held_out"]
        print(f"[extract] {inst}: train={len(train_items)}, held_out={len(held_items)}")

        attack = extract_attack_profile(train_items)
        tilt = extract_dynamic_tilt(inst, train_items)
        body_ir, peak_freqs, res_lp_hz, res_bands, floor_db = deconvolve_body_ir(inst, train_items, IR_TAPS)
        weights, train_loss = train_ddsp_mlp(inst, train_items, body_ir)

        v1_bytes = serialize_v1(weights)
        v2_bytes = serialize_v2(weights, attack, tilt, res_lp_hz, res_bands, body_ir)
        (args.out_weights / f"{inst}_v1.sympddsp").write_bytes(v1_bytes)
        (args.out_weights / f"{inst}_v2.sympddsp").write_bytes(v2_bytes)

        results[inst] = {
            "weights": weights,
            "attack": attack,
            "tilt": tilt,
            "body_ir": body_ir,
            "residual_lowpass_hz": res_lp_hz,
            "residual_bands": res_bands,
        }

        calibration_targets["instruments"][inst] = {
            "v1_weights_path": str(args.out_weights / f"{inst}_v1.sympddsp"),
            "v2_weights_path": str(args.out_weights / f"{inst}_v2.sympddsp"),
            "train_loss": train_loss,
            "sustain_noise_floor_db": floor_db,
            "residual_lowpass_hz": res_lp_hz,
            "residual_bands": res_bands,
            "body_ir_taps": IR_TAPS,
            "body_ir_norm": round(float(np.sqrt(np.sum(body_ir ** 2))), 6),
            "body_ir_peaks_hz": peak_freqs,
            "body_ir_48k": [round(float(x), 7) for x in body_ir],
            **attack,
            **tilt,
            "train_refs": [
                {
                    "wav_path": r["wav48k_path"],
                    "midi": r["midi_est"],
                    "f0_hz": r["f0_hz"],
                    "dynamic": r["dynamic"],
                    "is_phrase": r["is_phrase"],
                    "source_id": r["source_id"],
                }
                for r in train_items
            ],
            "held_out_refs": [
                {
                    "wav_path": r["wav48k_path"],
                    "midi": r["midi_est"],
                    "f0_hz": r["f0_hz"],
                    "dynamic": r["dynamic"],
                    "is_phrase": r["is_phrase"],
                    "source_id": r["source_id"],
                }
                for r in held_items
            ],
        }
        print(
            f"  -> {inst}: loss={train_loss:.4f} floor={floor_db:.1f}dB lp={res_lp_hz:.0f}Hz "
            f"peaks={peak_freqs} bloom={tilt['bloom_above_3f0_db']:+.2f}dB"
        )

    args.out_rust.write_text(format_rust_tables(results))
    args.out_targets.write_text(json.dumps(calibration_targets, indent=2) + "\n")
    print(f"[done] Wrote {args.out_rust}, {args.out_targets}, and v1/v2 .sympddsp blobs in {args.out_weights}")
    return 0


if __name__ == "__main__":
    raise SystemExit(main())

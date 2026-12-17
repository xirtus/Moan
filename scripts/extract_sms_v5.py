#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-only
"""
Clean-room SMS-V5 Hybrid Sample-Modeling Extractor.
Extracts real multi-pitch x multi-dynamic time-varying harmonic envelopes (48 partials x 32 frames)
and real 160 ms non-harmonic attack-transient residuals from cached CC0/public-domain anechoic
recordings in ~/.cache/moan_acoustic/datasets/wav48k/ into compact #![no_std] binary tables.
"""

import glob
import math
import os
import re
import struct
import wave
import numpy as np

CACHE_ROOT = os.path.expanduser("~/.cache/moan_acoustic/datasets/wav48k")
OUT_DIR = "/Users/xmacbookm5/Projects/Moan/crates/symp-dsp/assets"

MAGIC = b"SMS5"
VERSION = 1
NUM_HARMONICS = 48
NUM_FRAMES = 32
ATTACK_RES_SR = 24000
ATTACK_RES_LEN = 3840  # 160 ms at 24 kHz

# Non-uniform frame centers (seconds from onset):
# Sustained instruments (violin, cello, sax, trumpet):
#   0..16: dense 6 ms attack (0..90 ms), 16..32: rich steady-state core (125..470 ms)
#   (stays strictly inside the full-energy sustained core of Iowa MIS / VCSL notes!)
SUSTAIN_FRAME_TIMES_S = (
    [i * 0.006 for i in range(16)]
    + [0.125 + i * 0.023 for i in range(16)]
)
# Percussive instruments (Concert Grand Piano):
#   0..12: crisp 5 ms hammer attack (0..55 ms), 12..32: full natural 2.4s piano decay
PIANO_FRAME_TIMES_S = (
    [i * 0.005 for i in range(12)]
    + [0.080 + (i ** 1.35) * 0.042 for i in range(20)]
)

NOTE_MAP = {
    "C": 0, "C#": 1, "Db": 1, "D": 2, "D#": 3, "Eb": 3,
    "E": 4, "F": 5, "F#": 6, "Gb": 6, "G": 7, "G#": 8,
    "Ab": 8, "A": 9, "A#": 10, "Bb": 10, "B": 11,
}


def note_name_to_midi(name: str):
    m = re.match(r"^([A-G][#b]?)(-?\d)$", name)
    if not m:
        return None
    pc = NOTE_MAP.get(m.group(1))
    if pc is None:
        return None
    octv = int(m.group(2))
    return (octv + 1) * 12 + pc


def midi_to_hz(midi: float) -> float:
    return 440.0 * (2.0 ** ((midi - 69.0) / 12.0))


def load_wav_mono(path: str):
    with wave.open(path, "rb") as w:
        sr = w.getframerate()
        nch = w.getnchannels()
        sw = w.getsampwidth()
        raw = w.readframes(w.getnframes())
    if sw == 2:
        data = np.frombuffer(raw, dtype=np.int16).astype(np.float64) / 32768.0
    elif sw == 3:
        b = np.frombuffer(raw, dtype=np.uint8).reshape(-1, 3)
        vals = (b[:, 0].astype(np.int32) | (b[:, 1].astype(np.int32) << 8) | (b[:, 2].astype(np.int32) << 16))
        vals = np.where(vals >= 0x800000, vals - 0x1000000, vals)
        data = vals.astype(np.float64) / 8388608.0
    elif sw == 4:
        data = np.frombuffer(raw, dtype=np.int32).astype(np.float64) / 2147483648.0
    else:
        raise ValueError(f"Unsupported sample width {sw} in {path}")
    if nch > 1:
        data = data.reshape(-1, nch).mean(axis=1)
    return data, sr


def find_onset(x: np.ndarray, sr: int) -> int:
    peak = np.max(np.abs(x))
    if peak < 1e-6:
        return 0
    # Smooth RMS envelope in 2 ms hops
    hop = max(1, int(sr * 0.002))
    win = hop * 2
    thresh = peak * 0.035
    for i in range(0, max(1, len(x) - win), hop):
        rms = math.sqrt(float(np.mean(x[i:i + win] ** 2)))
        if rms >= thresh:
            return max(0, i - int(sr * 0.004))
    return 0


def refine_f0(x: np.ndarray, sr: int, nominal_hz: float) -> float:
    """Estimate exact steady-state fundamental near nominal_hz using windowed FFT peak."""
    start = min(int(sr * 0.12), max(0, len(x) - 8192))
    n = min(16384, len(x) - start)
    if n < 2048:
        return nominal_hz
    seg = x[start:start + n] * np.hanning(n)
    nfft = 65536
    spec = np.abs(np.fft.rfft(seg, n=nfft))
    freqs = np.fft.rfftfreq(nfft, 1.0 / sr)
    lo = nominal_hz * 0.92
    hi = nominal_hz * 1.08
    mask = (freqs >= lo) & (freqs <= hi)
    if not np.any(mask):
        return nominal_hz
    idxs = np.where(mask)[0]
    best = idxs[int(np.argmax(spec[idxs]))]
    if 0 < best < len(spec) - 1:
        a, b, c = spec[best - 1], spec[best], spec[best + 1]
        denom = (a - 2.0 * b + c)
        delta = 0.5 * (a - c) / denom if abs(denom) > 1e-12 else 0.0
        best_f = (best + delta) * sr / nfft
    else:
        best_f = freqs[best]
    return float(best_f)


def est_true_f0_hps(x: np.ndarray, sr: int):
    """Estimate true steady-state F0 via Harmonic Product Spectrum at peak-energy 250ms core."""
    hop = max(1, int(sr * 0.04))
    win = min(len(x), int(sr * 0.25))
    if win < 2048:
        return 0.0, 0.0, 0.0, 0.0
    best_p, best_e = 0, -1.0
    for p in range(0, max(1, len(x) - win + 1), hop):
        e = float(np.mean(x[p:p + win] ** 2))
        if e > best_e:
            best_e, best_p = e, p
    seg = x[best_p:best_p + win] * np.hanning(win)
    nfft = 65536
    spec = np.abs(np.fft.rfft(seg, n=nfft))
    freqs = np.fft.rfftfreq(nfft, 1.0 / sr)
    n_hps = len(spec) // 4
    hps = spec[:n_hps].copy()
    hps *= spec[0:n_hps * 2:2]
    hps *= spec[0:n_hps * 3:3]
    mask = (freqs[:n_hps] >= 55.0) & (freqs[:n_hps] <= 1800.0)
    if not np.any(mask):
        return 0.0, 0.0, best_p / sr, math.sqrt(max(best_e, 0.0))
    idxs = np.where(mask)[0]
    best = idxs[int(np.argmax(hps[idxs]))]
    f0 = float(freqs[best])
    midi = 69.0 + 12.0 * math.log2(max(f0, 1e-6) / 440.0)
    return f0, midi, (best_p + win * 0.5) / sr, math.sqrt(max(best_e, 0.0))


def refine_f0_at(seg: np.ndarray, sr: int, nominal_hz: float, rel_tol: float = 0.045) -> float:
    """Refine instantaneous F0 in a short windowed frame around nominal_hz."""
    n = len(seg)
    if n < 512:
        return nominal_hz
    nfft = 16384
    spec = np.abs(np.fft.rfft(seg * np.hanning(n), n=nfft))
    freqs = np.fft.rfftfreq(nfft, 1.0 / sr)
    lo = nominal_hz * (1.0 - rel_tol)
    hi = nominal_hz * (1.0 + rel_tol)
    mask = (freqs >= lo) & (freqs <= hi)
    if not np.any(mask):
        return nominal_hz
    idxs = np.where(mask)[0]
    best = idxs[int(np.argmax(spec[idxs]))]
    if 0 < best < len(spec) - 1:
        a, b, c = spec[best - 1], spec[best], spec[best + 1]
        denom = (a - 2.0 * b + c)
        delta = 0.5 * (a - c) / denom if abs(denom) > 1e-12 else 0.0
        return float((best + delta) * sr / nfft)
    return float(freqs[best])


def analyze_note(path: str, midi_note: int, is_percussive: bool, mode: str = "legacy"):
    x, sr = load_wav_mono(path)
    if mode in ("bowed", "sax"):
        # Pitch-verification gate + peak-core detection on raw signal
        f0_hps, true_midi, peak_t_raw, peak_rms = est_true_f0_hps(x, sr)
        if peak_rms < 0.003 or abs(true_midi - midi_note) > 0.55:
            return None
        # Find true musical onset (12% of peak RMS for bowed strings, 6% for sax)
        hop = max(1, int(sr * 0.004))
        win_o = hop * 3
        thresh = peak_rms * (0.14 if mode == "bowed" else 0.07)
        onset = 0
        for p in range(0, max(1, len(x) - win_o), hop):
            r = math.sqrt(float(np.mean(x[p:p + win_o] ** 2)))
            if r >= thresh:
                onset = max(0, p - int(sr * 0.006))
                break
        x = x[onset:]
        peak_t = max(0.22, peak_t_raw - onset / sr)
    else:
        onset = find_onset(x, sr)
        x = x[onset:]
        peak_t = 0.30
    if len(x) < int(sr * 0.25):
        return None
    # Normalize peak to 1.0 so dynamic scaling is controlled cleanly by the synth engine
    peak = float(np.max(np.abs(x)))
    if peak < 1e-4:
        return None
    x = x / peak

    nominal_hz = midi_to_hz(midi_note)
    if mode in ("bowed", "sax"):
        # Refine f0 right at the peak-energy steady-state core
        c0 = int(np.clip(peak_t * sr - 4096, 0, max(0, len(x) - 8192)))
        c1 = min(len(x), c0 + 8192)
        f0 = refine_f0_at(x[c0:c1], sr, nominal_hz, rel_tol=0.05)
    else:
        f0 = refine_f0(x, sr, nominal_hz)
    frame_times = PIANO_FRAME_TIMES_S if is_percussive else SUSTAIN_FRAME_TIMES_S

    # Measure active note end (where RMS drops below 45% of steady-state RMS) for sustained notes
    active_end_s = len(x) / sr
    if not is_percussive and mode == "legacy":
        hop_e = int(sr * 0.010)
        win_e = hop_e * 4
        rms_curve = [
            math.sqrt(float(np.mean(x[p:p + win_e] ** 2)))
            for p in range(0, max(1, len(x) - win_e), hop_e)
        ]
        if rms_curve:
            core_rms = max(rms_curve[min(10, len(rms_curve) - 1):min(45, len(rms_curve))] or [max(rms_curve)])
            for idx in range(len(rms_curve) - 1, 12, -1):
                if rms_curve[idx] >= core_rms * 0.45:
                    active_end_s = max(0.28, (idx * hop_e) / sr)
                    break

    # Extract 48 harmonic amplitudes across 32 time frames using pitch-synchronous DFT
    win_len = int(np.clip(max(4.5 * sr / max(f0, 30.0), sr * 0.028), 1024, 6144))
    win = np.hanning(win_len)
    win_norm = 2.0 / np.sum(win)

    amps = np.zeros((NUM_FRAMES, NUM_HARMONICS), dtype=np.float32)
    nyq = 0.45 * sr
    # Piano string stiffness inharmonicity B(midi)
    inharm_b = (0.00018 * (2.0 ** ((midi_note - 60.0) / 18.0))) if is_percussive else 0.0
    inharm_b = float(np.clip(inharm_b, 0.0, 0.002))

    # For bowed & sax, anchor sustain frames (16..31) right around the true peak-energy core!
    dur_s = len(x) / sr
    if mode in ("bowed", "sax"):
        sus_lo = float(np.clip(peak_t - 0.16, 0.12, max(0.14, dur_s - 0.25)))
        sus_hi = float(np.clip(peak_t + 0.24, sus_lo + 0.12, max(sus_lo + 0.12, dur_s - 0.06)))
        sus_times = np.linspace(sus_lo, sus_hi, 16)

    for fi, t_s in enumerate(frame_times):
        if mode in ("bowed", "sax"):
            eff_t = t_s if fi < 16 else float(sus_times[fi - 16])
        else:
            eff_t = t_s if is_percussive else min(t_s, active_end_s - 0.03)
        center = int(max(0.0, eff_t) * sr)
        s0 = center - win_len // 2
        if s0 < 0:
            seg = np.zeros(win_len, dtype=np.float64)
            avail = min(len(x), win_len + s0)
            if avail > 0:
                seg[-s0:-s0 + avail] = x[:avail]
        elif s0 + win_len <= len(x):
            seg = x[s0:s0 + win_len]
        else:
            if fi > 0:
                amps[fi] = amps[fi - 1] * (0.86 if is_percussive else 0.99)
            continue

        # Per-frame instantaneous F0 tracking for vibrato-rich bowed strings & sax!
        f0_fi = refine_f0_at(seg, sr, f0, rel_tol=0.035) if mode in ("bowed", "sax") else f0

        wseg = seg * win
        nfft = 16384
        spec = np.abs(np.fft.rfft(wseg, n=nfft)) * win_norm
        bin_hz = sr / nfft
        for k_idx in range(NUM_HARMONICS):
            kf = k_idx + 1.0
            target_f = f0_fi * kf * math.sqrt(1.0 + inharm_b * kf * kf)
            if target_f >= nyq:
                break
            b_center = int(round(target_f / bin_hz))
            # Wider search for piano inharmonicity & bowed vibrato
            rel_tol = 0.038 if is_percussive else 0.025
            b_rad = max(2, int(round(target_f * rel_tol / bin_hz)))
            lo = max(1, b_center - b_rad)
            hi = min(len(spec) - 1, b_center + b_rad + 1)
            if hi > lo:
                amps[fi, k_idx] = float(np.max(spec[lo:hi]))

    # For sustained instruments, normalize each sustain frame (16..31) to steady-state energy
    # so looping never dips or collapses into a dying sample tail!
    if not is_percussive:
        ref_rms = math.sqrt(float(np.mean(amps[18:24] ** 2))) + 1e-6
        for fi in range(16, NUM_FRAMES):
            f_rms = math.sqrt(float(np.mean(amps[fi] ** 2))) + 1e-6
            # Gently stabilize sustain energy within +/-15% of steady-state core
            gain = np.clip(ref_rms / f_rms, 0.85, 1.35)
            amps[fi] *= gain
        for fi in range(17, NUM_FRAMES - 1):
            amps[fi] = 0.25 * amps[fi - 1] + 0.50 * amps[fi] + 0.25 * amps[fi + 1]

    # Extract 160 ms real non-harmonic residual (x - harmonic_resynthesis) at 24 kHz
    # For bowed strings (mode == "bowed"), extract from the full-energy steady-state bow core
    # with per-hop pitch tracking and equal-power loop crossfade so the real wood-filtered
    # bow-hair friction loops continuously for the entire duration of the note!
    res_src_len = int(sr * (ATTACK_RES_LEN / ATTACK_RES_SR))
    x_att = np.zeros(res_src_len, dtype=np.float64)
    if mode == "bowed":
        # Start slightly before peak bow core so we get full rich bow-hair texture
        r_start = int(np.clip((peak_t - 0.06) * sr, 0, max(0, len(x) - res_src_len)))
        copy_n = min(len(x) - r_start, res_src_len)
        if copy_n > 0:
            x_att[:copy_n] = x[r_start:r_start + copy_n]
    else:
        copy_n = min(len(x), res_src_len)
        x_att[:copy_n] = x[:copy_n]

    harm_rec = np.zeros(res_src_len, dtype=np.float64)
    hop_r = int(sr * 0.008)
    win_r = hop_r * 2
    w_r = np.hanning(win_r)
    t_r = np.arange(win_r, dtype=np.float64) / sr
    h_sub = min(40 if mode == "bowed" else 36, int(nyq / max(f0, 30.0)))
    ks = np.arange(1, h_sub + 1, dtype=np.float64)
    w_sum = np.zeros(res_src_len, dtype=np.float64) + 1e-12
    if mode == "bowed":
        # Per-hop pitch tracking prevents vibrato from leaking pitched tones into the bow residual
        for pos in range(0, res_src_len - win_r + 1, hop_r):
            raw_seg = x_att[pos:pos + win_r]
            f0_h = refine_f0_at(raw_seg, sr, f0, rel_tol=0.04)
            freqs_sub = f0_h * ks
            basis = np.exp(-2j * np.pi * np.outer(freqs_sub, t_r))
            seg = raw_seg * w_r
            coeffs = (basis @ seg) * (2.0 / np.sum(w_r))
            rec = np.real(coeffs @ np.conj(basis)) * w_r
            harm_rec[pos:pos + win_r] += rec
            w_sum[pos:pos + win_r] += w_r * w_r
    else:
        freqs_sub = f0 * ks * np.sqrt(1.0 + inharm_b * ks * ks)
        basis = np.exp(-2j * np.pi * np.outer(freqs_sub, t_r))
        for pos in range(0, res_src_len - win_r + 1, hop_r):
            seg = x_att[pos:pos + win_r] * w_r
            coeffs = (basis @ seg) * (2.0 / np.sum(w_r))
            rec = np.real(coeffs @ np.conj(basis)) * w_r
            harm_rec[pos:pos + win_r] += rec
            w_sum[pos:pos + win_r] += w_r * w_r
    residual_48k = x_att - (harm_rec / np.maximum(w_sum, 0.25))

    if mode == "bowed":
        # Gentle high-pass (140 Hz) + low-pass (7.5 kHz) to keep pure woody rosin bow texture
        spec_r = np.fft.rfft(residual_48k)
        fr_r = np.fft.rfftfreq(len(residual_48k), 1.0 / sr)
        spec_r *= np.clip((fr_r - 120.0) / 140.0, 0.0, 1.0)
        spec_r *= np.clip((8200.0 - fr_r) / 2200.0, 0.0, 1.0)
        residual_48k = np.fft.irfft(spec_r, n=len(residual_48k))
        # Equal-power overlap crossfade on last 480 samples into first 480 samples for seamless looping!
        xf = int(sr * 0.015)  # 15 ms crossfade
        if len(residual_48k) > xf * 3:
            u = np.linspace(0.0, 1.0, xf)
            fade_out = np.cos(u * 0.5 * np.pi)
            fade_in = np.sin(u * 0.5 * np.pi)
            head = residual_48k[:xf].copy()
            tail = residual_48k[-xf:].copy()
            residual_48k[:xf] = head * fade_in + tail * fade_out
            residual_48k[-xf:] = residual_48k[:xf]
    else:
        # Crisp attack envelope: piano hammer thump is 0..90ms, wind/brass attack is 0..130ms
        env = np.ones(res_src_len, dtype=np.float64)
        fade_in = int(sr * 0.001)
        env[:fade_in] = np.linspace(0.0, 1.0, fade_in)
        fade_out_start = int(sr * (0.055 if is_percussive else 0.085))
        env[fade_out_start:] = np.linspace(1.0, 0.0, res_src_len - fade_out_start) ** 2.2
        residual_48k *= env

    if sr == 48000:
        k = np.array([1, 4, 6, 4, 1], dtype=np.float64) / 16.0
        filt = np.convolve(residual_48k, k, mode="same")
        res_24k = filt[::2][:ATTACK_RES_LEN]
    else:
        idx = np.linspace(0, len(residual_48k) - 1, ATTACK_RES_LEN)
        res_24k = np.interp(idx, np.arange(len(residual_48k)), residual_48k)

    res_cap = 0.55 if is_percussive else (0.26 if mode == "bowed" else 0.30)
    res_peak = float(np.max(np.abs(res_24k)))
    if res_peak > res_cap:
        res_24k *= (res_cap / res_peak)

    return amps, res_24k.astype(np.float32)


def collect_violin():
    # Pitch-verified Iowa MIS anechoic violin notes across pp/mf/ff
    files = sorted(glob.glob(os.path.join(CACHE_ROOT, "iowa_mis_notes/violin/*.wav")))
    by_md = {}
    for f in files:
        bn = os.path.basename(f)
        m_note = re.search(r"_m(\d+)\.wav$", bn)
        if not m_note:
            continue
        midi = int(m_note.group(1))
        dyn = 0 if ".pp." in bn else (2 if ".ff." in bn else 1)
        if (midi, dyn) in by_md:
            continue
        x, sr = load_wav_mono(f)
        _, tm, _, rms = est_true_f0_hps(x, sr)
        if abs(tm - midi) < 0.55 and rms > 0.004 and len(x) / sr >= 1.0:
            by_md[(midi, dyn)] = f
    target_pitches = [56, 59, 62, 65, 68, 70, 72, 75, 78, 81, 84]
    selected = []
    for p in target_pitches:
        for d in (0, 1, 2):
            for dp in (0, 1, -1, 2, -2):
                if (p + dp, d) in by_md:
                    selected.append((p + dp, d, by_md[(p + dp, d)]))
                    break
    return selected


def collect_cello():
    # Single-session pitch-verified Iowa MIS anechoic Cello ONLY (zero mic-session timbre jumps!)
    by_md = {}
    for f in sorted(glob.glob(os.path.join(CACHE_ROOT, "iowa_mis_notes/cello/*.wav"))):
        bn = os.path.basename(f)
        m_note = re.search(r"_m(\d+)\.wav$", bn)
        if not m_note:
            continue
        midi = int(m_note.group(1))
        dyn = 0 if ".pp." in bn else (2 if ".ff." in bn else 1)
        if (midi, dyn) in by_md:
            continue
        x, sr = load_wav_mono(f)
        _, tm, _, rms = est_true_f0_hps(x, sr)
        if abs(tm - midi) < 0.55 and rms > 0.004 and len(x) / sr >= 1.0:
            by_md[(midi, dyn)] = f

    pitches = sorted({k[0] for k in by_md.keys()})
    selected = []
    for p in pitches:
        for d in (0, 1, 2):
            if (p, d) in by_md:
                selected.append((p, d, by_md[(p, d)]))
    return selected


def collect_tenor_sax():
    # Close-miked studio MTG Solo Tenor Sax (66 chromatic forte + piano recordings, ~1300-1520 Hz brassy centroid!)
    files = sorted(glob.glob(os.path.join(CACHE_ROOT, "mtg_solo_sax/tenor_sax/ten_*.wav")))
    by_md = {}
    for f in files:
        bn = os.path.basename(f)
        if bn.startswith("ten_p_"):
            dyn = 0
        elif bn.startswith("ten_f_"):
            dyn = 2
        else:
            continue
        x, sr = load_wav_mono(f)
        _, tm, _, rms = est_true_f0_hps(x, sr)
        midi = int(round(tm))
        if midi < 44 or midi > 78 or abs(tm - midi) > 0.45 or rms < 0.01:
            continue
        if (midi, dyn) not in by_md:
            by_md[(midi, dyn)] = f
            # Populate mf (dyn=1) from forte if not yet set so ff brassiness anchors mf->ff bloom
            if dyn == 2:
                by_md.setdefault((midi, 1), f)
    pitches = sorted({k[0] for k in by_md.keys()})
    selected = []
    for p in pitches:
        for d in (0, 1, 2):
            if (p, d) in by_md:
                selected.append((p, d, by_md[(p, d)]))
    return selected


def collect_trumpet():
    files = glob.glob(os.path.join(CACHE_ROOT, "iowa_mis_notes/trumpet/*.wav"))
    by_md = {}
    for f in files:
        bn = os.path.basename(f)
        m_note = re.search(r"_m(\d+)\.wav$", bn)
        if not m_note:
            continue
        midi = int(m_note.group(1))
        dyn = 0 if ".pp." in bn else (2 if ".ff." in bn else 1)
        by_md.setdefault((midi, dyn), f)
    target_pitches = [54, 58, 60, 64, 67, 70, 72, 76, 79, 82]
    selected = []
    for p in target_pitches:
        for d in (0, 1, 2):
            for dp in (0, 1, -1, 2, -2):
                if (p + dp, d) in by_md:
                    selected.append((p + dp, d, by_md[(p + dp, d)]))
                    break
    return selected


def collect_piano():
    files = glob.glob(os.path.join(CACHE_ROOT, "iowa_mis/piano/Piano.*.wav"))
    by_md = {}
    for f in files:
        bn = os.path.basename(f)
        m = re.match(r"^Piano\.(pp|mf|ff)\.([A-G][b#]?\d)\.wav$", bn)
        if not m:
            continue
        dyn = 0 if m.group(1) == "pp" else (1 if m.group(1) == "mf" else 2)
        midi = note_name_to_midi(m.group(2))
        if midi is None:
            continue
        by_md[(midi, dyn)] = f
    pitches = sorted({k[0] for k in by_md.keys()})
    # Pick ~12 evenly spread pitches across the keyboard
    if len(pitches) > 12:
        idxs = np.linspace(0, len(pitches) - 1, 12).round().astype(int)
        pitches = [pitches[i] for i in idxs]
    selected = []
    for p in pitches:
        for d in (0, 1, 2):
            if (p, d) in by_md:
                selected.append((p, d, by_md[(p, d)]))
    return selected


def write_sms5_bank(name: str, is_percussive: bool, entries, mode: str = "legacy"):
    os.makedirs(OUT_DIR, exist_ok=True)
    # Deduplicate (midi, dyn)
    seen = set()
    zones = []
    for midi, dyn, path in sorted(entries, key=lambda e: (e[0], e[1])):
        if (midi, dyn) in seen:
            continue
        seen.add((midi, dyn))
        res = analyze_note(path, midi, is_percussive, mode=mode)
        if res is None:
            continue
        amps, res_24k = res
        zones.append((midi, dyn, amps, res_24k))

    if not zones:
        raise RuntimeError(f"No valid zones extracted for {name}!")

    out_path = os.path.join(OUT_DIR, f"sms_v5_{name}.bin")
    frame_times = PIANO_FRAME_TIMES_S if is_percussive else SUSTAIN_FRAME_TIMES_S
    with open(out_path, "wb") as f:
        # Header: magic(4), version(u16), num_zones(u16), num_frames(u16), num_harmonics(u16),
        # attack_res_len(u16), flags(u16)  => 16 bytes
        flags = 1 if is_percussive else 0
        f.write(struct.pack(
            "<4sHHHHHH",
            MAGIC, VERSION, len(zones), NUM_FRAMES, NUM_HARMONICS, ATTACK_RES_LEN, flags
        ))
        # Frame times table: NUM_FRAMES * f32
        for t_s in frame_times:
            f.write(struct.pack("<f", t_s))
        # Per-zone payload:
        # midi(u8), dyn(u8), pad(u16), amp_scale(f32),
        # amps[NUM_FRAMES * NUM_HARMONICS] as u16 (0..65535 -> 0..amp_scale),
        # attack_res[ATTACK_RES_LEN] as i16 (-32767..32767 -> -1..1)
        for midi, dyn, amps, res_24k in zones:
            amp_scale = float(max(np.max(amps), 1e-5))
            q_amps = np.clip(np.round((amps / amp_scale) * 65535.0), 0, 65535).astype(np.uint16)
            q_res = np.clip(np.round(res_24k * 32767.0), -32767, 32767).astype(np.int16)
            f.write(struct.pack("<BBHf", midi, dyn, 0, amp_scale))
            f.write(q_amps.tobytes())
            f.write(q_res.tobytes())

    size_kb = os.path.getsize(out_path) / 1024.0
    pitches = sorted({z[0] for z in zones})
    print(f"[SMS-V5] {name:10s}: {len(zones):2d} zones ({len(pitches)} pitches: {pitches[0]}..{pitches[-1]}) -> {out_path} ({size_kb:.1f} KiB)")


def main():
    write_sms5_bank("violin", False, collect_violin(), mode="bowed")
    write_sms5_bank("cello", False, collect_cello(), mode="bowed")
    write_sms5_bank("tenor_sax", False, collect_tenor_sax(), mode="legacy")
    write_sms5_bank("trumpet", False, collect_trumpet(), mode="legacy")
    write_sms5_bank("grand", True, collect_piano(), mode="legacy")


if __name__ == "__main__":
    main()

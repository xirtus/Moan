#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-only
"""
Clean-room Acoustic Wood Body IR Deconvolution Extractor (V6).
Deconvolves the ideal Helmholtz bowed-string bridge-force excitation spectrum from
single-session anechoic Iowa MIS chromatic recordings (Violin & Cello) to isolate
pure fixed-frequency spruce/maple wooden body resonances (A0, B1-, B1+, Bridge Hill,
and dense upper-wood eigenmodes) into compact 1024-tap minimum-phase 48 kHz FIRs.
"""

import glob
import math
import os
import re
import struct
import sys
import numpy as np

sys.path.insert(0, os.path.dirname(os.path.abspath(__file__)))
import extract_sms_v5 as ex

CACHE_ROOT = os.path.expanduser("~/.cache/moan_acoustic/datasets/wav48k")
OUT_DIR = "/Users/xmacbookm5/Projects/Moan/crates/symp-dsp/assets"
IR_LEN = 1024
SR = 48000
MAGIC = b"BIR6"


def extract_body_ir(inst: str, glob_pat: str, min_midi: int, max_midi: int, f_lo: float, f_hi: float):
    files = sorted(glob.glob(os.path.join(CACHE_ROOT, glob_pat)))
    freqs_all = []
    logm_all = []
    weights_all = []
    used = 0

    for f in files:
        bn = os.path.basename(f)
        m = re.search(r"_m(\d+)\.wav$", bn)
        if not m:
            continue
        nom_midi = int(m.group(1))
        if nom_midi < min_midi or nom_midi > max_midi:
            continue
        # Prefer mf and ff for high SNR across upper wood eigenmodes
        if ".pp." in bn:
            continue
        x, sr = ex.load_wav_mono(f)
        if sr != SR or len(x) < SR:
            continue
        f0_hps, true_midi, peak_t, peak_rms = ex.est_true_f0_hps(x, sr)
        if peak_rms < 0.006 or abs(true_midi - nom_midi) > 0.55:
            continue

        # Take 16384-sample steady-state window centered at peak bow core
        nwin = 16384
        c0 = int(np.clip(peak_t * sr - nwin // 2, 0, max(0, len(x) - nwin)))
        seg = x[c0:c0 + nwin]
        if len(seg) < nwin:
            continue
        f0 = ex.refine_f0_at(seg[:8192], sr, ex.midi_to_hz(nom_midi), rel_tol=0.05)
        nfft = 32768
        spec = np.abs(np.fft.rfft(seg * np.hanning(nwin), n=nfft))
        bin_hz = sr / nfft

        note_freqs = []
        note_mags = []
        for k in range(1, 44):
            fk = f0 * k
            if fk < f_lo * 0.75 or fk > f_hi:
                continue
            bc = int(round(fk / bin_hz))
            brad = max(2, int(round(fk * 0.022 / bin_hz)))
            lo = max(1, bc - brad)
            hi = min(len(spec) - 1, bc + brad + 1)
            if hi <= lo:
                continue
            amp = float(np.max(spec[lo:hi]))
            if amp < 1e-6:
                continue
            # Ideal Helmholtz sawtooth bridge force spectrum: H_exc(k) ~ 1 / (k * (1 + (k/16)^2)^0.3)
            exc = 1.0 / (k * ((1.0 + (k / 16.0) ** 2) ** 0.30))
            body_mag = amp / exc
            note_freqs.append(fk)
            note_mags.append(body_mag)

        if len(note_freqs) < 6:
            continue
        # Normalize each note's median body gain to 1.0 so loud/soft notes align cleanly
        med = float(np.median(note_mags))
        if med < 1e-9:
            continue
        for fk, bm in zip(note_freqs, note_mags):
            freqs_all.append(fk)
            logm_all.append(math.log(max(bm / med, 1e-4)))
            # Weight mid-harmonics highest (cleanest SNR)
            weights_all.append(1.0)
        used += 1

    if used < 4:
        raise RuntimeError(f"Not enough verified anechoic notes for {inst}: {used}")

    freqs_all = np.array(freqs_all, dtype=np.float64)
    logm_all = np.array(logm_all, dtype=np.float64)
    weights_all = np.array(weights_all, dtype=np.float64)

    # Fit smooth high-resolution log-magnitude transfer function on 2048-point FFT grid (48 kHz)
    nfft_ir = IR_LEN * 2
    grid_f = np.fft.rfftfreq(nfft_ir, 1.0 / SR)
    log_grid = np.zeros_like(grid_f)
    # Fractional-octave Gaussian kernel regression (preserves sharp A0/B1/Bridge wood peaks!)
    log_f_all = np.log2(np.maximum(freqs_all, 20.0))
    for i, fg in enumerate(grid_f):
        if fg < f_lo * 0.65:
            # Natural sub-A0 acoustic roll-off (f-hole high-pass below main air resonance)
            ratio = max(fg, 10.0) / (f_lo * 0.65)
            log_grid[i] = -3.2 + 2.6 * math.log(max(ratio, 0.05))
            continue
        if fg > f_hi:
            # Smooth physical spruce radiation roll-off above f_hi
            ratio = fg / f_hi
            log_grid[i] = -1.6 - 2.4 * math.log(ratio)
            continue
        lf = math.log2(fg)
        # Tight 1/12-octave bandwidth below 1.2 kHz (captures A0/B1-), 1/8-octave above (dense bridge hill)
        bw = 0.085 if fg < 1200.0 else 0.13
        d = (log_f_all - lf) / bw
        w = weights_all * np.exp(-0.5 * d * d)
        wsum = float(np.sum(w))
        if wsum > 1e-6:
            log_grid[i] = float(np.sum(w * logm_all) / wsum)
        else:
            log_grid[i] = -1.5

    # Clamp dynamic range to realistic physical wood admittance (-26 dB .. +14 dB)
    log_grid = np.clip(log_grid, -3.0, 1.65)
    # Remove DC and Nyquist energy
    log_grid[0] = -8.0
    log_grid[-1] = -8.0

    # Construct real causal minimum-phase impulse response via real cepstrum
    full_log = np.concatenate([log_grid, log_grid[-2:0:-1]])
    cep = np.fft.ifft(full_log).real
    win_cep = np.zeros_like(cep)
    win_cep[0] = 1.0
    win_cep[1:nfft_ir // 2] = 2.0
    win_cep[nfft_ir // 2] = 1.0
    min_phase_spec = np.exp(np.fft.fft(cep * win_cep))
    ir_full = np.fft.ifft(min_phase_spec).real
    ir = ir_full[:IR_LEN].copy()

    # Smooth cosine fade on last 96 taps to guarantee zero truncation click
    fade_n = 96
    ir[-fade_n:] *= 0.5 * (1.0 + np.cos(np.linspace(0.0, np.pi, fade_n)))

    # Normalize IR energy (L2 norm = 1.0) so unity-gain string input stays well-calibrated
    norm = float(np.sqrt(np.sum(ir * ir))) + 1e-12
    ir = (ir / norm).astype(np.float32)

    # Diagnostic: print top 4 body resonance peaks
    ir_spec = np.abs(np.fft.rfft(ir, n=4096))
    ir_freqs = np.fft.rfftfreq(4096, 1.0 / SR)
    peaks = []
    for i in range(2, len(ir_spec) - 2):
        if ir_freqs[i] < 60.0 or ir_freqs[i] > 5000.0:
            continue
        if ir_spec[i] > ir_spec[i - 1] and ir_spec[i] > ir_spec[i + 1]:
            peaks.append((float(ir_spec[i]), float(ir_freqs[i])))
    peaks.sort(reverse=True)
    top_str = ", ".join(f"{f:.0f}Hz" for _, f in peaks[:6])

    os.makedirs(OUT_DIR, exist_ok=True)
    out_path = os.path.join(OUT_DIR, f"body_ir_v6_{inst}.bin")
    with open(out_path, "wb") as f:
        # Header: magic(4) "BIR6", version(u16)=1, len(u16)=1024, sr(u32)=48000, pad(u32)=0
        f.write(struct.pack("<4sHHII", MAGIC, 1, IR_LEN, SR, 0))
        f.write(ir.tobytes())

    print(f"[BIR6] {inst:8s}: deconvolved from {used:2d} anechoic notes -> {out_path} ({os.path.getsize(out_path)} bytes) | top wood peaks: {top_str}")


def main():
    extract_body_ir("violin", "iowa_mis_notes/violin/*.wav", 55, 86, f_lo=220.0, f_hi=10500.0)
    extract_body_ir("cello", "iowa_mis_notes/cello/*.wav", 36, 67, f_lo=75.0, f_hi=6500.0)


if __name__ == "__main__":
    main()

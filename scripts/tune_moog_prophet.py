#!/usr/bin/env python3
"""SYMP Acoustic Calibration & Voicing Audit Driver.

Runs the pure-Rust calibration examples for:
  - SympMonoDEngine    (Moog Model D)
  - SympPoly5ProEngine (Prophet-5/6 Pro, 512 presets)
  - SympHalcyonEngine  (Roland JX-8P)
  - Fm6ProEngine       (HexaFM 6 / DX7, 64 presets)

Measures:
  1. RMS & peak loudness distributions (dBFS, silent/hot counts)
  2. Spectral centroid (Hz) overall and by category
  3. High-note sawtooth aliasing floor (harmonic-to-aliasing SNR & worst spur in dB)
  4. Filter cutoff & resonance tracking (centroid curve, resonant peak Hz, prominence dB, passband droop)

Usage:
  python3 scripts/tune_moog_prophet.py [--json-out /path/to/report.json]
"""
import argparse
import json
import os
import statistics
import subprocess
import sys
from collections import defaultdict
from pathlib import Path


REPO_ROOT = Path(__file__).resolve().parent.parent


def run_example(pkg: str, example: str, target_dir: str) -> dict:
    env = os.environ.copy()
    env["CARGO_TARGET_DIR"] = target_dir
    cmd = [
        "cargo", "run", "-q", "-p", pkg, "--release", "--example", example
    ]
    res = subprocess.run(
        cmd, cwd=REPO_ROOT, env=env, capture_output=True, text=True, check=True
    )
    return json.loads(res.stdout.strip())


def summarize_presets(name: str, presets: list[dict]) -> dict:
    rms_vals = [p["rms_dbfs"] for p in presets if p["rms_dbfs"] > -120.0]
    pk_vals = [p["peak_dbfs"] for p in presets if p["peak_dbfs"] > -120.0]
    cent_vals = [p["centroid_hz"] for p in presets if p["rms_dbfs"] > -120.0]
    silent = [p["name"] for p in presets if p["rms_dbfs"] <= -70.0]
    hot = [f"{p['name']} ({p['peak_lin']:.2f})" for p in presets if p["peak_lin"] > 1.05]

    by_cat = defaultdict(list)
    for p in presets:
        if p["rms_dbfs"] > -120.0:
            by_cat[p["category"]].append(p)

    cat_summary = {}
    for cat, items in sorted(by_cat.items()):
        cat_summary[cat] = {
            "count": len(items),
            "median_rms_dbfs": round(statistics.median(x["rms_dbfs"] for x in items), 2),
            "median_centroid_hz": round(statistics.median(x["centroid_hz"] for x in items), 1),
        }

    s = {
        "count": len(presets),
        "silent_count": len(silent),
        "silent_sample": silent[:10],
        "hot_over_1_05_count": len(hot),
        "hot_sample": hot[:10],
        "rms_dbfs": {
            "min": round(min(rms_vals), 2) if rms_vals else -180.0,
            "median": round(statistics.median(rms_vals), 2) if rms_vals else -180.0,
            "max": round(max(rms_vals), 2) if rms_vals else -180.0,
        },
        "peak_dbfs": {
            "min": round(min(pk_vals), 2) if pk_vals else -180.0,
            "median": round(statistics.median(pk_vals), 2) if pk_vals else -180.0,
            "max": round(max(pk_vals), 2) if pk_vals else -180.0,
        },
        "centroid_hz": {
            "min": round(min(cent_vals), 1) if cent_vals else 0.0,
            "median": round(statistics.median(cent_vals), 1) if cent_vals else 0.0,
            "max": round(max(cent_vals), 1) if cent_vals else 0.0,
        },
        "by_category": cat_summary,
    }

    print(f"\n=== {name} ({s['count']} presets) ===")
    print(
        f"  RMS dBFS:    min={s['rms_dbfs']['min']:.2f}  med={s['rms_dbfs']['median']:.2f}  max={s['rms_dbfs']['max']:.2f}"
    )
    print(
        f"  Peak dBFS:   min={s['peak_dbfs']['min']:.2f}  med={s['peak_dbfs']['median']:.2f}  max={s['peak_dbfs']['max']:.2f}"
    )
    print(
        f"  Centroid Hz: min={s['centroid_hz']['min']:.1f}  med={s['centroid_hz']['median']:.1f}  max={s['centroid_hz']['max']:.1f}"
    )
    print(f"  Silent (<-70 dBFS): {s['silent_count']} {s['silent_sample']}")
    print(f"  Hot (>1.05 lin):    {s['hot_over_1_05_count']} {s['hot_sample']}")
    return s


def print_aliasing(name: str, rows: list[dict]):
    print(f"  Aliasing floor ({name}, clean sawtooth, wide-open filter):")
    for r in rows:
        print(
            f"    MIDI {r['midi']} ({r['f0_hz']:.1f} Hz): SNR={r['aliasing_snr_db']:.1f} dB, "
            f"max_spur={r['max_spur_db']:.1f} dB, centroid={r['centroid_hz']:.1f} Hz, RMS={r['rms_dbfs']:.1f} dBFS"
        )


def print_filter_sweep(name: str, rows: list[dict]):
    print(f"  Filter cutoff/resonance sweep ({name}, A2=110 Hz saw):")
    grouped = defaultdict(list)
    for r in rows:
        fv = r.get("filter_version", 0)
        grouped[fv].append(r)
    for fv, items in sorted(grouped.items()):
        if len(grouped) > 1:
            print(f"    [FilterVersion={fv}]")
        by_cut = defaultdict(list)
        for it in items:
            by_cut[it["cutoff_param"]].append(it)
        for cut, citems in sorted(by_cut.items()):
            citems.sort(key=lambda x: x["res_param"])
            rms0 = citems[0]["rms_dbfs"]
            rms_hi = citems[-1]["rms_dbfs"]
            droop = rms_hi - rms0
            pk_hi = citems[-1]["peak_hz"]
            prom_hi = citems[-1]["prominence_db"]
            cent0 = citems[0]["centroid_hz"]
            print(
                f"      cut={cut:6.1f} | res=0 centroid={cent0:6.1f}Hz RMS={rms0:6.2f}dB | "
                f"res={citems[-1]['res_param']:5.2f} peak={pk_hi:6.1f}Hz (+{prom_hi:4.1f}dB) droop={droop:+5.2f}dB"
            )


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--target-dir", default="/tmp/synth-tuner")
    ap.add_argument("--json-out", default="")
    args = ap.parse_args()

    dsp = run_example("symp-dsp", "synth_calibration_audit", args.target_dir)
    hal = run_example("symp-halcyon", "halcyon_calibration_audit", args.target_dir)

    report = {}
    report["monod"] = summarize_presets("SYMP Mono-D (Moog Model D)", dsp["monod"]["presets"])
    print_aliasing("Mono-D", dsp["monod"]["aliasing"])
    print_filter_sweep("Mono-D", dsp["monod"]["filter_sweep"])
    report["monod"]["aliasing"] = dsp["monod"]["aliasing"]
    report["monod"]["filter_sweep"] = dsp["monod"]["filter_sweep"]

    report["poly5_pro"] = summarize_presets("SYMP Poly-5 Pro (Prophet-5/6)", dsp["poly5_pro"]["presets"])
    print_aliasing("Poly-5 Pro", dsp["poly5_pro"]["aliasing"])
    print_filter_sweep("Poly-5 Pro", dsp["poly5_pro"]["filter_sweep"])
    report["poly5_pro"]["aliasing"] = dsp["poly5_pro"]["aliasing"]
    report["poly5_pro"]["filter_sweep"] = dsp["poly5_pro"]["filter_sweep"]

    report["halcyon"] = summarize_presets("SYMP Halcyon (JX-8P)", hal["halcyon"]["presets"])
    print_aliasing("Halcyon", hal["halcyon"]["aliasing"])
    print_filter_sweep("Halcyon", hal["halcyon"]["filter_sweep"])
    report["halcyon"]["aliasing"] = hal["halcyon"]["aliasing"]
    report["halcyon"]["filter_sweep"] = hal["halcyon"]["filter_sweep"]

    report["fm6_pro"] = summarize_presets("SYMP HexaFM 6 (DX7)", dsp["fm6_pro"]["presets"])

    if args.json_out:
        Path(args.json_out).write_text(json.dumps(report, indent=2) + "\n")
        print(f"\nWrote JSON summary to {args.json_out}")


if __name__ == "__main__":
    main()

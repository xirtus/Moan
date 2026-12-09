#!/usr/bin/env python3
# SPDX-License-Identifier: GPL-3.0-only
"""
Clean-room acoustic dataset fetcher, license verifier, and deterministic 80/20 splitter
for Moan SYMP V4 acoustic calibration and evaluation.

All audio files are cached strictly outside the git repository (default:
~/.cache/moan_acoustic/datasets/) and converted to canonical 48 kHz 16-bit mono PCM WAV
under <cache_dir>/wav48k/ so downstream Python extraction and Rust calibration harnesses
consume a uniform clean-room reference format. Zero raw audio is ever committed to git.
"""

from __future__ import annotations

import argparse
from concurrent.futures import ThreadPoolExecutor, as_completed
import hashlib
import json
import os
import re
import shutil
import struct
import subprocess
import sys
import threading
import zipfile
import zlib
from dataclasses import dataclass, asdict
from pathlib import Path
from typing import Dict, List, Optional, Tuple
from urllib.parse import quote, urljoin

import numpy as np
import requests
import soundfile as sf


MIN_FREE_GIB = 4.0

# Explicit commercial-compatible license registry for GPL-3.0-only clean-room derivation.
APPROVED_LICENSES = {
    "CC0-1.0": {
        "spdx": "CC0-1.0",
        "commercial_ok": True,
        "gpl3_compatible": True,
        "notes": "Public Domain Dedication (CC0 1.0 Universal)",
    },
    "CC-BY-3.0": {
        "spdx": "CC-BY-3.0",
        "commercial_ok": True,
        "gpl3_compatible": True,
        "notes": "Creative Commons Attribution 3.0; requires attribution in SYMP_THIRD_PARTY_NOTICES.md",
    },
    "CC-BY-4.0": {
        "spdx": "CC-BY-4.0",
        "commercial_ok": True,
        "gpl3_compatible": True,
        "notes": "Creative Commons Attribution 4.0; requires attribution in SYMP_THIRD_PARTY_NOTICES.md",
    },
    "CC-BY-SA-4.0": {
        "spdx": "CC-BY-SA-4.0",
        "commercial_ok": True,
        "gpl3_compatible": True,
        "notes": "Creative Commons Attribution-ShareAlike 4.0 (one-way GPL-3.0 compatible); requires attribution + ShareAlike notice",
    },
    "Iowa-MIS-Unrestricted": {
        "spdx": "Unrestricted-Free-Use",
        "commercial_ok": True,
        "gpl3_compatible": True,
        "notes": "University of Iowa MIS: 'may be downloaded and used for any projects, without restrictions'",
    },
    "Philharmonia-MathParams-Only": {
        "spdx": "Philharmonia-Samples-Terms",
        "commercial_ok": True,
        "gpl3_compatible": True,
        "notes": "Philharmonia Sound Samples: free commercial/non-commercial use; prohibits redistributing raw samples as-is. Extracting mathematical DSP tables with zero raw audio shipped complies.",
    },
}

EXCLUDED_SOURCES = [
    {
        "source_id": "urmp",
        "name": "URMP (University of Rochester Multi-Modal Music Performance)",
        "url": "https://labsites.rochester.edu/air/projects/URMP.html",
        "status": "EXCLUDED",
        "reason": "Website carries only copyright notice without explicit commercial-compatible open license text.",
    }
]

NOTE_TO_SEMI = {
    "C": 0, "C#": 1, "CS": 1, "DB": 1,
    "D": 2, "D#": 3, "DS": 3, "EB": 3,
    "E": 4, "FB": 4, "E#": 5,
    "F": 5, "F#": 6, "FS": 6, "GB": 6,
    "G": 7, "G#": 8, "GS": 8, "AB": 8,
    "A": 9, "A#": 10, "AS": 10, "BB": 10,
    "B": 11, "CB": 11, "B#": 0,
}


def note_name_to_midi(name: str) -> Optional[int]:
    m = re.match(r"^([A-Ga-g])([#bBsS]?)(-?\d+)$", name.strip())
    if not m:
        return None
    letter = m.group(1).upper()
    acc = m.group(2).upper()
    if acc == "S":
        acc = "#"
    octave = int(m.group(3))
    key = letter + acc
    if key not in NOTE_TO_SEMI:
        return None
    return (octave + 1) * 12 + NOTE_TO_SEMI[key]


def midi_to_hz(midi: float) -> float:
    return 440.0 * (2.0 ** ((midi - 69.0) / 12.0))


def hz_to_midi(hz: float) -> float:
    return 69.0 + 12.0 * np.log2(max(hz, 1e-3) / 440.0)


def check_disk_space(path: Path, min_gib: float = MIN_FREE_GIB) -> float:
    path.mkdir(parents=True, exist_ok=True)
    usage = shutil.disk_usage(path)
    free_gib = usage.free / (1024.0 ** 3)
    if free_gib < min_gib:
        raise RuntimeError(
            f"Insufficient free disk space at {path}: {free_gib:.2f} GiB free < {min_gib:.2f} GiB required."
        )
    return free_gib


def sha256_file(path: Path) -> str:
    h = hashlib.sha256()
    with path.open("rb") as f:
        while chunk := f.read(1 << 20):
            h.update(chunk)
    return h.hexdigest()


def verify_upstream_licenses(session: requests.Session) -> Dict[str, dict]:
    """Fetch upstream license/terms pages and assert clean-room commercial compatibility."""
    verified: Dict[str, dict] = {}

    # 1. University of Iowa MIS
    r = session.get("https://theremin.music.uiowa.edu/mis.html", timeout=20)
    r.raise_for_status()
    assert "without restrictions" in r.text.lower(), "Iowa MIS unrestricted clause missing!"
    verified["iowa_mis"] = {
        "license_key": "Iowa-MIS-Unrestricted",
        "url": "https://theremin.music.uiowa.edu/mis.html",
        "verified": True,
        **APPROVED_LICENSES["Iowa-MIS-Unrestricted"],
    }

    # 2. VCSL (CC0-1.0)
    r = session.get("https://raw.githubusercontent.com/sgossner/VCSL/master/LICENSE", timeout=20)
    r.raise_for_status()
    assert "CC0 1.0" in r.text, "VCSL CC0-1.0 license check failed!"
    verified["vcsl"] = {
        "license_key": "CC0-1.0",
        "url": "https://github.com/sgossner/VCSL",
        "verified": True,
        **APPROVED_LICENSES["CC0-1.0"],
    }

    # 3. VSCO-2-CE (CC0-1.0)
    r = session.get("https://raw.githubusercontent.com/sgossner/VSCO-2-CE/master/LICENSE", timeout=20)
    r.raise_for_status()
    assert "CC0 1.0" in r.text, "VSCO-2-CE CC0-1.0 license check failed!"
    verified["vsco2_ce"] = {
        "license_key": "CC0-1.0",
        "url": "https://github.com/sgossner/VSCO-2-CE",
        "verified": True,
        **APPROVED_LICENSES["CC0-1.0"],
    }

    # 4. MTG Solo Saxophones (CC-BY-4.0)
    r = session.get("https://raw.githubusercontent.com/sfzinstruments/MTG.SoloSax/master/README.md", timeout=20)
    r.raise_for_status()
    assert "creativecommons.org/licenses/by/4.0" in r.text.lower(), "MTG.SoloSax CC-BY-4.0 check failed!"
    verified["mtg_solo_sax"] = {
        "license_key": "CC-BY-4.0",
        "url": "https://github.com/sfzinstruments/MTG.SoloSax",
        "verified": True,
        **APPROVED_LICENSES["CC-BY-4.0"],
    }

    # 5. Philharmonia Sound Samples
    r = session.get("https://philharmonia.co.uk/resources/sound-samples/", timeout=20)
    r.raise_for_status()
    txt = r.text.lower()
    assert "free" in txt and "commercial" in txt, "Philharmonia terms check failed!"
    verified["philharmonia"] = {
        "license_key": "Philharmonia-MathParams-Only",
        "url": "https://philharmonia.co.uk/resources/sound-samples/",
        "verified": True,
        **APPROVED_LICENSES["Philharmonia-MathParams-Only"],
    }

    # 6. The Spheres Dataset (Zenodo 17347681, CC-BY-SA-4.0)
    r = session.get("https://zenodo.org/api/records/17347681", timeout=20)
    r.raise_for_status()
    lic_id = r.json().get("metadata", {}).get("license", {}).get("id", "").lower()
    assert lic_id == "cc-by-sa-4.0", f"Unexpected The Spheres license: {lic_id}"
    verified["the_spheres"] = {
        "license_key": "CC-BY-SA-4.0",
        "url": "https://zenodo.org/records/17347681",
        "verified": True,
        **APPROVED_LICENSES["CC-BY-SA-4.0"],
    }

    # 7. Confirm URMP stays excluded
    r_urmp = session.get("https://labsites.rochester.edu/air/projects/URMP.html", timeout=20)
    if r_urmp.ok and not any(tok in r_urmp.text.lower() for tok in ["cc0", "cc-by", "creative commons", "mit license", "gpl"]):
        EXCLUDED_SOURCES[0]["verified_absent_open_license"] = True

    return verified


_THREAD_LOCAL = threading.local()


def _get_session() -> requests.Session:
    s = getattr(_THREAD_LOCAL, "session", None)
    if s is None:
        s = requests.Session()
        s.headers.update({"User-Agent": "MoanSYMP-CleanRoomBuilder/1.0 (+GPL-3.0-only)"})
        _THREAD_LOCAL.session = s
    return s


def download_file(session: Optional[requests.Session], url: str, dest: Path) -> Path:
    dest.parent.mkdir(parents=True, exist_ok=True)
    if dest.exists() and dest.stat().st_size > 0:
        return dest
    sess = session or _get_session()
    r = sess.get(url, timeout=60)
    r.raise_for_status()
    tmp = dest.with_suffix(dest.suffix + f".{threading.get_ident()}.tmp")
    tmp.write_bytes(r.content)
    tmp.replace(dest)
    return dest


def convert_to_wav48k(src_path: Path, dst_wav: Path) -> Tuple[float, int]:
    """Decode any audio (AIFF/FLAC/MP3/WAV) into canonical 48 kHz mono 16-bit PCM WAV."""
    dst_wav.parent.mkdir(parents=True, exist_ok=True)
    if dst_wav.exists() and dst_wav.stat().st_size > 44:
        info = sf.info(dst_wav)
        return float(info.duration), int(info.frames)

    # Try soundfile first; fall back to ffmpeg for MP3 / edge AIFF encodings
    try:
        data, sr = sf.read(src_path, dtype="float32", always_2d=True)
        mono = np.mean(data, axis=1)
        if sr != 48000:
            import librosa
            mono = librosa.resample(mono, orig_sr=sr, target_sr=48000)
        # Normalize peak only if clipping; preserve relative SPL otherwise!
        peak = float(np.max(np.abs(mono))) if len(mono) else 0.0
        if peak > 0.99:
            mono = mono * (0.98 / peak)
        sf.write(dst_wav, mono, 48000, subtype="PCM_16")
        return float(len(mono) / 48000.0), int(len(mono))
    except Exception:
        cmd = [
            "ffmpeg", "-y", "-v", "error",
            "-i", str(src_path),
            "-ac", "1", "-ar", "48000", "-sample_fmt", "s16",
            str(dst_wav),
        ]
        subprocess.run(cmd, check=True)
        info = sf.info(dst_wav)
        return float(info.duration), int(info.frames)


def estimate_f0_and_rms(wav_path: Path, expected_midi: Optional[int] = None) -> Tuple[float, float, float]:
    """Return (f0_hz, rms_db, duration_s) from canonical 48k WAV."""
    y, sr = sf.read(wav_path, dtype="float32")
    dur = len(y) / sr
    if len(y) < 1024:
        return (midi_to_hz(expected_midi) if expected_midi else 0.0), -120.0, dur

    # Compute RMS on active region (> -40 dB below peak)
    frame = 2048
    hop = 512
    rms_frames = np.array([
        np.sqrt(np.mean(y[i:i + frame] ** 2) + 1e-12)
        for i in range(0, max(1, len(y) - frame), hop)
    ])
    peak_rms = float(np.max(rms_frames)) if len(rms_frames) else 1e-6
    active_rms = rms_frames[rms_frames >= peak_rms * 0.2]
    rms_val = float(np.mean(active_rms)) if len(active_rms) else peak_rms
    rms_db = float(20.0 * np.log10(max(rms_val, 1e-6)))

    if expected_midi is not None:
        # Refine f0 around expected_midi using YIN in tight window
        import librosa
        f_exp = midi_to_hz(expected_midi)
        # Pick steady center window
        mid_idx = int(np.argmax(rms_frames)) * hop
        seg_start = max(0, mid_idx)
        seg = y[seg_start : min(len(y), seg_start + sr)]
        if len(seg) >= 2048:
            f0_seq = librosa.yin(
                seg,
                fmin=max(25.0, f_exp * 0.85),
                fmax=min(6000.0, f_exp * 1.18),
                sr=sr,
                frame_length=4096 if f_exp < 150 else 2048,
            )
            f0_med = float(np.median(f0_seq[np.isfinite(f0_seq)]))
            return f0_med, rms_db, dur
        return f_exp, rms_db, dur

    import librosa
    f0_seq = librosa.yin(y[: min(len(y), 2 * sr)], fmin=50.0, fmax=2500.0, sr=sr, frame_length=2048)
    valid = f0_seq[np.isfinite(f0_seq)]
    return (float(np.median(valid)) if len(valid) else 0.0), rms_db, dur


def fetch_iowa_mis_items(session: requests.Session, cache_dir: Path) -> List[dict]:
    """Fetch curated matched pp/mf/ff grids from University of Iowa MIS for Violin, Cello, Trumpet, Piano."""
    records: List[dict] = []

    def scrape_links(page_url: str, pattern: str) -> List[str]:
        html = session.get(page_url, timeout=20).text
        links = re.findall(r'href="([^"]+\.aiff?)"', html, flags=re.I)
        rx = re.compile(pattern, flags=re.I)
        return [urljoin(page_url, link.replace(" ", "%20")) for link in links if rx.search(link)]

    # 1. Solo Violin (2014 single notes, pp/mf/ff matched across G, D, A, E strings)
    vln_links = scrape_links(
        "https://theremin.music.uiowa.edu/MIS-Pitches-2012/MISViolin2012.html",
        r"Violin\.arco\.(pp|mf|ff)\.sul[GDAE]\.[A-G][b#]?[3-7]\.stereo\.aif$",
    )
    vln_wanted = {
        "G3", "A3", "B3", "C4", "D4", "E4", "G4", "A4", "B4", "C5", "D5", "E5", "G5", "A5", "C6", "E6"
    }
    seen_vln = set()
    for url in vln_links:
        fname = url.split("/")[-1]
        m = re.match(r"Violin\.arco\.(pp|mf|ff)\.(sul[GDAE])\.([A-G][b#]?\d)\.stereo\.aif", fname)
        if not m:
            continue
        dyn, string_id, note = m.groups()
        if note not in vln_wanted or (dyn, note) in seen_vln:
            continue
        seen_vln.add((dyn, note))
        midi = note_name_to_midi(note)
        records.append({
            "instrument": "violin",
            "source_id": "iowa_mis",
            "license_key": "Iowa-MIS-Unrestricted",
            "url": url,
            "raw_rel": f"iowa_mis/violin/{fname}",
            "midi": midi,
            "note": note,
            "dynamic": dyn,
            "articulation": f"arco_{string_id}",
            "is_phrase": False,
        })

    # 2. Solo Cello (2014 single notes, pp/mf/ff matched across C, G, D, A strings)
    cel_links = scrape_links(
        "https://theremin.music.uiowa.edu/MIS-Pitches-2012/MISCello2012.html",
        r"Cello\.arco\.(pp|mf|ff)\.sul[CGDA]\.[A-G][b#]?[2-5]\.stereo\.aif$",
    )
    cel_wanted = {"C2", "D2", "E2", "G2", "A2", "C3", "D3", "F3", "G3", "A3", "C4", "D4", "E4", "G4", "A4"}
    seen_cel = set()
    for url in cel_links:
        fname = url.split("/")[-1]
        m = re.match(r"Cello\.arco\.(pp|mf|ff)\.(sul[CGDA])\.([A-G][b#]?\d)\.stereo\.aif", fname)
        if not m:
            continue
        dyn, string_id, note = m.groups()
        if note not in cel_wanted or (dyn, note) in seen_cel:
            continue
        seen_cel.add((dyn, note))
        records.append({
            "instrument": "cello",
            "source_id": "iowa_mis",
            "license_key": "Iowa-MIS-Unrestricted",
            "url": url,
            "raw_rel": f"iowa_mis/cello/{fname}",
            "midi": note_name_to_midi(note),
            "note": note,
            "dynamic": dyn,
            "articulation": f"arco_{string_id}",
            "is_phrase": False,
        })

    # 3. Concert Bb Trumpet (2014 single notes, vib + novib, pp/mf/ff matched)
    tpt_links = scrape_links(
        "https://theremin.music.uiowa.edu/MIS-Pitches-2012/MISBbTrumpet2012.html",
        r"Trumpet\.(vib|novib)\.(pp|mf|ff)\.[A-G][b#]?[3-6]\.stereo\.aif$",
    )
    tpt_wanted = {"E3", "G3", "A3", "Bb3", "C4", "D4", "E4", "F4", "G4", "A4", "Bb4", "C5", "D5", "E5", "G5", "A5", "C6"}
    seen_tpt = set()
    for url in tpt_links:
        fname = url.split("/")[-1]
        m = re.match(r"Trumpet\.(vib|novib)\.(pp|mf|ff)\.([A-G][b#]?\d)\.stereo\.aif", fname)
        if not m:
            continue
        art, dyn, note = m.groups()
        if note not in tpt_wanted or (art, dyn, note) in seen_tpt:
            continue
        # Prefer novib + vib (keep novib for clean IR & vib for realistic expression)
        seen_tpt.add((art, dyn, note))
        records.append({
            "instrument": "trumpet",
            "source_id": "iowa_mis",
            "license_key": "Iowa-MIS-Unrestricted",
            "url": url,
            "raw_rel": f"iowa_mis/trumpet/{fname}",
            "midi": note_name_to_midi(note),
            "note": note,
            "dynamic": dyn,
            "articulation": art,
            "is_phrase": False,
        })

    # 4. Concert Grand Piano (88 keys subset, pp/mf/ff fixed mic gain)
    pno_links = scrape_links(
        "https://theremin.music.uiowa.edu/MISpiano.html",
        r"Piano\.(pp|mf|ff)\.[A-G][b#]?[0-8]\.aiff$",
    )
    pno_wanted = {
        "A0", "C1", "F1", "A1", "C2", "E2", "G2", "C3", "Eb3", "G3", "B3",
        "C4", "E4", "G4", "Bb4", "C5", "E5", "G5", "C6", "F6", "A6", "C7"
    }
    seen_pno = set()
    for url in pno_links:
        fname = url.split("/")[-1]
        m = re.match(r"Piano\.(pp|mf|ff)\.([A-G][b#]?\d)\.aiff", fname)
        if not m:
            continue
        dyn, note = m.groups()
        if note not in pno_wanted or (dyn, note) in seen_pno:
            continue
        seen_pno.add((dyn, note))
        records.append({
            "instrument": "piano",
            "source_id": "iowa_mis",
            "license_key": "Iowa-MIS-Unrestricted",
            "url": url,
            "raw_rel": f"iowa_mis/piano/{fname}",
            "midi": note_name_to_midi(note),
            "note": note,
            "dynamic": dyn,
            "articulation": "hammer",
            "is_phrase": False,
        })

    return records


def fetch_mtg_tenor_sax_items(session: requests.Session) -> List[dict]:
    """Fetch MTG Solo Saxophones (CC-BY-4.0) Tenor Saxophone chromatic Ab2..E5 at piano & forte."""
    records: List[dict] = []
    base_raw = "https://raw.githubusercontent.com/sfzinstruments/MTG.SoloSax/master/MTG%20Solo%20Saxophones"

    for dyn_code, dyn_label in [("p", "pp"), ("f", "ff")]:
        sfz_txt = session.get(f"{base_raw}/Data/ten_{dyn_code}_rr1.txt", timeout=20).text
        for line in sfz_txt.splitlines():
            m_key = re.search(r"key=(\d+)", line)
            m_smp = re.search(r"sample=(ten_[pf]_\d+)", line)
            if not m_key or not m_smp:
                continue
            midi = int(m_key.group(1))
            stem = m_smp.group(1)
            fname = f"{stem}.flac"
            url = f"{base_raw}/Samples/{fname}"
            records.append({
                "instrument": "tenor_sax",
                "source_id": "mtg_solo_sax",
                "license_key": "CC-BY-4.0",
                "url": url,
                "raw_rel": f"mtg_solo_sax/tenor_sax/{fname}",
                "midi": midi,
                "note": f"MIDI{midi}",
                "dynamic": dyn_label,
                "articulation": "sustained",
                "is_phrase": False,
            })
    return records


def fetch_vcsl_tenor_sax_items(session: requests.Session) -> List[dict]:
    """Fetch VCSL (CC0-1.0) Tenor Saxophone non-vibrato/vibrato/staccato across Bb1..C5."""
    records: List[dict] = []
    tree_url = "https://api.github.com/repos/sgossner/VCSL/git/trees/master?recursive=1"
    tree = session.get(tree_url, timeout=30).json().get("tree", [])
    for item in tree:
        path = item.get("path", "")
        if not path.startswith("Aerophones/Reed Aerophones/Tenor Saxophone/") or not path.endswith(".wav"):
            continue
        fname = path.split("/")[-1]
        # Only select representative rr1 / var1..2 to stay compact while covering full register
        if not ("_rr1.wav" in fname or "_var1.wav" in fname or "_var2.wav" in fname):
            continue
        m_note = re.search(r"_([A-G]#?\d)_", fname)
        if not m_note:
            continue
        note = m_note.group(1)
        midi = note_name_to_midi(note)
        if midi is None:
            continue
        if "_vl1_" in fname:
            dyn = "pp"
        elif "_vl2_" in fname:
            dyn = "mf"
        elif "_vl3_" in fname:
            dyn = "ff"
        else:
            dyn = "mf"
        art = "staccato" if "Staccato" in path else ("vibrato" if "Vibrato" in path else "non_vibrato")
        url = "https://raw.githubusercontent.com/sgossner/VCSL/master/" + quote(path)
        records.append({
            "instrument": "tenor_sax",
            "source_id": "vcsl",
            "license_key": "CC0-1.0",
            "url": url,
            "raw_rel": f"vcsl/tenor_sax/{fname}",
            "midi": midi,
            "note": note,
            "dynamic": dyn,
            "articulation": art,
            "is_phrase": False,
        })
    return records


def fetch_vsco2_items(session: requests.Session) -> List[dict]:
    """Fetch VSCO-2-CE (CC0-1.0) supplemental Solo Violin & Trumpet notes."""
    records: List[dict] = []
    tree = session.get("https://api.github.com/repos/sgossner/VSCO-2-CE/git/trees/master?recursive=1", timeout=30).json().get("tree", [])
    for item in tree:
        path = item.get("path", "")
        if not path.endswith(".wav"):
            continue
        inst = None
        if path.startswith("Strings/Solo Violin/"):
            inst = "violin"
        elif path.startswith("Brass/Trumpet/"):
            inst = "trumpet"
        else:
            continue
        fname = path.split("/")[-1]
        if "_rr2" in fname or "_rr3" in fname:
            continue
        m_note = re.search(r"_([A-G]#?\d)_", fname)
        if not m_note:
            continue
        note = m_note.group(1)
        midi = note_name_to_midi(note)
        if midi is None:
            continue
        dyn = "pp" if "_v1_" in fname else ("ff" if ("_v3_" in fname or "_v2_" in fname and "Trumpet" in path) else "mf")
        url = "https://raw.githubusercontent.com/sgossner/VSCO-2-CE/master/" + quote(path)
        records.append({
            "instrument": inst,
            "source_id": "vsco2_ce",
            "license_key": "CC0-1.0",
            "url": url,
            "raw_rel": f"vsco2_ce/{inst}/{fname}",
            "midi": midi,
            "note": note,
            "dynamic": dyn,
            "articulation": "sustained",
            "is_phrase": False,
        })
        # Cap VSCO supplemental at ~16 files per instrument
        if sum(1 for r in records if r["instrument"] == inst) >= 16:
            continue
    # Limit to 16 per instrument evenly spaced
    out = []
    for inst in ("violin", "trumpet"):
        sub = [r for r in records if r["instrument"] == inst]
        step = max(1, len(sub) // 16)
        out.extend(sub[::step][:16])
    return out


def fetch_philharmonia_items(session: requests.Session) -> List[dict]:
    """Fetch Philharmonia Sound Samples (math-params-only) Cello & Saxophone phrases + dynamics."""
    records: List[dict] = []
    tree = session.get(
        "https://api.github.com/repos/skratchdot/philharmonia-samples/git/trees/gh-pages?recursive=1",
        timeout=30,
    ).json().get("tree", [])

    def parse_dyn(name: str) -> str:
        if "pianissimo" in name or "_piano_" in name:
            return "pp"
        if "fortissimo" in name or "_forte_" in name:
            return "ff"
        return "mf"

    # Cello phrases + low/mid/high single notes
    cello_files = [x["path"] for x in tree if x["path"].startswith("audio/cello/") and x["path"].endswith(".mp3")]
    cello_phrases = [p for p in cello_files if "phrase" in p and ("legato" in p or "cresc" in p or "detache" in p)]
    cello_singles = [p for p in cello_files if "_1_" in p and ("pianissimo_arco-normal" in p or "fortissimo_arco-normal" in p)]
    for path in (cello_phrases[:14] + cello_singles[:14]):
        fname = path.split("/")[-1]
        m = re.match(r"cello_([A-Ga-g][sS]?\d)_", fname)
        midi = note_name_to_midi(m.group(1)) if m else None
        records.append({
            "instrument": "cello",
            "source_id": "philharmonia",
            "license_key": "Philharmonia-MathParams-Only",
            "url": "https://raw.githubusercontent.com/skratchdot/philharmonia-samples/gh-pages/" + quote(path),
            "raw_rel": f"philharmonia/cello/{fname}",
            "midi": midi,
            "note": m.group(1) if m else "phrase",
            "dynamic": parse_dyn(fname),
            "articulation": "phrase_legato" if "phrase" in fname else "arco_normal",
            "is_phrase": "phrase" in fname,
        })

    # Saxophone phrases + low-register D3..F4 notes
    sax_files = [x["path"] for x in tree if x["path"].startswith("audio/saxophone/") and x["path"].endswith(".mp3")]
    sax_phrases = [p for p in sax_files if "phrase" in p and ("legato" in p or "nonlegato" in p)]
    sax_low = [
        p for p in sax_files
        if any(f"_{n}_" in p for n in ("D3", "Ds3", "E3", "F3", "Fs3", "G3", "A3", "Bb3", "As3", "B3", "C4", "D4", "E4", "F4"))
        and ("_1_" in p or "_15_" in p)
        and ("pianissimo_normal" in p or "fortissimo_normal" in p)
    ]
    for path in (sax_phrases[:14] + sax_low[:18]):
        fname = path.split("/")[-1]
        m = re.match(r"saxophone_([A-Ga-g][sS]?\d)_", fname)
        midi = note_name_to_midi(m.group(1)) if m else None
        records.append({
            "instrument": "tenor_sax",
            "source_id": "philharmonia",
            "license_key": "Philharmonia-MathParams-Only",
            "url": "https://raw.githubusercontent.com/skratchdot/philharmonia-samples/gh-pages/" + quote(path),
            "raw_rel": f"philharmonia/saxophone/{fname}",
            "midi": midi,
            "note": m.group(1) if m else "phrase",
            "dynamic": parse_dyn(fname),
            "articulation": "phrase_legato" if "phrase" in fname else "normal",
            "is_phrase": "phrase" in fname,
        })

    return records


def fetch_iowa_pre2012_matched_dynamics(session: Optional[requests.Session], cache_dir: Path) -> List[dict]:
    """
    Download Pre-2012 Iowa MIS chromatic scale AIFFs for Violin, Cello, and Bb Trumpet
    and split them cleanly on silence into matched pp/mf/ff single-note 48 kHz WAVs.
    """
    specs = [
        # Violin (pp, mf, ff across G, D, A, E strings)
        ("violin", "pp", "arco_sulG", "https://theremin.music.uiowa.edu/sound%20files/MIS/Strings/violin/Violin.arco.pp.sulG.G3B3.aiff"),
        ("violin", "mf", "arco_sulG", "https://theremin.music.uiowa.edu/sound%20files/MIS/Strings/violin/Violin.arco.mf.sulG.G3B3.aiff"),
        ("violin", "ff", "arco_sulG", "https://theremin.music.uiowa.edu/sound%20files/MIS/Strings/violin/Violin.arco.ff.sulG.G3B3.aiff"),
        ("violin", "pp", "arco_sulD", "https://theremin.music.uiowa.edu/sound%20files/MIS/Strings/violin/Violin.arco.pp.sulD.D4Bb4.aiff"),
        ("violin", "mf", "arco_sulD", "https://theremin.music.uiowa.edu/sound%20files/MIS/Strings/violin/Violin.arco.mf.sulD.D4A4.aiff"),
        ("violin", "ff", "arco_sulD", "https://theremin.music.uiowa.edu/sound%20files/MIS/Strings/violin/Violin.arco.ff.sulD.D4B4.aiff"),
        ("violin", "pp", "arco_sulA", "https://theremin.music.uiowa.edu/sound%20files/MIS/Strings/violin/Violin.arco.pp.sulA.C5A5.aiff"),
        ("violin", "mf", "arco_sulA", "https://theremin.music.uiowa.edu/sound%20files/MIS/Strings/violin/Violin.arco.mf.sulA.C5C6.aiff"),
        ("violin", "ff", "arco_sulA", "https://theremin.music.uiowa.edu/sound%20files/MIS/Strings/violin/Violin.arco.ff.sulA.C5A5.aiff"),
        # Cello (pp, mf, ff across C, G, D strings)
        ("cello", "pp", "arco_sulC", "https://theremin.music.uiowa.edu/sound%20files/MIS/Strings/cello/Cello.arco.pp.sulC.C2Gb2.aiff"),
        ("cello", "mf", "arco_sulC", "https://theremin.music.uiowa.edu/sound%20files/MIS/Strings/cello/Cello.arco.mf.sulC.C2Ab2.aiff"),
        ("cello", "ff", "arco_sulC", "https://theremin.music.uiowa.edu/sound%20files/MIS/Strings/cello/Cello.arco.ff.sulC.C2Gb2.aiff"),
        ("cello", "pp", "arco_sulD", "https://theremin.music.uiowa.edu/sound%20files/MIS/Strings/cello/Cello.arco.pp.sulD.D3B3.aiff"),
        ("cello", "mf", "arco_sulD", "https://theremin.music.uiowa.edu/sound%20files/MIS/Strings/cello/Cello.arco.mf.sulD.D3B3.aiff"),
        ("cello", "ff", "arco_sulD", "https://theremin.music.uiowa.edu/sound%20files/MIS/Strings/cello/Cello.arco.ff.sulD.D3B3.aiff"),
        # Trumpet (novib pp, mf, ff across E3..B5)
        ("trumpet", "pp", "novib", "https://theremin.music.uiowa.edu/sound%20files/MIS/Brass/Bbtrumpet/Trumpet.novib.pp.E3B3.aiff"),
        ("trumpet", "mf", "novib", "https://theremin.music.uiowa.edu/sound%20files/MIS/Brass/Bbtrumpet/Trumpet.novib.mf.E3B3.aiff"),
        ("trumpet", "ff", "novib", "https://theremin.music.uiowa.edu/sound%20files/MIS/Brass/Bbtrumpet/Trumpet.novib.ff.E3B3.aiff"),
        ("trumpet", "pp", "novib", "https://theremin.music.uiowa.edu/sound%20files/MIS/Brass/Bbtrumpet/Trumpet.novib.pp.C4B4.aiff"),
        ("trumpet", "mf", "novib", "https://theremin.music.uiowa.edu/sound%20files/MIS/Brass/Bbtrumpet/Trumpet.novib.mf.C4B4.aiff"),
        ("trumpet", "ff", "novib", "https://theremin.music.uiowa.edu/sound%20files/MIS/Brass/Bbtrumpet/Trumpet.novib.ff.C4B4.aiff"),
        ("trumpet", "pp", "novib", "https://theremin.music.uiowa.edu/sound%20files/MIS/Brass/Bbtrumpet/Trumpet.novib.pp.C5B5.aiff"),
        ("trumpet", "mf", "novib", "https://theremin.music.uiowa.edu/sound%20files/MIS/Brass/Bbtrumpet/Trumpet.novib.mf.C5B5.aiff"),
        ("trumpet", "ff", "novib", "https://theremin.music.uiowa.edu/sound%20files/MIS/Brass/Bbtrumpet/Trumpet.novib.ff.C5B5.aiff"),
    ]

    import librosa

    out_records: List[dict] = []
    raw_dir = cache_dir / "raw" / "iowa_mis_scales"
    split_dir = cache_dir / "iowa_mis_notes"
    split_dir.mkdir(parents=True, exist_ok=True)

    for inst, dyn, art, url in specs:
        fname = url.split("/")[-1]
        raw_path = raw_dir / inst / fname
        try:
            download_file(session, url, raw_path)
        except Exception as exc:
            print(f"  [warn] Skipping {fname}: {exc}", flush=True)
            continue

        # Convert scale to 48k float mono
        tmp_scale_wav = cache_dir / "wav48k" / "iowa_mis_scales" / inst / Path(fname).with_suffix(".wav")
        convert_to_wav48k(raw_path, tmp_scale_wav)
        y, sr = sf.read(tmp_scale_wav, dtype="float32")
        # Split on silence (< -38 dB below scale peak for >= 150 ms)
        hop = 512
        rms = np.array([np.sqrt(np.mean(y[i : i + 1024] ** 2) + 1e-12) for i in range(0, max(1, len(y) - 1024), hop)])
        pk = float(np.max(rms)) if len(rms) else 1e-6
        active = rms > max(pk * 0.025, 1e-4)
        # Find contiguous active islands
        islands = []
        in_seg = False
        s0 = 0
        gap_allow = int(0.14 * sr / hop)
        last_on = 0
        for i, a in enumerate(active):
            if a:
                if not in_seg:
                    s0 = max(0, i - 2)
                    in_seg = True
                last_on = i
            elif in_seg and (i - last_on) >= gap_allow:
                islands.append((s0 * hop, min(len(y), (last_on + 4) * hop)))
                in_seg = False
        if in_seg:
            islands.append((s0 * hop, min(len(y), (last_on + 4) * hop)))

        for idx, (a, b) in enumerate(islands):
            if b - a < int(0.45 * sr):
                continue
            seg = y[a:b]
            f0_seq = librosa.yin(
                seg[int(0.12 * sr) : min(len(seg), int(0.65 * sr))],
                fmin=50.0,
                fmax=2400.0,
                sr=sr,
                frame_length=2048,
            )
            valid = f0_seq[np.isfinite(f0_seq)]
            if len(valid) == 0:
                continue
            f0_med = float(np.median(valid))
            midi_est = int(round(hz_to_midi(f0_med)))
            note_rel = f"iowa_mis_notes/{inst}/{Path(fname).stem}_n{idx:02d}_m{midi_est}.wav"
            note_path = cache_dir / note_rel
            note_path.parent.mkdir(parents=True, exist_ok=True)
            if not note_path.exists():
                sf.write(note_path, seg, sr, subtype="PCM_16")
            out_records.append({
                "instrument": inst,
                "source_id": "iowa_mis",
                "license_key": "Iowa-MIS-Unrestricted",
                "url": f"{url}#note={idx}",
                "raw_rel": note_rel,
                "midi": midi_est,
                "note": f"MIDI{midi_est}",
                "dynamic": dyn,
                "articulation": art,
                "is_phrase": False,
                "_preconverted_wav": str(note_path),
            })

    return out_records


def extract_spheres_rirs_and_phrases(session: requests.Session, cache_dir: Path) -> List[dict]:
    """
    Download The Spheres RIRs (23.75 MB) + extract targeted solo continuous-phrasing stems
    via HTTP Range requests from TheSpheresDataset-StereoMix.zip (CC-BY-SA-4.0) without
    downloading the 2.8 GB StereoMix or 25.25 GB Multichannel archives.
    """
    records: List[dict] = []
    spheres_dir = cache_dir / "the_spheres"
    spheres_dir.mkdir(parents=True, exist_ok=True)

    # 1. RIRs zip (23.75 MB)
    rir_zip = spheres_dir / "TheSpheresDataset-RIRs.zip"
    download_file(
        session,
        "https://zenodo.org/api/records/17347681/files/TheSpheresDataset-RIRs.zip/content",
        rir_zip,
    )
    with zipfile.ZipFile(rir_zip) as zf:
        for member in zf.namelist():
            if member.endswith(".npy"):
                out_npy = spheres_dir / "rirs" / Path(member).name
                out_npy.parent.mkdir(parents=True, exist_ok=True)
                if not out_npy.exists():
                    out_npy.write_bytes(zf.read(member))

    # 2. Range-extract targeted stems from StereoMix.zip:
    #    - Trumpet_1.flac (~16.8 MB)
    #    - Violin_2_2.flac (~66.5 MB) or Violin_1_1.flac (~81.8 MB)
    #    - Cello_2.flac (~80.3 MB)
    stereo_url = "https://zenodo.org/api/records/17347681/files/TheSpheresDataset-StereoMix.zip/content"
    r0 = session.get(stereo_url, headers={"Range": "bytes=0-15"}, timeout=20)
    total = int(r0.headers["Content-Range"].split("/")[1])
    tail = session.get(stereo_url, headers={"Range": f"bytes={total - 131072}-{total - 1}"}, timeout=30).content
    eocd = tail.rfind(b"PK\x05\x06")
    cd_size, cd_off = struct.unpack("<II", tail[eocd + 12 : eocd + 20])
    cd = session.get(stereo_url, headers={"Range": f"bytes={cd_off}-{cd_off + cd_size + 64}"}, timeout=30).content

    targets = {
        "TheSpheresDataset-StereoMix/TheSpheres_data/Tchaikovsky/StereoMix/Trumpet_1.flac": ("trumpet", "tchaikovsky_trumpet_1.flac"),
        "TheSpheresDataset-StereoMix/TheSpheres_data/Tchaikovsky/StereoMix/Violin_1_1.flac": ("violin", "tchaikovsky_violin_1_1.flac"),
        "TheSpheresDataset-StereoMix/TheSpheres_data/Tchaikovsky/StereoMix/Cello_2.flac": ("cello", "tchaikovsky_cello_2.flac"),
    }

    pos = 0
    while pos < len(cd) and cd[pos : pos + 4] == b"PK\x01\x02":
        comp_method, _, _, _, comp_sz, _, fn_len, ex_len, cm_len = struct.unpack("<HHHIIIHHH", cd[pos + 10 : pos + 34])
        rel_off = struct.unpack("<I", cd[pos + 42 : pos + 46])[0]
        fn = cd[pos + 46 : pos + 46 + fn_len].decode("utf-8", "replace")
        pos += 46 + fn_len + ex_len + cm_len
        if fn not in targets:
            continue
        inst, out_name = targets[fn]
        flac_path = spheres_dir / out_name
        if not flac_path.exists():
            # Fetch local header + compressed payload in one Range GET
            blob = session.get(
                stereo_url,
                headers={"Range": f"bytes={rel_off}-{rel_off + 256 + fn_len + comp_sz}"},
                timeout=180,
            ).content
            l_fn, l_ex = struct.unpack("<HH", blob[26:30])
            payload = blob[30 + l_fn + l_ex : 30 + l_fn + l_ex + comp_sz]
            if comp_method == 8:
                payload = zlib.decompress(payload, -15)
            tmp = flac_path.with_suffix(".flac.tmp")
            tmp.write_bytes(payload)
            tmp.replace(flac_path)

        # Slice 4 clean high-energy solo continuous-phrasing excerpts (4.0s each) per stem
        # into raw_rel WAV slices cached locally so each excerpt is isolated and compact
        data, sr = sf.read(flac_path, dtype="float32")
        mono = np.mean(data, axis=1) if data.ndim > 1 else data
        win = int(4.0 * sr)
        hop = int(4.0 * sr)
        candidates = []
        for s in range(0, max(1, len(mono) - win), hop):
            seg = mono[s : s + win]
            rms = float(np.sqrt(np.mean(seg ** 2) + 1e-12))
            if rms > 0.015:
                # Prefer segments with clean onset + active phrasing (not silence)
                zcr = float(np.mean(np.abs(np.diff(np.signbit(seg)))))
                candidates.append((rms * (1.0 - min(0.5, zcr)), s, seg))
        candidates.sort(key=lambda x: x[0], reverse=True)
        for idx, (_, s_idx, seg) in enumerate(candidates[:4]):
            excerpt_rel = f"the_spheres/{inst}_phrase_{idx:02d}.wav"
            excerpt_path = cache_dir / excerpt_rel
            excerpt_path.parent.mkdir(parents=True, exist_ok=True)
            if not excerpt_path.exists():
                sf.write(excerpt_path, seg, sr, subtype="PCM_16")
            records.append({
                "instrument": inst,
                "source_id": "the_spheres",
                "license_key": "CC-BY-SA-4.0",
                "url": f"{stereo_url}#{fn}@{s_idx/sr:.1f}s",
                "raw_rel": excerpt_rel,
                "midi": None,
                "note": f"phrase_{idx:02d}",
                "dynamic": "mf",
                "articulation": "continuous_phrasing",
                "is_phrase": True,
            })

    return records


def assign_stratified_split(items: List[dict]) -> List[dict]:
    """
    Deterministic 80/20 stratified train / held_out split per instrument.
    Single-note items are grouped by quantized pitch so matched pp/mf/ff pairs stay together
    in either train or held_out (enabling pitch- & dynamic-matched held-out evaluation
    with zero pitch leakage!). Continuous phrases are also split deterministically ~80/20.
    """
    by_inst: Dict[str, List[dict]] = {}
    for it in items:
        by_inst.setdefault(it["instrument"], []).append(it)

    out: List[dict] = []
    for inst, group in sorted(by_inst.items()):
        # Split phrases deterministically
        phrases = sorted([x for x in group if x["is_phrase"]], key=lambda x: x["raw_rel"])
        if phrases:
            # At least 1 held-out phrase, ~20%
            n_test_p = max(1, round(0.20 * len(phrases))) if len(phrases) >= 2 else 0
            # Deterministic stride selection
            test_phrase_idx = set(range(len(phrases) - 1, -1, -max(1, len(phrases) // max(1, n_test_p))))
            test_phrase_idx = set(sorted(test_phrase_idx)[:n_test_p])
            for i, p in enumerate(phrases):
                p["split"] = "held_out" if i in test_phrase_idx else "train"
                out.append(p)

        # Split single notes grouped by MIDI pitch, stratified across low/mid/high thirds
        singles = [x for x in group if not x["is_phrase"]]
        pitch_buckets: Dict[int, List[dict]] = {}
        for s in singles:
            m = int(round(s["midi"] if s["midi"] is not None else hz_to_midi(s.get("f0_hz", 220.0))))
            pitch_buckets.setdefault(m, []).append(s)

        sorted_pitches = sorted(pitch_buckets.keys())
        # Select ~20% of pitches evenly across low/mid/high registers, preferring pitches with >=2 dynamics
        n_test_pitches = max(2, round(0.20 * len(sorted_pitches))) if len(sorted_pitches) >= 5 else max(1, len(sorted_pitches) // 5)
        multi_dyn = [p for p in sorted_pitches if len({x["dynamic"] for x in pitch_buckets[p]}) >= 2]
        pool = multi_dyn if len(multi_dyn) >= n_test_pitches else sorted_pitches
        held_pitches = set()
        if pool:
            step = len(pool) / max(1, n_test_pitches)
            for k in range(n_test_pitches):
                idx = min(len(pool) - 1, int(round((k + 0.5) * step)))
                held_pitches.add(pool[idx])

        for p in sorted_pitches:
            split = "held_out" if p in held_pitches else "train"
            for s in pitch_buckets[p]:
                s["split"] = split
                out.append(s)

    return out


def main() -> int:
    parser = argparse.ArgumentParser(description="Clean-room acoustic dataset fetcher & license verifier")
    parser.add_argument("--verify-licenses", action="store_true", help="Fetch and verify upstream license pages")
    parser.add_argument("--cache-dir", type=Path, default=Path.home() / ".cache/moan_acoustic/datasets")
    parser.add_argument("--manifest", type=Path, default=Path("artifacts/dataset_license_manifest.json"))
    parser.add_argument("--instruments", type=str, default="violin,cello,tenor_sax,trumpet,piano")
    parser.add_argument("--min-free-gib", type=float, default=MIN_FREE_GIB)
    args = parser.parse_args()

    wanted_insts = {s.strip() for s in args.instruments.split(",") if s.strip()}
    free_gib = check_disk_space(args.cache_dir, args.min_free_gib)
    print(f"[pre-flight] Cache dir: {args.cache_dir} ({free_gib:.2f} GiB free >= {args.min_free_gib:.2f} GiB)")

    session = requests.Session()
    session.headers.update({"User-Agent": "MoanSYMP-CleanRoomBuilder/1.0 (+GPL-3.0-only)"})

    if args.verify_licenses:
        print("[licenses] Verifying upstream commercial-compatible licenses...")
        verified_sources = verify_upstream_licenses(session)
        for k, v in verified_sources.items():
            print(f"  OK  {k:16s} -> {v['spdx']} ({v['url']})")
        print("  EXCLUDED urmp      -> Missing explicit commercial-compatible open license")
    else:
        verified_sources = {
            "iowa_mis": APPROVED_LICENSES["Iowa-MIS-Unrestricted"],
            "vcsl": APPROVED_LICENSES["CC0-1.0"],
            "vsco2_ce": APPROVED_LICENSES["CC0-1.0"],
            "mtg_solo_sax": APPROVED_LICENSES["CC-BY-4.0"],
            "philharmonia": APPROVED_LICENSES["Philharmonia-MathParams-Only"],
            "the_spheres": APPROVED_LICENSES["CC-BY-SA-4.0"],
        }

    # Gather metadata catalogs
    candidates: List[dict] = []
    if wanted_insts & {"violin", "cello", "trumpet", "piano"}:
        candidates.extend(fetch_iowa_mis_items(session, args.cache_dir))
    if wanted_insts & {"violin", "cello", "trumpet"}:
        candidates.extend(fetch_iowa_pre2012_matched_dynamics(session, args.cache_dir))
    if "tenor_sax" in wanted_insts:
        candidates.extend(fetch_mtg_tenor_sax_items(session))
        candidates.extend(fetch_vcsl_tenor_sax_items(session))
    if wanted_insts & {"cello", "tenor_sax"}:
        candidates.extend(fetch_philharmonia_items(session))
    if wanted_insts & {"violin", "trumpet"}:
        candidates.extend(fetch_vsco2_items(session))
    if wanted_insts & {"violin", "cello", "trumpet"}:
        candidates.extend(extract_spheres_rirs_and_phrases(session, args.cache_dir))

    candidates = [c for c in candidates if c["instrument"] in wanted_insts]
    print(f"[catalog] Selected {len(candidates)} clean-room items across {sorted(wanted_insts)}")

    # Download, validate license gate, convert to 48 kHz mono PCM WAV, and compute acoustic metadata
    processed: List[dict] = []
    raw_dir = args.cache_dir / "raw"
    wav_dir = args.cache_dir / "wav48k"

    def process_one(item: dict) -> Optional[dict]:
        lic_key = item["license_key"]
        if lic_key not in APPROVED_LICENSES or not APPROVED_LICENSES[lic_key]["commercial_ok"]:
            raise RuntimeError(f"License gate rejected {item['url']} ({lic_key})")

        if "_preconverted_wav" in item:
            raw_path = Path(item["_preconverted_wav"])
        elif item["source_id"] == "the_spheres":
            raw_path = args.cache_dir / item["raw_rel"]
        else:
            raw_path = raw_dir / item["raw_rel"]
            download_file(None, item["url"], raw_path)

        wav_path = wav_dir / Path(item["raw_rel"]).with_suffix(".wav")
        dur, n_frames = convert_to_wav48k(raw_path, wav_path)
        if dur < 0.25 or n_frames < 12000:
            return None

        f0_hz, rms_db, dur_s = estimate_f0_and_rms(wav_path, item["midi"])
        midi_est = item["midi"] if item["midi"] is not None else (int(round(hz_to_midi(f0_hz))) if f0_hz > 20.0 else None)

        clean_item = {k: v for k, v in item.items() if not k.startswith("_")}
        return {
            **clean_item,
            "license_spdx": APPROVED_LICENSES[lic_key]["spdx"],
            "commercial_ok": True,
            "raw_path": str(raw_path),
            "wav48k_path": str(wav_path),
            "sha256": sha256_file(wav_path),
            "sample_rate": 48000,
            "duration_s": round(dur_s, 4),
            "f0_hz": round(f0_hz, 3),
            "midi_est": midi_est,
            "rms_db": round(rms_db, 2),
        }

    with ThreadPoolExecutor(max_workers=10) as pool:
        futs = [pool.submit(process_one, it) for it in candidates]
        done = 0
        for fut in as_completed(futs):
            done += 1
            rec = fut.result()
            if rec is not None:
                processed.append(rec)
            if done % 30 == 0 or done == len(candidates):
                print(f"  [cache] {done}/{len(candidates)} items ready...", flush=True)

    processed.sort(key=lambda r: (r["instrument"], r["raw_rel"]))

    processed = assign_stratified_split(processed)

    # Verify mandatory Tenor Saxophone Bb2..F4 (98..350 Hz) coverage
    sax_low_mid = [
        r for r in processed
        if r["instrument"] == "tenor_sax" and not r["is_phrase"] and 95.0 <= r["f0_hz"] <= 355.0
    ]
    assert len(sax_low_mid) >= 12, f"Insufficient Tenor Sax Bb2-F4 coverage ({len(sax_low_mid)} items)!"

    # Build summary stats
    summary = {}
    for inst in sorted(wanted_insts):
        sub = [r for r in processed if r["instrument"] == inst]
        f0s = [r["f0_hz"] for r in sub if r["f0_hz"] > 20.0]
        summary[inst] = {
            "total": len(sub),
            "train": sum(1 for r in sub if r["split"] == "train"),
            "held_out": sum(1 for r in sub if r["split"] == "held_out"),
            "phrases": sum(1 for r in sub if r["is_phrase"]),
            "sources": sorted({r["source_id"] for r in sub}),
            "f0_min_hz": round(min(f0s), 2) if f0s else 0.0,
            "f0_max_hz": round(max(f0s), 2) if f0s else 0.0,
            "dynamics": {d: sum(1 for r in sub if r["dynamic"] == d) for d in ("pp", "mf", "ff")},
        }

    manifest = {
        "schema_version": 1,
        "spdx_license": "GPL-3.0-only",
        "cache_dir": str(args.cache_dir),
        "free_disk_gib_at_start": round(free_gib, 2),
        "verified_sources": verified_sources,
        "excluded_sources": EXCLUDED_SOURCES,
        "tenor_sax_bb2_f4_count": len(sax_low_mid),
        "summary": summary,
        "items": processed,
    }

    args.manifest.parent.mkdir(parents=True, exist_ok=True)
    args.manifest.write_text(json.dumps(manifest, indent=2) + "\n")
    print(f"[manifest] Wrote {len(processed)} verified records to {args.manifest}")
    print(json.dumps(summary, indent=2))
    return 0


if __name__ == "__main__":
    raise SystemExit(main())

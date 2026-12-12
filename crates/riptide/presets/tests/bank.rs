// SPDX-License-Identifier: GPL-3.0-or-later
//! Bank round-trip tests against the Surge XT source content (skipped when it is absent).
//! Set `RIPTIDE_SURGE_DIR` to a Surge XT checkout (default `~/Projects/_refs/surge`).
//! Run in release: `cargo test -p symp-riptide-presets --release`.
use std::path::{Path, PathBuf};
use symp_riptide_core::patch_xml::{load_fxp, parse_arbitrary_block, parse_xml, LoadedPatch};
use symp_riptide_core::patchdata::PatchWavetable;
use symp_riptide_core::wavetable::{decode_wav, load_wavetable, Wavetable, WtHeader};
use symp_riptide_presets::{PresetBank, WavetableBank};

fn surge_dir() -> Option<PathBuf> {
    let p = std::env::var("RIPTIDE_SURGE_DIR")
        .map(PathBuf::from)
        .unwrap_or_else(|_| {
            PathBuf::from(std::env::var("HOME").unwrap_or_default()).join("Projects/_refs/surge")
        });
    p.join("resources/data").is_dir().then_some(p)
}

fn walk(root: &Path, exts: &[&str], out: &mut Vec<PathBuf>) {
    let Ok(rd) = std::fs::read_dir(root) else {
        return;
    };
    let mut v: Vec<_> = rd.flatten().map(|e| e.path()).collect();
    v.sort();
    for p in v {
        if p.is_dir() {
            walk(&p, exts, out);
        } else if p
            .extension()
            .and_then(|e| e.to_str())
            .map(|e| exts.contains(&e.to_ascii_lowercase().as_str()))
            .unwrap_or(false)
        {
            out.push(p);
        }
    }
}

fn zstd_decompress(d: &[u8]) -> Vec<u8> {
    use std::io::Write;
    let mut c = std::process::Command::new("zstd")
        .args(["-d", "-c", "-q"])
        .stdin(std::process::Stdio::piped())
        .stdout(std::process::Stdio::piped())
        .spawn()
        .expect("zstd CLI");
    c.stdin.take().unwrap().write_all(d).unwrap();
    let o = c.wait_with_output().unwrap();
    o.stdout
}

fn le_f32(d: &[u8]) -> Vec<f32> {
    d.chunks_exact(4)
        .map(|c| f32::from_le_bytes([c[0], c[1], c[2], c[3]]))
        .collect()
}

/// Compare embedded / library payloads: int16 exact, float within the 2^-14 quantization.
fn same_payload(h: &WtHeader, direct: &[u8], bank: &[u8]) -> Result<(), String> {
    let need = h.data_bytes();
    let mut d = direct[..direct.len().min(need)].to_vec();
    d.resize(need, 0);
    if bank.len() != need {
        return Err(format!("payload size {} != {}", bank.len(), need));
    }
    if h.flags & 4 != 0 {
        return if d == bank {
            Ok(())
        } else {
            Err("int16 payload differs".into())
        };
    }
    for (i, (a, b)) in le_f32(&d).iter().zip(le_f32(bank)).enumerate() {
        let q = (a * 16384.0).trunc() / 16384.0;
        if q != b && !(a.is_nan() && b.is_nan()) {
            return Err(format!("float payload differs at {i}: {a} vs {b}"));
        }
    }
    Ok(())
}

fn strip_wavetables(lp: &mut LoadedPatch) -> Vec<(usize, usize, String, WtHeader, Vec<u8>)> {
    let mut v = Vec::new();
    for sc in 0..2 {
        for o in 0..3 {
            if let Some(PatchWavetable::Embedded { name, header, data }) =
                lp.data.wavetables[sc][o].take()
            {
                v.push((sc, o, name, header, data));
            }
        }
    }
    v
}

#[test]
fn every_patch_round_trips() {
    let Some(surge) = surge_dir() else {
        eprintln!("Surge XT content not found: skipped");
        return;
    };
    let bank = PresetBank::embedded().expect("bank");
    let mut n = 0;
    let mut fails = Vec::new();
    for (top, label) in [
        ("patches_factory", "Factory"),
        ("patches_3rdparty", "Third Party"),
    ] {
        let root = surge.join("resources/data").join(top);
        let mut files = Vec::new();
        walk(&root, &["fxp"], &mut files);
        for f in files {
            let rel = f.parent().unwrap().strip_prefix(&root).unwrap();
            let folder = format!("{label}/{}", rel.to_string_lossy());
            let stem = f.file_stem().unwrap().to_string_lossy().to_string();
            let raw = std::fs::read(&f).unwrap();
            let mut direct = match load_fxp(&raw) {
                Ok(d) => d,
                Err(e) => {
                    fails.push(format!("{}: direct load failed {e:?}", f.display()));
                    continue;
                }
            };
            let Some(i) = bank.find(&folder, &stem) else {
                fails.push(format!("{folder}/{stem}: not in bank"));
                continue;
            };
            let mut b = match bank.decode(i) {
                Ok(b) => b,
                Err(e) => {
                    fails.push(format!("{folder}/{stem}: decode {e:?}"));
                    continue;
                }
            };
            n += 1;
            let wd = strip_wavetables(&mut direct);
            let wb = strip_wavetables(&mut b);
            if wd.len() != wb.len() {
                fails.push(format!("{folder}/{stem}: embedded wavetable count"));
            }
            for (x, y) in wd.iter().zip(wb.iter()) {
                if (x.0, x.1, &x.2, x.3) != (y.0, y.1, &y.2, y.3) {
                    fails.push(format!(
                        "{folder}/{stem}: embedded wavetable header/name {:?} vs {:?}",
                        (x.0, x.1, &x.2, x.3),
                        (y.0, y.1, &y.2, y.3)
                    ));
                } else if let Err(e) = same_payload(&x.3, &x.4, &y.4) {
                    fails.push(format!("{folder}/{stem}: embedded wavetable {e}"));
                }
            }
            if !direct.extras.arbitrary_block_zstd.is_empty() {
                let binn = zstd_decompress(&direct.extras.arbitrary_block_zstd);
                let (fx, snaps) = parse_arbitrary_block(&binn);
                if fx != b.extras.fx_user_data || snaps != b.extras.osc_snapshots {
                    fails.push(format!("{folder}/{stem}: arbitrary block"));
                }
            }
            let (dx, bx) = (format!("{:#?}", direct.data), format!("{:#?}", b.data));
            if dx != bx {
                let (l, (x, y)) = dx
                    .lines()
                    .zip(bx.lines())
                    .enumerate()
                    .find(|(_, (x, y))| x != y)
                    .unwrap_or((0, ("", "")));
                fails.push(format!(
                    "{folder}/{stem}: PatchData differs at line {l}: {x} vs {y}"
                ));
            }
            direct.extras.arbitrary_block_zstd.clear();
            direct.extras.fx_user_data = b.extras.fx_user_data.clone();
            direct.extras.osc_snapshots = b.extras.osc_snapshots.clone();
            if format!("{:?}", direct.extras) != format!("{:?}", b.extras) {
                fails.push(format!("{folder}/{stem}: extras differ"));
            }
        }
    }
    for f in fails.iter().take(20) {
        eprintln!("{f}");
    }
    assert!(fails.is_empty(), "{} failures", fails.len());
    assert_eq!(n, bank.len(), "every bank preset was checked");
    eprintln!("{n} patches round-trip");
}

#[test]
fn xml_parses_and_bank_dom_matches() {
    // The bank DOM must equal the parsed XML DOM restricted to the elements load_xml reads.
    let Some(surge) = surge_dir() else { return };
    let bank = PresetBank::embedded().expect("bank");
    let keep = [
        "meta",
        "serialization",
        "parameters",
        "nonparamconfig",
        "extraoscdata",
        "stepsequences",
        "msegs",
        "formulae",
        "extralfo",
        "customcontroller",
        "lfobanklabels",
        "patchTuning",
        "tempoOnSave",
        "modwheel",
        "compatability",
    ];
    let mut checked = 0;
    for i in (0..bank.len()).step_by(7) {
        let p = &bank.presets()[i];
        let (top, rel) = if let Some(r) = p.folder.strip_prefix("Factory/") {
            ("patches_factory", r)
        } else {
            (
                "patches_3rdparty",
                p.folder.strip_prefix("Third Party/").unwrap(),
            )
        };
        let path = surge
            .join("resources/data")
            .join(top)
            .join(rel)
            .join(format!("{}.fxp", p.name));
        let raw = std::fs::read(&path).unwrap();
        let chunk = symp_riptide_core::patch_xml::fxp_chunk(&raw).unwrap();
        let parts = symp_riptide_core::patch_xml::split_sub3(chunk).unwrap();
        let doc = parse_xml(parts.xml).unwrap();
        let mut patch = doc.first("patch").unwrap().clone();
        patch.children.retain(|c| keep.contains(&c.name.as_str()));
        let (bd, _, _) = bank.patch_dom(i).unwrap();
        assert_eq!(patch, bd, "{}", path.display());
        checked += 1;
    }
    assert!(checked > 400);
}

#[test]
fn wavetables_match_direct_load() {
    let Some(surge) = surge_dir() else { return };
    let bank = WavetableBank::embedded().expect("wt bank");
    let mut fails = Vec::new();
    let mut n = 0;
    let mut a = Wavetable::new();
    let mut b = Wavetable::new();
    for (top, third) in [("wavetables", false), ("wavetables_3rdparty", true)] {
        let root = surge.join("resources/data").join(top);
        let mut files = Vec::new();
        walk(&root, &["wt", "wav", "wtscript"], &mut files);
        for f in files {
            let rel = f
                .parent()
                .unwrap()
                .strip_prefix(&root)
                .unwrap()
                .to_string_lossy()
                .to_string();
            let path = format!("{rel}/{}", f.file_stem().unwrap().to_string_lossy());
            let Some(i) = bank.find(&path) else {
                fails.push(format!("{path}: not in bank"));
                continue;
            };
            let e = &bank.entries()[i];
            assert_eq!(e.third_party, third);
            let raw = std::fs::read(&f).unwrap();
            if f.extension().unwrap() == "wtscript" {
                if e.script.as_deref() != Some(String::from_utf8_lossy(&raw).as_ref()) {
                    fails.push(format!("{path}: script text"));
                }
                continue;
            }
            n += 1;
            // the decoded BuildWT inputs
            let (h, d, app) = bank.table_data(i).unwrap();
            let (dh, dd, dapp, md) = if &raw[..4] == b"vawt" {
                let wh = WtHeader::from_bytes(&raw).unwrap();
                let body = &raw[12..];
                (
                    wh,
                    body[..wh.data_bytes().min(body.len())].to_vec(),
                    false,
                    None,
                )
            } else {
                let w = decode_wav(&raw, -1).unwrap();
                (w.header, w.data, w.append_silence, Some(w.metadata))
            };
            if (h, app) != (dh, dapp) {
                fails.push(format!("{path}: header {h:?}/{app} vs {dh:?}/{dapp}"));
                continue;
            }
            if let Some(md) = md {
                if md != e.metadata {
                    fails.push(format!("{path}: metadata"));
                }
            }
            if let Err(x) = same_payload(&h, &dd, &d) {
                fails.push(format!("{path}: {x}"));
                continue;
            }
            // built tables: same shape; int16 levels bit-exact
            let ra = load_wavetable(&raw, &mut a);
            let rb = bank.load(i, &mut b);
            if ra.is_ok() != rb.is_ok() {
                fails.push(format!("{path}: build result {ra:?} vs {rb:?}"));
                continue;
            }
            if ra.is_err() {
                continue;
            }
            let shape = |w: &Wavetable| {
                (
                    w.size,
                    w.n_tables,
                    w.size_po2,
                    w.flags,
                    w.f32_offsets.len(),
                    w.i16_offsets.len(),
                )
            };
            if shape(&a) != shape(&b) {
                fails.push(format!("{path}: shape {:?} vs {:?}", shape(&a), shape(&b)));
                continue;
            }
            if h.flags & 1 == 0 && a.size as u32 != h.n_samples {
                fails.push(format!("{path}: size {} vs header {}", a.size, h.n_samples));
            }
            for t in 0..a.n_tables as usize {
                for lvl in 0..a.i16_offsets.len() {
                    if a.table_i16(lvl, t) != b.table_i16(lvl, t) {
                        fails.push(format!("{path}: int16 table {t} level {lvl}"));
                    }
                }
                for lvl in 0..a.f32_offsets.len() {
                    let (x, y) = (a.table_f32(lvl, t), b.table_f32(lvl, t));
                    let err = x
                        .iter()
                        .zip(y)
                        .map(|(p, q)| (p - q).abs())
                        .fold(0.0f32, f32::max);
                    if x.len() != y.len() || err > 4e-4 {
                        fails.push(format!("{path}: f32 table {t} level {lvl} err {err}"));
                    }
                }
            }
        }
    }
    let mut w = Wavetable::new();
    bank.load_window_wt(&mut w).unwrap();
    assert!(w.n_tables > 0 && w.size > 0);
    let mut d = Wavetable::new();
    load_wavetable(
        &std::fs::read(surge.join("resources/surge-shared/windows.wt")).unwrap(),
        &mut d,
    )
    .unwrap();
    assert_eq!((w.size, w.n_tables, w.flags), (d.size, d.n_tables, d.flags));
    for f in fails.iter().take(20) {
        eprintln!("{f}");
    }
    assert!(fails.is_empty(), "{} failures", fails.len());
    eprintln!("{n} library wavetables match");
}

#[test]
fn module_presets_match_files() {
    use symp_riptide_core::patch_xml::{apply_modulator_preset, parse_fx_preset, PatchExtras};
    use symp_riptide_core::patchdata::PatchData;
    use symp_riptide_presets::{ModulePresetBank, ModulePresetKind};
    let Some(surge) = surge_dir() else { return };
    let bank = ModulePresetBank::embedded().expect("module bank");
    let mut n = [0usize; 2];
    for (top, kind, ext, root_name) in [
        ("fx_presets", ModulePresetKind::Fx, "srgfx", "single-fx"),
        (
            "modulator_presets",
            ModulePresetKind::Modulator,
            "modpreset",
            "lfo",
        ),
    ] {
        let root = surge.join("resources/data").join(top);
        let mut files = Vec::new();
        walk(&root, &[ext], &mut files);
        for f in files {
            let folder = f
                .parent()
                .unwrap()
                .strip_prefix(&root)
                .unwrap()
                .to_string_lossy()
                .to_string();
            let name = f.file_stem().unwrap().to_string_lossy().to_string();
            let i = bank
                .presets()
                .iter()
                .position(|p| p.kind == kind && p.folder == folder && p.name == name)
                .unwrap_or_else(|| panic!("{folder}/{name} missing"));
            let doc = parse_xml(&std::fs::read(&f).unwrap()).unwrap();
            let el = doc.first(root_name).unwrap();
            assert_eq!(bank.dom(i).unwrap(), el, "{}", f.display());
            match kind {
                ModulePresetKind::Fx => {
                    let p = bank
                        .fx_preset(i, 31)
                        .unwrap_or_else(|| panic!("{} fx parse", f.display()));
                    assert_eq!(Some(p.clone()), parse_fx_preset(el, 31));
                    assert!(p.fx_type > 0, "{}", f.display());
                    n[0] += 1;
                }
                ModulePresetKind::Modulator => {
                    let mut pd = PatchData::init_default();
                    let mut ex = PatchExtras::default();
                    assert!(
                        bank.apply_modulator(i, &mut pd, &mut ex, 1, 3),
                        "{}",
                        f.display()
                    );
                    let mut pd2 = PatchData::init_default();
                    let mut ex2 = PatchExtras::default();
                    apply_modulator_preset(&mut pd2, &mut ex2, 1, 3, el);
                    assert_eq!(format!("{pd:?}"), format!("{pd2:?}"));
                    n[1] += 1;
                }
            }
        }
    }
    assert_eq!(n[0] + n[1], bank.presets().len());
    eprintln!("{} fx presets, {} modulator presets", n[0], n[1]);
}

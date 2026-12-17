# 2026-12-14T20-09-34Z_symp_rhythm_virus

- **Timestamp:** `2026-12-14T20:09:34Z`
- **Teacher:** `openai/gpt-6` (`cot_access=none`, `effort=n/a`)
- **Domain:** `rust-native-audio-graphics`
- **Verifier:** `PASS` via `cargo test -p moan-studio --bin moan symp_faceplates::hardware -- --nocapture` (repaired=True)

## Task
Adapt the SYMP Rhythm 808, 909, 606 and Virus V native panels for Focus and connect their step grids to the project.

## Context
Moan, moan-studio and symp-dsp. Native egui hardware and editable Pattern regions.

## Trajectory
### Turn 1
**Action:**
```
rg -n '808|909|606' ../symp/docs/hardware/index.html
```
**Observation:**
```
The SYMP gallery loads static WebP captures. Native Rust owns the 606 and 909 surfaces. The 808 and Virus V have source SVGs with control anchors in crates/moan-studio/assets.
```

### Turn 2
**Action:**
```
cargo check -p moan-studio --bin moan
```
**Observation:**
```
The first check reported E0308 in Grid::save. A semicolon discards the RawKey returned by egui data insertion.
```

### Turn 3
**Action:**
```
cargo test -p moan-studio --bin moan symp_faceplates::hardware -- --nocapture
```
**Observation:**
```
Initial drag test detected an egui RwLock conflict. The fix reads the pointer state before mutating UI data. Final tests covered drag painting and erasing at 410px, native Pattern commit and recall through Project serialization, rendered drum audio, all 39 Virus V slots and snapshot and control interactions. 9 passed, 0 failed.
```

### Turn 4
**Action:**
```
cargo test -p symp-dsp --lib dense_virus_controls_change_audio_and_presets_reset_extensions
```
**Observation:**
```
1 passed. The audio changed with the tested oscillator, modulation and FX parameters, and the preset reset the extensions.
```

### Turn 5
**Action:**
```
cargo build -p moan-studio --bin moan
```
**Observation:**
```
Finished dev build. Existing unused-code warnings remain.
```

### Turn 6
**Action:**
```
target/debug/moan --symp org.symp.drums808 --synth-only --screenshot /tmp/live-drums808-b.png
```
**Observation:**
```
The first native SVG capture showed doubled translations on transformed use elements. Moving their transforms onto enclosing SVG groups aligned the controls. The corrected capture and 606/909 captures were inspected.
```

### Turn 7
**Action:**
```
target/debug/moan --symp org.symp.virusv --synth-only --screenshot /tmp/final-native-virus-v.png
```
**Observation:**
```
Native Focus capture verified with panel, LCD, filter bank and both oscillator rows visible.
```

## Verifier Notes
The committed Pattern region plays at project tempo. Standalone Bake retains the machine clock.

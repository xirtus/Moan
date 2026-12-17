# 2026-12-14T20-20-03Z_symp_mixer_dock

- **Timestamp:** `2026-12-14T20:20:03Z`
- **Teacher:** `openai/gpt-6` (`cot_access=summary`, `effort=n/a`)
- **Domain:** `rust-egui-daw`
- **Verifier:** `PASS` via `cargo test -p moan-studio --offline --bin moan -- focus_layout_tests library::tests mixer::tests symp_faceplates::hardware symp_faceplates::monolith symp_faceplates::riptide symp_faceplates::freyja::play_tests symp_faceplates::hexafm::tests symp_faceplates::halcyon bench::tests::synth_crop --test-threads=2` (repaired=True)

## Task
Make closed native SYMP instruments easy to reopen and place the rack on the mixer’s right beneath the timeline.

## Context
Moan Studio Rust egui workspace. Track SYMP settings already store IDs, factory preset indices and parameter values. Preserve floating and side tiles plus clean synth-only captures.

## Trajectory
### Turn 1
**Reasoning Summary (CoT-Proxy):** The mixer and rack need to share the existing bottom workspace row. The mixer input and Library entries can open the Focus state by catalog ID, with track settings restored through the existing loader.
**Action:**
```
Update main.rs bottom_workspace, symp_ui.rs FocusPlacement and open_instrument, mixer.rs channel_strip, inspector.rs and library.rs. Add the mixer-input pointer-flow test and a mixer-dock rendering pass to the catalog test.
```
**Observation:**
```
The right-side split shares the mixer panel height and preserves the timeline width and height. Direct opens use the dock by default and preserve the last placement on Close.
```

### Turn 2
**Reasoning Summary (CoT-Proxy):** Mixer input text is width-limited. Showing each instrument’s short name improves the input label while a tooltip retains the complete catalog name.
**Action:**
```
cargo test -p moan-studio --offline --bin moan -- mixer_input_opens_closes --nocapture
```
**Observation:**
```
First run failed at the painted full-label lookup with missing SYMP HexaFM. Dropping the common SYMP prefix at the mixer slot exposed HexaFM as the clickable label. The pointer test passed on rerun.
```

### Turn 3
**Reasoning Summary (CoT-Proxy):** Pointer replay through the production layout verifies the click path and coordinate relationship. Per-entry rendering checks dock coverage without making a claim about web feature parity.
**Action:**
```
cargo test -p moan-studio --offline --bin moan -- focus_layout_tests library::tests mixer::tests symp_faceplates::hardware symp_faceplates::monolith symp_faceplates::riptide symp_faceplates::freyja::play_tests symp_faceplates::hexafm::tests symp_faceplates::halcyon bench::tests::synth_crop --test-threads=2
```
**Observation:**
```
51 passed and 0 failed in 13.56 seconds. The pointer test opened, closed and reopened a channel’s saved preset with an unchanged song revision. All 131 catalog entries rendered in the mixer dock and side tile.
```

### Turn 4
**Reasoning Summary (CoT-Proxy):** Package the verified native workspace for the current Apple Silicon desktop.
**Action:**
```
CARGO_PROFILE_RELEASE_LTO=thin CARGO_PROFILE_RELEASE_CODEGEN_UNITS=8 cargo build --release --offline -p moan-studio, then install the binary into Moan Studio.app, run codesign --verify --strict, repackage the archive, and run shasum -a 256 -c Moan-Studio-macos-arm64-local.tar.gz.sha256.
```
**Observation:**
```
The release built in 1m 01s. Strict local code-signature verification passed and the archive checksum reported OK.
```

## Verifier Notes
git diff --check also passed. Local Apple Silicon archive rebuilt from the verified source and checksum checked.

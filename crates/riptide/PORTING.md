# SYMP Riptide: porting rules

SYMP Riptide is a native, pure-Rust synthesizer for Moan and SexOS, ported from **Surge XT** and
the Surge Synth Team's sst libraries. It is our own instrument, named and branded as SYMP
Riptide, but the code is a faithful port, so it stays GPL-3.0-or-later with credit to Surge.

Upstream reference checkout (read-only): `~/Projects/_refs/surge` (main @ 4bf71e6, 2026-12-11).
Submodules initialised: `libs/sst/{sst-basic-blocks,sst-filters,sst-effects,sst-waveshapers,
sst-cpputils,sst-plugininfra}`, `libs/eurorack/eurorack`, `libs/simde`, `libs/airwindows` (in tree).
Never edit `_refs`.

## Crate map (each crate has exactly one owner)

| crate | path | ports |
|---|---|---|
| `symp-riptide-core` | `core/` | params, storage tables, traits (owner: lead); `core/src/bb/*`, `core/src/wavetable.rs`, `core/src/patch_xml.rs` (owner: presets helper); `core/src/ws_tables.rs` (owner: filters helper) |
| `symp-riptide-osc-a` | `osc-a/` | Classic, Modern, Wavetable, Window, Audio Input oscillators |
| `symp-riptide-osc-b` | `osc-b/` | Sine, FM2, FM3, S&H Noise, Alias, String oscillators |
| `symp-riptide-twist` | `twist/` | Twist oscillator + the Plaits engines it wraps (`libs/eurorack`, MIT) |
| `symp-riptide-filters` | `filters/` | all sst-filters models + coefficient maker, sst-waveshapers |
| `symp-riptide-fx-sst` | `fx-sst/` | sst-effects: Delay, Reverb1, Reverb2, Phaser, Rotary, Flanger, Floaty Delay, Treemonster, Bonsai, Chorus, Nimbus (+ Clouds DSP) |
| `symp-riptide-fx-surge` | `fx-surge/` | Surge-native FX: Distortion, EQ, Graphic EQ, Freq Shift, Conditioner, Vocoder, Ring Mod, Resonator, Ensemble, Combulator, Waveshaper, MS Tool, Audio Input, Convolution |
| `symp-riptide-fx-chow` | `fx-chow/` | ChowDSP: Neuron, CHOW, Exciter, Tape, Spring Reverb |
| `symp-riptide-airwindows` | `airwindows/` | the Airwindows effect and every Airwindows algorithm Surge registers |
| `symp-riptide-presets` | `presets/` | factory + third-party patches and wavetables as a compact bank, decoder into `PatchData` |
| `symp-riptide` | `engine/` | voices, scenes, modulators, mod matrix, FX chain, `SympInstrument` (owner: lead); `engine/src/formula/` (owner: formula helper) |

Only edit files inside your own crate (plus the core files listed as yours). Do not edit the
workspace `Cargo.toml`, other crates, or anything outside `crates/riptide/`. Other people are
working in this Moan checkout at the same time (e.g. `crates/symp-dsp/src/fx_studio_analog.rs`):
leave their files alone. Do not run `git commit`, `git checkout`, `git stash` or anything that
changes branches or the index. Do not run `cargo fmt` on the whole workspace (format only your
own files with `rustfmt <file>`).

Build with your own target dir so builds don't block each other, e.g.
`CARGO_TARGET_DIR=/private/tmp/claude-501/riptide-<crate> cargo test -p symp-riptide-<crate>`.

If you need something from core that is missing, port a private copy inside your crate in a
module named `local_bb` (mark it `// TODO(dedupe): move to core::bb`). Do not edit other
owners' files.

## Porting conventions

- Port the DSP faithfully: same algorithms, constants, tables, coefficient math, parameter
  ranges, ctrltypes, defaults and streaming-revision fixes. SIMD (`SIMD_M128`, `F32x4`, simde)
  becomes scalar Rust or `[f32; 4]` lanes with identical arithmetic. Keep upstream comments
  that explain DSP.
- Keep raw (Surge-internal) parameter units: patches store raw values.
- `#![no_std]` + `alloc` compatible: use `symp_riptide_core::util::*` (brings `FloatExt` /
  `F64Ext` for `sin`, `tanh`, `powf` ... under no_std). No external crates.
- Oscillators: allocation-free (`new` included); fixed-size arrays only. Effects may allocate
  in `new`, never in `process`.
- Names: a C++ file `FooOscillator.cpp` becomes `foo.rs` with `pub struct FooOscillator`.
  Every file starts with `// SPDX-License-Identifier: GPL-3.0-or-later` and a doc line naming
  the upstream file(s) it ports and their copyright holders (Surge Synth Team; Vember Audio for
  pre-2018 Surge code; Mutable Instruments / Emilie Gillet for eurorack (MIT); Chris Johnson
  for Airwindows (MIT); Jatin Chowdhury for ChowDSP (BSD-3 / GPL as upstream)). Collect the
  upstream licence texts you rely on in your crate's `NOTICE.md`.
- User-facing strings (labels, names) must not say "Surge". Algorithm names may stay
  descriptive ("Classic", "Wavetable", "Plaits" engines are named by function, e.g.
  "Virtual Analog", "Waveshaping").
- Interfaces live in core: `core::osc::{Oscillator, OscillatorStatics, OscCtx}`,
  `core::fx::{Effect, EffectStatics, FxCtx}`, `core::params::{Parameter, OscParams, FxParams,
  PData, sid, gid}`, `core::storage::Storage` (pitch/dB/envelope tables, sinc tables, RNG,
  window wavetable, audio input buffers), `core::consts`.
- Each module crate exports, at its root:
  - oscillator crates: one public type per algorithm implementing `Oscillator` +
    `OscillatorStatics`, with `pub fn new(storage: &Storage) -> Self` (no heap), and
    `pub fn init_ctrltypes(t: OscType, params: &mut [Parameter], scene: usize, osc: usize) -> bool`,
    `pub fn init_default_values(t: OscType, params: &mut [Parameter]) -> bool`,
    `pub fn handle_streaming_mismatches(t: OscType, params: &mut [Parameter], srev: i32, crev: i32) -> bool`
    (return false for types you don't own).
  - fx crates: `pub fn spawn(t: FxType, storage: &Storage) -> Option<Box<dyn Effect>>` plus the
    same three static functions keyed by `FxType` over `&mut [Parameter; 12]`.
- Tests: unit tests in your crate. Check at least: no NaN/inf, bounded output, silence in ->
  silence (or tail) out, parameter extremes, sample rates 44.1k/48k/96k, and frequency where
  it applies. Where practical, compile the upstream C++ (sst libs are header-only; use
  `-I libs/simde` and clang++) into a small reference program in
  `/private/tmp/claude-501/riptide-ref/<crate>/` and compare outputs numerically; note in your
  report which algorithms were checked against C++ and the max error.
- **Never play audio.** If you render audio for checks, write WAVs under
  `/private/tmp/claude-501/` only, and don't open them in a player.

## Report back

When done, report: what is ported (file by file), what is stubbed or approximated and why,
tests run and their results, any C++ comparisons, and every API you need from core or the
engine that doesn't exist yet.

# Third-Party Notices & Upstream Attributions

Project SYMP (`GPL-3.0-only`) builds upon peer-reviewed open-source physical modeling research and GPL-3.0-compatible codebases. All upstream licenses and copyright notices are preserved below.

## 1. University of Edinburgh — NeSS (Next Generation Sound Synthesis)
- **Repository:** https://github.com/Edinburgh-Acoustics-and-Audio-Group/ness
- **License:** MIT License
- **Copyright:** Copyright (c) The University of Edinburgh, 2014–2015
- **Usage in SYMP:** 1D Webster horn FDTD bore discretization, closed-form Bernoulli outward-striking lip-valve solver (`InputLips.cpp`), and Levine-Schwinger RLC bell radiation boundary (`BrassInstrument.cpp`) adapted into `crates/symp-dsp/src/brass.rs`.

## 2. mgth/unsampled-piano
- **Repository:** https://github.com/mgth/unsampled-piano
- **License:** GNU General Public License v3.0 or later (`GPL-3.0-or-later`)
- **Usage in SYMP:** Studied and referenced for Pillar 2 physical piano architecture (passive quadratised felt hammer, dual-polarization Weinreich bridge coupling, one-way sympathetic bank with self-subtraction, acceleration-coupled orthotropic plate soundboard, and cross-ISA bit-exact SIMD `V16` modal bank).

## 3. Kaikani/klp-music-bank
- **Repository:** https://github.com/Kaikani/klp-music-bank
- **License:** Mozilla Public License 2.0 (`MPL-2.0`)
- **Copyright:** Copyright (C) 2026 Kai Laigo Productions
- **Usage in SYMP:** Generative 4-part band-in-a-box architecture — deterministic 16-bit seed engine, 8 musical styles (`Phonk`, `HeavyMetal`, `Goth`, `Vaporwave`, `DreamPop`, `HyperPop`, `Schranz`, `Reggae`) with scales and 4-bar chord progressions, 19-wave additive band-limited wavetable recipes, real-time synthesized drum voices, phrase rotation (`AAAB` / `HoldA` / `HoldB`), `LeadAuto` vs `LeadYours` jam mode, 4-stem dry capture, and 4-channel MIDI emission — ported to pure Rust in `crates/symp-dsp/src/band.rs`.

## 4. TheWaveWarden — Odin 2 Synthesizer
- **Repository:** https://github.com/TheWaveWarden/odin2
- **License:** Odin 2 source and factory soundbank are `GPL-3.0-or-later`; Copyright (C) 2020-2021 TheWaveWarden.
- **Usage in SYMP:** **SYMP Freyja** (`crates/symp-freyja`, `org.symp.freyja`) is a faithful pure-Rust port of the Odin 2 engine (oscillators, wavetables regenerated from Odin's Fourier data, filters, FX, mod matrix, arpeggiator, voice handling, `.odin` patch reader) and ships the 260 Odin 2 factory patches unchanged in `crates/symp-freyja/data/presets/`, with their original author tags. The crate keeps GPL notices in its sources and README.
- **Earlier approximation:** `crates/symp-dsp/src/freyja.rs` / `freyja_presets.rs` (no longer used by `org.symp.freyja`).

## 5. Public-Domain, Open-Acoustic & Clean-Room Calibration Resources
All acoustic calibration datasets below are cached strictly offline outside this repository (`~/.cache/moan_acoustic/datasets/`) and processed via `scripts/acoustic_datasets.py` and `scripts/extract_ddsp_targets.py`. **Zero third-party raw audio samples are shipped in SYMP**; only clean-room mathematical DSP parameters (4→12→16 MLP weights, 16-knot attack curves, *pp*-to-*ff* spectral tilt curves, residual noise band ceilings, and deconvolved 512-tap minimum-phase body impulse responses) are derived and embedded. **URMP is strictly excluded** due to lack of an explicit commercial-compatible open license.

- **University of Iowa Musical Instrument Samples (MIS):** https://theremin.music.uiowa.edu/mis.html — Created by Lawrence Fritts, Electronic Music Studios, University of Iowa. Unrestricted free use (*"may be downloaded and used for any projects, without restrictions"*). Used offline for anechoic *pp*/*mf*/*ff* harmonic tilt, startup attack transients, and body/bell/soundboard IR deconvolution for Solo Violin, Solo Cello, Concert Trumpet, and Concert Grand Piano.
- **Versilian Community Sample Library (`sgossner/VCSL` & `sgossner/VSCO-2-CE`):** https://github.com/sgossner/VCSL & https://github.com/sgossner/VSCO-2-CE — Creative Commons Zero (`CC0-1.0` Public Domain Dedication). Used offline for Tenor Saxophone (`Bb1–C5`), Solo Violin, and Trumpet spectral/attack/IR calibration (and previously `scripts/extract_sms_model.py`).
- **Music Technology Group (MTG) Solo Saxophones (`sfzinstruments/MTG.SoloSax`):** https://github.com/sfzinstruments/MTG.SoloSax (derived from MTG Freesound packs `20239`, `20247`, `20251`, `20253`; SFZ mappings by kinwie) — Licensed under Creative Commons Attribution 4.0 International (`CC-BY-4.0`, https://creativecommons.org/licenses/by/4.0/). Used offline for chromatic Tenor Saxophone (`Ab2–E5`, covering concert `Bb2–F4` at `piano` and `forte` dynamics).
- **Philharmonia Orchestra Sound Samples:** https://philharmonia.co.uk/resources/sound-samples/ & https://github.com/skratchdot/philharmonia-samples — Free for commercial and non-commercial use; prohibits redistributing raw samples *"as is"* or as a sampler instrument. Used strictly offline for mathematical DSP parameter extraction (Solo Cello and low-register Saxophone *pp*/*ff* pairs and continuous phrasing) with zero raw audio redistributed.
- **The Spheres Dataset (REPERTORIUM):** https://zenodo.org/records/17347681 (`arXiv:2511.21247`, J. Garcia-Martinez et al., 2025) — Licensed under Creative Commons Attribution-ShareAlike 4.0 International (`CC-BY-SA-4.0`, https://creativecommons.org/licenses/by-sa/4.0/). One-way compatible with `GPL-3.0-only` under ShareAlike terms; derived mathematical continuous-phrasing targets and room/body calibration parameters carry this attribution and `GPL-3.0-only` / ShareAlike notice.
- **atsushieno/open-vital-resources (`CC0-1.0`):** Spectral descriptors extracted offline via `scripts/build_imported_banks.py` to generate trademark-free `SYMP Wave` factory presets (`crates/symp-dsp/src/presets_imported.rs`).

## 6. djgene01/ChipTuneStudio
- **Repository:** https://github.com/djgene01/ChipTuneStudio
- **License:** MIT License
- **Copyright:** Copyright (c) 2026 Eugene Bosman
- **Usage in SYMP:** Studied and adapted classic retro sound-chip oscillator/LFSR/wave-RAM/echo/OPL-waveform architectures into pure-Rust **SYMP ChipBox** (`crates/symp-dsp/src/chipbox.rs`).

## 7. fortunto2/superduper-dsp
- **Repository:** https://github.com/fortunto2/superduper-dsp
- **License:** MIT License
- **Copyright:** Copyright (c) 2026 SuperDuperAI
- **Usage in SYMP:** Open-source MIT FX preset banks (`effects/*/src/presets.rs`) parsed via `scripts/import_superduper_fx_presets.py` and mapped cleanly into trademark-free SYMP Studio FX factory banks (`crates/symp-dsp/src/fx_presets_imported.rs`).

## 8. swtdr34mz-afk Open-Source Synth & FX Collection
- **Repository:** https://github.com/swtdr34mz-afk
- **License:** Mozilla Public License 2.0 (`MPL-2.0`) & GNU General Public License v3.0 (`GPL-3.0`)
- **Usage in SYMP:** Studied and adapted into zero-dependency, zero-allocation pure-Rust SYMP engines in `crates/symp-dsp/src/swtd_poly.rs`, `swtd_spectral.rs`, `swtd_drums_fx.rs`, `swtd_wave2.rs`, and `swtd_wave3.rs`.

Waves 4–6 expose the 25 native SYMP interpretations in `swtd_wave4_poly.rs`,
`swtd_wave5_digital.rs`, and `swtd_wave6_drums.rs`. The rack links to the
upstream manuals for identification. See the [instrument comparison](docs/SYMP_SWTD_COMPARISON.md)
for the upstream repository and declared source license for each instrument.
These entries ship native controls and presets. Original binary releases and
editor artwork are available from the upstream projects.

---

## 9. Surge XT (Surge Synth Team) — ported as SYMP Riptide
- **Repository:** https://github.com/surge-synthesizer/surge (with `sst-basic-blocks`, `sst-filters`, `sst-waveshapers`, `sst-effects`)
- **License:** GNU General Public License v3.0 or later (`GPL-3.0-or-later`)
- **Copyright:** Copyright 2018–2026 the Surge Synth Team and contributors; Copyright 2004–2018 Claes Johanson / Vember Audio
- **Bundled MIT code inside Surge:** Mutable Instruments Plaits engines (Copyright Emilie Gillet), Airwindows algorithms (Copyright Chris Johnson); ChowDSP effects (Copyright Jatin Chowdhury, as licensed upstream)
- **Usage in SYMP:** Line-by-line native Rust port of the Surge XT synthesizer (voices, two scenes, all oscillator types, all filter and waveshaper models, the modulation system, every effect) as **SYMP Riptide** in `crates/riptide/`. The port stays `GPL-3.0-or-later`, which is compatible with SYMP's `GPL-3.0-only`. Per-file upstream maps are in each `crates/riptide/*/NOTICE.md`. Surge XT does not endorse SYMP Riptide.

## Clean-Room Architectural & Published DSP Math Inspirations (Zero Code Copied)

The subsystems below (`moan-mcp`, `moan-vibe-forge`, `moan-modular`, `moan-modular-bridge`, and `moan-studio` modular UI) are **100% original clean-room Rust (`GPL-3.0-only`)**. Strictly **zero AGPL-3.0, proprietary, or third-party unlicensed source code** was copied from any external project, and all Moan/SYMP Rust identifiers, module titles, preset names, tags, and UI strings are strictly trademark-free.

### 10. DAW MCP & AI Production Agent Ecosystem (Architectural Patterns Only)
- **Publicly Studied References:** `devicedaw/device` *(AGPL-3.0 — architectural study only, zero code copied)*, `shiehn/total-reaper-mcp` (`MIT`), `ahujasid/ableton-mcp` (`MIT`), `bonfire-systems/reaper-mcp`, `dschuler36/reaper-mcp-server`, `rosasynthesiz/flstudio-mcp`, `karl-andres/fl-studio-mcp`, `ptaczek/daw-mcp`, `alextrzyna/mcp-muse`.
- **Clean-Room Synthesis in `crates/moan-mcp/`:** Stdio JSON-RPC 2.0 Model Context Protocol framing (`2024-11-05`), atomic `snapshot -> validate -> apply -> readback -> rollback` DAW command transactions, musical DSL tools (Bjorklund Euclidean rhythms, modal scale composition, EQ/compression intent mapping), and audio-aware Mix Doctor analysis (ITU-R BS.1770-4 LUFS & 4x true peak via `moan-core`, 6-band spectral tilt, stereo phase correlation, transient density, and pre/post-FX comparison).

### 11. Runtime AI Plugin & Synth Compilation (Architectural Patterns Only)
- **Publicly Studied References:** `k1ln/VibePlugin` *(AGPL-3.0 — architectural study only, zero code copied)*, `MomoPewpew/McpSynth`, `mard4/vital-mcp`.
- **Clean-Room Synthesis in `crates/moan-vibe-forge/`:** Prompt-to-DSP synthesis, closed-loop offline render + FFT/timbre evaluation (`match_audio`, `match_partials`, `match_harmonics`), and multi-slot live A/B comparison. Rather than embedding WASM/WebView or copying external runtimes, Moan implements an original `#![no_std]` 32-register/DAG bytecode DSP VM (`VibeForgeVm`) with bounded forward-only control flow, per-frame fuel limits, SexOS SASOS PKU arena isolation, an 8-slot equal-power A/B `TestBin`, and `.moanforge` bundles.

### 12. Eurorack, West Coast & Modular Synthesis (Published DSP Math & Open-Source Patterns)
- **Publicly Studied References:** `DISTRHO/cardinal` (`GPL-3.0-or-later`), `vcvrack` (`GPL-3.0-or-later`), `the-seekers-project/vBuchla-700`, `s1thlord/7MU009-Idon`, `stevelittlefish/unracked-vst`, `saustin2010/mpc-vst-denis`, `newdigate/eurorack-awesome`, `psykon/awesome-synth`, `landscape82/awesome-eurorack-modular-resources`.
- **Clean-Room Synthesis in `crates/moan-modular/` & `crates/moan-modular-bridge/`:** Standard `1V/oct` CV scaling, 16-channel polyphonic audio-rate patchbay (`BLOCK_FRAMES = 64`), off-thread graph compilation with atomic lock-free swaps, Thru-Zero linear FM, first-order antiderivative anti-aliased (`ADAA1`) multi-stage wavefolding with 2x adaptive oversampling, nonlinear optocoupler vactrol ODE lowpass gates, dual universal slope generators, fluctuating/quantized/stored uncertainty sources, zero-delay-feedback (ZDF) 4-pole ladder and Cytomic SVF filters, 64-mode sympathetic modal resonators, coupled bow/blow/strike physical waveguides, 32-grain stereo granular engines, and MIDI 1.0 / MPE / MIDI 2.0 UMP + UDP OSC 1.0/1.1 bridging. All modules and patches use original trademark-free Moan/EuropaRack names.

### 13. Legacy Hardware Circuit Schematics & Analog/Hybrid Topologies (Clean-Room Study Only)
- **Publicly Studied References:** `lemus-dev/lemus` *(AGPL-3.0 — circuit schematic transcriptions & published datasheet topologies studied only; strictly zero AGPL-3.0 code or proprietary ROMs copied)*.
- **Clean-Room Synthesis in `crates/symp-dsp/src/drums_vintage.rs` & `analog_classics.rs`:** Original zero-allocation `#![no_std]` pure-Rust implementations of bridged-T analog percussion, 6-oscillator Schmitt-trigger metallic banks, procedural 6-bit metallic hats/cymbals, Sallen-Key dual-filter topologies, 4-pole OTA/pole-mixing multimode filters, and poly-mod monosynth architectures under trademark-free SYMP names (`SYMP Rhythm 808/909/606`, `SYMP K-20 Dual-Filter`, `SYMP Mono-101`, `SYMP Mono-P1`, `SYMP Matrix-15`).

### 14. jamesondh/chimera-vocal-synth
- **Repository:** https://github.com/jamesondh/chimera-vocal-synth
- **License:** MIT License (`crates/symp-chimera/LICENSE`)
- **Usage in SYMP:** Integrated as `crates/symp-chimera` (`symp-chimera`) and bridged into Moan via `crates/moan-symp/src/chimera_bridge.rs` (`org.symp.chimera`, **SYMP Chimera Vocal**), providing FDTD physical-modeling vocal tract, glottis, and articulator voice synthesis.

### Cmajor Pro-54 (SYMP Poly-5 engine and factory bank)
- **Source:** https://github.com/cmajor-lang/cmajor/tree/main/examples/patches/Pro54 (Pro-54, Cmajor's open-source port of the Pro-53 DSP and its factory program bank)
- **License:** GNU General Public License v3.0 or later (`GPL-3.0-or-later`)
- **Copyright:** (C) 2024 Cmajor Software Ltd
- **Usage in SYMP:** Line-by-line Rust port of the Pro-54 engine as **SYMP Poly-5** (`crates/symp-dsp/src/poly5_pro.rs`) and its 512-program bank (`poly5_pro_presets.rs`, generated by `scripts/import_pro54_bank.py`; a few program names changed so no trademarks appear in the UI). Cmajor Software Ltd and the original authors do not endorse SYMP Poly-5. The `.syx` importer (`poly5_sysex.rs`) only reads files the user supplies; no third-party SysEx banks ship with SYMP.

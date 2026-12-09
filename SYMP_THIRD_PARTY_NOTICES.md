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
- **License:** GNU General Public License v3.0 (`GPL-3.0`)
- **Usage in SYMP:** Semi-modular 3-oscillator / 2-filter / 4-envelope / 4-LFO / 9-slot mod-matrix / 5-FX synthesizer architecture and 260 official GPL-3.0 factory patches imported cleanly into pure-Rust **SYMP Freyja** (`crates/symp-dsp/src/freyja.rs` and `crates/symp-dsp/src/freyja_presets.rs`).

## 5. Public-Domain / CC0 Acoustic & Wavetable Resources
- **Versilian Community Sample Library (VCSL) / VSCO-2-CE (`CC0-1.0`):** Used strictly for offline harmonic formant and HPSS breath/rosin spectral envelope extraction (`scripts/extract_sms_model.py`). No raw audio samples are shipped in SYMP.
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

<div align="center">

# MOAN STUDIO

### Pure-Rust Digital Audio Workstation &amp; Project SYMP Synthesis Suite
**Logic Noir + Liquid Glass on the surface · Lock-free 64-bit real-time audio underneath · 67 built-in zero-sample Rust instruments &amp; studio FX**

[![License: GPL-3.0-only](https://img.shields.io/badge/License-GPL--3.0--only-crimson.svg)](https://www.gnu.org/licenses/gpl-3.0)
[![Pure Rust](https://img.shields.io/badge/Built%20With-Pure%20Rust-orange.svg)](https://www.rust-lang.org/)
[![SYMP Suite](https://img.shields.io/badge/Project%20SYMP-67%20Plugins%20%7C%201%2C255%20Presets-amber.svg)](#project-symp--67-native-zero-sample-instruments--studio-fx)
[![RT Safety](https://img.shields.io/badge/Audio%20Thread-0%20Allocations-00b894.svg)](#engineering--real-time-guarantees)
[![Platforms](https://img.shields.io/badge/Platforms-macOS%20%7C%20Linux%20%7C%20Windows%20%7C%20SexOS-3b82f6.svg)](#releases--downloads)

<br />

<img src="docs/images/moan_studio_hero.jpg" alt="Moan Studio DAW running SYMP Horizon, SYMP Fami-8, SYMP Drums, SYMP Acoustic v2, SYMP Bubblegum FX, and Muse AI Mix Advisor" width="100%" />

*Moan Studio in Logic Noir / Liquid Glass mode — multi-track arrangement, floating **SYMP Horizon** dual-layer analog poly over modular mixer strips, and the **Muse AI &amp; Mix Advisor** spectral panel.*

</div>

---

## Releases &amp; Downloads

Prebuilt binaries and native OS packages are published on the [**Moan GitHub Releases**](https://github.com/xirtus/Moan/releases/latest) page across all four first-class platforms:

| Platform | Architecture | Package / Format | Audio &amp; GPU Backend | Download |
| :--- | :--- | :--- | :--- | :--- |
| **macOS** | Apple Silicon (`arm64`) &amp; Intel (`x86_64`) | `moan-studio-macos-arm64.tar.gz` · `x86_64.tar.gz` | CoreAudio · Metal (`wgpu`) | [Download for macOS](https://github.com/xirtus/Moan/releases/latest) |
| **Linux** | `x86_64` &amp; `ARM64` (`aarch64`) | `moan-studio-linux-x86_64.tar.gz` · `arm64.tar.gz` | PipeWire / ALSA / JACK · Vulkan | [Download for Linux](https://github.com/xirtus/Moan/releases/latest) |
| **Windows** | `x86_64` &amp; `ARM64` (`aarch64`) | `moan-studio-windows-x86_64.zip` · `arm64.zip` | WASAPI Exclusive/Shared · DX12/Vulkan | [Download for Windows](https://github.com/xirtus/Moan/releases/latest) |
| **SexOS** | `x86_64` SASOS (`x86_64` only) | `moan-symp-sexos-x86_64.tar.gz` (`#![no_std]` bundle) | Native `#![no_std]` Kernel Audio · `UiIR` | [Download for SexOS](https://github.com/xirtus/Moan/releases/latest) |

> **Zero Sample Bloat:** Every one of Moan's 67 **SYMP** instruments and studio FX is synthesized mathematically in real time — no 80 GB sample libraries, no DRM dongles, no cloud logins.

---

## Why Moan?

- **Logic Noir &amp; Liquid Glass Desktop UI (`crates/moan-studio`)**: Deep obsidian studio chrome with frosted translucent hardware overlays, Transport LCD, Arrangement/Tracks area, Inspector with dual channel strips, full Mixer with sends/buses/groups/VCA/automation, Piano Roll, Score view, Event List, Step Sequencer, Library &amp; Loop Browser, and 17+ built-in mixing processors.
- **Lock-Free 64-Bit Real-Time Engine (`crates/prowave-engine`)**: Sample-accurate transport, 64-bit internal summing, full plug-in delay compensation (PDC), out-of-process AU/VST3/CLAP/LADSPA plugin hosting (`prowave-plugin-host`), Flex Time/Pitch, Smart Tempo, and `.logicx` / GarageBand / SFZ / EXS / REX / MusicXML / GuitarPro importers.
- **Project SYMP Native Synthesis &amp; FX Suite (`52 Instruments + 15 Studio FX`)**: A clean-room, zero-dependency, zero-allocation pure-Rust collection of physical modeling, analog, wavetable, FM, granular, retro chip, and boutique studio FX engines with **1,255 built-in presets** and **49 bespoke Liquid Glass / vintage hardware faceplate skins**.
- **Muse AI Studio (`crates/moan-gen`)**: Zero-cost opt-in generative music &amp; mixing assistant toggled from the Control Bar (`Muse` pill) — prompt-to-track generation, 6-stem separation (Vocals, Drums, Bass, Chords, FX, Other), LRC lyrics sync, Natural-Language Studio Chat, and a 4-tier hardware budget (`Tier 0` instant pure-Rust 0 MB RAM → `Tier 1` external bridge → `Tier 2/3` local GGUF).
- **Ariel Vocal Synth (`crates/moan-core`)**: Native `#![no_std]` 48 kHz parallel-formant singing &amp; speech synthesizer (`Ariel` pill) with pitch, formant, vibrato, breathiness, and vocal effort controls.
- **EuropaRack West Coast &amp; Eurorack Modular (`crates/moan-modular`, `crates/moan-modular-bridge`, `crates/moan-studio`)**: 33-module 16-channel polyphonic `#![no_std]` modular engine with 16 factory patches (Thru-Zero Complex Dual Osc, ADAA1 Wavefolder, nonlinear Dual Vactrol LPG, Dual Slope Generator, Source of Uncertainty, Kinesthetic Touchplate Sequencer, plus 6 clean-room macro/modal/physical/granular DSP engines), lock-free off-thread graph swap, MIDI 1.0/MPE/MIDI 2.0 UMP + 1-click MIDI Learn, bidirectional UDP OSC 1.0/1.1, and a resource-frugal `wgpu` WGSL modular rack UI (with automatic 2D fallback and 0% idle GPU overhead).
- **Vibe Forge Runtime AI Synth &amp; FX VM (`crates/moan-vibe-forge`)**: Sandboxed `#![no_std]` 32-register/DAG bytecode DSP VM (`BlockInstrument` &amp; `BlockEffect`, 64 automatable parameters, bounded fuel/cycle watchdog, SexOS PKU arena support), closed-loop FFT/timbre refinement (`match_audio`, `match_partials`, `match_harmonics`), live 8-slot 10 ms crossfade A/B Test Bin, and `.moanforge` bundles.
- **Native DAW MCP Server &amp; Mix Doctor (`crates/moan-mcp`, `--mcp`)**: Built-in stdio JSON-RPC 2.0 MCP server (`moan-studio --mcp`) with atomic `snapshot -> validate -> apply -> readback -> rollback` transactions, musical DSL tools, 9 modular rack MCP tools, and an audio-aware Mix Doctor (BS.1770-4 LUFS, 4x true peak, crest factor, 6-band spectral tilt, stereo phase correlation, transient density, and pre/post-FX deltas).
- **First-Class SexOS SASOS Native (`apps/moan*`, `#![no_std]`)**: The exact same `#![no_std]` Rust DSP cores (`moan-core`, `symp-model`, `symp-dsp`, `moan-modular`, `moan-vibe-forge` VM) power desktop macOS/Linux/Windows and SexOS's non-POSIX Single-Address-Space OS (`sex-pdx`, `sexbell`, `SasosDmaRing`, `L1FusedBlock`, `SasosPluginDomain` PKU, `UiIR`) with bit-identical audio output.

---

## Project SYMP — 67 Native Zero-Sample Instruments &amp; Studio FX

**Project SYMP** is Moan's built-in, open-source (`GPL-3.0-only`), clean-room synthesis and studio effects ecosystem. Instead of shipping gigabytes of static recordings, SYMP models the **actual acoustic and circuit physics** — bowed waveguides, Webster horn FDTD brass tubes, 48-harmonic CC0-calibrated acoustic formants, nonlinear transistor/diode ladders, cycle-accurate 8-bit/16-bit console silicon, 2D Newtonian particle physics, and Bucket-Brigade Device (BBD) analog modulation — all in **zero-dependency Rust** with **0 audio-thread heap allocations** and **0.05%–2.5% single-core CPU** per voice.

### Photoreal Hardware &amp; Liquid Glass UI Concepts

<div align="center">
<table>
<tr>
<td width="50%" align="center">
  <img src="docs/images/symp_horizon_ui.jpg" alt="SYMP Horizon Dual-Layer Analog Poly Liquid Glass UI" width="100%" /><br />
  <b>SYMP Horizon</b> — <i>Walnut &amp; Obsidian Dual-Layer Analog Poly with Liquid Glass Header, Dual OLED Filter/Spectrum &amp; Touch Ribbon</i>
</td>
<td width="50%" align="center">
  <img src="docs/images/symp_fami8_ui.jpg" alt="SYMP Fami-8 1983 Japanese Beige 8-Bit Console APU UI" width="100%" /><br />
  <b>SYMP Fami-8</b> — <i>1983 Japanese Cream-Beige &amp; Burgundy 5-Channel 2A03 APU with Amber CRT Scope &amp; 16 Classic Video Game SFX</i>
</td>
</tr>
</table>
</div>

### Complete SYMP Instrument &amp; Studio FX Catalog (`67 Plugins` · `1,255 Presets`)

| Family | Count | Flagship SYMP Plugins &amp; Highlights |
| :--- | :---: | :--- |
| **Physical &amp; Acoustic Modeling** | **12** | **SYMP Acoustic v2** *(CC0-calibrated Violin, Cello, Trumpet, Trombone, Tenor Sax)* · **SYMP Resonator** *(9-model dual coupled modal resonator, 64 modes/voice)* · **SYMP Coupled-4** *(4-body energy-stable constraint physics)* · **SYMP Collide** *(2D Newtonian elastic particle-collision synth)* · **SYMP Trombone / Trumpet / Sax / Strings** · **SYMP Grand** · **SYMP Tine** · **SYMP Guitar** *(+ 48 imported `.thrl6p` rigs)* · **SYMP Bass** *(Split-Coil, Dual-Coil, Fretless, Upright, Aluminum Slap)* · **SYMP World** *(Shakuhachi, Duduk, Erhu, Oud, Koto/Sitar, Cimbalom + Tanpura)* |
| **Analog &amp; Hybrid Polysynths** | **15** | **SYMP Horizon** *(dual-layer ribbon brass/strings + ring mod)* · **SYMP OB-X** *(2-pole LP→Notch→HP morph SVF)* · **SYMP Poly-60** *(DCO + BBD chorus)* · **SYMP Mono-D** *(3-osc + 24 dB ladder)* · **SYMP Poly-5** *(Poly-Mod + sync)* · **SYMP Dualis** · **SYMP Monolith** · **SYMP SwarmSaw** · **SYMP Binaura** · **SYMP Acidic** · **SYMP Quadra-4** · **SYMP Borealis** · **SYMP Helios** · **SYMP Prism-K** · **SYMP Mirage-16** · **SYMP Nova-3** |
| **Semi-Modular, Wavetable &amp; FM** | **5** | **SYMP Freyja** *(3-osc, 2-filter, 9-slot mod matrix, **260 built-in GPL-3.0 patches** + native `.odin` binary importer)* · **SYMP Wave** *(10-level FFT mip-mapped wavetables, 7-voice unison, **44 presets** + `.vital` importer)* · **SYMP FM-6** *(6-op FM + 12-bit vintage DAC, **44 presets** + `.syx` cartridge importer)* · **SYMP Crystal-4** · **SYMP WestCoast** *(5-stage wavefolder, Vactrol LPG, $\phi$-ratio FM, **12 microtonal tunings**)* |
| **Retro Console &amp; Chiptune** | **3** | **SYMP Fami-8** *(cycle-accurate 1.789773 MHz 5-ch 2A03 APU + non-linear DAC + 16 instruments &amp; 16 classic game SFX)* · **SYMP FM-4** *(14-bit log-sin/exp 4-op OPN2 FM, all 8 SSG-EG modes, 9-bit Model 1 Ladder DAC, Dual Stack, `.tfi` importer)* · **SYMP ChipBox** *(10 retro sound-chip architectures + 60 Hz chord arp)* |
| **Granular, Spectral, Choir &amp; Cinema** | **8** | **SYMP Cloud** *(36-grain shimmer cloud)* · **SYMP ShimmerGrand** · **SYMP Mist** · **SYMP Abyss** *(4-algorithm spectral drone)* · **SYMP SpectraXY** *(2D XY 16-harmonic additive)* · **SYMP Choir** *(5-formant vocal choir)* · **SYMP Dread** · **SYMP Impact** · **SYMP Droplet** |
| **Drums, Percussion &amp; Generative** | **6** | **SYMP Band** *(16-bit seed generative 4-part band-in-a-box across 8 styles, `LeadYours` jam mode, 4 dry stems + 4-ch MIDI)* · **SYMP Drums** *(zero-sample Bessel/snare-rattle/bronze modal kit)* · **SYMP Piston** *(semi-modular analog perc + 8-step seq)* · **SYMP Fractura** *(6-ch industrial/sweetspot kit)* · **SYMP Arpeggia** · **SYMP Euclid** |
| **SYMP Studio FX Suite** | **15** | **SYMP GateVerb** *(80s gated drums + reverse lookahead swell + mod space)* · **SYMP Swirl** *(Through-Zero Tape Flanger + Servo Bounce + 24-stage Barberpole Phaser)* · **SYMP Bubblegum** *(parallel BBD Chorus+Flange Hybrid + $\pm 105\%$ liquid steel-drum feedback)* · **SYMP Swarm** *(8-voice 3D Doppler + binaural ITD + 12-pole Hilbert SSB freq shifter)* · **SYMP Dynamics** *(FET All-Buttons, T4B Opto, Bus Glue, Upward Reverse Expander)* · **SYMP FilterLab** *(4-slot Stereo/M-S ZDF, Diode Scream, Vowel Morph, 16-step seq)* · **SYMP Reel3** *(3-head tape echo)* · **SYMP SidePulse** · **SYMP ChronoVerb** · **SYMP TapeBrake** · **SYMP TouchPad** · **SYMP Hall** · **SYMP Space16** *(16-ch Hadamard FDN)* · **SYMP GrainDelay** · **SYMP Console** *(+ **159 imported MIT FX presets**)* |

---

## Architecture

```mermaid
flowchart TB
    subgraph UI["Presentation Layer (Liquid Glass / Logic Noir)"]
        Desktop["Moan Studio Desktop<br/>(egui + wgpu · macOS / Linux / Windows)"]
        SexUI["SexOS Native UI<br/>(UiIR · sex-pdx · sexbell)"]
    end

    subgraph Engine["Real-Time Lock-Free Audio Core (0 Allocations)"]
        Prowave["prowave-engine<br/>64-bit Summing · Multi-Core DAG · Silence Gating"]
        SYMP["Project SYMP &amp; Vibe Forge<br/>#![no_std] DSP · 67 SYMP Plugins · Bytecode DSP VM"]
        Core["moan-core / moan-modular<br/>Ariel Vocal Synth · EuropaRack 33-Module West Coast Patchbay"]
    end

    subgraph AI["Opt-In Creative, Mixing &amp; Protocol Layer"]
        Muse["Muse AI Studio (moan-gen)<br/>Tier 0 (0 MB) → Local GGUF · 6-Stem Split"]
        Mcp["moan-mcp &amp; moan-modular-bridge<br/>Stdio JSON-RPC 2.0 · Mix Doctor · MIDI 2.0/MPE · UDP OSC"]
    end

    Desktop --> Prowave
    SexUI --> SYMP
    SexUI --> Core
    Prowave --> SYMP
    Prowave --> Core
    Muse -. "MIDI / Stems / Hints" .-> Prowave
    Mcp -. "Atomic Transactions / CV / OSC" .-> Prowave
    Mcp -. "Patch Swap / SPSC" .-> Core
```

---

## Engineering &amp; Real-Time Guarantees

Every SYMP instrument and effect is verified by an automated **Anti-Goodhart DSP Gauntlet** (`160/160` passing tests):

- **Hard `0`-Allocation Audio Thread**: Enforced via thread-local counting `GlobalAlloc` across `process()`, `process_stereo()`, `set_param()`, and `load_preset()`.
- **Prime Block-Size Invariance**: Bit-exact / $\le 10^{-6}$ equivalence across prime block sizes (`13`, `37`, `64`, `127`, `257`).
- **Aliasing &amp; Stability Floors**: 10-level FFT mip-mapped wavetables ($\le -75\text{ dB}$ aliasing floor at 15 kHz), overflow-safe ADAA1 `tanh`, TPT ZDF filters, and 2-second max-feedback self-oscillation ceiling checks (`peak <= 1.0`, zero NaNs/Infs).
- **Multi-Sample-Rate Determinism**: Verified bit-identical across replays &amp; `reset()`, and timbre-invariant from `44.1 kHz` to `192 kHz`.

---

## Build From Source

### macOS / Linux / Windows

On Debian 12, the Linux binary uses `libasound2`, `libudev1`, and `libxkbcommon0`. For an X11 session, also install `libxkbcommon-x11-0`. The renderer needs a Vulkan or OpenGL driver, such as Mesa on Linux.

```bash
# Clone Moan Studio
git clone https://github.com/xirtus/Moan.git
cd Moan

# Run Moan Studio natively (CoreAudio / PipeWire-ALSA / WASAPI + wgpu)
cargo run --release

# Or run a debug build
cargo run -p moan-studio

# Capture a headless UI screenshot
cargo run -p moan-studio -- --screenshot /tmp/moan.png

# Run the built-in stdio JSON-RPC 2.0 MCP server
cargo run -p moan-studio -- --mcp
```

### SexOS Native (`#![no_std]`)

The `#![no_std]` pure-Rust DSP crates (`crates/moan-core`, `crates/symp-model`, `crates/symp-dsp`, `crates/moan-modular`, `crates/moan-vibe-forge` VM core, `crates/moan-gen`, `crates/moan-plugin`, `crates/moan-export`) and native SexOS bundles (`apps/moan*`) compile directly against the SexOS SASOS microkernel toolchain (`sex-pdx` / `sexbell` / `UiIR` / `SasosDmaRing` / PKU domains). See `docs/AI_MODULAR_ARCHITECTURE_REPORT.md` and `docs/SEXOS_SASOS_AUDIO_ARCHITECTURE.md` for full contracts and cycle budgets.

---

## License &amp; Attribution

Moan Studio and Project SYMP are licensed under **GPL-3.0-only**.

- Moan Studio's desktop UI shell, real-time audio engine, and format importers build upon [Pro-Wave](https://github.com/fabox-os/Pro-Wave) (`GPL-3.0-or-later`, Copyright (C) 2026 the ProWave contributors; see `LICENSE-PROWAVE`).
- Project SYMP, `moan-mcp`, `moan-vibe-forge`, `moan-modular`, and `moan-modular-bridge` are clean-room `GPL-3.0-only` Rust implementations grounded in peer-reviewed acoustic modeling research and open-source architectural/DSP-math inspirations (zero AGPL-3.0 or proprietary code copied; full notices preserved in `SYMP_THIRD_PARTY_NOTICES.md`).

# Moan Studio

**Moan** is a pure-Rust digital audio workstation designed for **macOS, Linux, Windows, and SexOS**: Logic Noir aesthetic and workflow on the surface, real-time lock-free audio engine underneath, and native AI/vocal/modular superpowers built in.

## Highlights

- **Logic Noir Desktop UI (`crates/moan-studio`)**: Deep obsidian studio chrome, Transport LCD, Arrangement/Tracks area, Inspector with dual channel strips, full Mixer with sends/buses/groups/VCA/automation, Piano Roll, Score view, Event List, Step Sequencer, Library & Loop Browser, and 17+ built-in DSP effects (Channel EQ, Multi-Band EQ, Pult EQ, Kestrel EQ, Compressor, Multi-Band Compressor, Noise Gate, Limiter, Space Designer convolution reverb, Tape Delay, Chorus, Phaser, Overdrive, Amp Designer, and more).
- **Real-Time Lock-Free Audio Engine (`crates/prowave-engine`)**: Sample-accurate transport, 64-bit summing, plug-in delay compensation, out-of-process AU/VST3/CLAP/LADSPA plugin hosting (`prowave-plugin-host`), Flex Time/Pitch, Smart Tempo, and `.logicx`/GarageBand/SFZ/EXS/REX/MusicXML/GuitarPro importers.
- **Muse AI Studio (`crates/moan-gen`)**: Zero-cost opt-in generative music suite toggled from the Control Bar (`Muse` pill). Supports prompt-to-track generation, 6-stem separation (Vocals, Drums, Bass, Chords, FX, Other), LRC lyrics sync, Natural-Language Studio Chat, and a 4-tier hardware budget (Tier 0 instant pure-Rust 0 MB RAM -> Tier 1 ACE-Step / Suno bridge -> Tier 2/3 local GGUF).
- **Ariel Vocal Synth (`crates/moan-core`)**: Native `#![no_std]` 48 kHz parallel-formant singing & speech synthesizer (`Ariel` pill) with presets, pitch/formant/vibrato/breathiness/effort controls, and one-click render to timeline.
- **EuropaRack Modular (`crates/moan-modular`)**: 19-module polyphonic Eurorack patchbay (`Rack` pill) with Dark Room mode, 6 factory patches, live module parameter controls, and 64-frame block rendering straight to timeline.
- **SexOS Microkernel Compatibility (`apps/moan*`, `crates/moan-core`, `crates/moan-gen`, `crates/moan-modular`, `crates/moan-plugin`, `crates/moan-export`)**: The `#![no_std]` core crates and SexOS native apps live right alongside the desktop studio so SexOS stays in sync.

## Run on macOS / Linux / Windows

```bash
# Run Moan Studio natively (CoreAudio / ALSA / WASAPI + wgpu)
cargo run --release

# Or debug build
cargo run -p moan-studio

# Capture a headless screenshot
cargo run -p moan-studio -- --screenshot /tmp/moan.png
```

## License & Attribution

Moan is licensed under **GPL-3.0-only**.
Moan Studio's desktop UI shell, real-time audio engine, and format importers build upon [Pro-Wave](https://github.com/fabox-os/Pro-Wave) (GPL-3.0-or-later, Copyright (C) 2026 the ProWave contributors; see `LICENSE-PROWAVE`).

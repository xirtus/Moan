# NOTICE — symp-riptide (engine)

SYMP Riptide is a native Rust synthesizer for Moan and SexOS. Its engine is a port of the
synthesizer core of **Surge XT** and is distributed under the GNU General Public License,
version 3 or later (GPL-3.0-or-later). Surge XT and the Surge Synth Team do not endorse SYMP
Riptide; the name "Surge" is theirs and appears only in these notices.

## Upstream sources

| Rust file | Upstream file(s) | Copyright |
|---|---|---|
| `src/voice.rs` | `src/common/dsp/SurgeVoice.cpp/.h`, `SurgeVoiceState.h`, `dsp/utilities/CXOR.h` | Surge Synth Team (2018–2026); Claes Johanson / Vember Audio (2004–2018) |
| `src/synth.rs` | `src/common/SurgeSynthesizer.cpp/.h` (note handling, voice management, `processControl`, `process`, `loadFx`), `SurgePatch.cpp` (`copy_scenedata`, routing lists) | Surge Synth Team; Claes Johanson / Vember Audio |
| `src/filter_chain.rs` | `src/common/dsp/QuadFilterChain.cpp/.h` | Surge Synth Team; Claes Johanson / Vember Audio |
| `src/tilt_noise.rs` | sst-basic-blocks `dsp/FastTiltNoiseFilter`, Surge `VoiceTiltNoiseAdapter` | Surge Synth Team |
| `src/scene_mod.rs`, `src/modulators/*` | `src/common/dsp/modulators/*` (ADSR, LFO, step sequencer, MSEG, controllers, macros, random / alternate) | Surge Synth Team; Claes Johanson / Vember Audio |
| `src/formula/*` | `src/common/dsp/modulators/FormulaModulationHelper.cpp` (Lua evaluator) | Surge Synth Team |
| `src/osc_dispatch.rs`, `src/statics.rs` | `src/common/dsp/Oscillator.cpp` (`spawn_osc`), `Effect.cpp` (`spawn_effect`) | Surge Synth Team; Claes Johanson / Vember Audio |
| `src/instrument.rs`, `src/wsbind.rs` | SYMP code (no upstream source) | SYMP |

The oscillator, filter, waveshaper and effect crates under `crates/riptide/` each carry their own
`NOTICE.md` with the upstream files they port, including MIT-licensed code from Mutable
Instruments (Emilie Gillet) in `twist/`, Airwindows (Chris Johnson) in `airwindows/`, and
ChowDSP (Jatin Chowdhury) in `fx-chow/`.

## What this means

SYMP Riptide is free software. Anyone who receives it, in source or binary form, may use,
study, change and redistribute it, and must be able to get the complete corresponding source
under the same licence. Distributing Riptide (or Moan or SexOS with Riptide inside) means
shipping or offering that source and keeping these notices.

Surge XT: https://github.com/surge-synthesizer/surge — GPL-3.0-or-later.
Full licence text: https://www.gnu.org/licenses/gpl-3.0.txt (and `osc-a/NOTICE.md` in this tree).

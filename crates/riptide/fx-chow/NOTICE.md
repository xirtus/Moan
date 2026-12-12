# symp-riptide-fx-chow: notices

This crate is a Rust port of the ChowDSP effects in Surge XT
(`src/common/dsp/effects/chowdsp/`), plus private copies of a few Surge Synth Team
library primitives. The crate as a whole is distributed under **GPL-3.0-or-later**.

## Surge XT (GPL-3.0-or-later)

Every upstream file below carries the Surge XT header:

> Copyright 2018-2024, various authors, as described in the GitHub transaction log.
> Surge XT is released under the GNU General Public Licence v3 or later (GPL-3.0-or-later).
> All source for Surge XT is available at https://github.com/surge-synthesizer/surge

The ChowDSP effects were written by Jatin Chowdhury (Chowdhury-DSP) and contributed to Surge XT.

| Upstream file | Rust file | Licence |
|---|---|---|
| `chowdsp/CHOWEffect.h/.cpp` | `src/chow.rs` | GPL-3.0-or-later |
| `chowdsp/ExciterEffect.h/.cpp` | `src/exciter_effect.rs` | GPL-3.0-or-later |
| `chowdsp/NeuronEffect.h/.cpp` | `src/neuron.rs` | GPL-3.0-or-later |
| `chowdsp/TapeEffect.h/.cpp` | `src/tape_effect.rs` | GPL-3.0-or-later |
| `chowdsp/SpringReverbEffect.h/.cpp` | `src/spring_reverb_effect.rs` | GPL-3.0-or-later |
| `chowdsp/exciter/LevelDetector.h/.cpp` | `src/exciter/level_detector.rs` | GPL-3.0-or-later |
| `chowdsp/shared/SmoothedValue.h` | `src/shared/smoothed_value.rs` | GPL-3.0-or-later, contains JUCE code under ISC (below) |
| `chowdsp/shared/chowdsp_DelayLine.h/.cpp`, `chowdsp_DelayInterpolation.h` | `src/shared/delay_line.rs` | GPL-3.0-or-later (modified from JUCE's `dsp::DelayLine`, see below) |
| `chowdsp/shared/Oversampling.h` | `src/shared/oversampling.rs` | GPL-3.0-or-later |
| `chowdsp/shared/chowdsp_IIR.h`, `BilinearUtils.h`, `Shelf.h` | `src/shared/iir.rs` | GPL-3.0-or-later |
| `chowdsp/shared/FIRFIlter.h` | `src/shared/fir_filter.rs` | GPL-3.0-or-later |
| `chowdsp/shared/StateVariableFilter.h/.cpp` | `src/shared/state_variable_filter.rs` | GPL-3.0-or-later |
| `chowdsp/tape/HysteresisOps.h` | `src/tape/hysteresis_ops.rs` | GPL-3.0-or-later |
| `chowdsp/tape/HysteresisProcessing.h/.cpp` | `src/tape/hysteresis_processing.rs` | GPL-3.0-or-later |
| `chowdsp/tape/HysteresisProcessor.h/.cpp` | `src/tape/hysteresis_processor.rs` | GPL-3.0-or-later |
| `chowdsp/tape/LossFilter.h/.cpp` | `src/tape/loss_filter.rs` | GPL-3.0-or-later |
| `chowdsp/tape/ToneControl.h/.cpp` | `src/tape/tone_control.rs` | GPL-3.0-or-later |
| `chowdsp/tape/DegradeFilter.h`, `DegradeNoise.h`, `DegradeProcessor.h/.cpp` | `src/tape/degrade.rs` | GPL-3.0-or-later |
| `chowdsp/tape/ChewDropout.h`, `ChewProcessor.h/.cpp` | `src/tape/chew.rs` | GPL-3.0-or-later |
| `chowdsp/spring_reverb/SchroederAllpass.h` | `src/spring_reverb/schroeder_allpass.rs` | GPL-3.0-or-later |
| `chowdsp/spring_reverb/ReflectionNetwork.h` | `src/spring_reverb/reflection_network.rs` | GPL-3.0-or-later |
| `chowdsp/spring_reverb/SpringReverbProc.h/.cpp` | `src/spring_reverb/spring_reverb_proc.rs` | GPL-3.0-or-later |

Not ported (used only by the BBD Ensemble effect, which another crate owns):
`chowdsp/bbd_utils/*` (GPL-3.0-or-later), `chowdsp/shared/wdf.h`, `wdf_sse.h`
(GPL-3.0-or-later) and `chowdsp/shared/omega.h` (MIT, Copyright (C) 2019 Stefano D'Angelo).

## Surge Synth Team libraries (GPL-3.0-or-later)

Private copies in `src/local_bb/` (marked `TODO(dedupe): move to core::bb`):

| Upstream | Rust file |
|---|---|
| `sst-basic-blocks` `dsp/BlockInterpolators.h` (`lipol_sse`, scalar `lipol`), `dsp/MidSide.h` | `src/local_bb/lipol.rs` |
| `sst-filters` `BiquadFilter.h` | `src/local_bb/biquad.rs` |
| `sst-filters` `HalfRateFilter.h` | `src/local_bb/halfrate.rs` |
| `sst-basic-blocks` `modulators/FXModControl.h` | `src/local_bb/fx_mod_control.rs` |
| `sst-basic-blocks` `dsp/FastMath.h` (`fasttanh`, `fasttan`), `dsp/Clippers.h` | `src/local_bb/mod.rs` |

> Copyright 2019-2025, various authors, as described in the GitHub transaction log.
> Released under the GNU General Public Licence v3 or later (GPL-3.0-or-later).

## JUCE (ISC)

`SmoothedValue.h` (and, in modified form, the delay line) contain code from the JUCE library:

> This file is part of the JUCE library.
> Copyright (c) 2020 - Raw Material Software Limited
>
> JUCE is an open source library subject to commercial or open-source licensing.
>
> The code included in this file is provided under the terms of the ISC license
> http://www.isc.org/downloads/software-support-policy/isc-license. Permission
> To use, copy, modify, and/or distribute this software for any purpose with or
> without fee is hereby granted provided that the above copyright notice and
> this permission notice appear in all copies.
>
> JUCE IS PROVIDED "AS IS" WITHOUT ANY WARRANTY, AND ALL WARRANTIES, WHETHER
> EXPRESSED OR IMPLIED, INCLUDING MERCHANTABILITY AND FITNESS FOR PURPOSE, ARE
> DISCLAIMED.

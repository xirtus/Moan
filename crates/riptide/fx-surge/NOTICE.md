# symp-riptide-fx-surge: notices

This crate is a Rust port of a set of Surge XT effects (`src/common/dsp/effects/`), plus private
copies of the Surge Synth Team library primitives they use (`src/local_bb/`, marked
`TODO(dedupe)`). The crate as a whole is distributed under **GPL-3.0-or-later**.

## Surge XT (GPL-3.0-or-later)

Every upstream Surge XT file below carries this header:

> Copyright 2018-2024, various authors, as described in the GitHub transaction log.
> Surge XT is released under the GNU General Public Licence v3 or later (GPL-3.0-or-later).
> All source for Surge XT is available at https://github.com/surge-synthesizer/surge
>
> Surge was a commercial product from 2004-2018, copyright and ownership held by Claes
> Johanson at Vember Audio during that period. Claes made Surge open source in September
> 2018.

The Surge Synth Team libraries (sst-basic-blocks, sst-filters, sst-waveshapers) are also
GPL-3.0-or-later, Copyright the Surge Synth Team (with code that came from Surge, Copyright
Claes Johanson / Vember Audio before 2018).

| Upstream file | Rust file |
|---|---|
| `effects/DistortionEffect.{h,cpp}` | `src/distortion.rs` |
| `effects/ParametricEQ3BandEffect.{h,cpp}` | `src/parametric_eq3band.rs` |
| `effects/GraphicEQ11BandEffect.{h,cpp}` | `src/graphic_eq11band.rs` |
| `effects/FrequencyShifterEffect.{h,cpp}` | `src/frequency_shifter.rs` |
| `effects/ConditionerEffect.{h,cpp}` | `src/conditioner.rs` |
| `effects/VocoderEffect.{h,cpp}`, `filters/VectorizedSVFilter.{h,cpp}` | `src/vocoder.rs` |
| `effects/RingModulatorEffect.{h,cpp}` | `src/ring_modulator.rs` |
| `effects/ResonatorEffect.{h,cpp}` | `src/resonator.rs` |
| `effects/BBDEnsembleEffect.{h,cpp}` | `src/bbd_ensemble.rs` |
| `effects/CombulatorEffect.{h,cpp}` | `src/combulator.rs` |
| `effects/WaveShaperEffect.{h,cpp}` | `src/wave_shaper.rs` |
| `effects/MSToolEffect.{h,cpp}` | `src/ms_tool.rs` |
| `effects/AudioInputEffect.{h,cpp}` | `src/audio_input.rs` |
| `effects/ConvolutionEffect.{h,cpp}` | `src/convolution.rs`, `src/ir_loader.rs` |
| `oscillators/SineOscillator.cpp` (`valueFromSinAndCos`), sst-basic-blocks `dsp/FastMath.h` | `src/local_bb/sine_shapes.rs` |
| sst-filters `BiquadFilter.h` | `src/local_bb/biquad.rs` |
| sst-filters `HalfRateFilter.h` | `src/local_bb/halfrate.rs` |
| sst-filters `FilterCoefficientMaker{.h,_Impl.h}`, `QuadFilterUnit_Impl.h` (parts) | `src/local_bb/filter_coeff.rs` |
| sst-filters `CytomicTilt.h` | `src/local_bb/tilt.rs` |
| sst-basic-blocks `dsp/BlockInterpolators.h`, `dsp/Lag.h` | `src/local_bb/lipol.rs` |
| sst-basic-blocks `dsp/CorrelatedNoise.h` | `src/local_bb/noise.rs` |
| sst-basic-blocks `dsp/QuadratureOscillators.h` | `src/local_bb/osc.rs` |
| sst-basic-blocks `modulators/FXModControl.h`, Surge `dsp/SSESincDelayLine.h` | `src/local_bb/fx_mod_control.rs` |
| sst-basic-blocks `dsp/MidSide.h`, `dsp/Clippers.h`, `mechanics/block-ops.h`; Surge `DSPUtils.h`, `basic_dsp.h`, `Parameter::set_extend_range` | `src/local_bb/misc.rs` |
| sst-waveshapers (all shapers used by the distortion and waveshaper effects) | `src/local_bb/waveshapers.rs` |

## ChowDSP (GPL-3.0-or-later)

`src/local_bb/bbd.rs` ports `effects/chowdsp/bbd_utils/BBDDelayLine.{h,cpp}`,
`BBDFilterBank.h`, `BBDNonlin.h`, `chowdsp/shared/wdf_sse.h` and `utilities/SSEComplex.h`,
written by Jatin Chowdhury (Chowdhury-DSP) and contributed to Surge XT under
GPL-3.0-or-later.

## omega.h (MIT)

`omega2` in `src/local_bb/bbd.rs` is ported from `chowdsp/shared/omega.h`:

> Copyright (C) 2019 Stefano D'Angelo
>
> Permission is hereby granted, free of charge, to any person obtaining a copy of this
> software and associated documentation files (the "Software"), to deal in the Software
> without restriction, including without limitation the rights to use, copy, modify, merge,
> publish, distribute, sublicense, and/or sell copies of the Software, and to permit persons
> to whom the Software is furnished to do so, subject to the following conditions:
>
> The above copyright notice and this permission notice shall be included in all copies or
> substantial portions of the Software.
>
> THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR IMPLIED,
> INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY, FITNESS FOR A PARTICULAR
> PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE AUTHORS OR COPYRIGHT HOLDERS BE LIABLE
> FOR ANY CLAIM, DAMAGES OR OTHER LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR
> OTHERWISE, ARISING FROM, OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER
> DEALINGS IN THE SOFTWARE.
>
> NOTE: code has been modified significantly by Jatin Chowdhury

## FFTConvolver design (MIT)

`src/local_bb/fft_convolver.rs` is a new implementation, but its uniformly partitioned
`FFTConvolver` / `TwoStageFFTConvolver` structure follows HiFi-LoFi's FFTConvolver, which
the pffft fork used by Surge XT builds on:

> Copyright (c) 2017 HiFi-LoFi
>
> Permission is hereby granted, free of charge, to any person obtaining a copy of this
> software and associated documentation files (the "Software"), to deal in the Software
> without restriction, including without limitation the rights to use, copy, modify, merge,
> publish, distribute, sublicense, and/or sell copies of the Software, and to permit persons
> to whom the Software is furnished to do so, subject to the following conditions:
>
> The above copyright notice and this permission notice shall be included in all copies or
> substantial portions of the Software.
>
> THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR IMPLIED,
> INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY, FITNESS FOR A PARTICULAR
> PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE AUTHORS OR COPYRIGHT HOLDERS BE LIABLE
> FOR ANY CLAIM, DAMAGES OR OTHER LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR
> OTHERWISE, ARISING FROM, OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER
> DEALINGS IN THE SOFTWARE.

No pffft code is included; the FFT is a plain radix-2 real FFT written for this crate.

## r8brain (MIT), reference only

Upstream resamples impulse responses with r8brain-free-src's `CDSPResampler`
(Copyright Aleksey Vaneev, MIT). `src/local_bb/resample.rs` is a separate Kaiser-windowed
sinc resampler written for this crate; no r8brain code is included.

## JUCE fast sine/cosine

The `fastsin` / `fastcos` Padé approximants (via sst-basic-blocks `FastMath.h`) follow JUCE's
`FastMathApproximations` (Raw Material Software). Only the published rational coefficients
are used.

## Ring modulator model

The ring modulator follows J. Parker, "A simple digital model of the diode-based
ring-modulator", Proc. DAFx-11 (2011), as implemented in Surge XT.

## Impulse responses

This crate bundles no impulse responses. `ir_loader::parse_wav` reads IRs supplied at run
time. See the crate report for which Surge XT factory IRs could be bundled and under what
terms.

# Notices for symp-riptide-filters

This crate is a Rust port of two Surge Synth Team libraries. The port as a whole is
licensed GPL-3.0-or-later. The full GPL-3.0 text is in the upstream `LICENSE.md` files
below, and at <https://www.gnu.org/licenses/gpl-3.0.txt>.

## sst-filters

- Source: <https://github.com/surge-synthesizer/sst-filters>
- Copyright 2019-2025, various authors, as described in the GitHub transaction log
  (the Surge Synth Team).
- Licence: GNU General Public License, version 3 or later.
- Some of these filters originated in the version of Surge that Claes Johanson / Vember Audio
  open-sourced in 2018. That includes the SVF, IIR, legacy ladder, comb and S&H kernels, plus
  the HalfRateFilter and BiquadFilter.
- The OB-Xd filters adapt <https://github.com/reales/OB-Xd> (`Source/Engine/Filter.h`,
  GPL-3.0). The K35 and diode ladder filters adapt Odin 2
  (<https://github.com/TheWaveWarden/odin2>, GPL-3.0). Both came in through sst-filters
  under GPL-3.0-or-later.
- The Cytomic SVF (`CytomicSVF.h`, `CytomicSVFQuadForm.h`, `CytomicSVFCascade*.h`,
  `CytomicTilt.h`, `FastTiltNoiseFilter.h`) follows Andy Simper's (Cytomic) published
  technical papers. Upstream notes that Andy made this work available to everyone, so those
  headers may also be used in an MIT-licensed context. In this crate they are distributed
  under GPL-3.0-or-later with the rest.

### Runge-Kutta vintage ladder (`models/vintage_ladders.rs`, `rk`)

The upstream code is modified from a Miller Puckette original, which carries this notice:

> Copyright (c) 2015, Miller Puckette. All rights reserved.
>
> Redistribution and use in source and binary forms, with or without
> modification, are permitted provided that the following conditions are met:
> * Redistributions of source code must retain the above copyright notice, this
>   list of conditions and the following disclaimer.
> * Redistributions in binary form must reproduce the above copyright notice,
>   this list of conditions and the following disclaimer in the documentation
>   and/or other materials provided with the distribution.
>
> THIS SOFTWARE IS PROVIDED BY THE COPYRIGHT HOLDERS AND CONTRIBUTORS "AS IS"
> AND ANY EXPRESS OR IMPLIED WARRANTIES, INCLUDING, BUT NOT LIMITED TO, THE
> IMPLIED WARRANTIES OF MERCHANTABILITY AND FITNESS FOR A PARTICULAR PURPOSE ARE
> DISCLAIMED. IN NO EVENT SHALL THE COPYRIGHT HOLDER OR CONTRIBUTORS BE LIABLE
> FOR ANY DIRECT, INDIRECT, INCIDENTAL, SPECIAL, EXEMPLARY, OR CONSEQUENTIAL
> DAMAGES (INCLUDING, BUT NOT LIMITED TO, PROCUREMENT OF SUBSTITUTE GOODS OR
> SERVICES; LOSS OF USE, DATA, OR PROFITS; OR BUSINESS INTERRUPTION) HOWEVER
> CAUSED AND ON ANY THEORY OF LIABILITY, WHETHER IN CONTRACT, STRICT LIABILITY,
> OR TORT (INCLUDING NEGLIGENCE OR OTHERWISE) ARISING IN ANY WAY OUT OF THE USE
> OF THIS SOFTWARE, EVEN IF ADVISED OF THE POSSIBILITY OF SUCH DAMAGE.

## sst-waveshapers

- Source: <https://github.com/surge-synthesizer/sst-waveshapers>
- Copyright 2018-2025, various authors, as described in the GitHub transaction log
  (the Surge Synth Team).
- Licence: GNU General Public License, version 3 or later.
- `crates/riptide/core/src/ws_tables.rs` ports the Surge waveshaper tables
  (`WaveshaperTables.h`) under the same licence.

## sst-basic-blocks (helpers in `src/local_bb.rs`)

- Source: <https://github.com/surge-synthesizer/sst-basic-blocks>
- Copyright the Surge Synth Team. GPL-3.0-or-later.
- FastMath approximations, clippers and sinc-table helpers.

# symp-riptide-airwindows: notices

This crate is part of SYMP Riptide and is licensed **GPL-3.0-or-later**.

## Surge XT

`src/effect.rs`, `src/registry.rs`, `src/base.rs` and the Surge adaptations inside
`src/algos/*` port code from Surge XT (`src/common/dsp/effects/airwindows/AirWindowsEffect.*`,
`libs/airwindows/include/airwindows/AirWinBaseClass.h`,
`libs/airwindows/src/AirWinBaseClass_pluginRegistry.cpp` and the Surge changes to the Airwindows
sources). Surge XT is Copyright 2018-2026 the Surge Synth Team and various authors, and
2004-2018 Claes Johanson / Vember Audio, released under the GNU General Public Licence v3 or
later (https://www.gnu.org/licenses/gpl-3.0.en.html).

## Airwindows

The 75 algorithms in `src/algos/` are translations of the Airwindows plugins by Chris Johnson
(https://github.com/airwindows/airwindows), as adapted in Surge XT's `libs/airwindows`, which is
released under the MIT licence:

```
MIT License

Copyright (c) 2018 Chris Johnson

Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE.
```

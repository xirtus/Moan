# SYMP HexaFM — pure-Rust port of Dexed

`engine/` (`symp-hexafm`) is a line-for-line Rust port of the Dexed 6-operator FM engine:

| Rust | Ported from | Licence |
|---|---|---|
| `tables.rs`, `env.rs`, `pitchenv.rs`, `lfo.rs`, `note.rs`, `core.rs` (Modern) | MSFA (Music Synthesizer for Android), Copyright 2012-2016 Google Inc., with Dexed changes by Pascal Gauthier | Apache-2.0 |
| `note.rs` portamento | Jean Pierre Cimalando | Apache-2.0 |
| `core.rs` Mark I + OPL engines, `fx.rs`, voice allocation in `lib.rs`, `cart.rs` | Dexed, Copyright 2013-2026 Pascal Gauthier and contributors; filter from OB-Xd by Filatov Vadim | GPL-3 |
| `banks/` | Dexed `assets/builtin_pgm.zip`: Dexed_01 + SynprezFM_01..32 (Jean-Marc Desprez) | shipped with Dexed (GPL-3 repo) |

Upstream checked: github.com/asb2m10/dexed @ c314161a (2026-11-25). The whole crate is GPL-3.0-or-later.

## Verification

`scripts/dexed-reference-harness/` builds Dexed's own C++ core (msfa + EngineMkI/EngineOpl,
no JUCE) and `scripts/sweep.sh` compares it with `examples/refrender.rs`: every one of the 1,056
factory voices, on all three engines, at four note/velocity/mod-wheel settings (12,672 renders)
is bit-identical. `tests/engine.rs` pins three of those as golden hashes.

Deliberate differences from Dexed: the 16-bit output clip's negative branch is fixed (Dexed
writes +0x8000), voices that have finished are skipped instead of rendered silent, there is no
MPE/MTS-ESP/Scala yet, and the mod wheel defaults to range 50 → pitch, aftertouch to 50 → amp
(Dexed defaults both to off).

Not included: the jphaenlin DX7-patches collection in `symp/research/presets` (no licence file).
Any DX7 .syx can still be loaded at runtime (`cart::parse`).

## Regenerating
`python3 scripts/gen_hexafm.py engine/banks engine/src` rewrites `presets.rs` and `params.rs`.
WASM: `cargo build -p symp-hexafm-web --release --target wasm32-unknown-unknown`.

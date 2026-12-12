# SYMP Riptide preset and wavetable bank: sources and licences

All bank content comes from the Surge XT repository (`resources/data/`, `resources/surge-shared/windows.wt`)
and is converted by `tools/build_banks.py`. Surge XT is GPL-3.0-or-later (root `LICENSE`). The content
folders have no separate licence file, so they are distributed under the repository's GPL-3.0-or-later,
which SYMP Riptide is also under. Some patches add a `license` attribute (CC0); that is more permissive
and kept in the bank metadata. Upstream issue #6741 discusses relicensing the content (the maintainers
lean towards CC0). Author credits are kept in each patch's `<meta author>` and shown by
`PresetInfo::author`. Folder names (the credited author or set) are kept in `PresetInfo::folder` and
`WavetableInfo::category`.

**Nothing is excluded.** `EXCLUDE_PATCH_FOLDERS` / `EXCLUDE_WT_FOLDERS` in the tool exist for later
decisions.

## Patches (3563)

| Folder | Patches | Author(s) in metadata | `license` attribute | Decision |
|---|---|---|---|---|
| patches_factory | 641 | Claes Johanson / Vember Audio, Surge Synth Team, Fred Cormier | 17 CC0 | include (GPL-3) |
| A.Liv | 21 | A.Liv | 21 CC0 | include |
| Aleksey Zhehanov | 46 | Aleksey Zhehanov | none | include (GPL-3); some carry convolution IRs, bundled |
| Altenberg | 51 | Altenberg | none | include |
| Argitoth | 27 | Argitoth | none | include |
| Black-Sided Sun | 47 | Black-Sided Sun | 47 CC0 | include |
| Bluelight | 97 | Bluelight | none | include |
| Cybersoda | 91 | Cybersoda | none | include |
| Damon Armani | 73 | Damon Armani (4 by Databroth) | none | include |
| Dan Maurer | 152 | Dan Maurer | none | include |
| Databroth | 56 | Databroth | none | include |
| Emu | 73 | The Emu (contributor alias, not E-mu Systems) | none | include |
| Exquis MPE | 135 | Intuitive Instruments | none | include |
| Giana Brotherz | 128 | Sola | none | include |
| Inigo Kennedy | 204 | Inigo Kennedy | none | include |
| Jacky Ligon | 226 | Jacky Ligon | 11 CC0 | include |
| John Valentine | 97 | John Valentine, EvilDragon | 45 CC0 | include |
| Kinsey Dulcet | 95 | Kinsey Dulcet, EvilDragon | 5 CC0 | include |
| Kuniklo | 39 | Kuniklo | none | include |
| Kyurumi | 23 | Kyurumi | none | include |
| Landosonic | 28 | Landosonic | none | include |
| LinnStrument MPE | 63 | Roger Linn, thoughtForm | none | include |
| Lopyt | 195 | Lopyt | 111 CC0 | include |
| Luna | 126 | Luna | none | include |
| Malfunction | 74 | Malfunction | none | include |
| Nick Moritz | 84 | Nick Moritz | none | include |
| Noisegeek | 11 | Noisegeek | none | include |
| Psiome Send Sound | 80 | Psiome Send Sound | none | include |
| Rare Earth | 23 | Leonard Bowman | none | include |
| Rozzer | 45 | Rozzer | none | include |
| Slowboat | 129 | Slowboat, EvilDragon | none | include |
| Stefan Singer | 19 | Stefan Singer | none | include |
| TNMG | 48 | The Nerdy Music Guy | none | include |
| Vincent Zauhar | 41 | Vincent Zauhar | none | include |
| Vospi | 49 | Vospi | none | include |
| Xenofish | 22 | Xenofish | none | include |
| Zoozither | 101 | Polyslax | none | include |
| qb | 103 | qb | 98 CC0 | include |

## Wavetables (931 entries: 918 tables + 13 scripts) and windows.wt

| Folder | Files | Decision |
|---|---|---|
| wavetables/Basic, Generated, Oneshot, Rhythmic, Sampled, Scripted | 13, 61, 4, 17, 43, 13 | include (factory, GPL-3) |
| wavetables/Waldorf | 50 | include (GPL-3 in the repo). Provenance note: may be derived from Waldorf/PPG ROM tables. Exclude by adding it to `EXCLUDE_WT_FOLDERS` if that risk is unwanted |
| wavetables_3rdparty/A.Liv | 45 | include |
| wavetables_3rdparty/Art of Sound | 60 | include |
| wavetables_3rdparty/Damon Armani | 28 | include |
| wavetables_3rdparty/Emu | 67 | include ("The Emu", contributor alias) |
| wavetables_3rdparty/Emu VSCO | 134 | include (built from VSCO 2 CE, CC0) |
| wavetables_3rdparty/Layzer | 130 | include. Provenance note: the `PPG` subfolder may derive from PPG ROM tables (same option as Waldorf) |
| wavetables_3rdparty/Ocean Swift Synthesis | 50 | include |
| wavetables_3rdparty/Philippe Favre | 127 | include |
| wavetables_3rdparty/Qonundrai | 22 | include |
| wavetables_3rdparty/TNMG | 17 | include |
| wavetables_3rdparty/Venus Theory | 50 | include |
| surge-shared/windows.wt | 1 | include (Window oscillator windows, GPL-3) |

## FX and modulator presets (423)

| Folder | Files | Decision |
|---|---|---|
| fx_presets (26 effect folders) | 295 `.srgfx` | include (GPL-3) |
| modulator_presets (Envelope, Formula, LFO, MSEG, Step Seq) | 128 `.modpreset` | include (GPL-3) |

Not bundled (out of scope, not presets): `resources/data/fx_presets` contains no impulse responses. The
Voxengo impulse responses some Surge builds reference are non-free and are not included.

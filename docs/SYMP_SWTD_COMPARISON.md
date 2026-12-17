# SWTD originals and native SYMP instruments

Moan Studio now exposes 25 new native instruments in the SYMP rack. Search by the SYMP display name, the upstream plug-in name, or the referenced hardware. The rack shows the upstream name and links to its manual. Each native panel exposes its Rust engine controls, presets, and track assignment.

Use an original SWTD plug-in with its own editor when its full workflow, patch bank, or audio behavior matters. Keep the upstream product name on hosted copies. Use recognizable SYMP names for the native instruments, preserving their serialized IDs and parameter slots. Existing SYMP display names stay established. For future native variants, first verify the source instrument’s performance workflow, then add a clearly labeled, opt-in enhancement.

The native panels use instrument-specific finishes, bank and channel layouts, faders, and hardware-style displays. The upstream plug-in editors have dedicated layouts for their full sequencers, patching, performance controls, and routing. The comparisons below flag visible workflow gaps. They are a first-pass feature comparison using the upstream catalog, screenshots, and manuals linked below. Audio tests cover native rendering. Hardware and upstream audio matching remain open.

Matra-4 now has four sounding VCOs with independent level and octave controls for oscillators 3 and 4. Each new drum panel has an editable demo pattern. Heartbeat-12 has a 12-pad lane selector and Thunder-4 shows all four step lanes together. Bassline-55 has an editable demo gate row. Matra-4 also has an explicit series, parallel and stereo filter selector. In the rack use **Bake 4s Demo** to hear the current patch or **Assign to Track** for MIDI playback.

| Native instrument | Upstream plug-in | Hardware reference | Examples of upstream workflows to preserve via its editor | Source |
| --- | --- | --- | --- | --- |
| SYMP Bassline-55 | [BA-55](https://swtdr34mz-afk.github.io/manuals/ba-55-vst/) | Erica Synths DB-01 | 64-step pattern editor, groove drums and sidechain | [GPL-3.0](https://github.com/swtdr34mz-afk/BA-55-VST) |
| SYMP Matra-4 | [MATRATZE](https://swtdr34mz-afk.github.io/manuals/matratze/) | Moog Matriarch | 74 patch points and virtual cables | [MPL-2.0](https://github.com/swtdr34mz-afk/Matratze) |
| SYMP Labyrinthine | [HOLZWEG](https://swtdr34mz-afk.github.io/manuals/holzweg/) | Moog Labyrinth | Patch cables and independent editable sequencers | [MPL-2.0](https://github.com/swtdr34mz-afk/HOLZWEG) |
| SYMP Reeves-16 | [REEVES](https://swtdr34mz-afk.github.io/manuals/reeves/) | Sequential Prophet Rev2 | Full modulation matrix, arp and editable sequencers | [MPL-2.0](https://github.com/swtdr34mz-afk/REEVES) |
| SYMP Fivefold | [F1VE](https://swtdr34mz-afk.github.io/manuals/fake5/) | Sequential Take 5 | Full effects selection and arp/sequencer | [MPL-2.0](https://github.com/swtdr34mz-afk/F1VE) |
| SYMP Pinnacle-3 | [PIPAPO](https://swtdr34mz-afk.github.io/manuals/pipapo/) | Novation Peak | 16-slot matrix, Animate and arp | [MPL-2.0](https://github.com/swtdr34mz-afk/PIPAPO) |
| SYMP Evolve-4 | [HOLYMOLY](https://swtdr34mz-afk.github.io/manuals/holymoly/) | DSI Poly Evolver | Four-track sequencer and MPE workflow | [MPL-2.0](https://github.com/swtdr34mz-afk/HOLYMOLY) |
| SYMP Tritone-6 | [TREEGONE](https://swtdr34mz-afk.github.io/manuals/treegone/) | Sequential Trigon-6 | Editable poly sequence and MPE workflow | [MPL-2.0](https://github.com/swtdr34mz-afk/TREEGONE) |
| SYMP Artemis Mist | [HARTERMIST](https://swtdr34mz-afk.github.io/manuals/hartermist/) | Dreadbox Artemis | 37-effect selection, full matrix and poly sequencer | [MPL-2.0](https://github.com/swtdr34mz-afk/HARTERMIST) |
| SYMP Domino | [HERRIN](https://swtdr34mz-afk.github.io/manuals/ulis-dmna/) | UDO DMNO | Arp per module and eight play modes | [MPL-2.0](https://github.com/swtdr34mz-afk/ULIS-DMNA) |
| SYMP Franky Lab | [FR4NKY](https://swtdr34mz-afk.github.io/manuals/fr4nky/) | — | Donor-part slot workflow, unlocks and patch sharing | [MPL-2.0](https://github.com/swtdr34mz-afk/FR4NKY) |
| SYMP Vhik-X | [FIKH-ST](https://swtdr34mz-afk.github.io/manuals/fikh-st/) | Forge TME VHIKK X | 22-algorithm bank and eight snapshots | [MPL-2.0](https://github.com/swtdr34mz-afk/FIKH-ST) |
| SYMP Night City-8 | [DR34MLESS](https://swtdr34mz-afk.github.io/manuals/dr34mless/) | — | Upstream layer editor and dedicated performance layout | [MPL-2.0](https://github.com/swtdr34mz-afk/DR34MLESS) |
| SYMP Pulse-98 | [SCHULTZ](https://swtdr34mz-afk.github.io/manuals/schultz/) | Waldorf Pulse | Eight-note PARA and arp | [MPL-2.0](https://github.com/swtdr34mz-afk/SCHULTZ) |
| SYMP Parable-12 | [PROBLEM 12](https://swtdr34mz-afk.github.io/manuals/problem-12/) | Sequential Prophet 12 | Dual layers and four delays per voice | [MPL-2.0](https://github.com/swtdr34mz-afk/PROBLEM-12) |
| SYMP Wave-M | [UNFASSBAR M](https://swtdr34mz-afk.github.io/manuals/unfassbar-m/) | Waldorf M | 96-table bank, loopable wave envelope and arp | [MPL-2.0](https://github.com/swtdr34mz-afk/UNFASSBAR-M) |
| SYMP Kira-2 | [KIRRE](https://swtdr34mz-afk.github.io/manuals/kirre/) | Waldorf Kyra | 32-voice mode and six-slot modulation matrix | [MPL-2.0](https://github.com/swtdr34mz-afk/KIRRE) |
| SYMP Franz-14 | [MF FRANZBÄR](https://swtdr34mz-afk.github.io/manuals/mf-franzb-r/) | MFB Tanzbär | Pattern memory, flams, rolls and fills | [MPL-2.0](https://github.com/swtdr34mz-afk/MF-FRANZB-R) |
| SYMP Fruit Impact-10 | [DRUMFRUIT INSECT](https://swtdr34mz-afk.github.io/manuals/drumfruit/) | Arturia DrumBrute Impact | 64-step editor, 12 kits and WAV/MIDI drag export | [MPL-2.0](https://github.com/swtdr34mz-afk/DRUMFRUIT) |
| SYMP Kessel-10 | [HEXENKESSEL](https://swtdr34mz-afk.github.io/manuals/hexenkessel/) | Erica Synths HexDrums | Sequencer ratchets, probability and microtiming | [MPL-2.0](https://github.com/swtdr34mz-afk/HEXENKESSEL) |
| SYMP Thunder-4 | [HD-0815](https://swtdr34mz-afk.github.io/manuals/hd-0815/) | Erica Synths Pērkons HD-01 | 36-engine set, per-step locks and ratchets | [MPL-2.0](https://github.com/swtdr34mz-afk/HD-0815) |
| SYMP Steam Edge | [DAMPF](https://swtdr34mz-afk.github.io/manuals/dampf/) | Moog DFAM / Behringer EDGE | Patchbay and four-layer Frankenstein mode | [MPL-2.0](https://github.com/swtdr34mz-afk/DAMPF) |
| SYMP Chaos Coil-4 | [PILSNER-23](https://swtdr34mz-afk.github.io/manuals/pilsner-23/) | SOMA Pulsar-23 | Four free-running loopers and clip-cable patch field | [MPL-2.0](https://github.com/swtdr34mz-afk/PILSNER-23) |
| SYMP Rhythm-1000 | [T000R!](https://swtdr34mz-afk.github.io/manuals/t000r/) | Roland TR-1000 | Pattern variations and dedicated Studio view | [MPL-2.0](https://github.com/swtdr34mz-afk/T000R) |
| SYMP Heartbeat-12 | [HERZRASEN](https://swtdr34mz-afk.github.io/manuals/herzrasen/) | Elektron Analog Rytm MKII | Sample layers, trig locks, scenes and macros | [MPL-2.0](https://github.com/swtdr34mz-afk/HERZRASEN) |

To open a native instrument directly from a local build:

```sh
cargo run -p moan-studio -- --symp org.symp.matratze
```

The original products and their screenshots are listed in the [SWTD catalog](https://swtdr34mz-afk.github.io/).

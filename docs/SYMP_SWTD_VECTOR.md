# SWTD original-editor vector refresh

The reference is each original SWTD software editor. The renderer should preserve its control bounds, labels, tabs, patching, defaults, factory programs, state format, plug-in IDs, and audio. Use the upstream editor and DSP as the implementation. Draw the lighting, materials, logos, and control surfaces from vector geometry and fonts. Render-time caches can hold the rasterized results. The original widgets continue to own interaction.

The native SYMP instruments use separate engines and preset formats. Their panels and audition results are in the [native instrument comparison](SYMP_SWTD_COMPARISON.md).

## Verification

- Pin the upstream revision and retain its source and asset notices.
- Review the diff for paint-only changes. Compare original and refreshed editor controls, including pages, popovers, and state-dependent views where upstream tests support them.
- Render original and refreshed images at the same dimensions. Run upstream tests and verify plug-in IDs and ordered parameter names through the host or upstream tests.
- Validate audio separately so a rendering fix does not accidentally change playback.

All 25 upstream repositories have a CMake build and an editor source file. Their drawing code and panel assets vary. The [instrument comparison](SYMP_SWTD_COMPARISON.md) links to each source repository and manual.

All 25 renderer patches and their standalone builds are verified. The standalone builds exercise the complete original editor directly. Moan's VST3 loader currently filters instruments out, so the standalone builds are the verified local editor path. The open-source edits keep the original VST3 identifiers.


## Verified vector builds

| Editor | Matched controls and geometry | Reproducible renderer patch |
| --- | --- | --- |
| BA-55 1.0.20 | 83 component records. The audio comparison was byte-identical. | [BA-55](../patches/swtd-vector/ba55/VERIFY.md) |
| MATRATZE 1.1.12 | 154 control rectangles and 11 section rectangles. All 46 DSP checks passed. | [MATRATZE](../patches/swtd-vector/matratze/MATRATZE.md) |
| HEXENKESSEL 0.7.5 | 145 component records in each Panel, Shift, and Studio view, plus 66 Studio parameter slots. All 60 knobs are present. | [HEXENKESSEL](../patches/swtd-vector/hexenkessel/README.md) |
| DAMPF 0.5.10 | 147 matching components in three presets. All 50 DSP checks and 16 UI checks with screen fitting disabled passed. | [DAMPF](../patches/swtd-vector/dampf/VERIFY.md) |
| HOLZWEG 1.1.4 | 111 matching main-panel components and 108 Edit entries. Setup, state restoration, click and drag checks passed. | [HOLZWEG](../patches/swtd-vector/holzweg/HOLZWEG.md) |
| DRUMFRUIT INSECT 1.8.7 | 123 matching components in each of four views, including 40 knobs, plus 36 Studio model slots. Engine tests passed. | [DRUMFRUIT INSECT](../patches/swtd-vector/drumfruit/README.md) |
| REEVES 1.10.17 | 103 matching components per layer, including 56 knobs and 34 buttons. All 285 host parameters and engine checks matched. | [REEVES](../patches/swtd-vector/reeves/REEVES.md) |
| FIKH-ST 0.8.6 | 86 matching components across three presets. All 34 engine, 12 UI, two race, and 11 artwork checks passed. | [FIKH-ST](../patches/swtd-vector/fikhst/RESULTS.md) |
| HERZRASEN 1.0.9 | 94 matching components per view and 4,680 matching model slots. All 1,480 engine checks passed. | [HERZRASEN](../patches/swtd-vector/herzrasen/README.md) |
| F1VE | 127 matching components in two programs, including 46 knobs and 52 buttons. Native processor and simulated hardware checks passed. | [F1VE](../patches/swtd-vector/f1ve/F1VE.md) |
| HD-0815 0.5.9 | 171 matching components, 57 matching exposed parameter IDs, and 12 matching toolbar targets. Engine and native UI checks passed. | [HD-0815](../patches/swtd-vector/hd0815/README.md) |
| DR34MLESS 2.2.14 | 1,146 matching component records across six views. Native UI, processor playback and 44 legacy preset checks passed. | [DR34MLESS](../patches/swtd-vector/dr34mless/RESULTS.md) |
| PILSNER-23 0.3.7 | 152 matching component records, 39 patch posts, 58 exposed IDs, and seven toolbar targets. Engine and state checks passed. | [PILSNER-23](../patches/swtd-vector/pilsner23/README.md) |
| PIPAPO | 132 matching components, 281 matching host parameters, and 20 matching sections. Engine and hardware mapping checks passed. | [PIPAPO](../patches/swtd-vector/pipapo/PIPAPO.md) |
| SCHULTZ | 525 matching component records and 216 matching matrix cells across six views. All 85 DSP and seven UI tests passed. | [SCHULTZ](../patches/swtd-vector/schultz/RESULTS.md) |
| T000R! 0.7.5 | 306 matching components in four views, 301 sequencer slots, 620 track values, and all 64 lamp layouts. Engine, state, and Studio tests passed. | [T000R!](../patches/swtd-vector/t000r/README.md) |
| HOLYMOLY | 316 matching components and 246 parameter records in two views. Engine, panel and Studio checks passed. | [HOLYMOLY](../patches/swtd-vector/holymoly/HOLYMOLY.md) |
| MF FRANZBÄR 0.5.19 | 152 matching components in eight modes plus Shift, including all ten editable CV3 sounds. Engine and demo checks passed. | [MF FRANZBÄR](../patches/swtd-vector/franzbaer/README.md) |
| UNFASSBAR M | 1,005 matching component records across five views, 37 page mappings and ten zoom locations. All 27 UI checks passed on the enlarged logical display. | [UNFASSBAR M](../patches/swtd-vector/unfassbar/RESULTS.md) |
| KIRRE 0.5.12 | 299 matching components in each of four views, 245 bound controls, and 15 preserved zoom locations. All 20 UI and 38 sound render checks passed. | [KIRRE](../patches/swtd-vector/kirre/RESULTS.md) |
| TREEGONE | 161 matching components and 114 parameter records in both tested views. Engine and artwork checks passed. | [TREEGONE](../patches/swtd-vector/treegone/TREEGONE.md) |
| HERRIN | 105 matching components and 255 matching parameters in each view. All 43 factory performance checks passed. | [HERRIN](../patches/swtd-vector/herrin/HERRIN.md) |
| PROBLEM 12 1.8.17 | 1,224 matching component records, 117 zoom regions, and 56 fields across nine views. All 45 engine tests passed. | [PROBLEM 12](../patches/swtd-vector/problem12/RESULTS.md) |
| HARTERMIST | Matching main and Classic control inventories, including 95 parameters. Engine and MIDI assignment checks passed. | [HARTERMIST](../patches/swtd-vector/hartermist/HARTERMIST.md) |
| FR4NKY 0.1.10 | All 45 donor choices and 12 slots matched, with 7,605 component records and 720 module rectangles. Engine and patch state passed. | [FR4NKY](../patches/swtd-vector/fr4nky/README.md) |

HEXENKESSEL's catalog screenshot depicts the 0.1.0 panel. Current upstream 0.7.5 moves ten level knobs to the mixer strip and adds two controls. The verified build preserves 0.7.5.

BA-55, MATRATZE, and HOLZWEG reproduce their upstream test failures. BA-55 has one hi-hat balance failure. MATRATZE has two window-size checks that fail on the test display. HOLZWEG has two failing DSP resonance assertions in both builds. DRUMFRUIT INSECT reproduces an upstream MIX auxiliary-output assertion failure. MF FRANZBÄR reproduces the same two stock large-window assertions under the display fit limit.


## Faceplate names

| Upstream instrument | SYMP faceplate name |
| --- | --- |
| HEXENKESSEL | SYMP Banana |
| MATRATZE | SYMP Milieu |
| DAMPF | DFEM |
| HOLZWEG | Aunt Pearl |

These are visible faceplate names. Upstream names remain searchable, and the original identifiers, controls, factory kit names, and preset formats remain with their respective instruments. Attribution stays in the source and notices.

# Older SYMP rack faceplates

The Moan rack contains 118 instruments. Of those, 25 are the new native SWTD interpretations. Of the 93 earlier instruments, 26 have an instrument-specific faceplate route and 67 use the shared rack layout. This baseline audit covers Moan Studio's rack entry point before the dedicated Freyja faceplate.

## What to fix next

| Priority | Instruments | Change |
| --- | --- | --- |
| 1 | Freyja | Use the confirmed Freyja and EuropaRack concept screenshots as the visual references and [Freyja Studio](../crates/symp-freyja/studio/README.md) as the implementation reference. The native Freyja faceplate is available. The [Odin 2 control map](FREYJA_ODIN_PARITY.md) tracks its remaining workflow parity work. |
| 2 | Apex, Riptide | Give Apex visible oscillator models, filter routing, envelopes, modulation, and macro controls. Give Riptide scene and effect views with dedicated navigation. |
| 3 | Halcyon, Wave, Flywheel | Give each its own instrument layout. Surface Halcyon's DCO and chorus controls, Wave's wavetable and warp controls, and Flywheel's drawbars and rotary section. |
| 4 | HexaFM, Virus-V, Rhythm 808 | Preserve their custom layouts and parameter anchors. Draw the SVG-sourced panel artwork and shared control atlas directly as vectors at runtime. |
| 5 | Euclid, SpectraXY, WestCoast, Piston, Fractura, Quadra-4 | Make the instruments' core controls visible. Start with Euclid's trigger pattern, SpectraXY's XY interaction, and WestCoast's oscillator, folding, and low-pass gate controls. |

The shared rack uses the theme for its chassis and display, then puts parameters in six columns. Its display uses parameter values to draw illustrative traces. Instrument-specific vector panels can show actual waveform, engine, routing or modulation state where the engine exposes it.

HexaFM, Virus-V, and Rhythm 808 already have bespoke layouts. The build renders their SVG panels to PNG, and the native rack loads those PNGs. A shared hardware PNG atlas supplies control surfaces elsewhere in the rack. Replacing the atlas and baked panel surfaces can preserve the existing artwork and hit positions.

The 25 exact upstream editor ports have their own verification record. The native rack interpretations and their controls are documented separately. See [the original-editor refresh](SYMP_SWTD_VECTOR.md) and [the native instrument comparison](SYMP_SWTD_COMPARISON.md).

# PROBLEM 12 1.8.17 native verification

The native renderer produced nine pairs of 1720 × 760 captures. All 1,224 component records, 117 zoom rectangles and 56 tab fields matched byte for byte. The five lighting scenes produced distinct images in both builds. The Layer A and B HOME volume targets were a_pgm_vol and b_pgm_vol respectively. Other captures cover oscillator, low-pass filter and modulation matrix pages. Night uses SQ. The other eight use HQ.

Both builds played the same three-note MIDI sequence on program 0 and round-tripped processor state before each capture. All nine pairs reported peak 0.694 and state size 23,667 bytes. These are the upstream snapshot diagnostics and do not establish bit-for-bit audio equality. The separate engine test passed 45 checks with zero failures. Processor, control handling, automation, engine and program files are unchanged.

Nine source and resource checks and six compiled-object checks passed. The shared manifest contains four fonts, with the original maker mark translated to an SVG outline. The material controls use vector knobs, button profiles, fader caps and panel finishes. The LIGHT settings retain their upstream controls, storage and five scenes. HQ uses more shadow layers, finer turning marks and more individual variations than SQ. The editor still caches its panel, zoom and moving fader drawings at runtime.

The capture profile is isolated and suppresses the welcome card to expose the full panel. The production plugin retains its original welcome behavior and IDs. Verification covers program 0 and the listed views. It does not exercise an external DAW.

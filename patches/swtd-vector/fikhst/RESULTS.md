# FIKH-ST 0.8.6 native verification

The 1600 × 1290 captures use the real editor after 1.5 seconds of a held MIDI note with three active LFOs. All 86 panel child records matched on algorithms 1, 11 and 22, covering all three banks. Each row records class, label, parameter index or -1, panel bounds and visibility. The inventory includes 33 knobs, one algorithm selector, 30 buttons and four LFO displays.

All 34 engine checks passed, including tests on every algorithm. All 12 UI checks passed in the upstream headless window-size test mode, SWTD_NO_FIT=1. Both concurrent audio tests passed while switching the algorithm and turning SEED. The local tests linked the upstream test mains against the same renderer objects after confirming the compilation commands matched. VERIFY.md gives the equivalent upstream CMake targets. The normal plugin keeps the upstream screen-fitting behavior.

Both binary resource manifests contain three fonts only. The original brand mark was traced into an SVG path. Panel finishes, reflections, knob caps and LED lamps are generated with JUCE gradients and vector drawing. Static drawing caches remain. The dot matrix reads coverage from the live text and oscilloscope paths to decide which lamps light up. It does not load image assets. The old dent helper and separate renderer's --parts demonstration for legacy toggle and button models are outside the editor. The test probe and PNG captures are development tools.

The vector patch preserves the processor, audio engine, parameter model, handlers, preset transitions and component layout. The inventory comparison covers the three stated algorithms, not every host or window scale.

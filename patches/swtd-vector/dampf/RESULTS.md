# DFEM / DAMPF 0.5.10 vector editor

The original and patched editors produced matching inventories of 147 direct child components at 2080 × 1160 on presets 0, 3 and 8. Each row records class, name, parameter index or -1, panel bounds and visibility. The three captures cover the default panel, a connected patch cable and active Frankenstein controls.

The upstream DSP suite passed all 50 checks. The original and patched editors both passed all 16 UI checks in the upstream headless size-test mode, `SWTD_NO_FIT=1`. Their test logs match byte for byte. With ordinary screen fitting enabled, both versions failed the 90% and 100% window-size expectations on this display. The plugin keeps the original fit behavior. The test environment variable applies only to the headless test process.

Both binary resource manifests contain only the two DejaVu fonts. The active editor paints knob grips, switches, fader, caps, metal plates and wooden end panels using native vectors. It reuses upstream vector routines for the sockets and small parts. The legacy pixel painters remain in the upstream source and are no longer called. The only image draw in PluginEditor.cpp displays the runtime cache populated by paintBackground. SectionZoom.h also supports a cache populated by a drawing callback.

The patch changes only src/PluginEditor.cpp and src/VectorSurface.h. It preserves DSP, parameter code, component bounds, gesture handlers, patch cable routing and plugin IDs. The checks cover the stated presets and upstream tests. They do not exercise every host or workflow.

The DFEM nameplate is made from vector outlines of the bundled DejaVu font. It ends at x=271, with 65 panel units of clearance before PHONE. The small maker signature was removed from the faceplate. The host plugin ID and name, preset names, WAV and MIDI export metadata, manual and upstream license notices remain unchanged.

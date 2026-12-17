# KIRRE 0.5.12 native verification

The original and vector editors produced four pairs of 2540 × 1420 native captures on program 1, covering Panel, Faders, Filters zoom and Mod Matrix zoom. All 1,196 component records and 60 section rectangles match byte for byte. Each view includes 299 components with 245 parameter controls and 15 section rectangles. Both zoom inventories report the shade visible. The capture utility creates an isolated test home and enables zoom there.

All 20 upstream UI checks passed using the optional test-only display probe. This process has a logical JUCE desktop scale of 0.75 so it can fit the upstream 60% window test on a 1512-point display. The production screen-fit rules are unchanged. The C engine test passed including 38 preset renders.

The manifests contain four fonts. Nine source and manifest checks and eight compiled-object checks passed. The maker's outline is an SVG path. The lacquer, ink, silver and black controls, faders, shadows and wood are driven by vector drawing, with JUCE runtime caches. The processor, control handlers, audio engine, host IDs and layout remain upstream.

The local build reused JUCE 8.0.9 objects when preprocessed source hashes and compiler options agreed. The UI test used the renderer's shared objects after comparing compiler commands. VERIFY.md gives clean CMake commands. Verification covers the standard Petrol appearance in these views, not other themes or external hosts.

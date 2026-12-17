# UNFASSBAR M 0.6.14 native verification

Five pairs of 2600 × 1240 native captures on program 1 compare Panel, Faders, Wave, Envelope and Analog Filter zoom. The first four each report 199 components. Active zoom includes ten more. All 1,005 component records, ten zoom rectangles per capture and 37 pages of parameter IDs per capture match byte for byte. The test profile enables section zoom for the zoom capture only.

Nine source/resource checks and eight compiled-object checks passed. Both manifests contain the four fonts. The logo is an SVG outline in its original recess. The coating uses the same panel coordinates in zoomed and whole views. The fader caps and the three dimensional knob profiles use vector gradients, arcs, ellipses and paths. JUCE caches these drawings at runtime. No DSP, processor, parameter, input handling or layout code changed.

The upstream engine test passed with 35 sound renders. The upstream size test initially passed 26 of 27 checks. On this Mac's 1512 × 949 desktop, the upstream fitLayout limit of 95% desktop width caps the requested 1560 at 1436. The optional test-only display probe recorded the width and enabled a second run at JUCE desktop scale 0.75, exposing 2016 × 1266 logical points. The editor then reopened at 1560 and all 27 checks passed. The production app has its original screen-fit rules. The checked-in test also covers older projects, page stepping, selector routing, compare, preset transitions, zoom and component collisions.

The local build reused matching JUCE 8.0.9 objects only when preprocessed bytes and compiler options agreed. The UI test linked the same common objects after comparing compile commands. VERIFY.md describes the clean CMake path. External DAW integrations and other desktop scales are outside these checks.

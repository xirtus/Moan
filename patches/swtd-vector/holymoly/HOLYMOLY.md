# HOLYMOLY 1.1.11

Based on [HOLYMOLY by swtdr34mz](https://github.com/swtdr34mz-afk/HOLYMOLY/tree/ff04824f420bfa2b59a766a635b4ce6f9c259f01), MPL-2.0. Fira Sans and Anonymous Pro use the SIL Open Font License. The Apple Silicon app and VST3 retain the HlyM plug-in code, com.swtdr34mz.holymoly identifier and upstream settings locations. Existing installations may share preferences with these builds.

The renderer keeps the original knob centres, pointer angle calculations, 32 knurls, pill button shapes and panel colours. It uses vector paths and gradients for the rubber, powder coat, maker badge and Studio grain. The small faded “Error Kit” inscription uses original hand-drawn vector lettering in the existing rectangle. The four font files are the only embedded artwork resources. JUCE caches the drawing for display and zoom.

Keep both patches, reproduce.sh, shots.sh, verify.sh and audit.py together. Run `bash reproduce.sh` on Apple Silicon with Xcode command-line tools, Git, Python 3, CMake and Ninja. The local build patch omits link-time optimization and the optional CLAP build dependency. It links the snapshot tool to the shared plug-in objects. The production patch changes the drawing implementation and removes the two image resources.

View 0 is the main panel and view 1 is Studio. Both run factory program 0 through 200 blocks of audio and reload its state. The helper records the component bounds, visibility and normalized parameters for both. The upstream right-click and left-drag tests are specific to the main panel and run on view 0.

The independent engine suite passed. Run it from the checkout with `cmake -G Ninja -S tests -B build-tests -DCMAKE_BUILD_TYPE=Release && cmake --build build-tests -j2 && build-tests/engine_tests`.

Panel and Studio each matched the original 316 component records and 246 normalized parameters at 1880 × 800. The panel helper registered 149 right-clicks and 144 knob drags across the component tree. Volume moved from 0.50 to 1.00. The ad hoc signatures, source patch reconstruction and bundle resource checks passed.

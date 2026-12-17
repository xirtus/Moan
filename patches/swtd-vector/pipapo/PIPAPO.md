# PIPAPO 1.8.12

Based on [PIPAPO by swtdr34mz](https://github.com/swtdr34mz-afk/PIPAPO/tree/ae6ba76623d2170880f92d5e2fa3eaaa537cb6b6), MPL-2.0. Fira Sans and Anonymous Pro use the SIL Open Font License. The Apple Silicon app and VST3 retain the original Peek plug-in code, com.swtdr34mz.peek identifier and preset locations. Existing installations may share preferences.

The renderer draws a stippled powder coat, rubber flutes, metal chamfers, switches and faders using paths and gradients. The maker badge uses vector outlines. The editor caches artwork at runtime, including the original display glyphs drawn from a grid of rectangles. The four font files are the only embedded panel resources.

Keep both patches, reproduce.sh, shots.sh, verify.sh and audit.py together. Run `bash reproduce.sh` on Apple Silicon with Xcode command-line tools, Git, Python 3, CMake and Ninja installed. The build patch omits link-time optimization and links the snapshot helper against the shared plug-in objects. The upstream helper references an unavailable PeakImport.h, so the patch skips its optional external import test in both builds. The editor and processor interfaces are unchanged.

View 0 and view 1 use factory programs 0 and 1. The snapshot tool processes 200 blocks, reloads the saved state, prints the component tree and normalized host parameters, then checks that right-clicking and dragging each panel control leaves the processor state unchanged. The before and after files include the original panel section and control coordinates.

Run the independent engine suite from the checkout with `cmake -G Ninja -S tests -B build-tests -DCMAKE_BUILD_TYPE=Release && cmake --build build-tests -j2 && build-tests/engine_tests`.

Both 1720 × 880 captures matched all 132 component records and 281 normalized parameters. The 20 sections contained 45 knobs, 52 buttons and eight faders, with zero controls outside their boxes according to the upstream layout checker. Right-clicks and drags on 127 controls left the serialized state unchanged. Both bundle signatures and resource audits passed.

# REEVES 1.10.17

Based on [REEVES by swtdr34mz](https://github.com/swtdr34mz-afk/REEVES/tree/9352fcb53a3d5705e528a16c8f3f90404fe98fa5), MPL-2.0. Fira Sans and Anonymous Pro use the SIL Open Font License. The local Apple Silicon standalone and VST3 retain the original bundle and plug-in identifiers and may share settings with a pre-existing installation.

The renderer patch replaces the per-pixel coat, knob and button drawing with vector geometry and gradients, and draws the maker badge from outlines. The panel caches these drawings at runtime. The original knob tops and pointer angles, switch states, lighting controls, hardware mapping, parameter definitions, DSP, hit targets, and editor layout are preserved. The only embedded resources are four fonts and the upstream hardware mapping JSON.

Keep both patches, reproduce.sh, shots.sh, verify.sh and audit.py together. Run `bash reproduce.sh` on Apple Silicon with Xcode command-line tools, Git, Python 3, CMake and Ninja. The separate local-build patch avoids link-time optimization and links the upstream snapshot tool against the same shared code as the app. The tool prints the geometry and visibility of each editor component and the normalized host parameters after processing 200 blocks and reloading the state. View 0 is layer A and view 1 is layer B. The build uses a private temporary preferences folder for both captures.

For the independent engine suite run `cmake -G Ninja -S tests -B build-tests -DCMAKE_BUILD_TYPE=Release && cmake --build build-tests -j3 && build-tests/engine_tests` from the checkout.

The upstream snapshot helper called a removed processor method, importRev2. The local test patch omits that optional external import branch for both captures. The tests use factory program 0. The processor and hardware interfaces are unchanged.

Both layers matched 103 component records, including 56 knobs and 34 buttons, and 285 normalized parameters. Each test run produced a peak of 0.226 and a 16,515-byte state. The engine suite passed. The original and updated screenshots are 1625 × 742 pixels.

# HARTERMIST 1.9.4

Based on [HARTERMIST by swtdr34mz](https://github.com/swtdr34mz-afk/HARTERMIST/tree/4ab16e07f07abbd2d6ef6452ffbfb7e9fbcbc1fd), MPL-2.0. Barlow and Anonymous Pro use the SIL Open Font License. The Apple Silicon app and VST3 keep the original Hrtm code and com.swtdr34mz.hartermist identifier. Existing installations may share preferences.

Both skins use scaled presentation caches of vector paths, gradients and text. The car stereo skin has black satin knobs with chrome rims, rectangular faders and orange key lamps. Classic keeps its turned metal caps, round faders, white buttons and red lamps. Both retain the original 44, 56 and 72 knurls and the original moving pointers. Only the four font files are embedded.

Keep both patches, reproduce.sh, shots.sh, verify.sh and audit.py together. Run `bash reproduce.sh` on Apple Silicon with Xcode command-line tools, Git, Python 3, CMake and Ninja. The local test patch omits link-time optimization and the optional CLAP dependency. It links the snapshot tool against the shared plug-in objects.

View 0 and view 1 use factory programs 0 and 1. Files ending in -switched show the second skin. The snapshot helper processes 200 blocks and restores state. It tests MIDI learn, right clicks and a left drag on FADE IN, then switches skins and back. The component inventories include both skins.

For the independent engine suite run `cmake -G Ninja -S tests -B build-tests -DCMAKE_BUILD_TYPE=Release && cmake --build build-tests -j2 && build-tests/engine_tests`.

Each program matched 68 component records in the main skin and 67 in Classic, plus 95 normalized host parameters. Both skins have 12 knobs, 22 faders and 20 buttons. Right-clicking 63 controls changed no values. The FADE IN drag moved the parameter from 0.000 to 0.261. The CC20 assignment survived reload. The TRK indicator can appear in different phases across captures because its half-tracking setting blinks every 400 ms. The resource and signature audits passed.

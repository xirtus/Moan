# HERRIN 0.6.14

Based on [HERRIN by swtdr34mz](https://github.com/swtdr34mz-afk/ULIS-DMNA/tree/041272d2b4bcbc2acae667ff31889735b76449d2), MPL-2.0. Fira Sans and Anonymous Pro use the SIL Open Font License. The Apple Silicon app and VST3 retain the original UlDm code and com.swtdr34mz.ulisdmna identifier. Existing installations may share settings with these builds.

The maker badge is drawn from paths. The leather uses a mesh of irregular, rounded polygons with creases, pores and highlights. The original knob paths now cover an opaque ellipse that replaces the old pixel correction. The controls, chrome toggles, red saddle stitching and live display use the upstream geometry. The three fonts are the only embedded panel data. Drawing caches are created at runtime.

Keep both patches, reproduce.sh, shots.sh, verify.sh and audit.py together. Run `bash reproduce.sh` on Apple Silicon with Xcode command-line tools, Git, Python 3, CMake and Ninja. The local build patch omits link-time optimization and the optional CLAP dependency. It links the rendering and editor-size tests to the shared plug-in objects. The helper processes 200 audio blocks and restores the serialized state. Both views use factory program 0. View 1 selects the second module with Shift on.

For the standalone DSP test from the checkout run `mkdir -p build/out && cd build && cc -O2 -o demo ../tests/demo.c ../dsp/*.c -lm && ./demo`.

Both 2000 × 1000 panel captures matched 105 component and 255 parameter records. That includes 24 knobs, eight faders, 25 buttons, ten toggles and four encoders. The engine test returned success, and both builds passed project-size restore and reopen checks at 60%, 90% and 100%. The resource audit and ad hoc signatures passed. The initial leather drawing is heavier than a cached repaint. The verification logs retain the first and second paint timings from a machine also compiling other plug-ins.

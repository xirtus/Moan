# TREEGONE 1.10.16

Based on [TREEGONE by swtdr34mz](https://github.com/swtdr34mz-afk/TREEGONE/tree/2948cab4f428db915c800c6f3d2f0eeb171999da), MPL-2.0. Fira Sans and Anonymous Pro use the SIL Open Font License. The local Apple Silicon standalone and VST3 retain the Tgn6 code and com.swtdr34mz.treegone identifier. Existing installations may share preferences with these builds.

The matte black knobs have the original eleven flutes, taper and moving dot. Vector paths and gradients draw the controls, coat and maker mark. Only four font files and the hardware mapping JSON are embedded in the panel data. The editor retains its original caches for display and section zoom.

Keep both patches, reproduce.sh, shots.sh, verify.sh and audit.py together. Run `bash reproduce.sh` on Apple Silicon with Xcode command-line tools, Git, Python 3, CMake and Ninja. The local test patch omits link-time optimization and the optional CLAP dependency. It links the snapshot tool against the shared plug-in objects. The upstream tool calls a missing importSyx method, so both builds skip that optional external file test. The editor, processor and hardware interfaces are unchanged.

View 0 and view 1 use factory programs 0 and 1. The snapshot helper processes 200 blocks, restores the serialized state and checks right-clicks, drags and double-clicks.

The independent engine suite passed. Run it with `cmake -G Ninja -S tests -B build-tests -DCMAKE_BUILD_TYPE=Release && cmake --build build-tests -j2 && build-tests/engine_tests`.

Both 1650 × 750 views matched all 161 component records, including 48 knobs and 76 buttons, and all 114 normalized parameters. The right-click test exercised 141 controls on each program without changing a parameter. Signature checks and the resource audit passed for both bundles.

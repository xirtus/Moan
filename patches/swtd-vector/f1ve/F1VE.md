# F1VE 1.10.22

Based on [F1VE by swtdr34mz](https://github.com/swtdr34mz-afk/F1VE/tree/ee6f6c07e85c17534bb14159c69ffce447776ba0), MPL-2.0. Fira Sans and Anonymous Pro are licensed under the SIL Open Font License. The native bundles retain the upstream Fake5 class name, Fak5 plug-in code, com.swtdr34mz.fake5 identifier, preset locations and state keys. An existing installation may share preferences with these local builds.

The renderer uses the original parameter and encoder angle calculations and restores the source's dormant vector paths for the ribbed rubber skirts and satin inserts. Wear moves with the pointer. The cutoff bell and studio lighting stay fixed. The plate grain, reflected light and maker badge use vector paths and gradients. The only embedded resources are four fonts and the existing hardware mapping JSON.

Keep F1VE.patch, local-build.patch, reproduce.sh, shots.sh, verify.sh and audit.py together. On Apple Silicon with Xcode command-line tools, Git, Python 3, CMake and Ninja installed, run `bash reproduce.sh`. The build patch uses shared plug-in objects for the snapshot, processor and simulated hardware tests. It omits link-time optimization. The snapshot records editor bounds, visibility, host parameters, audio peak and serialized size before and after the artwork change. View 0 and view 1 are factory programs 0 and 1.

For the independent engine suite run `cmake -G Ninja -S tests -B build-tests -DCMAKE_BUILD_TYPE=Release && cmake --build build-tests -j2 && build-tests/engine_tests` in the checkout.

Both 1840 × 690 programs matched the original geometry and visibility of 127 components and all 144 normalized parameter records. Right clicks on 110 controls changed no parameters and drags on 46 knobs moved volume from 0.50 to 0.68. The engine, processor and simulated hardware suites passed, as did signature checks for both bundles.

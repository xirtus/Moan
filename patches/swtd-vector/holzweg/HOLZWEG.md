# HOLZWEG 1.1.4

Based on [swtdr34mz HOLZWEG](https://github.com/swtdr34mz-afk/HOLZWEG/tree/790c0fbbb55471c119b466f2996eda39cfc0f86c), MPL-2.0. The embedded Fira Sans and Anonymous Pro fonts use the SIL Open Font License. This local Apple Silicon build uses JUCE 8.0.9 and retains the original plug-in ID and preferences.

The artwork patch preserves the original knob paths, indicators, patch sockets, cables and layout. It adds concentric tool marks and polished chamfers to the cap drawing and replaces the keycaps, chrome lever, powder coat and maker badge with vector drawing. Both image resources, including an unused autograph, were removed from the build. The four fonts are the only embedded artwork resources.

Keep HOLZWEG.patch, local-build.patch, reproduce.sh, shots.sh, verify.sh and audit.py together. Run `bash reproduce.sh` on Apple Silicon with Git, CMake, Ninja, Python 3 and Xcode command-line tools. The temporary build skips CLAP and LTO, links the upstream snapshot utility against shared plug-in objects, and records all component bounds. The utility exercises the volume knob on the main panel only because Edit hides those knobs. View 0 is the main panel and view 1 is Edit.

In both views, 111 component records and 108 Edit layout entries matched the original. State round trip, right clicks on 67 main-panel controls, left drags on 33 knobs, Edit layout and Edit repaint checks passed. The independent upstream engine tests failed two resonance assertions in both versions. See stock-engine.log and engine.log. The DSP and tests were unchanged.

The panel wordmark reads Aunt Pearl and the maker badge reads SYMP. The bundle name, host ID and preset locations retain the upstream identity.

# MATRATZE 1.1.12 renderer study

Based on [swtdr34mz/MATRATZE](https://github.com/swtdr34mz-afk/Matratze/tree/2c710e58beedd4ce6cf460622a488fc45e31f1a0) by swtdr34mz. The source and renderer modifications use MPL-2.0. The upstream Roboto fonts use the SIL Open Font License. This build uses JUCE 8.0.9 and is for local evaluation.

The editor draws the entire instrument with JUCE paths, gradients and font outlines. The renderer generates and caches the plate, both marks, turned aluminium caps, fluted skirts, switches, jack hardware, patch hardware, illuminated buttons and LED lenses at runtime. Five Roboto fonts are the only embedded artwork resources. Static control geometry, editor event handling, presets and DSP are unchanged.

The full-size native captures have matching bounds for 154 controls and 11 sections. Eight of ten upstream editor checks passed on each build. Both versions failed the same two size restoration checks on the test Mac, whose display restricts 90% and 100% window sizes. The upstream DSP suite passed all 46 checks.

## Rebuilding on Apple Silicon

Keep both patches and both shell scripts together. Run `bash reproduce.sh` from that directory with Git, Xcode command-line tools, CMake and Ninja installed. The script checks out the pinned upstream sources in a new temporary directory. It builds the before and after renderers, compares the section rectangles and the control bounds and runs the upstream UI and DSP tests. The app path is printed on completion. The VST3 bundle is produced alongside the standalone. No audio plug-in is installed.

* `MATRATZE.patch` contains the complete rendering change. Apply it alone for a standard upstream build.
* `local-build.patch` adds the native render and UI-test executables to the local build, prints the bounds of the controls, and omits CLAP and link-time optimization.
* `verify.sh` runs the UI and geometry checks against the standalone build under an isolated temporary home.

The app retains the upstream bundle identifier and preference locations. Running the app normally may share preferences and user presets with another installed copy.

The panel wordmark reads SYMP Milieu and the maker badge reads SYMP. The bundle name, host ID and preset locations retain the upstream identity.

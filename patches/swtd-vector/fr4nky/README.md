# FR4NKY 0.1.10 · Vector renderer

This patch targets the [experimental FR4NKY release](https://github.com/swtdr34mz-afk/FR4NKY/tree/11acf90113c932f78695e46637794fd8508d9778) by swtdr34mz. See LICENSE for MPL 2.0 terms, JUCE-LICENSE.md and the two font notices. The header, empty module bays and maker mark use vector paths traced from that revision’s artwork. The donor knobs, dial shadows, weathering, leads, rivets, grille and glow use paths and gradients. Donor colours used for automatic label contrast and the individual rotary travel angles are preserved. The finish and knob silhouettes are approximations of the photographic material. JUCE caches the vector drawing at display resolution. The binary data target embeds four fonts only. PNGs in this package document the test runs.

## Native checks

The two default INIT PATCH captures measure 2480 × 1770 at a 1240 × 885 viewport. Two other paired views under audit set each donor to index 0 or 3, clamped to the donor's actual range. All three pairs have identical recursive control inventories. Of 81 knob components, 52 are visible at startup, 39 in bank0 and 78 in bank3. The 169 records include 10 buttons, 23 selectors, 12 donor plates, 12 effect arrows, 16 zoom tabs and three readouts. Model records cover all 12 touch plates, five preset-bar controls and 16 module and donor rectangles.

Each of the 45 choices across the 12 selectable slots was tested individually with other modules at startup values. The 7,605 component records and 720 module records match byte for byte. This tests bindings, local geometry, labels, visibility and active states. It does not exercise all possible combinations, drag gestures or host integrations. The engine suite passed with zero failures. Native snapshot processing reported peak 0.492 and state size 4751 bytes for both versions.

## Rebuild

Apple Silicon, JUCE 8.0.9, CMake, Ninja and the macOS toolchain were used. The local release build disabled link-time optimization in a temporary JUCE copy. The standard build below uses upstream optimization flags. The supplied standalone is ad hoc signed and has no notarization. The independent native probes were built with -O1 and reused compiled JUCE modules. The commands below rebuild the probes using the same application sources and stock JUCE. Use a fresh directory for the comparison output.

```sh
set -eu
out="$PWD"
git clone https://github.com/swtdr34mz-afk/FR4NKY.git source
git clone --branch 8.0.9 --depth 1 https://github.com/juce-framework/JUCE.git JUCE
cd source
git checkout --detach 11acf90113c932f78695e46637794fd8508d9778
git apply "$out/fr4nky.patch"
cmake -G Ninja -B build -DCMAKE_BUILD_TYPE=Release -DFR4NKY_JUCE_DIR="$out/JUCE" -DCMAKE_OSX_ARCHITECTURES=arm64
cmake --build build --target Fr4nky_Standalone -j3
cmake -G Ninja -S tests -B build-tests -DCMAKE_BUILD_TYPE=Release
cmake --build build-tests --target engine_tests -j2
build-tests/engine_tests
mkdir "$out/run"
cp -R "$out/audit" "$out/run/"
for side in before after; do
    mkdir "$out/$side"
    git archive HEAD | tar -x -C "$out/$side"
    (
        cd "$out/$side"
        if test "$side" = after; then git apply "$out/fr4nky.patch"; fi
        python3 "$out/run/audit/isolate.py" src
        printf '\ninclude("%s/run/audit/inventory.cmake")\n' "$out" >>CMakeLists.txt
        cmake -G Ninja -B build -DCMAKE_BUILD_TYPE=Release -DFR4NKY_JUCE_DIR="$out/JUCE" -DCMAKE_OSX_ARCHITECTURES=arm64
        cmake --build build --target Fr4nkyInventory -j3
        sh "$out/run/audit/capture.sh" "$side" "$PWD/build/Fr4nkyInventory_artefacts/Release/Fr4nkyInventory"
    )
done
python3 "$out/run/audit/model.py"
```

The probe redirects settings, presets and unlock storage into its private test directory. Only the comparison copies use that redirection. The production patch changes CMake resources and the drawing code in PluginEditor.cpp, Look.cpp, Render.cpp and DonorArt.cpp. DSP, processing, presets, IDs, control interactions and layout stay at the pinned revision.

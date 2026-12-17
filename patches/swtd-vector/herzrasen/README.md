# HERZRASEN 1.0.9 · JUCE vector renderer

The [upstream instrument](https://github.com/swtdr34mz-afk/HERZRASEN/tree/ad92bdf8b71d837bec8c5ead3314bc0582bb636d) retains its original plug-in identity, DSP, kits, automation IDs, interaction code and control layout. The changes cover the renderer, the panel's housing and maker mark, the artwork helper for the screws and the build's asset list. Studio and Edit are unchanged.

JUCE paths and gradients draw the dark housing, dial inserts, knurling, button caps and backlit pads. The existing editor caches vector surfaces at its display density. The instrument’s dot-matrix screen retains its original 5 × 7 glyph data and draws the dots as vector rectangles. The supplied maker mark's alpha contour was traced into Bézier paths with Potrace, preserving the original placement and aspect ratio. The original source PNG remains in the upstream checkout as a reference. The refreshed CMake asset list contains only Fira Sans Bold and SemiBold. The PNG captures in this folder are verification evidence.

## Evidence

* Native before and after snapshots show preset 02 HERZSCHLAG at an identical 1481 × 885 viewport rendered at 2× density. The editor fits the desktop. The remembered initial window sizes in the two upstream test logs differ. Their final capture sizes agree.
* Panel, Studio and Edit each matched all 94 recursive records, including the root and inactive layers. The panel contains three knobs, eight encoders, 44 function keys, 12 pads, 16 step keys and one display. Ten custom toolbar regions are in audit/bar-model.tsv.
* All 4,680 model records matched. The inventory covers 12 tracks × 18 pages × eight encoder slots with and without a held step, including inactive slots. The physical locations of the encoders are in the component inventory. Studio contributes 84 strip positions. Edit contributes 1,140 positions across all tracks, including shared FX and inactive machine slots. The probe uses the runtime page mapping and Edit group definitions, with the Studio and Edit layout formulas from the pinned source.
* Studio and Edit before/after images matched byte for byte. Both upstream snapshot runs passed state restoration, zero overlaps, and closing. All 1,480 engine checks passed. The inventory checks mappings and geometry. It does not exercise every mouse gesture or host configuration.

## Rebuild and verify on Apple Silicon

Run in this folder with CMake, Ninja, Git, Python 3 and the macOS developer tools available. The extra target is included only in the test checkout.

```sh
set -eu
out="$PWD"
git clone https://github.com/swtdr34mz-afk/HERZRASEN.git source
git clone --branch 8.0.9 --depth 1 https://github.com/juce-framework/JUCE.git JUCE
test "$(git -C JUCE rev-parse HEAD)" = f72bad64d29715216226685810c5196bd0d79d77
cd source
git checkout --detach ad92bdf8b71d837bec8c5ead3314bc0582bb636d
printf '\ninclude("%s/audit/inventory.cmake")\n' "$out" >> CMakeLists.txt
cmake -G Ninja -B build -DCMAKE_BUILD_TYPE=Release -DHZ_JUCE_DIR="$out/JUCE" -DCMAKE_OSX_ARCHITECTURES=arm64 -DHZ_SNAPSHOT=ON
for side in before after; do
    if [ "$side" = after ]; then
        git apply --check "$out/herzrasen.patch"
        git apply "$out/herzrasen.patch"
        git diff --check
        git diff --exit-code -- dsp src/PluginProcessor.cpp src/PluginProcessor.h src/PluginEditor.cpp src/PluginEditor.h src/ui/Studio.cpp src/ui/Edit.cpp
    fi
    cmake --build build --target HerzInventory HerzrasenShot -j 4
    cp build/HerzInventory_artefacts/Release/HerzInventory "$out/$side-probe"
    build/HerzrasenShot_artefacts/Release/HerzrasenShot "$PWD/build/$side.png" 1 1 > "$out/$side.log"
done
sh "$out/audit/compare.sh" "$out/before-probe" "$out/after-probe"
python3 "$out/audit/model.py"
cmake --build build --target Herzrasen_Standalone -j 4
app=build/Herzrasen_artefacts/Release/Standalone/HERZRASEN.app
codesign --force --sign - "$app"
codesign --verify --deep --strict --verbose=2 "$app"
cmake -G Ninja -S tests -B build-tests -DCMAKE_BUILD_TYPE=Release
cmake --build build-tests --target engine_tests -j 2
build-tests/engine_tests
```

The local snapshot and inventory tools linked precompiled modules from the same JUCE revision. The refreshed probe used a previously compiled font library with identical Fira Sans files. The app uses the project's own standalone target and is ad hoc signed for local use. It is not notarized. The original 10.13 deployment target triggered SDK warnings. Older macOS versions and DAW hosts were not tested.

## Source notices

HERZRASEN and the modified renderer use MPL-2.0, copyright 2026 swtdr34mz. See LICENSE. Fira Sans uses SIL OFL 1.1. See OFL-FiraSans.txt. JUCE 8.0.9 modules use AGPLv3 or commercial licensing. See JUCE-LICENSE.md. This is a local evaluation build. Distribution and branding rights have not been assessed.

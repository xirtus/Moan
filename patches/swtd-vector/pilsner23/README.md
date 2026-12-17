# PILSNER-23 0.3.7 · Vector renderer

Pinned [upstream source](https://github.com/swtdr34mz-afk/PILSNER-23/tree/08e30759d70ecf8ad5b86a28b849b7c3b79b0e07). The patch changes Render.cpp and the ink compositing step in Panel::makeBackground. All control placement, patch routing, gestures, programs, parameters and DSP come from the pinned version.

JUCE draws the enamel, slate frame, two-tone skirt knobs, seven-sided level caps, toggle hardware, glass, keycaps, pads and posts from shapes, strokes and gradients. The original vector steel pins and patch cables stay intact. The editor caches vector draws at display density. Its binary assets are the two Fira Sans fonts. The PNGs in this folder document the native editor and are never loaded by the instrument.

## Checks

* The before and after captures use preset 02 SCHAUMKRONE at the same native viewport of 1496 × 884, rendered at 2× for 2992 × 1768 output. The original design uses 1600 × 946 coordinates.
* The 152 recursive records include 50 knobs, 8 switches, 9 buttons, one run key, 4 pads, 4 looper strips, 13 LEDs, a display, 39 patch posts, a cable overlay and 14 zoom tabs. The probe compares all 58 distinct exposed parameter IDs. It separately records all 15 patch inputs and 24 outputs with index, label and center. The source audit compares seven toolbar hit areas.
* The [first historical image](https://github.com/swtdr34mz-afk/PILSNER-23/blob/d17ebf1c459e1a1c31392c15d63a38362b077b12/docs/panel.png) was 0.1.0, with cream and gold paint and a 24-unit post diameter. The [catalog image](https://github.com/swtdr34mz-afk/PILSNER-23/blob/84f630c86e6e503d91f7e58dd52ed769f24f0767/docs/panel.png) dates to 0.2.1, with red and slate paint and a 30-unit post diameter. Since 0.2.1, the upstream Panel.cpp has enlarged the small print and changed the bottom caption to ORGANISMIC DRUM MACHINE. Both test captures use 0.3.7.
* The independent engine suite passed. Logs include the upstream state and overlap checks.

## Rebuild on Apple Silicon

In this directory with Git, CMake, Ninja and the macOS toolchain installed, run the following. The inventory target is added only in this test checkout.

```sh
set -eu
out="$PWD"
git clone https://github.com/swtdr34mz-afk/PILSNER-23.git source
git clone --branch 8.0.9 --depth 1 https://github.com/juce-framework/JUCE.git JUCE
test "$(git -C JUCE rev-parse HEAD)" = f72bad64d29715216226685810c5196bd0d79d77
cd source
git checkout --detach 08e30759d70ecf8ad5b86a28b849b7c3b79b0e07
printf '\ninclude("%s/audit/inventory.cmake")\n' "$out" >> CMakeLists.txt
cmake -G Ninja -B build -DCMAKE_BUILD_TYPE=Release -DPILSNER23_JUCE_DIR="$out/JUCE" -DCMAKE_OSX_ARCHITECTURES=arm64 -DPILSNER23_SNAPSHOT=ON
for side in before after; do
    if [ "$side" = after ]; then
        git apply --check "$out/pilsner.patch"
        git apply "$out/pilsner.patch"
        git diff --check
        git diff --exit-code -- . ':!CMakeLists.txt' ':!src/ui/Render.cpp' ':!src/ui/Panel.cpp'
    fi
    cmake --build build --target PilsnerInventory PilsnerShot -j 4
    cp build/PilsnerInventory_artefacts/Release/PilsnerInventory "$out/$side-probe"
    build/PilsnerShot_artefacts/Release/PilsnerShot "$PWD/build/$side.png" 1 1 > "$out/$side.log"
done
sh "$out/audit/compare.sh" "$out/before-probe" "$out/after-probe"
cmake --build build --target Pilsner_Standalone -j 3
app="build/Pilsner_artefacts/Release/Standalone/PILSNER-23.app"
codesign --force --sign - "$app"
codesign --verify --deep --strict --verbose=2 "$app"
cmake -G Ninja -S tests -B build-tests -DCMAKE_BUILD_TYPE=Release
cmake --build build-tests --target engine_tests -j 2
build-tests/engine_tests
```

The inventory and snapshot probes linked precompiled JUCE 8.0.9 modules. The app uses the upstream standalone target with a local ad hoc signature. It is not notarized. The upstream macOS 10.13 target generated SDK warnings. Older systems and DAW hosts were not tested.

## Source notices

PILSNER-23 and the modified renderer are MPL-2.0, copyright 2026 swtdr34mz. See LICENSE. Fira Sans uses SIL OFL 1.1. See OFL-FiraSans.txt. JUCE modules use AGPLv3 or commercial licensing. See JUCE-LICENSE.md. This is a local evaluation build. Distribution rights have not been assessed.

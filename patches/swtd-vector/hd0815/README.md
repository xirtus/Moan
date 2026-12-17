# HD-0815 0.5.9 · Vector renderer

Pinned [upstream source](https://github.com/swtdr34mz-afk/HD-0815/tree/139a586bb1ac7032b91d6ff8b9d12e8ed214db40). The patch changes only ArtRender.cpp, Toggle.cpp and Render.cpp in src/ui. The editor, control placement, parameter IDs, programs and DSP stay at the pinned version.

The case, ridged knobs, bat toggles, display glass, keycaps and round LED lenses use paths, gradients, strokes and shapes. JUCE rasterizes these graphics to its existing caches for display. The binary resource list contains just two Fira Sans fonts. The PNGs in this folder document the native editor. The light controls still affect the finish, shadows and reflections. The vector shading approximates the original materials.

## Checks

* Both captures show kit 01 THUNDER with the Studio lighting preset. The same native 1496 × 797 editor viewport was captured at 2× density, yielding 2992 × 1594. The original layout uses 1680 × 896 coordinates.
* All 171 recursive component records matched byte for byte. They include 43 knobs, 14 switches, 72 panel keys, 12 function buttons, 6 LEDs, four readouts, one display and two file-drag keys. All 57 exposed knob and switch IDs and their local bounds match. The source audit also compares the 12 toolbar hit rectangles.
* Upstream Hd0815Shot checks audio bounds, CC 74 behavior, state, drag audio and MIDI, step toggling, lane length and speed, ratchets, probability, modulation controls, locks and pattern chaining. Both runs reported zero UI failures.

## Rebuild on Apple Silicon

In this directory with Git, CMake, Ninja and the macOS toolchain installed, run the following. The inventory target is added only in this test checkout.

```sh
set -eu
out="$PWD"
git clone https://github.com/swtdr34mz-afk/HD-0815.git source
git clone --branch 8.0.9 --depth 1 https://github.com/juce-framework/JUCE.git JUCE
test "$(git -C JUCE rev-parse HEAD)" = f72bad64d29715216226685810c5196bd0d79d77
cd source
git checkout --detach 139a586bb1ac7032b91d6ff8b9d12e8ed214db40
printf '\ninclude("%s/audit/inventory.cmake")\n' "$out" >> CMakeLists.txt
cmake -G Ninja -B build -DCMAKE_BUILD_TYPE=Release -DHD0815_JUCE_DIR="$out/JUCE" -DCMAKE_OSX_ARCHITECTURES=arm64 -DHD0815_SNAPSHOT=ON
for side in before after; do
    if [ "$side" = after ]; then
        git apply --check "$out/hd0815.patch"
        git apply "$out/hd0815.patch"
        git diff --check
        git diff --exit-code -- . ':!CMakeLists.txt' ':!src/ui/Render.cpp' ':!src/ui/ArtRender.cpp' ':!src/ui/Toggle.cpp'
    fi
    cmake --build build --target HdInventory Hd0815Shot -j 4
    cp build/HdInventory_artefacts/Release/HdInventory "$out/$side-probe"
    build/Hd0815Shot_artefacts/Release/Hd0815Shot "$PWD/build/$side.png" 1 > "$out/$side.log"
done
sh "$out/audit/compare.sh" "$out/before-probe" "$out/after-probe"
cmake --build build --target Hd0815_Standalone -j 3
app="build/Hd0815_artefacts/Release/Standalone/HD-0815.app"
codesign --force --sign - "$app"
codesign --verify --deep --strict --verbose=2 "$app"
cmake -G Ninja -S tests -B build-tests -DCMAKE_BUILD_TYPE=Release
cmake --build build-tests --target engine_tests -j 2
build-tests/engine_tests
```

The inventory and snapshot probes linked precompiled JUCE 8.0.9 modules. The app uses the upstream standalone target with a local ad hoc signature. It is not notarized. The upstream macOS 10.13 target generated SDK warnings. Older systems and DAW hosts were not tested.

## Source notices

HD-0815 and the modified renderer are MPL-2.0, copyright 2026 swtdr34mz. See LICENSE. Fira Sans uses SIL OFL 1.1. See OFL-FiraSans.txt. JUCE modules use AGPLv3 or commercial licensing. See JUCE-LICENSE.md. This is a local evaluation build. Distribution rights have not been assessed.

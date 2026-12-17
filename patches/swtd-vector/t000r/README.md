# T000R! 0.7.5 · Vector renderer

Pinned [upstream source](https://github.com/swtdr34mz-afk/T000R/tree/688ca40118a5e5792ed28e2c30239ae4f0704d4a). The patch updates the drawing routines in Render.cpp, the scoreboard and ink compositing in Panel.cpp, and the scoreboard data in DotFont.h. DSP, IDs, control placement, program definitions and interaction routines stay at the pinned version.

The night-blue enamel, brushed steel, rotary dials, fader caps, illuminated switches and display glass use JUCE shapes, paths and gradients. The original DejaVu-derived scoreboard typeface is encoded as horizontal runs of vector LED circles. All 64 glyph layouts match the upstream lamp positions exactly. The editor caches graphics at display density. Only two Fira Sans fonts are embedded. PNGs are native test evidence.

## Checks

* Kit 01 KICK OFF was captured at a native viewport of 1369 × 885 and 2× density, 2738 × 1770. Full-size panel, Sound, SEQ and held-step SEQ pairs are supplied. The files named studio use the source name for SEQ.
* Each view matched all 306 recursive records, including local bounds, names, exposed parameter IDs and visibility. There are 200 knob instances, 11 faders, 65 buttons and 18 zoom tabs. Panel shows 62 knobs and 11 faders. Sound shows 158 knobs and one fader. Each of ten selected tracks was also checked for all 62 visible panel knobs.
* All seven toolbar rectangles and 301 sequencer model slots matched. These include 160 steps, 70 strip controls and three held-step fields. The independent engine test, state round trip, sequencer test and zero-overlap check passed.
* The [0.1.0 image](https://github.com/swtdr34mz-afk/T000R/blob/01d5a874b551b3949fa2b3b65620e7e6babafd9e/docs/panel.png) predates the [0.5.0 catalog panel](https://github.com/swtdr34mz-afk/T000R/blob/400619ec339e32f62b7d14ba6e762f121b89d1b2/docs/panel.png). The pinned 0.7.5 editor shows ten mixer caps plus a Morph crossfader, cyan display lighting, SEQ, and the ENGINE, FM TYPE and SAMPLE controls. Both comparison images use that build.

## Rebuild on Apple Silicon

In this directory with Git, CMake, Ninja and the macOS toolchain installed, run the following. The inventory target is added only in this test checkout.

```sh
set -eu
out="$PWD"
git clone https://github.com/swtdr34mz-afk/T000R.git source
git clone --branch 8.0.9 --depth 1 https://github.com/juce-framework/JUCE.git JUCE
test "$(git -C JUCE rev-parse HEAD)" = f72bad64d29715216226685810c5196bd0d79d77
cd source
git checkout --detach 688ca40118a5e5792ed28e2c30239ae4f0704d4a
printf '\ninclude("%s/audit/inventory.cmake")\n' "$out" >> CMakeLists.txt
printf '\nset_property(TARGET juce_recommended_lto_flags PROPERTY INTERFACE_COMPILE_OPTIONS "")\nset_property(TARGET juce_recommended_lto_flags PROPERTY INTERFACE_LINK_LIBRARIES "")\n' >> CMakeLists.txt
cmake -G Ninja -B build -DCMAKE_BUILD_TYPE=Release -DTOOR_JUCE_DIR="$out/JUCE" -DCMAKE_OSX_ARCHITECTURES=arm64 -DTOOR_SNAPSHOT=ON
for side in before after; do
    if [ "$side" = after ]; then
        git apply --check "$out/tooor.patch"
        git apply "$out/tooor.patch"
        git diff --check
        git diff --exit-code -- . ':!CMakeLists.txt' ':!src/ui/Render.cpp' ':!src/ui/Panel.cpp' ':!src/ui/DotFont.h'
    fi
    cmake --build build --target ToorInventory ToorShot -j 4
    cp build/ToorInventory_artefacts/Release/ToorInventory "$out/$side-probe"
    build/ToorShot_artefacts/Release/ToorShot "$PWD/build/$side.png" 1 0 > "$out/$side.log"
done
for side in before after; do
    sh "$out/audit/capture.sh" "$side" "$out/$side-probe"
done
python3 "$out/audit/model.py"
cmake --build build --target Toor_Standalone -j 3
app="build/Toor_artefacts/Release/Standalone/T000R.app"
codesign --force --sign - "$app"
codesign --verify --deep --strict --verbose=2 "$app"
cmake -G Ninja -S tests -B build-tests -DCMAKE_BUILD_TYPE=Release
cmake --build build-tests --target engine_tests -j 2
build-tests/engine_tests
```

The inventory and snapshot probes linked precompiled JUCE 8.0.9 modules. The app uses the upstream standalone target with link-time optimization disabled, a prebuilt juceaide from JUCE 8.0.9 and an ad hoc signature. The rebuild above creates juceaide from the same source. It is not notarized. The upstream macOS 10.13 target generated SDK warnings. Older systems and DAW hosts were not tested.

## Source notices

T000R and the modified renderer are MPL-2.0, copyright 2026 swtdr34mz. See LICENSE. Fira Sans uses SIL OFL 1.1. See OFL-FiraSans.txt. Project Nayuki QR uses MIT. See QR-NOTICE.md. JUCE modules use AGPLv3 or commercial licensing. See JUCE-LICENSE.md. This is a local evaluation build. Distribution rights have not been assessed.

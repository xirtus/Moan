# MF FRANZBÄR 0.5.19 · Vector renderer

Pinned [upstream source](https://github.com/swtdr34mz-afk/MF-FRANZB-R/tree/ace9b0de2b1c57521cd1d56b085e8d7451684365). Only src/Art.cpp changes. The aluminium, varnished oak, charcoal panel, rotary shells, button caps and fader caps use paths, gradients and geometric marks. JUCE caches these vector draws. The only embedded assets are the two DejaVu Sans Mono fonts. PNGs are native test evidence.

## Checks

* The captures show kit 01 at a 1443 × 885 native viewport, rendered at 2× for 2886 × 1770 images. The design uses 1876 × 1150 coordinates. The [catalog image](https://github.com/swtdr34mz-afk/MF-FRANZB-R/blob/0ec6eccb0068fcebd93421b6027daec61709cc40/docs/panel.png) dates to 0.2.0. The two native renders use 0.5.19.
* In STEP, ACC, ROLL, SOUND, PATTERN, SELECT, LENGTH, MUTE and STEP with Shift, all 152 recursive component records and 76 exposed parameter IDs matched. These include 59 knobs, 14 faders, 3 switches, 50 hardware buttons, 15 zoom tabs and the two drag keys. The probe sets panel modes directly to check geometry. All ten CV3 sound knobs p34 through p43 are visible and enabled in every mode. Their bounds and labels are in audit/cv3.tsv.
* The C engine suite passed. The native UI suite returned two failures on both builds. The logs match byte for byte. The 100% and 90% window tests expected widths of 1876 and 1688 on a 1512 × 949 work area. The sizing probe recorded 1443 for both requests, including after reopening and in a fresh instance. At 65% and 70%, widths 1219 and 1313 were retained exactly. See audit/sizing.log. Project size at 60%, patterns, mutes, audio outputs, MIDI and drag tests passed.

## Rebuild on Apple Silicon

From this directory with Git, CMake, Ninja and Apple developer tools installed, use a temporary test checkout.

```sh
set -eu
out="$PWD"
git clone https://github.com/swtdr34mz-afk/MF-FRANZB-R.git source
git clone --branch 8.0.9 --depth 1 https://github.com/juce-framework/JUCE.git JUCE
cd source
git checkout --detach ace9b0de2b1c57521cd1d56b085e8d7451684365
printf '\ninclude("%s/audit/inventory.cmake")\n' "$out" >> tools/render/CMakeLists.txt
printf '\nset_property(TARGET juce_recommended_lto_flags PROPERTY INTERFACE_COMPILE_OPTIONS "")\nset_property(TARGET juce_recommended_lto_flags PROPERTY INTERFACE_LINK_LIBRARIES "")\n' >> CMakeLists.txt
cmake -G Ninja -S tools/render -B build-render -DFB_JUCE_DIR="$out/JUCE" -DCMAKE_OSX_ARCHITECTURES=arm64 -DCMAKE_BUILD_TYPE=Release
for side in before after; do
    if [ "$side" = after ]; then
        git apply --check "$out/franzbaer.patch"
        git apply "$out/franzbaer.patch"
        git diff --check
    fi
    cmake --build build-render --target inventory fb_ui_test -j 3
    sh "$out/audit/capture.sh" "$side" "$PWD/build-render/inventory_artefacts/Release/inventory"
    build-render/fb_ui_test_artefacts/Release/fb_ui_test > "$out/$side.log" || cat "$out/$side.log"
done
cmake --build build-render --target sizing -j 3
build-render/sizing_artefacts/Release/sizing > "$out/audit/sizing.log"
mkdir -p tests/out
(cd tests && cc -O2 -o demo demo.c ../dsp/*.c -lm && ./demo) > "$out/engine.log"
python3 "$out/audit/model.py"
cmake -G Ninja -B build -DFB_JUCE_DIR="$out/JUCE" -DCMAKE_OSX_ARCHITECTURES=arm64 -DCMAKE_BUILD_TYPE=Release
cmake --build build --target Franzbaer_Standalone -j 3
app="build/Franzbaer_artefacts/Release/Standalone/MF FRANZBAER.app"
codesign --force --sign - "$app"
codesign --verify --deep --strict --verbose=2 "$app"
```

The probes linked precompiled JUCE 8.0.9 modules. The standalone target used a prebuilt juceaide from the same source and disabled link-time optimization. The app is ad hoc signed for local use and is not notarized. DAW hosts were not tested.

## Notices

MF FRANZBÄR and the modified renderer use MPL-2.0, copyright 2026 swtdr34mz. See LICENSE, LICENSE-DejaVu.txt, QR-NOTICE.md and JUCE-LICENSE.md. This is a local evaluation build. Distribution rights have not been assessed.

# BA-55 vector pilot

The build uses BA-55 1.0.20 at 7009cc512cebb2bb44618f8d41eef36d8bcb8c82 with the upstream JUCE 8.0.9 pin. Keep the GPL-3.0 source, LXR notice and OFL font notices alongside the project. This unofficial skin has the upstream plugin ID. Test it in isolation to avoid duplicate registrations.

On an Apple Silicon Mac with CMake, Ninja and Xcode installed, run the following commands with both patches in the current directory.

```sh
git clone https://github.com/swtdr34mz-afk/BA-55-VST BA55-pilot
cd BA55-pilot
git checkout --detach 7009cc512cebb2bb44618f8d41eef36d8bcb8c82
git apply ../ba55-layout-probe.patch
cmake -S . -B build -G Ninja -DBA_TOOLS=ON '-DBA_FORMATS=VST3;Standalone' -DCMAKE_BUILD_TYPE=Release -DCMAKE_OSX_ARCHITECTURES=arm64
cmake --build build -j 6 --target ba_render
renderer=build/ba_render_artefacts/Release/ba_render
BA_LAYOUT=1 "$renderer" original.png 0 1 1 > original.log
sed '$d' original.log > original.tsv
git apply ../ba55-vector.patch
cmake --build build -j 6 --target ba_render ba_ui_test BA55_VST3 BA55_Standalone
BA_LAYOUT=1 "$renderer" vector.png 0 1 1 > vector.log
sed '$d' vector.log > vector.tsv
cmp original.tsv vector.tsv
python3 ../audit_vector.py
for bundle in build/BA55_artefacts/Release/Standalone/BA-55.app build/BA55_artefacts/Release/VST3/BA-55.vst3
do
    codesign --force --sign - "$bundle"
    codesign --verify --strict --verbose=2 "$bundle"
done
build/ba_ui_test_artefacts/Release/ba_ui_test
```

The optional layout probe changes only the snapshot tool. The tab-separated output records the runtime type, name, parameter index (-1 for children outside the Control class), local bounds and visibility for each direct child in panel order. The comparison covers preset 0 with transport and groove enabled and step 5 pressed. It does not test every visual state.

The new vector drawing routines paint the panel metal, knobs, encoders and pads. The chrome switches use the upstream vector primitives. The panel retains the upstream static background cache, fonts, displays, Studio view, MIDI handlers and host parameters. The original wordmark is traced as a JUCE vector path. A native editor snapshot exercises the real component tree without a DAW.

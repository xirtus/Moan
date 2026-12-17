# FIKH-ST vector editor verification

Use the following commands from the folder with both patches and audit_vector.py on Apple Silicon. Local builds retain the upstream IDs and should be kept separate from a stock installation.

```sh
git clone https://github.com/swtdr34mz-afk/FIKH-ST FIKH-ST-pilot
cd FIKH-ST-pilot
git checkout --detach 20b17f1b9de18b34459f1f232829e68425042639
git apply ../fikh-layout-probe.patch
cmake -S tools/render -B build-render -G Ninja -DCMAKE_BUILD_TYPE=Release -DCMAKE_OSX_ARCHITECTURES=arm64
cmake --build build-render --target fkst_render -j 4
capture_panels() {
    for n in 1 11 22; do
        suffix="-$n"
        if [ "$n" = 1 ]; then suffix=""; fi
        FK_LAYOUT=1 build-render/fkst_render_artefacts/Release/fkst_render "$1$suffix.png" "$n" 1 1.5 > "$1$suffix.log"
        sed '$d' "$1$suffix.log" > "$1$suffix.tsv"
    done
}
capture_panels original
git apply ../fikh-vector.patch
cmake --build build-render -j 4 --target fkst_render fkst_ui_test fkst_race_test
capture_panels vector
for s in '' -11 -22; do cmp "original$s.tsv" "vector$s.tsv"; done
SWTD_NO_FIT=1 build-render/fkst_ui_test_artefacts/Release/fkst_ui_test
build-render/fkst_race_test_artefacts/Release/fkst_race_test
c++ -std=c++17 -O2 -ffp-contract=off -Idsp tests/engine_test.cpp src/Engine.cpp dsp/fikh_core.c -o tests/engine_test
./tests/engine_test
cmake -S . -B build -G Ninja '-DFKST_FORMATS=VST3;Standalone' -DCMAKE_BUILD_TYPE=Release -DCMAKE_OSX_ARCHITECTURES=arm64
cmake --build build -j 4 --target FikhSt_VST3 FikhSt_Standalone
python3 ../audit_vector.py
for f in build/FikhSt_artefacts/Release/VST3/FIKH-ST.vst3 build/FikhSt_artefacts/Release/Standalone/FIKH-ST.app; do
    codesign --force --sign - "$f"
    codesign --verify --strict --verbose=2 "$f"
done
```

Both CMake projects can reuse the same JUCE 8.0.9 checkout via `-DFKST_JUCE_DIR=/path/to/JUCE`. The optional inventory probe only changes tools/render/render.cpp.

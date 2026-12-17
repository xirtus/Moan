# DR34MLESS native vector verification

Run the commands in the folder containing the two patches, capture.sh, audit_vector.py, check_layout.py and audit_symbols.sh. This local Apple Silicon build uses the same plugin ID as the stock release. Keep it isolated from a stock installation.

```sh
git clone https://github.com/swtdr34mz-afk/DR34MLESS DR34MLESS-pilot
cd DR34MLESS-pilot
git checkout --detach a286368fdc7f7f64fc1c7e6c3b2a424729677761
git apply ../dr34mless-layout-probe.patch
cmake -S tools/render -B build-render -G Ninja -DCMAKE_BUILD_TYPE=Release -DCMAKE_OSX_ARCHITECTURES=arm64
cmake --build build-render --target dd_render -j 3
bash ../capture.sh build-render/dd_render_artefacts/Release/dd_render original
git apply ../dr34mless-vector.patch
cmake --build build-render --target dd_render dd_ui_test dd_play_test -j 3
bash ../capture.sh build-render/dd_render_artefacts/Release/dd_render vector
test_home="$(mktemp -d)"
mkdir -p "$test_home/Documents" "$test_home/Library"
HOME="$test_home" CFFIXED_USER_HOME="$test_home" SWTD_NO_FIT=1 build-render/dd_ui_test_artefacts/Release/dd_ui_test
HOME="$test_home" CFFIXED_USER_HOME="$test_home" build-render/dd_play_test_artefacts/Release/dd_play_test
(cd tests && mkdir -p out && cc -O2 -o demo demo.c ../dsp/*.c -lm && ./demo)
cmake -S . -B build -G Ninja '-DDD_FORMATS=VST3;Standalone' -DCMAKE_BUILD_TYPE=Release -DCMAKE_OSX_ARCHITECTURES=arm64
cmake --build build -j 3 --target Dr34mless_VST3 Dr34mless_Standalone
python3 ../audit_vector.py
python3 ../check_layout.py
bash ../audit_symbols.sh
for f in build/Dr34mless_artefacts/Release/VST3/DR34MLESS.vst3 build/Dr34mless_artefacts/Release/Standalone/DR34MLESS.app; do
    codesign --force --sign - "$f"
    codesign --verify --strict --verbose=2 "$f"
done
```

Both CMake projects can reuse JUCE 8.0.9 via `-DDD_JUCE_DIR=/path/to/JUCE`. The optional inventory probe changes only the renderer. It records the component hierarchy under the native shell, including each layer-dependent parameter and the ID of any linked partner. The capture script compares the inventories byte for byte on patch 1 for both views and all three layer selections.

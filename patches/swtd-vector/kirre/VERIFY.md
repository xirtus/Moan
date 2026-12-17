# KIRRE native vector verification

Run the commands in the folder containing the three patches, capture.sh, audit_vector.py, check_layout.py and audit_symbols.sh. This local Apple Silicon build uses the same plugin ID as the stock release. Keep it isolated from a stock installation.

```sh
git clone https://github.com/swtdr34mz-afk/KIRRE KIRRE-pilot
cd KIRRE-pilot
git checkout --detach 2365e563ad66e1263ae59a6681bebba0271bc276
git apply ../kirre-layout-probe.patch
cmake -S tools/render -B build-render -G Ninja -DCMAKE_BUILD_TYPE=Release -DCMAKE_OSX_ARCHITECTURES=arm64
cmake --build build-render --target kr_render -j 3
bash ../capture.sh build-render/kr_render_artefacts/Release/kr_render original
git apply ../kirre-vector.patch ../kirre-display-probe.patch
cmake --build build-render --target kr_render kr_ui_test -j 3
bash ../capture.sh build-render/kr_render_artefacts/Release/kr_render vector
test_home="$(mktemp -d)"
mkdir -p "$test_home/Documents" "$test_home/Library"
HOME="$test_home" CFFIXED_USER_HOME="$test_home" SWTD_NO_FIT=1 KR_TEST_SCALE=0.75 build-render/kr_ui_test_artefacts/Release/kr_ui_test
(cd tests && mkdir -p out && cc -O2 -o demo demo.c ../dsp/*.c -lm && ./demo)
cmake -S . -B build -G Ninja '-DKR_FORMATS=VST3;Standalone' -DCMAKE_BUILD_TYPE=Release -DCMAKE_OSX_ARCHITECTURES=arm64
cmake --build build -j 3 --target Kirre_VST3 Kirre_Standalone
python3 ../audit_vector.py
python3 ../check_layout.py
bash ../audit_symbols.sh
for f in build/Kirre_artefacts/Release/VST3/KIRRE.vst3 build/Kirre_artefacts/Release/Standalone/KIRRE.app; do
    codesign --force --sign - "$f"
    codesign --verify --strict --verbose=2 "$f"
done
```

Both CMake projects can reuse JUCE 8.0.9 via `-DKR_JUCE_DIR=/path/to/JUCE`. The optional inventory probe changes only the renderer. It records component paths, types, labels, indices, bounds and visibility, plus the zoom rectangles. The capture script compares inventories byte for byte on program 1 for Panel, Faders, Filters zoom and Mod Matrix zoom.

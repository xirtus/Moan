# UNFASSBAR-M native vector verification

Run the commands in the folder containing the three patches, capture.sh, audit_vector.py, check_layout.py and audit_symbols.sh. This local Apple Silicon build uses the same plugin ID as the stock release. Keep it isolated from a stock installation.

```sh
git clone https://github.com/swtdr34mz-afk/UNFASSBAR-M UNFASSBAR-M-pilot
cd UNFASSBAR-M-pilot
git checkout --detach a628edef9d5e924c66022d78b7824e0c64c086c2
git apply ../unfassbar-m-layout-probe.patch
cmake -S tools/render -B build-render -G Ninja -DCMAKE_BUILD_TYPE=Release -DCMAKE_OSX_ARCHITECTURES=arm64
cmake --build build-render --target um_render -j 3
bash ../capture.sh build-render/um_render_artefacts/Release/um_render original
git apply ../unfassbar-m-vector.patch ../unfassbar-m-display-probe.patch
cmake --build build-render --target um_render um_ui_test -j 3
bash ../capture.sh build-render/um_render_artefacts/Release/um_render vector
test_home="$(mktemp -d)"
mkdir -p "$test_home/Documents" "$test_home/Library"
HOME="$test_home" CFFIXED_USER_HOME="$test_home" SWTD_NO_FIT=1 UM_TEST_SCALE=0.75 build-render/um_ui_test_artefacts/Release/um_ui_test
(cd tests && mkdir -p out && cc -O2 -o demo demo.c ../dsp/*.c -lm && ./demo)
cmake -S . -B build -G Ninja '-DUM_FORMATS=VST3;Standalone' -DCMAKE_BUILD_TYPE=Release -DCMAKE_OSX_ARCHITECTURES=arm64
cmake --build build -j 3 --target UnfassbarM_VST3 UnfassbarM_Standalone
python3 ../audit_vector.py
python3 ../check_layout.py
bash ../audit_symbols.sh
for f in build/UnfassbarM_artefacts/Release/VST3/UNFASSBAR-M.vst3 build/UnfassbarM_artefacts/Release/Standalone/UNFASSBAR-M.app; do
    codesign --force --sign - "$f"
    codesign --verify --strict --verbose=2 "$f"
done
```

Both CMake projects can reuse JUCE 8.0.9 via `-DUM_JUCE_DIR=/path/to/JUCE`. The optional inventory probe changes only the renderer. It records component paths, types, labels, indices, bounds and visibility, plus the zoom rectangles and page parameter mappings. The capture script compares inventories byte for byte on program 1 for Panel, Faders, Wave, Envelope and Analog Filter zoom.

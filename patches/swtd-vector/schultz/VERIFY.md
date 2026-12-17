# SCHULTZ native vector verification

Run the commands in the folder containing the two patches, capture.sh, audit_vector.py, check_layout.py and audit_symbols.sh. This local Apple Silicon build uses the same plugin ID as the stock release. Keep it isolated from a stock installation.

```sh
git clone https://github.com/swtdr34mz-afk/SCHULTZ SCHULTZ-pilot
cd SCHULTZ-pilot
git checkout --detach ac67b9b8795899ca08c494a88fcea9824cd8e6c0
git apply ../schultz-layout-probe.patch
cmake -S tools/render -B build-render -G Ninja -DCMAKE_BUILD_TYPE=Release -DCMAKE_OSX_ARCHITECTURES=arm64
cmake --build build-render --target sz_render -j 3
bash ../capture.sh build-render/sz_render_artefacts/Release/sz_render original
git apply ../schultz-vector.patch
cmake --build build-render --target sz_render sz_ui_test -j 3
bash ../capture.sh build-render/sz_render_artefacts/Release/sz_render vector
test_home="$(mktemp -d)"
mkdir -p "$test_home/Documents" "$test_home/Library"
HOME="$test_home" CFFIXED_USER_HOME="$test_home" SWTD_NO_FIT=1 build-render/sz_ui_test_artefacts/Release/sz_ui_test
(cd tests && mkdir -p out && cc -O2 -o demo demo.c ../dsp/*.c -lm && ./demo)
cmake -S . -B build -G Ninja '-DSZ_FORMATS=VST3;Standalone' -DCMAKE_BUILD_TYPE=Release -DCMAKE_OSX_ARCHITECTURES=arm64
cmake --build build -j 3 --target Schultz_VST3 Schultz_Standalone
python3 ../audit_vector.py
python3 ../check_layout.py
bash ../audit_symbols.sh
for f in build/Schultz_artefacts/Release/VST3/SCHULTZ.vst3 build/Schultz_artefacts/Release/Standalone/SCHULTZ.app; do
    codesign --force --sign - "$f"
    codesign --verify --strict --verbose=2 "$f"
done
```

Both CMake projects can reuse JUCE 8.0.9 via `-DSZ_JUCE_DIR=/path/to/JUCE`. The optional inventory probe changes only the renderer. It records component paths, types, labels, indices, bounds and visibility, plus the parameter mapping for all 36 matrix cells in normal and shifted modes. The capture script compares inventories byte for byte on program 0 for the first-run welcome card, Full, Rack, Faders, Panel and Shift.

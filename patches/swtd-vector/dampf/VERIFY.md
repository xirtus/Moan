# DFEM / DAMPF vector editor verification

Run these commands on Apple Silicon from the directory containing the two patches and audit script. These are local ad hoc builds, with the original plugin ID. Keep them separate from an installed upstream copy.

```sh
git clone https://github.com/swtdr34mz-afk/DAMPF DAMPF-pilot
cd DAMPF-pilot
git checkout --detach 1ce934996e87f535664ffc2652538c48fa0f25bc
git apply ../dampf-layout-probe.patch
cmake -S tools/render -B build-render -G Ninja -DCMAKE_BUILD_TYPE=Release -DCMAKE_OSX_ARCHITECTURES=arm64
cmake --build build-render -j 4 --target dp_render dp_ui_test
capture_panels() {
    for n in 0 3 8; do
        suffix="-$n"
        if [ "$n" = 0 ]; then suffix=""; fi
        DP_LAYOUT=1 build-render/dp_render_artefacts/Release/dp_render "$1$suffix.png" "$n" 1 > "$1$suffix.log"
        sed '$d' "$1$suffix.log" > "$1$suffix.tsv"
    done
}
capture_panels original
SWTD_NO_FIT=1 build-render/dp_ui_test_artefacts/Release/dp_ui_test
git apply ../dampf-vector.patch
cmake --build build-render -j 4 --target dp_render dp_ui_test
capture_panels vector
for s in '' -3 -8; do cmp "original$s.tsv" "vector$s.tsv"; done
SWTD_NO_FIT=1 build-render/dp_ui_test_artefacts/Release/dp_ui_test
(cd tests && mkdir -p out && cc -O2 -o demo demo.c ../dsp/*.c -lm && ./demo)
cmake -S . -B build -G Ninja '-DDP_FORMATS=VST3;Standalone' -DCMAKE_BUILD_TYPE=Release -DCMAKE_OSX_ARCHITECTURES=arm64
cmake --build build -j 4 --target Dampf_VST3 Dampf_Standalone
python3 ../audit_vector.py
for f in build/Dampf_artefacts/Release/VST3/DAMPF.vst3 build/Dampf_artefacts/Release/Standalone/DAMPF.app; do
    codesign --force --sign - "$f"
    codesign --verify --strict --verbose=2 "$f"
done
```

The two CMake projects accept the same optional `-DDP_JUCE_DIR=/path/to/JUCE` argument to reuse JUCE 8.0.9 locally. The UI probe adds logging only to the standalone renderer.

The DFEM nameplate is made from vector outlines of the bundled DejaVu font. It ends at x=271, with 65 panel units of clearance before PHONE. The small maker signature was removed from the faceplate. The host plugin ID and name, preset names, WAV and MIDI export metadata, manual and upstream license notices remain unchanged.

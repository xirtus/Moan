# PROBLEM 12 native vector verification

Run in the directory containing the two patches and verification scripts. The ad hoc signed Apple Silicon builds use upstream plugin IDs and should be kept separate from any installed upstream copy.

```sh
git clone https://github.com/swtdr34mz-afk/PROBLEM-12 PROBLEM-12-pilot
cd PROBLEM-12-pilot
git checkout --detach ce4bfea64ba3ecc7c159448ebd67226106a6aba9
git apply ../problem-12-layout-probe.patch
cmake -S . -B build -G Ninja -DP12_SNAPSHOT=ON -DCMAKE_BUILD_TYPE=Release -DCMAKE_OSX_ARCHITECTURES=arm64
cmake --build build -j 3 --target Problem12Shot
bash ../capture.sh build/Problem12Shot_artefacts/Release/Problem12Shot original
git apply ../problem-12-vector.patch
cmake --build build -j 3 --target Problem12Shot Problem12_Standalone Problem12_VST3
bash ../capture.sh build/Problem12Shot_artefacts/Release/Problem12Shot vector
cmake -S tests -B build-tests -G Ninja -DCMAKE_BUILD_TYPE=Release
cmake --build build-tests -j 2
build-tests/engine_tests
python3 ../audit_vector.py
python3 ../check_layout.py
bash ../audit_symbols.sh
for f in "build/Problem12_artefacts/Release/Standalone/PROBLEM 12.app" "build/Problem12_artefacts/Release/VST3/PROBLEM 12.vst3"; do
    codesign --force --sign - "$f"
    codesign --verify --strict --verbose=2 "$f"
done
```

The CMake project can reuse JUCE 8.0.9 with `-DP12_JUCE_DIR=/path/to/JUCE`. This local build reused module objects for identical compiler options and matching hashes of preprocessed JUCE source. The clean build above needs no object cache.

The optional probe is confined to the upstream snapshot utility. It captures component paths, types, names, local bounds, visibility, zoom areas and the current tab fields, including their parameter IDs and ranges. The comparison also checks reported peak and state size after the upstream native MIDI and state round trip. The isolated temporary test profile has already seen the first-run card, so the entire panel is visible. The standard capture uses program 0, Layer A, Studio, HQ. Additional captures cover B, OSC, LPF, MATRIX, Daylight, Evening, Stage and Night. Night uses SQ, all others HQ. The processor, factory bank and automation model are upstream.

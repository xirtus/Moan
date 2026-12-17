#!/bin/bash
# Run from any directory on an Apple Silicon Mac with Xcode, CMake, and Ninja.
set -eu
patches=$(cd "$(dirname "$0")" && pwd)
scratch=$(mktemp -d /tmp/matratze-release.XXXXXX)
cd "$scratch"
git clone --depth 1 --branch 8.0.9 https://github.com/juce-framework/JUCE.git JUCE
git clone https://github.com/swtdr34mz-afk/Matratze.git
cd Matratze
git checkout --detach 2c710e58beedd4ce6cf460622a488fc45e31f1a0
git apply "$patches/local-build.patch"
cmake -G Ninja -B build -DMZ_JUCE_DIR="$scratch/JUCE" -DCMAKE_OSX_ARCHITECTURES=arm64 -DCMAKE_BUILD_TYPE=Release
cmake --build build --target mz_render mz_ui_test -j4
mkdir -p build/home/Library
mkdir -p build/home/Library/{,swtdr34mz/}MATRATZE
for f in build/home/Library/{,swtdr34mz/}MATRATZE/welcome.txt; do echo seen > "$f"; done
export CFFIXED_USER_HOME=$PWD/build/home HOME=$PWD/build/home
SWTD_NO_FIT=1 TIPALL=1 build/mz_render_artefacts/Release/mz_render build/before >build/before.log
SWTD_NO_FIT=1 build/mz_ui_test_artefacts/Release/mz_ui_test >build/base-ui.log || cat build/base-ui.log
git apply "$patches/MATRATZE.patch"
cmake --build build --target mz_render Matratze_Standalone mz_ui_test Matratze_VST3 -j4
bash "$patches/verify.sh"
cc -O2 -o build/demo tests/demo.c dsp/matratze.c dsp/params.c dsp/patch.c dsp/presets.c -lm
(cd build && ./demo)
echo "$PWD/build/Matratze_artefacts/Release/Standalone/MATRATZE.app"

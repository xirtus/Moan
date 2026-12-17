#!/bin/bash
set -eu
here=$(cd "$(dirname "$0")" && pwd)
work=$(mktemp -d /tmp/herrin-release.XXXXXX)
cd "$work"
git clone --depth 1 --branch 8.0.9 https://github.com/juce-framework/JUCE.git JUCE
git clone https://github.com/swtdr34mz-afk/ULIS-DMNA.git
cd ULIS-DMNA
git checkout --detach 041272d2b4bcbc2acae667ff31889735b76449d2
git apply "$here/local-build.patch"
cmake -G Ninja -B build -DUD_JUCE_DIR="$work/JUCE" -DCMAKE_BUILD_TYPE=Release -DCMAKE_OSX_ARCHITECTURES=arm64
cmake --build build --target UD_render UD_ui_test -j4
bash "$here/shots.sh" before
git apply "$here/HERRIN.patch"
cmake --build build --target UD_render UD_ui_test UlisDmna_Standalone UlisDmna_VST3 -j4
bash "$here/verify.sh"
echo "$PWD/build/UlisDmna_artefacts/Release"

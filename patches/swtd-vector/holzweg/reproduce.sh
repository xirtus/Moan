#!/bin/bash
set -eu
here=$(cd "$(dirname "$0")" && pwd)
work=$(mktemp -d /tmp/holzweg-release.XXXXXX)
cd "$work"
git clone --depth 1 --branch 8.0.9 https://github.com/juce-framework/JUCE.git JUCE
git clone https://github.com/swtdr34mz-afk/HOLZWEG.git
cd HOLZWEG
git checkout --detach 790c0fbbb55471c119b466f2996eda39cfc0f86c
git apply "$here/local-build.patch"
cmake -G Ninja -B build -DHOLZWEG_JUCE_DIR="$work/JUCE" -DCMAKE_BUILD_TYPE=Release -DCMAKE_OSX_ARCHITECTURES=arm64
cmake --build build --target HolzwegShot -j4
bash "$here/shots.sh" before
git apply "$here/HOLZWEG.patch"
cmake --build build --target HolzwegShot Holzweg_Standalone Holzweg_VST3 -j4
bash "$here/verify.sh"
echo "$PWD/build/Holzweg_artefacts/Release"

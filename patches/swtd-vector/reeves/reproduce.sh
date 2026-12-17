#!/bin/bash
set -eu
here=$(cd "$(dirname "$0")" && pwd)
work=$(mktemp -d /tmp/reeves-release.XXXXXX)
cd "$work"
git clone --depth 1 --branch 8.0.9 https://github.com/juce-framework/JUCE.git JUCE
git clone https://github.com/swtdr34mz-afk/REEVES.git
cd REEVES
git checkout --detach 9352fcb53a3d5705e528a16c8f3f90404fe98fa5
git apply "$here/local-build.patch"
cmake -G Ninja -B build -DREEVES_JUCE_DIR="$work/JUCE" -DCMAKE_BUILD_TYPE=Release -DCMAKE_OSX_ARCHITECTURES=arm64
cmake --build build --target ReevesShot -j4
bash "$here/shots.sh" before
git apply "$here/REEVES.patch"
cmake --build build --target ReevesShot Reeves_Standalone Reeves_VST3 -j4
bash "$here/verify.sh"
echo "$PWD/build/Reeves_artefacts/Release"

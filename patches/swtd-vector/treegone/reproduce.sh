#!/bin/bash
set -eu
here=$(cd "$(dirname "$0")" && pwd)
work=$(mktemp -d /tmp/treegone-release.XXXXXX)
cd "$work"
git clone --depth 1 --branch 8.0.9 https://github.com/juce-framework/JUCE.git JUCE
git clone https://github.com/swtdr34mz-afk/TREEGONE.git
cd TREEGONE
git checkout --detach 2948cab4f428db915c800c6f3d2f0eeb171999da
git apply "$here/local-build.patch"
cmake -G Ninja -B build -DTREEGONE_JUCE_DIR="$work/JUCE" -DCMAKE_BUILD_TYPE=Release -DCMAKE_OSX_ARCHITECTURES=arm64
cmake --build build --target TreegoneShot -j4
bash "$here/shots.sh" before
git apply "$here/TREEGONE.patch"
cmake --build build --target TreegoneShot Treegone_Standalone Treegone_VST3 -j4
bash "$here/verify.sh"
echo "$PWD/build/Treegone_artefacts/Release"

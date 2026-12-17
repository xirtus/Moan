#!/bin/bash
set -eu
here=$(cd "$(dirname "$0")" && pwd)
work=$(mktemp -d /tmp/pipapo-release.XXXXXX)
cd "$work"
git clone --depth 1 --branch 8.0.9 https://github.com/juce-framework/JUCE.git JUCE
git clone https://github.com/swtdr34mz-afk/PIPAPO.git
cd PIPAPO
git checkout --detach ae6ba76623d2170880f92d5e2fa3eaaa537cb6b6
git apply "$here/local-build.patch"
cmake -G Ninja -B build -DPEEK_JUCE_DIR="$work/JUCE" -DCMAKE_BUILD_TYPE=Release -DCMAKE_OSX_ARCHITECTURES=arm64
cmake --build build --target PeekShot -j4
bash "$here/shots.sh" before
git apply "$here/PIPAPO.patch"
cmake --build build --target PeekShot Peek_Standalone Peek_VST3 -j4
bash "$here/verify.sh"
echo "$PWD/build/Peek_artefacts/Release"

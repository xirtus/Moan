#!/bin/bash
set -eu
here=$(cd "$(dirname "$0")" && pwd)
work=$(mktemp -d /tmp/holymoly-release.XXXXXX)
cd "$work"
git clone --depth 1 --branch 8.0.9 https://github.com/juce-framework/JUCE.git JUCE
git clone https://github.com/swtdr34mz-afk/HOLYMOLY.git
cd HOLYMOLY
git checkout --detach ff04824f420bfa2b59a766a635b4ce6f9c259f01
git apply "$here/local-build.patch"
cmake -G Ninja -B build -DHOLYMOLY_JUCE_DIR="$work/JUCE" -DCMAKE_BUILD_TYPE=Release -DCMAKE_OSX_ARCHITECTURES=arm64
cmake --build build --target HolyMolyShot -j4
bash "$here/shots.sh" before
git apply "$here/HOLYMOLY.patch"
cmake --build build --target HolyMolyShot HolyMoly_Standalone HolyMoly_VST3 -j4
bash "$here/verify.sh"
echo "$PWD/build/HolyMoly_artefacts/Release"

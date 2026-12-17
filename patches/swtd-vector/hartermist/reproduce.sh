#!/bin/bash
set -eu
here=$(cd "$(dirname "$0")" && pwd)
work=$(mktemp -d /tmp/hartermist-release.XXXXXX)
cd "$work"
git clone --depth 1 --branch 8.0.9 https://github.com/juce-framework/JUCE.git JUCE
git clone https://github.com/swtdr34mz-afk/HARTERMIST.git
cd HARTERMIST
git checkout --detach 4ab16e07f07abbd2d6ef6452ffbfb7e9fbcbc1fd
git apply "$here/local-build.patch"
cmake -G Ninja -B build -DHARTERMIST_JUCE_DIR="$work/JUCE" -DCMAKE_BUILD_TYPE=Release -DCMAKE_OSX_ARCHITECTURES=arm64
cmake --build build --target HartermistShot -j4
bash "$here/shots.sh" before
git apply "$here/HARTERMIST.patch"
cmake --build build --target HartermistShot Hartermist_Standalone Hartermist_VST3 -j4
bash "$here/verify.sh"
echo "$PWD/build/Hartermist_artefacts/Release"

#!/bin/bash
set -eu
here=$(cd "$(dirname "$0")" && pwd)
work=$(mktemp -d /tmp/f1ve-release.XXXXXX)
cd "$work"
git clone --depth 1 --branch 8.0.9 https://github.com/juce-framework/JUCE.git JUCE
git clone https://github.com/swtdr34mz-afk/F1VE.git
cd F1VE
git checkout --detach ee6f6c07e85c17534bb14159c69ffce447776ba0
git apply "$here/local-build.patch"
cmake -G Ninja -B build -DFAKE5_JUCE_DIR="$work/JUCE" -DCMAKE_BUILD_TYPE=Release -DCMAKE_OSX_ARCHITECTURES=arm64
cmake --build build --target Fake5Shot -j4
bash "$here/shots.sh" before
git apply "$here/F1VE.patch"
cmake --build build --target Fake5Shot Fake5_Standalone Fake5_VST3 Fake5ProcTests Fake5HwTests -j4
bash "$here/verify.sh"
echo "$PWD/build/Fake5_artefacts/Release"

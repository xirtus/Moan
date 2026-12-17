set -eu
here=$(cd "$(dirname "$0")" && pwd)
bash "$here/shots.sh" after
for mode in 0 1; do
    cmp build/before/view-$mode.bounds build/after/view-$mode.bounds
    grep -c '^#' build/after/view-$mode.bounds
    grep -c '^@' build/after/view-$mode.bounds
done
codesign --force --sign - build/Fake5_artefacts/Release/Standalone/F1VE.app
codesign --force --sign - build/Fake5_artefacts/Release/VST3/F1VE.vst3
codesign --verify --deep --strict build/Fake5_artefacts/Release/{Standalone/F1VE.app,VST3/F1VE.vst3}
python3 "$here/audit.py"
mkdir -p build/test-temp
export TMPDIR="$PWD/build/test-temp/"
export CFFIXED_USER_HOME=$PWD/build/home HOME=$PWD/build/home
build/Fake5HwTests_artefacts/Release/Fake5HwTests "$PWD/swtd-hw/synths/sequential-take-5.json" >build/hw.log
build/Fake5ProcTests_artefacts/Release/Fake5ProcTests >build/processor.log
tail -2 build/{hw,processor}.log

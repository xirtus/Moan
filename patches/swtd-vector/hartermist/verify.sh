set -eu
here=$(cd "$(dirname "$0")" && pwd)
bash "$here/shots.sh" after
for mode in 0 1; do
    cmp build/before/view-$mode.bounds build/after/view-$mode.bounds
    grep -c '^#' build/after/view-$mode.bounds
    grep -c '^@' build/after/view-$mode.bounds
done
codesign --force --sign - build/Hartermist_artefacts/Release/Standalone/HARTERMIST.app
codesign --force --sign - build/Hartermist_artefacts/Release/VST3/HARTERMIST.vst3
codesign --verify --deep --strict build/Hartermist_artefacts/Release/{Standalone/HARTERMIST.app,VST3/HARTERMIST.vst3}
python3 "$here/audit.py"

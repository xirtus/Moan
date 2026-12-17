set -eu
here=$(cd "$(dirname "$0")" && pwd)
bash "$here/shots.sh" after
for mode in 0 1; do
    cmp build/before/view-$mode.bounds build/after/view-$mode.bounds
    grep -c '^#' build/after/view-$mode.bounds
    grep -c '^@' build/after/view-$mode.bounds
done
codesign --force --sign - build/Treegone_artefacts/Release/Standalone/TREEGONE.app
codesign --force --sign - build/Treegone_artefacts/Release/VST3/TREEGONE.vst3
codesign --verify --deep --strict build/Treegone_artefacts/Release/{Standalone/TREEGONE.app,VST3/TREEGONE.vst3}
python3 "$here/audit.py"

set -eu
here=$(cd "$(dirname "$0")" && pwd)
bash "$here/shots.sh" after
for mode in 0 1; do
    cmp build/before/view-$mode.bounds build/after/view-$mode.bounds
    grep -c '^#' build/after/view-$mode.bounds
    grep -c '^@' build/after/view-$mode.bounds
done
codesign --force --sign - build/UlisDmna_artefacts/Release/Standalone/HERRIN.app
codesign --force --sign - build/UlisDmna_artefacts/Release/VST3/HERRIN.vst3
codesign --verify --deep --strict build/UlisDmna_artefacts/Release/{Standalone/HERRIN.app,VST3/HERRIN.vst3}
python3 "$here/audit.py"
cmp build/before/ui.log build/after/ui.log

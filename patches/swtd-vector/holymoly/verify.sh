set -eu
here=$(cd "$(dirname "$0")" && pwd)
bash "$here/shots.sh" after
for mode in 0 1; do
    cmp build/before/view-$mode.bounds build/after/view-$mode.bounds
    grep -c '^#' build/after/view-$mode.bounds
    grep -c '^@' build/after/view-$mode.bounds
done
codesign --force --sign - build/HolyMoly_artefacts/Release/Standalone/HOLYMOLY.app
codesign --force --sign - build/HolyMoly_artefacts/Release/VST3/HOLYMOLY.vst3
codesign --verify --deep --strict build/HolyMoly_artefacts/Release/{Standalone/HOLYMOLY.app,VST3/HOLYMOLY.vst3}
python3 "$here/audit.py"

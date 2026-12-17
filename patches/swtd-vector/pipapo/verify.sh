set -eu
here=$(cd "$(dirname "$0")" && pwd)
bash "$here/shots.sh" after
for mode in 0 1; do
    cmp build/before/view-$mode.bounds build/after/view-$mode.bounds
    grep -c '^#' build/after/view-$mode.bounds
    grep -c '^@' build/after/view-$mode.bounds
done
codesign --force --sign - build/Peek_artefacts/Release/Standalone/PIPAPO.app
codesign --force --sign - build/Peek_artefacts/Release/VST3/PIPAPO.vst3
codesign --verify --deep --strict build/Peek_artefacts/Release/{Standalone/PIPAPO.app,VST3/PIPAPO.vst3}
python3 "$here/audit.py"
for view in 0 1; do
    for variant in before after; do
        python3 tools/layout_check.py src/PluginEditor.cpp <build/$variant/view-$view.bounds >build/$variant/view-$view.layout
    done
    cmp build/before/view-$view.layout build/after/view-$view.layout
    cat build/after/view-$view.layout
done

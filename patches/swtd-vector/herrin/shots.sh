set -eu
variant=$1
mkdir -p build/home-$variant/Library/{,swtdr34mz/}HERRIN build/$variant
for f in build/home-$variant/Library/{,swtdr34mz/}HERRIN/welcome.txt; do echo seen >"$f"; done
export CFFIXED_USER_HOME=$PWD/build/home-$variant HOME=$PWD/build/home-$variant SWTD_NO_FIT=1 UD_WAIT_MS=2500
for mode in 0 1; do
    flags=(normal 0)
    if [ "$mode" = 1 ]; then flags=(shift 1); fi
    build/UD_render_artefacts/Release/UD_render build/$variant/view-$mode.png 0 1 "${flags[@]}" >build/$variant/view-$mode.log
    grep -E '^[#@]|^processed' build/$variant/view-$mode.log >build/$variant/view-$mode.bounds
    grep -vE '^[#@]' build/$variant/view-$mode.log
done
build/UD_ui_test_artefacts/Release/UD_ui_test >build/$variant/ui.log || cat build/$variant/ui.log

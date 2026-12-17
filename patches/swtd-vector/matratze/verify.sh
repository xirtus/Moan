set -eu
export CFFIXED_USER_HOME=$PWD/build/home HOME=$PWD/build/home
export TIPALL=1 SWTD_NO_FIT=1
build/mz_render_artefacts/Release/mz_render build/after >build/after.log
cmp build/{before,after}/sections.json
cmp build/{before,after}.log
grep -c '^#' build/after.log
codesign --force --sign - build/Matratze_artefacts/Release/Standalone/MATRATZE.app
codesign --verify --deep --strict build/Matratze_artefacts/Release/Standalone/MATRATZE.app
codesign --force --sign - build/Matratze_artefacts/Release/VST3/MATRATZE.vst3
codesign --verify --deep --strict build/Matratze_artefacts/Release/VST3/MATRATZE.vst3
build/mz_ui_test_artefacts/Release/mz_ui_test >build/vector-ui.log || cat build/vector-ui.log
cmp build/base-ui.log build/vector-ui.log
echo "UI test results match the upstream baseline."

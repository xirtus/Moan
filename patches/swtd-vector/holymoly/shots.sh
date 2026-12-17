set -eu
variant=$1
mkdir -p build/home build/$variant
export CFFIXED_USER_HOME=$PWD/build/home HOME=$PWD/build/home SWTD_NO_FIT=1
for mode in 0 1; do
    HOLYMOLY_VIEW=$mode build/HolyMolyShot_artefacts/Release/HolyMolyShot build/$variant/view-$mode.png 1 0 >build/$variant/view-$mode.log
    grep -E '^[#@]|^processed' build/$variant/view-$mode.log >build/$variant/view-$mode.bounds
    grep -vE '^[#@]' build/$variant/view-$mode.log
done

set -eu
variant=$1
mkdir -p build/home/Library build/$variant
export CFFIXED_USER_HOME=$PWD/build/home HOME=$PWD/build/home SWTD_NO_FIT=1
for mode in 0 1; do
    HOLZWEG_VIEW=$mode build/HolzwegShot_artefacts/Release/HolzwegShot build/$variant/view-$mode.png 1 0 >build/$variant/view-$mode.log
    grep -E '^[#@]' build/$variant/view-$mode.log >build/$variant/view-$mode.bounds
    grep -vE '^[#@]' build/$variant/view-$mode.log
done

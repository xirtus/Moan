set -eu
variant=$1
mkdir -p build/home/Library/{,swtdr34mz/}REEVES build/$variant
for file in build/home/Library/{,swtdr34mz/}REEVES/welcome.txt; do echo seen >"$file"; done
export CFFIXED_USER_HOME=$PWD/build/home HOME=$PWD/build/home SWTD_NO_FIT=1
for mode in 0 1; do
    build/ReevesShot_artefacts/Release/ReevesShot build/$variant/view-$mode.png 1 0 $mode >build/$variant/view-$mode.log
    grep -E '^[#@]|^processed' build/$variant/view-$mode.log >build/$variant/view-$mode.bounds
    grep -vE '^[#@]' build/$variant/view-$mode.log
done

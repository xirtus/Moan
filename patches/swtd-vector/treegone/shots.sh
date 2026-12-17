set -eu
variant=$1
mkdir -p build/home/Library/{,swtdr34mz/}TREEGONE build/$variant
for f in build/home/Library/{,swtdr34mz/}TREEGONE/welcome.txt; do echo seen >"$f"; done
export CFFIXED_USER_HOME=$PWD/build/home HOME=$PWD/build/home SWTD_NO_FIT=1
for mode in 0 1; do
    TREEGONE_RIGHTCLICK_TEST=1 build/TreegoneShot_artefacts/Release/TreegoneShot build/$variant/view-$mode.png 1 "$mode" >build/$variant/view-$mode.log
    grep -E '^[#@]|^processed' build/$variant/view-$mode.log >build/$variant/view-$mode.bounds
    grep -vE '^[#@]' build/$variant/view-$mode.log
done

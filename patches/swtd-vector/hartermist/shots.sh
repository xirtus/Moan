set -eu
variant=$1
mkdir -p build/home/Library/{,swtdr34mz/}HARTERMIST build/$variant
for f in build/home/Library/{,swtdr34mz/}HARTERMIST/welcome.txt; do echo seen >"$f"; done
export CFFIXED_USER_HOME=$PWD/build/home HOME=$PWD/build/home SWTD_NO_FIT=1
for mode in 0 1; do
    HM_SKINSWITCH=1 build/HartermistShot_artefacts/Release/HartermistShot build/$variant/view-$mode.png 1 "$mode" >build/$variant/view-$mode.log
    grep -E '^[#@]|^processed|^midi learn|^right-click test|^left drag' build/$variant/view-$mode.log >build/$variant/view-$mode.bounds
    grep -vE '^[#@]' build/$variant/view-$mode.log
done

set -eu
variant=$1
mkdir -p build/home/Library/{,swtdr34mz/}PEEK build/$variant
for file in build/home/Library/{,swtdr34mz/}PEEK/welcome.txt; do echo seen >"$file"; done
export CFFIXED_USER_HOME=$PWD/build/home HOME=$PWD/build/home SWTD_NO_FIT=1 PEEK_DUMP=1 PEEK_RCLICK=1
for mode in 0 1; do
    build/PeekShot_artefacts/Release/PeekShot build/$variant/view-$mode.png 1 "$mode" >build/$variant/view-$mode.log
    grep -E '^[#@]|^processed|^S |^C ' build/$variant/view-$mode.log >build/$variant/view-$mode.bounds
    grep -vE '^[#@]' build/$variant/view-$mode.log
done

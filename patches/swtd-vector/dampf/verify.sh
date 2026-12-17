set -e
cmake --build build-render -j 3 --target dp_render dp_ui_test > recheck.log 2>&1
for num in 0 3 8; do
    suffix="-$num"
    if [ "$num" = 0 ]; then suffix=""; fi
    DP_LAYOUT=1 build-render/dp_render_artefacts/Release/dp_render "vector$suffix.png" "$num" 1 > "vector$suffix.log"
    sed '$d' "vector$suffix.log" > "vector$suffix.tsv"
    cmp "original$suffix.tsv" "vector$suffix.tsv"
done
build-render/dp_ui_test_artefacts/Release/dp_ui_test > tests.log 2>&1
tail -3 tests.log

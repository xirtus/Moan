#!/bin/sh
set -eu
cd "$(dirname "$0")"
unset SHIFT HK_STUDIO
for side in before after; do
    if [ "$side" = before ]; then probe="$1"; else probe="$2"; fi
    "$probe" >"$side-panel.tsv" 2>"$side-strip.tsv"
    SHIFT=1 "$probe" >"$side-shift.tsv" 2>"$side-shift-strip.tsv"
    HK_STUDIO=1 "$probe" >"$side-studio.tsv" 2>"$side-studio-strip.tsv"
    cmp "$side-strip.tsv" "$side-shift-strip.tsv"
    cmp "$side-strip.tsv" "$side-studio-strip.tsv"
    rm "$side-shift-strip.tsv" "$side-studio-strip.tsv"
done
for view in panel shift studio strip; do
    cmp "before-$view.tsv" "after-$view.tsv"
    wc -l "before-$view.tsv"
done

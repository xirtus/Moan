#!/bin/sh
set -eu
cd "$(dirname "$0")"
unset DF_DARK DF_STUDIO DF_PICK DF_VIBE
for side in before after; do
    if [ "$side" = before ]; then probe="$1"; else probe="$2"; fi
    for page in panel dark vibe studio; do
        unset DF_STUDIO DF_VIBE
        export DF_DARK=0
        case "$page" in
            dark) export DF_DARK=1 ;;
            vibe) export DF_VIBE=1 ;;
            studio) export DF_STUDIO=1 ;;
        esac
        export DF_CAPTURE="$PWD/$side-$page.png"
        "$probe" > "$side-$page.tsv" 2>"$side-$page-strip.tsv"
        if [ "$page" = panel ]; then
            mv "$side-$page-strip.tsv" "$side-strip.tsv"
            mv "$side-$page.png" "../$side.png"
        else
            cmp "$side-strip.tsv" "$side-$page-strip.tsv"
            rm "$side-$page-strip.tsv"
        fi
    done
done
for page in panel dark vibe studio strip; do
    cmp "before-$page.tsv" "after-$page.tsv"
    wc -l "before-$page.tsv"
done

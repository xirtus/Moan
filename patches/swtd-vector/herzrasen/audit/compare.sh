#!/bin/sh
set -eu
cd "$(dirname "$0")"
for side in before after; do
    if [ "$side" = before ]; then probe="$1"; else probe="$2"; fi
    for page in panel edit studio; do
        unset HZ_STUDIO HZ_EDIT
        case "$page" in
            edit) export HZ_EDIT=1 ;;
            studio) export HZ_STUDIO=1 ;;
        esac
        export HZ_CAPTURE="$PWD/$side-$page.png"
        "$probe" > "$side-$page.tsv" 2>"$side-$page-model.tsv"
        if [ "$page" = panel ]; then
            mv "$side-$page-model.tsv" "$side-model.tsv"
            mv "$side-$page.png" "../$side.png"
        else
            cmp "$side-model.tsv" "$side-$page-model.tsv"
            rm "$side-$page-model.tsv"
        fi
    done
done
for page in panel edit studio model; do
    cmp "before-$page.tsv" "after-$page.tsv"
    wc -l "before-$page.tsv"
done

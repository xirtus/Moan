#!/bin/sh
set -eu
out="$(cd "$(dirname "$0")"/.. && pwd)"
side="$1"
probe="$2"
tmp="$(mktemp -d)"
cd "$tmp"
"$probe" modes >"$out/audit/$side-modes.tsv" 2>"$out/audit/$side-slots.tsv"
"$probe" palette >"$out/audit/$side-palette.tsv"
FK_CAPTURE="$out/$side.png" "$probe" >"$out/audit/$side-panel.tsv" 2>"$out/audit/$side-model.tsv"
for mode in 0 3; do
    FK_CAPTURE="$out/audit/$side-bank$mode.png" "$probe" "$mode" >"$out/audit/$side-bank$mode.tsv" 2>"$out/audit/$side-bank$mode-model.tsv"
done

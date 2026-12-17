#!/bin/sh
set -eu
out="$(cd "$(dirname "$0")"/.. && pwd)"
side="$1"
probe="$2"
unset TR_STUDIO TR_SOUND TR_HOLD TR_TRACK TR_PICK
tmp="$(mktemp -d)"
trap 'rm -f "$tmp"/model.tsv; rmdir "$tmp"' EXIT
TR_CAPTURE="$out/$side.png" "$probe" >"$out/audit/$side-panel.tsv" 2>"$tmp/model.tsv"
TR_SOUND=1 TR_CAPTURE="$out/audit/$side-sound.png" "$probe" >"$out/audit/$side-sound.tsv" 2>"$tmp/model.tsv"
TR_STUDIO=1 TR_CAPTURE="$out/audit/$side-studio.png" "$probe" >"$out/audit/$side-studio.tsv" 2>"$out/audit/$side-model.tsv"
TR_STUDIO=1 TR_HOLD=1 TR_CAPTURE="$out/audit/$side-held.png" "$probe" >"$out/audit/$side-held.tsv" 2>"$tmp/model.tsv"
cmp "$out/audit/$side-model.tsv" "$tmp/model.tsv"
for i in 0 1 2 3 4 5 6 7 8 9; do
    TR_TRACK="$i" "$probe" 2>"$tmp/model.tsv" | awk -v track="$i" -F '\t' 'NR>1&&$2~/Panel::Knob$/&&$12==1{print track "\t" $0}'
done > "$out/audit/$side-tracks.tsv"

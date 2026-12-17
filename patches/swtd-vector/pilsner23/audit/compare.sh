#!/bin/sh
set -eu
out="$(cd "$(dirname "$0")"/.. && pwd)"
PL_CAPTURE="$out/before.png" "$1" > "$out/audit/before-panel.tsv" 2> "$out/audit/before-posts.tsv"
PL_CAPTURE="$out/after.png" "$2" > "$out/audit/after-panel.tsv" 2> "$out/audit/after-posts.tsv"
python3 "$out/audit/model.py"

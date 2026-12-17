#!/bin/sh
set -eu
out="$(cd "$(dirname "$0")"/.. && pwd)"
HD_CAPTURE="$out/before.png" "$1" > "$out/audit/before-panel.tsv"
HD_CAPTURE="$out/after.png" "$2" > "$out/audit/after-panel.tsv"
python3 "$out/audit/model.py"

#!/bin/sh
set -eu
out="$(cd "$(dirname "$0")"/.. && pwd)"
side="$1"
probe="$2"
unset FB_MODE FB_SHIFT FB_CAPTURE
FB_CAPTURE="$out/$side.png" "$probe" >"$out/audit/$side-panel.tsv"
FB_MODE=3 FB_CAPTURE="$out/audit/$side-sound.png" "$probe" > "$out/audit/$side-sound.tsv"
for mode in 1 2 4 5 6 7; do
    FB_MODE="$mode" "$probe" >"$out/audit/$side-mode$mode.tsv"
done
FB_SHIFT=1 "$probe" >"$out/audit/$side-shift.tsv"

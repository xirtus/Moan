#!/bin/sh
# Rebuild Halcyon Studio: engine -> wasm (zero imports) -> self-contained index.html
# (font, wasm and script are inlined so the page also works when opened from disk).
set -e
HERE="$(cd "$(dirname "$0")" && pwd)"
cd "$HERE/../../.."
TARGET_DIR="${CARGO_TARGET_DIR:-target}"
cargo build -p symp-halcyon-web --release --target wasm32-unknown-unknown
WASM="$TARGET_DIR/wasm32-unknown-unknown/release/symp_halcyon_web.wasm"
B64=$(mktemp); base64 < "$HERE/gen/Geist-latin.woff2" | tr -d '\n' > "$B64"
python3 "$HERE/gen/halcyon_studio.py" "$B64" "$HERE/index.html" "$WASM" "$HERE/gen/studio.js"
rm -f "$B64"
ls -la "$HERE/index.html"

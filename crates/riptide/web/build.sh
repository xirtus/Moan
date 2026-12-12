#!/bin/sh
# Build riptide_rt.wasm for the studio page (no imports; served next to studio/index.html).
set -e
cd "$(dirname "$0")/../../.."
TARGET_DIR="${CARGO_TARGET_DIR:-target}"
cargo build -p symp-riptide-web --release --target wasm32-unknown-unknown
cp "$TARGET_DIR/wasm32-unknown-unknown/release/symp_riptide_web.wasm" crates/riptide/studio/riptide_rt.wasm
ls -la crates/riptide/studio/riptide_rt.wasm

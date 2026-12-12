#!/bin/sh
# Builds the Rust engine to WebAssembly for the Freyja studio page.
# Needs: rustup target add wasm32-unknown-unknown
set -e
cd "$(dirname "$0")/../../.."
cargo build -p symp-freyja-web --release --target wasm32-unknown-unknown
cp target/wasm32-unknown-unknown/release/symp_freyja_web.wasm crates/symp-freyja/studio/freyja_rt.wasm
echo "Built crates/symp-freyja/studio/freyja_rt.wasm. Serve this folder, e.g. python3 -m http.server -d crates/symp-freyja/studio"

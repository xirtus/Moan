#!/bin/sh
# Builds the Rust engine to WebAssembly for the HexaFM studio page.
# Needs: rustup target add wasm32-unknown-unknown
set -e
cd "$(dirname "$0")/../../.."
cargo build -p symp-hexafm-web --release --target wasm32-unknown-unknown
cp target/wasm32-unknown-unknown/release/symp_hexafm_web.wasm crates/hexafm/studio/hexafm_rt.wasm
echo "Built crates/hexafm/studio/hexafm_rt.wasm. Serve this folder, e.g. python3 -m http.server -d crates/hexafm/studio"

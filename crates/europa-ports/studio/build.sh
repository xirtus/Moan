#!/bin/bash
# Build the Loop Rack web studio into ./dist: engine wasm, module library, preset patches.
# Usage: CARDINAL=/path/to/Cardinal bash build.sh
set -e
cd "$(dirname "$0")"
CARDINAL=${CARDINAL:-/tmp/cardsrc/cardinal}
(cd ../web && cargo build --release --target wasm32-unknown-unknown && cargo run --release --example library > ../studio/library.json.tmp)
mkdir -p dist/patches
cp ../web/target/wasm32-unknown-unknown/release/europa_web.wasm dist/
mv library.json.tmp dist/library.json
cp index.html worklet.js dist/
python3 make_presets.py "$CARDINAL" dist
ls -la dist

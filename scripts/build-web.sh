#!/bin/sh
# Baut das wasm und legt alles Servierbare in web/ ab.
set -eu
cd "$(dirname "$0")/.."

cargo build --release --target wasm32-unknown-unknown
cp target/wasm32-unknown-unknown/release/lego_izer.wasm web/
cp examples/beachball.obj examples/beachball.mtl web/
echo "web/ bereit ($(du -h web/lego_izer.wasm | cut -f1) wasm)"

#!/usr/bin/env sh
# Builds the thin player for the browser into players/thin/pkg (the factory copies it from there).
# Needs: rustup target wasm32-unknown-unknown, wasm-bindgen-cli matching Cargo.lock.
# Uses wasm-opt (binaryen) when it is on PATH or in WASM_OPT.
set -eu
cd "$(dirname "$0")/.."
out=players/thin/pkg
cargo build --release -p rr-thin --target wasm32-unknown-unknown
mkdir -p "$out"
wasm-bindgen --target web --no-typescript --out-name rr --out-dir "$out" \
  target/wasm32-unknown-unknown/release/rr_thin.wasm
opt="${WASM_OPT:-$(command -v wasm-opt || true)}"
if [ -n "$opt" ]; then
  "$opt" -O3 --enable-bulk-memory --enable-nontrapping-float-to-int --enable-sign-ext \
    --enable-mutable-globals "$out/rr_bg.wasm" -o "$out/rr_bg.wasm"
fi
cp players/thin/web/index.html "$out/index.html"
echo "player ready in $out"

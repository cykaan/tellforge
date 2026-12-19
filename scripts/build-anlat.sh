#!/usr/bin/env sh
# Copyright 2026 Kaan Aykol and the Tellforge contributors (github.com/cykaan/tellforge)
# SPDX-License-Identifier: Apache-2.0
# Builds the "tell a game" page into out/anlat: the page with its Turkish translator, and the
# three maps games are told on (games/anlat/*), built in advance with the WebGL player.
# Needs what build-player.sh needs, and the factory's tools (kimilti, sculta) on PATH.
set -eu
cd "$(dirname "$0")/.."
sh scripts/build-player.sh webgl
cargo build --release -p rr-factory
cargo build --release -p rr-describe --target wasm32-unknown-unknown
out=out/anlat
rm -rf "$out"
mkdir -p "$out"
wasm-bindgen --target web --no-typescript --out-name describe --out-dir "$out" \
  target/wasm32-unknown-unknown/release/rr_describe.wasm
opt="${WASM_OPT:-$(command -v wasm-opt || true)}"
if [ -n "$opt" ]; then
  "$opt" -Oz --enable-bulk-memory --enable-nontrapping-float-to-int --enable-sign-ext \
    --enable-mutable-globals "$out/describe_bg.wasm" -o "$out/describe_bg.wasm"
fi
cp players/describe/web/index.html "$out/index.html"
cp docs/logo.svg "$out/logo.svg"   # the page's icon
for base in mahalle tepe harabe alan; do
  target/release/rr build "games/anlat/$base/recipe.toml" -o "$out/$base" --player players/webgl/pkg
done
echo "page ready in $out"

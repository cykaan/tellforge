#!/usr/bin/env sh
# Copyright 2026 Kaan Aykol and the Tellforge contributors (github.com/cykaan/tellforge)
# SPDX-License-Identifier: Apache-2.0
# Builds a player for the browser into players/<name>/pkg (the factory copies it from there).
# Usage: scripts/build-player.sh [thin|webgl] [physics]   (default: thin, no physics)
# With "physics" the player is built with Rapier, into players/<name>/pkg-physics.
# Needs: rustup target wasm32-unknown-unknown, wasm-bindgen-cli matching Cargo.lock.
# Uses wasm-opt (binaryen) when it is on PATH or in WASM_OPT.
set -eu
cd "$(dirname "$0")/.."
name="${1:-thin}"
out="players/$name/pkg"
features=""
if [ "${2:-}" = physics ]; then out="$out-physics"; features="--features physics"; fi
# shellcheck disable=SC2086
cargo build --release -p "rr-$name" --target wasm32-unknown-unknown $features
mkdir -p "$out"
wasm-bindgen --target web --no-typescript --out-name rr --out-dir "$out" \
  "target/wasm32-unknown-unknown/release/rr_$name.wasm"
opt="${WASM_OPT:-$(command -v wasm-opt || true)}"
if [ -n "$opt" ]; then
  "$opt" -O3 --enable-bulk-memory --enable-nontrapping-float-to-int --enable-sign-ext \
    --enable-mutable-globals "$out/rr_bg.wasm" -o "$out/rr_bg.wasm"
fi
cp players/thin/web/index.html "$out/index.html"   # one page for every player
echo "player ready in $out"

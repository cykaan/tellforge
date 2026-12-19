#!/usr/bin/env sh
# Builds the Windows package into out/Rustreal-Windows.zip: the "tell a game" page with its four
# maps and the opener (Rustreal.exe, which serves it to this computer and opens the browser), and
# the factory with its three tools (rr, fl0wers, kimilti, sculta .exe) and the example recipes.
# Usage: scripts/package-windows.sh <fl0wers repo> <kimilti repo> <sculta-tr repo>
# Needs: rustup target x86_64-pc-windows-gnu, x86_64-w64-mingw32-gcc, zip, and what
# build-anlat.sh needs (the three tools built for this machine on PATH).
set -eu
cd "$(dirname "$0")/.."
fl0wers="$1"; kimilti="$2"; sculta="$3"
t=x86_64-pc-windows-gnu
export CARGO_TARGET_X86_64_PC_WINDOWS_GNU_LINKER="${CARGO_TARGET_X86_64_PC_WINDOWS_GNU_LINKER:-x86_64-w64-mingw32-gcc}"
cargo build --release --target "$t" -p rr-factory -p rr-open
(cd "$fl0wers" && cargo build --release --target "$t" -p fl0wers-cli)
(cd "$kimilti" && cargo build --release --target "$t" --bin kimilti)
(cd "$sculta" && cargo build --release --target "$t" -p sculta-cli)
sh scripts/build-anlat.sh
sh scripts/build-player.sh thin
sh scripts/build-player.sh thin physics
p=out/Rustreal-Windows
rm -rf "$p" "$p.zip"
mkdir -p "$p/motor/oynatici" "$p/motor/lisanslar" "$p/kaynak"
cp "target/$t/release/Rustreal.exe" "$p/"
cp -r out/anlat "$p/oyunlar"
cp "target/$t/release/rr.exe" "$fl0wers/target/$t/release/fl0wers.exe" \
  "$kimilti/target/$t/release/kimilti.exe" "$sculta/target/$t/release/sculta.exe" "$p/motor/"
cp -r players/thin/pkg "$p/motor/oynatici/wgpu"
cp -r players/thin/pkg-physics "$p/motor/oynatici/wgpu-physics"
cp -r players/webgl/pkg "$p/motor/oynatici/webgl"
cp -r games "$p/kaynak/oyunlar"
cp package/windows/oyun-derle.bat package/windows/tarifi-kontrol-et.bat package/windows/BENIOKU.txt \
  LICENSE-MIT LICENSE-APACHE "$p/"
for r in "$fl0wers" "$kimilti" "$sculta"; do
  for f in "$r"/LICENSE*; do cp "$f" "$p/motor/lisanslar/$(basename "$r")-$(basename "$f")"; done
done
(cd out && zip -q -r -9 Rustreal-Windows.zip Rustreal-Windows)
echo "package ready: out/Rustreal-Windows.zip"

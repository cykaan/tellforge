#!/usr/bin/env python3
"""Makes Rustreal.zip: everything a friend needs to tell and build games on their own computer
(Windows, Mac or Linux), with no AI and nothing to install.

    python3 scripts/make-package.py --tools <dir> [--out out/Rustreal.zip]

<dir> holds the programs for each system, as the cross-builds made them:
    <dir>/windows/{rr,fl0wers,kimilti,sculta}.exe
    <dir>/mac-apple/{rr,fl0wers,kimilti,sculta}   (Apple chips)
    <dir>/mac-intel/...                           (Intel Macs)
    <dir>/linux/...                               (x86-64, static)
and <dir>/sculta-tr-kaynak.zip, Sculta-TR's source (it is GPL-3.0: its source goes with it).

Needs out/anlat (scripts/build-anlat.sh) and the WebGL players (scripts/build-player.sh webgl,
and webgl physics). Example games are built here with target/release/rr.
"""
import argparse
import os
import shutil
import subprocess
import sys
import zipfile
from pathlib import Path

ROOT = Path(__file__).resolve().parent.parent
SYSTEMS = ["windows", "mac-apple", "mac-intel", "linux"]
TOOLS = ["rr", "fl0wers", "kimilti", "sculta"]
# Example games built in advance (folder under games/, title on the start page).
EXAMPLES = [
    ("kacis", "Kaçış: zombilerden kaç"),
    ("anahtar", "Anahtar ve kapı"),
    ("yaris", "Yarış"),
    ("tas-avi", "Taş avı"),
    ("kahraman", "Kahraman"),
    ("gece", "Gece"),
    ("kutu-yagmuru", "Kutu yağmuru (fizik)"),
]

START = """<!doctype html>
<html lang="tr"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1">
<title>Rustreal</title>
<style>
body{font:17px/1.5 system-ui,sans-serif;max-width:720px;margin:40px auto;padding:0 20px;color:#1c2333;background:#f6f4ef}
h1{font-size:32px;margin:0 0 4px}p{margin:8px 0}a.big{display:block;padding:18px 20px;margin:14px 0;border-radius:12px;background:#ff6a1a;color:#fff;font-size:21px;font-weight:600;text-decoration:none}
ul{padding-left:20px}li{margin:6px 0}code{background:#e8e4da;padding:1px 5px;border-radius:4px}.box{background:#fff;border-radius:12px;padding:14px 18px;margin:18px 0}
</style></head><body>
<h1>Rustreal</h1>
<p>Bilgisayarında çalışan oyun motoru. İnternet ve yapay zekâ gerekmez.</p>
<a class="big" href="anlat/index.html">✏️ Oyununu anlat</a>
<p>Oyunu Türkçe birkaç cümleyle anlat (ör. <i>"gece, zombiler kovalasın, 5 taş toplayayım"</i> ya da
<i>"tavşan olarak oynayayım"</i>); oyun hemen açılır. "Haritada kendim yerleştireyim" ile eşyaları
ve kuralları kendin de koyabilirsin.</p>
<div class="box"><b>Örnek oyunlar</b><ul>
%EXAMPLES%
</ul></div>
<div class="box"><b>Kendi oyununu derle</b>
<p>Klasördeki <code>tarifler</code> içinde her oyunun bir tarifi var (<code>recipe.toml</code>). Birini
kopyala, değiştir (harita, kalabalık, karakter, kurallar), sonra <b>"Oyun derle"</b> dosyasını çalıştırıp
tarifi göster. Derlenen oyun <code>site/oyunlarim</code> içine yazılır ve tarayıcıda açılır.
Ayrıntılar: <code>OKU BENİ.txt</code>.</p></div>
</body></html>
"""

README = """RUSTREAL - kendi bilgisayarinda oyun anlat, yap ve derle
==========================================================

Bu klasorde her sey var: Rustreal oyun motoru, harita yapan Fl0wers, modelleri
hareket ettiren kimilti ve modelleri cizen Sculta-TR. Kurulum, internet ya da
yapay zeka gerekmez. Windows, Mac ve Linux'ta calisir.

1) BASLAT
   Windows : "Baslat - Windows.bat" dosyasina cift tikla.
             (Windows "bilgisayarinizi korudu" derse: "Ek bilgi" > "Yine de calistir".
             Once zip'i bir klasore cikar; zip'in icinden calismaz.)
   Mac     : "Baslat - Mac.command" dosyasina SAG tikla > Ac > Ac.
             (Mac ilk seferde "tanimlanamayan gelistirici" der; sag tik > Ac bunu
             bir kez gecer. Sonra cift tik yeter.)
   Linux   : terminalde  sh "Baslat - Linux.sh"

   Tarayicinda Rustreal acilir (adres http://127.0.0.1:8767 gibi). Acik kalan
   siyah pencere sunucudur; oynarken kapatma, bitince kapat.

2) OYUNUNU ANLAT
   "Oyununu anlat" sayfasina oyunu Turkce yaz, ornegin:
     - gece, karli tepede 8 tas topla, 3 canim olsun
     - zombiler beni kovalasin, kalaya ulasayim
     - tavsan olarak oynayayim, sokakta kediler olsun
     - araba sureyim / helikopterle ucayim
   "Haritada kendim yerlestireyim" ile esyalari, yerleri, taslari,
   kovalayanlari ve kurallari dokunarak koyabilir, karakteri (insan, tavsan,
   kopek, kedi) secebilirsin.

3) KENDI OYUNUNU DERLE
   "tarifler" klasorunde her oyunun tarifi (recipe.toml) var. Bir klasoru
   kopyala (ornegin tarifler/kacis -> tarifler/benim-oyunum) ve recipe.toml'u
   bir metin duzenleyiciyle degistir. Sonra:
   Windows : recipe.toml dosyasini "Oyun derle - Windows.bat" uzerine surukle.
   Mac     : "Oyun derle - Mac.command" ac, recipe.toml'u pencereye surukle, Enter.
   Linux   : sh "Oyun derle - Linux.sh" tarifler/benim-oyunum/recipe.toml
   Oyun site/oyunlarim/benim-oyunum icine derlenir ve tarayicida acilir.
   Tarifte ne yazilir: tarifler klasorundeki ornekler ve README.md.
   Kendi modellerin: .sculta (Sculta-TR), .kimilti (kimilti) ya da .glb dosyasi.

   Not: Harita "osm" dosyasindan yapilir (ornekler hazir). Tarifte "place"
   ile yer adi verirsen haritayi indirmek icin internet gerekir.

4) KLASORLER
   site/        tarayicida acilan sayfalar ve oyunlar
   tarifler/    oyunlarin tarifleri, haritalari ve modelleri
   araclar/     programlar (windows, mac-apple: Apple cipli Mac, mac-intel, linux)
   oyuncu/      oyunlarin tarayicida calisan parcasi
   lisanslar/   lisanslar; Sculta-TR GPL-3.0'dir, kaynak kodu da orada

Harita verisi: (c) OpenStreetMap katkicilari, ODbL.
"""

BAT_START = r"""@echo off
chcp 65001 >nul
cd /d "%~dp0"
"araclar\windows\rr.exe" serve site
pause
"""

BAT_BUILD = r"""@echo off
chcp 65001 >nul
cd /d "%~dp0"
set "TARIF=%~1"
if "%TARIF%"=="" set /p "TARIF=recipe.toml dosyasini bu pencereye surukle, sonra Enter: "
set "TARIF=%TARIF:"=%"
for %%I in ("%TARIF%") do for %%J in ("%%~dpI.") do set "AD=%%~nxJ"
"araclar\windows\rr.exe" build "%TARIF%" -o "site\oyunlarim\%AD%" --player oyuncu
if errorlevel 1 (
  echo.
  echo Derlenemedi: yukaridaki hataya bak, tarifi duzeltip tekrar dene.
  pause
  exit /b 1
)
"araclar\windows\rr.exe" serve site "oyunlarim/%AD%/"
pause
"""

SH_COMMON = """#!/bin/sh
cd "$(dirname "$0")" || exit 1
case "$(uname -s)-$(uname -m)" in
  Darwin-arm64) d=mac-apple ;;
  Darwin-*) d=mac-intel ;;
  *) d=linux ;;
esac
if [ "$(uname -s)" = Darwin ]; then
  # Downloaded files are held back by macOS until let go; this folder's own programs are safe.
  xattr -dr com.apple.quarantine . 2>/dev/null
fi
chmod +x araclar/$d/* 2>/dev/null
"""

SH_START = SH_COMMON + """./araclar/$d/rr serve site
"""

SH_BUILD = SH_COMMON + r"""tarif="$1"
if [ -z "$tarif" ]; then
  printf 'recipe.toml dosyasini bu pencereye surukle, sonra Enter: '
  read -r tarif
fi
# A dragged path may come with quotes, a space after it, or "\ " for its spaces.
tarif=$(printf '%s' "$tarif" | sed -e 's/[[:space:]]*$//' -e "s/^['\"]//" -e "s/['\"]$//" -e 's/\\ / /g')
ad=$(basename "$(dirname "$tarif")")
if ./araclar/$d/rr build "$tarif" -o "site/oyunlarim/$ad" --player oyuncu; then
  ./araclar/$d/rr serve site "oyunlarim/$ad/"
else
  echo
  echo "Derlenemedi: yukaridaki hataya bak, tarifi duzeltip tekrar dene."
fi
"""


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--tools", required=True, type=Path)
    ap.add_argument("--out", type=Path, default=ROOT / "out" / "Rustreal.zip")
    a = ap.parse_args()
    stage = ROOT / "out" / "paket" / "Rustreal"
    if stage.exists():
        shutil.rmtree(stage)
    stage.mkdir(parents=True)
    for s in SYSTEMS:
        for t in TOOLS:
            name = t + (".exe" if s == "windows" else "")
            src = a.tools / s / name
            if not src.is_file():
                sys.exit(f"missing {src}")
            (stage / "araclar" / s).mkdir(parents=True, exist_ok=True)
            shutil.copy2(src, stage / "araclar" / s / name)
    shutil.copytree(ROOT / "players/webgl/pkg", stage / "oyuncu")
    shutil.copytree(ROOT / "players/webgl/pkg-physics", stage / "oyuncu-physics")
    shutil.copytree(ROOT / "games", stage / "tarifler")
    shutil.copy2(ROOT / "README.md", stage / "tarifler" / "README.md")
    site = stage / "site"
    shutil.copytree(ROOT / "out/anlat", site / "anlat")
    (site / "oyunlarim").mkdir()
    links = []
    for folder, title in EXAMPLES:
        out = site / "oyunlar" / folder
        r = subprocess.run(
            [str(ROOT / "target/release/rr"), "build", str(ROOT / "games" / folder / "recipe.toml"),
             "-o", str(out), "--player", str(ROOT / "players/webgl/pkg")],
            capture_output=True, text=True)
        if r.returncode != 0:
            print(f"skipped {folder}: {r.stderr.strip().splitlines()[-1:]}")
            continue
        shutil.rmtree(out / ".work", ignore_errors=True)
        links.append(f'<li><a href="oyunlar/{folder}/index.html">{title}</a></li>')
        print(f"built {folder}")
    (site / "index.html").write_text(START.replace("%EXAMPLES%", "\n".join(links)), encoding="utf-8")
    lic = stage / "lisanslar"
    lic.mkdir()
    for src, name in [
        (ROOT / "LICENSE-MIT", "Rustreal-LICENSE-MIT"),
        (ROOT / "LICENSE-APACHE", "Rustreal-LICENSE-APACHE"),
        (Path("/home/claude/fl0wers/LICENSE-MIT"), "Fl0wers-LICENSE-MIT"),
        (Path("/home/claude/fl0wers/LICENSE-APACHE"), "Fl0wers-LICENSE-APACHE"),
        (Path("/home/claude/kimilti/LICENSE-MIT"), "kimilti-LICENSE-MIT"),
        (Path("/home/claude/kimilti/LICENSE-APACHE"), "kimilti-LICENSE-APACHE"),
        (Path("/home/claude/sculta-tr/LICENSE"), "Sculta-TR-LICENSE-GPL-3.0"),
        (a.tools / "sculta-tr-kaynak.zip", "Sculta-TR-kaynak-kodu.zip"),
    ]:
        shutil.copy2(src, lic / name)
    (stage / "OKU BENİ.txt").write_text(README.replace("\n", "\r\n"), encoding="utf-8")
    (stage / "Başlat - Windows.bat").write_text(BAT_START.replace("\n", "\r\n"), encoding="utf-8")
    (stage / "Oyun derle - Windows.bat").write_text(BAT_BUILD.replace("\n", "\r\n"), encoding="utf-8")
    for name, text in [
        ("Başlat - Mac.command", SH_START),
        ("Oyun derle - Mac.command", SH_BUILD),
        ("Başlat - Linux.sh", SH_START),
        ("Oyun derle - Linux.sh", SH_BUILD),
    ]:
        (stage / name).write_text(text, encoding="utf-8")
    # The zip, with programs and scripts marked runnable (for Mac and Linux).
    a.out.parent.mkdir(parents=True, exist_ok=True)
    if a.out.exists():
        a.out.unlink()
    with zipfile.ZipFile(a.out, "w", zipfile.ZIP_DEFLATED, compresslevel=9) as z:
        for f in sorted(stage.rglob("*")):
            if f.is_dir():
                continue
            arc = "Rustreal/" + f.relative_to(stage).as_posix()
            info = zipfile.ZipInfo.from_file(f, arc)
            runnable = f.parent.parent.name == "araclar" or f.suffix in (".command", ".sh")
            info.external_attr = (0o100755 if runnable else 0o100644) << 16
            info.compress_type = zipfile.ZIP_DEFLATED
            with open(f, "rb") as fh:
                z.writestr(info, fh.read(), compresslevel=9)
    print(f"{a.out} {a.out.stat().st_size / 1e6:.1f} MB")


if __name__ == "__main__":
    main()

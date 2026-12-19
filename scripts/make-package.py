#!/usr/bin/env python3
# Copyright 2026 Kaan Aykol and the Tellforge contributors (github.com/cykaan/tellforge)
# SPDX-License-Identifier: Apache-2.0
"""Makes Tellforge.zip: everything a friend needs to tell and build games on their own computer
(Windows, Mac or Linux), with no AI and nothing to install.

    python3 scripts/make-package.py --tools <dir> [--out out/Tellforge.zip]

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
# Example games built in advance (folder under games/, and its title in Turkish, English and
# Ukrainian, for the start page).
EXAMPLES = [
    ("kacis", "Kaçış: zombilerden kaç", "Escape: run from the zombies", "Втеча: тікай від зомбі"),
    ("anahtar", "Anahtar ve kapı", "The key and the door", "Ключ і двері"),
    ("yaris", "Yarış", "Race", "Гонка"),
    ("tas-avi", "Taş avı", "Gem hunt", "Полювання на камінці"),
    ("kahraman", "Kahraman", "Hero", "Герой"),
    ("gece", "Gece", "Night", "Ніч"),
    ("kutu-yagmuru", "Kutu yağmuru (fizik)", "Raining boxes (physics)", "Дощ із ящиків (фізика)"),
]

START = """<!doctype html>
<html lang="tr"><head><meta charset="utf-8"><meta name="viewport" content="width=device-width,initial-scale=1">
<title>Tellforge</title>
<style>
body{font:17px/1.5 system-ui,sans-serif;max-width:740px;margin:30px auto;padding:0 20px;color:#1c2333;background:#f6f4ef}
h1{font-size:32px;margin:0 0 4px}p{margin:8px 0}a.big{display:block;padding:18px 20px;margin:14px 0;border-radius:12px;background:#ff6a1a;color:#fff;font-size:21px;font-weight:600;text-decoration:none}
ul{padding-left:20px}li{margin:6px 0}code{background:#e8e4da;padding:1px 5px;border-radius:4px}.box{background:#fff;border-radius:12px;padding:14px 18px;margin:18px 0}
#langs{display:flex;gap:6px;justify-content:flex-end}#langs button,.box button{font:600 14px system-ui,sans-serif;min-height:34px;padding:0 12px;border-radius:17px;border:1px solid #c9c2b2;background:#fff;color:#1c2333;cursor:pointer}
#langs button[aria-pressed=true]{background:#ff6a1a;border-color:#ff6a1a;color:#fff}
.box button{background:#1f8f5a;border-color:#1f8f5a;color:#fff;margin-left:8px}.box button:disabled{background:#9aa;border-color:#9aa}
pre{white-space:pre-wrap;background:#1c2333;color:#e8eef7;border-radius:8px;padding:10px;font-size:13px;max-height:320px;overflow:auto}
</style></head><body>
<div id="langs"></div>
<h1>Tellforge</h1>
<p id="intro"></p>
<a class="big" id="tell" href="anlat/index.html"></a>
<p id="tellHow"></p>
<div class="box"><b id="exT"></b><ul id="ex"></ul></div>
<div class="box"><b id="mineT"></b><p id="mineHow"></p><ul id="mine"></ul><pre id="log" hidden></pre></div>
<script>
const EXAMPLES = %EXAMPLES%;
const T = {
  tr: { intro: 'Bilgisayarında çalışan oyun motoru. İnternet ve yapay zekâ gerekmez.', tell: '✏️ Oyununu anlat',
    tellHow: 'Oyunu birkaç cümleyle anlat (Türkçe, İngilizce ya da Ukraynaca: ör. "gece, zombiler kovalasın, 5 taş toplayayım" ya da "tavşan olarak oynayayım"); oyun hemen açılır. "Haritada kendim yerleştireyim" ile eşyaları ve kuralları kendin de koyabilirsin.',
    exT: 'Örnek oyunlar', mineT: 'Kendi oyunların',
    mineHow: 'Klasördeki <code>tarifler</code> içinde her oyunun bir tarifi var (<code>recipe.toml</code>). Birini kopyala, değiştir, sonra burada Derle\\'ye bas. Nasıl yazılır: <code>tarifler/KILAVUZ.md</code>.',
    build: 'Derle', building: 'Derleniyor…', play: 'Oyna', failed: 'Derlenemedi; aşağıdaki hataya bak, tarifi düzeltip yeniden dene.', noServer: 'Bu liste "Başlat" ile açılınca görünür.' },
  en: { intro: 'A game engine that runs on your computer. No internet and no AI needed.', tell: '✏️ Tell your game',
    tellHow: 'Tell the game in a few sentences (in English, Turkish or Ukrainian: e.g. "night, zombies chase me, collect 5 gems" or "play as a rabbit"); it opens at once. With "Let me place things on the map" you can put things and rules in yourself.',
    exT: 'Example games', mineT: 'Your games',
    mineHow: 'In the <code>tarifler</code> folder every game has a recipe (<code>recipe.toml</code>). Copy one, change it, then press Build here. How to write one: <code>tarifler/GUIDE.md</code>.',
    build: 'Build', building: 'Building…', play: 'Play', failed: 'It did not build; see the error below, fix the recipe and try again.', noServer: 'This list shows when the page is opened with "Start".' },
  uk: { intro: 'Ігровий рушій, що працює на твоєму комп’ютері. Інтернет і ШІ не потрібні.', tell: '✏️ Розкажи свою гру',
    tellHow: 'Опиши гру кількома реченнями (українською, англійською чи турецькою: напр. "ніч, зомбі женуться за мною, збери 5 каменів" або "граю за кролика"); гра відкриється одразу. Кнопка "Розставлю речі на мапі сам" дає поставити речі й правила власноруч.',
    exT: 'Приклади ігор', mineT: 'Твої ігри',
    mineHow: 'У теці <code>tarifler</code> кожна гра має рецепт (<code>recipe.toml</code>). Скопіюй один, зміни, а тоді натисни тут Зібрати. Як писати: <code>tarifler/ПОСІБНИК.md</code>.',
    build: 'Зібрати', building: 'Збирається…', play: 'Грати', failed: 'Не зібралося; подивись помилку нижче, виправ рецепт і спробуй ще раз.', noServer: 'Цей список з’являється, коли сторінку відкрито через "Запуск".' },
};
const $ = id => document.getElementById(id);
let lang = (() => {
  let saved = null;
  try { saved = localStorage.getItem('rr-lang'); } catch (e) {}
  const nav = (navigator.language || '').slice(0, 2);
  const w = saved || (nav === 'tr' ? 'tr' : nav === 'uk' || nav === 'ru' ? 'uk' : 'en');
  return T[w] ? w : 'tr';
})();
const draw = () => {
  const t = T[lang];
  document.documentElement.lang = lang;
  for (const k of ['intro', 'tell', 'tellHow', 'exT', 'mineT']) $(k).textContent = t[k];
  $('mineHow').innerHTML = t.mineHow;
  $('tell').href = 'anlat/index.html?lang=' + lang;
  const col = { tr: 1, en: 2, uk: 3 }[lang];
  $('ex').replaceChildren(...EXAMPLES.map(e => {
    const li = document.createElement('li'), a = document.createElement('a');
    a.href = 'oyunlar/' + e[0] + '/index.html?lang=' + lang; a.textContent = e[col]; li.append(a); return li;
  }));
  $('langs').replaceChildren(...[['tr', 'TR'], ['en', 'EN'], ['uk', 'UA']].map(([c, l]) => {
    const b = document.createElement('button'); b.textContent = l; b.setAttribute('aria-pressed', c === lang);
    b.onclick = () => { lang = c; try { localStorage.setItem('rr-lang', c); } catch (e) {} draw(); mine(); };
    return b;
  }));
};
// Recipes in tarifler/, built here by the program that serves this page.
const mine = () => fetch('api/tarifler').then(r => r.ok ? r.json() : Promise.reject()).then(list => {
  const t = T[lang];
  $('mine').replaceChildren(...list.map(g => {
    const li = document.createElement('li');
    li.append(g.name + ' (' + g.ad + ')');
    const b = document.createElement('button'); b.textContent = t.build;
    b.onclick = () => {
      b.disabled = true; b.textContent = t.building; $('log').hidden = true;
      fetch('api/derle?ad=' + encodeURIComponent(g.ad) + '&lang=' + lang).then(r => r.json()).then(r => {
        b.disabled = false; b.textContent = t.build;
        $('log').textContent = (r.ok ? '' : t.failed + '\\n\\n') + r.log; $('log').hidden = false;
        if (r.ok) location.href = r.url; else mine();
      }).catch(e => { b.disabled = false; b.textContent = t.build; $('log').textContent = String(e); $('log').hidden = false; });
    };
    li.append(b);
    if (g.built) { const a = document.createElement('a'); a.href = 'oyunlarim/' + g.ad + '/index.html?lang=' + lang; a.textContent = ' ▶ ' + t.play; li.append(a); }
    return li;
  }));
}).catch(() => { $('mine').replaceChildren(T[lang].noServer); });
draw(); mine();
</script>
</body></html>
"""

READMES = {
"OKU BENİ.txt": """TELLFORGE - kendi bilgisayarında oyun anlat, yap ve derle
==========================================================

Bu klasörde her şey var: Tellforge oyun motoru, haritayı yapan Fl0wers, modelleri
hareket ettiren kımıltı ve modelleri çizen Sculta-TR. Kurulum, internet ya da
yapay zekâ gerekmez. Windows, Mac ve Linux'ta çalışır. Türkçe, İngilizce ve
Ukraynaca: dil, sayfaların sağ üstünden seçilir.

1) BAŞLAT
   Önce zip'i bir klasöre çıkar; zip'in içinden çalışmaz.
   Windows : "Başlat - Start - Запуск (Windows).bat" dosyasına çift tıkla.
             (Windows "bilgisayarınızı korudu" derse: "Ek bilgi" > "Yine de çalıştır".)
   Mac     : "Başlat - Start - Запуск (Mac).command" dosyasına SAĞ tıkla > Aç > Aç.
             (İlk seferde Mac "tanımlanamayan geliştirici" der; sağ tık > Aç bunu
             bir kez geçer. Sonra çift tık yeter.)
   Linux   : terminalde  sh "Başlat - Start - Запуск (Linux).sh"

   Tarayıcıda Tellforge açılır (adres http://127.0.0.1:8767 gibi). Açık kalan
   siyah pencere sunucudur; oynarken kapatma, bitince kapat.

2) OYUNUNU ANLAT
   "Oyununu anlat" sayfasına oyunu yaz, örneğin:
     - gece, karlı tepede 8 taş topla, 3 canım olsun
     - zombiler beni kovalasın, kaleye ulaşayım
     - tavşan olarak oynayayım, sokakta kediler olsun
     - araba süreyim / helikopterle uçayım
   "Haritada kendim yerleştireyim" ile eşyaları, yerleri, taşları,
   kovalayanları ve kuralları dokunarak koyabilir, karakteri (insan, tavşan,
   köpek, kedi) seçebilirsin.

3) KENDİ OYUNUNU DERLE
   "tarifler" klasöründe her oyunun tarifi (recipe.toml) var. Bir klasörü
   kopyala (örneğin tarifler/ornek-tr -> tarifler/benim-oyunum; klasör adı
   harf, rakam ve - olsun) ve recipe.toml'u bir metin düzenleyiciyle değiştir.
   Sonra başlangıç sayfasındaki "Kendi oyunların" listesinde Derle'ye bas;
   oyun derlenir ve açılır. Hata olursa ne olduğu orada yazar.
   (Ya da tarifi "Oyun derle - Build - Зібрати" dosyasına ver.)
   Tarif nasıl yazılır: tarifler/KILAVUZ.md. Ayar adları Türkçe, İngilizce
   ya da Ukraynaca olabilir.

   Not: Harita "osm" dosyasından yapılır (örnekler hazır). Tarifte "yer"
   (place) ile yer adı verirsen haritayı indirmek için internet gerekir.

4) KLASÖRLER
   site/        tarayıcıda açılan sayfalar ve oyunlar
   tarifler/    oyunların tarifleri, haritaları ve modelleri
   araclar/     programlar (windows, mac-apple: Apple çipli Mac, mac-intel, linux)
   oyuncu/      oyunların tarayıcıda çalışan parçası
   lisanslar/   lisanslar; Sculta-TR GPL-3.0'dır, kaynak kodu da orada

Harita verisi: (c) OpenStreetMap katkıcıları, ODbL.
""",
"README.txt": """TELLFORGE - tell, make and build games on your own computer
=============================================================

Everything is in this folder: the Tellforge game engine, Fl0wers (it makes the
maps), kimilti (it moves the models) and Sculta-TR (it draws them). Nothing to
install, no internet and no AI needed. Works on Windows, Mac and Linux. In
English, Turkish and Ukrainian: pick the language at the top right of the pages.

1) START
   First unzip into a folder; it does not run from inside the zip.
   Windows : double-click "Başlat - Start - Запуск (Windows).bat".
             (If Windows says it protected your PC: "More info" > "Run anyway".)
   Mac     : RIGHT-click "Başlat - Start - Запуск (Mac).command" > Open > Open.
             (The first time the Mac says "unidentified developer"; right click >
             Open gets past it once. After that a double-click is enough.)
   Linux   : in a terminal  sh "Başlat - Start - Запуск (Linux).sh"

   Tellforge opens in your browser (an address like http://127.0.0.1:8767). The
   black window that stays open is the server: keep it while you play, close it
   when you are done.

2) TELL YOUR GAME
   On the "Tell your game" page write the game, for example:
     - night, snowy hills, collect 8 gems, 3 lives
     - zombies chase me, reach the castle
     - play as a rabbit, cats on the street
     - I want to drive a car / fly a helicopter
   With "Let me place things on the map" you can tap things, places, gems,
   chasers and rules into place, and pick the character (person, rabbit, dog,
   cat).

3) BUILD YOUR OWN GAME
   In the "tarifler" folder every game has a recipe (recipe.toml). Copy a
   folder (for example tarifler/example-en -> tarifler/my-game; use letters,
   digits and - in its name) and change its recipe.toml in a text editor. Then
   press Build in the "Your games" list on the start page; the game is built
   and opens. If something is wrong, it says what there.
   (Or hand the recipe to "Oyun derle - Build - Зібрати".)
   How to write a recipe: tarifler/GUIDE.md. Setting names can be English,
   Turkish or Ukrainian.

   Note: maps are made from "osm" files (the examples have them). A recipe
   with "place" (a place name) needs the internet to download its map.

4) FOLDERS
   site/        the pages and games the browser opens
   tarifler/    the games' recipes, maps and models
   araclar/     the programs (windows, mac-apple: Macs with Apple chips, mac-intel, linux)
   oyuncu/      the part of the games that runs in the browser
   lisanslar/   licences; Sculta-TR is GPL-3.0, its source code is there too

Map data: (c) OpenStreetMap contributors, ODbL.
""",
"ПРОЧИТАЙ.txt": """TELLFORGE - розказуй, створюй і збирай ігри на власному комп'ютері
=====================================================================

У цій теці є все: ігровий рушій Tellforge, Fl0wers (робить мапи), kimilti
(рухає моделі) і Sculta-TR (малює їх). Нічого встановлювати не треба, інтернет
і ШІ не потрібні. Працює на Windows, Mac і Linux. Українською, англійською й
турецькою: мову обирають угорі праворуч на сторінках.

1) ЗАПУСК
   Спершу розпакуй zip у теку; зсередини zip не працює.
   Windows : двічі клацни "Başlat - Start - Запуск (Windows).bat".
             (Якщо Windows каже, що захистила ПК: "Докладніше" > "Усе одно запустити".)
   Mac     : ПРАВИЙ клік на "Başlat - Start - Запуск (Mac).command" > Відкрити > Відкрити.
             (Уперше Mac скаже "невідомий розробник"; правий клік > Відкрити
             один раз це обходить. Далі вистачить подвійного кліку.)
   Linux   : у терміналі  sh "Başlat - Start - Запуск (Linux).sh"

   Tellforge відкриється у браузері (адреса на кшталт http://127.0.0.1:8767).
   Чорне вікно, що лишається відкритим, — це сервер: не закривай його, поки
   граєш, а потім закрий.

2) РОЗКАЖИ СВОЮ ГРУ
   На сторінці "Розкажи свою гру" напиши гру, наприклад:
     - ніч, сніжні пагорби, збери 8 каменів, 3 життя
     - зомбі женуться за мною, дістанься до замку
     - граю за кролика, на вулиці коти
     - хочу кермувати машиною / літати на гелікоптері
   Кнопкою "Розставлю речі на мапі сам" можна торканням поставити речі,
   місця, камінці, переслідувачів і правила та вибрати персонажа (людина,
   кролик, собака, кіт).

3) ЗБЕРИ ВЛАСНУ ГРУ
   У теці "tarifler" кожна гра має рецепт (recipe.toml). Скопіюй теку
   (наприклад tarifler/pryklad-uk -> tarifler/moya-hra; у назві літери, цифри
   й -) і зміни її recipe.toml у текстовому редакторі. Потім натисни Зібрати
   у списку "Твої ігри" на стартовій сторінці; гра збереться й відкриється.
   Якщо щось не так, там буде написано, що саме.
   (Або передай рецепт файлу "Oyun derle - Build - Зібрати".)
   Як писати рецепт: tarifler/ПОСІБНИК.md. Назви налаштувань можуть бути
   українські, англійські чи турецькі.

   Примітка: мапи робляться з файлів "osm" (у прикладах вони є). Рецепт із
   "місце" (place, назва місця) потребує інтернету, щоб завантажити мапу.

4) ТЕКИ
   site/        сторінки й ігри, які відкриває браузер
   tarifler/    рецепти ігор, мапи й моделі
   araclar/     програми (windows, mac-apple: Mac з чипами Apple, mac-intel, linux)
   oyuncu/      частина ігор, що працює в браузері
   lisanslar/   ліцензії; Sculta-TR має GPL-3.0, її вихідний код теж там

Дані мап: (c) учасники OpenStreetMap, ODbL.
""",
}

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
if "%TARIF%"=="" set /p "TARIF=recipe.toml -> surukle / drag here / перетягни сюди (veya ad / or name / або назву: gece) + Enter: "
set "TARIF=%TARIF:"=%"
rem A bare game name (gece) means that game's recipe in tarifler.
if not exist "%TARIF%" if exist "tarifler\%TARIF%\recipe.toml" set "TARIF=tarifler\%TARIF%\recipe.toml"
call :folder "%TARIF%"
"araclar\windows\rr.exe" build "%TARIF%" -o "site\oyunlarim\%AD%" --player oyuncu
if errorlevel 1 (
  echo.
  echo Derlenemedi / It did not build / Не зібралося: yukaridaki hataya bak / see the error above / дивись помилку вище.
  pause
  exit /b 1
)
"araclar\windows\rr.exe" serve site "oyunlarim/%AD%/"
pause
exit /b 0

:folder
rem The game is named after the folder its recipe sits in.
set "AD=%~dp1"
set "AD=%AD:~0,-1%"
for %%J in ("%AD%") do set "AD=%%~nxJ"
exit /b 0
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
  printf 'recipe.toml -> surukle / drag here / перетягни сюди (veya ad / or name / або назву: gece) + Enter: '
  read -r tarif
fi
# A dragged path may come with quotes, a space after it, or "\ " for its spaces.
tarif=$(printf '%s' "$tarif" | sed -e 's/[[:space:]]*$//' -e "s/^['\"]//" -e "s/['\"]$//" -e 's/\\ / /g')
# A bare game name (gece) means that game's recipe in tarifler.
if [ ! -e "$tarif" ] && [ -e "tarifler/$tarif/recipe.toml" ]; then tarif="tarifler/$tarif/recipe.toml"; fi
ad=$(basename "$(dirname "$tarif")")
if ./araclar/$d/rr build "$tarif" -o "site/oyunlarim/$ad" --player oyuncu; then
  ./araclar/$d/rr serve site "oyunlarim/$ad/"
else
  echo
  echo "Derlenemedi / It did not build / Не зібралося: yukaridaki hataya bak / see the error above / дивись помилку вище."
fi
"""


def main():
    ap = argparse.ArgumentParser()
    ap.add_argument("--tools", required=True, type=Path)
    ap.add_argument("--repos", type=Path, default=ROOT.parent,
                    help="the folder holding the fl0wers, kimilti and sculta-tr clones (their licences)")
    ap.add_argument("--out", type=Path, default=ROOT / "out" / "Tellforge.zip")
    a = ap.parse_args()
    stage = ROOT / "out" / "paket" / "Tellforge"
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
    for folder, *titles in EXAMPLES:
        out = site / "oyunlar" / folder
        r = subprocess.run(
            [str(ROOT / "target/release/rr"), "build", str(ROOT / "games" / folder / "recipe.toml"),
             "-o", str(out), "--player", str(ROOT / "players/webgl/pkg")],
            capture_output=True, text=True)
        if r.returncode != 0:
            print(f"skipped {folder}: {r.stderr.strip().splitlines()[-1:]}")
            continue
        shutil.rmtree(out / ".work", ignore_errors=True)
        links.append([folder, *titles])
        print(f"built {folder}")
    import json
    (site / "index.html").write_text(START.replace("%EXAMPLES%", json.dumps(links, ensure_ascii=False)), encoding="utf-8")
    lic = stage / "lisanslar"
    lic.mkdir()
    for src, name in [
        (ROOT / "LICENSE", "Tellforge-LICENSE-APACHE"),
        (ROOT / "NOTICE", "Tellforge-NOTICE"),
        (a.repos / "fl0wers" / "LICENSE-MIT", "Fl0wers-LICENSE-MIT"),
        (a.repos / "fl0wers" / "LICENSE-APACHE", "Fl0wers-LICENSE-APACHE"),
        (a.repos / "kimilti" / "LICENSE-MIT", "kimilti-LICENSE-MIT"),
        (a.repos / "kimilti" / "LICENSE-APACHE", "kimilti-LICENSE-APACHE"),
        (a.repos / "sculta-tr" / "LICENSE", "Sculta-TR-LICENSE-GPL-3.0"),
        (a.tools / "sculta-tr-kaynak.zip", "Sculta-TR-kaynak-kodu.zip"),
    ]:
        shutil.copy2(src, lic / name)
    for name, text in READMES.items():
        (stage / name).write_text(text.replace("\n", "\r\n"), encoding="utf-8")
    start, build = "Başlat - Start - Запуск", "Oyun derle - Build - Зібрати"
    (stage / f"{start} (Windows).bat").write_text(BAT_START.replace("\n", "\r\n"), encoding="utf-8")
    (stage / f"{build} (Windows).bat").write_text(BAT_BUILD.replace("\n", "\r\n"), encoding="utf-8")
    for name, text in [
        (f"{start} (Mac).command", SH_START),
        (f"{build} (Mac).command", SH_BUILD),
        (f"{start} (Linux).sh", SH_START),
        (f"{build} (Linux).sh", SH_BUILD),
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
            arc = "Tellforge/" + f.relative_to(stage).as_posix()
            info = zipfile.ZipInfo.from_file(f, arc)
            runnable = f.parent.parent.name == "araclar" or f.suffix in (".command", ".sh")
            info.external_attr = (0o100755 if runnable else 0o100644) << 16
            info.compress_type = zipfile.ZIP_DEFLATED
            with open(f, "rb") as fh:
                z.writestr(info, fh.read(), compresslevel=9)
    print(f"{a.out} {a.out.stat().st_size / 1e6:.1f} MB")


if __name__ == "__main__":
    main()

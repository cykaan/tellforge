// Copyright 2026 Kaan Aykol and the Tellforge contributors (github.com/cykaan/tellforge)
// SPDX-License-Identifier: Apache-2.0

//! What the factory says (its summary, its progress and its errors) in Turkish, English or
//! Ukrainian: `--lang`, else RR_LANG, else the system's LANG, else Turkish.
//!
//! Messages are made in English; `t` says a whole message again in the chosen language by its
//! pattern (`{}` stands for what changes: a file, a number, a name).

use rr_play::lang::Lang;
use std::sync::OnceLock;

static LANG: OnceLock<Lang> = OnceLock::new();

/// Chooses the language (once; later calls change nothing).
pub fn set(flag: Option<&str>) {
    let from_env = || {
        ["RR_LANG", "LC_ALL", "LC_MESSAGES", "LANG"]
            .iter()
            .filter_map(|v| std::env::var(v).ok())
            .find_map(|v| Lang::of(&v))
    };
    let lang = flag
        .and_then(Lang::of)
        .or_else(from_env)
        .unwrap_or(Lang::Tr);
    let _ = LANG.set(lang);
}

pub fn lang() -> Lang {
    // Tests read the English messages.
    *LANG.get_or_init(|| if cfg!(test) { Lang::En } else { Lang::Tr })
}

/// The same thing in the three languages.
pub fn pick<'a>(tr: &'a str, en: &'a str, uk: &'a str) -> &'a str {
    lang().pick(tr, en, uk)
}

/// Prints a progress line, in the language.
pub fn tell(msg: &str) {
    eprintln!("{}", t(msg));
}

/// Messages by their English pattern: Turkish and Ukrainian, `{0}`, `{1}`... for what the
/// English has at each `{}`.
const MESSAGES: &[(&str, &str, &str)] = &[
    // Errors in the recipe.
    (
        "thing {}: kind is item (eşya) or zone (bölge), not {}",
        "eşya {0}: türü item (eşya) ya da zone (bölge) olur, {1} değil",
        "річ {0}: вид буває item (річ) або zone (місце), а не {1}",
    ),
    (
        "thing {}: at is near, middle, far or metres, not {}",
        "eşya {0}: at yakın, orta, uzak ya da metre olur, {1} değil",
        "річ {0}: at буває near, middle, far або метри, а не {1}",
    ),
    (
        "rule {}: no ; or => inside",
        "kural {0}: içinde ; ya da => olmaz",
        "правило {0}: усередині не може бути ; або =>",
    ),
    (
        "goal: needs a [player] to play it",
        "görev: oynayacak bir [player] gerekir",
        "завдання: потрібен [player], щоб грати",
    ),
    (
        "goal: collect must be between 1 and 200 (0 only with a time: hold out)",
        "görev: collect 1 ile 200 arası olmalı (0 yalnız süreyle: dayan)",
        "завдання: collect має бути від 1 до 200 (0 лише з часом: протриматися)",
    ),
    (
        "goal: time must be between 5 and 3600 seconds",
        "görev: süre 5 ile 3600 saniye arası olmalı",
        "завдання: час має бути від 5 до 3600 секунд",
    ),
    (
        "goal: lives must be between 1 and 99",
        "görev: can 1 ile 99 arası olmalı",
        "завдання: життів має бути від 1 до 99",
    ),
    (
        "weather: kind must be clear, rain or snow, not {}",
        "hava: tür açık, yağmur ya da kar olur, {0} değil",
        "погода: вид буває ясно, дощ або сніг, а не {0}",
    ),
    (
        "weather: amount must be between 0 and 1",
        "hava: miktar 0 ile 1 arası olmalı",
        "погода: кількість має бути від 0 до 1",
    ),
    (
        "light: time must be day or night, not {}",
        "ışık: saat gündüz ya da gece olur, {0} değil",
        "світло: час буває день або ніч, а не {0}",
    ),
    (
        "{}: model {} not found",
        "{0}: model {1} bulunamadı",
        "{0}: модель {1} не знайдено",
    ),
    (
        "{}: model must be a .kimilti file (shape and motion together) or a .glb with its moves",
        "{0}: model bir .kimilti dosyası (biçim ve hareket birlikte) ya da hareketleriyle bir .glb olmalı",
        "{0}: модель має бути файлом .kimilti (форма і рух разом) або .glb з рухами",
    ),
    (
        "map: give either osm or place, not both",
        "harita: ya osm ya place ver, ikisini birden değil",
        "мапа: вкажи або osm, або place, не обидва",
    ),
    (
        "map: needs osm = \"file.osm\" or place = \"name\"",
        "harita: osm = \"dosya.osm\" ya da place = \"yer adı\" gerekir",
        "мапа: потрібно osm = \"файл.osm\" або place = \"назва\"",
    ),
    (
        "map: osm file {} not found",
        "harita: osm dosyası {0} bulunamadı",
        "мапа: файл osm {0} не знайдено",
    ),
    (
        "map: terrain file {} not found",
        "harita: yükseklik dosyası {0} bulunamadı",
        "мапа: файл рельєфу {0} не знайдено",
    ),
    (
        "map: radius only goes with place",
        "harita: radius yalnız place ile olur",
        "мапа: radius буває лише з place",
    ),
    (
        "map: season must be summer, autumn or winter, not {}",
        "harita: mevsim yaz, sonbahar ya da kış olur, {0} değil",
        "мапа: пора року буває літо, осінь або зима, а не {0}",
    ),
    (
        "crowd: the player can show one kind of crowd for now",
        "kalabalık: şimdilik tek çeşit kalabalık olur",
        "натовп: поки що буває лише один вид натовпу",
    ),
    (
        "crowd: count must be between 1 and 10000",
        "kalabalık: sayı 1 ile 10000 arası olmalı",
        "натовп: кількість має бути від 1 до 10000",
    ),
    (
        "crowd: spacing must be above 0",
        "kalabalık: aralık 0'dan büyük olmalı",
        "натовп: відстань має бути більшою за 0",
    ),
    (
        "crowd: blend must be between 0 and 5 seconds",
        "kalabalık: geçiş 0 ile 5 saniye arası olmalı",
        "натовп: перехід має бути від 0 до 5 секунд",
    ),
    (
        "crowd: play has an empty clip name ({}); write for example play = [\"koş 4\", \"vur\"]",
        "kalabalık: play içinde boş bir hareket adı var ({0}); örneğin play = [\"koş 4\", \"vur\"] yaz",
        "натовп: у play порожня назва руху ({0}); напиши, наприклад, play = [\"koş 4\", \"vur\"]",
    ),
    (
        "player: up to 9 actions, one for each number key",
        "oyuncu: en çok 9 hareket, her rakam tuşuna bir tane",
        "гравець: щонайбільше 9 рухів, по одному на цифрову клавішу",
    ),
    (
        "characters: they need a [player]",
        "karakterler: bir [player] gerekir",
        "персонажі: потрібен [player]",
    ),
    (
        "characters: {} is not a name",
        "karakterler: {0} bir ad değil",
        "персонажі: {0} — це не назва",
    ),
    (
        "characters.{}: up to 9 actions",
        "karakterler.{0}: en çok 9 hareket",
        "персонажі.{0}: щонайбільше 9 рухів",
    ),
    (
        "camera: view = \"crowd\" needs a [[crowd]]",
        "kamera: view = \"crowd\" için bir [[crowd]] gerekir",
        "камера: view = \"crowd\" потребує [[crowd]]",
    ),
    (
        "sound: ambient must be city, wind or none, not {}",
        "ses: ortam şehir, rüzgâr ya da yok olur, {0} değil",
        "звук: тло буває місто, вітер або немає, а не {0}",
    ),
    (
        "traffic: cars must be 200 or fewer",
        "trafik: en çok 200 araba",
        "трафік: щонайбільше 200 машин",
    ),
    (
        "traffic: cars need the ground of a game with walkers or a player",
        "trafik: arabalar için yürüyenleri ya da oyuncusu olan bir oyun gerekir",
        "трафік: машинам потрібна гра з перехожими або гравцем",
    ),
    (
        "thing and rule: need a [player] to play them",
        "eşya ve kural: oynayacak bir [player] gerekir",
        "речі й правила: потрібен [player], щоб грати",
    ),
    (
        "thing: 50 at most",
        "eşya: en çok 50",
        "речі: щонайбільше 50",
    ),
    (
        "thing {}: a name is one word",
        "eşya {0}: ad tek kelime olur",
        "річ {0}: назва — одне слово",
    ),
    (
        "thing {}: two things with one name",
        "eşya {0}: iki eşyanın adı aynı",
        "річ {0}: дві речі з однією назвою",
    ),
    (
        "looks: {}: {} not found",
        "görünüşler: {0}: {1} bulunamadı",
        "вигляд: {0}: {1} не знайдено",
    ),
    (
        "looks: {}: a model is a .sculta, .kimilti or .glb file",
        "görünüşler: {0}: model bir .sculta, .kimilti ya da .glb dosyasıdır",
        "вигляд: {0}: модель — це файл .sculta, .kimilti або .glb",
    ),
    (
        "bodies: {}: a body is for zombi, polis, asker, hayalet, haydut, iskelet, şövalye, korsan, ninja, kurt, köpek, kedi or at",
        "vücutlar: {0}: vücut zombi, polis, asker, hayalet, haydut, iskelet, şövalye, korsan, ninja, kurt, köpek, kedi ya da at içindir",
        "тіла: {0}: тіло буває для зомбі, поліції, солдата, привида, бандита, собаки або кота",
    ),
    (
        "bodies: {}: {} not found",
        "vücutlar: {0}: {1} bulunamadı",
        "тіла: {0}: {1} не знайдено",
    ),
    (
        "bodies: {}: a walking model is a .kimilti or .glb file",
        "vücutlar: {0}: yürüyen model bir .kimilti ya da .glb dosyasıdır",
        "тіла: {0}: модель, що ходить, — це файл .kimilti або .glb",
    ),
    (
        "bodies: they need a [[crowd]]",
        "vücutlar: bir [[crowd]] gerekir",
        "тіла: потрібен [[crowd]]",
    ),
    (
        "crowd: animals need a body for {} under [bodies]",
        "kalabalık: hayvanlar için [bodies] altında {0} vücudu gerekir",
        "натовп: тваринам потрібне тіло для {0} у [bodies]",
    ),
    (
        "crowd: chasers and animals must be no more than count",
        "kalabalık: kovalayanlar ve hayvanlar sayıdan fazla olamaz",
        "натовп: переслідувачів і тварин не може бути більше за кількість",
    ),
    (
        "crowd: chasers must be no more than count",
        "kalabalık: kovalayanlar sayıdan fazla olamaz",
        "натовп: переслідувачів не може бути більше за кількість",
    ),
    (
        "crowd: chaser_look is zombi, polis, asker, hayalet, haydut, iskelet, şövalye, korsan or ninja, not {}",
        "kalabalık: chaser_look zombi, polis, asker, hayalet, haydut, iskelet, şövalye, korsan ya da ninja olur, {0} değil",
        "натовп: chaser_look буває зомбі, поліція, солдат, привид або бандит, а не {0}",
    ),
    (
        "crowd: chasers need a [player] to come after",
        "kalabalık: kovalayanlar için kovalanacak bir [player] gerekir",
        "натовп: переслідувачам потрібен [player], за ким гнатися",
    ),
    (
        "physics: boxes must be 5000 or fewer",
        "fizik: en çok 5000 kutu",
        "фізика: щонайбільше 5000 ящиків",
    ),
    (
        "physics: box_size must be between 0.1 and 20 metres",
        "fizik: kutu boyu 0.1 ile 20 metre arası olmalı",
        "фізика: розмір ящика має бути від 0.1 до 20 метрів",
    ),
    (
        "physics: spread must be between 0 and 2000 metres",
        "fizik: dağılım 0 ile 2000 metre arası olmalı",
        "фізика: розкид має бути від 0 до 2000 метрів",
    ),
    (
        "the model has no clip {}; it has: {}",
        "modelde {0} hareketi yok; olanlar: {1}",
        "у моделі немає руху {0}; є: {1}",
    ),
    (
        "player: {} should go between 0 and 20 metres",
        "oyuncu: {0} 0 ile 20 metre arası gitmeli",
        "гравець: {0} має переміщати на 0–20 метрів",
    ),
    (
        "player: speeds go from 0.2 to 20 m/s, not {}",
        "oyuncu: hız 0.2 ile 20 m/sn arası olur, {0} değil",
        "гравець: швидкість буває від 0.2 до 20 м/с, а не {0}",
    ),
    (
        "player: clip {} should walk on the spot (in kımıltı: yürü or koş with no distance); its feet go {} m/s",
        "oyuncu: {0} hareketi yerinde yürümeli (kımıltı'da mesafesiz yürü ya da koş); ayakları {1} m/sn gidiyor",
        "гравець: рух {0} має йти на місці (у kımıltı: yürü або koş без відстані); ноги рухаються {1} м/с",
    ),
    (
        "crowd: {} should last between 0.05 and 3600 seconds",
        "kalabalık: {0} 0.05 ile 3600 saniye arası sürmeli",
        "натовп: {0} має тривати від 0.05 до 3600 секунд",
    ),
    (
        "traffic: this map has too little road for cars",
        "trafik: bu haritada arabalara yetecek yol yok",
        "трафік: на цій мапі замало доріг для машин",
    ),
    (
        "player: this map has no open ground to stand on",
        "oyuncu: bu haritada durulacak açık yer yok",
        "гравець: на цій мапі немає відкритого місця, щоб стати",
    ),
    (
        "goal: room for only {} gems on this map's open ground",
        "görev: bu haritanın açık yerinde yalnız {0} taşa yer var",
        "завдання: на відкритих місцях цієї мапи є місце лише для {0} камінців",
    ),
    (
        "goal: {} gems take about {} s even nearby; give more time or fewer gems",
        "görev: {0} taş yakında bile yaklaşık {1} sn sürer; daha çok süre ya da daha az taş ver",
        "завдання: {0} камінців навіть поруч займають близько {1} с; дай більше часу або менше камінців",
    ),
    (
        "thing: room for only {} things on this map's open ground",
        "eşya: bu haritanın açık yerinde yalnız {0} eşyaya yer var",
        "речі: на відкритих місцях цієї мапи є місце лише для {0} речей",
    ),
    (
        "player file {}: {} (build the player first{})",
        "oynatıcı dosyası {0}: {1} (önce oynatıcıyı derle{2})",
        "файл програвача {0}: {1} (спершу збери програвач{2})",
    ),
    (
        "{}: could not start {}: {}",
        "{0}: {1} başlatılamadı: {2}",
        "{0}: не вдалося запустити {1}: {2}",
    ),
    ("{} failed:\n{}", "{0} olmadı:\n{1}", "{0} не вдалося:\n{1}"),
    // Progress.
    (
        "  street lamps: {}",
        "  sokak lambaları: {0}",
        "  ліхтарі: {0}",
    ),
    (
        "  roads: {} m² cars can drive on",
        "  yollar: arabaların gidebileceği {0} m²",
        "  дороги: {0} м², де можуть їздити машини",
    ),
    (
        "  ground: {} of {} m² walkable, found in {} s",
        "  zemin: {1} m²'nin {0} m²'si yürünebilir, {2} sn'de bulundu",
        "  земля: {0} з {1} м² придатні для ходьби, знайдено за {2} с",
    ),
    (
        "  player walks {} m/s, runs {} m/s",
        "  oyuncu {0} m/sn yürüyor, {1} m/sn koşuyor",
        "  гравець ходить {0} м/с, бігає {1} м/с",
    ),
    (
        "  {} walks {} m/s, runs {} m/s",
        "  {0} {1} m/sn yürüyor, {2} m/sn koşuyor",
        "  {0} ходить {1} м/с, бігає {2} м/с",
    ),
    (
        "  goal: a place {} m away (straight line)",
        "  görev: {0} m ötede bir yer (kuş uçuşu)",
        "  завдання: місце за {0} м (по прямій)",
    ),
    (
        "  goal: the game's own rules",
        "  görev: oyunun kendi kuralları",
        "  завдання: власні правила гри",
    ),
    (
        "  goal: hold out",
        "  görev: dayan",
        "  завдання: протриматися",
    ),
    (
        "  goal: {} gems; a good run takes about {} s",
        "  görev: {0} taş; iyi bir koşu yaklaşık {1} sn sürer",
        "  завдання: {0} камінців; добрий забіг триває близько {1} с",
    ),
    (
        "  thing {} ({}) {} m from the start (straight line)",
        "  eşya {0} ({1}) başlangıçtan {2} m ötede (kuş uçuşu)",
        "  річ {0} ({1}) за {2} м від старту (по прямій)",
    ),
    (
        "  crowd walks {} m/s",
        "  kalabalık {0} m/sn yürüyor",
        "  натовп ходить {0} м/с",
    ),
    (
        "  warning: room for only {} of {} walkers on this map",
        "  uyarı: bu haritada {1} yürüyenden yalnız {0} tanesine yer var",
        "  увага: на цій мапі є місце лише для {0} з {1} перехожих",
    ),
    ("  {}...", "  {0}...", "  {0}..."),
    (
        "Built {} -> {} ({} MB: player {} MB, models {} MB)",
        "Derlendi: {0} -> {1} ({2} MB: oynatıcı {3} MB, modeller {4} MB)",
        "Зібрано: {0} -> {1} ({2} МБ: програвач {3} МБ, моделі {4} МБ)",
    ),
    (
        "recipe error: {}",
        "tarif hatası: {0}",
        "помилка в рецепті: {0}",
    ),
    (
        "build error: {}",
        "derleme hatası: {0}",
        "помилка збирання: {0}",
    ),
    (
        "serve error: {}",
        "sunucu hatası: {0}",
        "помилка сервера: {0}",
    ),
    // What a step is.
    ("map (Fl0wers)", "harita (Fl0wers)", "мапа (Fl0wers)"),
    (
        "player (kımıltı + Sculta-TR)",
        "oyuncu (kımıltı + Sculta-TR)",
        "гравець (kımıltı + Sculta-TR)",
    ),
    (
        "crowd (kımıltı + Sculta-TR)",
        "kalabalık (kımıltı + Sculta-TR)",
        "натовп (kımıltı + Sculta-TR)",
    ),
    (
        "character {} (kımıltı + Sculta-TR)",
        "karakter {0} (kımıltı + Sculta-TR)",
        "персонаж {0} (kımıltı + Sculta-TR)",
    ),
    (
        "body {} (kımıltı + Sculta-TR)",
        "vücut {0} (kımıltı + Sculta-TR)",
        "тіло {0} (kımıltı + Sculta-TR)",
    ),
    (
        "look {} (Sculta-TR)",
        "görünüş {0} (Sculta-TR)",
        "вигляд {0} (Sculta-TR)",
    ),
    (
        "look {} (kımıltı + Sculta-TR)",
        "görünüş {0} (kımıltı + Sculta-TR)",
        "вигляд {0} (kımıltı + Sculta-TR)",
    ),
    // Library messages about recipes (toml and serde).
    (
        "{}unknown field `{}`, expected {}",
        "{0}bilinmeyen ayar `{1}`; olabilecekler: {2}",
        "{0}невідоме налаштування `{1}`; можливі: {2}",
    ),
    (
        "{}missing field `{}`{}",
        "{0}eksik ayar `{1}`{2}",
        "{0}бракує налаштування `{1}`{2}",
    ),
    (
        "{}invalid type: {}, expected {}",
        "{0}yanlış türde değer: {1}; beklenen: {2}",
        "{0}значення не того типу: {1}; очікується: {2}",
    ),
];

/// Matches `msg` against an English pattern; what stood at each `{}` if it fits.
fn fits(pattern: &str, msg: &str) -> Option<Vec<String>> {
    let pieces: Vec<&str> = pattern.split("{}").collect();
    let mut rest = msg.strip_prefix(pieces[0])?;
    let mut args = Vec::new();
    for (k, piece) in pieces.iter().enumerate().skip(1) {
        let last = k == pieces.len() - 1;
        let at = if last {
            if piece.is_empty() {
                rest.len()
            } else if rest.ends_with(piece) {
                rest.len() - piece.len()
            } else {
                return None;
            }
        } else if piece.is_empty() {
            return None;
        } else {
            rest.find(piece)?
        };
        args.push(rest[..at].to_string());
        rest = &rest[at + piece.len()..];
    }
    rest.is_empty().then_some(args)
}

/// A message in the chosen language (as it is if it has no pattern here). Messages of several
/// lines are said line by line.
pub fn t(msg: &str) -> String {
    t_in(msg, lang())
}

pub fn t_in(msg: &str, l: Lang) -> String {
    if l == Lang::En {
        return msg.to_string();
    }
    for (en, tr, uk) in MESSAGES {
        if let Some(args) = fits(en, msg) {
            let mut out = l.pick(tr, en, uk).to_string();
            for (k, a) in args.iter().enumerate() {
                out = out.replace(&format!("{{{k}}}"), &t_in(a, l));
            }
            return out;
        }
    }
    if msg.contains('\n') {
        return msg
            .lines()
            .map(|m| t_in(m, l))
            .collect::<Vec<_>>()
            .join("\n");
    }
    msg.to_string()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn messages_are_said_in_each_language() {
        let m = "map: osm file x.osm not found";
        assert_eq!(t_in(m, Lang::Tr), "harita: osm dosyası x.osm bulunamadı");
        assert_eq!(t_in(m, Lang::Uk), "мапа: файл osm x.osm не знайдено");
        assert_eq!(t_in(m, Lang::En), m);
        let m = "build error: map: radius only goes with place";
        assert_eq!(
            t_in(m, Lang::Tr),
            "derleme hatası: harita: radius yalnız place ile olur"
        );
        let m = "  ground: 137439 of 164160 m² walkable, found in 0.4 s";
        assert_eq!(
            t_in(m, Lang::Tr),
            "  zemin: 164160 m²'nin 137439 m²'si yürünebilir, 0.4 sn'de bulundu"
        );
        // Unknown ones stay as they are.
        assert_eq!(t_in("something else", Lang::Uk), "something else");
        // Every pattern has as many places in each language as in English.
        for (en, tr, uk) in MESSAGES {
            let n = en.matches("{}").count();
            for s in [tr, uk] {
                for k in 0..n {
                    assert!(s.contains(&format!("{{{k}}}")), "{s} lacks {{{k}}}");
                }
            }
        }
    }
}

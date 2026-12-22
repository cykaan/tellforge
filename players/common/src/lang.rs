// Copyright 2026 Kaan Aykol and the Tellforge contributors (github.com/cykaan/tellforge)
// SPDX-License-Identifier: Apache-2.0

//! The languages a game can be told and shown in: Turkish, English and Ukrainian.
//!
//! A description in English or Ukrainian is first said again in the plain Turkish the reader in
//! `describe` knows (word by word, with the few changes of order the two languages need: "find
//! the key" is "anahtar bul", "when I take the key" is "anahtar alınca", "as a rabbit" is "tavşan
//! olarak"); what it does not know is passed on marked, so it is never taken for a Turkish word
//! and is listed as not understood, as written. What was understood is then said back in the
//! language it was told in (`Plan::summary_in`).

/// A language of the pages, the factory and the descriptions.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Default)]
pub enum Lang {
    #[default]
    Tr,
    En,
    Uk,
}

/// Marks a word the translation does not know, so the Turkish reader never takes it for one of
/// its own; taken off again when it is listed as not understood.
pub const UNKNOWN: char = 'ʘ';

impl Lang {
    /// From a code: "tr", "en", "uk" (or "ua"); anything else is none.
    pub fn of(code: &str) -> Option<Lang> {
        match code.trim().to_lowercase().get(..2)? {
            "tr" => Some(Lang::Tr),
            "en" => Some(Lang::En),
            "uk" | "ua" => Some(Lang::Uk),
            _ => None,
        }
    }

    pub fn code(self) -> &'static str {
        match self {
            Lang::Tr => "tr",
            Lang::En => "en",
            Lang::Uk => "uk",
        }
    }

    /// The same thing said in each language.
    pub fn pick<'a>(self, tr: &'a str, en: &'a str, uk: &'a str) -> &'a str {
        match self {
            Lang::Tr => tr,
            Lang::En => en,
            Lang::Uk => uk,
        }
    }

    /// Which language a description is in: Cyrillic letters are Ukrainian; English words that
    /// Turkish does not have ("the", "and", "with"...) make it English; else Turkish.
    pub fn detect(text: &str) -> Lang {
        if text.chars().any(|c| ('\u{0400}'..='\u{04ff}').contains(&c)) {
            return Lang::Uk;
        }
        if text.chars().any(|c| "çğışöüÇĞİŞÖÜ".contains(c)) {
            return Lang::Tr;
        }
        // At least half of its words English ones (numbers do not count).
        let words: Vec<String> = text
            .split(|c: char| !c.is_alphanumeric() && c != '\'')
            .filter(|w| !w.is_empty() && !w.chars().all(|c| c.is_ascii_digit()))
            .map(str::to_lowercase)
            .collect();
        let english = words.iter().filter(|w| en_word(w).is_some()).count();
        // Not only little words ("on" and "can" are Turkish words too).
        let meant = words
            .iter()
            .filter(|w| en_word(w).is_some_and(|(_, k)| k != Kind::Drop))
            .count();
        if meant > 0 && english * 2 >= words.len() {
            Lang::En
        } else {
            Lang::Tr
        }
    }
}

/// A word of the description, as written (lower case) and as said in Turkish for the reader;
/// what kind of word it is in Turkish, for the few changes of order.
#[derive(Clone, Debug)]
struct Tok {
    /// Punctuation and spaces between words, kept as they are.
    gap: bool,
    raw: String,
    tr: Vec<String>,
    kind: Kind,
}

#[derive(Clone, Copy, Debug, PartialEq)]
enum Kind {
    Plain,
    /// Said for nothing ("the", "I", "want").
    Drop,
    /// A thing or place of a story ("key", "castle").
    Thing,
    /// Taking (find, take, collect) or reaching (go, reach, enter).
    Take,
    Reach,
    /// "when", "once", "after", "if".
    When,
    /// One of the characters the player may be ("rabbit", "dog", "cat", "person").
    Who,
    /// "as", "be", "play", "за", "як": before a `Who`, "plays as".
    As,
}

/// English words: what each says in Turkish, and its kind. A word is looked up as written, then
/// without an "s" or "es" at its end.
const EN: &[(&str, &str, Kind)] = &[
    // Rules told in words (see `describe::more_actions`): things done to a thing, what then.
    ("drink", "iç", Kind::Take),
    ("drinks", "iç", Kind::Take),
    ("read", "oku", Kind::Take),
    ("use", "kullan", Kind::Take),
    ("press", "bas", Kind::Take),
    ("eat", "ye", Kind::Take),
    ("collapse", "çöksün", Kind::Plain),
    ("collapses", "çöksün", Kind::Plain),
    ("crumble", "çöksün", Kind::Plain),
    ("crumbles", "çöksün", Kind::Plain),
    ("falls", "çöksün", Kind::Plain),
    ("fall", "çöksün", Kind::Plain),
    ("teleport", "ışınlan", Kind::Plain),
    ("teleports", "ışınlan", Kind::Plain),
    ("faster", "hızlan", Kind::Plain),
    ("quicker", "hızlan", Kind::Plain),
    ("slower", "yavaşla", Kind::Plain),
    ("becomes", "olsun", Kind::Plain),
    ("become", "olsun", Kind::Plain),
    ("turns", "olsun", Kind::Plain),
    ("come", "gelsin", Kind::Plain),
    ("comes", "gelsin", Kind::Plain),
    ("arrive", "gelsin", Kind::Plain),
    ("snowing", "kar", Kind::Plain),
    ("clears", "açılsın", Kind::Plain),
    // Maps.
    ("hill", "tepe", Kind::Plain),
    ("hills", "tepe", Kind::Plain),
    ("hilly", "tepe", Kind::Plain),
    ("mountain", "dağ", Kind::Plain),
    ("mountains", "dağ", Kind::Plain),
    ("slope", "yokuş", Kind::Plain),
    ("ruin", "harabe", Kind::Plain),
    ("ruins", "harabe", Kind::Plain),
    ("ruined", "harabe", Kind::Plain),
    ("apocalypse", "kıyamet", Kind::Plain),
    ("apocalyptic", "kıyamet", Kind::Plain),
    ("post", "", Kind::Drop),
    ("destroyed", "yıkık", Kind::Plain),
    ("war", "savaş", Kind::Plain),
    ("town", "kasaba", Kind::Plain),
    ("city", "şehir", Kind::Plain),
    ("street", "sokak", Kind::Plain),
    ("streets", "sokak", Kind::Plain),
    ("neighbourhood", "mahalle", Kind::Plain),
    ("neighborhood", "mahalle", Kind::Plain),
    ("district", "mahalle", Kind::Plain),
    ("village", "köy", Kind::Plain),
    ("forest", "orman", Kind::Plain),
    ("beach", "sahil", Kind::Plain),
    ("desert", "çöl", Kind::Plain),
    // Time and weather.
    ("night", "gece", Kind::Plain),
    ("nighttime", "gece", Kind::Plain),
    ("evening", "akşam", Kind::Plain),
    ("dark", "karanlık", Kind::Plain),
    ("day", "gündüz", Kind::Plain),
    ("daytime", "gündüz", Kind::Plain),
    ("morning", "sabah", Kind::Plain),
    ("noon", "öğle", Kind::Plain),
    ("rain", "yağmur", Kind::Plain),
    ("rainy", "yağmur", Kind::Plain),
    ("raining", "yağmur", Kind::Plain),
    ("downpour", "sağanak", Kind::Plain),
    ("snow", "kar", Kind::Plain),
    ("snowy", "karlı", Kind::Plain),
    ("snowing", "kar", Kind::Plain),
    ("winter", "kış", Kind::Plain),
    ("blizzard", "tipi", Kind::Plain),
    ("fog", "sis", Kind::Plain),
    ("foggy", "sisli", Kind::Plain),
    ("mist", "sis", Kind::Plain),
    ("misty", "sisli", Kind::Plain),
    ("storm", "fırtına", Kind::Plain),
    ("stormy", "fırtına", Kind::Plain),
    ("sunny", "güneş", Kind::Plain),
    ("clear", "açık", Kind::Plain),
    ("light", "hafif", Kind::Plain),
    ("drizzle", "çisenti", Kind::Plain),
    ("heavy", "yoğun", Kind::Plain),
    ("strong", "şiddetli", Kind::Plain),
    // People about.
    ("robot", "robot", Kind::Plain),
    ("people", "insan", Kind::Plain),
    ("person", "insan", Kind::Who),
    ("human", "insan", Kind::Who),
    ("walker", "yaya", Kind::Plain),
    ("pedestrian", "yaya", Kind::Plain),
    ("crowd", "kalabalık", Kind::Plain),
    ("crowded", "kalabalık", Kind::Plain),
    ("busy", "kalabalık", Kind::Plain),
    ("packed", "kalabalık", Kind::Plain),
    ("empty", "boş", Kind::Plain),
    ("quiet", "sessiz", Kind::Plain),
    ("deserted", "ıssız", Kind::Plain),
    ("calm", "sakin", Kind::Plain),
    // Chasers.
    ("zombie", "zombiler", Kind::Plain),
    ("monster", "canavar", Kind::Plain),
    ("creature", "yaratık", Kind::Plain),
    ("enemy", "düşman", Kind::Plain),
    ("enemie", "düşman", Kind::Plain),
    ("police", "polis", Kind::Plain),
    ("cop", "polis", Kind::Plain),
    ("policeman", "polis", Kind::Plain),
    ("policemen", "polis", Kind::Plain),
    ("ghost", "hayalet", Kind::Plain),
    ("soldier", "asker", Kind::Plain),
    ("bandit", "haydut", Kind::Plain),
    ("thief", "haydut", Kind::Plain),
    ("thieve", "haydut", Kind::Plain),
    ("robber", "haydut", Kind::Plain),
    ("killer", "katil", Kind::Plain),
    ("chase", "kovalasın", Kind::Plain),
    ("chasing", "kovalasın", Kind::Plain),
    ("chased", "kovalasın", Kind::Plain),
    ("hunt", "kovalasın", Kind::Plain),
    ("hunted", "kovalasın", Kind::Plain),
    ("hunting", "kovalasın", Kind::Plain),
    ("attack", "saldırsın", Kind::Plain),
    // Cars.
    ("car", "araba", Kind::Plain),
    ("vehicle", "araç", Kind::Plain),
    ("traffic", "trafik", Kind::Plain),
    ("drive", "süreyim", Kind::Plain),
    ("driving", "süreyim", Kind::Plain),
    ("drift", "drift", Kind::Plain),
    ("neon", "neon", Kind::Plain),
    ("drifting", "drift", Kind::Plain),
    ("drifts", "drift", Kind::Plain),
    // Who plays.
    ("play", "oyna", Kind::As),
    ("playing", "oyna", Kind::As),
    ("character", "karakter", Kind::Plain),
    ("hero", "kahraman", Kind::Plain),
    ("control", "kontrol", Kind::Plain),
    ("explore", "gezeyim", Kind::Plain),
    ("wander", "dolaşayım", Kind::Plain),
    ("watch", "izle", Kind::Plain),
    ("watching", "izle", Kind::Plain),
    ("as", "", Kind::As),
    ("be", "", Kind::As),
    ("am", "", Kind::As),
    ("rabbit", "tavşan", Kind::Who),
    ("bunny", "tavşan", Kind::Who),
    ("hare", "tavşan", Kind::Who),
    ("dog", "köpek", Kind::Who),
    ("puppy", "köpek", Kind::Who),
    ("cat", "kedi", Kind::Who),
    ("kitten", "kedi", Kind::Who),
    ("horse", "at", Kind::Who),
    ("horses", "atlar", Kind::Who),
    ("wolf", "kurt", Kind::Who),
    ("wolves", "kurtlar", Kind::Who),
    ("skeleton", "iskelet", Kind::Who),
    ("knight", "şövalye", Kind::Who),
    ("pirate", "korsan", Kind::Who),
    ("ninja", "ninja", Kind::Who),
    ("animal", "hayvan", Kind::Plain),
    ("pet", "hayvan", Kind::Plain),
    // Goals.
    ("collect", "topla", Kind::Take),
    ("gather", "topla", Kind::Take),
    ("find", "bul", Kind::Take),
    ("take", "al", Kind::Take),
    ("taking", "al", Kind::Take),
    ("took", "al", Kind::Take),
    ("grab", "al", Kind::Take),
    ("get", "al", Kind::Take),
    ("pick", "al", Kind::Take),
    ("gem", "taş", Kind::Plain),
    ("stone", "taş", Kind::Plain),
    ("diamond", "elmas", Kind::Plain),
    ("gold", "altın", Kind::Plain),
    ("treasure", "hazine", Kind::Plain),
    ("jewel", "mücevher", Kind::Plain),
    ("coin", "coin", Kind::Plain),
    ("token", "jeton", Kind::Plain),
    ("food", "erzak", Kind::Plain),
    ("supplie", "erzak", Kind::Plain),
    ("star", "yıldız", Kind::Plain),
    ("fruit", "meyve", Kind::Plain),
    ("checkpoint", "checkpoint", Kind::Plain),
    ("flag", "bayrak", Kind::Plain),
    ("money", "para", Kind::Plain),
    ("minute", "dakika", Kind::Plain),
    ("min", "dakika", Kind::Plain),
    ("second", "saniye", Kind::Plain),
    ("sec", "saniye", Kind::Plain),
    ("life", "can", Kind::Plain),
    ("live", "can", Kind::Plain),
    ("heart", "can", Kind::Plain),
    ("caught", "yakalanmadan", Kind::Plain),
    ("touch", "dokunma", Kind::Plain),
    ("reach", "ulaş", Kind::Reach),
    ("reaching", "ulaş", Kind::Reach),
    ("arrive", "var", Kind::Reach),
    ("go", "git", Kind::Reach),
    ("goal", "hedef", Kind::Plain),
    ("target", "hedef", Kind::Plain),
    ("destination", "hedef", Kind::Plain),
    ("enter", "gir", Kind::Reach),
    ("survive", "hayatta", Kind::Plain),
    ("hold", "dayan", Kind::Plain),
    ("escape", "kaç", Kind::Plain),
    ("flee", "kaç", Kind::Plain),
    ("run", "kaç", Kind::Plain),
    ("race", "yarış", Kind::Plain),
    ("racing", "yarış", Kind::Plain),
    ("course", "parkur", Kind::Plain),
    ("short", "kısa", Kind::Plain),
    ("long", "uzun", Kind::Plain),
    ("easy", "kolay", Kind::Plain),
    ("simple", "basit", Kind::Plain),
    ("hard", "zor", Kind::Plain),
    ("difficult", "zor", Kind::Plain),
    ("win", "kazan", Kind::Plain),
    ("wins", "kazan", Kind::Plain),
    ("won", "kazan", Kind::Plain),
    ("lose", "kaybet", Kind::Plain),
    ("die", "öl", Kind::Plain),
    ("open", "açılsın", Kind::Plain),
    ("opens", "açılsın", Kind::Plain),
    ("unlock", "açılsın", Kind::Plain),
    ("unlocks", "açılsın", Kind::Plain),
    ("appear", "ortaya çıksın", Kind::Plain),
    ("appears", "ortaya çıksın", Kind::Plain),
    ("show", "görünsün", Kind::Plain),
    ("shows", "görünsün", Kind::Plain),
    ("extra", "", Kind::Drop),
    ("time", "süre", Kind::Plain),
    ("then", "sonra", Kind::Plain),
    ("afterwards", "sonra", Kind::Plain),
    ("when", "", Kind::When),
    ("once", "", Kind::When),
    ("after", "", Kind::When),
    ("if", "", Kind::When),
    ("soon", "", Kind::Drop),
    // Waiting, and things going away.
    ("later", "sonra", Kind::Plain),
    ("close", "kapan", Kind::Plain),
    ("closes", "kapan", Kind::Plain),
    ("shut", "kapan", Kind::Plain),
    ("shuts", "kapan", Kind::Plain),
    ("disappear", "kaybol", Kind::Plain),
    ("explode", "patla", Kind::Plain),
    ("explodes", "patla", Kind::Plain),
    ("blows", "patla", Kind::Plain),
    ("vanish", "kaybol", Kind::Plain),
    // Numbers of the game's own: points, gold, money, stars; and what changes them.
    ("every", "her", Kind::Plain),
    ("each", "her", Kind::Plain),
    ("point", "puan", Kind::Plain),
    ("score", "puan", Kind::Plain),
    ("star", "yıldız", Kind::Plain),
    ("knock", "devir", Kind::Plain),
    ("knocked", "devir", Kind::Plain),
    ("topple", "devir", Kind::Plain),
    ("earn", "kazan", Kind::Plain),
    // An empty field to build on.
    ("field", "çayır", Kind::Plain),
    ("meadow", "çayır", Kind::Plain),
    ("grassland", "çayır", Kind::Plain),
    // People to talk to, and doors that need a key.
    ("talk", "konuş", Kind::Plain),
    ("speak", "konuş", Kind::Plain),
    ("chat", "konuş", Kind::Plain),
    ("guard", "bekçi", Kind::Plain),
    ("watchman", "bekçi", Kind::Plain),
    ("merchant", "satıcı", Kind::Plain),
    ("seller", "satıcı", Kind::Plain),
    ("trader", "satıcı", Kind::Plain),
    ("shopkeeper", "satıcı", Kind::Plain),
    ("commander", "komutan", Kind::Plain),
    ("wizard", "büyücü", Kind::Plain),
    ("mage", "büyücü", Kind::Plain),
    ("villager", "köylü", Kind::Plain),
    ("farmer", "köylü", Kind::Plain),
    ("doctor", "doktor", Kind::Plain),
    ("elder", "yaşlı", Kind::Plain),
    ("need", "gerek", Kind::Plain),
    ("locked", "kilitli", Kind::Plain),
    ("with", "ile", Kind::Plain),
    // Things and places of stories.
    ("key", "anahtar", Kind::Thing),
    ("chest", "sandık", Kind::Thing),
    ("box", "sandık", Kind::Thing),
    ("crystal", "kristal", Kind::Thing),
    ("potion", "iksir", Kind::Thing),
    ("letter", "mektup", Kind::Thing),
    ("book", "kitap", Kind::Thing),
    ("bag", "çanta", Kind::Thing),
    ("backpack", "çanta", Kind::Thing),
    ("bomb", "bomba", Kind::Thing),
    ("radio", "telsiz", Kind::Thing),
    ("medicine", "ilaç", Kind::Thing),
    ("medkit", "ilaç", Kind::Thing),
    ("code", "şifre", Kind::Thing),
    ("password", "şifre", Kind::Thing),
    ("ball", "top", Kind::Plain),
    ("balls", "toplar", Kind::Plain),
    ("football", "top", Kind::Plain),
    ("crate", "kasa", Kind::Plain),
    ("crates", "kasalar", Kind::Plain),
    ("chain", "zincir", Kind::Plain),
    ("chains", "zincirler", Kind::Plain),
    ("hinged", "menteşeli", Kind::Plain),
    ("swinging", "menteşeli", Kind::Plain),
    ("door", "kapı", Kind::Thing),
    ("gate", "kapı", Kind::Thing),
    ("exit", "çıkış", Kind::Thing),
    ("tower", "kule", Kind::Thing),
    ("bridge", "köprü", Kind::Thing),
    ("castle", "kale", Kind::Thing),
    ("fortress", "kale", Kind::Thing),
    ("fort", "kale", Kind::Thing),
    ("shelter", "sığınak", Kind::Thing),
    ("bunker", "sığınak", Kind::Thing),
    ("harbour", "liman", Kind::Thing),
    ("harbor", "liman", Kind::Thing),
    ("port", "liman", Kind::Thing),
    ("station", "istasyon", Kind::Thing),
    ("square", "meydan", Kind::Thing),
    ("plaza", "meydan", Kind::Thing),
    ("temple", "tapınak", Kind::Thing),
    ("lantern", "fener", Kind::Thing),
    ("ring", "yüzük", Kind::Thing),
    ("crown", "taç", Kind::Thing),
    ("compass", "pusula", Kind::Thing),
    ("shield", "kalkan", Kind::Thing),
    ("hammer", "çekiç", Kind::Thing),
    ("ticket", "bilet", Kind::Thing),
    ("amulet", "tılsım", Kind::Thing),
    ("talisman", "tılsım", Kind::Thing),
    ("charm", "tılsım", Kind::Thing),
    ("medal", "madalya", Kind::Thing),
    ("trophy", "kupa", Kind::Thing),
    ("cup", "kupa", Kind::Thing),
    ("cave", "mağara", Kind::Thing),
    ("cavern", "mağara", Kind::Thing),
    ("farm", "çiftlik", Kind::Thing),
    ("barn", "çiftlik", Kind::Thing),
    ("factory", "fabrika", Kind::Thing),
    ("hospital", "hastane", Kind::Thing),
    ("school", "okul", Kind::Thing),
    ("mill", "değirmen", Kind::Thing),
    ("windmill", "değirmen", Kind::Thing),
    ("palace", "saray", Kind::Thing),
    ("graveyard", "mezarlık", Kind::Thing),
    ("cemetery", "mezarlık", Kind::Thing),
    ("tent", "çadır", Kind::Thing),
    // Flying and weapons.
    ("helicopter", "helikopter", Kind::Plain),
    ("chopper", "helikopter", Kind::Plain),
    ("fly", "uçayım", Kind::Plain),
    ("flying", "uçayım", Kind::Plain),
    ("plane", "uçak", Kind::Plain),
    ("airplane", "uçak", Kind::Plain),
    ("aeroplane", "uçak", Kind::Plain),
    ("gun", "silah", Kind::Plain),
    ("pistol", "tabanca", Kind::Plain),
    ("rifle", "tüfek", Kind::Plain),
    ("weapon", "silah", Kind::Plain),
    ("sword", "kılıç", Kind::Plain),
    ("knife", "bıçak", Kind::Plain),
    ("shoot", "ateş", Kind::Plain),
    ("save", "kaydet", Kind::Plain),
    ("saving", "kaydet", Kind::Plain),
    ("online", "online", Kind::Plain),
    ("multiplayer", "online", Kind::Plain),
    ("friend", "arkadaş", Kind::Plain),
    // How much, and not.
    ("many", "çok", Kind::Plain),
    ("lots", "çok", Kind::Plain),
    ("lot", "çok", Kind::Plain),
    ("plenty", "çok", Kind::Plain),
    ("full", "dolu", Kind::Plain),
    ("few", "az", Kind::Plain),
    ("little", "az", Kind::Plain),
    ("several", "birkaç", Kind::Plain),
    ("single", "tek", Kind::Plain),
    ("no", "yok", Kind::Plain),
    ("not", "yok", Kind::Plain),
    ("don't", "yok", Kind::Plain),
    ("dont", "yok", Kind::Plain),
    ("without", "yok", Kind::Plain),
    ("never", "yok", Kind::Plain),
    ("none", "yok", Kind::Plain),
    ("and", "ve", Kind::Plain),
    ("but", "ama", Kind::Plain),
    ("or", "veya", Kind::Plain),
    // Numbers.
    ("zero", "0", Kind::Plain),
    ("one", "1", Kind::Plain),
    ("two", "2", Kind::Plain),
    ("three", "3", Kind::Plain),
    ("four", "4", Kind::Plain),
    ("five", "5", Kind::Plain),
    ("six", "6", Kind::Plain),
    ("seven", "7", Kind::Plain),
    ("eight", "8", Kind::Plain),
    ("nine", "9", Kind::Plain),
    ("ten", "10", Kind::Plain),
    ("eleven", "11", Kind::Plain),
    ("twelve", "12", Kind::Plain),
    ("dozen", "12", Kind::Plain),
    ("thirteen", "13", Kind::Plain),
    ("fourteen", "14", Kind::Plain),
    ("fifteen", "15", Kind::Plain),
    ("sixteen", "16", Kind::Plain),
    ("seventeen", "17", Kind::Plain),
    ("eighteen", "18", Kind::Plain),
    ("nineteen", "19", Kind::Plain),
    ("twenty", "20", Kind::Plain),
    ("thirty", "30", Kind::Plain),
    ("forty", "40", Kind::Plain),
    ("fifty", "50", Kind::Plain),
    ("sixty", "60", Kind::Plain),
    ("hundred", "100", Kind::Plain),
    ("half", "", Kind::Drop),
];

/// English words said for nothing.
const EN_DROP: &[&str] = &[
    "a",
    "an",
    "the",
    "i",
    "me",
    "my",
    "mine",
    "we",
    "us",
    "our",
    "you",
    "your",
    "it",
    "its",
    "is",
    "are",
    "was",
    "were",
    "will",
    "would",
    "should",
    "shall",
    "can",
    "could",
    "may",
    "might",
    "must",
    "want",
    "wanna",
    "like",
    "love",
    "let",
    "let's",
    "lets",
    "please",
    "game",
    "level",
    "map",
    "of",
    "in",
    "on",
    "at",
    "to",
    "by",
    "for",
    "from",
    "into",
    "onto",
    "there",
    "here",
    "some",
    "any",
    "all",
    "this",
    "that",
    "these",
    "those",
    "have",
    "has",
    "had",
    "do",
    "does",
    "did",
    "make",
    "made",
    "where",
    "which",
    "who",
    "what",
    "around",
    "about",
    "up",
    "out",
    "away",
    "off",
    "over",
    "under",
    "through",
    "also",
    "too",
    "very",
    "really",
    "just",
    "so",
    "lot",
    "of",
    "more",
    "much",
    "while",
    "until",
    "before",
    "behind",
    "me",
    "him",
    "her",
    "them",
    "they",
    "he",
    "she",
    "i'm",
    "im",
    "i'd",
    "i'll",
    "able",
    "someone",
    "somebody",
    "down",
    "try",
    "keep",
    "start",
    "starts",
    "begin",
    "begins",
    "end",
    "ends",
    "set",
    "full",
    "being",
    "everything",
    "something",
    "thing",
    "things",
    "place",
    "places",
    "way",
    "using",
    "lights",
    "signs",
    "neonlit",
    "lit",
    "use",
    "inside",
    "outside",
    "near",
    "far",
    "big",
    "small",
    "new",
];

/// Ukrainian words by their beginning (Ukrainian changes a word's end): the beginning, what it
/// says in Turkish, its kind. Longer beginnings come first where two would both fit.
const UK: &[(&str, &str, Kind)] = &[
    // Rules told in words (see `describe::more_actions`).
    ("обвал", "çöksün", Kind::Plain),
    ("заваля", "çöksün", Kind::Plain),
    ("завали", "çöksün", Kind::Plain),
    ("зруйну", "çöksün", Kind::Plain),
    ("впаде", "çöksün", Kind::Plain),
    ("торкн", "dokun", Kind::Take),
    ("доторкн", "dokun", Kind::Take),
    ("вип", "iç", Kind::Take),
    ("прочита", "oku", Kind::Take),
    ("телепорт", "ışınlan", Kind::Plain),
    ("перенес", "ışınlan", Kind::Plain),
    ("отрима", "al", Kind::Plain),
    ("одерж", "al", Kind::Plain),
    ("настан", "olsun", Kind::Plain),
    ("стане", "olsun", Kind::Plain),
    ("швидш", "hızlan", Kind::Plain),
    ("пришвидш", "hızlan", Kind::Plain),
    ("повільн", "yavaşla", Kind::Plain),
    ("сповільн", "yavaşla", Kind::Plain),
    ("бігатиму", "", Kind::Drop),
    ("спійма", "yakalanırsam", Kind::Plain),
    ("впійма", "yakalanırsam", Kind::Plain),
    ("зловл", "yakalanırsam", Kind::Plain),
    ("втрач", "kaybet", Kind::Plain),
    ("одне", "bir", Kind::Plain),
    ("піде", "yağsın", Kind::Plain),
    ("пішов", "yağsın", Kind::Plain),
    ("прийд", "gelsin", Kind::Plain),
    ("з'яв", "gelsin", Kind::Plain),
    ("луг", "çayır", Kind::Plain),
    // Waiting, and things going away.
    ("зачин", "kapan", Kind::Plain),
    ("закри", "kapan", Kind::Plain),
    ("зник", "kaybol", Kind::Plain),
    ("вибух", "patla", Kind::Plain),
    // Numbers of the game's own.
    ("кожн", "her", Kind::Plain),
    ("очк", "puan", Kind::Plain),
    ("очок", "puan", Kind::Plain),
    ("бал", "puan", Kind::Plain),
    ("зірк", "yıldız", Kind::Plain),
    ("зірок", "yıldız", Kind::Plain),
    ("збив", "devir", Kind::Plain),
    ("збий", "devir", Kind::Plain),
    ("збит", "devir", Kind::Plain),
    ("набер", "ulaş", Kind::Plain),
    ("набра", "ulaş", Kind::Plain),
    ("отрима", "kazan", Kind::Plain),
    // People to talk to, and doors that need a key.
    ("потріб", "gerek", Kind::Plain),
    ("замкнен", "kilitli", Kind::Plain),
    ("поговор", "konuş", Kind::Plain),
    ("розмов", "konuş", Kind::Plain),
    ("охорон", "bekçi", Kind::Plain),
    ("вартов", "bekçi", Kind::Plain),
    ("торгов", "satıcı", Kind::Plain),
    ("продав", "satıcı", Kind::Plain),
    ("командир", "komutan", Kind::Plain),
    ("чарівник", "büyücü", Kind::Plain),
    ("селян", "köylü", Kind::Plain),
    ("лікар", "doktor", Kind::Plain),
    ("старост", "yaşlı", Kind::Plain),
    // Maps ("місто" a town, but "міст" a bridge).
    ("пагорб", "tepe", Kind::Plain),
    ("горб", "tepe", Kind::Plain),
    ("горист", "tepe", Kind::Plain),
    ("гора", "dağ", Kind::Plain),
    ("гори", "dağ", Kind::Plain),
    ("горах", "dağ", Kind::Plain),
    ("схил", "yokuş", Kind::Plain),
    ("руїн", "harabe", Kind::Plain),
    ("зруйнов", "yıkık", Kind::Plain),
    ("апокаліп", "kıyamet", Kind::Plain),
    ("постапокаліп", "kıyamet", Kind::Plain),
    ("війн", "savaş", Kind::Plain),
    ("місто", "şehir", Kind::Plain),
    ("міста", "şehir", Kind::Plain),
    ("місті", "şehir", Kind::Plain),
    ("містечк", "kasaba", Kind::Plain),
    ("вулиц", "sokak", Kind::Plain),
    ("район", "mahalle", Kind::Plain),
    ("квартал", "mahalle", Kind::Plain),
    ("сел", "köy", Kind::Plain),
    ("ліс", "orman", Kind::Plain),
    ("лісі", "orman", Kind::Plain),
    ("лісу", "orman", Kind::Plain),
    ("пляж", "sahil", Kind::Plain),
    ("пустел", "çöl", Kind::Plain),
    // Time and weather.
    ("нічн", "gece", Kind::Plain),
    ("ніч", "gece", Kind::Plain),
    ("вночі", "gece", Kind::Plain),
    ("вечір", "akşam", Kind::Plain),
    ("ввечері", "akşam", Kind::Plain),
    ("темн", "karanlık", Kind::Plain),
    ("вдень", "gündüz", Kind::Plain),
    ("денн", "gündüz", Kind::Plain),
    ("день", "gündüz", Kind::Plain),
    ("зранку", "sabah", Kind::Plain),
    ("ранок", "sabah", Kind::Plain),
    ("ранку", "sabah", Kind::Plain),
    ("опівдні", "öğle", Kind::Plain),
    ("дощ", "yağmur", Kind::Plain),
    ("злив", "sağanak", Kind::Plain),
    ("сніжн", "karlı", Kind::Plain),
    ("сніг", "kar", Kind::Plain),
    ("снігу", "kar", Kind::Plain),
    ("зим", "kış", Kind::Plain),
    ("хуртовин", "tipi", Kind::Plain),
    ("завірюх", "tipi", Kind::Plain),
    ("туман", "sis", Kind::Plain),
    ("гроз", "fırtına", Kind::Plain),
    ("шторм", "fırtına", Kind::Plain),
    ("сонячн", "güneş", Kind::Plain),
    ("ясн", "açık", Kind::Plain),
    ("легкий", "hafif", Kind::Plain),
    ("легкого", "hafif", Kind::Plain),
    ("слабк", "hafif", Kind::Plain),
    ("мряк", "çisenti", Kind::Plain),
    ("сильн", "şiddetli", Kind::Plain),
    ("рясн", "yoğun", Kind::Plain),
    ("густ", "yoğun", Kind::Plain),
    // People about.
    ("робот", "robot", Kind::Plain),
    ("людин", "insan", Kind::Who),
    ("людь", "insan", Kind::Plain),
    ("люди", "insan", Kind::Plain),
    ("людей", "insan", Kind::Plain),
    ("перехож", "yaya", Kind::Plain),
    ("натовп", "kalabalık", Kind::Plain),
    ("багатолюдн", "kalabalık", Kind::Plain),
    ("людн", "kalabalık", Kind::Plain),
    ("порожн", "boş", Kind::Plain),
    ("безлюдн", "ıssız", Kind::Plain),
    ("тих", "sessiz", Kind::Plain),
    ("спокійн", "sakin", Kind::Plain),
    // Chasers.
    ("зомбі", "zombiler", Kind::Plain),
    ("монстр", "canavar", Kind::Plain),
    ("чудовиськ", "canavar", Kind::Plain),
    ("істот", "yaratık", Kind::Plain),
    ("ворог", "düşman", Kind::Plain),
    ("поліц", "polis", Kind::Plain),
    ("копи", "polis", Kind::Plain),
    ("копів", "polis", Kind::Plain),
    ("привид", "hayalet", Kind::Plain),
    ("примар", "hayalet", Kind::Plain),
    ("солдат", "asker", Kind::Plain),
    ("військов", "asker", Kind::Plain),
    ("бандит", "haydut", Kind::Plain),
    ("розбійник", "haydut", Kind::Plain),
    ("злодій", "haydut", Kind::Plain),
    ("злодії", "haydut", Kind::Plain),
    ("грабіжник", "haydut", Kind::Plain),
    ("вбивц", "katil", Kind::Plain),
    ("переслід", "kovalasın", Kind::Plain),
    ("ганя", "kovalasın", Kind::Plain),
    ("женуть", "kovalasın", Kind::Plain),
    ("гнал", "kovalasın", Kind::Plain),
    ("полю", "kovalasın", Kind::Plain),
    ("напада", "saldırsın", Kind::Plain),
    // Cars.
    ("машин", "araba", Kind::Plain),
    ("автомобіл", "araba", Kind::Plain),
    ("дрифт", "drift", Kind::Plain),
    ("неон", "neon", Kind::Plain),
    ("авто", "araba", Kind::Plain),
    ("транспорт", "araç", Kind::Plain),
    ("трафік", "trafik", Kind::Plain),
    ("кермув", "süreyim", Kind::Plain),
    ("водит", "süreyim", Kind::Plain),
    ("керм", "süreyim", Kind::Plain),
    ("покататис", "süreyim", Kind::Plain),
    // Who plays.
    ("грати", "oyna", Kind::As),
    ("граю", "oyna", Kind::As),
    ("гратиму", "oyna", Kind::As),
    ("зіграти", "oyna", Kind::As),
    ("грав", "oyna", Kind::As),
    ("персонаж", "karakter", Kind::Plain),
    ("геро", "kahraman", Kind::Plain),
    ("керувати", "kontrol", Kind::Plain),
    ("гуляти", "gezeyim", Kind::Plain),
    ("досліджув", "gezeyim", Kind::Plain),
    ("дивитис", "izle", Kind::Plain),
    ("спостеріга", "izle", Kind::Plain),
    ("бути", "", Kind::As),
    ("буду", "", Kind::As),
    ("за", "", Kind::As),
    ("як", "", Kind::As),
    ("кролик", "tavşan", Kind::Who),
    ("скелет", "iskelet", Kind::Who),
    ("лицар", "şövalye", Kind::Who),
    ("пірат", "korsan", Kind::Who),
    ("ніндзя", "ninja", Kind::Who),
    ("кроля", "tavşan", Kind::Who),
    ("заєць", "tavşan", Kind::Who),
    ("зайц", "tavşan", Kind::Who),
    ("зайчик", "tavşan", Kind::Who),
    ("собак", "köpek", Kind::Who),
    ("пес", "köpek", Kind::Who),
    ("м'яч", "top", Kind::Plain),
    ("мяч", "top", Kind::Plain),
    ("м'ячі", "toplar", Kind::Plain),
    ("м'ячів", "toplar", Kind::Plain),
    ("ящик", "kasa", Kind::Plain),
    ("ящики", "kasalar", Kind::Plain),
    ("ящиків", "kasalar", Kind::Plain),
    ("ланцюг", "zincir", Kind::Plain),
    ("ланцюги", "zincirler", Kind::Plain),
    ("кінь", "at", Kind::Who),
    ("коні", "atlar", Kind::Who),
    ("коня", "at", Kind::Who),
    ("вовк", "kurt", Kind::Who),
    ("вовки", "kurtlar", Kind::Who),
    ("вовка", "kurt", Kind::Who),
    ("песик", "köpek", Kind::Who),
    ("цуцен", "köpek", Kind::Who),
    ("кіт", "kedi", Kind::Who),
    ("кота", "kedi", Kind::Who),
    ("котом", "kedi", Kind::Who),
    ("коти", "kedi", Kind::Who),
    ("котів", "kedi", Kind::Who),
    ("котик", "kedi", Kind::Who),
    ("кішк", "kedi", Kind::Who),
    ("кошен", "kedi", Kind::Who),
    ("тварин", "hayvan", Kind::Plain),
    // Goals.
    ("зібрати", "topla", Kind::Take),
    ("збери", "topla", Kind::Take),
    ("зберу", "topla", Kind::Take),
    ("збира", "topla", Kind::Take),
    ("знайти", "bul", Kind::Take),
    ("знайди", "bul", Kind::Take),
    ("знайду", "bul", Kind::Take),
    ("знайде", "bul", Kind::Take),
    ("знаход", "bul", Kind::Take),
    ("взяти", "al", Kind::Take),
    ("візьми", "al", Kind::Take),
    ("візьму", "al", Kind::Take),
    ("візьмеш", "al", Kind::Take),
    ("бере", "al", Kind::Take),
    ("підібра", "al", Kind::Take),
    ("підбер", "al", Kind::Take),
    ("камін", "taş", Kind::Plain),
    ("камен", "taş", Kind::Plain),
    ("камінц", "taş", Kind::Plain),
    ("самоцвіт", "taş", Kind::Plain),
    ("діамант", "elmas", Kind::Plain),
    ("алмаз", "elmas", Kind::Plain),
    ("золот", "altın", Kind::Plain),
    ("скарб", "hazine", Kind::Plain),
    ("коштовн", "mücevher", Kind::Plain),
    ("монет", "coin", Kind::Plain),
    ("жетон", "jeton", Kind::Plain),
    ("їж", "erzak", Kind::Plain),
    ("припас", "erzak", Kind::Plain),
    ("зір", "yıldız", Kind::Plain),
    ("зірк", "yıldız", Kind::Plain),
    ("фрукт", "meyve", Kind::Plain),
    ("чекпоінт", "checkpoint", Kind::Plain),
    ("прапор", "bayrak", Kind::Plain),
    ("гроші", "para", Kind::Plain),
    ("грошей", "para", Kind::Plain),
    ("хвилин", "dakika", Kind::Plain),
    ("хв", "dakika", Kind::Plain),
    ("секунд", "saniye", Kind::Plain),
    ("сек", "saniye", Kind::Plain),
    ("житт", "can", Kind::Plain),
    ("серц", "can", Kind::Plain),
    ("впіймал", "yakalanmadan", Kind::Plain),
    ("спіймал", "yakalanmadan", Kind::Plain),
    ("дістатис", "ulaş", Kind::Reach),
    ("дістанус", "ulaş", Kind::Reach),
    ("дістань", "ulaş", Kind::Reach),
    ("дійти", "ulaş", Kind::Reach),
    ("дійду", "ulaş", Kind::Reach),
    ("дійди", "ulaş", Kind::Reach),
    ("добратис", "ulaş", Kind::Reach),
    ("доберус", "ulaş", Kind::Reach),
    ("дібратис", "ulaş", Kind::Reach),
    ("прийти", "var", Kind::Reach),
    ("прийду", "var", Kind::Reach),
    ("йти", "git", Kind::Reach),
    ("іди", "git", Kind::Reach),
    ("піти", "git", Kind::Reach),
    ("піду", "git", Kind::Reach),
    ("ввійти", "gir", Kind::Reach),
    ("увійти", "gir", Kind::Reach),
    ("зайти", "gir", Kind::Reach),
    ("ціль", "hedef", Kind::Plain),
    ("цілі", "hedef", Kind::Plain),
    ("мет", "hedef", Kind::Plain),
    ("мета", "hedef", Kind::Plain),
    ("мету", "hedef", Kind::Plain),
    ("мети", "hedef", Kind::Plain),
    ("вижит", "hayatta", Kind::Plain),
    ("протрима", "dayan", Kind::Plain),
    ("втек", "kaç", Kind::Plain),
    ("тікати", "kaç", Kind::Plain),
    ("тікай", "kaç", Kind::Plain),
    ("утек", "kaç", Kind::Plain),
    ("перегон", "yarış", Kind::Plain),
    ("гонк", "yarış", Kind::Plain),
    ("гонц", "yarış", Kind::Plain),
    ("траса", "parkur", Kind::Plain),
    ("коротк", "kısa", Kind::Plain),
    ("довг", "uzun", Kind::Plain),
    ("легко", "kolay", Kind::Plain),
    ("легка", "kolay", Kind::Plain),
    ("прост", "basit", Kind::Plain),
    ("важк", "zor", Kind::Plain),
    ("складн", "zor", Kind::Plain),
    ("перемог", "kazan", Kind::Plain),
    ("виграт", "kazan", Kind::Plain),
    ("виграш", "kazan", Kind::Plain),
    ("виграю", "kazan", Kind::Plain),
    ("програ", "kaybet", Kind::Plain),
    ("помер", "öl", Kind::Plain),
    ("гину", "öl", Kind::Plain),
    ("відчин", "açılsın", Kind::Plain),
    ("відкри", "açılsın", Kind::Plain),
    ("з'яв", "ortaya çıksın", Kind::Plain),
    ("зʼяв", "ortaya çıksın", Kind::Plain),
    ("зяв", "ortaya çıksın", Kind::Plain),
    ("час", "süre", Kind::Plain),
    ("потім", "sonra", Kind::Plain),
    ("тоді", "sonra", Kind::Plain),
    ("далі", "sonra", Kind::Plain),
    ("коли", "", Kind::When),
    ("щойно", "", Kind::When),
    ("після", "", Kind::When),
    ("якщо", "", Kind::When),
    // Things and places of stories.
    ("ключ", "anahtar", Kind::Thing),
    ("скрин", "sandık", Kind::Thing),
    ("сундук", "sandık", Kind::Thing),
    ("ящик", "sandık", Kind::Thing),
    ("кристал", "kristal", Kind::Thing),
    ("зілл", "iksir", Kind::Thing),
    ("лист", "mektup", Kind::Thing),
    ("книг", "kitap", Kind::Thing),
    ("книж", "kitap", Kind::Thing),
    ("сумк", "çanta", Kind::Thing),
    ("рюкзак", "çanta", Kind::Thing),
    ("бомб", "bomba", Kind::Thing),
    ("раці", "telsiz", Kind::Thing),
    ("рація", "telsiz", Kind::Thing),
    ("радіо", "telsiz", Kind::Thing),
    ("лік", "ilaç", Kind::Thing),
    ("аптечк", "ilaç", Kind::Thing),
    ("код", "şifre", Kind::Thing),
    ("пароль", "şifre", Kind::Thing),
    ("двер", "kapı", Kind::Thing),
    ("ворот", "kapı", Kind::Thing),
    ("вихід", "çıkış", Kind::Thing),
    ("виход", "çıkış", Kind::Thing),
    ("веж", "kule", Kind::Thing),
    ("башт", "kule", Kind::Thing),
    ("міст", "köprü", Kind::Thing),
    ("мост", "köprü", Kind::Thing),
    ("замок", "kale", Kind::Thing),
    ("замку", "kale", Kind::Thing),
    ("фортец", "kale", Kind::Thing),
    ("сховищ", "sığınak", Kind::Thing),
    ("укритт", "sığınak", Kind::Thing),
    ("бункер", "sığınak", Kind::Thing),
    ("порт", "liman", Kind::Thing),
    ("пристан", "liman", Kind::Thing),
    ("гаван", "liman", Kind::Thing),
    ("станці", "istasyon", Kind::Thing),
    ("вокзал", "istasyon", Kind::Thing),
    ("площ", "meydan", Kind::Thing),
    ("майдан", "meydan", Kind::Thing),
    ("храм", "tapınak", Kind::Thing),
    ("ліхтар", "fener", Kind::Thing),
    ("перстен", "yüzük", Kind::Thing),
    ("каблучк", "yüzük", Kind::Thing),
    ("корон", "taç", Kind::Thing),
    ("компас", "pusula", Kind::Thing),
    ("щит", "kalkan", Kind::Thing),
    ("молот", "çekiç", Kind::Thing),
    ("квит", "bilet", Kind::Thing),
    ("амулет", "tılsım", Kind::Thing),
    ("оберіг", "tılsım", Kind::Thing),
    ("оберег", "tılsım", Kind::Thing),
    ("медал", "madalya", Kind::Thing),
    ("кубок", "kupa", Kind::Thing),
    ("кубк", "kupa", Kind::Thing),
    ("печер", "mağara", Kind::Thing),
    ("криниц", "kuyu", Kind::Thing),
    ("колодяз", "kuyu", Kind::Thing),
    ("колодец", "kuyu", Kind::Thing),
    ("ферм", "çiftlik", Kind::Thing),
    ("завод", "fabrika", Kind::Thing),
    ("фабрик", "fabrika", Kind::Thing),
    ("лікарн", "hastane", Kind::Thing),
    ("школ", "okul", Kind::Thing),
    ("шкіл", "okul", Kind::Thing),
    ("млин", "değirmen", Kind::Thing),
    ("палац", "saray", Kind::Thing),
    ("кладовищ", "mezarlık", Kind::Thing),
    ("цвинтар", "mezarlık", Kind::Thing),
    ("намет", "çadır", Kind::Thing),
    // Flying and weapons.
    ("гелікоптер", "helikopter", Kind::Plain),
    ("вертоліт", "helikopter", Kind::Plain),
    ("вертольот", "helikopter", Kind::Plain),
    ("літак", "uçak", Kind::Plain),
    ("літат", "uçayım", Kind::Plain),
    ("полеті", "uçayım", Kind::Plain),
    ("летіт", "uçayım", Kind::Plain),
    ("зброя", "silah", Kind::Plain),
    ("зброю", "silah", Kind::Plain),
    ("пістолет", "tabanca", Kind::Plain),
    ("рушниц", "tüfek", Kind::Plain),
    ("гвинтівк", "tüfek", Kind::Plain),
    ("меч", "kılıç", Kind::Plain),
    ("ніж", "bıçak", Kind::Plain),
    ("стріля", "ateş", Kind::Plain),
    ("зберег", "kaydet", Kind::Plain),
    ("збереж", "kaydet", Kind::Plain),
    ("онлайн", "online", Kind::Plain),
    ("мультиплеєр", "online", Kind::Plain),
    ("друз", "arkadaş", Kind::Plain),
    // How much, and not.
    ("багато", "çok", Kind::Plain),
    ("безліч", "çok", Kind::Plain),
    ("купа", "çok", Kind::Plain),
    ("повно", "dolu", Kind::Plain),
    ("мало", "az", Kind::Plain),
    ("трохи", "az", Kind::Plain),
    ("кілька", "birkaç", Kind::Plain),
    ("декілька", "birkaç", Kind::Plain),
    ("без", "yok", Kind::Plain),
    ("не", "yok", Kind::Plain),
    ("ні", "yok", Kind::Plain),
    ("немає", "yok", Kind::Plain),
    ("нема", "yok", Kind::Plain),
    ("жодн", "yok", Kind::Plain),
    ("і", "ve", Kind::Plain),
    ("й", "ve", Kind::Plain),
    ("та", "ve", Kind::Plain),
    ("але", "ama", Kind::Plain),
    ("або", "veya", Kind::Plain),
    ("чи", "veya", Kind::Plain),
];

/// Ukrainian words that must be the whole word (short ones, or ones whose beginning other words
/// share), checked before `UK`.
const UK_EXACT: &[(&str, &str, Kind)] = &[
    ("прийдуть", "gelsin", Kind::Plain),
    ("прийде", "gelsin", Kind::Plain),
    ("через", "sonra", Kind::Plain),
    ("поле", "çayır", Kind::Plain),
    ("полі", "çayır", Kind::Plain),
    ("галявина", "çayır", Kind::Plain),
    ("галявині", "çayır", Kind::Plain),
    ("один", "1", Kind::Plain),
    ("одна", "1", Kind::Plain),
    ("одне", "1", Kind::Plain),
    ("одну", "1", Kind::Plain),
    ("одного", "1", Kind::Plain),
    ("одним", "1", Kind::Plain),
    ("два", "2", Kind::Plain),
    ("дві", "2", Kind::Plain),
    ("двох", "2", Kind::Plain),
    ("три", "3", Kind::Plain),
    ("трьох", "3", Kind::Plain),
    ("чотири", "4", Kind::Plain),
    ("чотирьох", "4", Kind::Plain),
    ("п'ять", "5", Kind::Plain),
    ("пʼять", "5", Kind::Plain),
    ("пять", "5", Kind::Plain),
    ("п'яти", "5", Kind::Plain),
    ("шість", "6", Kind::Plain),
    ("шести", "6", Kind::Plain),
    ("сім", "7", Kind::Plain),
    ("семи", "7", Kind::Plain),
    ("вісім", "8", Kind::Plain),
    ("восьми", "8", Kind::Plain),
    ("дев'ять", "9", Kind::Plain),
    ("девʼять", "9", Kind::Plain),
    ("девять", "9", Kind::Plain),
    ("десять", "10", Kind::Plain),
    ("десяти", "10", Kind::Plain),
    ("одинадцять", "11", Kind::Plain),
    ("дванадцять", "12", Kind::Plain),
    ("тринадцять", "13", Kind::Plain),
    ("чотирнадцять", "14", Kind::Plain),
    ("п'ятнадцять", "15", Kind::Plain),
    ("пʼятнадцять", "15", Kind::Plain),
    ("шістнадцять", "16", Kind::Plain),
    ("сімнадцять", "17", Kind::Plain),
    ("вісімнадцять", "18", Kind::Plain),
    ("дев'ятнадцять", "19", Kind::Plain),
    ("двадцять", "20", Kind::Plain),
    ("двадцяти", "20", Kind::Plain),
    ("тридцять", "30", Kind::Plain),
    ("сорок", "40", Kind::Plain),
    ("п'ятдесят", "50", Kind::Plain),
    ("пʼятдесят", "50", Kind::Plain),
    ("шістдесят", "60", Kind::Plain),
    ("сто", "100", Kind::Plain),
    ("я", "", Kind::Drop),
    ("мене", "", Kind::Drop),
    ("мені", "", Kind::Drop),
    ("мною", "", Kind::Drop),
    ("тобою", "", Kind::Drop),
    ("мій", "", Kind::Drop),
    ("моя", "", Kind::Drop),
    ("моє", "", Kind::Drop),
    ("мої", "", Kind::Drop),
    ("ми", "", Kind::Drop),
    ("нас", "", Kind::Drop),
    ("ти", "", Kind::Drop),
    ("він", "", Kind::Drop),
    ("вона", "", Kind::Drop),
    ("вони", "", Kind::Drop),
    ("їх", "", Kind::Drop),
    ("в", "", Kind::Drop),
    ("у", "", Kind::Drop),
    ("на", "", Kind::Drop),
    ("до", "", Kind::Drop),
    ("з", "", Kind::Drop),
    ("із", "", Kind::Drop),
    ("під", "", Kind::Drop),
    ("вивіск", "", Kind::Drop),
    ("зі", "", Kind::Drop),
    ("по", "", Kind::Drop),
    ("про", "", Kind::Drop),
    ("для", "", Kind::Drop),
    ("щоб", "", Kind::Drop),
    ("що", "", Kind::Drop),
    ("це", "", Kind::Drop),
    ("той", "", Kind::Drop),
    ("ця", "", Kind::Drop),
    ("цей", "", Kind::Drop),
    ("хочу", "", Kind::Drop),
    ("хочеться", "", Kind::Drop),
    ("нехай", "", Kind::Drop),
    ("хай", "", Kind::Drop),
    ("будь", "", Kind::Drop),
    ("ласка", "", Kind::Drop),
    ("гра", "", Kind::Drop),
    ("гру", "", Kind::Drop),
    ("грі", "", Kind::Drop),
    ("гри", "", Kind::Drop),
    ("є", "", Kind::Drop),
    ("буде", "", Kind::Drop),
    ("будуть", "", Kind::Drop),
    ("мають", "", Kind::Drop),
    ("має", "", Kind::Drop),
    ("треба", "", Kind::Drop),
    ("потрібно", "gerek", Kind::Plain),
    ("всі", "", Kind::Drop),
    ("усі", "", Kind::Drop),
    ("все", "", Kind::Drop),
    ("всіх", "", Kind::Drop),
    ("усіх", "", Kind::Drop),
    ("кожен", "", Kind::Drop),
    ("тут", "", Kind::Drop),
    ("там", "", Kind::Drop),
    ("де", "", Kind::Drop),
    ("ще", "", Kind::Drop),
    ("дуже", "", Kind::Drop),
    ("тільки", "", Kind::Drop),
    ("лише", "", Kind::Drop),
    ("аби", "", Kind::Drop),
    ("того", "", Kind::Drop),
    ("свій", "", Kind::Drop),
    ("своє", "", Kind::Drop),
    ("цьому", "", Kind::Drop),
    ("собі", "", Kind::Drop),
    ("себе", "", Kind::Drop),
    ("щоразу", "", Kind::Drop),
    ("штук", "", Kind::Drop),
    ("штуки", "", Kind::Drop),
];

fn en_word(w: &str) -> Option<(String, Kind)> {
    let find = |w: &str| {
        EN.iter()
            .find(|(k, _, _)| *k == w)
            .map(|(_, t, kind)| (t.to_string(), *kind))
    };
    if EN_DROP.contains(&w) {
        return Some((String::new(), Kind::Drop));
    }
    find(w)
        .or_else(|| w.strip_suffix("ies").and_then(|s| find(&format!("{s}y"))))
        .or_else(|| w.strip_suffix("es").and_then(find))
        .or_else(|| w.strip_suffix('s').and_then(find))
        .or_else(|| w.strip_suffix("ing").and_then(find))
        .or_else(|| w.strip_suffix("ed").and_then(find))
        .or_else(|| w.strip_suffix("'s").and_then(find))
}

fn uk_word(w: &str) -> Option<(String, Kind)> {
    let w = w.replace(['’', 'ʼ', '`'], "'");
    if let Some((_, t, k)) = UK_EXACT.iter().find(|(k, _, _)| *k == w) {
        return Some((t.to_string(), *k));
    }
    // Little words ("за", "як", "не", "і") are whole words only.
    const WHOLE: &[&str] = &[
        "за", "під", "як", "не", "ні", "і", "й", "та", "чи", "без", "або", "але", "час", "пес",
        "кіт", "меч", "ніж", "мет", "лік", "код", "хв", "сек", "зір", "їж", "тих",
    ];
    UK.iter()
        .filter(|(k, _, _)| {
            if WHOLE.contains(k) {
                w == *k
            } else {
                w.starts_with(k)
            }
        })
        .max_by_key(|(k, _, _)| k.chars().count())
        .map(|(_, t, k)| (t.to_string(), *k))
}

/// A description in English or Ukrainian, said again in the plain Turkish `describe` reads.
pub fn to_turkish(text: &str, lang: Lang) -> String {
    if lang == Lang::Tr {
        return text.to_string();
    }
    // Words and what lies between them.
    let mut toks: Vec<Tok> = Vec::new();
    let mut cur = String::new();
    let mut gap = String::new();
    let word_char = |c: char| c.is_alphanumeric() || "'’ʼ".contains(c);
    let flush_word = |cur: &mut String, toks: &mut Vec<Tok>| {
        if cur.is_empty() {
            return;
        }
        let raw = cur
            .to_lowercase()
            .trim_matches(['\'', '’', 'ʼ'])
            .to_string();
        let found = if raw.chars().all(|c| c.is_ascii_digit()) {
            Some((raw.clone(), Kind::Plain))
        } else if lang == Lang::En {
            en_word(&raw)
        } else {
            uk_word(&raw)
        };
        let (tr, kind) = match found {
            Some((t, k)) => (t.split_whitespace().map(str::to_string).collect(), k),
            None => (vec![format!("{UNKNOWN}{raw}")], Kind::Plain),
        };
        toks.push(Tok {
            gap: false,
            raw,
            tr,
            kind,
        });
        cur.clear();
    };
    for c in text.chars() {
        if word_char(c) {
            if !gap.is_empty() {
                toks.push(Tok {
                    gap: true,
                    raw: std::mem::take(&mut gap),
                    tr: Vec::new(),
                    kind: Kind::Plain,
                });
            }
            cur.push(c);
        } else {
            flush_word(&mut cur, &mut toks);
            gap.push(c);
        }
    }
    flush_word(&mut cur, &mut toks);
    if !gap.is_empty() {
        toks.push(Tok {
            gap: true,
            raw: gap,
            tr: Vec::new(),
            kind: Kind::Plain,
        });
    }
    // "get to", "go to": reaching ("get" alone is taking).
    for i in 0..toks.len() {
        if lang == Lang::En && toks[i].raw == "get" {
            let to = (i + 1..toks.len()).find(|&j| !toks[j].gap);
            if to.is_some_and(|j| toks[j].raw == "to") {
                toks[i].tr = vec!["ulaş".into()];
                toks[i].kind = Kind::Reach;
            }
        }
    }
    // A part of a sentence ends at punctuation (as the Turkish reader's parts do).
    let ends = |t: &Tok| t.gap && t.raw.chars().any(|c| ",.;:!?\n".contains(c));
    let n = toks.len();
    let next_word = |from: usize, toks: &[Tok]| {
        (from..toks.len())
            .take_while(|&j| !ends(&toks[j]))
            .find(|&j| !toks[j].gap && toks[j].kind != Kind::Drop)
    };
    // "as a rabbit", "play the dog", "за кролика", "граю котом": the one played, then "olarak".
    for i in 0..n {
        if toks[i].gap || toks[i].kind != Kind::Who {
            continue;
        }
        let before = (0..i)
            .rev()
            .take_while(|&j| !ends(&toks[j]))
            .find(|&j| !toks[j].gap && toks[j].kind != Kind::Drop);
        let instrumental = lang == Lang::Uk
            && (toks[i].raw.ends_with("ом") || toks[i].raw.ends_with("ою"))
            && before.is_some_and(|b| toks[b].kind == Kind::As);
        if before.is_some_and(|b| toks[b].kind == Kind::As) || instrumental {
            if let Some(b) = before
                && !["play", "playing"].contains(&toks[b].raw.as_str())
                && toks[b].kind == Kind::As
            {
                toks[b].tr.clear();
            }
            toks[i].tr.push("olarak".into());
        }
    }
    // "after 3 seconds": a wait ("3 saniye sonra"), not a "when".
    for i in 0..n {
        if toks[i].gap || !["after", "після"].contains(&toks[i].raw.as_str()) {
            continue;
        }
        let next: Vec<usize> = (i + 1..n).filter(|&j| !toks[j].gap).take(2).collect();
        if let [num, unit] = next[..]
            && toks[num].raw.chars().all(|c| c.is_ascii_digit())
            && toks[unit]
                .tr
                .first()
                .is_some_and(|t| t == "saniye" || t == "dakika")
        {
            toks[i].kind = Kind::Plain;
            toks[i].tr.clear();
            toks[unit].tr.push("sonra".into());
        }
    }
    // "when I take the key": the thing, then the verb with "-ınca" ("anahtar alınca").
    for i in 0..n {
        if toks[i].gap || toks[i].kind != Kind::When {
            continue;
        }
        let in_part: Vec<usize> = (i + 1..n)
            .take_while(|&j| !ends(&toks[j]) && toks[j].tr.first().is_none_or(|t| t != "sonra"))
            .filter(|&j| !toks[j].gap)
            .collect();
        let verb = in_part
            .iter()
            .copied()
            .find(|&j| matches!(toks[j].kind, Kind::Take | Kind::Reach))
            // "when I open the chest", "when I touch the door": doing it to the thing.
            .or_else(|| {
                in_part.iter().copied().find(|&j| {
                    ["open", "opens", "touch", "touches", "hit", "kick", "push"]
                        .contains(&toks[j].raw.as_str())
                        || toks[j].raw.starts_with("відкри")
                        || toks[j].tr.first().is_some_and(|t| t == "açılsın")
                })
            });
        // "if I get caught": when a chaser catches the character.
        if let Some(&c) = in_part.iter().find(|&&j| {
            ["caught", "catch", "catches"].contains(&toks[j].raw.as_str())
                || toks[j].tr.first().is_some_and(|t| t == "yakalanırsam")
        }) {
            toks[i].tr = vec!["yakalanırsam".into()];
            toks[c].tr.clear();
            toks[c].kind = Kind::Drop;
            continue;
        }
        // "when I collect 2 gems", "after the first gem is taken": how many, then the gems, then the
        // verb ("2 taş toplayınca").
        let gem = in_part.iter().copied().find(|&j| {
            toks[j]
                .tr
                .first()
                .is_some_and(|t| ["taş", "altın", "elmas", "mücevher"].contains(&t.as_str()))
        });
        if let (Some(v), Some(g)) = (verb.filter(|&v| toks[v].kind == Kind::Take), gem)
            && !in_part
                .iter()
                .any(|&j| j < g.max(v) && toks[j].kind == Kind::Thing)
        {
            let mut told = Vec::new();
            for &j in in_part.iter().filter(|&&j| j < g && j != v) {
                match toks[j].raw.as_str() {
                    "all" | "усі" | "всі" => told.push("bütün".to_string()),
                    "first" | "перший" | "першого" => told.push("ilk".into()),
                    "every" | "each" | "кожен" | "кожного" => told.push("her".into()),
                    _ if toks[j].kind != Kind::Drop => told.append(&mut toks[j].tr),
                    _ => {}
                }
            }
            // One of its own ("when I find the diamond") is a thing, below.
            if !told.is_empty() || toks[g].tr[0] == "taş" {
                told.push(toks[g].tr[0].clone());
                told.push("toplayınca".into());
                for &j in in_part.iter().filter(|&&j| j <= g.max(v)) {
                    toks[j].tr.clear();
                    toks[j].kind = Kind::Drop;
                }
                toks[i].tr = told;
                continue;
            }
        }
        // The first thing told ("when I find the treasure": a treasure is one of its own).
        let thing = in_part.iter().copied().find(|&j| {
            toks[j].kind == Kind::Thing
                || toks[j]
                    .tr
                    .first()
                    .is_some_and(|t| ["hazine", "elmas", "mücevher"].contains(&t.as_str()))
        });
        if let (Some(v), Some(t)) = (verb, thing) {
            let when = if toks[v].kind == Kind::Reach {
                "ulaşınca"
            } else {
                "alınca"
            };
            toks[i].tr = vec![toks[t].tr[0].clone(), when.into()];
            toks[v].tr.clear();
            toks[t].tr.clear();
            toks[t].kind = Kind::Drop;
            toks[v].kind = Kind::Drop;
        }
    }
    // "find the key", "go to the castle": the thing first, as Turkish says it.
    for i in 0..n {
        if toks[i].gap || !matches!(toks[i].kind, Kind::Take | Kind::Reach) {
            continue;
        }
        if let Some(j) = next_word(i + 1, &toks)
            && toks[j].kind == Kind::Thing
        {
            // "reach the door to win": what follows in the part happens then ("kapıya ulaşınca").
            let then = (j + 1..n).take_while(|&k| !ends(&toks[k])).any(|k| {
                toks[k].tr.first().is_some_and(|t| {
                    [
                        "kazan",
                        "kaybet",
                        "açılsın",
                        "kovalasın",
                        "ortaya",
                        "görünsün",
                    ]
                    .contains(&t.as_str())
                })
            });
            let verb = if then {
                vec![
                    if toks[i].kind == Kind::Reach {
                        "ulaşınca"
                    } else {
                        "alınca"
                    }
                    .to_string(),
                ]
            } else {
                std::mem::take(&mut toks[i].tr)
            };
            let thing = std::mem::take(&mut toks[j].tr);
            toks[i].tr = thing;
            toks[j].tr = verb;
        }
    }
    let mut out = String::new();
    for t in &toks {
        if t.gap {
            out += &t.raw;
        } else {
            out += &t.tr.join(" ");
        }
    }
    // Words said for nothing leave their spaces behind.
    out.split(' ')
        .filter(|w| !w.is_empty())
        .collect::<Vec<_>>()
        .join(" ")
        .replace(" ,", ",")
}

/// A thing's name as said in a language (the names are Turkish inside the engine).
pub fn thing_name(name: &str, lang: Lang) -> String {
    const NAMES: &[(&str, &str, &str)] = &[
        ("anahtar", "key", "ключ"),
        ("hazine", "treasure", "скарб"),
        ("altın", "gold", "золото"),
        ("elmas", "diamond", "діамант"),
        ("para", "money", "гроші"),
        ("harita", "map", "мапа"),
        ("sandık", "chest", "скриня"),
        ("kristal", "crystal", "кристал"),
        ("iksir", "potion", "зілля"),
        ("mektup", "letter", "лист"),
        ("kitap", "book", "книга"),
        ("çanta", "bag", "сумка"),
        ("bomba", "bomb", "бомба"),
        ("telsiz", "radio", "рація"),
        ("ilaç", "medicine", "ліки"),
        ("şifre", "code", "код"),
        ("kapı", "door", "двері"),
        ("çıkış", "exit", "вихід"),
        ("kule", "tower", "вежа"),
        ("köprü", "bridge", "міст"),
        ("kale", "castle", "замок"),
        ("sığınak", "shelter", "сховище"),
        ("liman", "harbour", "порт"),
        ("istasyon", "station", "станція"),
        ("meydan", "square", "площа"),
        ("tapınak", "temple", "храм"),
        ("fener", "lantern", "ліхтар"),
        ("yüzük", "ring", "перстень"),
        ("taç", "crown", "корона"),
        ("pusula", "compass", "компас"),
        ("kalkan", "shield", "щит"),
        ("çekiç", "hammer", "молоток"),
        ("bilet", "ticket", "квиток"),
        ("tılsım", "amulet", "амулет"),
        ("madalya", "medal", "медаль"),
        ("kupa", "trophy", "кубок"),
        ("mağara", "cave", "печера"),
        ("kuyu", "well", "криниця"),
        ("çiftlik", "farm", "ферма"),
        ("fabrika", "factory", "фабрика"),
        ("hastane", "hospital", "лікарня"),
        ("okul", "school", "школа"),
        ("değirmen", "mill", "млин"),
        ("saray", "palace", "палац"),
        ("mezarlık", "graveyard", "кладовище"),
        ("çadır", "tent", "намет"),
        ("tavşan", "rabbit", "кролик"),
        ("iskelet", "skeleton", "скелет"),
        ("şövalye", "knight", "лицар"),
        ("korsan", "pirate", "пірат"),
        ("ninja", "ninja", "ніндзя"),
        ("köpek", "dog", "собака"),
        ("kedi", "cat", "кіт"),
        ("at", "horse", "кінь"),
        ("kurt", "wolf", "вовк"),
        ("insan", "person", "людина"),
        ("bekçi", "guard", "охоронець"),
        ("satıcı", "merchant", "торговець"),
        ("komutan", "commander", "командир"),
        ("büyücü", "wizard", "чарівник"),
        ("köylü", "villager", "селянин"),
        ("doktor", "doctor", "лікар"),
        ("yaşlı", "elder", "старець"),
        ("puan", "points", "очки"),
        ("altın", "gold", "золото"),
        ("para", "money", "гроші"),
        ("yıldız", "stars", "зірки"),
    ];
    match NAMES.iter().find(|n| n.0 == name) {
        Some((tr, en, uk)) => lang.pick(tr, en, uk).to_string(),
        None => name.to_string(),
    }
}

/// A count and its noun in Ukrainian: 1 робот, 2 роботи, 5 роботів.
pub fn uk_count(n: usize, one: &str, few: &str, many: &str) -> String {
    let (a, b) = (n % 10, n % 100);
    let word = if a == 1 && b != 11 {
        one
    } else if (2..=4).contains(&a) && !(12..=14).contains(&b) {
        few
    } else {
        many
    };
    format!("{n} {word}")
}

/// A count and its noun in English: 1 robot, 2 robots.
pub fn en_count(n: usize, one: &str, many: &str) -> String {
    format!("{n} {}", if n == 1 { one } else { many })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn languages_are_told_apart() {
        assert_eq!(Lang::detect("gece 5 taş topla"), Lang::Tr);
        assert_eq!(Lang::detect("night, collect 5 gems"), Lang::En);
        assert_eq!(Lang::detect("вночі збери 5 каменів"), Lang::Uk);
        assert_eq!(Lang::detect("Kıyamet sonrası gece"), Lang::Tr);
        for tr in [
            "gece yagmur yagsin, 3 dakikada on iki tas topla, uc canim olsun",
            "yamgur ve karkater",
            "merhaba",
            "mahalle, gunduz, acik hava, 60 robot",
            "zor olsun, 2 dakikada 10 tas",
            "can 3, on tas",
        ] {
            assert_eq!(Lang::detect(tr), Lang::Tr, "{tr}");
        }
        assert_eq!(Lang::of("uk-UA"), Some(Lang::Uk));
        assert_eq!(Lang::of("en"), Some(Lang::En));
    }

    #[test]
    fn english_and_ukrainian_are_said_again_in_turkish() {
        let t = to_turkish("When I take the key, the door opens", Lang::En);
        assert!(t.contains("anahtar alınca") && t.contains("açılsın"), "{t}");
        let t = to_turkish("find the chest, then go to the castle", Lang::En);
        assert!(t.contains("sandık bul") && t.contains("kale git"), "{t}");
        let t = to_turkish("play as a rabbit", Lang::En);
        assert!(t.contains("tavşan olarak"), "{t}");
        let t = to_turkish("граю за кролика", Lang::Uk);
        assert!(t.contains("tavşan olarak"), "{t}");
        let t = to_turkish("коли знайду ключ, відчиняться двері", Lang::Uk);
        assert!(t.contains("anahtar alınca") && t.contains("kapı"), "{t}");
        // What it does not know stays marked, never a Turkish word.
        let t = to_turkish("aliens with lasers", Lang::En);
        assert!(t.contains("ʘaliens") && t.contains("ʘlasers"), "{t}");
        assert_eq!(uk_count(21, "робот", "роботи", "роботів"), "21 робот");
        assert_eq!(uk_count(12, "робот", "роботи", "роботів"), "12 роботів");
        assert_eq!(uk_count(3, "робот", "роботи", "роботів"), "3 роботи");
    }
}

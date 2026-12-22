// Copyright 2026 Kaan Aykol and the Tellforge contributors (github.com/cykaan/tellforge)
// SPDX-License-Identifier: Apache-2.0

//! A game told in plain Turkish, turned into a plan the factory and the players understand: which
//! map, day or night, the weather, how many walkers and cars, whether someone plays, and the goal.
//! It knows a fixed set of words (no AI; English and Ukrainian are said again in Turkish first,
//! see `lang`): what it does not understand it leaves at the defaults,
//! and it says what it understood (`Plan::summary`), so the person can check before playing.

use crate::lang::{Lang, UNKNOWN, en_count, thing_name, to_turkish, uk_count};

/// The maps games can be made on (built in advance).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Base {
    /// The sample town, in autumn.
    Mahalle,
    /// Malatya on its hills.
    Tepe,
    /// The sample town after the end of the world, in winter.
    Harabe,
    /// An empty field, to build on in the editor.
    Alan,
}

impl Base {
    pub fn name(self) -> &'static str {
        match self {
            Base::Mahalle => "mahalle",
            Base::Tepe => "tepe",
            Base::Harabe => "harabe",
            Base::Alan => "alan",
        }
    }

    fn told(self) -> &'static str {
        match self {
            Base::Mahalle => "Sonbaharda bir mahalle",
            Base::Tepe => "Malatya'da tepeli bir mahalle",
            Base::Harabe => "Kışın, kıyamet sonrası yıkık bir mahalle",
            Base::Alan => "Boş, düz bir alan (üstüne editörde inşa edersin)",
        }
    }
}

/// What to do: collect gems, get to one place far away (`reach`), or, with nothing to collect, hold
/// out till the clock runs out; in how long, with how many lives.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Goal {
    /// Gems to collect; 0: hold out.
    pub collect: usize,
    pub seconds: Option<f32>,
    pub lives: Option<u32>,
    pub reach: bool,
    /// A race: the gems are checkpoints taken in order.
    pub ordered: bool,
}

/// A game, as understood from a description.
#[derive(Clone, Debug, PartialEq)]
pub struct Plan {
    pub base: Base,
    /// A real place to play in, by name ("Messina", "Kadıköy"): Fl0wers fetches its map from
    /// OpenStreetMap and builds the town (the game is made as for `base`, on that map).
    pub place: Option<String>,
    /// A character told in words ("kırmızı şapkalı dev bir şövalye olarak oyna"), made anew
    /// (see `kilik`); `play_as` is the game's own of that kind, for where it cannot be made.
    pub look: Option<crate::kilik::Look>,
    pub night: bool,
    /// "rain" or "snow", and how much (0 to 1).
    pub weather: Option<(&'static str, f32)>,
    pub walkers: usize,
    pub cars: usize,
    /// Walkers that chase the character once it is near (some of `walkers`).
    pub chasers: usize,
    /// What the chasers are, for how they look ("zombi", "polis"...).
    pub chaser_look: Option<&'static str>,
    /// Animals walking about with the people, and which ("köpek" or "kedi").
    pub animals: usize,
    pub animal: &'static str,
    /// A helicopter to fly, parked near the start.
    pub heli: bool,
    /// Who the player plays as, if not a person: "tavşan", "köpek", "kedi".
    pub play_as: Option<&'static str>,
    /// Someone to play as.
    pub player: bool,
    pub goal: Option<Goal>,
    /// What was asked that the engine cannot do yet, and what it does instead (plain Turkish).
    pub notes: Vec<String>,
    /// Words it did not understand, as written.
    pub unknown: Vec<String>,
    /// Things of the game's own and its rules, when the description tells a story ("anahtarı
    /// bulunca kapı açılsın").
    pub things: Vec<Told>,
    pub rules: Vec<ToldRule>,
    /// Neon signs on the buildings (see `neon`).
    pub neon: bool,
    /// A drift game: the player starts in a drift car, its slides give points.
    pub drift: bool,
    /// Balls, crates, hinged doors and chains to knock about ("ball", "crate", "door",
    /// "chain"), and how many, put down around the start.
    pub props: Vec<(&'static str, usize)>,
}

/// A thing of the game's own, as told.
#[derive(Clone, Debug, PartialEq)]
pub struct Told {
    pub name: String,
    /// A place to reach (not a thing to take).
    pub zone: bool,
    /// How far from the start along the ground, metres.
    pub metres: f32,
    /// Hidden until a rule shows it.
    pub hidden: bool,
    /// Someone to talk to (a place reached by walking up to them).
    pub person: bool,
    /// A thing that must be taken first ("kapı anahtarla açılsın").
    pub needs: Option<String>,
}

/// A rule as told, in the words the players' rules read (see `script`).
#[derive(Clone, Debug, PartialEq)]
pub struct ToldRule {
    pub when: String,
    pub then: Vec<String>,
}

impl Default for Plan {
    fn default() -> Plan {
        Plan {
            base: Base::Mahalle,
            place: None,
            look: None,
            night: false,
            weather: None,
            walkers: 60,
            cars: 0,
            chasers: 0,
            chaser_look: None,
            animals: 0,
            animal: "köpek",
            heli: false,
            props: Vec::new(),
            play_as: None,
            player: false,
            goal: None,
            notes: Vec::new(),
            unknown: Vec::new(),
            things: Vec::new(),
            rules: Vec::new(),
            drift: false,
            neon: false,
        }
    }
}

/// Lower case the Turkish way (I to ı, İ to i), then Turkish letters as their plain look-alikes
/// (ç c, ğ g, ı i, ö o, ş s, ü u) and doubled letters as one: "YAĞMURR" and "yagmur" read the same.
pub fn fold(s: &str) -> String {
    let mut out = String::new();
    let mut last = None;
    for c in s.chars() {
        let c = match c {
            'I' => 'ı',
            'İ' => 'i',
            c => c.to_lowercase().next().unwrap_or(c),
        };
        let c = match c {
            'ç' => 'c',
            'ğ' => 'g',
            'ı' => 'i',
            'ö' => 'o',
            'ş' => 's',
            'ü' => 'u',
            'â' => 'a',
            'î' => 'i',
            'û' => 'u',
            c => c,
        };
        if c.is_alphabetic() && last == Some(c) {
            continue;
        }
        last = Some(c);
        out.push(c);
    }
    out
}

/// A word of a description: folded, as written (in lower case), and which part of the sentence
/// it is in (parts end at punctuation and at "ve", "ama"...), so "yağmur olmasın" turns off the
/// rain and nothing else said elsewhere.
struct Word {
    text: String,
    raw: String,
    part: usize,
}

fn words(text: &str) -> Vec<Word> {
    let mut out = Vec::new();
    let mut part = 0;
    let mut cur = String::new();
    let push = |cur: &mut String, part: &mut usize, out: &mut Vec<Word>| {
        if cur.is_empty() {
            return;
        }
        let text = fold(cur);
        let joins = ["ve", "ama", "fakat", "ancak", "veya", "ya"].contains(&text.as_str());
        if joins {
            *part += 1;
        }
        let raw = cur
            .chars()
            .map(|c| match c {
                'I' => 'ı',
                'İ' => 'i',
                c => c.to_lowercase().next().unwrap_or(c),
            })
            .collect();
        out.push(Word {
            text,
            raw,
            part: *part,
        });
        if joins {
            *part += 1;
        }
        cur.clear();
    };
    for c in text.chars() {
        if c.is_alphanumeric() {
            cur.push(c);
        } else {
            push(&mut cur, &mut part, &mut out);
            if ",.;:!?\n".contains(c) {
                part += 1;
            }
        }
    }
    push(&mut cur, &mut part, &mut out);
    out
}

/// Words that say someone speaks: "polis "Dur!" desin", "the cop says "Stop!"", "поліцейський
/// каже "Стій!"".
fn speaks(w: &str) -> bool {
    let w = w.to_lowercase();
    w == "der"
        || [
            "desin",
            "diye",
            "diyor",
            "demeli",
            "söyle",
            "bağır",
            "yazsın",
            "say",
            "shout",
            "yell",
            "said",
            "tell",
            "каж",
            "скаж",
            "крич",
            "крикн",
            "говор",
        ]
        .iter()
        .any(|v| w.starts_with(v))
}

/// Lines in quotes, taken out of a told game before it is read: each becomes a word `qqN`, and
/// who says it (the word before a colon or a "says", or the one after an English "says") goes
/// with it. Gives the text left and the lines, each with who says it.
pub fn quotes(text: &str, turkish: bool) -> (String, Vec<(Option<String>, String)>) {
    let mut out = String::new();
    let mut lines: Vec<(Option<String>, String)> = Vec::new();
    let mut rest = text;
    let word_end = |s: &str| -> Option<(usize, String)> {
        // The last word of `s` (after trimming spaces): where it starts, and it.
        let t = s.trim_end();
        let start = t
            .char_indices()
            .rev()
            .take_while(|(_, c)| c.is_alphanumeric() || "'’".contains(*c))
            .last()
            .map(|(i, _)| i)?;
        Some((start, t[start..].to_string()))
    };
    let word_start = |s: &str| -> Option<(usize, String)> {
        // The first word of `s`: it, and where it ends.
        let lead = s.len() - s.trim_start().len();
        let t = &s[lead..];
        let len: usize = t
            .chars()
            .take_while(|c| c.is_alphanumeric() || "'’".contains(*c))
            .map(char::len_utf8)
            .sum();
        (len > 0).then(|| (lead + len, t[..len].to_string()))
    };
    let close = |o: char| match o {
        '“' => '”',
        '«' => '»',
        '„' => '“',
        c => c,
    };
    while let Some((open, o)) = rest.char_indices().find(|(_, c)| "\"“«„".contains(*c)) {
        let inner = &rest[open + o.len_utf8()..];
        let Some(end) = inner.find(close(o)) else {
            break;
        };
        let said: String = inner[..end]
            .chars()
            .map(|c| if c == ';' || c == '\n' { ',' } else { c })
            .collect::<String>()
            .trim()
            .to_string();
        let after = &inner[end + close(o).len_utf8()..];
        let mut before = &rest[..open];
        let mut tail = after;
        // What follows the quote first: "diye sorsun" (a question), "ise" (an answer to pick).
        let (mut asked, mut option) = (false, false);
        if let Some((n, v)) = word_start(tail) {
            let v = v.to_lowercase();
            if v == "diye" {
                if let Some((m, s)) = word_start(&tail[n..])
                    && s.to_lowercase().starts_with("sor")
                {
                    asked = true;
                    tail = &tail[n + m..];
                }
            } else if v.starts_with("sor") {
                asked = true;
                tail = &tail[n..];
            } else if [
                "ise",
                "dersem",
                "derse",
                "seçersem",
                "seçerse",
                "denirse",
                "dersen",
            ]
            .contains(&v.as_str())
            {
                option = true;
                tail = &tail[n..];
            }
        }
        let mut who: Option<String> = None;
        // "polis: "Dur!"" and "the cop says "Stop!"".
        let b = before.trim_end();
        if let Some(c) = b.strip_suffix(':') {
            if let Some((i, w)) = word_end(c) {
                who = Some(w);
                before = &c[..i];
            }
        } else if let Some((i, v)) = word_end(b)
            && speaks(&v)
        {
            if let Some((j, w)) = word_end(&b[..i]) {
                who = Some(w);
                before = &b[..j];
            } else {
                before = &b[..i];
            }
        }
        // ""Dur!" desin", and the English ""Stop!" says the cop".
        if let Some((n, v)) = word_start(tail)
            && speaks(&v)
        {
            tail = &tail[n..];
            if who.is_none() {
                match word_end(before) {
                    // Not "okuyunca" ("kitabı okuyunca "Sır çözüldü" yazsın"): a "when".
                    Some((i, w))
                        if !speaks(&w)
                            && !is_when(&Word {
                                text: fold(&w),
                                raw: w.to_lowercase(),
                                part: 0,
                            }) =>
                    {
                        who = Some(w);
                        before = &before[..i];
                    }
                    _ => {
                        let mut t = tail;
                        if let Some((n, a)) = word_start(t)
                            && ["the", "a", "an"].contains(&a.to_lowercase().as_str())
                        {
                            t = &t[n..];
                        }
                        if let Some((n, w)) = word_start(t) {
                            who = Some(w);
                            tail = &t[n..];
                        }
                    }
                }
            }
        }
        // "he says": who is meant comes from the story (someone to talk to).
        let who = who.filter(|w| {
            ![
                "he", "she", "they", "it", "i", "we", "o", "ben", "biz", "onlar", "він", "вона",
                "вони", "я", "ми",
            ]
            .contains(&w.to_lowercase().as_str())
        });
        // A question someone asks ("diye sorsun", "asks"), and an answer to pick ("\"Evet\" ise",
        // "if \"Yes\"", "якщо «Так»"): marked for the story as `qqN sorsun` and `qqN ise`.
        let low = |s: &str| s.to_lowercase();
        if let Some((i, v)) = word_end(before)
            && [
                "asks",
                "ask",
                "asked",
                "запитує",
                "питає",
                "спитає",
                "запитає",
            ]
            .contains(&low(&v).as_str())
        {
            asked = true;
            before = &before[..i];
        }
        if let Some((i, v)) = word_end(before)
            && ["if", "якщо"].contains(&low(&v).as_str())
        {
            option = true;
            before = &before[..i];
        }
        out.push_str(before);
        // A line ending its sentence ends its part too, said with a stop after it or not.
        let stop = if said.ends_with(['.', '!', '?', '…']) && !option {
            "."
        } else {
            ""
        };
        // Kept in the word itself, so a translation passes it through untouched.
        let mark = if option {
            "ise"
        } else if asked {
            "sor"
        } else {
            ""
        };
        out.push_str(&format!(" qq{}{mark}{stop} ", lines.len()));
        if !said.is_empty() {
            lines.push((
                who.map(|w| if turkish { title(&w) } else { capital(&w) }),
                said,
            ));
        } else {
            lines.push((None, String::new()));
        }
        rest = tail;
    }
    out.push_str(rest);
    (out, lines)
}

/// The line a word stands for, if it is a `qqN` put in by `quotes`.
fn quote_of(w: &Word) -> Option<usize> {
    let n = w
        .raw
        .trim_start_matches(crate::lang::UNKNOWN)
        .strip_prefix("qq")?;
    // "qq3", or with what it is marked as: "qq3sor" (a question), "qq3ise" (an answer).
    n.trim_end_matches(char::is_alphabetic).parse().ok()
}

/// Whether two short runs of letters differ by at most one mistake (a letter changed, missing or
/// extra, or two letters swapped).
fn close(a: &[char], b: &[char]) -> bool {
    if a.len().abs_diff(b.len()) > 1 {
        return false;
    }
    let (mut i, mut j, mut edits) = (0, 0, 0);
    while i < a.len() && j < b.len() {
        if a[i] == b[j] {
            i += 1;
            j += 1;
            continue;
        }
        edits += 1;
        if edits > 1 {
            return false;
        }
        // Two letters swapped ("yamgur") count as one mistake.
        if a.get(i + 1) == Some(&b[j]) && b.get(j + 1) == Some(&a[i]) {
            i += 2;
            j += 2;
            continue;
        }
        match a.len().cmp(&b.len()) {
            std::cmp::Ordering::Greater => i += 1,
            std::cmp::Ordering::Less => j += 1,
            std::cmp::Ordering::Equal => {
                i += 1;
                j += 1;
            }
        }
    }
    edits + (a.len() - i) + (b.len() - j) <= 1
}

thread_local! {
    /// Whether `is` also takes words with one letter wrong: only on a second look at the words
    /// nothing matched as written, so "kalabalık" is not taken for "kasaba".
    static LOOSE: std::cell::Cell<bool> = const { std::cell::Cell::new(false) };
}

/// Whether a word is one of these stems with a Turkish ending ("araba" matches "arabalar"), and,
/// on the second look, with one letter wrong when the stem is long enough ("yamgur").
fn is(w: &Word, stems: &[&str]) -> bool {
    stems.iter().any(|s| {
        let stem = fold(s);
        if w.text.starts_with(&stem) {
            return true;
        }
        let st: Vec<char> = stem.chars().collect();
        if !LOOSE.get() || st.len() < 6 {
            return false;
        }
        let wc: Vec<char> = w.text.chars().collect();
        (st.len() - 1..=st.len() + 1).any(|n| n <= wc.len() && close(&wc[..n], &st))
    })
}

/// Wolves that chase rather than walk about: "kurtlar kovalasın", "kurtlar saldırsın", "peşimde
/// kurtlar".
fn wolves_chase(w: &[Word], i: usize) -> bool {
    let near = |x: &Word| is(x, &["kovala", "saldır", "peşi", "avla", "chase", "hunt"]);
    w[i.saturating_sub(2)..(i + 4).min(w.len())]
        .iter()
        .any(near)
}

/// Horses and wolves, said exactly ("atla" is jumping, "kurtar" rescuing).
const HORSE: [&str; 6] = ["at", "atı", "atlar", "atları", "atlarla", "atlı"];
const WOLF: [&str; 7] = [
    "kurt",
    "kurtlar",
    "kurtları",
    "kurtlarla",
    "kurdu",
    "kurda",
    "kurtla",
];

/// Whether a word is exactly one of these (short words, where a prefix would catch too much).
fn eq(w: &Word, list: &[&str]) -> bool {
    list.iter().any(|s| w.text == fold(s))
}

/// A word that says "not" for its part of the sentence: "yok", "olmasın", "istemiyorum", "yağmasın".
fn says_not(w: &Word) -> bool {
    eq(
        w,
        &[
            "yok",
            "değil",
            "istemem",
            "istemiyorum",
            "olmasın",
            "olmayan",
            "olmayacak",
            "hiç",
            "hariç",
        ],
    ) || [
        "masin", "mesin", "miyor", "mayan", "meyen", "mayacak", "meyecek", "mayin", "meyin",
    ]
    .iter()
    .any(|e| w.text.ends_with(e))
        || w.text.contains("miyor")
}

/// A word with "-sız/-siz/-suz/-süz" ("arabasız", "yağmursuz"): "not" for itself only.
fn without(w: &Word) -> bool {
    w.text.chars().count() > 5 && (w.text.ends_with("siz") || w.text.ends_with("suz"))
}

/// A number written as digits or as Turkish words ("on iki", "yüz"), starting at `words[i]`:
/// its value and how many words it took.
fn number_at(words: &[Word], i: usize) -> Option<(usize, usize)> {
    let w = words.get(i)?;
    if let Ok(n) = w.text.parse::<usize>() {
        return Some((n, 1));
    }
    let unit = |w: &Word| {
        let ones = [
            "bir", "iki", "üç", "dört", "beş", "altı", "yedi", "sekiz", "dokuz",
        ];
        ones.iter().position(|o| w.text == fold(o)).map(|k| k + 1)
    };
    let ten = |w: &Word| {
        let tens = [
            "on", "yirmi", "otuz", "kırk", "elli", "altmış", "yetmiş", "seksen", "doksan",
        ];
        tens.iter()
            .position(|t| w.text == fold(t))
            .map(|k| (k + 1) * 10)
    };
    if w.text == "yuz" {
        return Some((100, 1));
    }
    if let Some(t) = ten(w) {
        return match words.get(i + 1).and_then(unit) {
            Some(u) => Some((t + u, 2)),
            None => Some((t, 1)),
        };
    }
    unit(w).map(|u| (u, 1))
}

/// How much is said just before the word at `i`.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Much {
    Num(usize),
    Many,
    Few,
}

/// How much is said just before the word at `i`: a number (the longest one ending there: "on iki
/// taş" is 12), or "çok"/"az"; with one word in between too ("12 altın taş", "çok fazla araba").
/// Marks the words it used.
fn much(words: &[Word], i: usize, used: &mut [bool]) -> Option<Much> {
    for gap in [0, 1] {
        for back in (1..=3).rev() {
            let Some(start) = i.checked_sub(back + gap) else {
                continue;
            };
            if let Some((n, len)) = number_at(words, start)
                && start + len + gap == i
                && words[start].part == words[i].part
            {
                used[start..start + len].iter_mut().for_each(|u| *u = true);
                return Some(Much::Num(n));
            }
        }
        let Some(k) = i.checked_sub(1 + gap) else {
            continue;
        };
        let w = &words[k];
        if w.part != words[i].part {
            continue;
        }
        let said = if eq(w, &["çok", "bol", "birçok", "sayısız", "fazla", "dolu"]) {
            Some(Much::Many)
        } else if eq(w, &["az", "biraz", "birkaç", "tek"]) {
            Some(Much::Few)
        } else {
            None
        };
        if said.is_some() {
            used[k] = true;
            return said;
        }
    }
    None
}

/// The words for balls and crates (whole words: "topla" is collecting).
const BALL: [&str; 8] = [
    "top", "toplar", "topu", "topa", "topları", "toplara", "topun", "topla",
];
const CRATE: [&str; 6] = [
    "kasa",
    "kasalar",
    "kasayı",
    "kasaları",
    "kasaya",
    "kasalara",
];

/// Balls, crates, hinged doors and chains told ("3 top", "birkaç kasa", "menteşeli kapı",
/// "zincir"): each kind once with how many (up to 20), the words marked used.
fn props_told(w: &[Word], used: &mut [bool], not_part: &[bool]) -> Vec<(&'static str, usize)> {
    let mut out: Vec<(&'static str, usize)> = Vec::new();
    for i in 0..w.len() {
        if used[i] {
            continue;
        }
        let word = &w[i];
        // "topla" is to collect: only "top" itself and its endings.
        let kind = if eq(word, &BALL[..7]) {
            "ball"
        } else if eq(word, &CRATE) {
            "crate"
        } else if is(word, &["zincir"]) {
            "chain"
        } else if is(word, &["menteşe", "sallanan"])
            && w.get(i + 1).is_some_and(|n| is(n, &["kapı"]))
        {
            used[i + 1] = true;
            "door"
        } else if is(word, &["menteşeli"]) {
            "door"
        } else {
            continue;
        };
        used[i] = true;
        let n = match much(w, i, used) {
            Some(Much::Num(n)) => n.min(20),
            Some(Much::Many) => 10,
            Some(Much::Few) => 3,
            None => 1,
        };
        if not_part[word.part] || without(word) {
            out.retain(|k| k.0 != kind);
            continue;
        }
        match out.iter_mut().find(|k| k.0 == kind) {
            Some(k) => k.1 = (k.1 + n).min(20),
            None => out.push((kind, n)),
        }
    }
    out
}

/// Words that carry no setting ("bir", "olsun", "istiyorum"...): not listed as not understood.
const PLAIN: &[&str] = &[
    "yap",
    "yapayım",
    "ışıklı",
    "ışıkları",
    "tabela",
    "tabelalar",
    "yapalım",
    "yapmak",
    "bir",
    "ve",
    "ile",
    "da",
    "de",
    "ki",
    "bu",
    "şu",
    "o",
    "olsun",
    "olsa",
    "olacak",
    "olan",
    "var",
    "ben",
    "beni",
    "bana",
    "benim",
    "sen",
    "oyun",
    "oyunu",
    "oyunda",
    "içinde",
    "gibi",
    "için",
    "her",
    "yer",
    "yerde",
    "şekilde",
    "tane",
    "adet",
    "kadar",
    "en",
    "daha",
    "ama",
    "fakat",
    "ancak",
    "ya",
    "veya",
    "hem",
    "mi",
    "mı",
    "ne",
    "nasıl",
    "olarak",
    "sonra",
    "önce",
    "iken",
    "istiyorum",
    "isterim",
    "istiyom",
    "yap",
    "yapalım",
    "lütfen",
    "bolca",
    "ayrıca",
    "sadece",
    "tüm",
    "bütün",
    "hepsi",
    "şey",
    "şeyler",
    "olmalı",
    "olur",
    "sokaklarda",
    "sokakta",
    "yollarda",
    "etrafta",
    "çevrede",
    "harita",
    "haritada",
    "hava",
    "havada",
    "havası",
    "bir",
    "oyunum",
    "yerine",
    "dolaşan",
    "yürüyen",
    "gezen",
    "olan",
    "içinde",
    "orada",
    "burada",
    "beraber",
    "sonrası",
    "kal",
    "kalayım",
    "peşimde",
    "peşinde",
    "bizi",
    "gelsin",
    "olsun",
    "birlikte",
    "sürede",
    "süre",
    "süresi",
    "içerisinde",
    "zaman",
    "zamanda",
    "toplam",
];

/// Things to take, by the stem a word starts with, and the name the game gives them.
const TAKE: &[(&str, &str)] = &[
    ("anahtar", "anahtar"),
    ("sandık", "sandık"),
    ("mektup", "mektup"),
    ("kristal", "kristal"),
    ("iksir", "iksir"),
    ("kitap", "kitap"),
    ("çanta", "çanta"),
    ("bomba", "bomba"),
    ("telsiz", "telsiz"),
    ("ilaç", "ilaç"),
    ("şifre", "şifre"),
    ("fener", "fener"),
    ("yüzük", "yüzük"),
    ("taç", "taç"),
    ("pusula", "pusula"),
    ("kalkan", "kalkan"),
    ("çekiç", "çekiç"),
    ("bilet", "bilet"),
    ("tılsım", "tılsım"),
    ("madalya", "madalya"),
    ("kupa", "kupa"),
    ("harita", "harita"),
];
/// Places to reach.
const REACH: &[(&str, &str)] = &[
    ("kapı", "kapı"),
    ("çıkış", "çıkış"),
    ("kule", "kule"),
    ("köprü", "köprü"),
    ("kale", "kale"),
    ("sığınak", "sığınak"),
    ("liman", "liman"),
    ("istasyon", "istasyon"),
    ("meydan", "meydan"),
    ("tapınak", "tapınak"),
    ("mağara", "mağara"),
    ("kuyu", "kuyu"),
    ("çiftlik", "çiftlik"),
    ("fabrika", "fabrika"),
    ("hastane", "hastane"),
    ("okul", "okul"),
    ("değirmen", "değirmen"),
    ("saray", "saray"),
    ("mezarlık", "mezarlık"),
    ("çadır", "çadır"),
];

/// Which thing a word names, if any: its name and whether it is a place.
fn thing_of(w: &Word) -> Option<(&'static str, bool)> {
    TAKE.iter()
        .map(|t| (t, false))
        .chain(REACH.iter().map(|t| (t, true)))
        .find(|((stem, _), _)| {
            let f = fold(stem);
            // Endings soften the last letter: sandık → sandığı, kitap → kitabı, ilaç → ilacı.
            let soft = match f.chars().last() {
                Some('k') => Some('g'),
                Some('p') => Some('b'),
                Some('c') => Some('c'),
                Some('t') => Some('d'),
                _ => None,
            }
            .map(|c| format!("{}{c}", &f[..f.len() - 1]));
            w.text.starts_with(&f) || soft.is_some_and(|s| w.text.starts_with(&s))
        })
        .map(|((_, name), zone)| (*name, zone))
}

/// The game's own numbers that can be told in words: the stems that name each, and its name.
/// (Gold, money and coins are the gems to collect, so they are not among them.)
const COUNTED: &[(&[&str], &str)] = &[
    (&["puan", "skor"], "puan"),
    (&["yıldız", "yildiz"], "yıldız"),
];

/// The number a word names, if it names one of the game's own ("puan", "puanda", "altını").
fn counted(w: &Word) -> Option<&'static str> {
    COUNTED
        .iter()
        .find(|(stems, _)| stems.iter().any(|s| w.text.starts_with(&fold(s))))
        .map(|(_, n)| *n)
}

/// Words for the game's gems, as rules tell of them.
fn is_gem(w: &Word) -> bool {
    is(w, &["taş", "elmas", "altın", "mücevher", "jeton", "coin"])
        || eq(w, &["para", "parayı", "paraları"])
}

/// "2 taş toplayınca", "ilk taşı alınca", "her taş topladığımda", "taşların hepsini toplayınca":
/// the rule's "when" for gems taken, told before the word at `k`, and the words it was told with.
fn gems_when(w: &[Word], idx: &[usize], k: usize) -> Option<(String, Vec<usize>)> {
    // "topladıktan sonra": the verb is the word before.
    let mut told = vec![k];
    let verb = if eq(&w[k], &["sonra", "zaman"]) {
        let v = k.checked_sub(1).filter(|v| w[*v].part == w[k].part)?;
        told.push(v);
        v
    } else {
        k
    };
    if !is(&w[verb], &["topla", "bul", "kap", "al"]) {
        return None;
    }
    let g = idx
        .iter()
        .copied()
        .rev()
        .find(|&i| i < verb && is_gem(&w[i]))?;
    told.push(g);
    let all = idx
        .iter()
        .copied()
        .find(|&i| i < verb && is(&w[i], &["hepsi", "bütün", "tüm", "tamam"]));
    if let Some(a) = all {
        told.push(a);
        return Some(("hepsi".into(), told));
    }
    let word = |back: usize, what: &[&str]| {
        g.checked_sub(back)
            .filter(|&i| w[i].part == w[g].part && eq(&w[i], what))
    };
    if let Some(i) = word(1, &["her", "herbir"]).or_else(|| word(2, &["her"])) {
        told.extend(i..g);
        return Some(("her topladı".into(), told));
    }
    if let Some(i) = word(1, &["ilk", "birinci"]) {
        told.push(i);
        return Some(("topladı 1".into(), told));
    }
    let number = (1..=3)
        .filter_map(|b| g.checked_sub(b))
        .filter(|&s| w[s].part == w[g].part)
        .find_map(|s| {
            number_at(w, s)
                .filter(|&(_, len)| s + len == g)
                .map(|(n, len)| (s, n, len))
        });
    match number {
        Some((s, n, len)) => {
            told.extend(s..s + len);
            Some((format!("topladı {}", n.max(1)), told))
        }
        // One gold thing ("altını bulunca") is a treasure of its own.
        None if is(&w[g], &["taş"]) => Some(("topladı 1".into(), told)),
        None => None,
    }
}

/// A rule about the game's own numbers, told in one part of the story:
///
/// - "her robot devirdiğimde 1 puan (kazanayım)": `her devirdi => puan +1`
/// - "her taş topladığımda 1 puan": `her topladı => puan +1`
/// - "her 30 saniyede 5 altın": `her 30 => altın +5`
/// - "her devirdiğimde 2 puan kaybedeyim": `her devirdi => puan -2`
/// - "10 puanda / 10 puana ulaşınca kazanayım": `puan >= 10 => kazan` (or `kaybet`)
fn counting(w: &[Word], idx: &[usize], used: &mut [bool]) -> Option<ToldRule> {
    let (ci, name) = idx.iter().find_map(|&i| counted(&w[i]).map(|n| (i, n)))?;
    let number_before = |i: usize| {
        (1..=3)
            .filter_map(|back| i.checked_sub(back))
            .filter(|&s| w[s].part == w[i].part)
            .find_map(|s| {
                number_at(w, s)
                    .filter(|&(_, len)| s + len == i)
                    .map(|(n, len)| (s..s + len, n))
            })
    };
    let find = |stems: &[&str]| idx.iter().copied().find(|&i| is(&w[i], stems));
    // How many, just before the counted word ("10 puan", "on puan"; none: one).
    let amount = number_before(ci);
    let n = amount.as_ref().map_or(1, |a| a.1);
    let every = idx.iter().copied().find(|&i| eq(&w[i], &["her", "herbir"]));
    let knock = find(&[
        "devir", "düşür", "yık", "öldür", "vur", "yen", "haklа", "hakla",
    ]);
    // ("öl" as written: folded it reads "ol", and "öldür" is killing, not dying.)
    let lose = find(&["kaybet", "kaybed", "eksil", "azal", "düş", "yenil"]).or_else(|| {
        idx.iter()
            .copied()
            .find(|&i| w[i].raw.starts_with("öl") && !w[i].raw.starts_with("öldür"))
    });
    // Words that only carry the telling: "robot", "kazanayım", "alayım", "olsun".
    let carry = |x: &Word| {
        is(
            x,
            &[
                "kazan", "al", "gel", "art", "ekle", "ol", "ver", "topla", "robot", "kişi", "süre",
            ],
        ) || eq(x, &["bir", "kez", "defa", "kere", "tane", "zaman", "her"])
    };
    // Everything the rule was told with, marked as understood once it is sure.
    let mut told: Vec<usize> = vec![ci];
    told.extend(amount.iter().flat_map(|a| a.0.clone()));
    let rule = if let Some(e) = every {
        // A clock: "her 30 saniyede", "her dakika".
        let clock = idx.iter().copied().find_map(|i| {
            let unit = if is(&w[i], &["saniye", "sn"]) {
                1.0
            } else if is(&w[i], &["dakika", "dk"]) {
                60.0
            } else {
                return None;
            };
            Some((i, unit, number_before(i)))
        });
        let gem = idx
            .iter()
            .copied()
            .find(|&i| i > e && i != ci && is_gem(&w[i]));
        let when = match (knock, clock) {
            (None, None) if gem.is_some() => {
                told.extend(gem);
                told.extend(
                    idx.iter()
                        .copied()
                        .filter(|&i| is(&w[i], &["topla", "bul"])),
                );
                "her topladı".to_string()
            }
            (Some(k), _) => {
                told.push(k);
                "her devirdi".to_string()
            }
            (None, Some((u, unit, k))) => {
                told.push(u);
                let times = k.map_or(1, |(r, n)| {
                    told.extend(r);
                    n
                });
                format!("her {}", (times as f32 * unit).max(1.0))
            }
            _ => return None,
        };
        told.push(e);
        told.extend(lose);
        told.extend(idx.iter().copied().filter(|&i| carry(&w[i])));
        let sign = if lose.is_some() { "-" } else { "+" };
        ToldRule {
            when,
            then: vec![format!("{name} {sign}{n}")],
        }
    } else {
        // A goal: "10 puanda kazanayım", "100 puana ulaşınca kazan", "0 puanda kaybet".
        amount.as_ref()?;
        // "ulaş 30 puan, kazan": the win may be told just after, in the next part.
        let next: Vec<usize> = (ci..w.len())
            .filter(|&i| w[i].part == w[ci].part + 1)
            .take(2)
            .collect();
        let win = idx
            .iter()
            .chain(&next)
            .copied()
            .filter(|&i| i != ci)
            .find(|&i| is(&w[i], &["kazan", "bitir", "bitsin"]));
        let lose = lose.or_else(|| {
            next.iter()
                .copied()
                .find(|&i| is(&w[i], &["kaybet", "kaybed", "yenil"]))
        });
        let then = match (lose, win) {
            (Some(l), _) => {
                told.push(l);
                "kaybet"
            }
            (None, Some(v)) => {
                told.push(v);
                "kazan"
            }
            _ => return None,
        };
        told.extend(idx.iter().copied().filter(|&i| {
            carry(&w[i]) || is(&w[i], &["ulaş", "eriş", "topla", "yap", "bul", "gel"])
        }));
        let cmp = if then == "kaybet" && n == 0 {
            "<="
        } else {
            ">="
        };
        ToldRule {
            when: format!("{name} {cmp} {n}"),
            then: vec![then.to_string()],
        }
    };
    for i in told {
        used[i] = true;
    }
    Some(rule)
}

/// People to talk to, by the stems their names begin with.
const PEOPLE: &[(&str, &str)] = &[
    ("bekçi", "bekçi"),
    ("satıcı", "satıcı"),
    ("komutan", "komutan"),
    ("büyücü", "büyücü"),
    ("köylü", "köylü"),
    ("doktor", "doktor"),
    ("yaşlı", "yaşlı"),
    ("ihtiyar", "yaşlı"),
];

/// Someone to talk to named by a word.
fn person_of(w: &Word) -> Option<&'static str> {
    PEOPLE
        .iter()
        .find(|(stem, _)| w.text.starts_with(&fold(stem)))
        .map(|(_, n)| *n)
}

/// "When": a word ending as "bulunca", "varınca", "bulduğumda", "aldıktan" (sonra).
fn is_when(w: &Word) -> bool {
    let t = &w.text;
    ["inca", "ince", "unca", "unce"]
        .iter()
        .any(|e| t.ends_with(e))
        // "-ırsam", "-erse", "-amazsam": if.
        || (t.chars().count() > 5
            && ["rsam", "rsem", "rsak", "rsek", "rsa", "rse", "zsam", "zsem", "zsa", "zse"]
                .iter()
                .any(|e| t.ends_with(e)))
        || ((t.ends_with("da") || t.ends_with("de"))
            && ["dig", "dug", "tig", "tug"].iter().any(|m| t.contains(m)))
        || [
            "diktan", "duktan", "tiktan", "tuktan", "dikten", "dukten", "tikten", "tukten",
        ]
        .iter()
        .any(|e| t.ends_with(e))
}

/// The actions of a rule told in other words than `story`'s own, from the words after its
/// "when" (`rest`): "10 altın kazan" (a number of the game's own: `altın +10`), "1 canım
/// gitsin" (`can -1`), "5 zombi gelsin" (`kovalayan +5`), "kuleye ışınlan" (`ışınla kule`),
/// "gece olsun" / "gündüz olsun" (`gece`, `gündüz`), "yağmur yağsın" / "kar yağsın" / "hava
/// açılsın" (`hava …`), "hızlan" / "yavaşla" (`hız ±…`). Gives the words it took.
fn more_actions(
    w: &[Word],
    rest: &[usize],
    named: &[(usize, &str, bool)],
    cond: Option<&str>,
    used: &mut [bool],
    then: &mut Vec<(usize, String)>,
) -> Vec<usize> {
    let mut done: Vec<usize> = Vec::new();
    let take = |done: &mut Vec<usize>, used: &mut [bool], i: usize| {
        used[i] = true;
        done.push(i);
    };
    // (Not "topla": "5 taş topla" is the game's goal.)
    let gain = |x: &Word| {
        is(x, &["kazan", "ekle", "artsın", "art", "ver", "gelsin"])
            || eq(x, &["al", "alayım", "alsın", "alırım"])
    };
    let loss = |x: &Word| {
        is(
            x,
            &[
                "kaybet", "kaybed", "eksil", "azal", "düş", "gitsin", "git", "kes",
            ],
        ) || x.raw.starts_with("öl")
    };
    let chaser = |x: &Word| {
        is(
            x,
            &[
                "zombi",
                "polis",
                "düşman",
                "canavar",
                "asker",
                "haydut",
                "hayalet",
                "kovalayan",
                "yaratık",
            ],
        )
    };
    for (k, &i) in rest.iter().enumerate() {
        if done.contains(&i) {
            continue;
        }
        let x = &w[i];
        // A number, and what it counts.
        if let Some((n, len)) = number_at(w, i)
            && let Some(&noun) = rest.get(k + len)
            && w[noun].part == x.part
        {
            let thing = &w[noun];
            let verb = rest[k + len + 1..]
                .iter()
                .copied()
                .find(|&j| gain(&w[j]) || loss(&w[j]))
                // Or just before it, as English and Ukrainian say it ("get 10 gold").
                .or_else(|| {
                    rest[k.saturating_sub(2)..k]
                        .iter()
                        .copied()
                        .rev()
                        .find(|&j| !done.contains(&j) && (gain(&w[j]) || loss(&w[j])))
                });
            let sign = if verb.is_some_and(|j| loss(&w[j])) {
                "-"
            } else {
                "+"
            };
            let unit = is(thing, &["saniye", "sn", "dakika", "dk", "metre", "kat"]);
            if unit {
                continue;
            }
            let what = if eq(thing, &["can", "canım", "canı", "hak", "kalp"]) {
                Some(format!("can {sign}{n}"))
            } else if chaser(thing) {
                Some(format!("kovalayan +{n}"))
            } else if verb.is_some()
                && !named.iter().any(|t| t.0 == noun)
                && thing.raw.chars().all(char::is_alphabetic)
            {
                // A number of the game's own, by its name as written ("altın", "puan").
                let name: String = thing.raw.trim_end_matches(['ı', 'i', 'u', 'ü']).to_string();
                let name = if name.chars().count() >= 3 {
                    name
                } else {
                    thing.raw.clone()
                };
                Some(format!("{name} {sign}{n}"))
            } else {
                None
            };
            if let Some(a) = what {
                then.push((i, a));
                for j in i..noun + 1 {
                    take(&mut done, used, j);
                }
                if let Some(v) = verb {
                    take(&mut done, used, v);
                }
            }
            continue;
        }
        // A life lost or won with no number: "canım gitsin", "bir can kazan".
        if eq(x, &["can", "canım", "canı", "hak"]) {
            let verb = rest[k + 1..]
                .iter()
                .copied()
                .find(|&j| gain(&w[j]) || loss(&w[j]))
                .or_else(|| {
                    rest[k.saturating_sub(3)..k]
                        .iter()
                        .copied()
                        .rev()
                        .find(|&j| !done.contains(&j) && loss(&w[j]))
                });
            if let Some(v) = verb.filter(|&j| loss(&w[j])) {
                then.push((i, "can -1".into()));
                take(&mut done, used, i);
                take(&mut done, used, v);
            }
            continue;
        }
        // Put at a place: "kuleye ışınlan", "ışınlan" (to a place told in this part).
        if is(x, &["ışınla", "teleport", "ışınlan"]) {
            let to = named
                .iter()
                .filter(|t| Some(t.1) != cond)
                .min_by_key(|t| t.0.abs_diff(i));
            if let Some(&(j, n, _)) = to {
                then.push((i, format!("ışınla {n}")));
                take(&mut done, used, i);
                used[j] = true;
            }
            continue;
        }
        // Night and day: "gece olsun", "hava kararsın", "sabah olsun".
        let becomes = |j: usize| {
            rest.iter().any(|&o| {
                o != j
                    && o + 2 >= j
                    && o <= j + 2
                    && is(&w[o], &["ol", "bastır", "çök", "gel", "kar", "başla"])
            })
        };
        if is(x, &["gece", "karanlık", "akşam"]) && becomes(i) {
            then.push((i, "gece".into()));
            take(&mut done, used, i);
            continue;
        }
        if is(x, &["gündüz", "sabah", "aydınlık", "güneş"]) && becomes(i) {
            then.push((i, "gündüz".into()));
            take(&mut done, used, i);
            continue;
        }
        // The weather: "yağmur yağsın", "kar başlasın", "sağanak", "hava açılsın".
        let rain = is(x, &["yağmur", "sağanak"]);
        let snow = eq(x, &["kar", "tipi", "kartopu"]) || is(x, &["tipi"]);
        if rain || snow {
            let much = if is(x, &["sağanak", "tipi"]) {
                1.0
            } else {
                0.7
            };
            then.push((
                i,
                format!("hava {} {much}", if rain { "yağmur" } else { "kar" }),
            ));
            take(&mut done, used, i);
            if let Some(&v) = rest
                .iter()
                .find(|&&o| o > i && o <= i + 2 && is(&w[o], &["yağ", "başla", "gel", "bastır"]))
            {
                take(&mut done, used, v);
            }
            continue;
        }
        if is(x, &["hava"])
            && rest
                .iter()
                .any(|&o| o > i && o <= i + 2 && is(&w[o], &["açıl", "düzel", "güzelleş"]))
        {
            then.push((i, "hava açık".into()));
            take(&mut done, used, i);
            for &o in rest.iter().filter(|&&o| o > i && o <= i + 2) {
                take(&mut done, used, o);
            }
            continue;
        }
        // Faster or slower: "hızlan", "hızlı koş", "yavaşla".
        if is(x, &["hızlan", "hızlı", "süratlen", "hız"]) {
            then.push((i, "hız +50".into()));
            take(&mut done, used, i);
            if let Some(&v) = rest
                .iter()
                .find(|&&o| o == i + 1 && is(&w[o], &["koş", "git", "ol"]))
            {
                take(&mut done, used, v);
            }
            continue;
        }
        if is(x, &["yavaşla", "yavaş", "ağırlaş"]) {
            then.push((i, "hız -40".into()));
            take(&mut done, used, i);
            if let Some(&v) = rest
                .iter()
                .find(|&&o| o == i + 1 && is(&w[o], &["koş", "git", "ol", "yürü"]))
            {
                take(&mut done, used, v);
            }
            continue;
        }
    }
    // Words that only carry these ("olsun", "gelsin") are taken with them.
    if !done.is_empty() {
        for &i in rest {
            if !used[i]
                && eq(
                    &w[i],
                    &["olsun", "ol", "gelsin", "yağsın", "başlasın", "bir"],
                )
            {
                take(&mut done, used, i);
            }
        }
    }
    done
}

/// Reads the story in a description: things to take and places to reach, and what happens when
/// one is taken or reached ("anahtarı bulunca kapı açılsın, kapıya varınca kazanayım"). The words
/// it uses are marked used.
fn story(
    w: &[Word],
    used: &mut [bool],
    lines: &[(Option<String>, String)],
) -> (Vec<Told>, Vec<ToldRule>) {
    let mut things: Vec<Told> = Vec::new();
    let mut rules: Vec<ToldRule> = Vec::new();
    let add = |things: &mut Vec<Told>, name: &str, zone: bool| {
        if !things.iter().any(|t| t.name == name) {
            things.push(Told {
                name: name.to_string(),
                zone,
                metres: 0.0,
                hidden: false,
                person: false,
                needs: None,
            });
        }
    };
    let parts = w.last().map_or(0, |l| l.part + 1);
    // The rule the last part began, so "ve zombiler kovalasın" adds to it.
    let mut last: Option<usize> = None;
    for part in 0..parts {
        let idx: Vec<usize> = (0..w.len()).filter(|&i| w[i].part == part).collect();
        // Not words taken already (the "kapı" of a hinged door).
        let mut named: Vec<(usize, &str, bool)> = idx
            .iter()
            .filter(|&&i| !used[i])
            .filter_map(|&i| thing_of(&w[i]).map(|(n, z)| (i, n, z)))
            .collect();
        for &(i, n, z) in &named {
            used[i] = true;
            add(&mut things, n, z);
            // "kırmızı kapı": things are drawn as they are made, the colour is taken as said.
            if i > 0 && w[i - 1].part == w[i].part && crate::kilik::is_colour(&w[i - 1].text) {
                used[i - 1] = true;
            }
        }
        // Numbers of the game's own, told in words: "her robot devirdiğimde 1 puan", "her 30
        // saniyede 5 altın", "10 puanda kazanayım".
        if let Some(rule) = counting(w, &idx, used) {
            rules.push(rule);
            // What is told after it (chasers, weather) is about the whole game, not this rule.
            last = None;
            continue;
        }
        // Someone to talk to: "bekçiyle konuş", "talk to the guard" (and what they say, in
        // quotes).
        let talk = idx
            .iter()
            .copied()
            .find(|&i| is(&w[i], &["konuş", "sohbet"]));
        let person = idx
            .iter()
            .copied()
            .find_map(|i| person_of(&w[i]).map(|n| (i, n)));
        if let (Some(k), Some((i, name))) = (talk, person) {
            used[k] = true;
            used[i] = true;
            for &j in &idx {
                if eq(&w[j], &["ile", "yanına", "git", "gidip", "gidin"]) {
                    used[j] = true;
                }
            }
            add(&mut things, name, true);
            if let Some(t) = things.iter_mut().find(|t| t.name == name) {
                t.person = true;
            }
            let mut then = Vec::new();
            for &j in &idx {
                if let Some(q) = quote_of(&w[j]) {
                    used[j] = true;
                    if let Some((who, said)) = lines.get(q).filter(|l| !l.1.is_empty()) {
                        let who = who.clone().unwrap_or_else(|| title(name));
                        then.push(format!("söyle {who}: {said}"));
                    }
                }
            }
            rules.push(ToldRule {
                when: format!("ulaştı {name}"),
                then,
            });
            last = Some(rules.len() - 1);
            continue;
        }
        // A place that needs a thing first: "kapı anahtarla açılsın", "kapı için anahtar lazım",
        // "the door needs the key".
        let item = named.iter().find(|t| !t.2);
        let zone = named.iter().find(|t| t.2);
        if let (Some(&(ii, item, _)), Some(&(_, zone, _))) = (item, zone)
            && !idx.iter().any(|&i| is_when(&w[i]))
        {
            let with = ["la", "le", "yla", "yle"]
                .iter()
                .any(|e| w[ii].raw.ends_with(e))
                || idx.iter().any(|&i| eq(&w[i], &["ile"]));
            let need = idx
                .iter()
                .copied()
                .filter(|&i| is(&w[i], &["lazım", "gerek", "kilit", "olmadan", "iste"]))
                .collect::<Vec<_>>();
            if with || !need.is_empty() {
                for &i in &idx {
                    if is(&w[i], &["aç", "gir", "geç"]) || eq(&w[i], &["ile", "için"]) {
                        used[i] = true;
                    }
                }
                for i in need {
                    used[i] = true;
                }
                if let Some(t) = things.iter_mut().find(|t| t.name == zone) {
                    t.needs = Some(item.to_string());
                }
                continue;
            }
        }
        // "sandığı bul", "kuleye git": the verb goes with the thing, not a goal of gems.
        if !named.is_empty() {
            for &i in &idx {
                if is(
                    &w[i],
                    &["bul", "topla", "kap", "git", "gid", "var", "ulaş", "gir"],
                ) || eq(&w[i], &["al", "alayım", "alsın"])
                {
                    used[i] = true;
                }
            }
        }
        // The "when" of this part: a thing, then a verb ending in "-ınca"...
        // "5 saniye sonra" is a wait, not a "when".
        let waits = |i: usize| {
            let unit = |k: usize| {
                w.get(k)
                    .is_some_and(|u| is(u, &["saniye", "sn", "dakika", "dk"]))
            };
            eq(&w[i], &["sonra"]) && ((i > 0 && unit(i - 1)) || unit(i + 2))
        };
        let when = idx
            .iter()
            .copied()
            .find(|&i| (is_when(&w[i]) || eq(&w[i], &["sonra", "zaman"])) && !waits(i));
        let mut rule = None;
        // "3 saniye sonra gece olsun" with no "when" before it: a rule on the game's clock.
        let mut clock_from = None;
        // ("sonra 3 saniye" too, as Ukrainian "через 3 секунди" reads.)
        let clock = idx
            .iter()
            .take(4)
            .copied()
            .filter(|&i| waits(i))
            .find_map(|k| {
                let unit_number = [
                    (k.checked_sub(1), k.checked_sub(2)),
                    (Some(k + 2), Some(k + 1)),
                ];
                unit_number.into_iter().find_map(|(u, num)| {
                    let (u, num) = (u?, num?);
                    let per = if is(w.get(u)?, &["dakika", "dk"]) {
                        60.0
                    } else if is(w.get(u)?, &["saniye", "sn"]) {
                        1.0
                    } else {
                        return None;
                    };
                    let (n, 1) = number_at(w, num)? else {
                        return None;
                    };
                    Some((k, u, num, n as f32 * per))
                })
            });
        if when.is_none()
            && let Some((k, u, num, secs)) = clock
            && idx
                .iter()
                .any(|&i| i > k.max(u) && (is_effect(&w[i]) || quote_of(&w[i]).is_some()))
        {
            for x in [k, u, num] {
                used[x] = true;
            }
            rules.push(ToldRule {
                when: format!("sonra {secs}"),
                then: Vec::new(),
            });
            rule = Some(rules.len() - 1);
            clock_from = Some(k.max(u) + 1);
        }
        // An answer to pick ("\"Evet\" ise kapı açılsın"): one more answer to the last question
        // asked, and a rule for when it is picked.
        let option = idx.iter().copied().find_map(|i| {
            let q = quote_of(&w[i])?;
            w[i].raw.ends_with("ise").then_some((i, q))
        });
        let mut option_from = None;
        if let Some((qi, q)) = option {
            let label = lines.get(q).map(|l| l.1.clone()).unwrap_or_default();
            let asked = rules
                .iter_mut()
                .rev()
                .find_map(|r| r.then.iter_mut().rev().find(|t| t.starts_with("sor ")));
            if let Some(ask) = asked
                && !label.is_empty()
            {
                ask.push_str(&format!(" / {label}"));
                let k = ask.matches(" / ").count();
                rules.push(ToldRule {
                    when: format!("{} = {k}", crate::script::ANSWER),
                    then: Vec::new(),
                });
                rule = Some(rules.len() - 1);
                used[qi] = true;
                option_from = Some(qi + 1);
            }
        }
        // "3 dakikada kaleye ulaşamazsam kaybedeyim": not a rule but the game's clock (read with
        // the rest of the game), the place reached in time to win.
        let not_in_time = when.filter(|&k| {
            let t = &w[k].text;
            ["amaz", "emez", "amadan", "emeden", "mazsa", "mezse"]
                .iter()
                .any(|n| t.contains(n))
        });
        if let Some(k) = not_in_time {
            used[k] = true;
            for &i in &idx {
                if is(&w[i], &["kaybet", "kaybed"])
                    || w[i].raw.starts_with("öl")
                    || eq(&w[i], &["içinde"])
                {
                    used[i] = true;
                }
            }
            continue;
        }
        if option_from.is_some() || clock_from.is_some() {
        } else if let Some(k) = when.filter(|&k| is(&w[k], &["yakalan"])) {
            // "yakalanırsam": when a chaser catches the character.
            used[k] = true;
            rules.push(ToldRule {
                when: "yakalandı".into(),
                then: Vec::new(),
            });
            rule = Some(rules.len() - 1);
        } else if let Some((gems, told)) = when
            .filter(|&k| !named.iter().any(|t| t.0 < k))
            .and_then(|k| gems_when(w, &idx, k))
        {
            // "2 taş toplayınca": so many of the game's gems, not how many there are.
            for i in told {
                used[i] = true;
            }
            rules.push(ToldRule {
                when: gems,
                then: Vec::new(),
            });
            rule = Some(rules.len() - 1);
        } else if let Some(k) = when {
            // "hazineyi bulunca": a treasure of its own (a thing), not gems to collect.
            if !named.iter().any(|t| t.0 < k) && k > 0 && w[k - 1].part == w[k].part && !used[k - 1]
            {
                let treasure = ["hazine", "elmas", "altın", "mücevher", "sandık"]
                    .into_iter()
                    .find(|t| {
                        let f = fold(t);
                        w[k - 1].text.starts_with(&f) && w[k - 1].text.len() <= f.len() + 3
                    });
                if let Some(t) = treasure {
                    used[k - 1] = true;
                    add(&mut things, t, false);
                    named.push((k - 1, t, false));
                }
            }
            let before = named.iter().rev().find(|t| t.0 < k);
            if let Some(&(_, name, zone)) = before {
                used[k] = true;
                let verb = if eq(&w[k], &["sonra", "zaman"]) && k > 0 {
                    used[k - 1] = true;
                    &w[k - 1]
                } else {
                    &w[k]
                };
                let reach = zone || is(verb, &["var", "ulaş", "gir", "gel", "git", "gid"]);
                let when = if reach && zone {
                    format!("ulaştı {name}")
                } else {
                    format!("aldı {name}")
                };
                rules.push(ToldRule {
                    when,
                    then: Vec::new(),
                });
                rule = Some(rules.len() - 1);
            }
        } else if !named.is_empty()
            || idx
                .iter()
                .any(|&i| is_effect(&w[i]) || quote_of(&w[i]).is_some())
            // "…, 10 altın kazan", "…, get 10 gold": a number won or lost.
            || idx.iter().any(|&i| {
                number_at(w, i).is_some()
                    && idx.iter().any(|&j| {
                        is(&w[j], &["kazan", "ekle", "kaybet", "kaybed", "gelsin"])
                            || eq(&w[j], &["al", "alayım", "alsın"])
                    })
            })
        {
            rule = last;
        }
        // A line said before any rule: said at the start.
        if rule.is_none() && idx.iter().any(|&i| quote_of(&w[i]).is_some()) {
            for &i in &idx {
                if eq(
                    &w[i],
                    &["başta", "başlangıçta", "önce", "ilk", "başında", "girişte"],
                ) {
                    used[i] = true;
                }
            }
            rules.push(ToldRule {
                when: "süre 0".into(),
                then: Vec::new(),
            });
            rule = Some(rules.len() - 1);
        }
        let Some(r) = rule else {
            continue;
        };
        last = Some(r);
        // What happens: everything after the "when" in this part (all of it in a part that adds
        // to the last rule).
        let from = option_from
            .or(clock_from)
            .unwrap_or_else(|| when.map_or(0, |k| k + 1));
        let cond = rules[r].when.split_once(' ').map(|c| c.1.to_string());
        // Each action with the word it was told at, so they keep the order told (a wait puts
        // off only what comes after it).
        let mut then: Vec<(usize, String)> = Vec::new();
        let rest: Vec<usize> = idx.iter().copied().filter(|&i| i >= from).collect();
        let show_word = |x: &Word| {
            is(x, &["aç", "görün", "göster", "belir", "ortaya"])
                || eq(x, &["çıksın", "çıkar", "çıkıyor", "çıktı"])
        };
        let hide_word = |x: &Word| is(x, &["kapan", "kaybol", "gizlen", "silin", "yok"]);
        let blow_word = |x: &Word| is(x, &["patla", "infilak", "çök", "yıkıl", "devril", "yık"]);
        let shows = rest.iter().any(|&i| show_word(&w[i]));
        let hides = rest.iter().any(|&i| hide_word(&w[i]) || blow_word(&w[i]));
        if shows || hides {
            for &(i, n, _) in &named {
                // The thing of the "when" itself: blown up or hidden, not shown (it is there).
                let own = Some(n.to_string()) == cond;
                if i < from && !own {
                    continue;
                }
                // ... and only if it is the thing just before that word ("köprüye gelince
                // köprü patlasın"; not "anahtarı alınca kapı patlasın").
                if own {
                    let verb = rest
                        .iter()
                        .copied()
                        .find(|&j| j > i && (hide_word(&w[j]) || blow_word(&w[j])));
                    if verb != Some(i + 1) {
                        continue;
                    }
                }
                // The verb that goes with the thing: the next one told, else the one before.
                let verb = rest
                    .iter()
                    .copied()
                    .filter(|&j| j > i)
                    .chain(rest.iter().copied().filter(|&j| j < i).rev())
                    .find(|&j| show_word(&w[j]) || hide_word(&w[j]) || blow_word(&w[j]));
                let Some(v) = verb else { continue };
                used[v] = true;
                if blow_word(&w[v]) {
                    then.push((i, format!("patlat {n}")));
                } else if show_word(&w[v]) {
                    then.push((i, format!("göster {n}")));
                    if let Some(t) = things.iter_mut().find(|t| t.name == n) {
                        t.hidden = true;
                    }
                } else {
                    then.push((i, format!("gizle {n}")));
                }
            }
        }
        let life = rest
            .iter()
            .any(|&i| eq(&w[i], &["can", "canım", "canı", "hak"]));
        // Actions told in other words: counted numbers ("10 altın kazan"), lives lost, more
        // chasers, being put at a place, night, the weather, going faster.
        let done = more_actions(w, &rest, &named, cond.as_deref(), used, &mut then);
        for &i in &rest {
            if done.contains(&i) {
                continue;
            }
            let x = &w[i];
            // "5 saniye sonra": what is told after it waits.
            let wait = if eq(x, &["sonra", "geçince"]) {
                let unit = |k: usize| {
                    w.get(k).filter(|u| u.part == x.part).and_then(|u| {
                        if is(u, &["saniye", "sn"]) {
                            Some(1.0)
                        } else if is(u, &["dakika", "dk"]) {
                            Some(60.0)
                        } else {
                            None
                        }
                    })
                };
                // "5 saniye sonra", or "sonra 5 saniye" (as Ukrainian "через 5 секунд" reads).
                [
                    (i.checked_sub(1), i.checked_sub(2)),
                    (Some(i + 2), Some(i + 1)),
                ]
                .into_iter()
                .find_map(|(u, n)| {
                    let (u, n) = (u?, n?);
                    let per = unit(u)?;
                    let (count, len) = number_at(w, n).filter(|&(_, len)| len == 1)?;
                    used[u] = true;
                    used[n] = true;
                    let _ = len;
                    Some(count as f32 * per)
                })
            } else {
                None
            };
            if let Some(secs) = wait {
                then.push((i, format!("bekle {secs}")));
                used[i] = true;
                continue;
            }
            let did = if let Some(q) = quote_of(x) {
                if let Some((who, said)) = lines.get(q).filter(|l| !l.1.is_empty()) {
                    // Said after "talk to someone": they say it.
                    let who = who.clone().or_else(|| {
                        let n = rules[r].when.strip_prefix("ulaştı ")?;
                        things
                            .iter()
                            .any(|t| t.name == n && t.person)
                            .then(|| title(n))
                    });
                    // "… diye sorsun": a question, its answers told after it.
                    let ask = x.raw.ends_with("sor");
                    let verb = if ask { "sor" } else { "söyle" };
                    then.push((
                        i,
                        match who {
                            Some(n) => format!("{verb} {n}: {said}"),
                            None => format!("{verb} {said}"),
                        },
                    ));
                }
                true
            } else if show_word(x) || hide_word(x) {
                used[i] || shows || hides
            } else if is(x, &["kazan", "bitir"]) && !life {
                then.push((i, "kazan".into()));
                true
            } else if is(x, &["kaybet", "kaybed"]) || x.raw.starts_with("öl") {
                then.push((i, "kaybet".into()));
                true
            } else if is(
                x,
                &[
                    "kovala", "peşim", "peşine", "saldır", "zombi", "polis", "düşman", "canavar",
                ],
            ) {
                if !then.iter().any(|t| t.1.starts_with("kovalayan")) {
                    then.push((i, "kovalayan +8".into()));
                }
                true
            } else if eq(x, &["can", "canım", "canı", "hak"]) {
                then.push((i, "can +1".into()));
                true
            } else if is(x, &["kazan"]) && life {
                true
            } else if is(x, &["süre", "zaman"]) {
                then.push((i, "süre +30".into()));
                true
            } else {
                false
            };
            if did {
                used[i] = true;
            }
        }
        then.sort_by_key(|t| t.0);
        then.dedup_by(|a, b| a.1 == b.1);
        // A wait with nothing after it waits for nothing.
        while then.last().is_some_and(|t| t.1.starts_with("bekle ")) {
            then.pop();
        }
        rules[r].then.extend(then.into_iter().map(|t| t.1));
    }
    // A question told with fewer than two answers is only said; more than four, cut to four.
    for t in rules.iter_mut().flat_map(|r| r.then.iter_mut()) {
        if let Some(q) = t.strip_prefix("sor ") {
            let parts: Vec<&str> = q.split(" / ").collect();
            *t = match parts.len() {
                0..=2 => format!("söyle {}", parts[0]),
                3..=5 => t.clone(),
                _ => format!("sor {}", parts[..5].join(" / ")),
            };
        }
    }
    // Someone to talk to with nothing said: they say "…".
    for r in &mut rules {
        if let Some(n) = r.when.strip_prefix("ulaştı ")
            && r.then.is_empty()
            && things.iter().any(|t| t.name == n && t.person)
        {
            r.then.push(format!("söyle {}: …", title(n)));
        }
    }
    rules.retain(|r| !r.then.is_empty());
    // Not said how it is won: reaching the last place told, or else taking everything.
    if !things.is_empty() && !rules.iter().any(|r| r.then.iter().any(|t| t == "kazan")) {
        let zone = things
            .iter()
            .rev()
            .find(|t| t.zone && !t.person)
            .map(|t| t.name.clone());
        let item = things.iter().find(|t| !t.zone).map(|t| t.name.clone());
        let locked = things.iter().any(|t| t.needs.is_some());
        match (item, zone) {
            // A thing and a place, nothing else said: the thing opens the place.
            (Some(i), Some(z)) if rules.is_empty() && !locked => {
                rules.push(ToldRule {
                    when: format!("aldı {i}"),
                    then: vec![
                        format!("göster {z}"),
                        format!("söyle {} açıldı!", title(&z)),
                    ],
                });
                if let Some(t) = things.iter_mut().find(|t| t.name == z) {
                    t.hidden = true;
                }
                rules.push(ToldRule {
                    when: format!("ulaştı {z}"),
                    then: vec!["kazan".into()],
                });
            }
            (_, Some(z)) => rules.push(ToldRule {
                when: format!("ulaştı {z}"),
                then: vec!["kazan".into()],
            }),
            (Some(_), None) => rules.push(ToldRule {
                when: "hepsi".into(),
                then: vec!["kazan".into()],
            }),
            (None, None) => {}
        }
    }
    // Places: the first things taken far away, places half-way.
    let mut k = 0;
    for t in &mut things {
        t.metres = if t.person {
            40.0
        } else if t.zone {
            80.0
        } else {
            k += 1;
            [200.0, 130.0, 160.0, 100.0][(k - 1) % 4]
        };
    }
    (things, rules)
}

/// A word that says what a rule does (for a part that only adds to the last rule).
fn is_effect(w: &Word) -> bool {
    is(
        w,
        &[
            "aç",
            "görün",
            "göster",
            "kazan",
            "kaybet",
            "kovala",
            "peşim",
            "saldır",
            "zombi",
            "polis",
            "düşman",
            "canavar",
            "yağmur",
            "sağanak",
            "ışınla",
            "hızlan",
            "hızlı",
            "yavaş",
            "yavaşla",
            "patla",
            "çök",
            "gizlen",
            "kaybol",
        ],
    ) || eq(w, &["gelsin", "kar", "gece", "gündüz", "sabah"])
}

/// A word with its first letter in capitals, not in Turkish.
fn capital(s: &str) -> String {
    let mut c = s.chars();
    c.next()
        .map(|f| f.to_uppercase().collect::<String>() + c.as_str())
        .unwrap_or_default()
}

/// A word with its first letter in capitals (a Turkish "i" becomes "İ").
pub fn title(s: &str) -> String {
    let mut c = s.chars();
    match c.next() {
        Some('i') => "İ".to_string() + c.as_str(),
        Some('ı') => "I".to_string() + c.as_str(),
        Some(f) => f.to_uppercase().collect::<String>() + c.as_str(),
        None => String::new(),
    }
}

/// A character told in English or Ukrainian, taken out of the text: after "as" ("play as a
/// giant knight with a red hat"), "character" or "hero" ("my character is a pink elephant"),
/// "за" ("грати за велетенського лицаря") or "персонаж" ("мій персонаж — маленький слон"), up
/// to the end of the sentence's part.
pub fn look_of(text: &str) -> (String, Option<crate::kilik::Look>) {
    use crate::kilik::Look;
    let words: Vec<(usize, &str)> = text
        .split_inclusive(char::is_whitespace)
        .scan(0, |at, w| {
            let start = *at;
            *at += w.len();
            Some((start, w))
        })
        .collect();
    let clean = |w: &str| fold(w.trim().trim_matches(|c: char| !c.is_alphanumeric()));
    let ends = |w: &str| w.trim_end().ends_with([',', '.', ';', '!', '?', ':']);
    for (i, (_, w)) in words.iter().enumerate() {
        let lw = clean(w);
        let after_play = i > 0
            && [
                "play",
                "playing",
                "грати",
                "граю",
                "гратиму",
                "грай",
                "зіграти",
            ]
            .contains(&clean(words[i - 1].1).as_str());
        let anchor = (lw == "as" && (after_play || i + 1 < words.len()))
            || ["character", "hero", "персонаж", "герой", "героєм"].contains(&lw.as_str())
            || ((lw == "за" || lw == "як") && after_play);
        if !anchor || ends(w) && !w.trim_end().ends_with(':') {
            continue;
        }
        let mut j = i + 1;
        let mut said = Vec::new();
        while j < words.len() {
            let x = clean(words[j].1);
            let filler = ["is", "be", "will", "буде", "це", "—", "-", ""].contains(&x.as_str());
            if !filler && !Look::is_word(&x) {
                break;
            }
            if !filler {
                said.push(x);
            }
            j += 1;
            if ends(words[j - 1].1) {
                break;
            }
        }
        let read: Vec<&str> = said.iter().map(String::as_str).collect();
        if let Some(look) = Look::read(&read) {
            let (a, b) = (words[i].0, words[j - 1].0 + words[j - 1].1.len());
            let rest = format!("{} {}", &text[..a], &text[b..]);
            return (
                rest.split_whitespace().collect::<Vec<_>>().join(" "),
                Some(look),
            );
        }
    }
    (text.to_string(), None)
}

/// The game's own character of a kind, to play as where a told one cannot be made.
fn fallback(base: &str) -> Option<&'static str> {
    [
        "şövalye",
        "korsan",
        "ninja",
        "iskelet",
        "kedi",
        "köpek",
        "tavşan",
        "at",
        "kurt",
    ]
    .into_iter()
    .find(|b| *b == base)
}

/// A character told in words: before "olarak"/"olayım" ("kırmızı şapkalı dev bir şövalye
/// olarak oyna"), or after "karakter"/"kahraman" ("karakterim mavi gömlekli şişman bir adam
/// olsun"). Its words are marked used, all but the kind before "olarak" (the rest of `read`
/// takes that, for whom to play as). Gives the character, and whether the kind was taken here
/// (then whom to play as is not set by the rest).
fn look_told(w: &[Word], used: &mut [bool]) -> Option<(crate::kilik::Look, bool)> {
    use crate::kilik::Look;
    for i in 0..w.len() {
        let before = is(&w[i], &["olarak", "olayım", "olsam", "oynayayım"])
            || eq(&w[i], &["ol", "olalım", "olayim"]);
        let after = is(&w[i], &["karakter", "kahraman"]);
        if !before && !after {
            continue;
        }
        let span: Vec<usize> = if before {
            let mut j = i;
            while j > 0 && Look::is_word(&w[j - 1].text) {
                j -= 1;
            }
            (j..i).collect()
        } else {
            (i + 1..w.len())
                .take_while(|&j| Look::is_word(&w[j].text))
                .collect()
        };
        let words: Vec<&str> = span.iter().map(|&j| w[j].text.as_str()).collect();
        let Some(look) = Look::read(&words) else {
            continue;
        };
        // Whether the rest of `read` takes the kind (the game's own, just before "olarak").
        let theirs = before
            && i > 0
            && fallback(look.base).is_some()
            && crate::kilik::kind(&w[i - 1].text) == Some(look.base);
        for &j in &span {
            if !(theirs && j == i - 1) {
                used[j] = true;
            }
        }
        if !theirs {
            used[i] = true;
            if after && let Some(u) = used.get_mut(span.last().map_or(i, |&l| l) + 1) {
                *u |= w
                    .get(span.last().map_or(i, |&l| l) + 1)
                    .is_some_and(|x| is(x, &["olsun"]) || eq(x, &["ol"]));
            }
        }
        return Some((look, !theirs));
    }
    None
}

/// Understands a description of a game.
pub fn describe(text: &str) -> Plan {
    let (text, place) = place_of(text);
    let (text, lines) = quotes(&text, true);
    let mut p = read(&text, &lines);
    p.told_place(place);
    p
}

/// The real place a description names, taken out of it: a name written with a capital and its
/// ending after an apostrophe ("Messina'da", "New York'ta", "Kadıköy'de", "Roma'dan"), or after
/// "in"/"at" in English ("in Messina"), or after "yer:", "harita:", "place:" or "місто:".
/// The name's words are its capitalised words (not a common word that starts a sentence:
/// "Gece New York'ta").
pub fn place_of(text: &str) -> (String, Option<String>) {
    let endings = [
        "da", "de", "ta", "te", "dan", "den", "tan", "ten", "nda", "nde", "ında", "inde", "unda",
        "ünde", "ya", "ye", "a", "e",
    ];
    let words: Vec<(usize, &str)> = text
        .split_inclusive(char::is_whitespace)
        .scan(0, |at, w| {
            let start = *at;
            *at += w.len();
            Some((start, w))
        })
        .collect();
    let capital = |w: &str| w.chars().next().is_some_and(char::is_uppercase);
    let clean = |w: &str| {
        w.trim()
            .trim_matches(|c: char| ",.;:!?()\"«»“”".contains(c))
            .to_string()
    };
    // Whether word `i` starts a sentence.
    let starts = |i: usize| {
        i == 0
            || words[i - 1]
                .1
                .trim_end()
                .ends_with(|c: char| ".!?\n".contains(c))
    };
    let take = |from: usize, to: usize, name: String| {
        let (a, b) = (words[from].0, words[to].0 + words[to].1.len());
        let rest = format!("{} {}", &text[..a], &text[b..]);
        let name: String = name
            .chars()
            .filter(|c| !"\"\\\n\r".contains(*c))
            .take(80)
            .collect();
        (
            rest.split_whitespace().collect::<Vec<_>>().join(" "),
            Some(name),
        )
    };
    for (i, (_, w)) in words.iter().enumerate() {
        let w = clean(w);
        // "yer: Messina", "harita: Kadıköy, İstanbul" (to the end of the part).
        let lw = w.to_lowercase();
        if ["yer:", "harita:", "place:", "map:", "місто:", "мапа:"].contains(&lw.as_str())
            || (["yer", "harita", "place", "map", "місто", "мапа"].contains(&lw.as_str())
                && words[i].1.trim_end().ends_with(':'))
        {
            let mut j = i + 1;
            let mut name = Vec::new();
            while j < words.len() {
                let raw = words[j].1.trim_end();
                name.push(raw.trim_end_matches(['.', ';', '!', '?']).to_string());
                if raw.ends_with(['.', ';', '!', '?']) {
                    break;
                }
                j += 1;
            }
            let name = name.join(" ").trim_end_matches(',').to_string();
            if !name.is_empty() {
                return take(i, j.min(words.len() - 1), name);
            }
        }
        // "Messina'da".
        if let Some((stem, end)) = w.split_once(['\'', '’'])
            && capital(stem)
            && endings.contains(&end.to_lowercase().as_str())
        {
            let mut first = i;
            let mut name = vec![stem.to_string()];
            // Words that start a sentence anyway, never a place's.
            let common = [
                "gece",
                "gündüz",
                "sabah",
                "akşam",
                "öğle",
                "bu",
                "bir",
                "karlı",
                "yağmurlu",
                "sisli",
                "kar",
                "yağmur",
                "ben",
                "biz",
                "the",
                "a",
                "at",
                "night",
                "day",
            ];
            while first > 0 {
                let before = clean(words[first - 1].1);
                if !capital(&before)
                    || words[first - 1].1.trim_end().ends_with(',')
                    || (starts(first - 1) && common.contains(&before.to_lowercase().as_str()))
                {
                    break;
                }
                name.insert(0, before);
                first -= 1;
            }
            return take(first, i, name.join(" "));
        }
        // "in Messina", "at Piazza Duomo".
        if ["in", "at"].contains(&lw.as_str()) && i + 1 < words.len() {
            let mut j = i + 1;
            let mut name = Vec::new();
            while j < words.len() && capital(&clean(words[j].1)) {
                let raw = words[j].1.trim_end();
                // "Shibuya, Tokyo": the town it is in goes with it, or another Shibuya is found.
                let more = raw.ends_with(',')
                    && words.get(j + 1).is_some_and(|n| capital(&clean(n.1)))
                    && !name.iter().any(|n: &String| n.ends_with(','));
                name.push(clean(words[j].1) + if more { "," } else { "" });
                if raw.ends_with([',', '.', ';', '!', '?']) && !more {
                    break;
                }
                j += 1;
            }
            if !name.is_empty() {
                return take(i, i + name.len(), name.join(" "));
            }
        }
    }
    (text.to_string(), None)
}

/// A game told in Turkish, its quoted lines taken out already.
fn read(text: &str, lines: &[(Option<String>, String)]) -> Plan {
    let w = words(text);
    let mut p = Plan::default();
    let mut used = vec![false; w.len()];
    let parts = w.last().map_or(0, |l| l.part + 1);
    let mut not_part = vec![false; parts];
    for (i, word) in w.iter().enumerate() {
        if says_not(word) {
            not_part[word.part] = true;
            used[i] = true;
        }
    }
    // What chases, said anywhere: how the chasers look.
    // Not one told as the one played ("şövalye olarak oynayayım").
    let played = |i: usize| {
        w.get(i + 1).is_some_and(|n| {
            is(n, &["olarak", "olayım", "olsam", "olup", "oyna"])
                || eq(n, &["ol", "olalım", "olayim"])
        })
    };
    let figure = |x: &Word| is(x, &["iskelet", "şövalye", "sovalye", "korsan", "ninja"]);
    p.chaser_look = w
        .iter()
        .enumerate()
        .filter(|&(i, x)| !(played(i) && (figure(x) || eq(x, &WOLF))))
        .find_map(|(i, x)| {
            if eq(x, &WOLF) {
                return wolves_chase(&w, i).then_some("kurt");
            }
            [
                ("zombi", "zombi"),
                ("canavar", "zombi"),
                ("yaratık", "zombi"),
                ("polis", "polis"),
                ("asker", "asker"),
                ("hayalet", "hayalet"),
                ("haydut", "haydut"),
                ("katil", "haydut"),
                ("düşman", "haydut"),
                ("iskelet", "iskelet"),
                ("şövalye", "şövalye"),
                ("sovalye", "şövalye"),
                ("korsan", "korsan"),
                ("ninja", "ninja"),
            ]
            .iter()
            .find(|(stem, _)| x.text.starts_with(&fold(stem)))
            .map(|(_, look)| *look)
        });
    // A character told in words.
    if let Some((look, own)) = look_told(&w, &mut used) {
        p.player = true;
        if own {
            p.play_as = look.near().and_then(fallback);
        }
        p.look = Some(look);
    }
    // Things to knock about, before the story takes "kapı" for a door of its own.
    p.props = props_told(&w, &mut used, &not_part);
    let drift = w
        .iter()
        .any(|x| is_drift(x) && !not_part.get(x.part).is_some_and(|n| *n));
    let (things, mut rules) = story(&w, &mut used, lines);
    if drift {
        drift_rules(&w, &mut used, &mut rules);
    }
    let ruled = !things.is_empty() || !rules.is_empty();
    p.things = things;
    p.rules = rules;
    let mut notes: Vec<String> = Vec::new();
    let mut base: Option<Base> = None;
    let (mut heavy, mut light, mut foggy) = (false, false, false);
    let (mut player_off, mut goal_off) = (false, false);
    let (mut threat, mut survive, mut race, mut reach) = (false, false, false, false);
    // Whether gems were asked for (a clock or lives alone make a goal, but not what it is).
    let mut gems_said = false;
    let (mut short, mut long, mut easy, mut hard) = (false, false, false, false);
    let new_goal = |collect| Goal {
        collect,
        seconds: None,
        lives: None,
        reach: false,
        ordered: false,
    };
    for (loose, i) in [false, true]
        .into_iter()
        .flat_map(|l| (0..w.len()).map(move |i| (l, i)))
    {
        let word = &w[i];
        LOOSE.set(loose);
        if used[i] {
            continue;
        }
        let not = not_part[word.part] || without(word);
        let hit = &mut true;
        // The map.
        // "boş (bir) alan": the word that says the field is empty, if there is one.
        let empty = (1..=2)
            .filter(|&k| i >= k)
            .map(|k| i - k)
            .take_while(|&j| j + 1 == i || eq(&w[j + 1], &["bir"]))
            .find(|&j| eq(&w[j], &["boş", "düz", "açık", "yeşil"]));
        if is(word, &["çayır", "çimen", "düzlük", "tarla"])
            || (is(word, &["alan", "arazi"]) && empty.is_some())
        {
            base = Some(Base::Alan);
            if let Some(j) = empty {
                used[j] = true;
            }
        } else if is(word, &["tepe", "yokuş", "malatya", "yamaç"])
            || eq(word, &["dağ", "dağda", "dağlık"])
        {
            base = Some(Base::Tepe);
        } else if is(
            word,
            &[
                "harabe",
                "yıkık",
                "kıyamet",
                "enkaz",
                "savaş",
                "terk",
                "yıkıntı",
                "apokalips",
            ],
        ) {
            base = Some(Base::Harabe);
        } else if is(
            word,
            &[
                "mahalle", "şehir", "kasaba", "sokak", "cadde", "merkez", "kent",
            ],
        ) {
            base.get_or_insert(Base::Mahalle);
        } else if let Some(name) = if is(word, &["orman"]) {
            Some("Orman")
        } else if is(word, &["sahil", "deniz", "plaj", "kumsal"]) {
            Some("Sahil")
        } else if eq(word, &["çöl", "çölde", "çölün"]) {
            Some("Çöl")
        } else if eq(word, &["köy", "köyde", "köyden", "köye", "köyün"]) {
            Some("Köy")
        } else {
            None
        } {
            base.get_or_insert(Base::Mahalle);
            notes.push(format!("{name} haritası henüz yok; yerine mahalle"));
        }
        // Day or night.
        else if is(word, &["gece", "akşam", "karanlık"]) {
            p.night = !not;
        } else if is(word, &["gündüz", "sabah", "öğle", "aydınlık"]) {
            p.night = not;
        }
        // The weather ("kar" but not "karakter", "karanlık", "karşı").
        else if is(word, &["yağmur", "sağanak"]) {
            if not {
                p.weather = None;
            } else {
                p.weather = Some(("rain", 0.0));
                heavy |= is(word, &["sağanak"]);
            }
        } else if eq(
            word,
            &[
                "kar", "karı", "karla", "karda", "kış", "kışın", "kışta", "karsız",
            ],
        ) || is(word, &["karlı", "kardan", "tipi"])
        {
            if not {
                p.weather = None;
            } else {
                p.weather = Some(("snow", 0.0));
                heavy |= is(word, &["tipi"]);
            }
        } else if eq(word, &["sis", "sisli", "pus", "puslu"]) {
            if !not {
                p.weather.get_or_insert(("rain", 0.0));
                foggy = true;
                notes.push("Sis henüz yok; yerine hafif yağmur (hava puslanır)".into());
            }
        } else if is(word, &["fırtına"]) {
            if !not {
                p.weather.get_or_insert(("rain", 0.0));
                heavy = true;
            }
        } else if is(word, &["güneş", "açık"]) {
            if !not {
                p.weather = None;
            }
        } else if eq(word, &["hafif", "çisenti", "serpiştir", "serpiştiriyor"]) {
            light = true;
        } else if is(word, &["şiddetli", "yoğun"]) {
            heavy = true;
        }
        // People.
        else if is(
            word,
            &[
                "robot", "kişi", "insan", "yaya", "adam", "kadın", "çocuk", "nüfus",
            ],
        ) {
            p.walkers = if not {
                1
            } else {
                match much(&w, i, &mut used) {
                    Some(Much::Num(n)) => n,
                    Some(Much::Many) => 200,
                    Some(Much::Few) => 20,
                    None => p.walkers,
                }
            };
        } else if is(
            word,
            &[
                "zombi",
                "canavar",
                "düşman",
                "polis",
                "hayalet",
                "yaratık",
                "asker",
                "haydut",
                "katil",
                "kovala",
                "iskelet",
                "şövalye",
                "sovalye",
                "korsan",
                "ninja",
            ],
        ) && !(played(i)
            && is(word, &["iskelet", "şövalye", "sovalye", "korsan", "ninja"]))
            || (eq(word, &WOLF) && wolves_chase(&w, i) && !played(i))
        {
            if !not {
                threat = true;
                p.chasers = match much(&w, i, &mut used) {
                    Some(Much::Num(n)) => n,
                    Some(Much::Many) => 20,
                    Some(Much::Few) => 3,
                    None => p.chasers.max(8),
                };
            } else {
                p.chasers = 0;
            }
        } else if is(word, &["kalabal", "izdiham"]) {
            p.walkers = if not { 15 } else { p.walkers.max(250) };
        } else if is(word, &["tenha", "ıssız", "sessiz", "sakin"]) || eq(word, &["boş", "bomboş"])
        {
            p.walkers = 15;
        }
        // Neon signs: they are for the night, unless the day was asked for.
        else if is(word, &["neon"]) {
            p.neon = !not;
        }
        // Drifting: in a car from the start (see `drift_rules`).
        else if is_drift(word) {
            p.drift = !not;
            p.player |= !not;
        }
        // Cars.
        else if is(word, &["araba", "araç", "otomobil", "taşıt"]) {
            // ("drift arabası": the one driven, not more on the roads.)
            let own = drift && !not && much(&w, i, &mut used.clone()).is_none();
            p.cars = if own {
                p.cars
            } else if not {
                0
            } else {
                match much(&w, i, &mut used) {
                    Some(Much::Num(n)) => n,
                    Some(Much::Many) => 40,
                    Some(Much::Few) => 5,
                    None => 12,
                }
            };
        } else if is(word, &["trafik"]) {
            p.cars = if not { 0 } else { p.cars.max(20) };
        } else if eq(
            word,
            &[
                "sür",
                "süreyim",
                "sürelim",
                "sürmek",
                "sürebileyim",
                "sürmeli",
            ],
        ) {
            // Driving: a character to play, and cars to get into.
            p.player = true;
            p.cars = p.cars.max(if drift { 0 } else { 12 });
        }
        // Someone to play as, or only watching.
        else if is(
            word,
            &[
                "oyna",
                "karakter",
                "kahraman",
                "kontrol",
                "yönet",
                "gezeyim",
                "dolaşayım",
            ],
        ) {
            p.player = !not;
            player_off = not;
        } else if is(word, &["izle", "seyret"]) {
            // Watching is the default.
        }
        // The goal: things to collect, a clock, lives.
        else if is(
            word,
            &[
                "taş",
                "elmas",
                "altın",
                "hazine",
                "mücevher",
                "jeton",
                "erzak",
                "yemek",
                "yıldız",
                "coin",
                "meyve",
                "nokta",
                "checkpoint",
                "bayrak",
            ],
        ) || eq(word, &["para", "parayı", "paralar", "paraları"])
        {
            if not {
                p.goal = None;
                goal_off = true;
            } else {
                let n = match much(&w, i, &mut used) {
                    Some(Much::Num(n)) => n,
                    Some(Much::Many) => 25,
                    Some(Much::Few) => 5,
                    None => p.goal.map_or(10, |g| g.collect),
                };
                let g = p.goal.get_or_insert(new_goal(n));
                g.collect = n;
                gems_said = true;
                if !is(word, &["taş", "nokta", "checkpoint", "bayrak"]) {
                    notes.push("Toplanacak her şey taş olarak konur".into());
                }
            }
        } else if is(word, &["topla", "biriktir"]) || eq(word, &["bul", "bulayım", "bulmak"]) {
            // ("5000 drift puanı topla" is not about gems.)
            let points = drift
                && w.iter()
                    .any(|x| x.part == word.part && counted(x).is_some());
            if !not && !goal_off && !points {
                p.goal.get_or_insert(new_goal(10));
                gems_said = true;
            }
        } else if let Some(unit) = if is(word, &["dakika"]) || eq(word, &["dk", "dak"]) {
            Some(60.0)
        } else if is(word, &["saniye"]) || eq(word, &["sn", "san"]) {
            Some(1.0)
        } else {
            None
        } {
            if let Some(Much::Num(n)) = much(&w, i, &mut used) {
                let g = p.goal.get_or_insert(new_goal(10));
                g.seconds = Some(n as f32 * unit);
            } else {
                *hit = false;
            }
        } else if eq(
            word,
            &["can", "canı", "canım", "canla", "hak", "hakkı", "hakkım"],
        ) {
            if let Some(Much::Num(n)) = much(&w, i, &mut used) {
                let g = p.goal.get_or_insert(new_goal(10));
                g.lives = Some(n as u32);
            } else {
                *hit = false;
            }
        } else if is(word, &["yakalan", "dokunma", "çarpma", "değme"]) {
            threat = true;
        } else if is(word, &["ulaş", "hedef", "varış", "varmak", "varayım"])
            || eq(word, &["git", "gideyim", "gitmek", "gitmeli"])
        {
            reach = !not;
        } else if is(word, &["hayatta", "dayan", "kurtul", "kaçış"])
            || eq(word, &["kaç", "kaçayım", "kaçmak", "kaçmalı"])
        {
            survive = true;
        } else if is(word, &["yarış", "parkur"]) {
            race = true;
        } else if eq(word, &["kısa"]) {
            short = true;
        } else if eq(word, &["uzun"]) {
            long = true;
        } else if is(word, &["kolay", "basit", "rahat"]) {
            easy = true;
        } else if eq(word, &["zor", "zorlu", "çetin", "imkansız", "imkânsız"]) {
            hard = true;
        }
        // Asked for, but not in the engine yet.
        else if is(word, &["silah", "tüfek", "tabanca", "kılıç", "bıçak"])
            || eq(word, &["ateş", "ateşle", "vur", "vurayım"])
        {
            // The character has a sword and a pistol (its "savur" and "ateş").
            p.player = true;
        } else if let Some(who) = {
            // Playing as an animal: "tavşan olarak oynayayım", "köpek olayım", "kediyi
            // oynayayım", or just "tavşan" (there are no rabbits about otherwise).
            let who = if is(word, &["tavşan"]) {
                Some("tavşan")
            } else if is(word, &["köpek", "köpe", "kuçu"]) {
                Some("köpek")
            } else if is(word, &["kedi", "pisi"]) {
                Some("kedi")
            } else if eq(word, &HORSE) {
                Some("at")
            } else if eq(word, &WOLF) {
                Some("kurt")
            } else if is(word, &["insan", "adam"]) {
                Some("insan")
            } else if is(word, &["iskelet"]) {
                Some("iskelet")
            } else if is(word, &["şövalye", "sovalye"]) {
                Some("şövalye")
            } else if is(word, &["korsan"]) {
                Some("korsan")
            } else if is(word, &["ninja"]) {
                Some("ninja")
            } else {
                None
            };
            let next = w.get(i + 1).is_some_and(|n| {
                is(n, &["olarak", "olayım", "olsam", "olup", "oyna"])
                    || eq(n, &["ol", "olalım", "olayim"])
            });
            who.filter(|&x| next || x == "tavşan")
        } {
            p.player = true;
            p.play_as = (who != "insan").then_some(who);
            if let Some(u) = used.get_mut(i + 1) {
                *u = true;
            }
        } else if is(word, &["köpek", "köpe", "kedi", "hayvan", "kuçu", "pisi"])
            || eq(word, &HORSE)
            || (eq(word, &WOLF) && !wolves_chase(&w, i))
        {
            // Animals walking about: dogs, or cats, horses or wolves if they are said.
            if is(word, &["kedi", "pisi"]) {
                p.animal = "kedi";
            } else if is(word, &["köpek", "köpe", "kuçu"]) {
                p.animal = "köpek";
            } else if eq(word, &HORSE) {
                p.animal = "at";
            } else if eq(word, &WOLF) {
                p.animal = "kurt";
            }
            p.animals = if not {
                0
            } else {
                match much(&w, i, &mut used) {
                    Some(Much::Num(n)) => n.min(40),
                    Some(Much::Many) => 20,
                    Some(Much::Few) => 3,
                    None => p.animals.max(6),
                }
            };
        } else if is(
            word,
            &["uçak", "helikopter", "uçmak", "uçayım", "uçalım", "uçuş"],
        ) || eq(word, &["uç", "uçsun"])
        {
            // Flying: a helicopter for the character (a plane is flown as one too).
            p.heli = !not;
            p.player |= !not;
            if is(word, &["uçak"]) && !not {
                notes.push("Uçak yerine helikopter var: yerinde kalkar, her yere iner".into());
            }
        } else if let Some(n) = if is(word, &["arkadaş", "online", "oyunculu"]) {
            Some("Birden çok oyuncu henüz yok")
        } else if is(word, &["kaydet", "kayıt"]) {
            Some("Kaydetme henüz yok")
        } else {
            None
        } {
            notes.push(n.into());
        } else {
            *hit = false;
        }
        if *hit {
            used[i] = true;
        }
    }

    LOOSE.set(false);
    // What the words together mean.
    if let Some(b) = base {
        p.base = b;
    }
    if let Some((kind, _)) = p.weather {
        let amount = if heavy {
            1.0
        } else if light || foggy {
            0.4
        } else {
            0.7
        };
        p.weather = Some((kind, amount));
    }
    if p.weather.is_none() {
        // Fog turned into rain, and the rain turned off again: no word about fog.
        notes.retain(|n| !n.starts_with("Sis"));
    }
    // Someone to get away from, and someone to play: holding out is the game, unless another
    // goal was given.
    let chased = p.chasers > 0 && !player_off;
    if !goal_off && !gems_said && (survive || chased) && !reach && !race {
        p.goal.get_or_insert(new_goal(0)).collect = 0;
    }
    // Rules about gems need gems: as many as the last of them waits for, and five at least.
    // (With a number each gem adds to and a rule waiting for it, enough to get there.)
    let each: Vec<(&str, f32)> = p
        .rules
        .iter()
        .filter(|r| r.when == "her topladı")
        .flat_map(|r| &r.then)
        .filter_map(|t| t.split_once(" +"))
        .filter_map(|(n, by)| Some((n, by.parse().ok().filter(|b| *b > 0.0)?)))
        .collect();
    let any_item = p.things.iter().any(|t| !t.zone);
    let waited = p
        .rules
        .iter()
        .filter_map(|r| {
            if let Some((name, n)) = r.when.split_once(" >= ") {
                let (_, by) = each.iter().find(|e| e.0 == name)?;
                return Some((n.parse::<f32>().ok()? / by).ceil() as usize);
            }
            match r.when.split_once(' ') {
                Some(("topladı", n)) => n.parse().ok(),
                Some(("her", "topladı")) => Some(1),
                // "all the gems": as many as were told, or ten.
                None if r.when == "hepsi" && !any_item => Some(if gems_said { 1 } else { 10 }),
                _ => None,
            }
        })
        .max();
    if let Some(n) = waited
        && !goal_off
        && !player_off
        && !reach
    {
        let g = p.goal.get_or_insert(new_goal(0));
        g.collect = if gems_said {
            g.collect.max(n)
        } else {
            n.max(5)
        };
        gems_said = true;
    }
    // A story: its own rules are the game (gems told too are still to take).
    if ruled && !player_off {
        let g = p.goal.get_or_insert(new_goal(0));
        if !gems_said {
            g.collect = 0;
        } else if !w.iter().any(|x| is(x, &["kazan", "bitir", "bitsin"])) && p.rules.len() > 1 {
            // Gems are the goal and winning was not told: a place that already does something of
            // its own ("kuleye varınca kar yağsın") does not end the game; the last gem does.
            for r in &mut p.rules {
                if r.when.starts_with("ulaştı ") && r.then == ["kazan"] {
                    r.when = "hepsi".into();
                }
            }
        }
        // Only a game's rules win it: gems to take and no word of winning, the last gem does.
        if gems_said && !race && !p.rules.iter().any(|r| r.then.iter().any(|t| t == "kazan")) {
            p.rules.push(ToldRule {
                when: "hepsi".into(),
                then: vec!["kazan".into()],
            });
        }
        if p.rules
            .iter()
            .any(|r| r.then.iter().any(|t| t.starts_with("kovalayan")))
        {
            g.lives.get_or_insert(3);
        }
    }
    if survive && p.chasers == 0 {
        p.chasers = 8;
    }
    if reach && !goal_off {
        let g = p.goal.get_or_insert(new_goal(1));
        g.collect = 1;
        g.reach = true;
    }
    // A race: checkpoints one after another (8 unless a number was given), against the best time.
    if race && !goal_off && !reach {
        let g = p.goal.get_or_insert(new_goal(8));
        if !gems_said {
            g.collect = 8;
        }
        g.ordered = true;
    }
    if let Some(g) = &mut p.goal {
        if g.collect == 0 && !g.reach && !ruled {
            g.seconds.get_or_insert(120.0);
        }
        if g.seconds.is_none() && (short || long) {
            g.seconds = Some(if short { 60.0 } else { 300.0 });
        }
        if easy {
            g.lives.get_or_insert(5);
            g.seconds = g.seconds.map(|s| s * 1.5);
        }
        if hard {
            g.lives.get_or_insert(1);
            g.seconds = g.seconds.map(|s| s * 0.75);
            p.walkers = p.walkers.max(150);
        }
        if threat || p.chasers > 0 {
            g.lives.get_or_insert(3);
        }
    }
    if p.goal.is_some() {
        if player_off {
            p.goal = None;
            notes.push("Oynanan karakter olmadan görev olamaz; görev kaldırıldı".into());
        } else {
            p.player = true;
        }
    }
    // A drift game wants room: few people about unless they were asked for.
    if p.drift && p.walkers == Plan::default().walkers {
        p.walkers = 20;
    }
    // Within what the engine and the maps allow.
    p.walkers = p.walkers.clamp(1, 400);
    p.cars = p.cars.min(60);
    p.chasers = p.chasers.min(100);
    p.walkers = p.walkers.max(p.chasers + 20).min(400);
    if let Some(g) = &mut p.goal {
        g.collect = if g.reach {
            1
        } else if g.collect == 0 {
            0
        } else {
            g.collect.clamp(1, 40)
        };
        g.seconds = g.seconds.map(|s| s.clamp(20.0, 1800.0));
        g.lives = g.lives.map(|l| l.clamp(1, 9));
    }
    for n in notes {
        if !p.notes.contains(&n) {
            p.notes.push(n);
        }
    }
    for (k, word) in w.iter().enumerate() {
        let plain = PLAIN.iter().any(|s| fold(s) == word.text)
            || word.text.chars().any(|c| c.is_ascii_digit())
            || number_at(&w, k).is_some();
        if !used[k] && !plain && word.text.chars().count() > 1 && !p.unknown.contains(&word.raw) {
            p.unknown.push(word.raw.clone());
        }
    }
    p
}

/// "drift", "driftle", "dirift", "drifting" (said in Turkish by then).
fn is_drift(w: &Word) -> bool {
    ["drift", "dirift"].iter().any(|s| w.text.starts_with(s))
}

/// A drift game's rules: points told ("5000 puanda kazanayım", "5000 drift puanı") are drift
/// points; none told, 3000 win.
fn drift_rules(w: &[Word], used: &mut [bool], rules: &mut Vec<ToldRule>) {
    for r in rules.iter_mut() {
        if let Some(n) = r.when.strip_prefix("puan ") {
            r.when = format!("drift {n}");
        }
    }
    if rules.iter().any(|r| r.then.iter().any(|t| t == "kazan")) {
        return;
    }
    let mut goal = 3000;
    for (i, x) in w.iter().enumerate() {
        if counted(x) != Some("puan") {
            continue;
        }
        used[i] = true;
        for back in 1..=3 {
            if let Some((n, len)) = i.checked_sub(back).and_then(|s| number_at(w, s)) {
                goal = n.clamp(100, 1_000_000);
                used[i - back..i - back + len].fill(true);
                break;
            }
        }
    }
    rules.push(ToldRule {
        when: format!("drift >= {goal}"),
        then: vec!["kazan".into()],
    });
}

/// A rule's "when", said plainly.
fn told_when(w: &str, l: Lang) -> String {
    if let Some(n) = w.strip_prefix("drift >= ") {
        return match l {
            Lang::Tr => format!("{n} drift puanında"),
            Lang::En => format!("at {n} drift points"),
            Lang::Uk => format!("{n} очок за дрифт"),
        };
    }
    match w.split_once(' ') {
        Some(("aldı", n)) => {
            let n = thing_name(n, l);
            match l {
                Lang::Tr => format!("{n} alınınca"),
                Lang::En => format!("when the {n} is taken"),
                Lang::Uk => format!("коли взято {n}"),
            }
        }
        Some(("ulaştı", n)) => {
            let n = thing_name(n, l);
            match l {
                Lang::Tr => format!("{n} yerine varınca"),
                Lang::En => format!("on reaching the {n}"),
                Lang::Uk => format!("коли дійдеш до: {n}"),
            }
        }
        Some(("süre", "0")) => l.pick("başta", "at the start", "на початку").into(),
        Some(("sonra", n)) => match l {
            Lang::Tr => format!("{n} saniye sonra"),
            Lang::En => format!("after {n} s"),
            Lang::Uk => format!("через {n} с"),
        },
        _ if w == "her topladı" => l
            .pick(
                "her taş alındığında",
                "each time a gem is taken",
                "щоразу, як узято камінець",
            )
            .into(),
        Some(("topladı", n)) => match (l, n) {
            (Lang::Tr, "1") => "ilk taş alınınca".into(),
            (Lang::En, "1") => "when the first gem is taken".into(),
            (Lang::Uk, "1") => "коли взято перший камінець".into(),
            (Lang::Tr, _) => format!("{n} taş toplanınca"),
            (Lang::En, _) => format!("when {n} gems are taken"),
            (Lang::Uk, _) => format!("коли зібрано камінців: {n}"),
        },
        _ if w == "her devirdi" => l
            .pick(
                "her yaya devrildiğinde",
                "each time a walker is knocked down",
                "щоразу, як когось збито",
            )
            .into(),
        Some(("her", n)) => match l {
            Lang::Tr => format!("her {n} saniyede"),
            Lang::En => format!("every {n} seconds"),
            Lang::Uk => format!("кожні {n} с"),
        },
        _ if w
            .split(' ')
            .nth(1)
            .is_some_and(|c| [">=", "<=", "<", ">", "="].contains(&c)) =>
        {
            let p: Vec<&str> = w.split(' ').collect();
            let thing = thing_name(p[0], l);
            match (l, p[1]) {
                (Lang::Tr, ">=") => format!("{thing} {} olunca", p[2]),
                (Lang::En, ">=") => format!("on reaching {} {thing}", p[2]),
                (Lang::Uk, ">=") => format!("коли {thing}: {}", p[2]),
                _ => format!("{thing} {} {}", p[1], p[2]),
            }
        }
        _ if w == "hepsi" => l
            .pick(
                "hepsi alınınca",
                "when everything is taken",
                "коли все зібрано",
            )
            .into(),
        _ if w == "yakalandı" => l
            .pick("yakalanınca", "when you are caught", "коли тебе спіймають")
            .into(),
        _ => w.into(),
    }
}

/// What a rule does, said plainly.
fn told_do(d: &str, l: Lang) -> String {
    // A number of the game's own changed: "puan +1".
    if let Some((name, by)) = d.split_once(' ')
        && COUNTED.iter().any(|(_, n)| *n == name)
        && by.starts_with(['+', '-'])
    {
        let thing = thing_name(name, l);
        let (up, n) = (by.starts_with('+'), by.trim_start_matches(['+', '-']));
        return match (l, up) {
            (Lang::Tr, true) => format!("{n} {thing} kazanırsın"),
            (Lang::Tr, false) => format!("{n} {thing} kaybedersin"),
            (Lang::En, true) => format!("you get {n} {thing}"),
            (Lang::En, false) => format!("you lose {n} {thing}"),
            (Lang::Uk, true) => format!("ти отримуєш {thing}: {n}"),
            (Lang::Uk, false) => format!("ти втрачаєш {thing}: {n}"),
        };
    }
    if let Some((name, by)) = d.split_once(' ')
        && by.starts_with(['+', '-'])
        && by[1..].parse::<f32>().is_ok()
        && !["can", "süre", "kovalayan", "hız"].contains(&name)
    {
        let thing = thing_name(name, l);
        let (up, n) = (by.starts_with('+'), &by[1..]);
        return match (l, up) {
            (Lang::Tr, true) => format!("{n} {thing} kazanırsın"),
            (Lang::Tr, false) => format!("{n} {thing} kaybedersin"),
            (Lang::En, true) => format!("you get {n} {thing}"),
            (Lang::En, false) => format!("you lose {n} {thing}"),
            (Lang::Uk, true) => format!("ти отримуєш {thing}: {n}"),
            (Lang::Uk, false) => format!("ти втрачаєш {thing}: {n}"),
        };
    }
    match d.split_once(' ') {
        Some(("sor", q)) => {
            let mut p = q.split(" / ");
            let question = p.next().unwrap_or_default();
            let answers: Vec<&str> = p.collect();
            let (who, said) = question
                .split_once(": ")
                .filter(|(n, _)| n.chars().count() <= 24)
                .unwrap_or(("", question));
            let open = match l {
                Lang::Uk => "«",
                _ => "“",
            };
            let close = match l {
                Lang::Uk => "»",
                _ => "”",
            };
            let asks = match (l, who.is_empty()) {
                (Lang::Tr, true) => "sorulur".to_string(),
                (Lang::Tr, false) => format!("{who} sorar"),
                (Lang::En, true) => "you are asked".to_string(),
                (Lang::En, false) => format!("{who} asks"),
                (Lang::Uk, true) => "питання".to_string(),
                (Lang::Uk, false) => format!("{who} питає"),
            };
            format!("{asks}: {open}{said}{close} ({})", answers.join(" / "))
        }
        Some(("bekle", n)) => match l {
            Lang::Tr => format!("{n} saniye sonra"),
            Lang::En => format!("{n} s later"),
            Lang::Uk => format!("через {n} с"),
        },
        Some(("patlat", n)) => {
            let n = thing_name(n, l);
            match l {
                Lang::Tr => format!("{n} patlar"),
                Lang::En => format!("the {n} blows up"),
                Lang::Uk => format!("вибухає: {n}"),
            }
        }
        Some(("gizle", n)) => {
            let n = thing_name(n, l);
            match l {
                Lang::Tr => format!("{n} kaybolur"),
                Lang::En => format!("the {n} goes away"),
                Lang::Uk => format!("зникає: {n}"),
            }
        }
        Some(("göster", n)) => {
            let n = thing_name(n, l);
            match l {
                Lang::Tr => format!("{n} ortaya çıkar"),
                Lang::En => format!("the {n} appears"),
                Lang::Uk => format!("з'являється: {n}"),
            }
        }
        Some(("kovalayan", n)) => {
            let n = n.trim_start_matches('+');
            match l {
                Lang::Tr => format!("{n} yaya kovalamaya başlar"),
                Lang::En => format!("{n} people start chasing you"),
                Lang::Uk => format!("{n} перехожих починають гнатися за тобою"),
            }
        }
        Some(("can", by)) => {
            let n = by.trim_start_matches(['+', '-']);
            match (l, by.starts_with('-')) {
                (Lang::Tr, false) => format!("{n} can kazanırsın"),
                (Lang::Tr, true) => format!("{n} can kaybedersin"),
                (Lang::En, false) => {
                    format!("you get {n} {}", if n == "1" { "life" } else { "lives" })
                }
                (Lang::En, true) => {
                    format!("you lose {n} {}", if n == "1" { "life" } else { "lives" })
                }
                (Lang::Uk, false) => format!("ти отримуєш життя: {n}"),
                (Lang::Uk, true) => format!("ти втрачаєш життя: {n}"),
            }
        }
        Some(("ışınla", n)) => {
            let n = thing_name(n, l);
            match l {
                Lang::Tr => format!("{n} yerine ışınlanırsın"),
                Lang::En => format!("you are teleported to the {n}"),
                Lang::Uk => format!("тебе телепортує до: {n}"),
            }
        }
        Some(("hava", what)) => {
            let kind = what.split_whitespace().next().unwrap_or("");
            match (kind, l) {
                ("yağmur", Lang::Tr) => "yağmur başlar".into(),
                ("kar", Lang::Tr) => "kar başlar".into(),
                (_, Lang::Tr) => "hava açılır".into(),
                ("yağmur", Lang::En) => "it starts to rain".into(),
                ("kar", Lang::En) => "it starts to snow".into(),
                (_, Lang::En) => "the sky clears".into(),
                ("yağmur", _) => "починається дощ".into(),
                ("kar", _) => "починається сніг".into(),
                _ => "небо прояснюється".into(),
            }
        }
        Some(("hız", by)) => {
            let n = by.trim_start_matches(['+', '-']);
            match (l, by.starts_with('-')) {
                (Lang::Tr, false) => format!("%{n} daha hızlı koşarsın"),
                (Lang::Tr, true) => format!("%{n} yavaşlarsın"),
                (Lang::En, false) => format!("you run {n}% faster"),
                (Lang::En, true) => format!("you slow down by {n}%"),
                (Lang::Uk, false) => format!("ти бігаєш на {n}% швидше"),
                (Lang::Uk, true) => format!("ти сповільнюєшся на {n}%"),
            }
        }
        Some(("süre", n)) => {
            let n = n.trim_start_matches('+');
            match l {
                Lang::Tr => format!("{n} saniye eklenir"),
                Lang::En => format!("{n} seconds are added"),
                Lang::Uk => format!("додається {n} секунд"),
            }
        }
        Some(("söyle", t))
            if t.split_once(": ").is_some_and(|(n, _)| {
                n.chars().count() <= 24 && !n.chars().any(|c| c.is_ascii_digit())
            }) =>
        {
            let (n, said) = t.split_once(": ").unwrap_or_default();
            match l {
                Lang::Tr => format!("{n} der ki: “{said}”"),
                Lang::En => format!("{n} says: “{said}”"),
                Lang::Uk => format!("{n} каже: «{said}»"),
            }
        }
        Some(("söyle", t)) => format!(
            "{}: “{}”",
            l.pick("ekranda", "on screen", "на екрані"),
            say_in(t, l)
        ),
        _ if d == "kazan" => l.pick("kazanırsın", "you win", "ти перемагаєш").into(),
        _ if d == "gece" => l.pick("gece olur", "night falls", "настає ніч").into(),
        _ if d == "gündüz" => l.pick("gündüz olur", "day breaks", "настає день").into(),
        _ if d == "kaybet" => l.pick("kaybedersin", "you lose", "ти програєш").into(),
        _ => d.into(),
    }
}

/// What a rule says on screen, in a language: "Kale açıldı!" is the one the reader makes.
fn say_in(t: &str, l: Lang) -> String {
    match t.strip_suffix(" açıldı!") {
        Some(name) if l != Lang::Tr => {
            let n = thing_name(&name.to_lowercase(), l);
            match l {
                Lang::En => format!("The {n} is open!"),
                _ => format!("Відкрито: {n}!"),
            }
        }
        _ => t.to_string(),
    }
}

/// A note (made in Turkish while reading) in a language.
pub fn note_in(note: &str, l: Lang) -> String {
    if l == Lang::Tr {
        return note.to_string();
    }
    if let Some(name) = note.strip_suffix(" haritası henüz yok; yerine mahalle") {
        let (en, uk) = match name {
            "Orman" => ("A forest", "Лісу"),
            "Sahil" => ("A beach", "Пляжу"),
            "Çöl" => ("A desert", "Пустелі"),
            _ => ("A village", "Села"),
        };
        return match l {
            Lang::En => format!("{en} map is not there yet; a town instead"),
            _ => format!("{uk} ще немає; замість нього місто"),
        };
    }
    const NOTES: &[(&str, &str, &str)] = &[
        (
            "Sis henüz yok; yerine hafif yağmur (hava puslanır)",
            "There is no fog yet; light rain instead (the air turns hazy)",
            "Туману ще немає; замість нього легкий дощ (повітря стає імлистим)",
        ),
        (
            "Toplanacak her şey taş olarak konur",
            "Everything to collect is placed as gems",
            "Усе, що треба зібрати, з'являється як камінці",
        ),
        (
            "Uçak yerine helikopter var: yerinde kalkar, her yere iner",
            "A helicopter instead of a plane: it takes off on the spot and lands anywhere",
            "Замість літака гелікоптер: злітає з місця і сідає будь-де",
        ),
        (
            "Birden çok oyuncu henüz yok",
            "More than one player is not there yet",
            "Гри кількох гравців ще немає",
        ),
        (
            "Kaydetme henüz yok",
            "Saving is not there yet",
            "Збереження ще немає",
        ),
        (
            "Oynanan karakter olmadan görev olamaz; görev kaldırıldı",
            "A goal needs a character to play; the goal was taken out",
            "Без персонажа завдання не буває; завдання прибрано",
        ),
    ];
    match NOTES.iter().find(|n| n.0 == note) {
        Some((_, en, uk)) => l.pick("", en, uk).to_string(),
        None => note.to_string(),
    }
}

/// A game told in Turkish, English or Ukrainian (`None`: whichever it is written in): the plan,
/// and the language it was told in. Words not understood are listed as written.
pub fn describe_in(text: &str, lang: Option<Lang>) -> (Plan, Lang) {
    let lang = lang.unwrap_or_else(|| Lang::detect(text));
    if lang == Lang::Tr {
        return (describe(text), lang);
    }
    let (text, place) = place_of(text);
    let (text, look) = look_of(&text);
    let (text, lines) = quotes(&text, lang == Lang::Tr);
    let mut p = read(&to_turkish(&text, lang), &lines);
    p.told_place(place);
    if let Some(look) = look {
        p.player = true;
        p.play_as = look.near().and_then(fallback);
        p.look = Some(look);
    }
    p.unknown = p
        .unknown
        .iter()
        .filter_map(|u| u.strip_prefix(UNKNOWN).map(str::to_string))
        .collect();
    (p, lang)
}

impl Plan {
    /// Plays in a real place: on a town built from its map, so a town's ground (a field, hills or
    /// ruins asked for as well are the place's own).
    fn told_place(&mut self, place: Option<String>) {
        if let Some(name) = place {
            self.base = Base::Mahalle;
            self.place = Some(name);
        }
    }

    /// What was understood, line by line, in plain Turkish.
    pub fn summary(&self) -> Vec<String> {
        self.summary_in(Lang::Tr)
    }

    /// What was understood, line by line, in a language.
    pub fn summary_in(&self, l: Lang) -> Vec<String> {
        let mut out = vec![match (&self.place, self.base, l) {
            (Some(name), _, l) => l
                .pick(
                    "{} (gerçek harita: Fl0wers internetten indirip kurar)",
                    "{} (real map: Fl0wers downloads and builds it)",
                    "{} (справжня мапа: Fl0wers завантажує і будує її)",
                )
                .replace("{}", name),
            (None, b, l) => match (b, l) {
                (b, Lang::Tr) => b.told().to_string(),
                (Base::Mahalle, Lang::En) => "A town in autumn".into(),
                (Base::Tepe, Lang::En) => "A hilly town in Malatya".into(),
                (Base::Harabe, Lang::En) => {
                    "A ruined town after the end of the world, in winter".into()
                }
                (Base::Mahalle, _) => "Осіннє місто".into(),
                (Base::Alan, Lang::En) => "An empty, flat field (build on it in the editor)".into(),
                (Base::Alan, _) => "Порожнє рівне поле (будуй на ньому в редакторі)".into(),
                (Base::Tepe, _) => "Місто на пагорбах у Малатії".into(),
                (Base::Harabe, _) => "Зруйноване місто після кінця світу, взимку".into(),
            },
        }];
        let sky = match (self.night, self.weather) {
            (false, None) => l
                .pick("Gündüz, hava açık", "Day, clear sky", "День, ясно")
                .to_string(),
            (true, None) => l
                .pick(
                    "Gece, sokak lambaları yanık",
                    "Night, the street lamps are on",
                    "Ніч, горять ліхтарі",
                )
                .to_string(),
            (n, Some((kind, a))) => {
                let when = if n {
                    l.pick("Gece", "Night", "Ніч")
                } else {
                    l.pick("Gündüz", "Day", "День")
                };
                let much = if a < 0.5 {
                    l.pick("hafif", "light", "легкий")
                } else if a > 0.9 {
                    l.pick("yoğun", "heavy", "сильний")
                } else {
                    l.pick("orta", "moderate", "помірний")
                };
                let what = if kind == "rain" {
                    l.pick("yağmur", "rain", "дощ")
                } else {
                    l.pick("kar", "snow", "сніг")
                };
                format!("{when}, {much} {what}")
            }
        };
        out.push(sky);
        if let Some(look) = &self.look {
            out.push(match l {
                Lang::Tr => look.summary(),
                Lang::En => format!("Character: {} (made anew by kımıltı)", look.words_in(1)),
                Lang::Uk => format!(
                    "Персонаж: {} (kımıltı зробить його заново)",
                    look.words_in(2)
                ),
            });
        }
        out.push(match l {
            Lang::Tr => format!("{} yaya sokaklarda yürüyor", self.walkers),
            Lang::En => format!(
                "{} walking the streets",
                en_count(self.walkers, "person", "people")
            ),
            Lang::Uk => format!(
                "{} ходять вулицями",
                uk_count(self.walkers, "перехожий", "перехожі", "перехожих")
            ),
        });
        if self.chasers > 0 && self.player {
            let look = |tr: &'static str, en: &'static str, uk: &'static str| l.pick(tr, en, uk);
            let what = match self.chaser_look {
                Some("zombi") => look(
                    " (kolları önde, yeşil tenli zombiler)",
                    " (green-skinned zombies, arms out in front)",
                    " (зеленошкірі зомбі з витягнутими руками)",
                ),
                Some("polis") => look(
                    " (şapkalı, rozetli polisler)",
                    " (police with caps and badges)",
                    " (поліцейські в кашкетах і з жетонами)",
                ),
                Some("asker") => look(
                    " (miğferli, çantalı askerler)",
                    " (soldiers with helmets and packs)",
                    " (солдати в шоломах і з рюкзаками)",
                ),
                Some("hayalet") => look(
                    " (beyaz çarşaflı hayaletler)",
                    " (ghosts in white sheets)",
                    " (привиди в білих простирадлах)",
                ),
                Some("haydut") => look(
                    " (yüzü bandanalı haydutlar)",
                    " (bandits with bandanas over their faces)",
                    " (бандити з хустками на обличчях)",
                ),
                Some("iskelet") => look(
                    " (kara göz çukurlu, kemik sallayan iskeletler)",
                    " (skeletons with dark eye sockets, swinging bones)",
                    " (скелети з темними очницями, що махають кістками)",
                ),
                Some("şövalye") => look(
                    " (gümüş zırhlı, kırmızı sorguçlu şövalyeler)",
                    " (knights in silver armour with red plumes)",
                    " (лицарі в срібних обладунках з червоними плюмажами)",
                ),
                Some("korsan") => look(
                    " (göz bantlı, üç köşe şapkalı korsanlar)",
                    " (pirates with eye patches and tricorn hats)",
                    " (пірати з пов'язками на оці й трикутними капелюхами)",
                ),
                Some("ninja") => look(
                    " (baştan ayağa siyahlı, kırmızı kuşaklı ninjalar)",
                    " (ninjas all in black with red sashes)",
                    " (ніндзя, вбрані в чорне, з червоними поясами)",
                ),
                Some("kurt") => look(
                    " (dört ayak üstünde koşan gri kurtlar)",
                    " (grey wolves running on four legs)",
                    " (сірі вовки, що біжать на чотирьох лапах)",
                ),

                _ => "",
            };
            out.push(match l {
                Lang::Tr => format!(
                    "{} tanesi{what} yakına gelince seni kovalıyor (koşarak kaçabilirsin)",
                    self.chasers
                ),
                Lang::En => format!(
                    "{} of them{what} chase you once they are near (you can run away)",
                    self.chasers
                ),
                Lang::Uk => format!(
                    "{} з них{what} женуться за тобою, коли підходять близько (можна втекти бігом)",
                    self.chasers
                ),
            });
        }
        // (Not for a character told in words: its own line says what it is.)
        if let Some(who) = self.play_as.filter(|_| self.player && self.look.is_none()) {
            let icon = match who {
                "tavşan" => "🐇",
                "köpek" => "🐕",
                "at" => "🐎",
                "kurt" => "🐺",
                "iskelet" => "🦴",
                "şövalye" => "🛡",
                "korsan" => "🏴‍☠️",
                "ninja" => "🥷",
                _ => "🐈",
            };
            let figure = crate::FIGURES.contains(&who);
            out.push(match l {
                Lang::Tr if figure => format!(
                    "{icon} {} olarak oynuyorsun: kılıç sallar, tekme atar, takla atar, ateş eder",
                    title(who)
                ),
                Lang::En if figure => format!(
                    "{icon} You play as the {}: it swings its weapon, kicks, rolls and shoots",
                    thing_name(who, l)
                ),
                Lang::Uk if figure => format!(
                    "{icon} Ти граєш як {}: б'є зброєю, копає, перекидається, стріляє",
                    thing_name(who, l)
                ),
                // Four legs, moves of their own (made in kımıltı).
                Lang::Tr if who == "at" => format!(
                    "{icon} At olarak oynuyorsun: dörtnala koşar, şahlanır (önündekini devirir), otlar, atlar"
                ),
                Lang::En if who == "at" => format!(
                    "{icon} You play as the horse: it gallops, rears (knocking down who is in front), grazes and leaps"
                ),
                Lang::Uk if who == "at" => format!(
                    "{icon} Ти граєш як кінь: мчить галопом, стає дибки (збиває того, хто попереду), пасеться, стрибає"
                ),
                Lang::Tr if who == "kurt" => format!(
                    "{icon} Kurt olarak oynuyorsun: koşar, saldırır (önündekini devirir), ulur, atlar"
                ),
                Lang::En if who == "kurt" => format!(
                    "{icon} You play as the wolf: it runs, bites (knocking down who is in front), howls and leaps"
                ),
                Lang::Uk if who == "kurt" => format!(
                    "{icon} Ти граєш як вовк: біжить, кусає (збиває того, хто попереду), виє, стрибає"
                ),
                Lang::Tr => format!(
                    "{icon} {} olarak oynuyorsun: zıplar, tekme atar, selam verir",
                    title(who)
                ),
                Lang::En => format!(
                    "{icon} You play as the {}: it leaps, kicks and waves",
                    thing_name(who, l)
                ),
                Lang::Uk => format!(
                    "{icon} Ти граєш як {}: стрибає, б'є лапою, вітається",
                    thing_name(who, l)
                ),
            });
        }
        if !self.props.is_empty() {
            let each: Vec<String> = self
                .props
                .iter()
                .map(|(k, n)| {
                    let (icon, tr, en, uk) = match *k {
                        "ball" => ("⚽", "top", ["ball", "balls"], ["м'яч", "м'ячі", "м'ячів"]),
                        "crate" => (
                            "📦",
                            "kasa",
                            ["crate", "crates"],
                            ["ящик", "ящики", "ящиків"],
                        ),
                        "door" => (
                            "🚪",
                            "menteşeli kapı",
                            ["hinged door", "hinged doors"],
                            ["двері на петлях", "двері на петлях", "дверей на петлях"],
                        ),
                        _ => (
                            "⛓",
                            "zincir",
                            ["chain", "chains"],
                            ["ланцюг", "ланцюги", "ланцюгів"],
                        ),
                    };
                    let uk_form = match (n % 10, n % 100) {
                        (1, h) if h != 11 => uk[0],
                        (2..=4, h) if !(12..=14).contains(&h) => uk[1],
                        _ => uk[2],
                    };
                    match l {
                        Lang::Tr => format!("{icon} {n} {tr}"),
                        Lang::En => format!("{icon} {n} {}", if *n == 1 { en[0] } else { en[1] }),
                        Lang::Uk => format!("{icon} {n} {uk_form}"),
                    }
                })
                .collect();
            out.push(match l {
                Lang::Tr => format!("{} etrafta: itebilir, tekmeleyebilirsin", each.join(", ")),
                Lang::En => format!("{} about: push them, kick them", each.join(", ")),
                Lang::Uk => format!("{} довкола: штовхай їх, бий ногою", each.join(", ")),
            });
        }
        if self.heli && self.player {
            out.push(
                l.pick(
                    "Yakında bir helikopter var: yanına gidip E ile (ya da 🚁 Bin) binip uçabilirsin",
                    "There is a helicopter nearby: walk up to it and press E (or 🚁 Get in) to fly",
                    "Поруч є гелікоптер: підійди і натисни E (або 🚁 Сісти), щоб полетіти",
                )
                .to_string(),
            );
        }
        if self.animals > 0 {
            let (tr, en, uk) = match self.animal {
                "kedi" => ("kedi", ("cat", "cats"), ("кіт", "коти", "котів")),
                "at" => ("at", ("horse", "horses"), ("кінь", "коні", "коней")),
                "kurt" => ("kurt", ("wolf", "wolves"), ("вовк", "вовки", "вовків")),
                _ => ("köpek", ("dog", "dogs"), ("собака", "собаки", "собак")),
            };
            out.push(match l {
                Lang::Tr => format!("{} {tr} insanların arasında dolaşıyor", self.animals,),
                Lang::En => format!(
                    "{} walk about among the people",
                    en_count(self.animals, en.0, en.1)
                ),
                Lang::Uk => format!(
                    "{} гуляють серед людей",
                    uk_count(self.animals, uk.0, uk.1, uk.2)
                ),
            });
        }
        if self.neon {
            out.push(
                l.pick(
                    "Binalarda parlayan neon tabelalar",
                    "Glowing neon signs on the buildings",
                    "Неонові вивіски на будинках",
                )
                .to_string(),
            );
        }
        if self.drift {
            out.push(
                l.pick(
                    "Turuncu bir drift arabasındasın: gaz + direksiyonla kay, Space el freni; uzun kayış puanı katlar, çarparsan o kayış yanar",
                    "You are in an orange drift car: gas + steering to slide, Space is the handbrake; long slides multiply the points, a crash loses them",
                    "Ти в помаранчевій дрифт-машині: газ + кермо — ковзай, Space — ручник; довге ковзання множить очки, удар їх спалює",
                )
                .to_string(),
            );
        }
        out.push(match (self.cars, self.player && !self.drift, l) {
            (0, _, _) => l.pick("Araba yok", "No cars", "Машин немає").to_string(),
            (n, true, Lang::Tr) => format!(
                "{n} araba yollarda; birine yaklaşıp E ile (ya da 🚗 Bin) binip sürebilirsin"
            ),
            (n, true, Lang::En) => format!(
                "{} on the roads; walk up to one and press E (or 🚗 Get in) to drive it",
                en_count(n, "car", "cars")
            ),
            (n, true, Lang::Uk) => format!(
                "{} на дорогах; підійди до будь-якої і натисни E (або 🚗 Сісти), щоб кермувати",
                uk_count(n, "машина", "машини", "машин")
            ),
            (n, false, Lang::Tr) => format!("{n} araba yollarda"),
            (n, false, Lang::En) => format!("{} on the roads", en_count(n, "car", "cars")),
            (n, false, Lang::Uk) => {
                format!("{} на дорогах", uk_count(n, "машина", "машини", "машин"))
            }
        });
        out.push(
            if self.player {
                l.pick(
                    "Sen bir karakteri oynuyorsun",
                    "You play a character",
                    "Ти граєш за персонажа",
                )
            } else {
                l.pick(
                    "Sen izliyorsun (oynanan karakter yok)",
                    "You watch (no character to play)",
                    "Ти спостерігаєш (персонажа немає)",
                )
            }
            .to_string(),
        );
        // The story: its things and rules.
        for t in &self.things {
            let kind = if t.person {
                l.pick("Kişi", "Person", "Людина")
            } else if t.zone {
                l.pick("Yer", "Place", "Місце")
            } else {
                l.pick("Eşya", "Thing", "Річ")
            };
            let far = l.pick("m ötede", "m away", "м звідси");
            let hidden = if t.hidden {
                l.pick(", başta gizli", ", hidden at first", ", спершу схована")
            } else {
                ""
            };
            let needs = match &t.needs {
                Some(n) => {
                    let n = thing_name(n, l);
                    match l {
                        Lang::Tr => format!(", {n} gerekir"),
                        Lang::En => format!(", needs the {n}"),
                        Lang::Uk => format!(", потрібно: {n}"),
                    }
                }
                None => String::new(),
            };
            out.push(format!(
                "{kind}: {} ({} {far}){hidden}{needs}",
                thing_name(&t.name, l),
                t.metres as u32
            ));
        }
        for r in &self.rules {
            let talked = r
                .when
                .strip_prefix("ulaştı ")
                .filter(|n| self.things.iter().any(|t| &t.name == n && t.person));
            // An answer picked: its words, from the question asked.
            let picked = r
                .when
                .strip_prefix(&format!("{} = ", crate::script::ANSWER))
                .and_then(|k| k.parse::<usize>().ok())
                .and_then(|k| {
                    self.rules
                        .iter()
                        .flat_map(|r| &r.then)
                        .find_map(|t| t.strip_prefix("sor "))
                        .and_then(|q| q.split(" / ").nth(k).map(str::to_string))
                });
            let when = match picked {
                Some(a) => match l {
                    Lang::Tr => format!("“{a}” seçilince"),
                    Lang::En => format!("on picking “{a}”"),
                    Lang::Uk => format!("якщо вибрати «{a}»"),
                },
                None => match talked {
                    Some(n) => {
                        let n = thing_name(n, l);
                        match l {
                            Lang::Tr => format!("{n} ile konuşunca"),
                            Lang::En => format!("on talking to the {n}"),
                            Lang::Uk => format!("коли поговориш: {n}"),
                        }
                    }
                    None => told_when(&r.when, l),
                },
            };
            out.push(format!(
                "{}: {} → {}",
                l.pick("Kural", "Rule", "Правило"),
                when,
                r.then
                    .iter()
                    .map(|d| told_do(d, l))
                    .collect::<Vec<_>>()
                    .join(", ")
            ));
        }
        if let Some(g) = self.goal {
            let ruled = !self.rules.is_empty();
            let hold = g.collect == 0 && !g.reach && !ruled;
            let goal = l.pick("Görev", "Goal", "Завдання");
            let mut s = if ruled && g.collect == 0 {
                format!(
                    "{goal}: {}",
                    l.pick(
                        "kuralların dediği",
                        "what the rules say",
                        "те, що кажуть правила"
                    )
                )
            } else if g.ordered {
                match l {
                    Lang::Tr => format!(
                        "{goal}: {} kontrol noktasından sırayla geç (en iyi süren saklanır)",
                        g.collect
                    ),
                    Lang::En => format!(
                        "{goal}: pass {} checkpoints in order (your best time is kept)",
                        g.collect
                    ),
                    Lang::Uk => format!(
                        "{goal}: пройди {} контрольних точок по черзі (найкращий час зберігається)",
                        g.collect
                    ),
                }
            } else if g.reach {
                format!(
                    "{goal}: {}",
                    l.pick(
                        "uzaktaki hedefe ulaş (ok yolu gösterir)",
                        "reach the far target (the arrow shows the way)",
                        "дістанься до далекої цілі (стрілка показує шлях)"
                    )
                )
            } else if hold {
                format!("{goal}: {}", l.pick("dayan", "hold out", "протримайся"))
            } else {
                match l {
                    Lang::Tr => format!("{goal}: {} taş topla", g.collect),
                    Lang::En => format!("{goal}: collect {}", en_count(g.collect, "gem", "gems")),
                    Lang::Uk => format!(
                        "{goal}: збери {}",
                        uk_count(g.collect, "камінець", "камінці", "камінців")
                    ),
                }
            };
            if let Some(t) = g.seconds {
                let (m, sec) = ((t / 60.0) as u32, (t % 60.0) as u32);
                s += &match l {
                    Lang::Tr => {
                        let how = if hold { " boyunca" } else { "de" };
                        match (m, sec) {
                            (0, s2) => format!(", {s2} saniye{how}"),
                            (m, 0) => {
                                format!(", {m} dakika{}", if hold { " boyunca" } else { "da" })
                            }
                            (m, s2) => format!(", {m} dakika {s2} saniye{how}"),
                        }
                    }
                    Lang::En => {
                        let time = match (m, sec) {
                            (0, s2) => format!("{s2} s"),
                            (m, 0) => en_count(m as usize, "minute", "minutes"),
                            (m, s2) => format!("{m} min {s2} s"),
                        };
                        if hold {
                            format!(" for {time}")
                        } else {
                            format!(" in {time}")
                        }
                    }
                    Lang::Uk => {
                        let time = match (m, sec) {
                            (0, s2) => format!("{s2} с"),
                            (m, 0) if hold => uk_count(m as usize, "хвилини", "хвилин", "хвилин"),
                            (m, 0) => uk_count(m as usize, "хвилину", "хвилини", "хвилин"),
                            (m, s2) => format!("{m} хв {s2} с"),
                        };
                        if hold {
                            format!(" протягом {time}")
                        } else {
                            format!(" за {time}")
                        }
                    }
                };
            }
            if let Some(lv) = g.lives {
                s += &match l {
                    Lang::Tr => format!(", {lv} can (yayalara değersen can gider)"),
                    Lang::En => format!(
                        ", {} (touching a walker costs one)",
                        en_count(lv as usize, "life", "lives")
                    ),
                    Lang::Uk => format!(
                        ", {} (дотик до перехожого забирає одне)",
                        uk_count(lv as usize, "життя", "життя", "життів")
                    ),
                };
            }
            out.push(s);
        }
        out
    }

    /// A short name for the game.
    pub fn name(&self) -> String {
        self.name_in(Lang::Tr)
    }

    /// A short name for the game, in a language.
    pub fn name_in(&self, l: Lang) -> String {
        if l != Lang::Tr {
            let mut parts: Vec<&str> = Vec::new();
            match self.weather {
                Some(("rain", _)) => parts.push(l.pick("", "Rainy", "Дощова")),
                Some(_) => parts.push(l.pick("", "Snowy", "Сніжна")),
                None => {}
            }
            if self.night {
                parts.push(l.pick("", "night", "нічна"));
            }
            parts.push(match (self.goal, self.base) {
                _ if self.drift => l.pick("", "drift", "дрифт"),
                (Some(g), _) if g.ordered => l.pick("", "race", "гонка"),
                (Some(g), _) if g.reach => l.pick("", "escape", "втеча"),
                (Some(g), _) if g.collect == 0 && !self.rules.is_empty() => {
                    l.pick("", "adventure", "пригода")
                }
                (Some(g), _) if g.collect == 0 => l.pick("", "survival", "виживання"),
                (Some(_), _) => l.pick("", "gem hunt", "полювання на камінці"),
                (None, Base::Tepe) => l.pick("", "hills", "пагорби"),
                (None, Base::Harabe) => l.pick("", "ruins", "руїни"),
                (None, Base::Mahalle) => l.pick("", "town", "місто"),
                (None, Base::Alan) => l.pick("", "field", "поле"),
            });
            return title(&parts.join(" ").to_lowercase());
        }
        let mut parts = Vec::new();
        match self.weather {
            Some(("rain", _)) => parts.push("Yağmurlu"),
            Some(_) => parts.push("Karlı"),
            None => {}
        }
        if self.night {
            parts.push("gece");
        }
        parts.push(match (self.goal, self.base) {
            _ if self.drift => "drift",
            (Some(g), _) if g.ordered => "yarış",
            (Some(g), _) if g.reach => "kaçış",
            (Some(g), _) if g.collect == 0 && !self.rules.is_empty() => "macera",
            (Some(g), _) if g.collect == 0 => "hayatta kal",
            (Some(_), _) => "taş avı",
            (None, Base::Tepe) => "tepe",
            (None, Base::Harabe) => "harabe",
            (None, Base::Mahalle) => "mahalle",
            (None, Base::Alan) => "alan",
        });
        let mut name = parts.join(" ");
        if let Some(first) = name.chars().next() {
            name = first.to_uppercase().collect::<String>() + &name[first.len_utf8()..];
        }
        name
    }

    /// The settings a player takes over a built game's (as JSON), so a game built in advance
    /// on this plan's map plays this plan.
    pub fn settings(&self) -> String {
        self.settings_in(Lang::Tr)
    }

    /// The settings, with the game's name and what its rules say on screen in a language.
    pub fn settings_in(&self, l: Lang) -> String {
        let mut s = format!(
            "{{\"name\":\"{}\",\"walkers\":{},\"chasers\":{},\"cars\":{},\"night\":{}",
            self.name_in(l),
            self.walkers,
            self.chasers,
            self.cars,
            self.night
        );
        if let Some(name) = &self.place {
            let name: String = name.chars().filter(|c| !"\"\\".contains(*c)).collect();
            s += &format!(",\"place\":\"{name}\"");
        }
        if let Some(l) = &self.look {
            s += &format!(",\"look\":\"{}\"", l.words());
        }
        match self.weather {
            Some((kind, a)) => s += &format!(",\"weather\":[\"{kind}\",{a}]"),
            None => s += ",\"weather\":null",
        }
        if !self.player {
            s += ",\"player\":null";
        }
        match self.goal {
            Some(g) => {
                let num = |v: Option<String>| v.unwrap_or_else(|| "null".into());
                s += &format!(
                    ",\"goal\":{{\"collect\":{},\"time\":{},\"lives\":{},\"reach\":{},\"ordered\":{}}}",
                    g.collect,
                    num(g.seconds.map(|t| format!("{t}"))),
                    num(g.lives.map(|l| format!("{l}"))),
                    g.reach,
                    g.ordered
                );
            }
            None => s += ",\"goal\":null",
        }
        if self.neon {
            s += ",\"neon\":true";
        }
        s += if self.heli {
            ",\"heli\":true"
        } else {
            ",\"heli\":false"
        };
        match self.play_as {
            Some(who) => s += &format!(",\"play_as\":\"{who}\""),
            None => s += ",\"play_as\":null",
        }
        match self.animals {
            0 => s += ",\"animals\":0",
            n => s += &format!(",\"animals\":{n},\"animal\":\"{}\"", self.animal),
        }
        match self.chaser_look {
            Some(l) => s += &format!(",\"chaser_look\":\"{l}\""),
            None => s += ",\"chaser_look\":null",
        }
        // Balls, crates, doors and chains, put down around the start, each a little further.
        let mut props = String::new();
        let mut far = 5.0f32;
        for (kind, n) in &self.props {
            for _ in 0..*n {
                props += &format!("prop {kind} @{far}\\n");
                far += 2.5;
            }
        }
        // The story, as the players' rules read it (things placed on the map when it opens).
        if !self.rules.is_empty() {
            let mut text = props;
            if self.drift {
                text += "drift\\n";
            }
            for t in &self.things {
                text += &format!(
                    "thing {} {} @{} {}{}{}\\n",
                    t.name,
                    if t.zone { "zone" } else { "item" },
                    t.metres,
                    if t.hidden { "hidden" } else { "shown" },
                    if t.person { " person" } else { "" },
                    t.needs
                        .as_ref()
                        .map(|n| format!(" needs {n}"))
                        .unwrap_or_default()
                );
            }
            for r in &self.rules {
                let then: Vec<String> = r
                    .then
                    .iter()
                    .map(|d| match d.strip_prefix("söyle ") {
                        Some(t) => format!("söyle {}", say_in(t, l)),
                        None => d.clone(),
                    })
                    .collect();
                text += &format!("rule {} => {}\\n", r.when, then.join("; "));
            }
            s += &format!(",\"script\":\"{text}\"");
        } else if !props.is_empty() {
            s += &format!(",\"script\":\"{props}\"");
        } else {
            s += ",\"script\":null";
        }
        s + "}"
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn numbers_in_digits_and_words() {
        let w = words("on iki taş, 25 araba, yüz robot, üç dakika");
        let w: Vec<Word> = w;
        assert_eq!(number_at(&w, 0), Some((12, 2)));
        assert_eq!(number_at(&w, 3), Some((25, 1)));
        assert_eq!(number_at(&w, 5), Some((100, 1)));
        assert_eq!(number_at(&w, 7), Some((3, 1)));
        let w = words("IŞIK İzmir, yağmurr");
        assert_eq!(
            w.iter().map(|w| w.text.as_str()).collect::<Vec<_>>(),
            ["isik", "izmir", "yagmur"]
        );
        assert_eq!((w[0].raw.as_str(), w[1].part, w[2].part), ("ışık", 0, 1));
    }

    #[test]
    fn a_whole_game_from_one_sentence() {
        let p = describe(
            "Gece yağmurlu tepeli bir mahallede 3 dakikada on iki taş topla, 20 araba olsun, 3 canım olsun",
        );
        assert_eq!(p.base, Base::Tepe);
        assert!(p.night && p.player);
        assert_eq!(p.weather, Some(("rain", 0.7)));
        assert_eq!(p.cars, 20);
        assert_eq!(
            p.goal,
            Some(Goal {
                collect: 12,
                seconds: Some(180.0),
                lives: Some(3),
                reach: false,
                ordered: false
            })
        );
        assert_eq!(p.name(), "Yağmurlu gece taş avı");
        let s = p.summary();
        assert!(
            s.iter().any(
                |l| l == "Görev: 12 taş topla, 3 dakikada, 3 can (yayalara değersen can gider)"
            )
        );
    }

    #[test]
    fn what_is_not_said_stays_as_it_is() {
        // Only watching: a crowded, snowy ruin, no player, no cars.
        let p = describe("Kar yağarken kalabalığı bir harabede izlemek istiyorum");
        assert_eq!(p.base, Base::Harabe);
        assert_eq!(p.weather, Some(("snow", 0.7)));
        assert_eq!(p.walkers, 250);
        assert!(!p.player && p.goal.is_none() && p.cars == 0 && !p.night);
        // "karakter" is not snow, "karanlık" is night.
        let p = describe("karanlıkta karakterle oyna");
        assert!(p.weather.is_none() && p.night && p.player);
        // Nothing understood: the default town, and the word it did not know.
        let p = describe("merhaba");
        assert_eq!(p.unknown, ["merhaba"]);
        assert_eq!(
            Plan {
                unknown: Vec::new(),
                ..p
            },
            Plan::default()
        );
    }

    #[test]
    fn the_short_form_an_ai_writes_reads_whole() {
        // The "anlat" page asks an AI to rewrite a free description in this short form.
        let p = describe(
            "tepe, gece, yoğun kar, 40 robot, 10 araba, karakterle oyna, 8 taş topla, 2 dakika, 3 can",
        );
        assert_eq!(p.base, Base::Tepe);
        assert!(p.night && p.player);
        assert_eq!(p.weather, Some(("snow", 1.0)));
        assert_eq!((p.walkers, p.cars), (40, 10));
        assert_eq!(
            p.goal,
            Some(Goal {
                collect: 8,
                seconds: Some(120.0),
                lives: Some(3),
                reach: false,
                ordered: false
            })
        );
        let p = describe("harabe, gündüz, hafif yağmur, 120 robot, izle");
        assert_eq!(p.base, Base::Harabe);
        assert_eq!(p.weather, Some(("rain", 0.4)));
        assert!(!p.night && !p.player && p.cars == 0 && p.walkers == 120);
        let p = describe(
            "tepe, gece, yoğun kar, 40 robot, 6 zombi, 10 araba, karakterle oyna, hedefe ulaş, 3 dakika, 3 can",
        );
        assert_eq!((p.walkers, p.chasers, p.cars), (40, 6, 10));
        let g = p.goal.unwrap();
        assert!(g.reach && g.seconds == Some(180.0) && g.lives == Some(3));
        assert!(p.unknown.is_empty(), "{:?}", p.unknown);
        let p = describe("harabe, gece, 12 zombi, karakterle oyna, hayatta kal, 90 saniye, zor");
        let g = p.goal.unwrap();
        assert_eq!((g.collect, g.lives, g.seconds), (0, Some(1), Some(67.5)));
        assert!(p.unknown.is_empty(), "{:?}", p.unknown);
        let p = describe("mahalle, gündüz, açık hava, 60 robot");
        assert!(p.weather.is_none());
    }

    #[test]
    fn not_turns_things_off() {
        let p = describe("gece olsun ama yağmur olmasın, arabasız, 10 taş topla");
        assert!(p.night && p.weather.is_none() && p.cars == 0);
        assert_eq!(p.goal.map(|g| g.collect), Some(10));
        let p = describe("karlı bir tepe, trafik istemiyorum");
        assert_eq!((p.base, p.cars), (Base::Tepe, 0));
        assert_eq!(p.weather, Some(("snow", 0.7)));
        let p = describe("kar yağmasın, gündüz değil");
        assert!(p.weather.is_none() && p.night);
        let p = describe("karakter olmasın, 5 taş topla");
        assert!(!p.player && p.goal.is_none() && !p.notes.is_empty());
        // "-sız" is "not" for its own word only.
        let p = describe("yağmursuz gece, 20 robot");
        assert!(p.weather.is_none() && p.night && p.walkers == 20);
    }

    #[test]
    fn plain_letters_and_small_typos() {
        let p = describe("gece yagmur yagsin, 3 dakikada on iki tas topla, uc canim olsun");
        assert!(p.night);
        assert_eq!(p.weather, Some(("rain", 0.7)));
        assert_eq!(
            p.goal,
            Some(Goal {
                collect: 12,
                seconds: Some(180.0),
                lives: Some(3),
                reach: false,
                ordered: false
            })
        );
        let p = describe("YAĞMURR, arabaa 15, karakterr ile oynayım, kalabalık");
        assert_eq!(p.weather.map(|w| w.0), Some("rain"));
        assert!(p.player && p.walkers == 250);
        let p = describe("yamgur ve karkater");
        assert_eq!(p.weather.map(|w| w.0), Some("rain"));
        assert!(p.player);
        // One letter off is only taken when nothing matched as written.
        assert_eq!(describe("kalabalık").base, Base::Mahalle);
        assert!(describe("kalabalık").notes.is_empty());
    }

    #[test]
    fn amount_words() {
        let p = describe("çok araba, az robot, kısa sürede birkaç taş");
        assert_eq!((p.cars, p.walkers), (40, 20));
        assert_eq!(
            p.goal.map(|g| (g.collect, g.seconds)),
            Some((5, Some(60.0)))
        );
        let easy = describe("kolay olsun, 2 dakikada 10 taş").goal.unwrap();
        assert_eq!((easy.lives, easy.seconds), (Some(5), Some(180.0)));
        let p = describe("zor olsun, 2 dakikada 10 taş");
        assert_eq!(
            p.goal.map(|g| (g.lives, g.seconds)),
            Some((Some(1), Some(90.0)))
        );
        assert_eq!(p.walkers, 150);
    }

    #[test]
    fn the_closest_thing_and_what_is_missing() {
        let p = describe(
            "Kıyamet sonrası gece, zombiler beni kovalasın, silahım olsun, 10 erzak toplayayım",
        );
        assert_eq!(p.base, Base::Harabe);
        assert!(p.night && p.player && p.chasers == 8);
        assert_eq!(p.goal.map(|g| (g.collect, g.lives)), Some((10, Some(3))));
        assert!(
            !p.notes.iter().any(|n| n.starts_with("Silah")),
            "the character has weapons"
        );
        assert!(p.notes.iter().any(|n| n.contains("taş olarak")));
        assert!(p.unknown.is_empty(), "{:?}", p.unknown);
        let p = describe("sisli bir köyde yarış");
        assert_eq!(p.weather, Some(("rain", 0.4)));
        let g = p.goal.unwrap();
        assert!(g.ordered && g.collect == 8 && g.seconds.is_none());
        assert_eq!(p.name(), "Yağmurlu yarış");
        assert!(p.notes.iter().any(|n| n.starts_with("Köy haritası")));
        let g = describe("tepede 12 noktalı yarış, 3 dakika").goal.unwrap();
        assert!(g.ordered && g.collect == 12 && g.seconds == Some(180.0));
        let p = describe("Gece yağmurda 6 noktalı yarış");
        assert!(p.night && p.goal.is_some_and(|g| g.ordered && g.collect == 6));
        assert!(
            p.notes.is_empty() && p.unknown.is_empty(),
            "{:?} {:?}",
            p.notes,
            p.unknown
        );
        let p = describe("fırtınalı bir gecede hayatta kal");
        assert_eq!(p.weather, Some(("rain", 1.0)));
        assert_eq!(p.goal.map(|g| (g.collect, g.lives)), Some((0, Some(3))));
        // Words it does not know are listed as written.
        let p = describe("uzaylılar gelsin, gece olsun");
        assert!(p.night);
        assert_eq!(p.unknown, ["uzaylılar"]);
    }

    #[test]
    fn chasers_holding_out_and_getting_away() {
        // Being chased, nothing else asked: hold out for 2 minutes with 3 lives.
        let p = describe("zombiler beni kovalasın");
        assert_eq!((p.chasers, p.player), (8, true));
        assert_eq!(
            p.goal,
            Some(Goal {
                collect: 0,
                seconds: Some(120.0),
                lives: Some(3),
                reach: false,
                ordered: false
            })
        );
        assert_eq!(p.name(), "Hayatta kal");
        assert!(
            p.summary().iter().any(
                |l| l == "Görev: dayan, 2 dakika boyunca, 3 can (yayalara değersen can gider)"
            )
        );
        // Getting somewhere, with police after you and a clock.
        let p = describe("20 polis peşimde, 3 dakikada hedefe ulaş");
        assert_eq!(p.chasers, 20);
        assert!(p.walkers >= 40);
        let g = p.goal.unwrap();
        assert!(g.reach && g.collect == 1 && g.seconds == Some(180.0) && g.lives == Some(3));
        assert_eq!(p.name(), "Kaçış");
        assert_eq!(p.chaser_look, Some("polis"));
        assert!(p.settings().contains("\"chaser_look\":\"polis\""));
        assert_eq!(
            describe("zombiler beni kovalasın").chaser_look,
            Some("zombi")
        );
        let d = describe("5 kedi ve köpeklerle dolu bir mahalle");
        assert_eq!((d.animals, d.animal), (6, "köpek"), "the last said wins");
        let d = describe("sokakta 5 kedi");
        assert_eq!((d.animals, d.animal), (5, "kedi"));
        assert!(d.notes.is_empty() && d.settings().contains("\"animals\":5,\"animal\":\"kedi\""));
        assert!(
            d.summary()
                .iter()
                .any(|l| l == "5 kedi insanların arasında dolaşıyor")
        );
        assert_eq!(describe("köpeğim olsun").animals, 6);
        let d = describe("tavşan olarak oynayayım, gece 5 taş topla");
        assert_eq!(d.play_as, Some("tavşan"));
        assert!(
            d.player && d.animals == 0 && d.unknown.is_empty(),
            "{:?}",
            d.unknown
        );
        assert!(d.settings().contains("\"play_as\":\"tavşan\""));
        assert!(
            d.summary()
                .iter()
                .any(|l| l.contains("Tavşan olarak oynuyorsun"))
        );
        let d = describe("köpek olayım, sokakta kediler olsun");
        assert_eq!((d.play_as, d.animals, d.animal), (Some("köpek"), 6, "kedi"));
        assert_eq!(describe("köpeğim olsun").play_as, None);
        assert_eq!(describe("kedi olarak oyna").play_as, Some("kedi"));
        let d = describe("helikopterle uçayım");
        assert!(d.heli && d.player && d.notes.is_empty(), "{:?}", d.notes);
        assert!(d.settings().contains("\"heli\":true"));
        assert!(d.summary().iter().any(|l| l.contains("helikopter")));
        let d = describe("uçak olsun");
        assert!(d.heli && d.notes.iter().any(|n| n.starts_with("Uçak yerine")));
        let d = describe("araba süreyim, gece");
        assert!(
            d.player && d.cars >= 12 && d.notes.is_empty(),
            "{:?}",
            d.notes
        );
        assert!(d.summary().iter().any(|l| l.contains("binip sürebilirsin")));
        assert!(p.settings().contains("\"chasers\":20") && p.settings().contains("\"reach\":true"));
        // Gems with chasers: still a gem hunt, now with lives.
        let p = describe("az zombi, 5 taş topla");
        assert_eq!(
            (p.chasers, p.goal.map(|g| (g.collect, g.lives))),
            (3, Some((5, Some(3))))
        );
        // Only watching: chasers walk about, no goal.
        let p = describe("zombiler, karakter olmasın");
        assert!(!p.player && p.goal.is_none());
    }

    #[test]
    fn a_story_becomes_things_and_rules() {
        let p = describe(
            "Gece, anahtarı bulunca kapı açılsın ve zombiler kovalasın, kapıya varınca kazanayım",
        );
        let names: Vec<(&str, bool, bool)> = p
            .things
            .iter()
            .map(|t| (t.name.as_str(), t.zone, t.hidden))
            .collect();
        assert_eq!(names, [("anahtar", false, false), ("kapı", true, true)]);
        assert_eq!(
            p.rules,
            [
                ToldRule {
                    when: "aldı anahtar".into(),
                    then: vec!["göster kapı".into(), "kovalayan +8".into()],
                },
                ToldRule {
                    when: "ulaştı kapı".into(),
                    then: vec!["kazan".into()],
                },
            ]
        );
        assert!(p.night && p.player && p.chasers == 0);
        assert_eq!(
            p.goal.map(|g| (g.collect, g.seconds, g.lives)),
            Some((0, None, Some(3)))
        );
        assert!(p.unknown.is_empty(), "{:?}", p.unknown);
        assert_eq!(p.name(), "Gece macera");
        assert!(p.summary().contains(
            &"Kural: anahtar alınınca → kapı ortaya çıkar, 8 yaya kovalamaya başlar".into()
        ));
        // The players' rules read what it writes.
        let set = p.settings();
        let text = set
            .split("\"script\":\"")
            .nth(1)
            .unwrap()
            .split('"')
            .next()
            .unwrap();
        let script = crate::script::Script::parse(&text.replace("\\n", "\n")).unwrap();
        assert_eq!((script.things.len(), script.rules.len()), (2, 2));
        assert_eq!(script.things[0].far, Some(200.0));
    }

    #[test]
    fn quoted_lines_are_said_by_whoever_says_them() {
        let p = describe(
            "Başta komutan \"Anahtarı bul, kapıdan kaç!\" desin. Anahtarı alınca kapı açılsın ve polis: \"Dur! Kımıldama!\" Kapıya varınca kazan",
        );
        assert!(p.unknown.is_empty(), "{:?}", p.unknown);
        assert_eq!(p.rules[0].when, "süre 0");
        assert_eq!(
            p.rules[0].then,
            ["söyle Komutan: Anahtarı bul, kapıdan kaç!"]
        );
        let key = p.rules.iter().find(|r| r.when == "aldı anahtar").unwrap();
        assert!(
            key.then
                .contains(&"söyle Polis: Dur! Kımıldama!".to_string()),
            "{key:?}"
        );
        assert!(
            !key.then.iter().any(|t| t.starts_with("kovalayan")),
            "the police only speak"
        );
        assert!(
            p.summary()
                .iter()
                .any(|l| l.contains("Komutan der ki: “Anahtarı bul"))
        );
        // The players' rules read it.
        let set = p.settings();
        assert!(set.contains("söyle Komutan: Anahtarı bul, kapıdan kaç!"));
        // English, both ways round, and Ukrainian.
        let (p, _) = describe_in(
            "Find the key. When you take the key, the door opens and the cop says \"Stop!\". \"Run!\" shouts the captain.",
            Some(Lang::En),
        );
        let said: Vec<&String> = p
            .rules
            .iter()
            .flat_map(|r| &r.then)
            .filter(|t| t.starts_with("söyle"))
            .collect();
        assert!(said.contains(&&"söyle Cop: Stop!".to_string()), "{said:?}");
        assert!(
            said.contains(&&"söyle Captain: Run!".to_string()),
            "{said:?}"
        );
        let (p, _) = describe_in(
            "Візьми ключ. Коли візьмеш ключ, поліцейський каже «Стій!»",
            Some(Lang::Uk),
        );
        assert!(
            p.rules
                .iter()
                .flat_map(|r| &r.then)
                .any(|t| t == "söyle Поліцейський: Стій!"),
            "{:?}",
            p.rules
        );
        assert!(
            p.summary_in(Lang::Uk)
                .iter()
                .any(|l| l.contains("Поліцейський каже: «Стій!»"))
        );
    }

    #[test]
    fn people_talk_and_doors_need_keys() {
        let p = describe(
            "Bekçiyle konuş, \"Anahtar kulenin yanında.\" desin. Kapı anahtarla açılsın. Kapıya varınca kazan.",
        );
        assert!(p.unknown.is_empty(), "{:?}", p.unknown);
        let guard = p.things.iter().find(|t| t.name == "bekçi").unwrap();
        assert!(guard.person && guard.zone);
        let door = p.things.iter().find(|t| t.name == "kapı").unwrap();
        assert_eq!(door.needs.as_deref(), Some("anahtar"));
        assert!(!door.hidden, "a locked door stands from the start");
        assert_eq!(p.rules[0].when, "ulaştı bekçi");
        assert_eq!(p.rules[0].then, ["söyle Bekçi: Anahtar kulenin yanında."]);
        assert!(
            p.rules
                .iter()
                .any(|r| r.when == "ulaştı kapı" && r.then == ["kazan"])
        );
        let sum = p.summary().join("\n");
        assert!(sum.contains("Kişi: bekçi"), "{sum}");
        assert!(sum.contains("anahtar gerekir"), "{sum}");
        assert!(sum.contains("bekçi ile konuşunca"), "{sum}");
        let set = p.settings();
        assert!(set.contains("bekçi zone @40 shown person"), "{set}");
        assert!(set.contains("needs anahtar"), "{set}");
        // English and Ukrainian.
        let (p, _) = describe_in(
            "Talk to the guard, he says \"Run!\". The door needs the key. Reach the door to win.",
            Some(Lang::En),
        );
        assert!(
            p.things.iter().any(|t| t.name == "bekçi" && t.person),
            "{:?}",
            p.things
        );
        assert!(
            p.things
                .iter()
                .any(|t| t.name == "kapı" && t.needs.as_deref() == Some("anahtar")),
            "{:?} {:?}",
            p.things,
            p.unknown
        );
        let (p, _) = describe_in(
            "Поговори з охоронцем. Для дверей потрібен ключ.",
            Some(Lang::Uk),
        );
        assert!(
            p.things.iter().any(|t| t.name == "bekçi" && t.person),
            "{:?}",
            p.things
        );
        assert!(
            p.things
                .iter()
                .any(|t| t.name == "kapı" && t.needs.as_deref() == Some("anahtar")),
            "{:?} {:?}",
            p.things,
            p.unknown
        );
    }

    #[test]
    fn an_empty_field_to_build_on() {
        for (text, lang) in [
            ("boş bir alanda gece oynayayım", Lang::Tr),
            ("boş alanda kuleye varınca kazan", Lang::Tr),
            ("çayırda yağmur olsun", Lang::Tr),
            ("an empty field at night", Lang::En),
            ("нічне поле, дощ", Lang::Uk),
        ] {
            let (p, _) = describe_in(text, Some(lang));
            assert_eq!(p.base, Base::Alan, "{text}");
            assert!(p.unknown.is_empty(), "{text}: {:?}", p.unknown);
            assert!(p.settings().contains("\"base\":\"alan\"") || p.base.name() == "alan");
        }
        assert!(describe("boş bir alanda").summary()[0].starts_with("Boş, düz bir alan"));
    }

    #[test]
    fn a_place_that_does_something_does_not_end_a_gem_hunt() {
        for t in [
            "Messina'da 5 taş topla, kuleye varınca kar yağsın",
            "In Messina, collect 5 gems, when I reach the tower it starts snowing",
        ] {
            let p = describe_in(t, None).0;
            assert_eq!(p.goal.unwrap().collect, 5, "{t}");
            let wins: Vec<_> = p.rules.iter().filter(|r| r.then == ["kazan"]).collect();
            assert_eq!(wins.len(), 1, "{t}");
            assert_eq!(wins[0].when, "hepsi", "{t}");
        }
        // Told how it is won: as told.
        let p = describe("5 taş topla, kuleye varınca kazanayım");
        assert!(
            p.rules
                .iter()
                .any(|r| r.when == "ulaştı kule" && r.then == ["kazan"])
        );
    }

    #[test]
    fn rules_about_so_many_gems_are_not_the_goal() {
        let read = |t: &str| {
            let p = describe_in(t, None).0;
            let rules: Vec<String> = (p.rules.iter())
                .map(|r| format!("{} => {}", r.when, r.then.join("; ")))
                .collect();
            (p.goal.unwrap().collect, p.weather.is_some(), rules)
        };
        let snow = ["topladı 2 => hava kar 0.7", "hepsi => kazan"];
        for t in [
            "5 taş topla, 2 taş toplayınca kar yağsın",
            "In Messina collect 5 gems, when I collect 2 gems it starts snowing",
            "Збери 5 каменів, коли зберу 2 камені, піде сніг",
        ] {
            let (n, snowy, rules) = read(t);
            assert_eq!((n, snowy), (5, false), "{t}");
            assert_eq!(rules, snow, "{t}");
        }
        // No number of gems told: enough for the rules.
        assert_eq!(read("8 taş toplayınca gece olsun").0, 8);
        assert_eq!(
            read("her taş topladığımda 1 puan, 12 puanda kazanayım").0,
            12
        );
        for t in [
            "taşların hepsini toplayınca kapı açılsın, kapıya varınca kazanayım",
            "Collect 10 gems. When all gems are collected the door opens, reach the door to win",
        ] {
            let (n, _, rules) = read(t);
            assert_eq!(n, 10, "{t}");
            assert_eq!(
                rules,
                ["hepsi => göster kapı", "ulaştı kapı => kazan"],
                "{t}"
            );
        }
        // A game with rules can still be won by its gems.
        let (_, _, rules) = read("10 taş topla, 10 saniye sonra kar yağsın");
        assert_eq!(rules[1], "hepsi => kazan");
        // Said back as told.
        let p = describe("5 taş topla, 2 taş toplayınca kar yağsın");
        let said = p.summary_in(Lang::Tr).join("\n");
        assert!(said.contains("2 taş toplanınca → "), "{said}");
    }

    #[test]
    fn numbers_told_in_words() {
        let p = describe(
            "Her robot devirdiğimde 1 puan kazanayım, 10 puanda kazanayım. Zombiler kovalasın.",
        );
        assert!(p.unknown.is_empty(), "{:?}", p.unknown);
        assert!(
            p.rules
                .iter()
                .any(|r| r.when == "her devirdi" && r.then == ["puan +1"]),
            "{:?}",
            p.rules
        );
        assert!(
            p.rules
                .iter()
                .any(|r| r.when == "puan >= 10" && r.then == ["kazan"]),
            "{:?}",
            p.rules
        );
        let sum = p.summary().join("\n");
        assert!(
            sum.contains("her yaya devrildiğinde → 1 puan kazanırsın"),
            "{sum}"
        );
        assert!(
            sum.contains("puan 10 olunca → kazanırsın") || sum.contains("puan 10 olunca"),
            "{sum}"
        );
        // The players read the rules it makes.
        let set = p.settings();
        assert!(set.contains("rule her devirdi => puan +1"), "{set}");
        let p = describe("her 30 saniyede 5 yıldız gelsin, 100 yıldıza ulaşınca kazan");
        assert!(
            p.rules
                .iter()
                .any(|r| r.when == "her 30" && r.then == ["yıldız +5"]),
            "{:?}",
            p.rules
        );
        assert!(
            p.rules.iter().any(|r| r.when == "yıldız >= 100"),
            "{:?}",
            p.rules
        );
        // Gold and money are gems to collect, as before.
        let p = describe("20 altın topla");
        assert!(p.rules.is_empty() && p.unknown.is_empty(), "{:?}", p.rules);
        assert!(p.unknown.is_empty(), "{:?}", p.unknown);
        let p = describe("her devirdiğimde 2 puan kaybedeyim");
        assert!(
            p.rules.iter().any(|r| r.then == ["puan -2"]),
            "{:?}",
            p.rules
        );
        // English and Ukrainian.
        let (p, _) = describe_in(
            "Each time I knock someone down I get a point; reach 10 points to win.",
            Some(Lang::En),
        );
        assert!(
            p.rules
                .iter()
                .any(|r| r.when == "her devirdi" && r.then == ["puan +1"]),
            "{:?} {:?}",
            p.rules,
            p.unknown
        );
        assert!(
            p.rules
                .iter()
                .any(|r| r.when == "puan >= 10" && r.then == ["kazan"]),
            "{:?}",
            p.rules
        );
        assert!(
            p.summary_in(Lang::En)
                .join("\n")
                .contains("you get 1 points")
        );
        let (p, _) = describe_in(
            "Кожні 20 секунд 3 очки; набери 30 очок, щоб перемогти.",
            Some(Lang::Uk),
        );
        assert!(
            p.rules
                .iter()
                .any(|r| r.when == "her 20" && r.then == ["puan +3"]),
            "{:?} {:?}",
            p.rules,
            p.unknown
        );
        assert!(
            p.rules.iter().any(|r| r.when == "puan >= 30"),
            "{:?}",
            p.rules
        );
    }

    #[test]
    fn new_figures_chase_or_are_played() {
        let d = describe("gece 6 iskelet kovalasın, 5 taş topla");
        assert_eq!((d.chasers, d.chaser_look), (6, Some("iskelet")));
        assert!(d.summary().join("\n").contains("iskeletler"));
        // Played, not chasing; the chasers are what else is said.
        let d = describe("şövalye olarak oynayayım, 4 korsan kovalasın, 5 taş topla");
        assert_eq!(d.play_as, Some("şövalye"));
        assert_eq!((d.chasers, d.chaser_look), (4, Some("korsan")));
        assert!(d.summary().join("\n").contains("kılıç sallar"));
        let d = describe("ninja olarak oyna");
        assert_eq!((d.play_as, d.chasers), (Some("ninja"), 0));
        let (d, _) = describe_in(
            "Play as a knight, 5 skeletons chase me, collect 5 gems",
            Some(Lang::En),
        );
        assert_eq!(
            (d.play_as, d.chaser_look),
            (Some("şövalye"), Some("iskelet"))
        );
        let (d, _) = describe_in("Граю за ніндзя, 3 пірати женуться за мною", Some(Lang::Uk));
        assert_eq!((d.play_as, d.chaser_look), (Some("ninja"), Some("korsan")));
        for f in crate::FIGURES {
            assert!(crate::chaser_look(f).is_some(), "{f}");
        }
    }

    #[test]
    fn the_new_things_and_places_are_known_in_three_languages() {
        let p = describe("Tacı alınca mağara açılsın. Mağaraya varınca kazanayım.");
        let r = p.rules.iter().find(|r| r.when == "aldı taç").unwrap();
        assert_eq!(r.then, ["göster mağara"], "{:?}", p.unknown);
        assert!(p.rules.iter().any(|r| r.when == "ulaştı mağara"));
        let p = describe("Çekici ve yüzüğü bulunca değirmene git, çiftliğe varınca kazan.");
        let named: Vec<&str> = p.things.iter().map(|t| t.name.as_str()).collect();
        for n in ["çekiç", "yüzük", "değirmen", "çiftlik"] {
            assert!(named.contains(&n), "{n} in {named:?}");
        }
        let (p, _) = describe_in(
            "When I take the crown the cave opens. Reach the cave to win.",
            Some(Lang::En),
        );
        assert!(
            p.rules.iter().any(|r| r.when == "aldı taç"),
            "{:?} {:?}",
            p.rules,
            p.unknown
        );
        let (p, _) = describe_in(
            "Візьми корону, тоді відкриється печера. Дійди до печери, щоб перемогти.",
            Some(Lang::Uk),
        );
        let named: Vec<&str> = p.things.iter().map(|t| t.name.as_str()).collect();
        assert!(
            named.contains(&"taç") && named.contains(&"mağara"),
            "{named:?}"
        );
        assert_eq!(thing_name("mezarlık", Lang::En), "graveyard");
        assert_eq!(thing_name("kupa", Lang::Uk), "кубок");
    }

    #[test]
    fn rules_that_blow_things_up() {
        let p = describe("Anahtarı alınca kapı patlasın. Kapıya varınca kazanayım.");
        let r = p.rules.iter().find(|r| r.when == "aldı anahtar").unwrap();
        assert_eq!(r.then, ["patlat kapı"], "{:?}", p.unknown);
        assert!(p.summary().join("\n").contains("kapı patlar"));
        let (p, _) = describe_in(
            "When I take the key the door explodes. Reach the door to win.",
            Some(Lang::En),
        );
        let r = p.rules.iter().find(|r| r.when == "aldı anahtar").unwrap();
        assert_eq!(r.then, ["patlat kapı"], "{:?}", p.unknown);
    }

    #[test]
    fn rules_that_wait() {
        let p = describe(
            "Anahtarı alınca kapı açılsın, 10 saniye sonra kapı kapansın. Kapıya varınca kazanayım.",
        );
        assert!(p.unknown.is_empty(), "{:?}", p.unknown);
        let r = p.rules.iter().find(|r| r.when == "aldı anahtar").unwrap();
        assert_eq!(r.then, ["göster kapı", "bekle 10", "gizle kapı"]);
        let sum = p.summary().join("\n");
        assert!(
            sum.contains("kapı ortaya çıkar, 10 saniye sonra, kapı kaybolur"),
            "{sum}"
        );
        // The players read it.
        let set = p.settings();
        let text = set
            .split("\"script\":\"")
            .nth(1)
            .unwrap()
            .split('"')
            .next()
            .unwrap();
        crate::script::Script::parse(&text.replace("\\n", "\n")).unwrap();
        // English and Ukrainian.
        let (p, _) = describe_in(
            "When I take the key the door opens; 10 seconds later the door closes.",
            Some(Lang::En),
        );
        assert!(
            p.rules
                .iter()
                .any(|r| r.then.contains(&"bekle 10".to_string())),
            "{:?} {:?}",
            p.rules,
            p.unknown
        );
        let (p, _) = describe_in(
            "Коли візьмеш ключ, двері відчиняться, через 10 секунд двері зачиняться.",
            Some(Lang::Uk),
        );
        assert!(
            p.rules
                .iter()
                .any(|r| r.then.contains(&"bekle 10".to_string())),
            "{:?} {:?}",
            p.rules,
            p.unknown
        );
    }

    #[test]
    fn a_question_with_answers_to_pick() {
        let p = describe(
            "Bekçiyle konuş, \"Bize yardım eder misin?\" diye sorsun. \"Evet\" ise kapı açılsın, \"Hayır\" ise zombiler kovalasın. Kapıya varınca kazanayım.",
        );
        assert!(p.unknown.is_empty(), "{:?}", p.unknown);
        let talk = p.rules.iter().find(|r| r.when == "ulaştı bekçi").unwrap();
        assert_eq!(
            talk.then,
            ["sor Bekçi: Bize yardım eder misin? / Evet / Hayır"]
        );
        assert!(
            p.rules
                .iter()
                .any(|r| r.when == "cevap = 1" && r.then == ["göster kapı"]),
            "{:?}",
            p.rules
        );
        assert!(
            p.rules
                .iter()
                .any(|r| r.when == "cevap = 2" && r.then == ["kovalayan +8"]),
            "{:?}",
            p.rules
        );
        let sum = p.summary().join("\n");
        assert!(
            sum.contains("Bekçi sorar: “Bize yardım eder misin?” (Evet / Hayır)"),
            "{sum}"
        );
        assert!(
            sum.contains("“Evet” seçilince → kapı ortaya çıkar"),
            "{sum}"
        );
        // The players read it.
        let set = p.settings();
        let text = set
            .split("\"script\":\"")
            .nth(1)
            .unwrap()
            .split('"')
            .next()
            .unwrap();
        crate::script::Script::parse(&text.replace("\\n", "\n")).unwrap();
        // English and Ukrainian.
        let (p, _) = describe_in(
            "Talk to the guard, he asks \"Will you help?\". If \"Yes\" the door opens, if \"No\" zombies chase me.",
            Some(Lang::En),
        );
        assert!(
            p.rules
                .iter()
                .flat_map(|r| &r.then)
                .any(|t| t == "sor Bekçi: Will you help? / Yes / No"),
            "{:?} {:?}",
            p.rules,
            p.unknown
        );
        let (p, _) = describe_in(
            "Поговори з охоронцем, він питає «Допоможеш?». Якщо «Так», двері відчиняться.",
            Some(Lang::Uk),
        );
        // One answer only: it is only said.
        assert!(
            p.rules
                .iter()
                .flat_map(|r| &r.then)
                .any(|t| t == "söyle Bekçi: Допоможеш?"),
            "{:?} {:?}",
            p.rules,
            p.unknown
        );
    }

    #[test]
    fn a_short_story_fills_in_the_rest() {
        // A thing and a place, nothing else said: the thing opens the place, the place wins.
        let p = describe("sandığı bul, sonra kuleye git, 3 dakika");
        assert_eq!(p.things.len(), 2);
        assert_eq!(
            p.goal.map(|g| g.collect),
            Some(0),
            "no gems: the story is the game"
        );
        assert_eq!(p.rules.len(), 2);
        assert_eq!(p.rules[0].then[0], "göster kule");
        assert_eq!(p.rules[1].then, ["kazan"]);
        assert_eq!(p.goal.map(|g| g.seconds), Some(Some(180.0)));
        // Things only: take them all.
        let p = describe("kristal, iksir ve kitap topla");
        assert_eq!(p.things.len(), 3);
        assert_eq!(
            p.rules,
            [ToldRule {
                when: "hepsi".into(),
                then: vec!["kazan".into()]
            }]
        );
        // A life for a thing.
        let p = describe("iksiri alınca can kazanayım, çıkışa ulaşınca bitsin");
        assert_eq!(p.rules[0].then, ["can +1"]);
        assert_eq!(
            p.rules[1],
            ToldRule {
                when: "ulaştı çıkış".into(),
                then: vec!["kazan".into()]
            }
        );
        // No story: as before.
        assert!(describe("gece 10 taş topla").rules.is_empty());
    }

    #[test]
    fn limits_hold_and_settings_read_back() {
        let p = describe("5000 robot ve 900 araba, 100 taş, 1 saniye");
        assert_eq!((p.walkers, p.cars), (400, 60));
        let g = p.goal.unwrap();
        assert_eq!((g.collect, g.seconds), (40, Some(20.0)));
        let s = describe("hafif kar, 30 robot, 8 taş topla").settings();
        assert!(s.contains("\"weather\":[\"snow\",0.4]") && s.contains("\"walkers\":30"));
        assert!(
            s.contains("\"goal\":{\"collect\":8,\"time\":null,\"lives\":null,\"reach\":false,\"ordered\":false}")
        );
    }

    /// The same games told in Turkish, English and Ukrainian come out the same.
    #[test]
    fn told_in_three_languages() {
        let same = |tr: &str, en: &str, uk: &str| {
            let a = describe(tr);
            for (text, lang) in [(en, Lang::En), (uk, Lang::Uk)] {
                let (b, found) = describe_in(text, None);
                assert_eq!(found, lang, "{text}");
                let key = |p: &Plan| {
                    format!(
                        "{:?}",
                        (
                            (p.base, p.night, p.weather.map(|w| w.0)),
                            (p.chasers > 0, p.chaser_look, p.player),
                            p.goal
                                .map(|g| (g.collect, g.seconds, g.lives, g.reach, g.ordered)),
                            (p.play_as, p.heli, p.animals > 0, p.cars > 0),
                            p.things.iter().map(|t| &t.name).collect::<Vec<_>>(),
                            &p.rules,
                        )
                    )
                };
                assert_eq!(
                    key(&a),
                    key(&b),
                    "\n{tr}\n{text}\n{:?}",
                    to_turkish(text, lang)
                );
            }
        };
        same(
            "gece yağmur yağsın, 3 dakikada 12 taş topla, 3 canım olsun",
            "rainy night, collect 12 gems in 3 minutes, 3 lives",
            "вночі дощ, збери 12 каменів за 3 хвилини, 3 життя",
        );
        same(
            "harabe, gece, 12 zombi, karakterle oyna, hayatta kal, 90 saniye",
            "ruins at night, 12 zombies, play a character, survive 90 seconds",
            "руїни, ніч, 12 зомбі, граю персонажем, виживи 90 секунд",
        );
        same(
            "karlı bir tepe, trafik istemiyorum",
            "a snowy hill, no traffic",
            "сніжний пагорб, без трафіку",
        );
        same(
            "20 polis peşimde, 3 dakikada hedefe ulaş",
            "20 police chase me, reach the goal in 3 minutes",
            "20 поліцейських женуться за мною, дістанься до мети за 3 хвилини",
        );
        same(
            "tavşan olarak oynayayım, gece 5 taş topla",
            "I want to play as a rabbit, collect 5 gems at night",
            "хочу грати за кролика, вночі збери 5 каменів",
        );
        same(
            "helikopterle uçayım",
            "let me fly a helicopter",
            "хочу літати на гелікоптері",
        );
        same(
            "sokakta 5 kedi, araba süreyim",
            "5 cats on the street, I want to drive a car",
            "5 котів на вулиці, хочу кермувати машиною",
        );
        same(
            "anahtarı alınca kapı açılsın ve zombiler kovalasın, kapıya ulaşınca kazan",
            "when I take the key the door opens and zombies chase me, reach the door to win",
            "коли візьму ключ, відчиняться двері і зомбі женуться за мною, дійду до дверей і виграю",
        );
        same(
            "sandığı bul, sonra kuleye git, 3 dakika",
            "find the chest, then go to the tower, 3 minutes",
            "знайди скриню, потім іди до вежі, 3 хвилини",
        );
    }

    #[test]
    fn said_back_in_the_language_told() {
        let (p, l) = describe_in("rainy night, collect 12 gems in 3 minutes, 3 lives", None);
        let s = p.summary_in(l);
        assert!(
            s.iter()
                .any(|x| x == "Night, moderate rain" || x.starts_with("Night,")),
            "{s:?}"
        );
        assert!(
            s.iter().any(|x| x
                == "Goal: collect 12 gems in 3 minutes, 3 lives (touching a walker costs one)"),
            "{s:?}"
        );
        assert_eq!(p.name_in(l), "Rainy night gem hunt");
        let (p, l) = describe_in("вночі збери 12 каменів за 3 хвилини, 3 життя", None);
        let s = p.summary_in(l);
        assert!(
            s.iter()
                .any(|x| x.starts_with("Завдання: збери 12 камінців за 3 хвилини")),
            "{s:?}"
        );
        let (p, _) = describe_in("aliens with lasers at night", None);
        assert_eq!(p.unknown, ["aliens", "lasers"]);
        assert!(p.night);
        assert_eq!(
            note_in("Kaydetme henüz yok", Lang::Uk),
            "Збереження ще немає"
        );
    }

    #[test]
    fn horses_and_wolves() {
        let d = describe("at olarak oynayayım, kurtlar beni kovalasın");
        assert_eq!(
            (d.play_as, d.chaser_look, d.chasers > 0),
            (Some("at"), Some("kurt"), true)
        );
        let d = describe("kurt olayım, köyde atlar dolaşsın");
        assert_eq!(
            (d.play_as, d.animal, d.animals > 0),
            (Some("kurt"), "at", true)
        );
        let d = describe("ormanda 5 kurt olsun");
        assert_eq!((d.animal, d.animals, d.chasers), ("kurt", 5, 0));
        // Jumping and rescuing are not horses and wolves.
        let d = describe("atla ve prensesi kurtar");
        assert_eq!((d.animals, d.play_as), (0, None));
        let t = crate::lang::to_turkish("play as a horse, wolves chase me", crate::lang::Lang::En);
        let d = describe(&t);
        assert_eq!((d.play_as, d.chaser_look), (Some("at"), Some("kurt")));
    }

    #[test]
    fn balls_crates_doors_and_chains_to_knock_about() {
        let d = describe("boş alan, 3 top, birkaç kasa, bir zincir ve menteşeli kapı olsun");
        assert_eq!(
            d.props,
            vec![("ball", 3), ("crate", 3), ("chain", 1), ("door", 1)]
        );
        assert!(d.things.is_empty() && d.rules.is_empty(), "{:?}", d.things);
        assert!(d.unknown.is_empty(), "{:?}", d.unknown);
        let s = d.settings();
        assert!(s.contains("prop ball @5\\nprop ball @7.5\\n"), "{s}");
        assert!(s.contains("prop door @"), "{s}");
        // The lines read as the players read them.
        let text = s.split("\"script\":\"").nth(1).unwrap();
        let text = text.split('"').next().unwrap().replace("\\n", "\n");
        assert!(crate::script::Script::parse(&text).is_ok(), "{text}");
        assert!(
            d.summary()
                .iter()
                .any(|l| l.contains("⚽ 3 top") && l.contains("🚪 1"))
        );
        // "topla" is to collect, not a ball; "kapı" alone is the story's.
        let d = describe("10 elmas topla");
        assert!(d.props.is_empty());
        let d = describe("anahtarı bulunca kapı açılsın");
        assert!(d.props.is_empty() && !d.things.is_empty());
        // None: "top olmasın".
        assert!(describe("top olmasın").props.is_empty());
        // In English and Ukrainian.
        let (d, _) = describe_in("five balls, two crates and a hinged door", Some(Lang::En));
        assert_eq!(d.props, vec![("ball", 5), ("crate", 2), ("door", 1)]);
        assert!(d.summary_in(Lang::En).iter().any(|l| l.contains("5 balls")));
        let (d, _) = describe_in("три м'ячі і ланцюг", Some(Lang::Uk));
        assert_eq!(d.props, vec![("ball", 3), ("chain", 1)]);
        assert!(d.summary_in(Lang::Uk).iter().any(|l| l.contains("3 м'ячі")));
    }

    #[test]
    fn a_real_place_is_taken_out_and_played_on_its_own_map() {
        let cases = [
            (
                "Messina'da gece 10 taş topla",
                Some("Messina"),
                "gece 10 taş topla",
            ),
            (
                "Gece New York'ta zombiler kovalasın",
                Some("New York"),
                "Gece zombiler kovalasın",
            ),
            (
                "Gece İstanbul Kadıköy'de yarış",
                Some("İstanbul Kadıköy"),
                "Gece yarış",
            ),
            (
                "Roma'ya ulaş, yağmur olsun",
                Some("Roma"),
                "ulaş, yağmur olsun",
            ),
            (
                "yer: Piazza Duomo, Messina. 5 taş topla",
                Some("Piazza Duomo, Messina"),
                "5 taş topla",
            ),
            (
                "Collect 5 gems in Paris at night",
                Some("Paris"),
                "Collect 5 gems at night",
            ),
            ("In Rome, police chase me", Some("Rome"), "police chase me"),
            (
                "Drift game in Shibuya, Tokyo at night",
                Some("Shibuya, Tokyo"),
                "Drift game at night",
            ),
            // Not places: no capital, or a capital that starts the sentence with no ending.
            (
                "gece mahallede 3 taş topla",
                None,
                "gece mahallede 3 taş topla",
            ),
            ("Gece yağmurlu tepede", None, "Gece yağmurlu tepede"),
            ("Brug'un hazinesini bul", None, "Brug'un hazinesini bul"),
            ("Piazza Duomo'da 3 taş", Some("Piazza Duomo"), "3 taş"),
        ];
        for (text, place, rest) in cases {
            let (r, p) = place_of(text);
            assert_eq!((p.as_deref(), r.as_str()), (place, rest), "{text}");
        }
        let p = describe("Messina'da gece karlı harabede 4 taş topla");
        assert_eq!(p.place.as_deref(), Some("Messina"));
        assert_eq!(p.base, Base::Mahalle, "the place is the map, not the ruins");
        assert!(
            p.summary()[0].starts_with("Messina (gerçek harita"),
            "{:?}",
            p.summary()
        );
        assert!(p.unknown.is_empty(), "{:?}", p.unknown);
        assert!(p.night && p.goal.is_some_and(|g| g.collect == 4));
        assert!(
            p.settings().contains(",\"place\":\"Messina\""),
            "{}",
            p.settings()
        );
        let (p, _) = describe_in("Collect 5 gems in Paris at night", None);
        assert_eq!((p.place.as_deref(), p.night), (Some("Paris"), true));
        assert!(!describe("gece 3 taş topla").settings().contains("place"));
    }

    #[test]
    fn a_drift_game_is_told_in_three_languages() {
        for (text, points, place) in [
            ("Tokyo Shibuya'da gece drift oyunu", 3000, true),
            ("Tokyo'da drift yapayım, 5000 puanda kazanayım", 5000, true),
            ("drift arabası süreyim, 8000 drift puanı topla", 8000, false),
            (
                "Drift game in Shibuya, Tokyo, at night, in the rain",
                3000,
                true,
            ),
            ("I want to drift, 5000 points to win", 5000, false),
            ("Нічний дрифт під дощем", 3000, false),
        ] {
            let (p, l) = describe_in(text, None);
            assert!(p.drift && p.player && p.cars == 0, "{text}: {p:?}");
            assert_eq!(p.goal.map(|g| g.collect), Some(0), "{text}");
            assert_eq!(p.rules[0].when, format!("drift >= {points}"), "{text}");
            assert_eq!(p.place.is_some(), place, "{text}");
            assert!(p.unknown.is_empty(), "{text}: {:?}", p.unknown);
            let s = p.settings_in(l);
            assert!(s.contains("\"script\":\"drift\\nrule drift >= "), "{s}");
        }
        let p = describe("neon ışıklı Tokyo'da gece drift");
        assert!(p.neon && p.settings().contains(",\"neon\":true"));
        assert!(p.unknown.is_empty(), "{:?}", p.unknown);
        let p = describe("drift, 10 araba, 2 dakika");
        assert_eq!((p.cars, p.goal.unwrap().seconds), (10, Some(120.0)));
        assert!(!describe("araba süreyim").drift);
    }

    #[test]
    fn a_character_told_in_words_is_made_anew() {
        use crate::kilik::Extra;
        let p = describe("kırmızı şapkalı dev bir şövalye olarak oyna, gece 5 taş topla");
        let l = p.look.clone().expect("a character");
        assert_eq!(
            (l.base, l.size, l.extras[0].0),
            ("şövalye", 1.6, Extra::Hat)
        );
        assert_eq!(
            (p.play_as, p.player, p.night),
            (Some("şövalye"), true, true)
        );
        assert!(p.unknown.is_empty(), "{:?}", p.unknown);
        assert!(
            p.summary()
                .iter()
                .any(|s| s.starts_with("Karakter: dev kırmızı şapkalı şövalye")),
            "{:?}",
            p.summary()
        );
        assert!(
            p.settings()
                .contains(",\"look\":\"dev kırmızı şapkalı şövalye\""),
            "{}",
            p.settings()
        );
        let p = describe("karakterim mavi gömlekli, sakallı, şişman bir adam olsun, 3 taş topla");
        let l = p.look.clone().expect("a character");
        assert_eq!((l.base, l.wide), ("insan", 1.35));
        assert_eq!((p.play_as, p.player), (None, true));
        assert!(p.unknown.is_empty(), "{:?}", p.unknown);
        assert!(p.goal.is_some_and(|g| g.collect == 3));
        // One the game has no file to play as: made anew, the person where it cannot be.
        let p = describe("yeşil tenli kanatlı bir büyücü olarak oyna");
        assert_eq!(
            (p.look.as_ref().map(|l| l.base), p.play_as),
            (Some("büyücü"), None)
        );
        assert!(p.unknown.is_empty(), "{:?}", p.unknown);
        // A plain kind is the game's own, as before.
        let p = describe("şövalye olarak oyna");
        assert_eq!((p.look, p.play_as), (None, Some("şövalye")));
        // A place and a character together.
        let p = describe("Messina'da altın taçlı minik bir kedi olarak oyna");
        assert_eq!(p.place.as_deref(), Some("Messina"));
        assert_eq!(p.look.map(|l| (l.base, l.size)), Some(("kedi", 0.6)));
    }

    #[test]
    fn beings_and_characters_are_told_in_three_languages() {
        // A being with no model in the game, by name: made from the table, the wolf where
        // it cannot be.
        let p = describe("dinozor olarak oyna, 5 taş topla");
        assert_eq!(p.look.as_ref().map(|l| l.base), Some("dinozor"));
        assert_eq!(p.play_as, Some("kurt"));
        assert!(p.unknown.is_empty(), "{:?}", p.unknown);
        let p = describe("karakterim minik pembe bir fil olsun");
        let l = p.look.unwrap();
        assert_eq!(
            (l.base, l.size, l.main),
            ("fil", 0.6, Some([0.95, 0.5, 0.7]))
        );
        // English.
        let (p, lang) = describe_in(
            "Play as a giant knight with a red hat, collect 5 gems at night",
            None,
        );
        assert_eq!(lang, Lang::En);
        let l = p.look.clone().expect("a character");
        assert_eq!((l.base, l.size), ("şövalye", 1.6));
        assert_eq!(
            l.extras,
            vec![(crate::kilik::Extra::Hat, Some([0.8, 0.1, 0.08]))]
        );
        assert_eq!(p.play_as, Some("şövalye"));
        assert!(p.night && p.goal.is_some_and(|g| g.collect == 5), "{p:?}");
        let (p, _) = describe_in("My character is a tiny pink elephant", None);
        assert_eq!(p.look.map(|l| (l.base, l.size)), Some(("fil", 0.6)));
        let (p, _) = describe_in("Play as a polar bear in Oslo", None);
        assert_eq!(p.look.map(|l| l.base), Some("kutup ayısı"));
        assert_eq!(p.place.as_deref(), Some("Oslo"));
        // Ukrainian.
        let (p, lang) = describe_in(
            "Грати за велетенського лицаря у червоному капелюсі, вночі збери 5 каменів",
            None,
        );
        assert_eq!(lang, Lang::Uk);
        let l = p.look.clone().expect("a character");
        assert_eq!((l.base, l.size), ("şövalye", 1.6));
        assert_eq!(l.extras[0].0, crate::kilik::Extra::Hat);
        assert!(p.night && p.goal.is_some_and(|g| g.collect == 5), "{p:?}");
        let (p, _) = describe_in(
            "Мій персонаж — маленький білий кіт із золотою короною",
            None,
        );
        let l = p.look.unwrap();
        assert_eq!(
            (l.base, l.size, l.main),
            ("kedi", 0.65, Some([0.92, 0.92, 0.9]))
        );
        assert_eq!(
            l.extras[0],
            (crate::kilik::Extra::Crown, Some([0.95, 0.75, 0.2]))
        );
        let (p, _) = describe_in("Грати за дракона", None);
        assert_eq!(p.look.map(|l| l.base), Some("ejderha"));
    }

    #[test]
    fn rules_told_in_other_words_in_three_languages() {
        let rules = |text: &str| {
            let (p, _) = describe_in(text, None);
            assert!(p.unknown.is_empty(), "{text}: {:?}", p.unknown);
            p.rules
                .iter()
                .map(|r| format!("{} => {}", r.when, r.then.join("; ")))
                .collect::<Vec<_>>()
        };
        let has = |text: &str, want: &str| {
            let r = rules(text);
            assert!(r.iter().any(|x| x == want), "{text}: {r:?}");
        };
        // Turkish.
        has(
            "anahtarı alınca köprü çöksün",
            "aldı anahtar => patlat köprü",
        );
        has(
            "kırmızı kapıya dokununca kuleye ışınlan",
            "ulaştı kapı => ışınla kule",
        );
        has("sandığı açınca, 10 altın kazan", "aldı sandık => altın +10");
        has(
            "kuleye varınca gece olsun ve yağmur yağsın",
            "ulaştı kule => gece; hava yağmur 0.7",
        );
        has(
            "kuleye varınca sabah olsun ve hava açılsın",
            "ulaştı kule => gündüz; hava açık",
        );
        has("iksiri içince hızlı koş", "aldı iksir => hız +50");
        has(
            "hazineyi bulunca yağmur yağsın ve 5 zombi gelsin",
            "aldı hazine => hava yağmur 0.7; kovalayan +5",
        );
        has("bombaya dokunursam öleyim", "aldı bomba => kaybet");
        has("yakalanırsam 1 canım gitsin", "yakalandı => can -1");
        has("kristali alınca 3 can kazan", "aldı kristal => can +3");
        has(
            "her zombi öldürdüğümde 1 puan kazan, 10 puanda kazan",
            "her devirdi => puan +1",
        );
        has(
            "kitabı okuyunca \"Sır çözüldü\" yazsın",
            "aldı kitap => söyle Sır çözüldü",
        );
        has(
            "köprüye gelince köprü patlasın",
            "ulaştı köprü => patlat köprü",
        );
        // "olsun" is not dying ("öl").
        let r = rules("kristali alınca gece olsun");
        assert!(!r.iter().any(|x| x.contains("kaybet")), "{r:?}");
        // Not reaching it in time is the game's clock, not a rule that loses on reaching it.
        let (p, _) = describe_in("3 dakika içinde kaleye ulaşamazsam kaybedeyim", None);
        assert!(
            p.unknown.is_empty() && p.goal.is_some_and(|g| g.seconds == Some(180.0)),
            "{p:?}"
        );
        assert!(
            !p.rules
                .iter()
                .any(|r| r.then.contains(&"kaybet".to_string())),
            "{:?}",
            p.rules
        );
        // English.
        has(
            "When I take the key, the bridge collapses",
            "aldı anahtar => patlat köprü",
        );
        has(
            "When I touch the door, teleport me to the tower",
            "ulaştı kapı => ışınla kule",
        );
        has(
            "When I open the chest, I get 10 gold",
            "aldı sandık => altın +10",
        );
        has("When I reach the tower, night falls", "ulaştı kule => gece");
        has(
            "When I drink the potion, run faster",
            "aldı iksir => hız +50",
        );
        has("If I get caught, I lose a life", "yakalandı => can -1");
        has(
            "When I find the treasure, it starts raining and 5 zombies come",
            "aldı hazine => hava yağmur 0.7; kovalayan +5",
        );
        // Ukrainian.
        has(
            "Коли візьму ключ, міст обвалиться",
            "aldı anahtar => patlat köprü",
        );
        has(
            "Коли торкнуся дверей, телепортуй мене до вежі",
            "ulaştı kapı => ışınla kule",
        );
        has(
            "Коли відкрию скриню, отримаю 10 золота",
            "aldı sandık => altın +10",
        );
        has("Коли дійду до вежі, настане ніч", "ulaştı kule => gece");
        has(
            "Якщо мене спіймають, я втрачу одне життя",
            "yakalandı => can -1",
        );
        // On the game's clock.
        has(
            "3 saniye sonra gece olsun ve kar yağsın ve hızlı koş",
            "sonra 3 => gece; hava kar 0.7; hız +50",
        );
        has(
            "1 dakika sonra yağmur yağsın",
            "sonra 60 => hava yağmur 0.7",
        );
        has(
            "After 5 seconds teleport me to the tower",
            "sonra 5 => ışınla kule",
        );
        has("Через 3 секунди настане ніч", "sonra 3 => gece");
        // ... and "3 saniye sonra" inside a rule is still a wait in it.
        has(
            "Anahtarı alınca kapı açılsın, 10 saniye sonra kapı kapansın",
            "aldı anahtar => göster kapı; bekle 10; gizle kapı",
        );
        // Said plainly.
        let (p, _) = describe_in("yakalanırsam 1 canım gitsin", None);
        assert!(
            p.summary()
                .iter()
                .any(|l| l == "Kural: yakalanınca → 1 can kaybedersin"),
            "{:?}",
            p.summary()
        );
    }
}

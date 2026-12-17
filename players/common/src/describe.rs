//! A game told in plain Turkish, turned into a plan the factory and the players understand: which
//! map, day or night, the weather, how many walkers and cars, whether someone plays, and the goal.
//! It knows a fixed set of words (no AI): what it does not understand it leaves at the defaults,
//! and it says what it understood (`Plan::summary`), so the person can check before playing.

/// The maps games can be made on (built in advance).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Base {
    /// The sample town, in autumn.
    Mahalle,
    /// Malatya on its hills.
    Tepe,
    /// The sample town after the end of the world, in winter.
    Harabe,
}

impl Base {
    pub fn name(self) -> &'static str {
        match self {
            Base::Mahalle => "mahalle",
            Base::Tepe => "tepe",
            Base::Harabe => "harabe",
        }
    }

    fn told(self) -> &'static str {
        match self {
            Base::Mahalle => "Sonbaharda bir mahalle",
            Base::Tepe => "Malatya'da tepeli bir mahalle",
            Base::Harabe => "Kışın, kıyamet sonrası yıkık bir mahalle",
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
            night: false,
            weather: None,
            walkers: 60,
            cars: 0,
            chasers: 0,
            chaser_look: None,
            animals: 0,
            animal: "köpek",
            heli: false,
            play_as: None,
            player: false,
            goal: None,
            notes: Vec::new(),
            unknown: Vec::new(),
            things: Vec::new(),
            rules: Vec::new(),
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
            {
                used[start..start + len].iter_mut().for_each(|u| *u = true);
                return Some(Much::Num(n));
            }
        }
        let Some(k) = i.checked_sub(1 + gap) else {
            continue;
        };
        let w = &words[k];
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

/// Words that carry no setting ("bir", "olsun", "istiyorum"...): not listed as not understood.
const PLAIN: &[&str] = &[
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

/// "When": a word ending as "bulunca", "varınca", "bulduğumda", "aldıktan" (sonra).
fn is_when(w: &Word) -> bool {
    let t = &w.text;
    ["inca", "ince", "unca", "unce"]
        .iter()
        .any(|e| t.ends_with(e))
        || ((t.ends_with("da") || t.ends_with("de"))
            && ["dig", "dug", "tig", "tug"].iter().any(|m| t.contains(m)))
        || [
            "diktan", "duktan", "tiktan", "tuktan", "dikten", "dukten", "tikten", "tukten",
        ]
        .iter()
        .any(|e| t.ends_with(e))
}

/// Reads the story in a description: things to take and places to reach, and what happens when
/// one is taken or reached ("anahtarı bulunca kapı açılsın, kapıya varınca kazanayım"). The words
/// it uses are marked used.
fn story(w: &[Word], used: &mut [bool]) -> (Vec<Told>, Vec<ToldRule>) {
    let mut things: Vec<Told> = Vec::new();
    let mut rules: Vec<ToldRule> = Vec::new();
    let add = |things: &mut Vec<Told>, name: &str, zone: bool| {
        if !things.iter().any(|t| t.name == name) {
            things.push(Told {
                name: name.to_string(),
                zone,
                metres: 0.0,
                hidden: false,
            });
        }
    };
    let parts = w.last().map_or(0, |l| l.part + 1);
    // The rule the last part began, so "ve zombiler kovalasın" adds to it.
    let mut last: Option<usize> = None;
    for part in 0..parts {
        let idx: Vec<usize> = (0..w.len()).filter(|&i| w[i].part == part).collect();
        let named: Vec<(usize, &str, bool)> = idx
            .iter()
            .filter_map(|&i| thing_of(&w[i]).map(|(n, z)| (i, n, z)))
            .collect();
        for &(i, n, z) in &named {
            used[i] = true;
            add(&mut things, n, z);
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
        let when = idx
            .iter()
            .copied()
            .find(|&i| is_when(&w[i]) || eq(&w[i], &["sonra", "zaman"]));
        let mut rule = None;
        if let Some(k) = when {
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
        } else if !named.is_empty() || idx.iter().any(|&i| is_effect(&w[i])) {
            rule = last;
        }
        let Some(r) = rule else {
            continue;
        };
        last = Some(r);
        // What happens: everything after the "when" in this part (all of it in a part that adds
        // to the last rule).
        let from = when.map_or(0, |k| k + 1);
        let cond = rules[r].when.split_once(' ').map(|c| c.1.to_string());
        let mut then: Vec<String> = Vec::new();
        let rest: Vec<usize> = idx.iter().copied().filter(|&i| i >= from).collect();
        let shows = rest
            .iter()
            .any(|&i| is(&w[i], &["aç", "görün", "göster", "belir", "ortaya"]));
        if shows {
            for &(i, n, _) in &named {
                if i >= from && Some(n.to_string()) != cond {
                    then.push(format!("göster {n}"));
                    if let Some(t) = things.iter_mut().find(|t| t.name == n) {
                        t.hidden = true;
                    }
                }
            }
        }
        let life = rest
            .iter()
            .any(|&i| eq(&w[i], &["can", "canım", "canı", "hak"]));
        for &i in &rest {
            let x = &w[i];
            let did = if is(x, &["aç", "görün", "göster", "belir", "ortaya"]) {
                shows
            } else if is(x, &["kazan", "bitir"]) && !life {
                then.push("kazan".into());
                true
            } else if is(x, &["kaybet", "öl"]) {
                then.push("kaybet".into());
                true
            } else if is(
                x,
                &[
                    "kovala", "peşim", "peşine", "saldır", "zombi", "polis", "düşman", "canavar",
                ],
            ) {
                if !then.iter().any(|t| t.starts_with("kovalayan")) {
                    then.push("kovalayan +8".into());
                }
                true
            } else if eq(x, &["can", "canım", "canı", "hak"]) {
                then.push("can +1".into());
                true
            } else if is(x, &["kazan"]) && life {
                true
            } else if is(x, &["süre", "zaman"]) {
                then.push("süre +30".into());
                true
            } else {
                false
            };
            if did {
                used[i] = true;
            }
        }
        rules[r].then.extend(then);
    }
    rules.retain(|r| !r.then.is_empty());
    // Not said how it is won: reaching the last place told, or else taking everything.
    if !things.is_empty() && !rules.iter().any(|r| r.then.iter().any(|t| t == "kazan")) {
        let zone = things.iter().rev().find(|t| t.zone).map(|t| t.name.clone());
        let item = things.iter().find(|t| !t.zone).map(|t| t.name.clone());
        match (item, zone) {
            // A thing and a place, nothing else said: the thing opens the place.
            (Some(i), Some(z)) if rules.is_empty() => {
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
        t.metres = if t.zone {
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
            "aç", "görün", "göster", "kazan", "kaybet", "kovala", "peşim", "saldır",
        ],
    )
}

/// A word with its first letter in capitals.
fn title(s: &str) -> String {
    let mut c = s.chars();
    match c.next() {
        Some(f) => f.to_uppercase().collect::<String>() + c.as_str(),
        None => String::new(),
    }
}

/// Understands a description of a game.
pub fn describe(text: &str) -> Plan {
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
    p.chaser_look = w.iter().find_map(|x| {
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
        ]
        .iter()
        .find(|(stem, _)| x.text.starts_with(&fold(stem)))
        .map(|(_, look)| *look)
    });
    let (things, rules) = story(&w, &mut used);
    let ruled = !things.is_empty();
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
        if is(word, &["tepe", "yokuş", "malatya", "yamaç"]) || eq(word, &["dağ", "dağda", "dağlık"])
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
                "zombi", "canavar", "düşman", "polis", "hayalet", "yaratık", "asker", "haydut",
                "katil", "kovala",
            ],
        ) {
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
        // Cars.
        else if is(word, &["araba", "araç", "otomobil", "taşıt"]) {
            p.cars = if not {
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
            p.cars = p.cars.max(12);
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
            if !not && !goal_off {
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
            } else if is(word, &["insan", "adam"]) {
                Some("insan")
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
        } else if is(word, &["köpek", "köpe", "kedi", "hayvan", "kuçu", "pisi"]) {
            // Animals walking about: dogs, or cats if cats are said.
            if is(word, &["kedi", "pisi"]) {
                p.animal = "kedi";
            } else if is(word, &["köpek", "köpe", "kuçu"]) {
                p.animal = "köpek";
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
    // A story: its own rules are the game (gems told too are still to take).
    if ruled && !player_off {
        let g = p.goal.get_or_insert(new_goal(0));
        if !gems_said {
            g.collect = 0;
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

/// A rule's "when" in plain Turkish.
fn told_when(w: &str) -> String {
    match w.split_once(' ') {
        Some(("aldı", n)) => format!("{n} alınınca"),
        Some(("ulaştı", n)) => format!("{n} yerine varınca"),
        _ if w == "hepsi" => "hepsi alınınca".into(),
        _ => w.into(),
    }
}

/// What a rule does, in plain Turkish.
fn told_do(d: &str) -> String {
    match d.split_once(' ') {
        Some(("göster", n)) => format!("{n} ortaya çıkar"),
        Some(("kovalayan", n)) => format!("{} robot kovalamaya başlar", n.trim_start_matches('+')),
        Some(("can", _)) => "bir can kazanırsın".into(),
        Some(("süre", n)) => format!("{} saniye eklenir", n.trim_start_matches('+')),
        Some(("söyle", t)) => format!("ekranda: “{t}”"),
        _ if d == "kazan" => "kazanırsın".into(),
        _ if d == "kaybet" => "kaybedersin".into(),
        _ => d.into(),
    }
}

impl Plan {
    /// What was understood, line by line, in plain Turkish.
    pub fn summary(&self) -> Vec<String> {
        let mut out = vec![self.base.told().to_string()];
        let sky = match (self.night, self.weather) {
            (false, None) => "Gündüz, hava açık".to_string(),
            (true, None) => "Gece, sokak lambaları yanık".to_string(),
            (n, Some((kind, a))) => format!(
                "{}, {} {}",
                if n { "Gece" } else { "Gündüz" },
                if a < 0.5 {
                    "hafif"
                } else if a > 0.9 {
                    "yoğun"
                } else {
                    "orta"
                },
                if kind == "rain" { "yağmur" } else { "kar" }
            ),
        };
        out.push(sky);
        out.push(format!("{} robot sokaklarda yürüyor", self.walkers));
        if self.chasers > 0 && self.player {
            out.push(format!(
                "{} tanesi{} yakına gelince seni kovalıyor (koşarak kaçabilirsin)",
                self.chasers,
                match self.chaser_look {
                    Some("zombi") => " (kolları önde, yeşil tenli zombiler)",
                    Some("polis") => " (şapkalı, rozetli polisler)",
                    Some("asker") => " (miğferli, çantalı askerler)",
                    Some("hayalet") => " (beyaz çarşaflı hayaletler)",
                    Some("haydut") => " (yüzü bandanalı haydutlar)",
                    _ => "",
                }
            ));
        }
        if let Some(who) = self.play_as.filter(|_| self.player) {
            let icon = match who {
                "tavşan" => "🐇",
                "köpek" => "🐕",
                _ => "🐈",
            };
            out.push(format!(
                "{icon} {} olarak oynuyorsun: zıplar, tekme atar, selam verir",
                title(who)
            ));
        }
        if self.heli && self.player {
            out.push(
                "Yakında bir helikopter var: yanına gidip E ile (ya da 🚁 Bin) binip uçabilirsin"
                    .to_string(),
            );
        }
        if self.animals > 0 {
            out.push(format!(
                "{} {} insanların arasında dolaşıyor",
                self.animals,
                if self.animal == "kedi" {
                    "kedi"
                } else {
                    "köpek"
                }
            ));
        }
        out.push(if self.cars > 0 && self.player {
            format!(
                "{} araba yollarda; birine yaklaşıp E ile (ya da 🚗 Bin) binip sürebilirsin",
                self.cars
            )
        } else if self.cars > 0 {
            format!("{} araba yollarda", self.cars)
        } else {
            "Araba yok".to_string()
        });
        if self.player {
            out.push("Sen bir karakteri oynuyorsun".to_string());
        } else {
            out.push("Sen izliyorsun (oynanan karakter yok)".to_string());
        }
        // The story: its things and rules, in plain Turkish.
        for t in &self.things {
            out.push(format!(
                "{}: {} ({} m ötede){}",
                if t.zone { "Yer" } else { "Eşya" },
                t.name,
                t.metres as u32,
                if t.hidden { ", başta gizli" } else { "" }
            ));
        }
        for r in &self.rules {
            out.push(format!(
                "Kural: {} → {}",
                told_when(&r.when),
                r.then
                    .iter()
                    .map(|d| told_do(d))
                    .collect::<Vec<_>>()
                    .join(", ")
            ));
        }
        if let Some(g) = self.goal {
            let ruled = !self.rules.is_empty();
            let hold = g.collect == 0 && !g.reach && !ruled;
            let mut s = if ruled && g.collect == 0 {
                "Görev: kuralların dediği".to_string()
            } else if g.ordered {
                format!(
                    "Görev: {} kontrol noktasından sırayla geç (en iyi süren saklanır)",
                    g.collect
                )
            } else if g.reach {
                "Görev: uzaktaki hedefe ulaş (ok yolu gösterir)".to_string()
            } else if hold {
                "Görev: dayan".to_string()
            } else {
                format!("Görev: {} taş topla", g.collect)
            };
            if let Some(t) = g.seconds {
                let (m, sec) = ((t / 60.0) as u32, (t % 60.0) as u32);
                let how = if hold { " boyunca" } else { "de" };
                s += &match (m, sec) {
                    (0, s2) => format!(", {s2} saniye{how}"),
                    (m, 0) => format!(", {m} dakika{}", if hold { " boyunca" } else { "da" }),
                    (m, s2) => format!(", {m} dakika {s2} saniye{how}"),
                };
            }
            if let Some(l) = g.lives {
                s += &format!(", {l} can (robotlara değersen can gider)");
            }
            out.push(s);
        }
        out
    }

    /// A short name for the game.
    pub fn name(&self) -> String {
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
            (Some(g), _) if g.ordered => "yarış",
            (Some(g), _) if g.reach => "kaçış",
            (Some(g), _) if g.collect == 0 && !self.rules.is_empty() => "macera",
            (Some(g), _) if g.collect == 0 => "hayatta kal",
            (Some(_), _) => "taş avı",
            (None, Base::Tepe) => "tepe",
            (None, Base::Harabe) => "harabe",
            (None, Base::Mahalle) => "mahalle",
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
        let mut s = format!(
            "{{\"name\":\"{}\",\"walkers\":{},\"chasers\":{},\"cars\":{},\"night\":{}",
            self.name(),
            self.walkers,
            self.chasers,
            self.cars,
            self.night
        );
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
        // The story, as the players' rules read it (things placed on the map when it opens).
        if !self.rules.is_empty() {
            let mut text = String::new();
            for t in &self.things {
                text += &format!(
                    "thing {} {} @{} {}\\n",
                    t.name,
                    if t.zone { "zone" } else { "item" },
                    t.metres,
                    if t.hidden { "hidden" } else { "shown" }
                );
            }
            for r in &self.rules {
                text += &format!("rule {} => {}\\n", r.when, r.then.join("; "));
            }
            s += &format!(",\"script\":\"{text}\"");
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
            s.iter()
                .any(|l| l
                    == "Görev: 12 taş topla, 3 dakikada, 3 can (robotlara değersen can gider)")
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
                |l| l == "Görev: dayan, 2 dakika boyunca, 3 can (robotlara değersen can gider)"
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
            &"Kural: anahtar alınınca → kapı ortaya çıkar, 8 robot kovalamaya başlar".into()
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
}

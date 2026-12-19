//! A character told in words ("kırmızı şapkalı dev bir şövalye", "mavi gömlekli, sakallı,
//! şişman bir adam", "altın taçlı minik bir kedi"), made into a new kımıltı model: one of the
//! game's own characters to start from, made bigger or smaller, wider or thinner, in other
//! colours, with things added (a hat, a crown, a cape, a sword, wings...). The motion is the one
//! the starting character has, so it walks, runs and does its actions like it.
//!
//! The words are read by [`Look::read`]; [`Look::words`] gives them back in a form it reads again
//! (what goes into a recipe's `[player] look`), and [`Look::kimilti`] writes the model.

use crate::describe::fold;

/// A colour, 0 to 1.
pub type Colour = [f32; 3];

/// A part of a person that can be coloured.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Part {
    /// The shirt: body and upper arms.
    Shirt,
    /// The trousers: thighs.
    Trousers,
    /// The shoes: shins.
    Shoes,
    /// The skin: head and forearms.
    Skin,
}

/// A thing added to a character.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Extra {
    Hat,
    Crown,
    Helmet,
    Hair,
    Beard,
    Glasses,
    Mask,
    Horns,
    Cape,
    Wings,
    Backpack,
    Sword,
    Shield,
    Gun,
}

/// A character as told.
#[derive(Clone, Debug, PartialEq)]
pub struct Look {
    /// The character it starts from (a file of `games/karakterler` or `games/bodies`, by its
    /// Turkish name; "insan" for the game's own hero).
    pub base: &'static str,
    /// How tall, 1 as it is.
    pub size: f32,
    /// How wide, 1 as it is.
    pub wide: f32,
    /// One colour for all of it (what its body is in, and everything else in that colour).
    pub main: Option<Colour>,
    pub parts: Vec<(Part, Colour)>,
    pub extras: Vec<(Extra, Option<Colour>)>,
}

/// The characters there are to start from: name as told (folded stems), name, and the model.
const BASES: [(&[&str], &str, &str); 20] = [
    (
        &[
            "insan", "adam", "kadin", "kiz", "cocuk", "kahraman", "erkek",
        ],
        "insan",
        include_str!("../../../games/kahraman/kahraman.kimilti"),
    ),
    (
        &["sovalye"],
        "şövalye",
        include_str!("../../../games/karakterler/sovalye.kimilti"),
    ),
    (
        &["korsan"],
        "korsan",
        include_str!("../../../games/karakterler/korsan.kimilti"),
    ),
    (
        &["ninja"],
        "ninja",
        include_str!("../../../games/karakterler/ninja.kimilti"),
    ),
    (
        &["iskelet"],
        "iskelet",
        include_str!("../../../games/karakterler/iskelet.kimilti"),
    ),
    (
        &["kedi", "pisi"],
        "kedi",
        include_str!("../../../games/karakterler/kedi.kimilti"),
    ),
    (
        &["kopek", "kuc"],
        "köpek",
        include_str!("../../../games/karakterler/kopek.kimilti"),
    ),
    (
        &["tavsan"],
        "tavşan",
        include_str!("../../../games/karakterler/tavsan.kimilti"),
    ),
    (
        &["kurt"],
        "kurt",
        include_str!("../../../games/karakterler/kurt.kimilti"),
    ),
    (
        &["at", "ati", "atim"],
        "at",
        include_str!("../../../games/karakterler/at.kimilti"),
    ),
    (
        &["buyucu"],
        "büyücü",
        include_str!("../../../games/bodies/buyucu.kimilti"),
    ),
    (
        &["polis"],
        "polis",
        include_str!("../../../games/bodies/polis.kimilti"),
    ),
    (
        &["asker"],
        "asker",
        include_str!("../../../games/bodies/asker.kimilti"),
    ),
    (
        &["zombi"],
        "zombi",
        include_str!("../../../games/bodies/zombi.kimilti"),
    ),
    (
        &["hayalet"],
        "hayalet",
        include_str!("../../../games/bodies/hayalet.kimilti"),
    ),
    (
        &["haydut", "eskiya"],
        "haydut",
        include_str!("../../../games/bodies/haydut.kimilti"),
    ),
    (
        &["doktor"],
        "doktor",
        include_str!("../../../games/bodies/doktor.kimilti"),
    ),
    (
        &["koylu", "ciftci"],
        "köylü",
        include_str!("../../../games/bodies/koylu.kimilti"),
    ),
    (
        &["satici"],
        "satıcı",
        include_str!("../../../games/bodies/satici.kimilti"),
    ),
    (
        &["yasli", "dede", "nine"],
        "yaşlı",
        include_str!("../../../games/bodies/yasli.kimilti"),
    ),
];

/// Colours by name (folded).
const COLOURS: [(&str, &str, Colour); 19] = [
    ("kirmizi", "kırmızı", [0.8, 0.1, 0.08]),
    ("mavi", "mavi", [0.12, 0.35, 0.85]),
    ("lacivert", "lacivert", [0.08, 0.12, 0.38]),
    ("yesil", "yeşil", [0.15, 0.6, 0.2]),
    ("sari", "sarı", [0.95, 0.8, 0.15]),
    ("turuncu", "turuncu", [0.95, 0.5, 0.1]),
    ("mor", "mor", [0.5, 0.2, 0.65]),
    ("pembe", "pembe", [0.95, 0.5, 0.7]),
    ("siyah", "siyah", [0.07, 0.07, 0.08]),
    ("kara", "kara", [0.07, 0.07, 0.08]),
    ("beyaz", "beyaz", [0.92, 0.92, 0.9]),
    ("ak", "ak", [0.92, 0.92, 0.9]),
    ("gri", "gri", [0.5, 0.5, 0.52]),
    ("kahverengi", "kahverengi", [0.45, 0.28, 0.14]),
    ("kahve", "kahverengi", [0.45, 0.28, 0.14]),
    ("altin", "altın", [0.95, 0.75, 0.2]),
    ("gumus", "gümüş", [0.78, 0.8, 0.84]),
    ("bordo", "bordo", [0.45, 0.05, 0.1]),
    ("turkuaz", "turkuaz", [0.1, 0.75, 0.75]),
];

/// Things added, by name (folded stems; read with "-lı" after them: "şapkalı").
const EXTRAS: [(&[&str], &str, Extra); 14] = [
    (&["sapka", "bere"], "şapka", Extra::Hat),
    (&["tac"], "taç", Extra::Crown),
    (&["migfer", "kask", "zirh"], "miğfer", Extra::Helmet),
    (&["sac"], "saç", Extra::Hair),
    (&["sakal", "biyik"], "sakal", Extra::Beard),
    (&["gozluk"], "gözlük", Extra::Glasses),
    (&["maske"], "maske", Extra::Mask),
    (&["boynuz"], "boynuz", Extra::Horns),
    (&["pelerin"], "pelerin", Extra::Cape),
    (&["kanat"], "kanat", Extra::Wings),
    (&["canta"], "çanta", Extra::Backpack),
    (&["kilic"], "kılıç", Extra::Sword),
    (&["kalkan"], "kalkan", Extra::Shield),
    (&["tabanca", "silah"], "tabanca", Extra::Gun),
];

/// Parts coloured, by name (folded stems, with "-lı": "mavi gömlekli").
const PARTS: [(&[&str], &str, Part); 4] = [
    (
        &["gomlek", "ceket", "tisort", "kazak", "elbise"],
        "gömlek",
        Part::Shirt,
    ),
    (&["pantolon", "etek", "sort"], "pantolon", Part::Trousers),
    (&["ayakkabi", "bot", "cizme"], "ayakkabı", Part::Shoes),
    (&["ten", "deri", "yuz"], "ten", Part::Skin),
];

/// Sizes, then widths, by name (folded).
const SIZES: [(&str, &str, f32); 10] = [
    ("devasa", "devasa", 2.0),
    ("dev", "dev", 1.6),
    ("buyuk", "büyük", 1.25),
    ("iri", "iri", 1.25),
    ("uzun", "uzun", 1.2),
    ("kucuk", "küçük", 0.8),
    ("kisa", "kısa", 0.8),
    ("ufak", "ufak", 0.65),
    ("minik", "minik", 0.6),
    ("cuce", "cüce", 0.6),
];
const WIDTHS: [(&str, &str, f32); 6] = [
    ("sisman", "şişman", 1.35),
    ("tombul", "tombul", 1.3),
    ("kalin", "kalın", 1.2),
    ("zayif", "zayıf", 0.8),
    ("ince", "ince", 0.85),
    ("siska", "sıska", 0.75),
];

/// Words that may stand among a character's ("bir dev ve kırmızı şövalye").
const GLUE: [&str; 3] = ["bir", "ve", "ile"];

/// "-lı", "-li", "-lu", "-lü" after a stem, folded: whether `word` is `stem` with it.
fn with(word: &str, stem: &str) -> bool {
    let stem = fold(stem);
    // Folding makes "ll" one "l": "sakallı" reads "sakali".
    let ends_l = stem.ends_with('l');
    word.strip_prefix(stem.as_str()).is_some_and(|rest| {
        ["li", "lu", "lar", "ler"].contains(&rest) || (ends_l && ["i", "u"].contains(&rest))
    })
}

/// Whether a folded word is a colour, and which.
fn colour(word: &str) -> Option<Colour> {
    COLOURS
        .iter()
        .find(|(n, _, _)| {
            let n = fold(n);
            word == n || word == format!("{n}renkli") || word == format!("{n}li")
        })
        .map(|c| c.2)
}

/// Which character a folded word names.
fn base(word: &str) -> Option<&'static str> {
    BASES
        .iter()
        .find(|(stems, _, _)| {
            stems.iter().any(|s| {
                let s = fold(s);
                word == s
                    || (s.len() > 3 && word.starts_with(&s))
                    || [
                        "i", "u", "yi", "yu", "im", "um", "in", "un", "a", "e", "ya", "ye",
                        "olarak",
                    ]
                    .iter()
                    .any(|e| word == format!("{s}{e}"))
            })
        })
        .map(|b| b.1)
}

/// The character a folded word names, if any ("şövalye", "kediyi").
pub fn kind(word: &str) -> Option<&'static str> {
    base(word)
}

/// What a folded word says about a character, if anything.
#[derive(Clone, Copy, Debug, PartialEq)]
enum Said {
    Colour(Colour),
    Size(f32),
    Wide(f32),
    Extra(Extra),
    Part(Part),
    Base(&'static str),
    Glue,
}

fn said(word: &str) -> Option<Said> {
    if let Some(c) = colour(word) {
        return Some(Said::Colour(c));
    }
    if let Some(s) = SIZES.iter().find(|s| word == fold(s.0)) {
        return Some(Said::Size(s.2));
    }
    if let Some(s) = WIDTHS.iter().find(|s| word == fold(s.0)) {
        return Some(Said::Wide(s.2));
    }
    if let Some(e) = EXTRAS
        .iter()
        .find(|(stems, _, _)| stems.iter().any(|s| with(word, s)))
    {
        return Some(Said::Extra(e.2));
    }
    if let Some(p) = PARTS
        .iter()
        .find(|(stems, _, _)| stems.iter().any(|s| with(word, s)))
    {
        return Some(Said::Part(p.2));
    }
    if let Some(b) = base(word) {
        return Some(Said::Base(b));
    }
    GLUE.contains(&word).then_some(Said::Glue)
}

impl Look {
    /// Reads a character from words (each already folded, see `describe::fold`). Gives `None`
    /// when they say nothing that changes one (a plain "şövalye" is the game's own knight).
    /// A colour colours what follows it: a thing ("kırmızı şapkalı"), a part ("mavi
    /// gömlekli"), or else all of it ("kırmızı şövalye").
    pub fn read(words: &[&str]) -> Option<Look> {
        let mut l = Look {
            base: "insan",
            size: 1.0,
            wide: 1.0,
            main: None,
            parts: Vec::new(),
            extras: Vec::new(),
        };
        let mut told = false;
        let mut pending: Option<Colour> = None;
        for w in words {
            match said(w) {
                Some(Said::Colour(c)) => {
                    if let Some(p) = pending.replace(c) {
                        l.main = Some(p);
                    }
                    told = true;
                }
                Some(Said::Size(s)) => {
                    l.size = s;
                    told = true;
                }
                Some(Said::Wide(s)) => {
                    l.wide = s;
                    told = true;
                }
                Some(Said::Extra(e)) => {
                    if !l.extras.iter().any(|x| x.0 == e) {
                        l.extras.push((e, pending.take()));
                    }
                    told = true;
                }
                Some(Said::Part(p)) => {
                    if let Some(c) = pending.take() {
                        l.parts.retain(|x| x.0 != p);
                        l.parts.push((p, c));
                        told = true;
                    }
                }
                Some(Said::Base(b)) => {
                    l.base = b;
                    if let Some(c) = pending.take() {
                        l.main = Some(c);
                    }
                }
                Some(Said::Glue) | None => {}
            }
        }
        if let Some(c) = pending {
            l.main = Some(c);
        }
        told.then_some(l)
    }

    /// Reads a character from text ("kırmızı şapkalı dev şövalye").
    pub fn from_text(text: &str) -> Option<Look> {
        let words: Vec<String> = text
            .split(|c: char| !c.is_alphanumeric() && c != '\'' && c != '’')
            .filter(|w| !w.is_empty())
            .map(|w| fold(w.split(['\'', '’']).next().unwrap_or(w)))
            .collect();
        Look::read(&words.iter().map(String::as_str).collect::<Vec<_>>())
    }

    /// Whether a folded word is one a character can be told with (so `describe` takes it).
    pub fn is_word(word: &str) -> bool {
        said(word).is_some()
    }

    /// The character in words that [`Look::from_text`] reads back, in Turkish.
    pub fn words(&self) -> String {
        let name = |c: Colour| {
            COLOURS
                .iter()
                .find(|x| x.2 == c)
                .map_or("gri", |x| x.1)
                .to_string()
        };
        let mut out: Vec<String> = Vec::new();
        if let Some(s) = SIZES.iter().find(|s| s.2 == self.size) {
            out.push(s.1.into());
        }
        if let Some(s) = WIDTHS.iter().find(|s| s.2 == self.wide) {
            out.push(s.1.into());
        }
        for (p, c) in &self.parts {
            let stem = PARTS.iter().find(|x| x.2 == *p).map_or("", |x| x.1);
            out.push(format!("{} {}{}", name(*c), stem, suffix(stem)));
        }
        for (e, c) in &self.extras {
            let stem = EXTRAS.iter().find(|x| x.2 == *e).map_or("", |x| x.1);
            let w = format!("{stem}{}", suffix(stem));
            out.push(match c {
                Some(c) => format!("{} {w}", name(*c)),
                None => w,
            });
        }
        if let Some(c) = self.main {
            out.push(name(c));
        }
        out.push(self.base.to_string());
        out.join(" ")
    }

    /// The kımıltı model: the starting character's, changed as told.
    pub fn kimilti(&self) -> String {
        let source = BASES
            .iter()
            .find(|b| b.1 == self.base)
            .map_or(BASES[0].2, |b| b.2);
        let (model, own) = source.split_once("--- hareket ---").unwrap_or((source, ""));
        // A crowd's body walks a path, with no clips to play as: it gets the hero's clips, and
        // keeps its own ties (its hat on its head...).
        let motion = if own.contains("figür ") {
            own.to_string()
        } else {
            let hero = BASES[0].2.split_once("--- hareket ---").map_or("", |m| m.1);
            let mut out = String::new();
            for l in hero.lines() {
                if l.trim_start().starts_with("bağla ") {
                    continue;
                }
                out += l;
                out.push('\n');
                if l.trim_start().starts_with("figür ") {
                    for t in own
                        .lines()
                        .map(str::trim)
                        .filter(|t| t.starts_with("bağla ") && !t.starts_with("bağla kafa "))
                    {
                        out += t;
                        out.push('\n');
                    }
                }
            }
            out
        };
        let mut lines: Vec<String> = model.lines().map(str::to_string).collect();
        // Colours: all of it, then parts.
        if let Some(c) = self.main
            && let Some(old) = lines
                .iter()
                .find(|l| l.starts_with("govde "))
                .and_then(|l| colour_of(l))
        {
            for l in &mut lines {
                if colour_of(l) == Some(old.clone()) {
                    *l = l.replace(&old, &tuple(c));
                }
            }
        }
        let human = lines.iter().any(|l| l.starts_with("sag_on_kol "));
        for (p, c) in &self.parts {
            let names: &[&str] = match p {
                Part::Shirt => &["govde", "sol_kol", "sag_kol"],
                Part::Trousers => &["sol_uyluk", "sag_uyluk"],
                Part::Shoes => &["sol_baldir", "sag_baldir"],
                Part::Skin if human => &["kafa", "sol_on_kol", "sag_on_kol"],
                Part::Skin => &[],
            };
            for l in &mut lines {
                if names.iter().any(|n| l.starts_with(&format!("{n} ")))
                    && let Some(old) = colour_of(l)
                {
                    *l = l.replace(&old, &tuple(*c));
                }
            }
        }
        // Things added, placed by the head, the body and the forearms as they are.
        let head = place(&lines, "kafa");
        let body = place(&lines, "govde");
        let right = place(&lines, "sag_on_kol");
        let left = place(&lines, "sol_on_kol");
        let mut ties: Vec<String> = Vec::new();
        for (k, (e, c)) in self.extras.iter().enumerate() {
            for (j, (to, shape, at, default)) in
                extra(*e, head, body, right, left).into_iter().enumerate()
            {
                let name = format!("ek{k}_{j}");
                let c = c.unwrap_or(default);
                lines.push(format!(
                    "{name} = {shape} | mat(\"{name}\", color={}) | move({:.3}, {:.3}, {:.3})",
                    tuple(c),
                    at[0],
                    at[1],
                    at[2]
                ));
                ties.push(format!("bağla {name} -> {to}"));
            }
        }
        // Size: every part scaled, and moved out as far as it is scaled.
        if self.size != 1.0 || self.wide != 1.0 {
            let (s, w) = (self.size, self.wide);
            for l in &mut lines {
                if let Some(i) = l.rfind("| move(")
                    && let Some(at) = numbers(&l[i + 7..])
                    && at.len() == 3
                {
                    *l = format!(
                        "{}| scale({:.3}, {:.3}, {:.3}) | move({:.3}, {:.3}, {:.3})",
                        &l[..i],
                        s * w,
                        s * w,
                        s,
                        at[0] * s * w,
                        at[1] * s * w,
                        at[2] * s
                    );
                }
            }
        }
        let mut out = format!("# {} (kımıltı, yazılan tariften)\n", self.words());
        for l in lines.iter().filter(|l| !l.starts_with('#')) {
            out += l;
            out.push('\n');
        }
        out += "\n--- hareket ---";
        // The ties go after the figure's line.
        let mut placed = false;
        for l in motion.lines() {
            out.push('\n');
            out += l;
            if !placed && l.trim_start().starts_with("figür ") {
                for t in &ties {
                    out.push('\n');
                    out += t;
                }
                placed = true;
            }
        }
        out.push('\n');
        out
    }

    /// What the character is, in a line, in Turkish.
    pub fn summary(&self) -> String {
        format!("Karakter: {} (kımıltı ile yeni yapılır)", self.words())
    }
}

/// A word's "-lı" ending by its last vowel.
fn suffix(stem: &str) -> &'static str {
    match stem.chars().rev().find(|c| "aeıioöuü".contains(*c)) {
        Some('a' | 'ı') => "lı",
        Some('e' | 'i') => "li",
        Some('o' | 'u') => "lu",
        _ => "lü",
    }
}

/// A colour as the model writes it.
fn tuple(c: Colour) -> String {
    format!("({:.2}, {:.2}, {:.2})", c[0], c[1], c[2])
}

/// The colour a model line gives, as written ("(0.62, 0.64, 0.68)").
fn colour_of(line: &str) -> Option<String> {
    let i = line.find("color=(")? + 6;
    let j = line[i..].find(')')? + i + 1;
    Some(line[i..j].to_string())
}

/// The numbers in "a, b, c)".
fn numbers(s: &str) -> Option<Vec<f32>> {
    let end = s.find(')')?;
    s[..end].split(',').map(|v| v.trim().parse().ok()).collect()
}

/// Where a part is: its middle and its half size (as its first shape says: a box or a sphere).
type Place = Option<([f32; 3], [f32; 3])>;

fn place(lines: &[String], name: &str) -> Place {
    let l = lines.iter().find(|l| l.starts_with(&format!("{name} ")))?;
    let at = numbers(&l[l.rfind("move(")? + 5..])?;
    let half = if let Some(i) = l.find("box(") {
        let d = numbers(&l[i + 4..])?;
        [d[0] / 2.0, d[1] / 2.0, d[2] / 2.0]
    } else if let Some(i) = l.find("sphere(") {
        let r = numbers(&l[i + 7..])?[0];
        [r, r, r]
    } else {
        [0.15, 0.15, 0.15]
    };
    Some(([at[0], at[1], at[2]], half))
}

/// The shapes of a thing added: what each is tied to, its shape, where, and its colour unless
/// told.
fn extra(
    e: Extra,
    head: Place,
    body: Place,
    right: Place,
    left: Place,
) -> Vec<(&'static str, String, [f32; 3], Colour)> {
    let bx = |x: f32, y: f32, z: f32| format!("box({x:.3}, {y:.3}, {z:.3})");
    let add = |c: [f32; 3], d: [f32; 3]| [c[0] + d[0], c[1] + d[1], c[2] + d[2]];
    let (Some((hc, h)), Some((bc, b))) = (head, body) else {
        return Vec::new();
    };
    let brown = [0.3, 0.2, 0.12];
    match e {
        Extra::Hat => vec![
            (
                "kafa",
                bx(2.0 * h[0] + 0.16, 2.0 * h[1] + 0.16, 0.03),
                add(hc, [0.0, 0.0, h[2] + 0.015]),
                [0.18, 0.12, 0.08],
            ),
            (
                "kafa",
                bx(1.8 * h[0], 1.8 * h[1], 0.2),
                add(hc, [0.0, 0.0, h[2] + 0.12]),
                [0.18, 0.12, 0.08],
            ),
        ],
        Extra::Crown => vec![
            (
                "kafa",
                bx(1.9 * h[0], 1.9 * h[1], 0.09),
                add(hc, [0.0, 0.0, h[2] + 0.05]),
                [0.95, 0.75, 0.2],
            ),
            (
                "kafa",
                bx(0.05, 0.05, 0.08),
                add(hc, [0.0, 0.6 * h[1], h[2] + 0.13]),
                [0.95, 0.75, 0.2],
            ),
            (
                "kafa",
                bx(0.05, 0.05, 0.08),
                add(hc, [0.0, -0.6 * h[1], h[2] + 0.13]),
                [0.95, 0.75, 0.2],
            ),
        ],
        Extra::Helmet => vec![(
            "kafa",
            bx(2.0 * h[0] + 0.06, 2.0 * h[1] + 0.06, 1.5 * h[2]),
            add(hc, [0.0, 0.0, 0.3 * h[2]]),
            [0.6, 0.62, 0.66],
        )],
        Extra::Hair => vec![(
            "kafa",
            bx(2.0 * h[0] + 0.04, 2.0 * h[1] + 0.04, 0.75 * h[2]),
            add(hc, [-0.03, 0.0, 0.7 * h[2]]),
            brown,
        )],
        Extra::Beard => vec![(
            "kafa",
            bx(0.08, 1.6 * h[1], 0.9 * h[2]),
            add(hc, [0.9 * h[0], 0.0, -0.6 * h[2]]),
            brown,
        )],
        Extra::Glasses => vec![(
            "kafa",
            bx(0.03, 1.8 * h[1], 0.05),
            add(hc, [h[0] + 0.01, 0.0, 0.15 * h[2]]),
            [0.05, 0.05, 0.06],
        )],
        Extra::Mask => vec![(
            "kafa",
            bx(0.03, 1.9 * h[1], h[2]),
            add(hc, [h[0] + 0.01, 0.0, -0.4 * h[2]]),
            [0.05, 0.05, 0.06],
        )],
        Extra::Horns => [1.0, -1.0]
            .iter()
            .map(|s| {
                (
                    "kafa",
                    bx(0.05, 0.05, 0.18),
                    add(hc, [0.0, s * 0.6 * h[1], h[2] + 0.08]),
                    [0.9, 0.85, 0.75],
                )
            })
            .collect(),
        Extra::Cape => vec![(
            "govde",
            bx(0.04, 1.9 * b[1], 2.7 * b[2]),
            add(bc, [-b[0] - 0.03, 0.0, -0.25 * b[2]]),
            [0.6, 0.06, 0.06],
        )],
        Extra::Wings => [1.0, -1.0]
            .iter()
            .map(|s| {
                (
                    "govde",
                    bx(0.04, 0.55, 0.7),
                    add(bc, [-b[0] - 0.05, s * (b[1] + 0.25), 0.3 * b[2]]),
                    [0.92, 0.92, 0.9],
                )
            })
            .collect(),
        Extra::Backpack => vec![(
            "govde",
            bx(0.16, 1.4 * b[1], 1.2 * b[2]),
            add(bc, [-b[0] - 0.08, 0.0, 0.1 * b[2]]),
            [0.45, 0.28, 0.14],
        )],
        Extra::Sword => right
            .map(|(c, _)| {
                vec![(
                    "sag_on_kol",
                    bx(0.8, 0.03, 0.07),
                    add(c, [0.45, 0.0, -0.12]),
                    [0.85, 0.87, 0.9],
                )]
            })
            .unwrap_or_default(),
        Extra::Shield => left
            .map(|(c, _)| {
                vec![(
                    "sol_on_kol",
                    bx(0.05, 0.36, 0.46),
                    add(c, [0.1, 0.09, -0.04]),
                    [0.6, 0.06, 0.06],
                )]
            })
            .unwrap_or_default(),
        Extra::Gun => left
            .map(|(c, _)| {
                vec![(
                    "sol_on_kol",
                    bx(0.06, 0.05, 0.26),
                    add(c, [0.0, 0.0, -0.28]),
                    [0.12, 0.12, 0.14],
                )]
            })
            .unwrap_or_default(),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_character_is_read_from_words_and_back() {
        let l = Look::from_text("kırmızı şapkalı dev bir şövalye").unwrap();
        assert_eq!(l.base, "şövalye");
        assert_eq!(l.size, 1.6);
        assert_eq!(l.extras, vec![(Extra::Hat, Some([0.8, 0.1, 0.08]))]);
        assert_eq!(l.main, None, "the red is the hat's");
        let l = Look::from_text("mavi gömlekli, sakallı, şişman bir adam").unwrap();
        assert_eq!((l.base, l.wide), ("insan", 1.35));
        assert_eq!(l.parts, vec![(Part::Shirt, [0.12, 0.35, 0.85])]);
        assert_eq!(l.extras, vec![(Extra::Beard, None)]);
        let l = Look::from_text("altın taçlı minik beyaz bir kedi").unwrap();
        assert_eq!(
            (l.base, l.size, l.main),
            ("kedi", 0.6, Some([0.92, 0.92, 0.9]))
        );
        assert_eq!(l.extras[0].0, Extra::Crown);
        // Nothing that changes one: the game's own.
        assert_eq!(Look::from_text("şövalye"), None);
        assert_eq!(Look::from_text("bir ninja"), None);
        // Back to words, and read again the same.
        for t in [
            "kırmızı şapkalı dev bir şövalye",
            "mavi gömlekli, sakallı, şişman bir adam",
            "altın taçlı minik beyaz bir kedi",
            "yeşil tenli, kanatlı, gözlüklü zayıf bir büyücü",
        ] {
            let l = Look::from_text(t).unwrap();
            assert_eq!(
                Look::from_text(&l.words()),
                Some(l.clone()),
                "{t} -> {}",
                l.words()
            );
        }
    }

    #[test]
    fn the_model_is_the_character_changed_as_told() {
        let l = Look::from_text("kırmızı şapkalı, pelerinli, kılıçlı dev şövalye").unwrap();
        let k = l.kimilti();
        let (model, motion) = k.split_once("--- hareket ---").unwrap();
        // The hat and the cape and the sword, each tied on, after the figure's line.
        assert!(model.contains("ek0_0 = box(") && model.contains("ek0_1 = box("));
        assert!(model.contains("color=(0.80, 0.10, 0.08)"), "the hat is red");
        let figure = motion.find("figür ").unwrap();
        for (name, to) in [
            ("ek0_0", "kafa"),
            ("ek1_0", "govde"),
            ("ek2_0", "sag_on_kol"),
        ] {
            let at = motion.find(&format!("bağla {name} -> {to}")).unwrap();
            assert!(at > figure, "{name}");
        }
        // Every part 1.6 times as big, and as far out.
        assert!(model.contains("govde = box(0.32, 0.5, 0.7) | mat(\"ust\", color=(0.62, 0.64, 0.68)) | scale(1.600, 1.600, 1.600) | move(0.000, 0.000, 1.920)"), "{model}");
        assert_eq!(
            model.matches("| scale(").count(),
            model.matches("| move(").count()
        );
        // The motion as the knight's.
        assert!(motion.contains("klip yürü") && motion.contains("govde: savur"));
        // All of it in one colour; a part in its own.
        let k = Look::from_text("mor iskelet").unwrap().kimilti();
        assert!(!k.contains("(0.90, 0.88, 0.80)") && k.contains("(0.50, 0.20, 0.65)"));
        let k = Look::from_text("yeşil pantolonlu adam").unwrap().kimilti();
        let thigh = k.lines().find(|l| l.starts_with("sol_uyluk ")).unwrap();
        assert!(thigh.contains("(0.15, 0.60, 0.20)"), "{thigh}");
        // A crowd's body plays as the hero does, with its own things tied on.
        let k = Look::from_text("kanatlı büyücü").unwrap().kimilti();
        let motion = k.split_once("--- hareket ---").unwrap().1;
        assert!(motion.contains("figür govde:") && motion.contains("klip yürü"));
        assert!(motion.contains("bağla sapka -> kafa") && !motion.contains("bağla kilic"));
        // A hat on a cat sits on its head (in front, low down).
        let k = Look::from_text("şapkalı kedi").unwrap().kimilti();
        let hat = k.lines().find(|l| l.starts_with("ek0_1 ")).unwrap();
        assert!(hat.contains("move(0.300, 0.000, 0.700)"), "{hat}");
    }
}

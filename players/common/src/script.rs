// Copyright 2026 Kaan Aykol and the Tellforge contributors (github.com/cykaan/tellforge)
// SPDX-License-Identifier: Apache-2.0

//! Rules of the game's own: things to take and places to reach, named by the game, and "when this
//! happens, do that" rules. Kept apart from the character's own code: it only reads where the
//! character is.
//!
//! The factory places the things and writes them, with the rules, as lines of text, one each:
//!
//! ```text
//! thing anahtar item 12.0 0.0 -40.5 shown
//! thing kapı zone -30.0 0.0 20.0 hidden
//! rule took anahtar => show kapı; say Kapı açıldı!; chasers +6
//! rule reached kapı => win
//! rule after 90 => say Acele et!
//! ```
//!
//! What can happen (`when`): `took X` (a thing taken), `reached X` (a place reached), `all`
//! (every thing to take taken), `caught` (a walker caught the character), `after N` (N seconds
//! into the game), `knocked N` (N walkers knocked down in all), `gathered N` (N of the game's gems
//! taken in all). Turkish words do too: `aldı`, `ulaştı`, `hepsi`, `yakalandı`, `süre`, `devirdi`,
//! `topladı`.
//!
//! What a rule can do (`then`, after `=>`, separated by `;`): `win`, `lose`, `lives +N` / `-N`,
//! `time +N` / `-N`, `say TEXT`, `show X`, `hide X`, `chasers +N`. In Turkish: `kazan`,
//! `kaybet`, `can`, `süre`, `söyle`, `göster`, `gizle`, `kovalayan`.
//!
//! Rules of your own, without limits:
//!
//! - **Numbers** kept by name: an action `puan +1`, `puan -2` or `puan = 0` (any word that is not
//!   an action) changes one; a "when" `puan >= 10` (also `>`, `<`, `<=`, `=`) waits for it. Every
//!   number starts at 0 and shows on the screen. `say` writes a number in with `{puan}`.
//! - **Joined conditions:** `took anahtar and puan >= 3` (`ve`, `і`, `та`): everything at once.
//! - **Repeating rules:** `every 30` (`her 30`, `кожні 30`) happens every 30 seconds; `every
//!   knocked` (`her devirdi`, `кожен збито`) each time a walker is knocked down, `every gathered`
//!   (`her topladı`, `кожен зібрано`) each time a gem is taken.
//!
//! - **Waiting:** `wait 5` (`bekle 5`, `чекати 5`) among a rule's actions puts off the ones after
//!   it by 5 seconds: `took anahtar => say Koş!; bekle 5; gizle kapı`.
//!
//! - **Choices:** `ask Yardım eder misin? / Evet / Hayır` (`sor`, `запитати`) asks the player,
//!   who picks one on the screen; the number `cevap` is then the one picked (1, 2, …; 0 until
//!   then), for rules such as `cevap = 1 => göster kapı`.
//!
//! Every other rule happens once.
//!
//! - **Drifting:** a line `drift` puts the character in a drift car. The number `drift` is then the
//!   points its slides earned, for rules such as `drift >= 3000 => win`.
//!
//! - **Code:** after a line `kod` (`code`, `код`), the rest is the game's own code, a language
//!   with `if`, loops, lists and functions (see [`crate::code`]). Its events (`olay aldı X { … }`)
//!   are rules like the others.

use glam::{Mat4, Quat, Vec3};

/// How near the character must come to take a thing or reach a place (metres, along the ground).
pub const NEAR: f32 = 1.6;
/// Things to take drawn as their own models are drawn this much larger than made.
pub const ITEM_SIZE: f32 = 1.6;
/// A place's colour (a tall glowing post): teal, above 1 so it glows at night.
pub const ZONE: [f32; 3] = [0.15, 1.6, 1.4];

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// Taken when the character comes near; then it is gone.
    Item,
    /// Reached when the character comes near; it stays.
    Zone,
}

#[derive(Clone, Debug, PartialEq)]
pub struct Thing {
    pub name: String,
    pub kind: Kind,
    pub at: Vec3,
    /// Not placed yet: how far from the start along the ground it goes (`place` puts it there).
    pub far: Option<f32>,
    pub shown: bool,
    pub taken: bool,
    /// Drawn as a model of its own (the player has one by its name), not as a gem or a post.
    pub looked: bool,
    /// How near (metres, along the ground) the character must come to take or reach it: from its
    /// edge for a model, so a tower is reached at its door, not in its middle.
    pub near: f32,
    /// A thing that must be in the bag first: a door needs its key. Without it the character is
    /// told what is missing, once each time it comes near.
    pub needs: Option<String>,
    /// Someone to talk to: a place reached by walking up to them (its task reads "talk to").
    pub person: bool,
    /// Told already that something is missing, until the character walks away.
    told: bool,
    /// A person talked to already (the arrow no longer points at them).
    met: bool,
}

#[derive(Clone, Debug, PartialEq)]
pub enum When {
    Took(String),
    Reached(String),
    All,
    Caught,
    After(f32),
    Knocked(u32),
    /// So many of the game's gems taken in all.
    Gathered(u32),
    /// Every so many seconds, again and again.
    Every(f32),
    /// Each time a walker is knocked down.
    EachKnock,
    /// Each time a gem is taken.
    EachGem,
    /// A number of the game's own compared with another: name, how, the other.
    Count(String, Cmp, f32),
    /// Everything in the list at once.
    Both(Vec<When>),
    /// Each time a key is pressed (its name as `key_name` gives it).
    Key(String),
}

/// How a number is compared.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Cmp {
    Less,
    AtMost,
    Is,
    AtLeast,
    More,
}

impl Cmp {
    fn holds(self, a: f32, b: f32) -> bool {
        match self {
            Cmp::Less => a < b,
            Cmp::AtMost => a <= b,
            Cmp::Is => (a - b).abs() < 1e-4,
            Cmp::AtLeast => a >= b,
            Cmp::More => a > b,
        }
    }
}

impl When {
    /// Whether it happens again and again (and so the rule does).
    fn repeats(&self) -> bool {
        match self {
            When::Every(_) | When::EachKnock | When::EachGem | When::Key(_) => true,
            When::Both(w) => w.iter().any(When::repeats),
            _ => false,
        }
    }

    /// The numbers it reads.
    fn names<'a>(&'a self, out: &mut Vec<&'a str>) {
        match self {
            When::Count(n, ..) => out.push(n),
            When::Both(w) => w.iter().for_each(|w| w.names(out)),
            _ => {}
        }
    }
}

#[derive(Clone, Debug, PartialEq)]
pub enum Do {
    Win,
    Lose,
    Lives(i32),
    Time(f32),
    Say(String),
    Show(String),
    Hide(String),
    Chasers(i32),
    /// The character came to a thing that needs another not in its bag: the thing, and what it
    /// needs. Said on the screen in the page's language.
    Locked(String, String),
    /// A number of the game's own: add to it (`true`) or set it (`false`).
    Number(String, bool, f32),
    /// Wait this many seconds before the actions after it.
    Wait(f32),
    /// Ask the player: the question (perhaps "Name: question"), and two to four answers.
    Ask(String, Vec<String>),
    /// Blow up a thing: an explosion where it is, and it is gone.
    Explode(String),
    /// Play a sound brought in by the person (its name in the game's `sounds`); the page plays it.
    Play(String),
    /// Run the code's event of this number (see `crate::code`).
    Code(usize),
    /// Move a thing to here (the code's `taşı`).
    Move(String, Vec3),
    /// Make a thing (the code's `yarat`): its name, kind and place.
    Make(String, Kind, Vec3),
    /// Put the character here (the code's `ışınla`); the player does it.
    Teleport(Vec3),
    /// Send walker number this (from 0) there, x z (the code's `yürüt`).
    Send(usize, [f32; 2]),
    /// The code stopped the game at this line of it (`dur()`); the player pauses and shows it.
    Stop(usize),
    /// The character does one of its moves (from kımıltı), by name (the code's `hareket`).
    Act(String),
    /// A thing's look starts (`true`, the code's `oynat`) or stops (`durdur`) its own motion
    /// made in kımıltı; the player does it.
    Animate(String, bool),
    /// Put a ball, crate, hinged door or chain there (the code's `top`, `kasa`, `menteşe`,
    /// `zincir`); the player does it.
    Prop(PropAsk),
    /// Push ball or crate number this (from 0) at this speed, x z (the code's `it`).
    Push(usize, [f32; 2]),
    /// Put the character at a thing, by its name (`ışınla kule`); made a `Teleport` here.
    Go(String),
    /// Night falls (`true`, `gece`) or day comes (`gündüz`); the player does it.
    Night(bool),
    /// The weather: "rain" or "snow" and how much (0 to 1), or "" for a clear sky (`hava yağmur
    /// 0.8`, `hava açık`); the player does it.
    Weather(String, f32),
    /// The character goes this many percent faster (`hız +50`) or slower (`hız -30`); the player
    /// does it.
    Speed(f32),
}

/// A ball, crate, hinged door or chain asked for by the game's lines or its code.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct PropAsk {
    pub kind: crate::built::Kind,
    /// Where (a door's hinge), on the ground.
    pub at: Vec3,
    /// A door's other end (x, z); the way a crate faces from `at`.
    pub to: [f32; 2],
    /// Not placed yet: this many metres from the start, along the ground.
    pub far: Option<f32>,
}

impl PropAsk {
    /// As a piece built there.
    pub fn piece(&self) -> crate::built::Piece {
        crate::built::Piece {
            kind: self.kind,
            a: self.at,
            b: self.to,
            height: 1.0,
        }
    }
}

/// The words for the kinds of props, in the game's lines and the code.
fn prop_kind(w: &str) -> Option<crate::built::Kind> {
    use crate::built::Kind;
    Some(match w {
        "ball" | "top" | "м'яч" | "мяч" => Kind::Ball,
        "crate" | "kasa" | "ящик" => Kind::Crate,
        "door" | "menteşe" | "kapı" | "двері" => Kind::Door,
        "chain" | "zincir" | "ланцюг" => Kind::Chain,
        _ => return None,
    })
}

/// How wide a door asked for without its other end is, metres.
const DOOR_WIDE: f32 = 1.1;

/// A number that can be carried on: an ordinary one.
fn v_ok(v: f32) -> bool {
    v.is_finite()
}

/// The code's own writing (`yaz`) kept for the debug panel: at most this many lines.
pub const LOG: usize = 200;

/// At most this many things made by the code in a game (the players keep room for them).
pub const MADE: usize = 64;

/// The number a choice is kept in.
pub const ANSWER: &str = "cevap";

/// The number drift points are kept in.
pub const DRIFT: &str = "drift";

/// Whether a game's lines have the character drive a drift car.
pub fn drifts(text: &str) -> bool {
    text.lines().any(|l| l.trim() == DRIFT)
}

#[derive(Clone, Debug, PartialEq)]
pub struct Rule {
    pub when: When,
    pub then: Vec<Do>,
    fired: bool,
    /// For `every N`: when it happens next (seconds into the game).
    next: f32,
}

/// What happened in the game this step, for the script to react to.
#[derive(Default, Debug)]
pub struct Seen {
    /// The character was caught by a walker.
    pub caught: bool,
    /// Walkers knocked down this step.
    pub knocked: u32,
    /// The game's gems: how many there are, and whether all are taken (they count for `all`).
    pub gems: usize,
    pub gems_taken: bool,
    /// How many of them are taken.
    pub gathered: usize,
    /// Drift points earned this step (see `traffic::Drift`): they go to the number `drift`.
    pub drift: f32,
    /// The keys held down now (see `key_name`).
    pub keys: Vec<String>,
    /// Where the walkers are (x, y, z), for the game's own code.
    pub walkers: Vec<[f32; 3]>,
    /// Where the balls and crates are (x, y, z), for the game's own code.
    pub props: Vec<[f32; 3]>,
    /// The debug panel is open: the code keeps the lines it runs, to show there.
    pub debug: bool,
}

/// The game's own things and rules.
#[derive(Clone, Debug, Default, PartialEq)]
pub struct Script {
    pub things: Vec<Thing>,
    pub rules: Vec<Rule>,
    clock: f32,
    knocked: u32,
    /// Gems taken as of the last step (none known yet at the start and after a load).
    gathered: Option<usize>,
    /// The game's own numbers, in the order the rules name them (all start at 0).
    pub numbers: Vec<(String, f32)>,
    /// Actions put off by `wait`: when (seconds into the game) and what.
    later: Vec<(f32, Vec<Do>)>,
    /// The things taken, in the order they were taken: the character's bag.
    pub bag: Vec<String>,
    /// Where things were blown up by the rules, not yet seen to by the player.
    blasts: Vec<Vec3>,
    /// The game's own code, if it has any.
    pub code: Option<crate::code::Program>,
    /// Lines the code puts on the screen (`ekran`): what, and its value.
    pub screen: Vec<(String, String)>,
    /// The keys held down the step before (a key event is its going down).
    keys_before: Vec<String>,
    /// How many things the game's own lines name (those after them were made by the code).
    declared: usize,
    /// What the code wrote (`yaz`), with when, for the debug panel.
    pub log: Vec<String>,
    /// The code's names as last shown (see `code_view`), none before the first time.
    viewed: Option<String>,
    /// The character's own moves by name (made in kımıltı: "savur", "selam", …), set by the
    /// player, for the code's `hareket`.
    pub actions: Vec<String>,
    /// Props the game's lines put down, for the player to take (`take_props`).
    pub(crate) props: Vec<PropAsk>,
    /// The character drives a drift car (a line `drift`).
    pub drift: bool,
}

/// What a task asks.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Ask {
    /// Take a thing.
    Take,
    /// Reach a place.
    Reach,
    /// Take everything there is to take.
    All,
    /// Talk to someone.
    Talk,
}

/// One line of the game's task list, made from its rules.
#[derive(Clone, Debug, PartialEq)]
pub struct Task {
    pub ask: Ask,
    /// The thing or place (empty for `All`).
    pub name: String,
    pub done: bool,
}

/// The first word of `s` and the rest.
fn split(s: &str) -> (&str, &str) {
    let s = s.trim();
    match s.split_once(char::is_whitespace) {
        Some((a, b)) => (a, b.trim()),
        None => (s, ""),
    }
}

/// A signed number: "+5", "-2", "5".
fn signed(s: &str) -> Result<f32, String> {
    s.trim()
        .trim_start_matches('+')
        .parse::<f32>()
        .map_err(|_| format!("not a number: {s:?}"))
}

/// Words for "and" between conditions.
const AND: &[&str] = &["and", "ve", "і", "та"];
/// Words that are not names of numbers (they are actions or "when"s).
const TAKEN: &[&str] = &[
    "teleport",
    "ışınla",
    "телепорт",
    "night",
    "gece",
    "ніч",
    "day",
    "gündüz",
    "день",
    "weather",
    "hava",
    "погода",
    "speed",
    "hız",
    "швидкість",
    "win",
    "kazan",
    "перемога",
    "lose",
    "kaybet",
    "поразка",
    "lives",
    "can",
    "життя",
    "time",
    "süre",
    "час",
    "say",
    "söyle",
    "yaz",
    "сказати",
    "напис",
    "show",
    "göster",
    "aç",
    "показати",
    "відкрити",
    "play",
    "çal",
    "звук",
    "explode",
    "patlat",
    "підірвати",
    "hide",
    "gizle",
    "kapat",
    "сховати",
    "закрити",
    "chasers",
    "kovalayan",
    "переслідувачі",
    "took",
    "aldı",
    "reached",
    "ulaştı",
    "all",
    "hepsi",
    "caught",
    "yakalandı",
    "after",
    "sonra",
    "knocked",
    "devirdi",
    "gathered",
    "topladı",
    "зібрано",
    "every",
    "her",
    "кожні",
    "кожен",
    "через",
    "збито",
    "wait",
    "bekle",
    "чекати",
    "почекати",
    "ask",
    "sor",
    "запитати",
    "спитати",
];

/// A name a number can have: one word of letters, digits or `_`, not a word the rules use.
fn number_name(w: &str) -> Option<String> {
    let w = w.to_lowercase();
    (!w.is_empty()
        && w.chars().all(|c| c.is_alphanumeric() || c == '_')
        && !w.chars().next().is_some_and(|c| c.is_ascii_digit())
        && !TAKEN.contains(&w.as_str()))
    .then_some(w)
}

/// A key's name as the page gives it (`KeyboardEvent.key`, lower case, "space" for the space
/// bar), from how a game may write it.
pub fn key_name(k: &str) -> String {
    let k = k.trim().to_lowercase();
    match k.as_str() {
        "boşluk" | "space" | "пробіл" | "" => "space".into(),
        "giriş" | "enter" | "ентер" => "enter".into(),
        "yukarı" | "up" => "arrowup".into(),
        "aşağı" | "down" => "arrowdown".into(),
        "sol" | "left" => "arrowleft".into(),
        "sağ" | "right" => "arrowright".into(),
        _ => k,
    }
}

fn when(s: &str) -> Result<When, String> {
    // Joined: "took anahtar and puan >= 3".
    let words: Vec<&str> = s.split_whitespace().collect();
    if words
        .iter()
        .any(|w| AND.contains(&w.to_lowercase().as_str()))
    {
        let parts: Vec<String> = words
            .split(|w| AND.contains(&w.to_lowercase().as_str()))
            .map(|p| p.join(" "))
            .collect();
        if parts.iter().any(|p| p.trim().is_empty()) {
            return Err(format!("\"and\" needs something on both sides: {s:?}"));
        }
        return Ok(When::Both(
            parts.iter().map(|p| when(p)).collect::<Result<_, _>>()?,
        ));
    }
    // A number compared: "puan >= 10".
    if let [name, op, n] = words[..] {
        let cmp = match op {
            "<" => Some(Cmp::Less),
            "<=" => Some(Cmp::AtMost),
            "=" | "==" => Some(Cmp::Is),
            ">=" => Some(Cmp::AtLeast),
            ">" => Some(Cmp::More),
            _ => None,
        };
        if let Some(cmp) = cmp {
            let name = number_name(name)
                .ok_or_else(|| format!("{name:?} cannot be the name of a number"))?;
            return Ok(When::Count(name, cmp, signed(n)?));
        }
    }
    let (w, rest) = split(s);
    let name = || {
        if rest.is_empty() {
            Err(format!("{w}: which thing?"))
        } else {
            Ok(rest.to_string())
        }
    };
    Ok(match w.to_lowercase().as_str() {
        "took" | "aldı" | "alındı" | "alınca" | "взято" | "взяв" => {
            When::Took(name()?)
        }
        "reached" | "ulaştı" | "ulaşınca" | "varınca" | "дійшов" | "досяг" => {
            When::Reached(name()?)
        }
        "all" | "hepsi" | "все" | "усе" => When::All,
        "caught" | "yakalandı" | "yakalanınca" | "спіймано" | "спіймали" => {
            When::Caught
        }
        "after" | "süre" | "sonra" | "через" => When::After(signed(rest)?),
        "key" | "tuş" | "tuşa" | "клавіша" => When::Key(key_name(&name()?)),
        "knocked" | "devirdi" | "devirince" | "збито" => When::Knocked(signed(rest)? as u32),
        "gathered" | "collected" | "topladı" | "зібрано" => {
            When::Gathered(signed(rest)?.max(1.0) as u32)
        }
        "every" | "her" | "кожні" | "кожен" | "щоразу" => {
            match rest.to_lowercase().as_str() {
                "knocked" | "devirdi" | "devirişte" | "збито" | "збив" => When::EachKnock,
                "gathered" | "collected" | "topladı" | "зібрано" => When::EachGem,
                r => {
                    let n = signed(r)?;
                    if n < 0.5 {
                        return Err(format!("every: at least half a second, not {r}"));
                    }
                    When::Every(n)
                }
            }
        }
        _ => return Err(format!("unknown \"when\": {s:?}")),
    })
}

fn action(s: &str) -> Result<Do, String> {
    let (w, rest) = split(s);
    let name = || {
        if rest.is_empty() {
            Err(format!("{w}: which thing?"))
        } else {
            Ok(rest.to_string())
        }
    };
    Ok(match w.to_lowercase().as_str() {
        "win" | "kazan" | "перемога" => Do::Win,
        "lose" | "kaybet" | "поразка" => Do::Lose,
        "lives" | "can" | "життя" => Do::Lives(signed(rest)? as i32),
        "time" | "süre" | "час" => Do::Time(signed(rest)?),
        "say" | "söyle" | "yaz" | "сказати" | "напис" => Do::Say(rest.to_string()),
        // A sound's name is one word, the one it was brought in under.
        "play" | "çal" | "звук" | "відтворити" => {
            match rest.split_whitespace().next() {
                Some(n) => Do::Play(n.to_string()),
                None => return Err(format!("{w}: which sound?")),
            }
        }
        "ask" | "sor" | "запитати" | "спитати" => {
            let mut p = rest.split('/').map(str::trim);
            let q = p.next().unwrap_or_default().to_string();
            let answers: Vec<String> = p.map(str::to_string).collect();
            if q.is_empty()
                || !(2..=4).contains(&answers.len())
                || answers.iter().any(String::is_empty)
            {
                return Err(format!(
                    "ask: a question and 2 to 4 answers, \"question / answer / answer\": {rest:?}"
                ));
            }
            Do::Ask(q, answers)
        }
        "show" | "göster" | "aç" | "показати" | "відкрити" => Do::Show(name()?),
        "hide" | "gizle" | "kapat" | "сховати" | "закрити" => Do::Hide(name()?),
        "explode" | "blow" | "patlat" | "підірвати" | "підірви" => {
            Do::Explode(name()?)
        }
        "chasers" | "kovalayan" | "переслідувачі" => Do::Chasers(signed(rest)? as i32),
        "teleport" | "ışınla" | "телепорт" | "телепортувати" => {
            Do::Go(name()?)
        }
        "night" | "gece" | "ніч" => Do::Night(true),
        "day" | "gündüz" | "день" => Do::Night(false),
        "weather" | "hava" | "погода" => {
            let mut p = rest.split_whitespace();
            let kind = match p.next().unwrap_or("") {
                "rain" | "yağmur" | "дощ" => "rain",
                "snow" | "kar" | "сніг" => "snow",
                "clear" | "açık" | "ясно" | "" => "",
                k => return Err(format!("weather: rain, snow or clear, not {k:?}")),
            };
            let amount = match p.next() {
                Some(a) => a
                    .parse::<f32>()
                    .map_err(|_| format!("weather: how much, 0 to 1: {a:?}"))?,
                None => 0.7,
            };
            Do::Weather(
                kind.to_string(),
                if kind.is_empty() {
                    0.0
                } else {
                    amount.clamp(0.0, 1.0)
                },
            )
        }
        "speed" | "hız" | "швидкість" => Do::Speed(signed(rest)?.clamp(-90.0, 400.0)),
        "wait" | "bekle" | "чекати" | "почекати" => {
            let n = signed(rest)?;
            if !(0.0..=3600.0).contains(&n) {
                return Err(format!("wait: 0 to 3600 seconds, not {rest}"));
            }
            Do::Wait(n)
        }
        // A number of the game's own: "puan +1", "puan = 0".
        _ => match (number_name(w), rest.strip_prefix('=')) {
            (Some(n), Some(v)) => Do::Number(n, false, signed(v)?),
            (Some(n), None) if rest.starts_with(['+', '-']) => Do::Number(n, true, signed(rest)?),
            _ => return Err(format!("unknown action: {s:?}")),
        },
    })
}

impl Script {
    /// From the factory's lines (see the module's notes).
    pub fn parse(text: &str) -> Result<Script, String> {
        let mut s = Script::default();
        let all: Vec<&str> = text.lines().collect();
        for (k, line) in all.iter().map(|l| l.trim()).enumerate() {
            if line.is_empty() {
                continue;
            }
            // The rest is code.
            if matches!(line, "kod" | "code" | "код") {
                // Its lines counted from its own first, as the editor shows them.
                let prog = crate::code::Program::parse(&all[k + 1..].join("\n"), 1)?;
                for (i, (w, at)) in prog.events.iter().enumerate() {
                    s.rules.push(Rule {
                        when: when(w).map_err(|e| format!("{}: {e}", prog.line_name(*at)))?,
                        then: vec![Do::Code(i)],
                        fired: false,
                        next: 0.0,
                    });
                }
                s.code = Some(prog);
                break;
            }
            let (head, rest) = split(line);
            match head {
                "prop" => {
                    let p: Vec<&str> = rest.split_whitespace().collect();
                    let bad = || format!("prop: ball|crate|door|chain (x y z | @metres): {line:?}");
                    let kind = p.first().and_then(|k| prop_kind(k)).ok_or_else(bad)?;
                    let n = |v: &str| v.parse::<f32>().ok().filter(|v| v.is_finite());
                    let (at, far) = match p[1..] {
                        [m] if m.starts_with('@') => {
                            (Vec3::ZERO, Some(n(&m[1..]).ok_or_else(bad)?))
                        }
                        [x, y, z] => (
                            Vec3::new(
                                n(x).ok_or_else(bad)?,
                                n(y).ok_or_else(bad)?,
                                n(z).ok_or_else(bad)?,
                            ),
                            None,
                        ),
                        _ => return Err(bad()),
                    };
                    if s.props.len() < crate::props::MOST * 2 {
                        s.props.push(PropAsk {
                            kind,
                            at,
                            to: [at.x + DOOR_WIDE, at.z],
                            far,
                        });
                    }
                }
                "thing" => {
                    let mut p: Vec<&str> = rest.split_whitespace().collect();
                    // After the rest: "person", "needs X".
                    let mut needs = None;
                    let mut person = false;
                    loop {
                        match p[..] {
                            [.., "needs", n] => {
                                needs = Some(n.to_string());
                                p.truncate(p.len() - 2);
                            }
                            [.., "person"] => {
                                person = true;
                                p.pop();
                            }
                            _ => break,
                        }
                    }
                    let n = |v: &str| v.parse::<f32>().map_err(|_| format!("thing: {line:?}"));
                    // Not placed yet: "@metres" instead of x y z.
                    let (name, kind, at, far, show) = match p[..] {
                        [name, kind, x, y, z, show] => {
                            (name, kind, Vec3::new(n(x)?, n(y)?, n(z)?), None, show)
                        }
                        [name, kind, m, show] if m.starts_with('@') => {
                            (name, kind, Vec3::ZERO, Some(n(&m[1..])?), show)
                        }
                        _ => {
                            return Err(format!(
                                "thing: name kind (x y z | @metres) shown|hidden: {line:?}"
                            ));
                        }
                    };
                    s.things.push(Thing {
                        name: name.to_string(),
                        kind: match kind {
                            "item" => Kind::Item,
                            "zone" => Kind::Zone,
                            _ => return Err(format!("thing: kind is item or zone: {line:?}")),
                        },
                        at,
                        far,
                        shown: show == "shown",
                        taken: false,
                        looked: false,
                        near: NEAR,
                        needs,
                        person,
                        told: false,
                        met: false,
                    });
                }
                "drift" => s.drift = true,
                "rule" => {
                    let Some((w, t)) = rest.split_once("=>") else {
                        return Err(format!("rule: when => then: {line:?}"));
                    };
                    let then = t
                        .split(';')
                        .map(str::trim)
                        .filter(|a| !a.is_empty())
                        .map(action)
                        .collect::<Result<Vec<_>, _>>()?;
                    if then.is_empty() {
                        return Err(format!("rule: nothing to do: {line:?}"));
                    }
                    s.rules.push(Rule {
                        when: when(w)?,
                        then,
                        fired: false,
                        next: 0.0,
                    });
                }
                _ => return Err(format!("a line is a thing or a rule: {line:?}")),
            }
        }
        s.check()?;
        s.declared = s.things.len();
        // Every number the rules name, at 0, in their order.
        let mut names: Vec<String> = Vec::new();
        if s.drift {
            names.push(DRIFT.to_string());
        }
        for r in &s.rules {
            let mut w = Vec::new();
            r.when.names(&mut w);
            names.extend(w.into_iter().map(str::to_string));
            for d in &r.then {
                match d {
                    Do::Number(n, ..) => names.push(n.clone()),
                    Do::Ask(..) => names.push(ANSWER.to_string()),
                    _ => {}
                }
            }
        }
        for n in names {
            if !s.numbers.iter().any(|(k, _)| *k == n) {
                s.numbers.push((n, 0.0));
            }
        }
        Ok(s)
    }

    /// Puts the things not placed yet on the ground, each as far from `start` as it asks.
    pub fn place(&mut self, g: &rr_nav::NavGrid, start: [f32; 2]) {
        let want: Vec<(usize, f32)> = self
            .things
            .iter()
            .enumerate()
            .filter_map(|(i, t)| t.far.map(|f| (i, f)))
            .collect();
        let metres: Vec<f32> = want.iter().map(|w| w.1).collect();
        for ((i, _), p) in want.iter().zip(places(g, start, &metres)) {
            self.things[*i].at = Vec3::from_array(p);
            self.things[*i].far = None;
        }
        // Props too: each to its own side of the way, so several at one distance stand apart.
        let want: Vec<(usize, f32)> = self
            .props
            .iter()
            .enumerate()
            .filter_map(|(i, p)| p.far.map(|f| (i, f)))
            .collect();
        let metres: Vec<f32> = want.iter().map(|w| w.1).collect();
        for ((i, _), p) in want.iter().zip(places(g, start, &metres)) {
            let a = &mut self.props[*i];
            a.at = Vec3::from_array(p);
            a.to = [a.at.x + DOOR_WIDE, a.at.z];
            a.far = None;
        }
    }

    /// The props the game's lines put down and placed, once: the player adds them.
    pub fn take_props(&mut self) -> Vec<PropAsk> {
        let (ready, wait): (Vec<PropAsk>, Vec<PropAsk>) =
            self.props.drain(..).partition(|p| p.far.is_none());
        self.props = wait;
        ready
    }

    /// Every thing a rule names is in the game.
    pub fn check(&self) -> Result<(), String> {
        let known = |n: &str| self.things.iter().any(|t| t.name == n);
        // The code's events may name things the code makes later.
        for r in self
            .rules
            .iter()
            .filter(|r| !matches!(r.then[..], [Do::Code(_)]))
        {
            let mut names = Vec::new();
            match &r.when {
                When::Took(n) | When::Reached(n) => names.push(n),
                _ => {}
            }
            for d in &r.then {
                if let Do::Show(n) | Do::Hide(n) | Do::Explode(n) = d {
                    names.push(n);
                }
            }
            if let Some(n) = names.into_iter().find(|n| !known(n)) {
                return Err(format!("a rule names {n:?}, but there is no such thing"));
            }
        }
        for t in &self.things {
            if let Some(n) = t.needs.as_ref().filter(|n| !known(n)) {
                return Err(format!(
                    "{:?} needs {n:?}, but there is no such thing",
                    t.name
                ));
            }
        }
        Ok(())
    }

    /// One step of `dt` seconds with the character standing at `me`. Things it comes near are
    /// taken or reached; the rules that happen give what to do, in order.
    pub fn step(&mut self, dt: f32, me: Vec3, seen: &Seen, out: &mut Vec<Do>) {
        out.clear();
        self.clock += dt;
        self.knocked += seen.knocked;
        if self.drift
            && let Some(n) = self.numbers.iter_mut().find(|n| n.0 == DRIFT)
        {
            n.1 += seen.drift;
        }
        let mut took: Vec<String> = Vec::new();
        let mut reached: Vec<String> = Vec::new();
        let bag = self.bag.clone();
        for t in &mut self.things {
            if !t.shown || t.taken {
                continue;
            }
            let flat = Vec3::new(t.at.x - me.x, 0.0, t.at.z - me.z).length();
            if flat > t.near + 2.0 {
                t.told = false;
            }
            if flat < t.near && (t.at.y - me.y).abs() < 2.5 {
                if let Some(n) = t.needs.as_ref().filter(|n| !bag.contains(n)) {
                    if !t.told {
                        t.told = true;
                        out.push(Do::Locked(t.name.clone(), n.clone()));
                    }
                    continue;
                }
                match t.kind {
                    Kind::Item => {
                        t.taken = true;
                        took.push(t.name.clone());
                        self.bag.push(t.name.clone());
                    }
                    Kind::Zone => {
                        t.met |= t.person;
                        reached.push(t.name.clone());
                    }
                }
            }
        }
        // Everything to take: the things to take and the game's gems, when there are any.
        let items = self.things.iter().any(|t| t.kind == Kind::Item);
        let all = (items || seen.gems > 0)
            && self.things.iter().all(|t| t.kind != Kind::Item || t.taken)
            && (seen.gems == 0 || seen.gems_taken);
        let pressed: Vec<String> = seen
            .keys
            .iter()
            .filter(|k| !self.keys_before.contains(k))
            .cloned()
            .collect();
        self.keys_before = seen.keys.clone();
        // Gems taken since the last step; what a loaded game had already is not new.
        let before = self
            .gathered
            .replace(seen.gathered)
            .unwrap_or(seen.gathered);
        let ctx = Ctx {
            gathered: seen.gathered as u32,
            gathered_now: seen.gathered.saturating_sub(before) as u32,
            pressed: &pressed,
            took: &took,
            reached: &reached,
            all,
            caught: seen.caught,
            clock: self.clock,
            knocked: self.knocked,
            knocked_now: seen.knocked,
        };
        if let Some(p) = &mut self.code {
            p.tracing = seen.debug;
        }
        let mut code = Code {
            prog: &mut self.code,
            things: &self.things,
            me,
            bag: &self.bag,
            clock: self.clock,
            keys: &seen.keys,
            screen: &mut self.screen,
            walkers: &seen.walkers,
            props: &seen.props,
            log: &mut self.log,
            actions: &self.actions,
        };
        // The code's start, once, before any rule; then what it put off and is due.
        code.run(None, &mut self.numbers, out);
        code.wait(dt, &mut self.numbers, out);
        for r in &mut self.rules {
            if r.fired {
                continue;
            }
            // How many times it happens this step (a repeating rule may, more than once).
            let times = times(&r.when, &ctx, &self.numbers, r.next);
            if times == 0 {
                continue;
            }
            if let Some(p) = every_of(&r.when) {
                r.next = self.clock + p;
            }
            r.fired = !r.when.repeats();
            for _ in 0..times.min(20) {
                run(
                    &r.then,
                    self.clock,
                    &mut self.numbers,
                    &mut self.later,
                    out,
                    &mut code,
                );
            }
        }
        // What was put off and is due now.
        let clock = self.clock;
        let (due, wait): (Vec<_>, Vec<_>) = self.later.drain(..).partition(|(t, _)| *t <= clock);
        self.later = wait;
        for (_, d) in due {
            run(
                &d,
                clock,
                &mut self.numbers,
                &mut self.later,
                out,
                &mut code,
            );
        }
        // Showing and hiding happen here; the rest is for the game.
        let mut made = Vec::new();
        let mut jumps = Vec::new();
        for d in out.iter() {
            match d {
                Do::Show(n) | Do::Hide(n) => {
                    let on = matches!(d, Do::Show(_));
                    for t in self.things.iter_mut().filter(|t| &t.name == n) {
                        t.shown = on;
                    }
                }
                Do::Move(n, to) => {
                    for t in self.things.iter_mut().filter(|t| &t.name == n) {
                        t.at = *to;
                    }
                }
                Do::Make(n, kind, at) => made.push((n.clone(), *kind, *at)),
                // To a thing, by name: where it is now.
                Do::Go(n) => {
                    if let Some(t) = self.things.iter().find(|t| &t.name == n) {
                        jumps.push(t.at);
                    }
                }
                // Blown up: gone, with an explosion where it was (once, if it was there).
                Do::Explode(n) => {
                    for t in self.things.iter_mut().filter(|t| &t.name == n && t.shown) {
                        t.shown = false;
                        self.blasts.push(t.at);
                    }
                }
                _ => {}
            }
        }
        for (n, kind, at) in made {
            self.make(&n, kind, at);
        }
        out.extend(jumps.into_iter().map(Do::Teleport));
    }

    /// Makes a thing, shown, unless one by that name is there already or the code has made all
    /// it may.
    fn make(&mut self, name: &str, kind: Kind, at: Vec3) {
        if self.things.iter().any(|t| t.name == name) || self.things.len() >= self.declared + MADE {
            return;
        }
        self.things.push(Thing {
            name: name.to_string(),
            kind,
            at,
            far: None,
            shown: true,
            taken: false,
            looked: false,
            near: NEAR,
            needs: None,
            person: false,
            told: false,
            met: false,
        });
    }

    /// How many things of `kind` the players keep room for: the game's own, and those the code
    /// may make.
    pub fn room(&self, kind: Kind) -> usize {
        self.things.iter().filter(|t| t.kind == kind).count()
            + if self.code.is_some() { MADE } else { 0 }
    }

    /// Where the rules stand, as lines of a saved game (see `save`): the clock and knocks, each
    /// thing shown and taken (in order), the bag, the game's own numbers. Actions put off by
    /// `wait` are not kept: they are dropped on loading.
    pub fn save_lines(&self) -> Vec<String> {
        let mut out = vec![format!("script {} {}", self.clock, self.knocked)];
        // Things the code made, before anything that counts the things.
        for t in &self.things[self.declared.min(self.things.len())..] {
            let kind = if t.kind == Kind::Item { "item" } else { "zone" };
            out.push(format!(
                "made\t{}\t{kind}\t{},{},{}",
                t.name, t.at.x, t.at.y, t.at.z
            ));
        }
        out.push(format!(
            "things {}",
            self.things
                .iter()
                .map(|t| format!("{}{}", u8::from(t.shown), u8::from(t.taken)))
                .collect::<Vec<_>>()
                .join(" ")
        ));
        out.push(format!(
            "rules {}",
            self.rules
                .iter()
                .map(|r| format!("{}:{}", u8::from(r.fired), r.next))
                .collect::<Vec<_>>()
                .join(" ")
        ));
        out.push(format!("bag\t{}", self.bag.join("\t")));
        for (n, v) in &self.numbers {
            out.push(format!("number\t{n}\t{v}"));
        }
        out.push(format!(
            "where {}",
            self.things
                .iter()
                .map(|t| format!("{},{},{}", t.at.x, t.at.y, t.at.z))
                .collect::<Vec<_>>()
                .join(" ")
        ));
        for (k, v) in &self.screen {
            out.push(format!("screen\t{k}\t{v}"));
        }
        if let Some(p) = &self.code {
            out.extend(p.save_lines());
        }
        out
    }

    /// Takes up one line made by `save_lines`; an error if it does not fit these rules.
    pub fn load_line(&mut self, line: &str) -> Result<(), String> {
        let bad = || format!("script: {line:?}");
        if let Some(rest) = line.strip_prefix("made\t") {
            let p: Vec<&str> = rest.split('\t').collect();
            let [name, kind, at] = p[..] else {
                return Err(bad());
            };
            let v: Vec<f32> = at.split(',').filter_map(|x| x.parse().ok()).collect();
            let [x, y, z] = v[..] else {
                return Err(bad());
            };
            let kind = if kind == "item" {
                Kind::Item
            } else {
                Kind::Zone
            };
            self.make(name, kind, Vec3::new(x, y, z));
        } else if let Some(rest) = line.strip_prefix("where") {
            let each: Vec<&str> = rest.split_whitespace().collect();
            if each.len() != self.things.len() {
                return Err("script: another game's things".into());
            }
            for (t, e) in self.things.iter_mut().zip(each) {
                let v: Vec<f32> = e.split(',').filter_map(|x| x.parse().ok()).collect();
                let [x, y, z] = v[..] else {
                    return Err(bad());
                };
                t.at = Vec3::new(x, y, z);
            }
        } else if let Some(rest) = line.strip_prefix("screen\t") {
            let (k, v) = rest.split_once('\t').ok_or_else(bad)?;
            self.screen.retain(|l| l.0 != k);
            self.screen.push((k.to_string(), v.to_string()));
        } else if line.starts_with("code") {
            let p = self.code.as_mut().ok_or("script: code from another game")?;
            if !p.load_line(line)? {
                return Err(bad());
            }
        } else if let Some(rest) = line.strip_prefix("bag\t") {
            self.bag = rest
                .split('\t')
                .filter(|n| !n.is_empty())
                .map(str::to_string)
                .collect();
        } else if let Some(rest) = line.strip_prefix("number\t") {
            let (n, v) = rest.split_once('\t').ok_or_else(bad)?;
            let v: f32 = v.parse().map_err(|_| bad())?;
            match self.numbers.iter_mut().find(|x| x.0 == n) {
                Some(x) => x.1 = v,
                None => self.numbers.push((n.to_string(), v)),
            }
        } else if let Some(rest) = line.strip_prefix("rules") {
            let each: Vec<&str> = rest.split_whitespace().collect();
            if each.len() != self.rules.len() {
                return Err("script: another game's rules".into());
            }
            for (r, e) in self.rules.iter_mut().zip(each) {
                let (f, n) = e.split_once(':').ok_or_else(bad)?;
                r.fired = f == "1";
                r.next = n.parse().map_err(|_| bad())?;
            }
        } else if let Some(rest) = line.strip_prefix("things") {
            let each: Vec<&str> = rest.split_whitespace().collect();
            if each.len() != self.things.len() {
                return Err("script: another game's things".into());
            }
            for (t, e) in self.things.iter_mut().zip(each) {
                let b = e.as_bytes();
                if b.len() != 2 {
                    return Err(bad());
                }
                t.shown = b[0] == b'1';
                t.taken = b[1] == b'1';
            }
        } else if let Some(rest) = line.strip_prefix("script ") {
            let (c, k) = rest.split_once(' ').ok_or_else(bad)?;
            self.clock = c.parse().map_err(|_| bad())?;
            self.knocked = k.parse().map_err(|_| bad())?;
            self.later.clear();
            self.blasts.clear();
        } else {
            return Err(bad());
        }
        Ok(())
    }

    /// What the debug panel shows of the code: its names and their values, the rules' numbers,
    /// and the last lines it wrote; `None` when nothing changed since it was last asked (or there
    /// is no code).
    pub fn code_view(&mut self) -> Option<String> {
        let p = self.code.as_ref()?;
        let mut s = String::new();
        for (n, v) in &p.globals {
            let v = v.source();
            let v = if v.chars().count() > 60 {
                format!("{}…", v.chars().take(60).collect::<String>())
            } else {
                v
            };
            s.push_str(&format!("{n} = {v}\n"));
        }
        for (n, v) in self.numbers.iter().filter(|k| k.0 != ANSWER) {
            s.push_str(&format!(
                "{n} = {} (kural)\n",
                fill(&format!("{{{n}}}"), &[(n.clone(), *v)])
            ));
        }
        if !p.trace.is_empty() {
            s.push_str("— adımlar —\n");
            for l in p.trace.iter().rev().take(16).rev() {
                s.push_str(l);
                s.push('\n');
            }
        }
        if !self.log.is_empty() {
            s.push_str("— yaz —\n");
            for l in self.log.iter().rev().take(12).rev() {
                s.push_str(l);
                s.push('\n');
            }
        }
        if self.viewed.as_ref() == Some(&s) {
            return None;
        }
        self.viewed = Some(s.clone());
        Some(s)
    }

    /// The game's own numbers to carry on to the next level (a score), not the answer to the last
    /// question.
    pub fn carry_out(&self) -> Vec<(String, f32)> {
        self.numbers
            .iter()
            .filter(|k| k.0 != ANSWER)
            .cloned()
            .collect()
    }

    /// Numbers carried on from the level before: they start where they were left, also those
    /// this level's rules do not name (they are still shown).
    pub fn carry_in(&mut self, from: &[(String, f32)]) {
        for (k, v) in from.iter().filter(|k| k.0 != ANSWER && v_ok(k.1)) {
            match self.numbers.iter_mut().find(|n| n.0 == *k) {
                Some(n) => n.1 = *v,
                None => self.numbers.push((k.clone(), *v)),
            }
        }
    }

    /// Where the rules blew things up since this was last asked.
    pub fn blasts(&mut self) -> Vec<Vec3> {
        std::mem::take(&mut self.blasts)
    }

    /// The game's task list, made from what its rules wait for, in their order: things to take,
    /// places to reach, everything to take. A task about a thing still hidden is not listed until
    /// the thing shows (so a new task appears when a door opens).
    pub fn tasks(&self) -> Vec<Task> {
        let mut out: Vec<Task> = Vec::new();
        for r in &self.rules {
            let (ask, name) = match &r.when {
                When::Took(n) => (Ask::Take, n.as_str()),
                When::Reached(n) => (Ask::Reach, n.as_str()),
                When::All => (Ask::All, ""),
                _ => continue,
            };
            let thing = self.things.iter().find(|t| t.name == name);
            let ask = if thing.is_some_and(|t| t.person) {
                Ask::Talk
            } else {
                ask
            };
            let done = r.fired || thing.is_some_and(|t| t.taken);
            if !done && thing.is_some_and(|t| !t.shown) {
                continue;
            }
            // What a place needs is taken first: a task before it.
            if let Some(n) = thing.and_then(|t| t.needs.as_ref())
                && !out.iter().any(|t| t.ask == Ask::Take && &t.name == n)
            {
                out.push(Task {
                    ask: Ask::Take,
                    name: n.clone(),
                    done: self.bag.contains(n),
                });
            }
            match out.iter_mut().find(|t| t.ask == ask && t.name == name) {
                Some(t) => t.done |= done,
                None => out.push(Task {
                    ask,
                    name: name.to_string(),
                    done,
                }),
            }
        }
        out
    }

    /// The bag and the task list as lines of text for the page, `b NAME` and `t take|reach|all
    /// 0|1 NAME`: the same text while nothing changes, so the page is told only on a change.
    /// The player picked answer `n` (from 1) to the last question.
    pub fn answer(&mut self, n: u32) {
        match self.numbers.iter_mut().find(|k| k.0 == ANSWER) {
            Some(k) => k.1 = n as f32,
            None => self.numbers.push((ANSWER.to_string(), n as f32)),
        }
    }

    pub fn board(&self) -> String {
        let mut s = String::new();
        for (k, v) in self.numbers.iter().filter(|k| k.0 != ANSWER) {
            s.push_str(&format!(
                "v {k} {}\n",
                fill(&format!("{{{k}}}"), &[(k.clone(), *v)])
            ));
        }
        // The code's own lines; spaces kept apart from the line's own (no-break ones).
        for (k, v) in &self.screen {
            s.push_str(&format!(
                "v {} {}\n",
                k.replace(' ', "\u{a0}"),
                v.replace(' ', "\u{a0}")
            ));
        }
        for b in &self.bag {
            s.push_str("b ");
            s.push_str(b);
            s.push('\n');
        }
        for t in self.tasks() {
            let ask = match t.ask {
                Ask::Take => "take",
                Ask::Reach => "reach",
                Ask::All => "all",
                Ask::Talk => "talk",
            };
            s.push_str(&format!("t {ask} {} {}\n", t.done as u8, t.name));
        }
        s
    }

    /// How many things of `kind` are drawn: shown and not taken.
    pub fn drawn(&self, kind: Kind) -> usize {
        self.things
            .iter()
            .filter(|t| t.kind == kind && t.shown && !t.taken)
            .count()
    }

    /// The matrix of each thing of `kind` drawn: things turn and bob like gems; places stand as a
    /// tall glowing post.
    pub fn instances(&self, kind: Kind, out: &mut Vec<f32>) {
        for (i, t) in self.things.iter().enumerate() {
            if t.kind != kind || !t.shown || t.taken || t.looked {
                continue;
            }
            let m = match kind {
                Kind::Item => {
                    let c = self.clock + i as f32 * 0.7;
                    Mat4::from_scale_rotation_translation(
                        Vec3::splat(0.55),
                        Quat::from_rotation_y(c * 1.5)
                            * Quat::from_rotation_x(std::f32::consts::FRAC_PI_4),
                        t.at + Vec3::Y * (1.0 + 0.15 * (c * 2.0).sin()),
                    )
                }
                Kind::Zone => Mat4::from_scale_rotation_translation(
                    Vec3::new(0.7, 7.0, 0.7),
                    Quat::from_rotation_y(self.clock * 0.8),
                    t.at + Vec3::Y * 3.5,
                ),
            };
            out.extend(m.to_cols_array());
        }
    }

    /// Thing `name` is drawn as a model reaching `radius` metres out from its middle (along the
    /// ground, as made): it is taken or reached from its edge.
    pub fn look(&mut self, name: &str, radius: f32) {
        for t in self.things.iter_mut().filter(|t| t.name == name) {
            t.looked = true;
            let r = match t.kind {
                Kind::Item => radius * ITEM_SIZE,
                Kind::Zone => radius,
            };
            t.near = NEAR.max(r + 1.0);
        }
    }

    /// Where thing `i` drawn as its own model goes, if it is shown and not taken: a thing to take
    /// turns slowly and bobs over the ground; a place stands still.
    pub fn model_at(&self, i: usize) -> Option<Mat4> {
        let t = self.things.get(i)?;
        if !t.shown || t.taken {
            return None;
        }
        Some(match t.kind {
            Kind::Item => {
                let c = self.clock + i as f32 * 0.7;
                // A little larger than life, to be seen from afar.
                Mat4::from_scale_rotation_translation(
                    Vec3::splat(ITEM_SIZE),
                    Quat::from_rotation_y(c * 1.2),
                    t.at + Vec3::Y * (0.3 + 0.12 * (c * 2.0).sin()),
                )
            }
            Kind::Zone => Mat4::from_translation(t.at),
        })
    }

    /// Whether a place has done all it does: every rule that waits for reaching it has happened,
    /// so the arrow goes on to what is left.
    fn done_with(&self, t: &Thing) -> bool {
        fn waits(w: &When, name: &str) -> bool {
            match w {
                When::Reached(n) => n == name,
                When::Both(all) => all.iter().any(|w| waits(w, name)),
                _ => false,
            }
        }
        let mut of = self
            .rules
            .iter()
            .filter(|r| waits(&r.when, &t.name))
            .peekable();
        of.peek().is_some() && of.all(|r| r.fired)
    }

    /// The nearest thing shown and not taken: how far and which way from where the camera looks
    /// (as `rules::Game::nearest`).
    pub fn nearest(&self, me: Vec3, look: Vec3) -> Option<(f32, f32)> {
        let t = self
            .things
            .iter()
            .filter(|t| t.shown && !t.taken && !t.met && !self.done_with(t))
            .min_by(|a, b| {
                a.at.distance_squared(me)
                    .total_cmp(&b.at.distance_squared(me))
            })?;
        let to = Vec3::new(t.at.x - me.x, 0.0, t.at.z - me.z);
        let look = Vec3::new(look.x, 0.0, look.z).normalize_or(Vec3::Z);
        let right = Vec3::new(-look.z, 0.0, look.x);
        Some((to.length(), to.dot(right).atan2(to.dot(look))))
    }
}

/// Does a rule's actions: numbers change at once (so the rules after it see them), lines are
/// filled in, and everything after a `wait` is put off.
fn run(
    then: &[Do],
    clock: f32,
    numbers: &mut [(String, f32)],
    later: &mut Vec<(f32, Vec<Do>)>,
    out: &mut Vec<Do>,
    code: &mut Code,
) {
    for (i, d) in then.iter().enumerate() {
        match d {
            Do::Code(k) => code.run(Some(*k), numbers, out),
            Do::Number(n, add, v) => {
                if let Some(k) = numbers.iter_mut().find(|k| k.0 == *n) {
                    k.1 = if *add { k.1 + v } else { *v };
                }
            }
            Do::Say(t) => out.push(Do::Say(fill(t, numbers))),
            Do::Ask(q, a) => {
                // Not answered yet.
                if let Some(k) = numbers.iter_mut().find(|k| k.0 == ANSWER) {
                    k.1 = 0.0;
                }
                out.push(Do::Ask(fill(q, numbers), a.clone()));
            }
            Do::Wait(s) => {
                if i + 1 < then.len() {
                    later.push((clock + s, then[i + 1..].to_vec()));
                }
                return;
            }
            d => out.push(d.clone()),
        }
    }
}

/// What the game's code sees while the rules run: the code itself, the things, where the
/// character is, what it carries.
struct Code<'a> {
    prog: &'a mut Option<crate::code::Program>,
    things: &'a [Thing],
    me: Vec3,
    bag: &'a [String],
    clock: f32,
    keys: &'a [String],
    screen: &'a mut Vec<(String, String)>,
    walkers: &'a [[f32; 3]],
    props: &'a [[f32; 3]],
    log: &'a mut Vec<String>,
    actions: &'a [String],
}

impl Code<'_> {
    fn host<'b>(&'b mut self, numbers: &'b mut [(String, f32)]) -> Engine<'b> {
        Engine {
            numbers,
            out: Vec::new(),
            things: self.things,
            me: self.me,
            bag: self.bag,
            clock: self.clock,
            keys: self.keys,
            screen: self.screen,
            walkers: self.walkers,
            props: self.props,
            log: self.log,
            actions: self.actions,
        }
    }

    /// The `sonra` blocks due after `dt` more seconds.
    fn wait(&mut self, dt: f32, numbers: &mut [(String, f32)], out: &mut Vec<Do>) {
        let Some(mut p) = self.prog.take() else {
            return;
        };
        let mut host = self.host(numbers);
        let r = p.wait(f64::from(dt), &mut host);
        out.append(&mut host.out);
        *self.prog = Some(p);
        if let Err(e) = r {
            out.push(Do::Say(format!("⚠ {e}")));
        }
    }

    /// Runs the code's start (`None`, once) or an event; what goes wrong is said on the screen.
    fn run(&mut self, event: Option<usize>, numbers: &mut [(String, f32)], out: &mut Vec<Do>) {
        let Some(mut p) = self.prog.take() else {
            return;
        };
        if event.is_none() && p.started {
            *self.prog = Some(p);
            return;
        }
        let mut host = self.host(numbers);
        let r = match event {
            Some(k) => p.event(k, &mut host),
            None => p.start(&mut host),
        };
        out.append(&mut host.out);
        *self.prog = Some(p);
        if let Err(e) = r {
            out.push(Do::Say(format!("⚠ {e}")));
        }
    }
}

/// The game's own functions in the code, by every name they go by (the first is the English one).
pub const GAME_CALLS: &[&[&str]] = &[
    &["say", "söyle", "скажи"],
    &["win", "kazan", "перемога"],
    &["lose", "kaybet", "поразка"],
    &["show", "göster", "показати"],
    &["hide", "gizle", "сховати"],
    &["lives", "can", "життя"],
    &["time", "süre", "час"],
    &["chasers", "kovalayan", "переслідувачі"],
    &["explode", "patlat", "підірвати"],
    &["play", "çal", "звук"],
    &["distance", "uzaklık", "відстань"],
    &["clock", "zaman", "годинник"],
    &["has", "çantada", "у_сумці"],
    &["shown", "görünür", "видно"],
    &["screen", "ekran", "екран"],
    &["key", "tuş", "клавіша"],
    &["position", "konum", "місце"],
    &["me", "konumum", "я"],
    &["move", "taşı", "перемістити"],
    &["make", "yarat", "створити"],
    &["teleport", "ışınla", "телепорт"],
    &["items", "eşyalar", "предмети"],
    &["places", "yerler", "місця"],
    &["walkers", "yayalar", "перехожі"],
    &["walker", "yaya", "перехожий"],
    &["nearest_walker", "en_yakın_yaya", "найближчий"],
    &["send", "yürüt", "відправити"],
    &["print", "yaz", "друк"],
    &["stop", "dur", "стоп"],
    &["act", "hareket", "дія"],
    &["acts", "hareketler", "дії"],
    &["animate", "oynat", "анімувати"],
    &["pause", "durdur", "призупинити"],
    &["ball", "top", "мяч"],
    &["crate", "kasa", "ящик"],
    &["door", "menteşe", "двері"],
    &["chain", "zincir", "ланцюг"],
    &["props", "nesneler", "речі"],
    &["push", "it", "штовхнути"],
];

struct Engine<'a> {
    numbers: &'a mut [(String, f32)],
    out: Vec<Do>,
    things: &'a [Thing],
    me: Vec3,
    bag: &'a [String],
    clock: f32,
    keys: &'a [String],
    screen: &'a mut Vec<(String, String)>,
    walkers: &'a [[f32; 3]],
    props: &'a [[f32; 3]],
    log: &'a mut Vec<String>,
    actions: &'a [String],
}

/// The numbers of a place given to the code's functions: as numbers, or as one list.
fn nums(args: &[crate::code::Value]) -> Vec<f64> {
    use crate::code::Value;
    let each = match args {
        [Value::List(l), ..] => &l[..],
        rest => rest,
    };
    each.iter()
        .filter_map(|v| {
            if let Value::Num(n) = v {
                Some(*n)
            } else {
                None
            }
        })
        .collect()
}

/// A place as the code has it: [x, y, z], to the centimetre.
fn place_value(p: Vec3) -> crate::code::Value {
    use crate::code::Value;
    Value::List(
        p.to_array()
            .iter()
            .map(|v| Value::Num((f64::from(*v) * 100.0).round() / 100.0))
            .collect(),
    )
}

impl crate::code::Host for Engine<'_> {
    fn get(&mut self, name: &str) -> Option<crate::code::Value> {
        self.numbers
            .iter()
            .find(|k| k.0 == name)
            .map(|k| crate::code::Value::Num(f64::from(k.1)))
    }

    fn set(&mut self, name: &str, v: &crate::code::Value) -> bool {
        match (self.numbers.iter_mut().find(|k| k.0 == name), v) {
            (Some(k), crate::code::Value::Num(x)) => {
                k.1 = *x as f32;
                true
            }
            _ => false,
        }
    }

    fn call(
        &mut self,
        name: &str,
        args: &[crate::code::Value],
    ) -> Option<Result<crate::code::Value, String>> {
        use crate::code::Value;
        let what = GAME_CALLS.iter().find(|n| n.contains(&name))?[0];
        let text = |k: usize| args.get(k).map(Value::shown).unwrap_or_default();
        let num = |k: usize| match args.get(k) {
            Some(Value::Num(n)) => Ok(*n),
            _ => Err(format!("{name}: bir sayı ister")),
        };
        let thing = |n: &str| self.things.iter().find(|t| t.name == n);
        let named = |r: Result<Do, String>| Some(r.map(|d| (d, Value::None)));
        let r = match what {
            "say" => named(Ok(Do::Say(fill(
                &args.iter().map(Value::shown).collect::<Vec<_>>().join(" "),
                self.numbers,
            )))),
            "win" => named(Ok(Do::Win)),
            "lose" => named(Ok(Do::Lose)),
            "show" => named(Ok(Do::Show(text(0)))),
            "hide" => named(Ok(Do::Hide(text(0)))),
            "explode" => named(Ok(Do::Explode(text(0)))),
            "play" => named(Ok(Do::Play(text(0)))),
            "lives" => named(num(0).map(|n| Do::Lives(n as i32))),
            "time" => named(num(0).map(|n| Do::Time(n as f32))),
            "chasers" => named(num(0).map(|n| Do::Chasers(n as i32))),
            "distance" => {
                return Some(Ok(thing(&text(0)).map_or(Value::None, |t| {
                    let d = Vec3::new(t.at.x - self.me.x, 0.0, t.at.z - self.me.z).length();
                    Value::Num((f64::from(d) * 100.0).round() / 100.0)
                })));
            }
            "clock" => return Some(Ok(Value::Num(f64::from(self.clock)))),
            "key" => return Some(Ok(Value::Bool(self.keys.contains(&key_name(&text(0)))))),
            "position" => {
                return Some(Ok(
                    thing(&text(0)).map_or(Value::None, |t| place_value(t.at))
                ));
            }
            "me" => return Some(Ok(place_value(self.me))),
            "move" => {
                let to = match nums(&args[1.min(args.len())..])[..] {
                    [x, y, z] => Vec3::new(x as f32, y as f32, z as f32),
                    [x, z] => Vec3::new(x as f32, 0.0, z as f32),
                    _ => return Some(Err(format!("{name}(ad, x, y, z)"))),
                };
                if thing(&text(0)).is_none() {
                    return Some(Err(format!("{name}: {} diye bir şey yok", text(0))));
                }
                named(Ok(Do::Move(text(0), to)))
            }
            "make" => {
                let n = text(0);
                if n.split_whitespace().count() != 1 {
                    return Some(Err(format!("{name}: tek kelimelik bir ad")));
                }
                let kind = match text(1).to_lowercase().as_str() {
                    "item" | "eşya" | "предмет" => Kind::Item,
                    "zone" | "place" | "yer" | "місце" => Kind::Zone,
                    k => return Some(Err(format!("{name}: \"eşya\" ya da \"yer\", {k:?} değil"))),
                };
                let to = match nums(&args[2.min(args.len())..])[..] {
                    [x, y, z] => Vec3::new(x as f32, y as f32, z as f32),
                    [x, z] => Vec3::new(x as f32, 0.0, z as f32),
                    _ => return Some(Err(format!("{name}(ad, tür, x, y, z)"))),
                };
                named(Ok(Do::Make(n, kind, to)))
            }
            "ball" | "crate" | "door" | "chain" => {
                let at = |x: f64, y: Option<f64>, z: f64| {
                    Vec3::new(x as f32, y.map_or(self.me.y, |y| y as f32), z as f32)
                };
                let kind = prop_kind(what).unwrap_or(crate::built::Kind::Ball);
                let (a, to) = match (what, &nums(args)[..]) {
                    ("door", [x, z, bx, bz]) => (at(*x, None, *z), [*bx as f32, *bz as f32]),
                    (_, [x, y, z]) => (at(*x, Some(*y), *z), [*x as f32 + DOOR_WIDE, *z as f32]),
                    (_, [x, z]) => (at(*x, None, *z), [*x as f32 + DOOR_WIDE, *z as f32]),
                    ("door", _) => {
                        return Some(Err(format!("{name}(x, z) ya da {name}(x, z, x2, z2)")));
                    }
                    _ => return Some(Err(format!("{name}(x, z)"))),
                };
                named(Ok(Do::Prop(PropAsk {
                    kind,
                    at: a,
                    to,
                    far: None,
                })))
            }
            "props" => {
                return Some(Ok(Value::List(
                    self.props
                        .iter()
                        .map(|p| place_value(Vec3::from(*p)))
                        .collect(),
                )));
            }
            "push" => match nums(args)[..] {
                [k, vx, vz] if k >= 1.0 => {
                    named(Ok(Do::Push(k as usize - 1, [vx as f32, vz as f32])))
                }
                _ => return Some(Err(format!("{name}(sıra, hız_x, hız_z): sıra 1'den"))),
            },
            "teleport" => match nums(args)[..] {
                [x, y, z] => named(Ok(Do::Teleport(Vec3::new(x as f32, y as f32, z as f32)))),
                [x, z] => named(Ok(Do::Teleport(Vec3::new(x as f32, self.me.y, z as f32)))),
                _ => return Some(Err(format!("{name}(x, y, z)"))),
            },
            "walkers" => {
                return Some(Ok(Value::List(
                    self.walkers
                        .iter()
                        .map(|w| place_value(Vec3::from(*w)))
                        .collect(),
                )));
            }
            "walker" => {
                let k = num(0).unwrap_or(0.0) as usize;
                return Some(Ok(k
                    .checked_sub(1)
                    .and_then(|i| self.walkers.get(i))
                    .map_or(Value::None, |w| place_value(Vec3::from(*w)))));
            }
            "nearest_walker" => {
                let me = self.me;
                let near = self.walkers.iter().enumerate().min_by(|a, b| {
                    let d = |w: &[f32; 3]| (w[0] - me.x).hypot(w[2] - me.z);
                    d(a.1).total_cmp(&d(b.1))
                });
                return Some(Ok(
                    near.map_or(Value::None, |(i, _)| Value::Num((i + 1) as f64))
                ));
            }
            "send" => {
                let k = match num(0) {
                    Ok(k) if k >= 1.0 && (k as usize) <= self.walkers.len() => k as usize - 1,
                    _ => {
                        return Some(Err(format!(
                            "{name}: 1 ile {} arası bir yaya",
                            self.walkers.len()
                        )));
                    }
                };
                match nums(&args[1.min(args.len())..])[..] {
                    [x, z] | [x, _, z] => named(Ok(Do::Send(k, [x as f32, z as f32]))),
                    _ => return Some(Err(format!("{name}(yaya, x, z)"))),
                }
            }
            "print" => {
                let line = args.iter().map(Value::shown).collect::<Vec<_>>().join(" ");
                self.log.push(format!("{:.1} sn: {line}", self.clock));
                if self.log.len() > LOG {
                    self.log.remove(0);
                }
                return Some(Ok(Value::None));
            }
            "stop" => named(Ok(Do::Stop(num(0).unwrap_or(0.0) as usize))),
            "act" => {
                let n = text(0);
                if !self.actions.contains(&n) {
                    return Some(Err(format!(
                        "{name}: karakterin \"{n}\" diye bir hareketi yok ({})",
                        self.actions.join(", ")
                    )));
                }
                named(Ok(Do::Act(n)))
            }
            "animate" | "pause" => {
                let n = text(0);
                if thing(&n).is_none() {
                    return Some(Err(format!("{name}: {n} diye bir şey yok")));
                }
                named(Ok(Do::Animate(n, what == "animate")))
            }
            "acts" => {
                return Some(Ok(Value::List(
                    self.actions
                        .iter()
                        .map(|a| Value::Text(a.clone()))
                        .collect(),
                )));
            }
            "items" | "places" => {
                let kind = if what == "items" {
                    Kind::Item
                } else {
                    Kind::Zone
                };
                return Some(Ok(Value::List(
                    self.things
                        .iter()
                        .filter(|t| t.kind == kind && t.shown && !t.taken)
                        .map(|t| Value::Text(t.name.clone()))
                        .collect(),
                )));
            }
            "screen" => {
                let label = text(0);
                self.screen.retain(|l| l.0 != label);
                if args.len() > 1 {
                    let v = args[1..]
                        .iter()
                        .map(Value::shown)
                        .collect::<Vec<_>>()
                        .join(" ");
                    self.screen.push((label, v));
                }
                return Some(Ok(Value::None));
            }
            "has" => return Some(Ok(Value::Bool(self.bag.contains(&text(0))))),
            "shown" => {
                return Some(Ok(Value::Bool(
                    thing(&text(0)).is_some_and(|t| t.shown && !t.taken),
                )));
            }
            _ => None,
        }?;
        Some(r.map(|(d, v)| {
            self.out.push(d);
            v
        }))
    }
}

/// What happened this step, for the rules to read.
struct Ctx<'a> {
    took: &'a [String],
    reached: &'a [String],
    all: bool,
    caught: bool,
    clock: f32,
    knocked: u32,
    knocked_now: u32,
    /// Keys gone down this step.
    pressed: &'a [String],
    /// Gems taken in all, and just now.
    gathered: u32,
    gathered_now: u32,
}

/// How many times `w` happens this step: 0 or 1, more for each walker knocked down just now.
fn times(w: &When, c: &Ctx, numbers: &[(String, f32)], next: f32) -> u32 {
    let n = |name: &str| numbers.iter().find(|k| k.0 == name).map_or(0.0, |k| k.1);
    match w {
        When::Took(t) => c.took.contains(t) as u32,
        When::Reached(t) => c.reached.contains(t) as u32,
        When::All => c.all as u32,
        When::Caught => c.caught as u32,
        When::After(s) => (c.clock >= *s) as u32,
        When::Knocked(k) => (c.knocked >= *k) as u32,
        When::Every(p) => (c.clock >= next.max(*p)) as u32,
        When::EachKnock => c.knocked_now,
        When::Gathered(k) => (c.gathered >= *k) as u32,
        When::EachGem => c.gathered_now,
        When::Key(k) => c.pressed.contains(k) as u32,
        When::Count(name, cmp, v) => cmp.holds(n(name), *v) as u32,
        When::Both(all) => all
            .iter()
            .map(|w| times(w, c, numbers, next))
            .min()
            .unwrap_or(0),
    }
}

/// The period of an `every N` in `w`, if there is one.
fn every_of(w: &When) -> Option<f32> {
    match w {
        When::Every(p) => Some(*p),
        When::Both(all) => all.iter().find_map(every_of),
        _ => None,
    }
}

/// `text` with each `{name}` of a number written in (whole numbers without a point).
fn fill(text: &str, numbers: &[(String, f32)]) -> String {
    let mut out = text.to_string();
    for (k, v) in numbers {
        let v = if v.fract() == 0.0 {
            format!("{}", *v as i64)
        } else {
            format!("{v:.1}")
        };
        out = out.replace(&format!("{{{k}}}"), &v);
    }
    out
}

/// Does what the rules said to the balls, crates, doors and chains: those asked for by the game's
/// lines (once placed) and by its code are put down, and the code's pushes given. Gives how many
/// were put down.
pub fn apply_props(sc: &mut Script, props: &mut crate::props::Props, todo: &[Do]) -> usize {
    let mut put = 0;
    for a in sc.take_props() {
        put += props.add(&a.piece()) as usize;
    }
    for d in todo {
        match d {
            Do::Prop(a) => put += props.add(&a.piece()) as usize,
            Do::Push(i, v) => {
                if let Some(p) = props.all.get_mut(*i) {
                    p.vel += Vec3::new(v[0], 0.0, v[1]).clamp_length_max(30.0);
                }
            }
            _ => {}
        }
    }
    put
}

/// Does what the rules said, to the game and the walkers (showing and hiding are done already).
/// Gives what to say on the screen.
pub fn apply(
    game: &mut crate::rules::Game,
    walkers: &mut crate::Walkers,
    todo: &[Do],
) -> Vec<String> {
    let mut said = Vec::new();
    for d in todo {
        match d {
            Do::Win => game.end(true),
            Do::Lose => game.end(false),
            Do::Lives(n) => {
                let now = game.lives.unwrap_or(0) as i32;
                game.lives = Some((now + n).max(0) as u32);
            }
            Do::Time(t) => game.time = Some((game.time.unwrap_or(0.0) + t).max(0.0)),
            Do::Say(t) => said.push(t.clone()),
            // The page shows a question with its answers to pick.
            Do::Ask(q, a) => said.push(format!("\u{2}ask {q}\u{1f}{}", a.join("\u{1f}"))),
            Do::Chasers(n) => walkers.add_chasers(*n),
            Do::Locked(at, need) => said.push(format!("\u{1}locked {at} {need}")),
            // The page plays the sound.
            Do::Play(n) => said.push(format!("\u{3}play {n}")),
            Do::Show(_)
            | Do::Hide(_)
            | Do::Explode(_)
            | Do::Number(..)
            | Do::Wait(_)
            | Do::Code(_)
            | Do::Move(..)
            | Do::Make(..)
            | Do::Teleport(_)
            | Do::Stop(_)
            | Do::Act(_)
            | Do::Animate(..)
            | Do::Prop(_)
            | Do::Push(..)
            | Do::Go(_)
            | Do::Night(_)
            | Do::Weather(..)
            | Do::Speed(_) => {}
            Do::Send(i, to) => {
                walkers.send(*i, *to);
            }
        }
    }
    said
}

/// Places for things on ground the character can reach from `start`, each about `metres` away
/// along the ground (as far as the ground goes if less), at least 15 m from each other.
pub fn places(g: &rr_nav::NavGrid, start: [f32; 2], metres: &[f32]) -> Vec<[f32; 3]> {
    let Some(s) = g.cell_of(start) else {
        return Vec::new();
    };
    let d = g.distances(s);
    let reach: Vec<usize> = (0..d.len()).filter(|&i| d[i].is_finite()).collect();
    let mut out: Vec<[f32; 3]> = Vec::new();
    for &want in metres {
        let best = reach
            .iter()
            .filter(|&&i| {
                let c = g.centre(i);
                out.iter().all(|q| (q[0] - c[0]).hypot(q[2] - c[1]) > 15.0)
            })
            .min_by(|&&a, &&b| (d[a] - want).abs().total_cmp(&(d[b] - want).abs()));
        if let Some(&i) = best {
            let c = g.centre(i);
            out.push([c[0], g.heights[i], c[1]]);
        }
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    const KEY_AND_DOOR: &str = "
        thing anahtar item 10 0 0 shown
        thing kapı zone 0 0 20 hidden
        rule took anahtar => show kapı; say Kapı açıldı!; kovalayan +4
        rule ulaştı kapı => kazan
        rule after 5 => söyle Acele et
        rule yakalandı => can -1
    ";

    #[test]
    fn the_games_own_code_runs_with_the_rules() {
        let text = "
            thing anahtar item 10 0 0 shown
            thing elmas item 0 0 30 shown
            thing kapı zone 0 0 20 hidden
            rule puan >= 30 => söyle Otuz!
            kod
            altın = 0
            fonk değer(ad) {
                eğer ad == \"elmas\" { dön 20 }
                dön 5
            }
            söyle(\"Başla\")
            olay aldı anahtar {
                altın += değer(\"anahtar\")
                puan += 10
                eğer çantada(\"anahtar\") { göster(\"kapı\") }
                söyle(\"Kapıya\", uzaklık(\"kapı\"), \"m, puan {puan}\")
            }
            olay aldı elmas { puan = puan + değer(\"elmas\") }
            olay her 2 { sayaç = 1 }
            olay ulaştı kapı ve puan >= 30 { kazan() }
        ";
        let mut s = Script::parse(text).unwrap();
        // The code's events are rules like the others, and the number they name is the rules'.
        assert_eq!(s.rules.len(), 5);
        assert_eq!(s.numbers, [("puan".to_string(), 0.0)]);
        let seen = Seen::default();
        let mut out = Vec::new();
        s.step(0.5, Vec3::new(0.0, 0.0, -5.0), &seen, &mut out);
        assert_eq!(out, [Do::Say("Başla".into())]);
        // The key: gold, points, the door shown, its distance said.
        s.step(0.5, Vec3::new(10.0, 0.0, 0.5), &seen, &mut out);
        assert_eq!(
            out,
            [
                Do::Show("kapı".into()),
                Do::Say("Kapıya 21.91 m, puan 10".into())
            ]
        );
        assert_eq!(s.drawn(Kind::Zone), 1);
        // Every 2 seconds: a name of the code's own, kept by it and not shown.
        s.step(1.0, Vec3::new(10.0, 0.0, 0.5), &seen, &mut out);
        assert!(out.is_empty());
        assert!(
            s.code
                .as_ref()
                .unwrap()
                .globals
                .iter()
                .any(|g| g.0 == "sayaç")
        );
        // The door with too few points does nothing; the diamond's points make the rule say so.
        s.step(0.5, Vec3::new(0.0, 0.0, 19.5), &seen, &mut out);
        assert!(!out.contains(&Do::Win));
        s.step(0.5, Vec3::new(0.0, 0.0, 29.5), &seen, &mut out);
        // (The rule is before the event in the list, so it sees the points the step after.)
        s.step(0.1, Vec3::new(0.0, 0.0, 29.5), &seen, &mut out);
        assert_eq!(out, [Do::Say("Otuz!".into())]);
        // Kept and read back, mid-game.
        let lines = s.save_lines();
        let mut again = Script::parse(text).unwrap();
        for l in &lines {
            again.load_line(l).unwrap();
        }
        assert_eq!(again.code, s.code);
        s.step(0.5, Vec3::new(0.0, 0.0, 19.5), &seen, &mut out);
        assert_eq!(out, [Do::Win]);
        // What is wrong in the code says its line in the rules.
        // What is wrong in the code says its line, counted from the code's first.
        let e = Script::parse("rule after 1 => kazan\nkod\nx = 1\nx = (1 +").unwrap_err();
        assert!(e.contains("satır 2"), "{e}");
        let e = Script::parse("kod\nolay bilinmez şey { }").unwrap_err();
        assert!(e.contains("satır 1"), "{e}");
    }

    #[test]
    fn code_reads_keys_moves_things_waits_and_writes_on_the_screen() {
        let text = "
            thing kutu zone 0 0 10 shown
            kod
            basış = 0
            ekran(\"Basış\", basış)
            olay tuş e {
                basış += 1
                ekran(\"Basış\", basış)
                k = konum(\"kutu\")
                taşı(\"kutu\", k[1] + 5, 0, k[3])
                sonra 1 { söyle(\"Bir saniye sonra\", konumum()) }
            }
            olay her 1 { eğer tuş(\"boşluk\") { söyle(\"zıpla\") } }
        ";
        let mut s = Script::parse(text).unwrap();
        let mut out = Vec::new();
        let keys = |k: &[&str]| Seen {
            keys: k.iter().map(|k| k.to_string()).collect(),
            ..Seen::default()
        };
        s.step(0.1, Vec3::ZERO, &keys(&[]), &mut out);
        assert!(s.board().contains("v Basış 0"));
        // "e" goes down: once, however long it is held.
        s.step(0.1, Vec3::ZERO, &keys(&["e"]), &mut out);
        s.step(0.1, Vec3::ZERO, &keys(&["e"]), &mut out);
        assert!(s.board().contains("v Basış 1"));
        assert!(
            s.nearest(Vec3::ZERO, Vec3::Z).unwrap().0 > 11.0,
            "the box moved 5 m"
        );
        s.step(0.1, Vec3::ZERO, &keys(&[]), &mut out);
        s.step(0.1, Vec3::ZERO, &keys(&["e"]), &mut out);
        assert!(s.board().contains("v Basış 2"));
        // A second later: said where the character is; the space bar read every second.
        s.step(0.9, Vec3::new(1.0, 0.0, 2.0), &keys(&["space"]), &mut out);
        assert_eq!(
            out,
            [
                Do::Say("Bir saniye sonra [1, 0, 2]".into()),
                Do::Say("zıpla".into())
            ]
        );
        // Kept and read back: the lines on the screen, where things are.
        let lines = s.save_lines();
        let mut again = Script::parse(text).unwrap();
        for l in &lines {
            again.load_line(l).unwrap();
        }
        assert_eq!(again.board(), s.board());
        assert_eq!(again.things[0].at, Vec3::new(10.0, 0.0, 10.0));
        // Waiting is written with "sonra".
        let mut w = Script::parse("kod\nbekle(2)").unwrap();
        w.step(0.1, Vec3::ZERO, &Seen::default(), &mut out);
        assert!(matches!(&out[..], [Do::Say(e)] if e.contains("sonra 2")));
    }

    #[test]
    fn code_makes_things_lists_them_and_moves_the_character() {
        let text = "
            thing kapı zone 0 0 20 shown
            kod
            her i içinde aralık(3) {
                yarat(\"altın\" + i, \"eşya\", i * 10, 0, 5)
            }
            olay aldı altın2 {
                söyle(\"Kalan:\", uzunluk(eşyalar()), yerler())
                ışınla(0, 0, 19)
            }
            olay aldı altın3 { yarat(\"çıkış\", \"yer\", [50, 0, 50]) }
        ";
        let mut s = Script::parse(text).unwrap();
        // Room for what the code may make; nothing yet.
        assert_eq!(s.room(Kind::Item), MADE);
        let seen = Seen::default();
        let mut out = Vec::new();
        s.step(0.1, Vec3::new(-50.0, 0.0, -50.0), &seen, &mut out);
        assert_eq!(s.drawn(Kind::Item), 3);
        // Made things are taken like the others, and their events run.
        s.step(0.1, Vec3::new(20.0, 0.0, 5.0), &seen, &mut out);
        assert_eq!(
            out,
            [
                Do::Say("Kalan: 2 [\"kapı\"]".into()),
                Do::Teleport(Vec3::new(0.0, 0.0, 19.0))
            ]
        );
        s.step(0.1, Vec3::new(30.0, 0.0, 5.0), &seen, &mut out);
        assert_eq!(s.drawn(Kind::Zone), 2);
        // Kept and read back: the things made, then the rest.
        let lines = s.save_lines();
        let mut again = Script::parse(text).unwrap();
        for l in &lines {
            again.load_line(l).unwrap();
        }
        assert_eq!(again.things, s.things);
        assert_eq!(again.board(), s.board());
        // At most MADE things.
        let mut many =
            Script::parse("kod\nher i içinde aralık(100) { yarat(\"t\" + i, \"yer\", i, 0) }")
                .unwrap();
        many.step(0.1, Vec3::ZERO, &seen, &mut out);
        assert_eq!(many.things.len(), MADE);
    }

    #[test]
    fn code_sends_walkers_writes_a_log_and_stops_the_game() {
        let text = "
            kod
            olay her 1 {
                k = en_yakın_yaya()
                yaz(\"en yakın\", k, yaya(k))
                yürüt(k, 10, 20)
                eğer uzunluk(yayalar()) == 3 { dur() }
            }
        ";
        let mut s = Script::parse(text).unwrap();
        let seen = Seen {
            walkers: vec![[9.0, 0.0, 0.0], [1.0, 0.5, 1.0], [5.0, 0.0, 5.0]],
            ..Seen::default()
        };
        let mut out = Vec::new();
        assert!(s.code_view().is_some());
        assert!(s.code_view().is_none(), "nothing new");
        s.step(1.0, Vec3::ZERO, &seen, &mut out);
        assert_eq!(out, [Do::Send(1, [10.0, 20.0]), Do::Stop(5)]);
        let view = s.code_view().unwrap();
        assert!(view.contains("k = 2"), "{view}");
        assert!(view.contains("1.0 sn: en yakın 2 [1, 0.5, 1]"), "{view}");
        // A walker that is not there.
        let mut s = Script::parse("kod\nyürüt(4, 0, 0)").unwrap();
        s.step(1.0, Vec3::ZERO, &seen, &mut out);
        assert!(
            matches!(&out[..], [Do::Say(e)] if e.contains("1 ile 3")),
            "{out:?}"
        );
    }

    #[test]
    fn code_has_the_character_do_its_moves() {
        let mut s = Script::parse("kod\nolay tuş h { hareket(\"selam\") }\nolay tuş j { hareket(\"uç\") }\nyaz(hareketler())").unwrap();
        s.actions = vec!["savur".into(), "selam".into()];
        let key = |k: &str| Seen {
            keys: vec![k.to_string()],
            ..Seen::default()
        };
        let mut out = Vec::new();
        s.step(0.1, Vec3::ZERO, &key("h"), &mut out);
        assert_eq!(out, [Do::Act("selam".into())]);
        assert!(s.log[0].ends_with("[\"savur\", \"selam\"]"), "{:?}", s.log);
        s.step(0.1, Vec3::ZERO, &key("j"), &mut out);
        assert!(
            matches!(&out[..], [Do::Say(e)] if e.contains("savur, selam")),
            "{out:?}"
        );
    }

    #[test]
    fn code_starts_and_stops_a_things_motion() {
        let mut s = Script::parse("thing kapı zone 0 0 9 shown\nkod\nolay tuş o { oynat(\"kapı\") }\nolay tuş p { durdur(\"kapı\") }\nolay tuş q { oynat(\"pencere\") }").unwrap();
        let key = |k: &str| Seen {
            keys: vec![k.to_string()],
            ..Seen::default()
        };
        let mut out = Vec::new();
        s.step(0.1, Vec3::ZERO, &key("o"), &mut out);
        assert_eq!(out, [Do::Animate("kapı".into(), true)]);
        s.step(0.1, Vec3::ZERO, &key("p"), &mut out);
        assert_eq!(out, [Do::Animate("kapı".into(), false)]);
        s.step(0.1, Vec3::ZERO, &key("q"), &mut out);
        assert!(
            matches!(&out[..], [Do::Say(e)] if e.contains("pencere diye")),
            "{out:?}"
        );
    }

    #[test]
    fn a_rule_plays_a_sound_of_ones_own() {
        let s = Script::parse(
            "
            thing kapı zone 0 0 20 shown
            rule ulaştı kapı => çal gıcırtı; söyle Açıldı
            rule after 2 => play bell
            rule after 3 => звук дзвін
            ",
        )
        .unwrap();
        assert_eq!(
            s.rules[0].then,
            [Do::Play("gıcırtı".into()), Do::Say("Açıldı".into())]
        );
        assert_eq!(s.rules[1].then, [Do::Play("bell".into())]);
        assert_eq!(s.rules[2].then, [Do::Play("дзвін".into())]);
        // Which sound must be said.
        assert!(Script::parse("rule after 1 => çal").is_err());
    }

    #[test]
    fn a_rule_blows_a_thing_up_once_where_it_stands() {
        let mut s = Script::parse(
            "
            thing anahtar item 10 0 0 shown
            thing varil zone 3 0 7 shown
            rule took anahtar => patlat varil
            ",
        )
        .unwrap();
        assert_eq!(s.rules[0].then, [Do::Explode("varil".into())]);
        let mut out = Vec::new();
        s.step(0.1, Vec3::new(10.0, 0.0, 0.0), &Seen::default(), &mut out);
        assert!(out.contains(&Do::Explode("varil".into())));
        assert_eq!(s.blasts(), [Vec3::new(3.0, 0.0, 7.0)]);
        assert!(!s.things[1].shown);
        // Asked again, nothing more: it went up once.
        assert!(s.blasts().is_empty());
        assert!(Script::parse("rule after 1 => explode yok").is_err());
        assert_eq!(
            Script::parse("thing v zone 0 0 0 shown\nrule after 1 => підірвати v")
                .unwrap()
                .rules[0]
                .then,
            [Do::Explode("v".into())]
        );
    }

    #[test]
    fn reads_things_and_rules_in_either_language() {
        let s = Script::parse(KEY_AND_DOOR).unwrap();
        assert_eq!(s.things.len(), 2);
        assert_eq!(s.rules.len(), 4);
        assert_eq!(
            s.rules[0].then,
            [
                Do::Show("kapı".into()),
                Do::Say("Kapı açıldı!".into()),
                Do::Chasers(4)
            ]
        );
        assert_eq!(s.rules[1].when, When::Reached("kapı".into()));
        // Mistakes are said plainly.
        let e = Script::parse("rule took altın => win").unwrap_err();
        assert!(e.contains("\"altın\""), "{e}");
        assert!(
            Script::parse("rule uç => win")
                .unwrap_err()
                .contains("unknown")
        );
        assert!(Script::parse("thing a item 1 2 => x").is_err());
    }

    #[test]
    fn the_key_opens_the_door() {
        let mut s = Script::parse(KEY_AND_DOOR).unwrap();
        let mut out = Vec::new();
        let seen = Seen::default();
        assert_eq!(s.drawn(Kind::Item), 1);
        assert_eq!(s.drawn(Kind::Zone), 0, "the door is hidden at first");
        // Walking to where the door will be does nothing yet.
        s.step(1.0, Vec3::new(0.0, 0.0, 20.0), &seen, &mut out);
        assert!(out.is_empty());
        // The key.
        s.step(1.0, Vec3::new(10.0, 0.0, 0.5), &seen, &mut out);
        assert_eq!(out.len(), 3);
        assert_eq!(s.drawn(Kind::Item), 0);
        assert_eq!(s.drawn(Kind::Zone), 1);
        // Taken once only.
        s.step(1.0, Vec3::new(10.0, 0.0, 0.5), &seen, &mut out);
        assert!(out.is_empty());
        // Five seconds in.
        s.step(2.0, Vec3::new(5.0, 0.0, 5.0), &seen, &mut out);
        assert_eq!(out, [Do::Say("Acele et".into())]);
        // Caught.
        s.step(
            0.1,
            Vec3::new(5.0, 0.0, 5.0),
            &Seen {
                caught: true,
                ..Seen::default()
            },
            &mut out,
        );
        assert_eq!(out, [Do::Lives(-1)]);
        // The arrow points at the door after the key.
        assert!(s.nearest(Vec3::ZERO, Vec3::Z).unwrap().0 > 19.0);
        // The door.
        s.step(0.1, Vec3::new(0.0, 0.0, 19.5), &seen, &mut out);
        assert_eq!(out, [Do::Win]);
        // Reached, and nothing else to do there: no longer pointed at.
        assert!(s.nearest(Vec3::ZERO, Vec3::Z).is_none());
    }

    #[test]
    fn things_told_without_a_place_are_placed_on_the_ground() {
        let mut s = Script::parse(
            "thing anahtar item @50 shown\nthing kapı zone @20 hidden\nrule ulaştı kapı => kazan",
        )
        .unwrap();
        assert_eq!(s.things[0].far, Some(50.0));
        let g = rr_nav::NavGrid {
            origin: [0.0, 0.0],
            cell: 1.0,
            w: 100,
            h: 3,
            max_step: 0.5,
            heights: vec![0.0; 300],
        };
        s.place(&g, [0.5, 1.5]);
        assert!((s.things[0].at.x - 50.5).abs() < 1.5 && s.things[0].far.is_none());
        assert!((s.things[1].at.x - 20.5).abs() < 1.5);
    }

    #[test]
    fn all_taken_and_knocked_down() {
        let mut s = Script::parse(
            "thing a item 5 0 0 shown\nthing b item -5 0 0 shown\nrule hepsi => win\nrule devirdi 3 => say Üç!",
        )
        .unwrap();
        let mut out = Vec::new();
        let hit = |n| Seen {
            knocked: n,
            ..Seen::default()
        };
        s.step(0.1, Vec3::new(5.0, 0.0, 0.0), &hit(2), &mut out);
        assert!(out.is_empty());
        s.step(0.1, Vec3::new(-5.0, 0.0, 0.0), &hit(1), &mut out);
        assert_eq!(out, [Do::Win, Do::Say("Üç!".into())]);
    }

    #[test]
    fn things_with_models_are_not_drawn_as_gems_or_posts() {
        let mut s = Script::parse(KEY_AND_DOOR).unwrap();
        s.look("anahtar", 0.2);
        // A tower 1.2 m across its middle is reached from 2.2 m.
        s.look("kapı", 1.2);
        assert!((s.things[1].near - 2.2).abs() < 1e-5);
        let mut out = Vec::new();
        s.instances(Kind::Item, &mut out);
        assert!(out.is_empty());
        assert!(s.model_at(0).is_some());
        assert!(s.model_at(1).is_none(), "the door is hidden at first");
        let mut todo = Vec::new();
        s.step(0.1, Vec3::new(10.0, 0.0, 0.0), &Seen::default(), &mut todo);
        assert!(s.model_at(0).is_none(), "taken");
        assert!(s.model_at(1).is_some(), "shown");
    }

    #[test]
    fn bag_and_tasks_follow_the_game() {
        let mut s = Script::parse(
            "thing anahtar item 10 0 0 shown\nthing kapı zone -10 0 0 hidden\n\
             rule took anahtar => show kapı; say Polis: Dur!\nrule reached kapı => win\nrule after 5 => say Acele",
        )
        .unwrap();
        // The door is hidden: only the key is asked for.
        assert_eq!(s.board(), "t take 0 anahtar\n");
        let mut todo = Vec::new();
        s.step(0.1, Vec3::new(10.0, 0.0, 0.0), &Seen::default(), &mut todo);
        assert_eq!(s.bag, ["anahtar"]);
        assert_eq!(s.board(), "b anahtar\nt take 1 anahtar\nt reach 0 kapı\n");
        let before = s.board();
        s.step(0.1, Vec3::new(0.0, 0.0, 0.0), &Seen::default(), &mut todo);
        assert_eq!(s.board(), before, "nothing changed");
        s.step(0.1, Vec3::new(-10.0, 0.0, 0.0), &Seen::default(), &mut todo);
        assert!(s.board().ends_with("t reach 1 kapı\n"));
    }

    #[test]
    fn a_door_needs_its_key_and_a_person_talks() {
        let mut s = Script::parse(
            "thing anahtar item 10 0 0 shown\nthing kapı zone -10 0 0 shown needs anahtar\n\
             thing bekçi zone 0 0 10 shown person\n\
             rule reached kapı => win\nrule reached bekçi => say Bekçi: Anahtar doğuda.",
        )
        .unwrap();
        assert!(s.things[2].person && s.things[1].needs.as_deref() == Some("anahtar"));
        assert_eq!(
            s.board(),
            "t take 0 anahtar\nt reach 0 kapı\nt talk 0 bekçi\n"
        );
        let mut todo = Vec::new();
        let at = |x, z| Vec3::new(x, 0.0, z);
        // At the door without the key: told once, not won.
        s.step(0.1, at(-10.0, 0.0), &Seen::default(), &mut todo);
        assert_eq!(todo, [Do::Locked("kapı".into(), "anahtar".into())]);
        s.step(0.1, at(-10.0, 0.0), &Seen::default(), &mut todo);
        assert!(todo.is_empty(), "told once while standing there");
        // Away and back: told again.
        s.step(0.1, at(0.0, 0.0), &Seen::default(), &mut todo);
        s.step(0.1, at(-10.0, 0.0), &Seen::default(), &mut todo);
        assert_eq!(todo.len(), 1);
        // The guard talks.
        s.step(0.1, at(0.0, 10.0), &Seen::default(), &mut todo);
        assert_eq!(todo, [Do::Say("Bekçi: Anahtar doğuda.".into())]);
        // With the key, the door lets you through.
        s.step(0.1, at(10.0, 0.0), &Seen::default(), &mut todo);
        s.step(0.1, at(-10.0, 0.0), &Seen::default(), &mut todo);
        assert_eq!(todo, [Do::Win]);
        assert!(Script::parse("thing kapı zone 0 0 0 shown needs yok").is_err());
    }

    #[test]
    fn numbers_joined_conditions_and_repeating_rules() {
        let mut s = Script::parse(
            "thing anahtar item 50 0 0 shown\n\
             rule her devirdi => puan +1; söyle Puan: {puan}\n\
             rule puan >= 3 ve aldı anahtar => kazan\n\
             rule puan >= 3 => söyle Şimdi anahtarı al\n\
             rule every 10 => kovalayan +2\n\
             rule after 1 => bonus = 5",
        )
        .unwrap();
        assert_eq!(s.numbers, [("puan".into(), 0.0), ("bonus".into(), 0.0)]);
        assert!(s.board().starts_with("v puan 0\nv bonus 0\n"));
        let mut out = Vec::new();
        let knock = |n| Seen {
            knocked: n,
            ..Seen::default()
        };
        // Two knocked down at once: counted twice.
        s.step(0.5, Vec3::ZERO, &knock(2), &mut out);
        assert_eq!(out, [Do::Say("Puan: 1".into()), Do::Say("Puan: 2".into())]);
        s.step(0.6, Vec3::ZERO, &knock(1), &mut out);
        assert_eq!(out[0], Do::Say("Puan: 3".into()));
        assert!(
            out.contains(&Do::Say("Şimdi anahtarı al".into())),
            "{out:?}"
        );
        assert!(!out.contains(&Do::Win), "no key yet");
        assert_eq!(s.numbers[1].1, 5.0, "after 1 s");
        // Every 10 s, again and again.
        s.step(9.0, Vec3::ZERO, &knock(0), &mut out);
        assert!(out.contains(&Do::Chasers(2)), "{out:?}");
        s.step(1.0, Vec3::ZERO, &knock(0), &mut out);
        assert!(!out.contains(&Do::Chasers(2)), "not again so soon");
        s.step(9.5, Vec3::ZERO, &knock(0), &mut out);
        assert!(out.contains(&Do::Chasers(2)), "again 10 s later");
        // Both at once: the key, with enough points.
        s.step(0.1, Vec3::new(50.0, 0.0, 0.0), &knock(0), &mut out);
        assert!(out.contains(&Do::Win), "{out:?}");
        // Words the rules use are not names of numbers; nonsense is an error, in three languages.
        assert!(Script::parse("rule kazan >= 3 => kazan").is_err());
        assert!(Script::parse("rule puan >= x => kazan").is_err());
        assert!(Script::parse("rule every 0 => kazan").is_err());
        assert!(Script::parse("rule ve puan > 1 => kazan").is_err());
        assert!(Script::parse("rule кожні 5 => рахунок +1").is_ok());
        assert!(Script::parse("rule every knocked => score +1\nrule score = 4 => win").is_ok());
    }

    #[test]
    fn waiting_puts_off_what_comes_after() {
        let mut s = Script::parse(
            "thing anahtar item 0 0 0 shown\nthing kapı zone 50 0 0 shown\n\
             rule aldı anahtar => söyle Koş!; bekle 5; gizle kapı; puan +1; bekle 2; söyle Geç kaldın",
        )
        .unwrap();
        let mut out = Vec::new();
        s.step(0.1, Vec3::ZERO, &Seen::default(), &mut out);
        assert_eq!(out, [Do::Say("Koş!".into())]);
        assert!(s.things[1].shown);
        s.step(4.0, Vec3::new(20.0, 0.0, 0.0), &Seen::default(), &mut out);
        assert!(out.is_empty() && s.things[1].shown, "not yet");
        s.step(1.0, Vec3::new(20.0, 0.0, 0.0), &Seen::default(), &mut out);
        assert!(!s.things[1].shown, "5 s later the door is gone");
        assert_eq!(s.numbers[0].1, 1.0);
        s.step(2.1, Vec3::new(20.0, 0.0, 0.0), &Seen::default(), &mut out);
        assert_eq!(out, [Do::Say("Geç kaldın".into())]);
        assert!(Script::parse("rule after 1 => wait -2; win").is_err());
        assert!(Script::parse("rule after 1 => чекати 3; перемога").is_ok());
    }

    #[test]
    fn a_question_and_its_answers() {
        let mut s = Script::parse(
            "thing bekçi zone 0 0 0 shown person\nthing kapı zone 50 0 0 hidden\n\
             rule ulaştı bekçi => sor Bekçi: Yardım eder misin? / Evet / Hayır\n\
             rule cevap = 1 => göster kapı\nrule cevap = 2 => kovalayan +3",
        )
        .unwrap();
        let mut out = Vec::new();
        s.step(0.1, Vec3::ZERO, &Seen::default(), &mut out);
        assert_eq!(
            out,
            [Do::Ask(
                "Bekçi: Yardım eder misin?".into(),
                vec!["Evet".into(), "Hayır".into()]
            )]
        );
        s.step(1.0, Vec3::new(20.0, 0.0, 0.0), &Seen::default(), &mut out);
        assert!(out.is_empty(), "nothing until it is answered");
        s.answer(1);
        s.step(0.1, Vec3::new(20.0, 0.0, 0.0), &Seen::default(), &mut out);
        assert!(s.things[1].shown, "Evet: the door shows");
        assert!(!out.contains(&Do::Chasers(3)));
        assert!(
            Script::parse("rule after 1 => sor Ne? / Tek").is_err(),
            "one answer"
        );
        assert!(Script::parse("rule after 1 => ask Why? / A / B / C / D / E").is_err());
        assert!(Script::parse("rule after 1 => запитати Так? / Так / Ні").is_ok());
    }

    #[test]
    fn all_counts_the_games_gems_too() {
        let mut s = Script::parse("rule hepsi => win").unwrap();
        let mut out = Vec::new();
        let gems = |done| Seen {
            gems: 2,
            gems_taken: done,
            ..Seen::default()
        };
        s.step(0.1, Vec3::ZERO, &gems(false), &mut out);
        assert!(out.is_empty());
        s.step(0.1, Vec3::ZERO, &gems(true), &mut out);
        assert_eq!(out, [Do::Win]);
        // Nothing to take at all: "all" never happens.
        let mut s = Script::parse("rule hepsi => win").unwrap();
        s.step(0.1, Vec3::ZERO, &Seen::default(), &mut out);
        assert!(out.is_empty());
    }

    #[test]
    fn things_are_placed_near_and_far_along_the_ground() {
        let g = rr_nav::NavGrid {
            origin: [0.0, 0.0],
            cell: 1.0,
            w: 200,
            h: 3,
            max_step: 0.5,
            heights: vec![0.0; 600],
        };
        let p = places(&g, [0.5, 1.5], &[30.0, 120.0, 500.0, 30.0]);
        assert_eq!(p.len(), 4);
        assert!((p[0][0] - 30.5).abs() < 1.5 && (p[1][0] - 120.5).abs() < 1.5);
        assert!(p[2][0] > 195.0, "as far as the ground goes");
        // Not on top of the first one.
        assert!((p[3][0] - p[0][0]).abs() >= 15.0);
    }

    #[test]
    fn props_from_lines_and_from_code() {
        use crate::built::Kind as B;
        let text = "
            prop ball @8
            prop chain 3 0 4
            kod
            top(1, 2)
            kasa(4, 0.5, 6)
            menteşe(0, 5, 1.2, 5)
            olay her 1 {
                ekran(\"n\", uzunluk(nesneler()))
                it(1, 2, 0)
            }
        ";
        let mut s = Script::parse(text).unwrap();
        // Not placed yet: the far one waits; the other comes once.
        let g = rr_nav::NavGrid {
            origin: [0.0, 0.0],
            cell: 1.0,
            w: 100,
            h: 3,
            max_step: 0.5,
            heights: vec![0.0; 300],
        };
        let mut props = crate::props::Props::default();
        let seen = Seen {
            props: vec![[1.0, 0.35, 2.0], [4.0, 0.9, 6.0]],
            ..Seen::default()
        };
        let mut out = Vec::new();
        s.step(0.1, Vec3::ZERO, &seen, &mut out);
        assert_eq!(apply_props(&mut s, &mut props, &out), 4);
        assert_eq!(props.chains.len(), 1);
        assert_eq!(props.all.len(), 2);
        assert!(props.all[0].ball && !props.all[1].ball);
        assert!((props.all[1].pos.y - (0.5 + crate::props::CRATE_H)).abs() < 1e-5);
        assert_eq!(props.doors.len(), 1);
        assert!((props.doors[0].width - 1.2).abs() < 1e-5);
        s.place(&g, [0.5, 1.5]);
        assert_eq!(apply_props(&mut s, &mut props, &[]), 1);
        assert!((props.all[2].pos.x - 8.5).abs() < 1.5 && props.all[2].ball);
        assert_eq!(apply_props(&mut s, &mut props, &[]), 0);
        // Every second the code counts them and pushes the first.
        out.clear();
        s.step(1.0, Vec3::ZERO, &seen, &mut out);
        assert!(out.contains(&Do::Push(0, [2.0, 0.0])), "{out:?}");
        apply_props(&mut s, &mut props, &out);
        assert_eq!(props.all[0].vel, Vec3::new(2.0, 0.0, 0.0));
        assert_eq!(s.screen, [("n".to_string(), "2".to_string())]);
        // The words in other languages, and bad lines.
        assert!(Script::parse("prop м'яч 1 0 1").is_ok());
        assert!(Script::parse("prop ball").is_err());
        assert!(Script::parse("prop araba @5").is_err());
        assert!(Script::parse("kod\nmenteşe(1)").is_ok());
        let mut bad = Script::parse("kod\nmenteşe(1)").unwrap();
        out.clear();
        bad.step(0.1, Vec3::ZERO, &seen, &mut out);
        assert!(
            !out.iter()
                .any(|d| matches!(d, Do::Prop(a) if a.kind == B::Door))
        );
    }

    #[test]
    fn a_levels_numbers_are_carried_on() {
        let mut one = Script::parse("thing a item 1 0 0 shown\nrule took a => puan +7").unwrap();
        let mut out = Vec::new();
        one.step(0.1, Vec3::new(1.0, 0.0, 0.0), &Seen::default(), &mut out);
        let carried = one.carry_out();
        assert_eq!(carried, [("puan".to_string(), 7.0)]);
        // The next level counts on from 7; one that never names it still shows it.
        let mut two = Script::parse("thing b item 1 0 0 shown\nrule took b => puan +3").unwrap();
        two.carry_in(&carried);
        two.step(0.1, Vec3::new(1.0, 0.0, 0.0), &Seen::default(), &mut out);
        assert_eq!(two.numbers, [("puan".to_string(), 10.0)]);
        let mut three = Script::parse("thing c zone 5 0 0 shown").unwrap();
        three.carry_in(&carried);
        assert!(three.board().contains("v puan 7"), "{}", three.board());
        // Nonsense is not carried.
        three.carry_in(&[("x".to_string(), f32::NAN)]);
        assert!(three.numbers.iter().all(|n| n.0 != "x"));
    }

    #[test]
    fn rules_wait_for_so_many_gems_and_for_each_one() {
        let mut s = Script::parse(
            "rule topladı 2 => söyle İki!\nrule her topladı => puan +1\nrule every gathered => lives +1",
        )
        .unwrap();
        let mut out = Vec::new();
        let mut step = |s: &mut Script, n: usize| {
            let seen = Seen {
                gems: 5,
                gathered: n,
                ..Seen::default()
            };
            s.step(0.1, Vec3::ZERO, &seen, &mut out);
            out.clone()
        };
        assert!(step(&mut s, 0).is_empty());
        assert_eq!(step(&mut s, 1), [Do::Lives(1)]);
        assert!(step(&mut s, 1).is_empty(), "each gem once");
        // Two at once count as two.
        assert_eq!(
            step(&mut s, 3),
            [Do::Say("İki!".into()), Do::Lives(1), Do::Lives(1)]
        );
        assert_eq!(s.numbers[0], ("puan".into(), 3.0));
        // Gone on with from a saved game: what was taken before is not new.
        let mut s = Script::parse("rule her topladı => puan +1").unwrap();
        step(&mut s, 4);
        assert_eq!(s.numbers[0].1, 0.0);
    }

    #[test]
    fn rules_put_the_character_at_a_thing_and_change_the_sky_and_its_speed() {
        let mut s = Script::parse(
            "thing kule zone 30.0 0.0 -40.0 shown\n\
             rule after 1 => gece; hava yağmur 0.9; hız +50\n\
             rule after 2 => ışınla kule; weather clear; day; speed -30\n\
             rule after 3 => ışınla yok",
        )
        .unwrap();
        let seen = Seen::default();
        let mut out = Vec::new();
        s.step(1.1, Vec3::ZERO, &seen, &mut out);
        assert_eq!(
            out,
            [
                Do::Night(true),
                Do::Weather("rain".into(), 0.9),
                Do::Speed(50.0)
            ]
        );
        s.step(1.0, Vec3::ZERO, &seen, &mut out);
        assert!(
            out.contains(&Do::Teleport(Vec3::new(30.0, 0.0, -40.0))),
            "{out:?}"
        );
        assert!(out.contains(&Do::Weather(String::new(), 0.0)) && out.contains(&Do::Night(false)));
        assert!(out.contains(&Do::Speed(-30.0)));
        // A thing that is not there: nowhere to go.
        s.step(1.0, Vec3::ZERO, &seen, &mut out);
        assert!(!out.iter().any(|d| matches!(d, Do::Teleport(_))), "{out:?}");
        // Told wrong: said so.
        assert!(Script::parse("rule after 1 => hava sis").is_err());
        assert!(Script::parse("rule after 1 => ışınla").is_err());
    }
}

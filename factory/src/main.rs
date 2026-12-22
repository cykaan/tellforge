// Copyright 2026 Kaan Aykol and the Tellforge contributors (github.com/cykaan/tellforge)
// SPDX-License-Identifier: Apache-2.0

//! `rr`: Tellforge's factory. Reads a recipe, runs Fl0wers (level), kımıltı and Sculta-TR
//! (moving models), and writes a folder that opens as the game in any browser.

mod app;
mod say;
use rr_play::lang::Lang;
use serde::Deserialize;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitCode};
use std::{env, fs};

const HELP: &str = "rr - Tellforge factory: build a game from a recipe

USAGE:
  rr check <recipe.toml>             check the recipe and say in plain words what it will build
  rr build <recipe.toml> -o <dir>    build the game into <dir> (open <dir>/index.html via any web server)
  rr serve <dir> [page]              serve <dir> to this computer's browser and open [page] in it

  --lang tr|en|uk    the language it speaks in (else RR_LANG, else the system's; Turkish if none)

BUILD OPTIONS:
  --player <dir>     the built player (default: players/thin/pkg, made by scripts/build-player.sh);
                     games with [physics] use the same path with -physics added
  --fl0wers <path>   Fl0wers program   (else env RR_FL0WERS, else `fl0wers` on PATH)
  --kimilti <path>   kımıltı program   (else env RR_KIMILTI, else one beside rr, else `kimilti` on PATH)
  --sculta <path>    Sculta-TR program (else env RR_SCULTA or SCULTA, else one beside rr, else what
                     kımıltı finds)

Exit codes: 0 ok, 1 recipe or tool error, 2 bad command line.";

#[derive(Deserialize, Debug)]
#[serde(deny_unknown_fields)]
struct Recipe {
    #[serde(alias = "ad", alias = "назва")]
    name: String,
    #[serde(alias = "harita", alias = "мапа")]
    map: Map,
    #[serde(default)]
    #[serde(alias = "kalabalik", alias = "kalabalık", alias = "натовп")]
    crowd: Vec<Crowd>,
    #[serde(default)]
    #[serde(alias = "kamera", alias = "камера")]
    camera: Camera,
    /// Someone to play as.
    #[serde(alias = "oyuncu", alias = "гравець")]
    player: Option<Player>,
    /// Only games with this part get the player built with physics.
    #[serde(alias = "fizik", alias = "фізика")]
    physics: Option<Physics>,
    #[serde(default)]
    #[serde(alias = "isik", alias = "ışık", alias = "світло")]
    light: Light,
    #[serde(default)]
    #[serde(alias = "ses", alias = "звук")]
    sound: Sound,
    #[serde(default)]
    #[serde(alias = "hava", alias = "погода")]
    weather: Weather,
    /// What the player has to do (needs a [player]).
    #[serde(alias = "gorev", alias = "görev", alias = "завдання")]
    goal: Option<Goal>,
    #[serde(default)]
    #[serde(alias = "trafik", alias = "трафік")]
    traffic: Traffic,
    /// Things of the game's own to take or reach (needs a [player]).
    #[serde(default)]
    #[serde(alias = "esya", alias = "eşya", alias = "річ")]
    thing: Vec<Thing>,
    /// "When this happens, do that" rules (see `rr_play::script`).
    #[serde(default)]
    #[serde(alias = "kural", alias = "правило")]
    rule: Vec<Rule>,
    /// Models for things by name (a Sculta-TR `.sculta`, a kımıltı `.kimilti` or a `.glb`): a
    /// thing of that name, placed by the recipe or told on the "anlat" page, is drawn as it.
    #[serde(default)]
    #[serde(alias = "gorunusler", alias = "görünüşler", alias = "вигляд")]
    looks: std::collections::BTreeMap<String, PathBuf>,
    /// Walking models for chasers by what they are ("zombi", "polis", "asker", "hayalet",
    /// "haydut"): chasers dressed as one (`chaser_look`, or told on the "anlat" page) walk in it.
    #[serde(default)]
    #[serde(alias = "vucutlar", alias = "vücutlar", alias = "тіла")]
    bodies: std::collections::BTreeMap<String, PathBuf>,
    /// Other characters the player may play as instead, by name ("tavşan", "köpek"): each a
    /// model with its own clips, as `[player]` has them.
    #[serde(default)]
    #[serde(alias = "karakterler", alias = "персонажі")]
    characters: std::collections::BTreeMap<String, Player>,
}

/// A thing of the game's own, placed by the factory.
#[derive(Deserialize, Debug)]
#[serde(deny_unknown_fields)]
struct Thing {
    /// Its name, as the rules call it (one word).
    #[serde(alias = "ad", alias = "назва")]
    name: String,
    /// "item" (eşya: taken when the character comes near, then gone) or "zone" (bölge: a place
    /// reached when it comes near).
    #[serde(default = "item")]
    #[serde(alias = "tur", alias = "tür", alias = "вид")]
    kind: String,
    /// How far from the start along the ground: "near" (yakın, 30 m), "middle" (orta, 80 m), "far"
    /// (uzak, 200 m, or as far as the ground goes), or metres as a number.
    #[serde(default = "middle")]
    #[serde(alias = "uzaklik", alias = "uzaklık", alias = "відстань")]
    at: toml::Value,
    /// Hidden at first (a rule can show it).
    #[serde(default)]
    #[serde(alias = "gizli", alias = "схована")]
    hidden: bool,
    /// What it looks like: a Sculta-TR, kımıltı or `.glb` model (else a gem or a glowing post).
    #[serde(alias = "модель")]
    model: Option<PathBuf>,
    /// A thing that must be in the bag first: a door that needs its key.
    #[serde(alias = "gerekli", alias = "ister", alias = "потрібно")]
    needs: Option<String>,
    /// For someone to talk to (kind "person"): what they say when the character walks up, one
    /// line or several.
    #[serde(default, deserialize_with = "one_or_many")]
    #[serde(alias = "der", alias = "söyler", alias = "каже")]
    says: Vec<String>,
}

/// A line or a list of lines.
fn one_or_many<'de, D: serde::Deserializer<'de>>(d: D) -> Result<Vec<String>, D::Error> {
    #[derive(Deserialize)]
    #[serde(untagged)]
    enum Lines {
        One(String),
        Many(Vec<String>),
    }
    Ok(match Lines::deserialize(d)? {
        Lines::One(l) => vec![l],
        Lines::Many(l) => l,
    })
}

fn item() -> String {
    "item".into()
}

fn middle() -> toml::Value {
    toml::Value::String("middle".into())
}

impl Thing {
    fn kind(&self) -> Result<&'static str, String> {
        match self.kind.to_lowercase().as_str() {
            "item" | "eşya" | "esya" => Ok("item"),
            "zone" | "bölge" | "bolge" | "yer" => Ok("zone"),
            k if self.person_kind(k) => Ok("zone"),
            k => Err(format!(
                "thing {}: kind is item (eşya), zone (bölge) or person (kişi), not {k:?}",
                self.name
            )),
        }
    }

    fn person_kind(&self, k: &str) -> bool {
        ["person", "kişi", "kisi", "людина", "персонаж"].contains(&k)
    }

    /// Someone to talk to.
    fn person(&self) -> bool {
        self.person_kind(&self.kind.to_lowercase())
    }

    /// Metres from the start, along the ground.
    fn metres(&self) -> Result<f32, String> {
        match &self.at {
            toml::Value::String(w) => match w.to_lowercase().as_str() {
                "near" | "yakın" | "yakin" => Ok(30.0),
                "middle" | "orta" => Ok(80.0),
                "far" | "uzak" => Ok(200.0),
                _ => Err(format!(
                    "thing {}: at is near, middle, far or metres, not {w:?}",
                    self.name
                )),
            },
            toml::Value::Integer(n) if *n > 0 => Ok(*n as f32),
            toml::Value::Float(n) if *n > 0.0 => Ok(*n as f32),
            v => Err(format!(
                "thing {}: at is near, middle, far or metres, not {v}",
                self.name
            )),
        }
    }
}

/// A rule: when something happens, things to do.
#[derive(Deserialize, Debug)]
#[serde(deny_unknown_fields)]
struct Rule {
    #[serde(alias = "ne_zaman", alias = "коли")]
    when: String,
    #[serde(alias = "yap", alias = "тоді")]
    then: Vec<String>,
}

/// The things and rules as the players read them (see `rr_play::script`), with the things at
/// `places`.
fn script_text(things: &[Thing], rules: &[Rule], places: &[[f32; 3]]) -> Result<String, String> {
    let mut out = String::new();
    for (t, p) in things.iter().zip(places) {
        out += &format!(
            "thing {} {} {:.2} {:.2} {:.2} {}{}{}\n",
            t.name,
            t.kind()?,
            p[0],
            p[1],
            p[2],
            if t.hidden { "hidden" } else { "shown" },
            if t.person() { " person" } else { "" },
            t.needs
                .as_ref()
                .map(|n| format!(" needs {n}"))
                .unwrap_or_default()
        );
    }
    // What someone says when the character walks up to them.
    for t in things.iter().filter(|t| !t.says.is_empty()) {
        if !t.person() {
            return Err(format!(
                "thing {}: says is for a person (kind = \"kişi\")",
                t.name
            ));
        }
        if t.says
            .iter()
            .any(|l| l.contains(';') || l.contains("=>") || l.contains('\n'))
        {
            return Err(format!("thing {}: no ; or => inside what is said", t.name));
        }
        let who = rr_play::describe::title(&t.name);
        let said: Vec<String> = t.says.iter().map(|l| format!("say {who}: {l}")).collect();
        out += &format!("rule reached {} => {}\n", t.name, said.join("; "));
    }
    for r in rules {
        if r.when.contains("=>") || r.then.iter().any(|d| d.contains(';') || d.contains("=>")) {
            return Err(format!("rule {:?}: no ; or => inside", r.when));
        }
        out += &format!("rule {} => {}\n", r.when, r.then.join("; "));
    }
    // The players' own reading, so a mistake shows here and not in the game.
    rr_play::script::Script::parse(&out).map_err(|e| format!("rule: {e}"))?;
    Ok(out)
}

/// Cars driving on the map's roads.
#[derive(Deserialize, Debug, Default)]
#[serde(deny_unknown_fields)]
struct Traffic {
    /// How many (none by default).
    #[serde(default)]
    #[serde(alias = "araba", alias = "машини")]
    cars: usize,
}

/// The game's rules: gems to collect, maybe against the clock, maybe with walkers who catch.
#[derive(Deserialize, Debug)]
#[serde(deny_unknown_fields)]
struct Goal {
    /// How many gems are spread over the map; taking them all wins. 0, with a clock: hold out
    /// till it runs out.
    #[serde(default = "ten")]
    #[serde(alias = "topla", alias = "зібрати")]
    collect: usize,
    /// Instead of gems, one place far away to get to (as far as a good run takes in 70% of the
    /// clock, or 40 s without one).
    #[serde(default)]
    #[serde(alias = "ulas", alias = "ulaş", alias = "дістатися")]
    reach: bool,
    /// A race: the gems are checkpoints, taken one after another in the order a good run takes
    /// them; the page keeps the best time.
    #[serde(default)]
    #[serde(alias = "sirali", alias = "sıralı", alias = "по_черзі")]
    ordered: bool,
    /// Seconds to do it in; none: no clock.
    #[serde(alias = "sure", alias = "süre", alias = "час")]
    time: Option<f32>,
    /// Lives; with them walkers who touch the character take one.
    #[serde(alias = "can", alias = "життя")]
    lives: Option<u32>,
}

fn ten() -> usize {
    10
}

impl Goal {
    /// `ruled`: the game has rules of its own, which may be all there is to do.
    fn check(&self, has_player: bool, ruled: bool) -> Result<(), String> {
        if !has_player {
            return Err("goal: needs a [player] to play it".into());
        }
        if self.collect > 200 || (self.collect == 0 && !self.reach && self.time.is_none() && !ruled)
        {
            return Err(
                "goal: collect must be between 1 and 200 (0 only with a time: hold out)".into(),
            );
        }
        if self.time.is_some_and(|t| !(5.0..=3600.0).contains(&t)) {
            return Err("goal: time must be between 5 and 3600 seconds".into());
        }
        if self.lives.is_some_and(|l| !(1..=99).contains(&l)) {
            return Err("goal: lives must be between 1 and 99".into());
        }
        Ok(())
    }
}

/// What falls from the sky: rain or snow around the camera (and a grey or pale sky with it).
#[derive(Deserialize, Debug)]
#[serde(deny_unknown_fields)]
struct Weather {
    /// "clear" (the default), "rain" or "snow" (or yağmur, kar, açık).
    #[serde(default = "clear")]
    #[serde(alias = "tur", alias = "tür", alias = "вид")]
    kind: String,
    /// How much of it, 0 to 1.
    #[serde(default = "all")]
    #[serde(alias = "miktar", alias = "кількість")]
    amount: f32,
}

impl Default for Weather {
    fn default() -> Weather {
        Weather {
            kind: clear(),
            amount: 1.0,
        }
    }
}

impl Weather {
    fn check(&self) -> Result<(), String> {
        let kinds = [
            "clear", "rain", "snow", "açık", "acik", "yağmur", "yagmur", "kar",
        ];
        if !kinds.contains(&self.kind.as_str()) {
            return Err(format!(
                "weather: kind must be clear, rain or snow, not {:?}",
                self.kind
            ));
        }
        if !(0.0..=1.0).contains(&self.amount) {
            return Err("weather: amount must be between 0 and 1".into());
        }
        Ok(())
    }

    /// "rain", "snow" or `None` for a clear sky, whichever language the recipe used.
    fn falls(&self) -> Option<&'static str> {
        match self.kind.as_str() {
            "rain" | "yağmur" | "yagmur" => Some("rain"),
            "snow" | "kar" => Some("snow"),
            _ => None,
        }
    }
}

fn clear() -> String {
    "clear".into()
}

fn all() -> f32 {
    1.0
}

/// What the game sounds like (made on the spot in the browser; no sound files).
#[derive(Deserialize, Debug)]
#[serde(deny_unknown_fields)]
struct Sound {
    /// false: no sound at all.
    #[serde(default = "yes")]
    #[serde(alias = "acik", alias = "açık", alias = "увімкнено")]
    on: bool,
    /// The sound of the place: "city" (a far hum, the default), "wind" or "none".
    #[serde(default = "city")]
    #[serde(alias = "ortam", alias = "тло")]
    ambient: String,
    /// Quiet music made on the spot (on by default).
    #[serde(default = "yes")]
    #[serde(alias = "muzik", alias = "müzik", alias = "музика")]
    music: bool,
}

impl Default for Sound {
    fn default() -> Sound {
        Sound {
            on: true,
            ambient: city(),
            music: true,
        }
    }
}

fn city() -> String {
    "city".into()
}

/// How the game is lit.
#[derive(Deserialize, Debug)]
#[serde(deny_unknown_fields)]
struct Light {
    /// Shadows from the sun (on by default; off makes slow devices faster).
    #[serde(default = "yes")]
    #[serde(alias = "golge", alias = "gölge", alias = "тіні")]
    shadows: bool,
    /// "day" (the default) or "night" (gündüz, gece): at night the street lamps light the way.
    #[serde(default = "day")]
    #[serde(alias = "saat", alias = "час")]
    time: String,
    /// Street lamps along the streets (where people walk), lit at night.
    #[serde(default = "yes")]
    #[serde(alias = "lambalar", alias = "ліхтарі")]
    lamps: bool,
    /// Smooth edges (on by default; off makes slow devices faster).
    #[serde(default = "yes")]
    #[serde(alias = "yumusak", alias = "yumuşak", alias = "гладко")]
    smooth: bool,
    /// Surface detail on the map, a grain and patches without textures (on by default).
    #[serde(default = "yes")]
    #[serde(alias = "ayrinti", alias = "ayrıntı", alias = "деталі")]
    detail: bool,
}

fn day() -> String {
    "day".into()
}

impl Light {
    fn night(&self) -> bool {
        matches!(self.time.as_str(), "night" | "gece")
    }

    fn check(&self) -> Result<(), String> {
        if !["day", "night", "gündüz", "gunduz", "gece"].contains(&self.time.as_str()) {
            return Err(format!(
                "light: time must be day or night, not {:?}",
                self.time
            ));
        }
        Ok(())
    }
}

impl Default for Light {
    fn default() -> Light {
        Light {
            shadows: true,
            time: day(),
            lamps: true,
            smooth: true,
            detail: true,
        }
    }
}

/// The character whoever plays the game moves about.
#[derive(Deserialize, Debug)]
#[serde(deny_unknown_fields)]
struct Player {
    #[serde(alias = "модель", default)]
    model: PathBuf,
    /// The character told in words instead ("kırmızı şapkalı dev bir şövalye"): one of the
    /// game's own characters changed as told, made into a kımıltı model (see `rr_play::kilik`).
    /// Its clips and speeds are those of the recipe's character of that kind, if it has one.
    #[serde(
        alias = "görünüş",
        alias = "gorunus",
        alias = "kılık",
        alias = "kilik",
        alias = "вигляд"
    )]
    look: Option<String>,
    /// Its clips for standing, walking and running.
    #[serde(default = "stand")]
    #[serde(alias = "dur", alias = "стоїть")]
    stand: String,
    #[serde(default = "walk")]
    #[serde(alias = "yuru", alias = "yürü", alias = "ходить")]
    walk: String,
    #[serde(default = "run_clip")]
    #[serde(alias = "kos", alias = "koş", alias = "бігає")]
    run: String,
    /// Clips for the keys 1, 2, 3...: "savur", or "takla 2" to go 2 metres ahead meanwhile.
    #[serde(default)]
    #[serde(alias = "hareketler", alias = "рухи")]
    actions: Vec<String>,
    /// A helicopter parked near the start, for the character to fly.
    #[serde(default)]
    #[serde(alias = "helikopter", alias = "гелікоптер")]
    heli: bool,
    /// How fast its walk and its run go, metres per second, when its feet cannot tell (a
    /// four-legged model whose front feet touch the ground too): it faces +x in kımıltı.
    #[serde(
        alias = "yurume_hizi",
        alias = "yürüme_hızı",
        alias = "швидкість_ходьби"
    )]
    walk_speed: Option<f32>,
    #[serde(alias = "kosma_hizi", alias = "koşma_hızı", alias = "швидкість_бігу")]
    run_speed: Option<f32>,
}

#[derive(Deserialize, Debug)]
#[serde(deny_unknown_fields)]
struct Physics {
    /// Boxes dropped over the map.
    #[serde(default)]
    #[serde(alias = "kutular", alias = "ящики")]
    boxes: usize,
    #[serde(default = "box_size")]
    #[serde(alias = "kutu_boyu", alias = "розмір_ящика")]
    box_size: f32,
    /// Half the side of the square they fall over, around the map's centre, metres.
    #[serde(default = "spread")]
    #[serde(alias = "dagilim", alias = "dağılım", alias = "розкид")]
    spread: f32,
}

#[derive(Deserialize, Debug)]
#[serde(deny_unknown_fields)]
struct Map {
    osm: Option<PathBuf>,
    /// An empty field this many metres across, with nothing on it: no OpenStreetMap, no Fl0wers
    /// (things are built on it in the editor).
    #[serde(alias = "alan", alias = "bos_alan", alias = "boş_alan", alias = "поле")]
    field: Option<f32>,
    #[serde(alias = "yer", alias = "місце")]
    place: Option<String>,
    /// Real ground heights (ESRI ASCII grid, as Fl0wers takes them), for hills.
    #[serde(alias = "arazi", alias = "рельєф")]
    terrain: Option<PathBuf>,
    #[serde(alias = "yaricap", alias = "yarıçap", alias = "радіус")]
    radius: Option<u32>,
    #[serde(alias = "mevsim", alias = "пора_року")]
    season: Option<String>,
    #[serde(alias = "yikim", alias = "yıkım", alias = "руйнування")]
    ruin: Option<String>,
    #[serde(
        alias = "yikim_duzeyi",
        alias = "yıkım_düzeyi",
        alias = "рівень_руйнування"
    )]
    ruin_level: Option<f32>,
    /// Any other Fl0wers build options, passed as they are.
    #[serde(default)]
    #[serde(alias = "ek", alias = "додатково")]
    extra: Vec<String>,
}

#[derive(Deserialize, Debug)]
#[serde(deny_unknown_fields)]
struct Crowd {
    #[serde(alias = "модель")]
    model: PathBuf,
    #[serde(default = "one")]
    #[serde(alias = "sayi", alias = "sayı", alias = "кількість")]
    count: usize,
    #[serde(default = "sixteen")]
    #[serde(alias = "aralik", alias = "aralık", alias = "відстань")]
    spacing: f32,
    /// Clips to play one after another: "koş" or "koş 4" (seconds). None: the first, over and over.
    #[serde(default)]
    #[serde(alias = "oynat", alias = "грати")]
    play: Vec<String>,
    /// After the last clip, from the top again; otherwise stay in it.
    #[serde(default = "yes")]
    #[serde(alias = "yeniden", alias = "знову")]
    again: bool,
    /// Seconds to ease from one clip into the next.
    #[serde(default = "blend")]
    #[serde(alias = "gecis", alias = "geçiş", alias = "перехід")]
    blend: f32,
    /// How many of them come after the player's character once it is near (needs a [player]).
    #[serde(default)]
    #[serde(alias = "kovalayanlar", alias = "переслідувачі")]
    chasers: usize,
    /// What the chasers are, for how they look: "zombi", "polis", "asker", "hayalet", "haydut".
    #[serde(
        alias = "kovalayan_gorunusu",
        alias = "kovalayan_görünüşü",
        alias = "вигляд_переслідувачів"
    )]
    chaser_look: Option<String>,
    /// How many of them are animals walking about with the others (the last ones), and which
    /// ("köpek" or "kedi", from `[bodies]`).
    #[serde(default)]
    #[serde(alias = "hayvanlar", alias = "тварини")]
    animals: usize,
    #[serde(alias = "hayvan", alias = "тварина")]
    animal: Option<String>,
}

#[derive(Deserialize, Debug, Default)]
#[serde(deny_unknown_fields)]
struct Camera {
    #[serde(default)]
    #[serde(alias = "gorunum", alias = "görünüm", alias = "вигляд")]
    view: View,
}

#[derive(Deserialize, Debug, Default, PartialEq)]
#[serde(rename_all = "lowercase")]
enum View {
    #[default]
    #[serde(alias = "uzak", alias = "далеко")]
    Far,
    #[serde(alias = "yakin", alias = "yakın", alias = "близько")]
    Near,
    #[serde(alias = "kalabalik", alias = "kalabalık", alias = "натовп")]
    Crowd,
}

fn one() -> usize {
    1
}
fn sixteen() -> f32 {
    16.0
}
fn stand() -> String {
    "bekle".into()
}
fn walk() -> String {
    "yürü".into()
}
fn run_clip() -> String {
    "koş".into()
}
fn yes() -> bool {
    true
}
fn blend() -> f32 {
    0.2
}
fn box_size() -> f32 {
    1.5
}
fn spread() -> f32 {
    60.0
}

fn is_kimilti(dir: &Path, who: &str, model: &Path) -> Result<(), String> {
    let file = dir.join(model);
    if !file.is_file() {
        return Err(format!("{who}: model {} not found", file.display()));
    }
    if !matches!(
        model.extension().and_then(|e| e.to_str()),
        Some("kimilti" | "glb")
    ) {
        return Err(format!(
            "{who}: model must be a .kimilti file (shape and motion together) or a .glb with its moves"
        ));
    }
    Ok(())
}

/// Reads a recipe and checks what the current player can do with it.
/// A word of a recipe's value in Turkish, English or Ukrainian, as the factory reads it.
fn word_for(w: &str, table: &[(&[&str], &str)]) -> Option<String> {
    let w = w.trim().to_lowercase();
    table
        .iter()
        .find(|(said, _)| said.contains(&w.as_str()))
        .map(|(_, as_read)| as_read.to_string())
}

/// What chases, or what walks about: the engine's (Turkish) name for it.
fn who_is(w: &str) -> String {
    const WHO: &[(&[&str], &str)] = &[
        (&["zombie", "zombies", "зомбі"], "zombi"),
        (
            &[
                "police",
                "cop",
                "cops",
                "поліція",
                "поліцейський",
                "поліцейські",
            ],
            "polis",
        ),
        (&["soldier", "soldiers", "солдат", "солдати"], "asker"),
        (&["ghost", "ghosts", "привид", "привиди"], "hayalet"),
        (&["bandit", "bandits", "бандит", "бандити"], "haydut"),
        (&["skeleton", "skeletons", "скелет", "скелети"], "iskelet"),
        (&["knight", "knights", "лицар", "лицарі"], "şövalye"),
        (&["pirate", "pirates", "пірат", "пірати"], "korsan"),
        (&["ninja", "ninjas", "ніндзя"], "ninja"),
        (&["dog", "dogs", "собака", "собаки", "пес"], "köpek"),
        (&["cat", "cats", "кіт", "кішка", "коти"], "kedi"),
        (&["rabbit", "bunny", "кролик", "заєць"], "tavşan"),
        (&["horse", "horses", "кінь", "коні"], "at"),
        (&["wolf", "wolves", "вовк", "вовки"], "kurt"),
    ];
    word_for(w, WHO).unwrap_or_else(|| w.to_string())
}

/// A recipe's values said in English or Ukrainian (or Turkish), as the factory reads them.
fn same_words(r: &mut Recipe) {
    let put = |v: &mut String, table: &[(&[&str], &str)]| {
        if let Some(w) = word_for(v, table) {
            *v = w;
        }
    };
    put(
        &mut r.light.time,
        &[
            (&["gece", "ніч"], "night"),
            (&["gündüz", "gunduz", "день"], "day"),
        ],
    );
    put(
        &mut r.weather.kind,
        &[
            (&["yağmur", "yagmur", "дощ"], "rain"),
            (&["kar", "сніг"], "snow"),
            (&["açık", "acik", "ясно"], "clear"),
        ],
    );
    put(
        &mut r.sound.ambient,
        &[
            (&["şehir", "sehir", "місто"], "city"),
            (&["rüzgâr", "rüzgar", "ruzgar", "вітер"], "wind"),
            (&["yok", "немає", "тиша"], "none"),
        ],
    );
    if let Some(season) = &mut r.map.season {
        put(
            season,
            &[
                (&["yaz", "літо"], "summer"),
                (&["sonbahar", "güz", "guz", "осінь"], "autumn"),
                (&["kış", "kis", "зима"], "winter"),
            ],
        );
    }
    for t in &mut r.thing {
        put(&mut t.kind, &[(&["річ"], "item"), (&["місце"], "zone")]);
        if let toml::Value::String(at) = &mut t.at {
            put(
                at,
                &[
                    (&["близько"], "near"),
                    (&["середина", "посередині"], "middle"),
                    (&["далеко"], "far"),
                ],
            );
        }
    }
    for c in &mut r.crowd {
        if let Some(l) = &mut c.chaser_look {
            *l = who_is(l);
        }
        if let Some(a) = &mut c.animal {
            *a = who_is(a);
        }
    }
    r.bodies = std::mem::take(&mut r.bodies)
        .into_iter()
        .map(|(k, v)| (who_is(&k), v))
        .collect();
    r.characters = std::mem::take(&mut r.characters)
        .into_iter()
        .map(|(k, v)| (who_is(&k), v))
        .collect();
}

/// A player told in words (`look`): its model written (as a kımıltı file in the system's
/// temporary folder, named by what it says), and its clips and speeds taken from the recipe's
/// character of the same kind.
fn told_look(r: &mut Recipe) -> Result<(), String> {
    let Some(p) = &mut r.player else {
        return Ok(());
    };
    let Some(text) = p.look.clone() else {
        if p.model.as_os_str().is_empty() {
            return Err("player: needs model = \"file.kimilti\" or look = \"words\"".into());
        }
        return Ok(());
    };
    let look = rr_play::kilik::Look::from_text(&text).ok_or_else(|| {
        format!("player: look: {text:?} says nothing about a character (colours, size, a hat...)")
    })?;
    let model = look.kimilti();
    let mut hash: u64 = 0xcbf2_9ce4_8422_2325;
    for b in model.bytes() {
        hash = (hash ^ u64::from(b)).wrapping_mul(0x100_0000_01b3);
    }
    let file = std::env::temp_dir().join(format!("rr-kilik-{hash:016x}.kimilti"));
    fs::write(&file, model).map_err(|e| format!("{}: {e}", file.display()))?;
    p.model = file;
    if let Some(c) = r.characters.get(look.base) {
        p.stand.clone_from(&c.stand);
        p.walk.clone_from(&c.walk);
        p.run.clone_from(&c.run);
        p.actions.clone_from(&c.actions);
        p.walk_speed = c.walk_speed;
        p.run_speed = c.run_speed;
    } else if look.four_legged() {
        // A being of the table on four legs: the wolf's moves, at its own speeds.
        p.stand = "bekle".into();
        p.walk = "yürü".into();
        p.run = "koş".into();
        p.actions = rr_play::varlik::FOUR_ACTIONS
            .iter()
            .map(|a| a.to_string())
            .collect();
        if let Some((w, r)) = look.speeds() {
            p.walk_speed = Some(w);
            p.run_speed = Some(r);
        }
    }
    Ok(())
}

fn load(path: &Path) -> Result<Recipe, String> {
    let text = fs::read_to_string(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let mut r: Recipe = toml::from_str(&text).map_err(|e| format!("{}: {e}", path.display()))?;
    same_words(&mut r);
    told_look(&mut r)?;
    let dir = path.parent().unwrap_or(Path::new("."));
    if let Some(f) = r.map.field {
        if r.map.osm.is_some() || r.map.place.is_some() || r.map.terrain.is_some() {
            return Err("map: a field has no osm, place or terrain".into());
        }
        if !(50.0..=2000.0).contains(&f) {
            return Err("map: field is 50 to 2000 metres across".into());
        }
    }
    match (&r.map.osm, &r.map.place) {
        (Some(_), Some(_)) => return Err("map: give either osm or place, not both".into()),
        (None, None) if r.map.field.is_some() => {}
        (None, None) => {
            return Err("map: needs osm = \"file.osm\", place = \"name\" or field = metres".into());
        }
        (Some(f), None) if !dir.join(f).is_file() => {
            return Err(format!("map: osm file {} not found", dir.join(f).display()));
        }
        _ => {}
    }
    if let Some(t) = &r.map.terrain
        && !dir.join(t).is_file()
    {
        return Err(format!(
            "map: terrain file {} not found",
            dir.join(t).display()
        ));
    }
    if r.map.radius.is_some() && r.map.place.is_none() {
        return Err("map: radius only goes with place".into());
    }
    if let Some(s) = &r.map.season
        && !["summer", "autumn", "winter"].contains(&s.as_str())
    {
        return Err(format!(
            "map: season must be summer, autumn or winter, not {s:?}"
        ));
    }
    if r.crowd.len() > 1 {
        return Err("crowd: the player can show one kind of crowd for now".into());
    }
    for c in &r.crowd {
        is_kimilti(dir, "crowd", &c.model)?;
        if !(1..=10_000).contains(&c.count) {
            return Err("crowd: count must be between 1 and 10000".into());
        }
        if c.spacing.is_nan() || c.spacing <= 0.0 {
            return Err("crowd: spacing must be above 0".into());
        }
        if !(0.0..=5.0).contains(&c.blend) {
            return Err("crowd: blend must be between 0 and 5 seconds".into());
        }
        if let Some(p) = c.play.iter().find(|p| p.trim().is_empty()) {
            return Err(format!(
                "crowd: play has an empty clip name ({p:?}); write for example play = [\"koş 4\", \"vur\"]"
            ));
        }
    }
    if let Some(p) = &r.player {
        is_kimilti(dir, "player", &p.model)?;
        if p.actions.len() > 9 {
            return Err("player: up to 9 actions, one for each number key".into());
        }
    }
    for (name, c) in &r.characters {
        if r.player.is_none() {
            return Err("characters: they need a [player]".into());
        }
        if name.is_empty() || name.contains(['"', '\\']) {
            return Err(format!("characters: {name:?} is not a name"));
        }
        is_kimilti(dir, &format!("characters.{name}"), &c.model)?;
        if c.actions.len() > 9 {
            return Err(format!("characters.{name}: up to 9 actions"));
        }
    }
    if r.camera.view == View::Crowd && r.crowd.is_empty() {
        return Err("camera: view = \"crowd\" needs a [[crowd]]".into());
    }
    let ambients = ["city", "wind", "none", "şehir", "rüzgâr", "rüzgar", "yok"];
    if !ambients.contains(&r.sound.ambient.as_str()) {
        return Err(format!(
            "sound: ambient must be city, wind or none, not {:?}",
            r.sound.ambient
        ));
    }
    r.weather.check()?;
    r.light.check()?;
    if r.traffic.cars > 200 {
        return Err("traffic: cars must be 200 or fewer".into());
    }
    if r.traffic.cars > 0 && r.crowd.is_empty() && r.player.is_none() {
        return Err("traffic: cars need the ground of a game with walkers or a player".into());
    }
    if let Some(g) = &r.goal {
        g.check(r.player.is_some(), !r.rule.is_empty())?;
    }
    if !r.thing.is_empty() || !r.rule.is_empty() {
        if r.player.is_none() {
            return Err("thing and rule: need a [player] to play them".into());
        }
        if r.thing.len() > 50 {
            return Err("thing: 50 at most".into());
        }
        for (k, t) in r.thing.iter().enumerate() {
            t.kind()?;
            t.metres()?;
            if t.name.is_empty() || t.name.contains(char::is_whitespace) {
                return Err(format!("thing {:?}: a name is one word", t.name));
            }
            if r.thing[..k].iter().any(|o| o.name == t.name) {
                return Err(format!("thing {:?}: two things with one name", t.name));
            }
        }
        script_text(&r.thing, &r.rule, &vec![[0.0; 3]; r.thing.len()])?;
    }
    for (name, file) in r.looks.iter().map(|(n, f)| (n.as_str(), f)).chain(
        r.thing
            .iter()
            .filter_map(|t| t.model.as_ref().map(|m| (t.name.as_str(), m))),
    ) {
        if !dir.join(file).is_file() {
            return Err(format!(
                "looks: {name}: {} not found",
                dir.join(file).display()
            ));
        }
        let ext = file.extension().and_then(|e| e.to_str()).unwrap_or("");
        if !["sculta", "kimilti", "glb"].contains(&ext) {
            return Err(format!(
                "looks: {name}: a model is a .sculta, .kimilti or .glb file"
            ));
        }
    }
    for (name, file) in &r.bodies {
        if rr_play::chaser_look(name).is_none() && !rr_play::ANIMALS.contains(&name.as_str()) {
            return Err(format!(
                "bodies: {name:?}: a body is for zombi, polis, asker, hayalet, haydut, iskelet, şövalye, korsan, ninja, kurt, köpek, kedi or at"
            ));
        }
        if !dir.join(file).is_file() {
            return Err(format!(
                "bodies: {name}: {} not found",
                dir.join(file).display()
            ));
        }
        if !file
            .extension()
            .is_some_and(|e| e == "kimilti" || e == "glb")
        {
            return Err(format!(
                "bodies: {name}: a walking model is a .kimilti or .glb file"
            ));
        }
        if r.crowd.is_empty() {
            return Err("bodies: they need a [[crowd]]".into());
        }
    }
    for c in &r.crowd {
        if c.animals > 0 {
            let a = c.animal.as_deref().unwrap_or("köpek");
            if !r.bodies.contains_key(a) {
                return Err(format!(
                    "crowd: animals need a body for {a:?} under [bodies]"
                ));
            }
            if c.chasers + c.animals > c.count {
                return Err("crowd: chasers and animals must be no more than count".into());
            }
        }
        if c.chasers > c.count {
            return Err("crowd: chasers must be no more than count".into());
        }
        if let Some(l) = &c.chaser_look
            && rr_play::chaser_look(l).is_none()
        {
            return Err(format!(
                "crowd: chaser_look is zombi, polis, asker, hayalet, haydut, iskelet, şövalye, korsan or ninja, not {l:?}"
            ));
        }
        if c.chasers > 0 && r.player.is_none() {
            return Err("crowd: chasers need a [player] to come after".into());
        }
    }
    if let Some(p) = &r.physics {
        if p.boxes > 5_000 {
            return Err("physics: boxes must be 5000 or fewer".into());
        }
        if p.box_size.is_nan() || !(0.1..=20.0).contains(&p.box_size) {
            return Err("physics: box_size must be between 0.1 and 20 metres".into());
        }
        if p.spread.is_nan() || !(0.0..=2000.0).contains(&p.spread) {
            return Err("physics: spread must be between 0 and 2000 metres".into());
        }
    }
    Ok(r)
}

fn summary(r: &Recipe) -> String {
    let p3 = say::pick;
    let mut s = format!("{}: {}\n", p3("Oyun", "Game", "Гра"), r.name);
    match (&r.map.osm, &r.map.place) {
        (Some(f), _) => {
            s += &match say::lang() {
                Lang::Tr => format!("Harita: {} dosyasından (Fl0wers)", f.display()),
                Lang::En => format!("Map: from {} (Fl0wers)", f.display()),
                Lang::Uk => format!("Мапа: з файлу {} (Fl0wers)", f.display()),
            }
        }
        (_, Some(p)) => {
            s += &format!(
                "{}: {p}, {} m {} (Fl0wers, {})",
                p3("Harita", "Map", "Мапа"),
                r.map.radius.unwrap_or(250),
                p3("çevresi", "around", "навколо"),
                p3("indirilir", "downloaded", "завантажується")
            )
        }
        _ => {}
    }
    if let Some(x) = &r.map.season {
        let x = match x.as_str() {
            "summer" => p3("yaz", "summer", "літо"),
            "autumn" => p3("sonbahar", "autumn", "осінь"),
            "winter" => p3("kış", "winter", "зима"),
            x => x,
        };
        s += &format!(", {x}");
    }
    if let Some(x) = &r.map.ruin {
        s += &format!(", {}: {x}", p3("yıkım", "ruin", "руйнування"));
    }
    if let Some(t) = &r.map.terrain {
        s += &format!(
            ", {} {}",
            p3("tepeler:", "hills from", "пагорби з"),
            t.display()
        );
    }
    s += "\n";
    for c in &r.crowd {
        s += &format!(
            "{}: {} x {} ({} {} {}; kımıltı + Sculta-TR)\n",
            p3("Kalabalık", "Crowd", "Натовп"),
            c.count,
            c.model.display(),
            c.spacing,
            p3("m", "m", "м"),
            p3("arayla", "apart", "один від одного")
        );
        if !c.play.is_empty() {
            let end = if c.again {
                p3("ve yeniden", "and again", "і знову")
            } else {
                p3("ve öyle kalır", "and stays there", "і так лишається")
            };
            s += &format!(
                "  {}: {}, {end}\n",
                p3("yapar", "does", "робить"),
                c.play.join(", ")
            );
        }
    }
    if let Some(p) = &r.player {
        s += &format!(
            "{}: {} ({}: {}, {}: {}, {}: {}",
            p3("Oyuncu", "Player", "Гравець"),
            match &p.look {
                Some(l) => format!("{l} (kımıltı)"),
                None => p.model.display().to_string(),
            },
            p3("durur", "stands", "стоїть"),
            p.stand,
            p3("yürür", "walks", "ходить"),
            p.walk,
            p3("koşar", "runs", "бігає"),
            p.run
        );
        for (i, a) in p.actions.iter().enumerate() {
            s += &format!(", {}: {a}", i + 1);
        }
        s += ")\n";
        for (name, c) in &r.characters {
            s += &format!(
                "  {}: {} ({})\n",
                p3("ya da", "or as", "або як"),
                rr_play::lang::thing_name(name, say::lang()),
                c.model.display()
            );
        }
    }
    if let Some(p) = &r.physics {
        s += &format!(
            "{}: {} {} {} m, {} {} m (Rapier)\n",
            p3("Fizik", "Physics", "Фізика"),
            p.boxes,
            p3("kutu, boyu", "boxes of", "ящиків розміром"),
            p.box_size,
            p3("ortadan en çok", "dropped within", "скинутих у межах"),
            p.spread
        );
    }
    if !r.light.shadows {
        s += p3(
            "Işık: gölgesiz\n",
            "Light: no shadows\n",
            "Світло: без тіней\n",
        );
    }
    if r.light.night() {
        s += p3("Işık: gece\n", "Light: night\n", "Світло: ніч\n");
    }
    if !r.light.smooth {
        s += p3(
            "Işık: keskin kenarlar\n",
            "Light: rough edges\n",
            "Світло: різкі краї\n",
        );
    }
    if !r.light.detail {
        s += p3(
            "Işık: düz yüzeyler\n",
            "Light: plain surfaces\n",
            "Світло: прості поверхні\n",
        );
    }
    if r.traffic.cars > 0 {
        s += &format!(
            "{}: {} {}\n",
            p3("Trafik", "Traffic", "Трафік"),
            r.traffic.cars,
            p3("araba", "cars", "машин")
        );
    }
    if let Some(c) = r.crowd.iter().find(|c| c.chasers > 0) {
        s += &format!(
            "{}: {} {}\n",
            p3("Kovalayanlar", "Chasers", "Переслідувачі"),
            c.chasers,
            p3("yürüyen", "of the walkers", "з перехожих")
        );
    }
    if let Some(c) = r.crowd.iter().find(|c| c.animals > 0) {
        let cat = c.animal.as_deref() == Some("kedi");
        let n = c.animals;
        let said = match (say::lang(), cat) {
            (Lang::Tr, true) => format!("{n} kedi"),
            (Lang::Tr, false) => format!("{n} köpek"),
            (Lang::En, true) => rr_play::lang::en_count(n, "cat", "cats"),
            (Lang::En, false) => rr_play::lang::en_count(n, "dog", "dogs"),
            (Lang::Uk, true) => rr_play::lang::uk_count(n, "кіт", "коти", "котів"),
            (Lang::Uk, false) => rr_play::lang::uk_count(n, "собака", "собаки", "собак"),
        };
        s += &format!("{}: {said}\n", p3("Hayvanlar", "Animals", "Тварини"));
    }
    if let Some(g) = &r.goal {
        let goal = p3("Görev", "Goal", "Завдання");
        let n = g.collect;
        s += &if g.ordered {
            match say::lang() {
                Lang::Tr => format!("{goal}: {n} kontrol noktalı bir yarış"),
                Lang::En => format!("{goal}: a race through {n} checkpoints"),
                Lang::Uk => format!("{goal}: гонка через {n} контрольних точок"),
            }
        } else if g.reach {
            format!(
                "{goal}: {}",
                p3(
                    "uzak bir yere ulaş",
                    "get to a place far away",
                    "дістатися далекого місця"
                )
            )
        } else if n == 0 {
            format!("{goal}: {}", p3("dayan", "hold out", "протриматися"))
        } else {
            match say::lang() {
                Lang::Tr => format!("{goal}: {n} taş topla"),
                Lang::En => format!("{goal}: collect {n} gems"),
                Lang::Uk => format!("{goal}: зібрати {n} камінців"),
            }
        };
        if let Some(t) = g.time {
            let hold = n == 0 && !g.reach && !g.ordered;
            s += &match (say::lang(), hold) {
                (Lang::Tr, true) => format!(", {t:.0} sn boyunca"),
                (Lang::Tr, false) => format!(", {t:.0} sn içinde"),
                (Lang::En, true) => format!(" for {t:.0} s"),
                (Lang::En, false) => format!(" in {t:.0} s"),
                (Lang::Uk, true) => format!(" протягом {t:.0} с"),
                (Lang::Uk, false) => format!(" за {t:.0} с"),
            };
        }
        if let Some(l) = g.lives {
            s += &match say::lang() {
                Lang::Tr => format!(", {l} can (yürüyenler yakalar)"),
                Lang::En => format!(", {l} lives (walkers catch)"),
                Lang::Uk => format!(
                    ", {} (перехожі ловлять)",
                    rr_play::lang::uk_count(l as usize, "життя", "життя", "життів")
                ),
            };
        }
        s += "\n";
    }
    if let Some(w) = r.weather.falls() {
        let w = if w == "rain" {
            p3("yağmur", "rain", "дощ")
        } else {
            p3("kar", "snow", "сніг")
        };
        s += &format!(
            "{}: {w} ({:.0}%)\n",
            p3("Hava", "Weather", "Погода"),
            r.weather.amount * 100.0
        );
    }
    if !r.sound.on {
        s += p3("Ses: yok\n", "Sound: none\n", "Звук: немає\n");
    } else if r.sound.ambient != "city" || !r.sound.music {
        s += &format!(
            "{}: {}{}\n",
            p3("Ses", "Sound", "Звук"),
            r.sound.ambient,
            if r.sound.music {
                ""
            } else {
                p3(", müziksiz", ", no music", ", без музики")
            }
        );
    }
    s += &format!(
        "{}: {}\n",
        p3("Kamera", "Camera", "Камера"),
        match r.camera.view {
            _ if r.player.is_some() =>
                p3("oyuncunun arkasında", "behind the player", "позаду гравця"),
            View::Near => p3(
                "yakın (sokak boyu)",
                "near (street level)",
                "близько (на рівні вулиці)"
            ),
            View::Crowd => p3(
                "kalabalık (kalabalığın önünde)",
                "crowd (in front of the crowd)",
                "натовп (перед натовпом)"
            ),
            View::Far => p3(
                "uzak (bütün harita)",
                "far (whole map)",
                "далеко (уся мапа)"
            ),
        }
    );
    s
}

/// A tool's path: the flag, then the environment, then the name on PATH.
fn tool(flag: Option<&str>, vars: &[&str], name: &str) -> String {
    flag.map(str::to_string)
        .or_else(|| {
            vars.iter()
                .find_map(|v| env::var(v).ok().filter(|s| !s.is_empty()))
        })
        .or_else(|| beside(name))
        .unwrap_or_else(|| name.to_string())
}

/// A program of that name in the same folder as `rr` itself (as the ready-to-share package has
/// kımıltı and Sculta-TR), if there is one.
fn beside(name: &str) -> Option<String> {
    let me = env::current_exe().ok()?;
    let p = me
        .parent()?
        .join(format!("{name}{}", env::consts::EXE_SUFFIX));
    p.is_file().then(|| p.to_string_lossy().into_owned())
}

/// Serves `root` to this computer's browser only (127.0.0.1), on the first free port from 8767,
/// and opens `start` (a path under it) in the browser. Runs until it is closed.
fn serve(root: &Path, start: &str) -> Result<(), String> {
    use std::io::{BufRead, BufReader, Write};
    let root = root
        .canonicalize()
        .map_err(|e| format!("{}: {e}", root.display()))?;
    let listener = (8767..8800)
        .find_map(|port| std::net::TcpListener::bind(("127.0.0.1", port)).ok())
        .ok_or("no free port between 8767 and 8800")?;
    let port = listener.local_addr().map_err(|e| e.to_string())?.port();
    let url = format!("http://127.0.0.1:{port}/{}", start.trim_start_matches('/'));
    println!(
        "{}",
        say::pick(
            &format!("Tellforge açık: {url}\n(Bu pencereyi kapatınca durur.)"),
            &format!("Tellforge is open: {url}\n(It stops when this window is closed.)"),
            &format!("Tellforge відкрито: {url}\n(Зупиниться, коли закриєш це вікно.)"),
        )
    );
    open_browser(&url);
    for stream in listener.incoming().flatten() {
        let root = root.clone();
        std::thread::spawn(move || {
            let mut stream = stream;
            let mut line = String::new();
            if BufReader::new(&stream).read_line(&mut line).is_err() {
                return;
            }
            let path = line.split_whitespace().nth(1).unwrap_or("/");
            let (status, kind, body) = if let Some(json) = api(&root, path) {
                (
                    "200 OK",
                    "application/json; charset=utf-8",
                    json.into_bytes(),
                )
            } else {
                match file_for(&root, path) {
                    Some(f) => match fs::read(&f) {
                        Ok(b) => ("200 OK", content_type(&f), b),
                        Err(_) => ("404 Not Found", "text/plain", b"not found".to_vec()),
                    },
                    None => ("404 Not Found", "text/plain", b"not found".to_vec()),
                }
            };
            let head = format!(
                "HTTP/1.1 {status}\r\nContent-Type: {kind}\r\nContent-Length: {}\r\nCache-Control: no-cache\r\nConnection: close\r\n\r\n",
                body.len()
            );
            let _ = stream.write_all(head.as_bytes());
            let _ = stream.write_all(&body);
        });
    }
    Ok(())
}

/// What the start page asks of a ready-to-share package (`root` is its `site` folder, beside
/// `tarifler` with the recipes and `oyuncu` with the player): the recipes there, or one built
/// into `site/oyunlarim`. None for any other path.
fn api(root: &Path, path: &str) -> Option<String> {
    let (route, query) = path.split_once('?').unwrap_or((path, ""));
    let top = root.parent()?;
    let recipes = top.join("tarifler");
    let arg = |k: &str| {
        query.split('&').find_map(|kv| {
            let (a, b) = kv.split_once('=')?;
            (a == k).then(|| b.to_string())
        })
    };
    match route {
        "/api/tarifler" => {
            let mut list = Vec::new();
            for e in fs::read_dir(&recipes).ok()?.flatten() {
                let f = e.path().join("recipe.toml");
                let ad = e.file_name().to_string_lossy().into_owned();
                if f.is_file() {
                    let name = load(&f).map(|r| r.name).unwrap_or_else(|_| ad.clone());
                    let built = root
                        .join("oyunlarim")
                        .join(&ad)
                        .join("index.html")
                        .is_file();
                    list.push(format!(
                        "{{\"ad\":{},\"name\":{},\"built\":{built}}}",
                        json_str(&ad),
                        json_str(&name)
                    ));
                }
            }
            list.sort();
            Some(format!("[{}]", list.join(",")))
        }
        "/api/derle" => {
            let ad = arg("ad")?;
            let lang = Lang::of(&arg("lang").unwrap_or_default())
                .unwrap_or_default()
                .code();
            // One folder of tarifler, by its plain name.
            let plain = !ad.is_empty()
                && ad
                    .chars()
                    .all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_');
            let recipe = recipes.join(&ad).join("recipe.toml");
            if !plain || !recipe.is_file() {
                return Some("{\"ok\":false,\"log\":\"?\"}".into());
            }
            let out = Command::new(env::current_exe().ok()?)
                .arg("build")
                .arg(&recipe)
                .arg("-o")
                .arg(root.join("oyunlarim").join(&ad))
                .arg("--player")
                .arg(top.join("oyuncu"))
                .args(["--lang", lang])
                .output()
                .ok()?;
            let log = String::from_utf8_lossy(&out.stderr).into_owned()
                + &String::from_utf8_lossy(&out.stdout);
            Some(format!(
                "{{\"ok\":{},\"log\":{},\"url\":{}}}",
                out.status.success(),
                json_str(&log),
                json_str(&format!("oyunlarim/{ad}/index.html?lang={lang}"))
            ))
        }
        _ => None,
    }
}

/// The file a request's path names under `root`: its query taken off, %-escapes read, never
/// outside `root`; a folder gives its index.html.
fn file_for(root: &Path, path: &str) -> Option<PathBuf> {
    let path = path.split(['?', '#']).next()?;
    let mut bytes = Vec::new();
    let raw = path.as_bytes();
    let mut i = 0;
    while i < raw.len() {
        if raw[i] == b'%' && i + 2 < raw.len() {
            let hex = std::str::from_utf8(&raw[i + 1..i + 3]).ok()?;
            bytes.push(u8::from_str_radix(hex, 16).ok()?);
            i += 3;
        } else {
            bytes.push(raw[i]);
            i += 1;
        }
    }
    let path = String::from_utf8(bytes).ok()?;
    let mut f = root.to_path_buf();
    for part in path.split('/').filter(|p| !p.is_empty()) {
        if part == ".." || part.contains('\\') || part.contains(':') {
            return None;
        }
        f.push(part);
    }
    if f.is_dir() {
        f.push("index.html");
    }
    f.is_file().then_some(f)
}

fn content_type(f: &Path) -> &'static str {
    match f.extension().and_then(|e| e.to_str()).unwrap_or("") {
        "html" => "text/html; charset=utf-8",
        "js" => "text/javascript; charset=utf-8",
        "wasm" => "application/wasm",
        "json" | "webmanifest" => "application/json",
        "png" => "image/png",
        "css" => "text/css",
        "txt" | "md" | "toml" => "text/plain; charset=utf-8",
        _ => "application/octet-stream",
    }
}

/// Opens `url` in the computer's own browser.
fn open_browser(url: &str) {
    let mut c = if cfg!(windows) {
        let mut c = Command::new("cmd");
        c.args(["/C", "start", "", url]);
        c
    } else if cfg!(target_os = "macos") {
        let mut c = Command::new("open");
        c.arg(url);
        c
    } else {
        let mut c = Command::new("xdg-open");
        c.arg(url);
        c
    };
    if c.spawn().is_err() {
        println!(
            "{}",
            say::pick(
                &format!("Tarayıcıda şunu aç: {url}"),
                &format!("Open this in your browser: {url}"),
                &format!("Відкрий у браузері: {url}"),
            )
        );
    }
}

/// As [`run`], for something fetched from the internet: tried again after each of `waits`
/// seconds, as the services there are busy for a moment now and then. What is not there at all
/// is not asked for again.
fn run_patiently(what: &str, mut cmd: Command, waits: &[u64]) -> Result<(), String> {
    let mut waits = waits.iter();
    loop {
        let Err(e) = run_once(what, &mut cmd) else {
            return Ok(());
        };
        let gone = ["no place", "not found", "bulunamadı", "nothing"]
            .iter()
            .any(|w| e.to_lowercase().contains(w));
        match waits.next() {
            Some(s) if !gone => std::thread::sleep(std::time::Duration::from_secs(*s)),
            _ => return Err(e),
        }
    }
}

fn run(what: &str, mut cmd: Command) -> Result<(), String> {
    run_once(what, &mut cmd)
}

fn run_once(what: &str, cmd: &mut Command) -> Result<(), String> {
    say::tell(&format!("  {what}..."));
    let out = cmd
        .output()
        .map_err(|e| format!("{what}: could not start {:?}: {e}", cmd.get_program()))?;
    if !out.status.success() {
        return Err(format!(
            "{what} failed:\n{}{}",
            String::from_utf8_lossy(&out.stdout),
            String::from_utf8_lossy(&out.stderr)
        ));
    }
    Ok(())
}

fn base64(data: &[u8]) -> String {
    const T: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut s = String::with_capacity(data.len().div_ceil(3) * 4);
    for c in data.chunks(3) {
        let n = (c[0] as u32) << 16
            | (*c.get(1).unwrap_or(&0) as u32) << 8
            | *c.get(2).unwrap_or(&0) as u32;
        for i in 0..4 {
            s.push(if i <= c.len() {
                T[(n >> (18 - 6 * i) & 63) as usize] as char
            } else {
                '='
            });
        }
    }
    s
}

/// The level as one `.rrm` mesh: every mesh moved to its place, one colour group per primitive.
/// Whether a map from Fl0wers has its own road paint (lane lines, crossings).
fn paints_roads(glb: &[u8]) -> bool {
    gltf::Gltf::from_slice(glb).is_ok_and(|g| {
        g.materials()
            .filter_map(|m| m.name())
            .chain(g.nodes().filter_map(|n| n.name()))
            .any(|n| n.starts_with("road_paint") || n.starts_with("lane_marking"))
    })
}

fn map_from_glb(glb: &[u8]) -> Result<rr_format::MapMesh, String> {
    use glam::{Mat4, Vec3};
    let g = gltf::Gltf::from_slice(glb).map_err(|e| format!("map .glb: {e}"))?;
    let blob = g.blob.as_deref().unwrap_or(&[]);
    let mut m = rr_format::MapMesh::default();
    for scene in g.scenes() {
        let mut stack: Vec<(gltf::Node, Mat4)> =
            scene.nodes().map(|n| (n, Mat4::IDENTITY)).collect();
        while let Some((node, parent)) = stack.pop() {
            let t = parent * Mat4::from_cols_array_2d(&node.transform().matrix());
            let material = rr_format::material::of_name(
                node.mesh()
                    .and_then(|m| m.name())
                    .or(node.name())
                    .unwrap_or(""),
            );
            for p in node.mesh().iter().flat_map(|mesh| mesh.primitives()) {
                let r = p.reader(|_| Some(blob));
                let Some(pos) = r.read_positions() else {
                    continue;
                };
                let first = m.positions.len() as u32;
                m.positions
                    .extend(pos.map(|v| t.transform_point3(Vec3::from(v)).to_array()));
                let count = m.positions.len() as u32 - first;
                match r.read_indices() {
                    Some(i) => m.indices.extend(i.into_u32().map(|i| i + first)),
                    None => m.indices.extend(first..first + count),
                }
                let c = p.material().pbr_metallic_roughness().base_color_factor();
                m.groups.push(rr_format::Group {
                    first,
                    count,
                    color: [c[0], c[1], c[2]],
                    material,
                });
            }
            stack.extend(node.children().map(|c| (c, t)));
        }
    }
    Ok(m)
}

/// A moving model as `.rra`: node tree, each node's triangles, and every clip. What it plays is
/// chosen afterwards ([`direct`]).
fn model_from_glb(glb: &[u8]) -> Result<rr_format::Model, String> {
    use gltf::animation::util::ReadOutputs as O;
    use rr_format::{Channel, Node, Part, Path};
    let g = gltf::Gltf::from_slice(glb).map_err(|e| format!("model .glb: {e}"))?;
    let blob = g.blob.as_deref().unwrap_or(&[]);
    let mut m = rr_format::Model::default();
    let mut parents = vec![None; g.nodes().count()];
    for node in g.nodes() {
        for c in node.children() {
            parents[c.index()] = Some(node.index() as u32);
        }
    }
    for node in g.nodes() {
        let (t, r, s) = node.transform().decomposed();
        m.nodes.push(Node {
            parent: parents[node.index()],
            translation: t,
            rotation: r,
            scale: s,
        });
        let Some(mesh) = node.mesh() else { continue };
        let mut vertices = Vec::new();
        for p in mesh.primitives() {
            let r = p.reader(|_| Some(blob));
            let pos: Vec<[f32; 3]> = r.read_positions().map(|i| i.collect()).unwrap_or_default();
            let nor: Vec<[f32; 3]> = r
                .read_normals()
                .map(|i| i.collect())
                .unwrap_or_else(|| vec![[0.0, 1.0, 0.0]; pos.len()]);
            let c = p.material().pbr_metallic_roughness().base_color_factor();
            let idx: Vec<u32> = match r.read_indices() {
                Some(i) => i.into_u32().collect(),
                None => (0..pos.len() as u32).collect(),
            };
            for i in idx {
                let (p, n) = (pos[i as usize], nor[i as usize]);
                vertices.push([p[0], p[1], p[2], n[0], n[1], n[2], c[0], c[1], c[2]]);
            }
        }
        m.parts.push(Part {
            node: node.index() as u32,
            vertices,
        });
    }
    for anim in g.animations() {
        let (mut channels, mut seconds) = (Vec::new(), 0.0f32);
        for ch in anim.channels() {
            let r = ch.reader(|_| Some(blob));
            let times: Vec<f32> = r.read_inputs().map(|i| i.collect()).unwrap_or_default();
            let (path, values): (Path, Vec<f32>) = match r.read_outputs() {
                Some(O::Translations(v)) => (Path::Translation, v.flatten().collect()),
                Some(O::Rotations(v)) => (Path::Rotation, v.into_f32().flatten().collect()),
                Some(O::Scales(v)) => (Path::Scale, v.flatten().collect()),
                _ => continue,
            };
            seconds = seconds.max(times.last().copied().unwrap_or(0.0));
            let node = ch.target().node().index() as u32;
            let mut c = Channel {
                node,
                path,
                times,
                values,
            };
            if still(&mut c, &m.nodes[node as usize]) {
                continue;
            }
            channels.push(c);
        }
        // kımıltı marks the clips that go round and round this way (`klip yürü, döngü`).
        let name = anim.name().unwrap_or("");
        let bare = name.strip_suffix("_loop");
        m.clips.push(rr_format::Clip {
            name: bare.unwrap_or(name).to_string(),
            looped: bare.is_some(),
            seconds,
            channels,
        });
    }
    Ok(m)
}

/// Makes one that never changes a single key; true when even that is just the node's rest pose.
fn still(c: &mut rr_format::Channel, rest: &rr_format::Node) -> bool {
    use rr_format::Path;
    let w = c.path.width();
    let Some((first, all)) = c.values.split_at_checked(w) else {
        return true;
    };
    let near = |a: &[f32], b: &[f32]| a.iter().zip(b).all(|(a, b)| (a - b).abs() < 1e-6);
    if !all.chunks(w).all(|v| near(v, first)) {
        return false;
    }
    let rest: &[f32] = match c.path {
        Path::Translation => &rest.translation,
        Path::Rotation => &rest.rotation,
        Path::Scale => &rest.scale,
    };
    if near(first, rest) {
        return true;
    }
    c.values.truncate(w);
    c.times.truncate(1);
    false
}

/// The clip a recipe names, and the number after its name if there is one: "takla 2".
fn find_clip(m: &rr_format::Model, what: &str) -> Result<(usize, Option<f32>), String> {
    let what = what.trim();
    let find = |n: &str| m.clips.iter().position(|c| c.name == n);
    // A clip's own name may end in a number too, so the whole is tried first.
    if let Some(i) = find(what) {
        return Ok((i, None));
    }
    let (name, number) = match what.rsplit_once(char::is_whitespace) {
        Some((name, s)) if s.parse::<f32>().is_ok() => (name.trim_end(), s.parse().ok()),
        _ => (what, None),
    };
    find(name).map(|i| (i, number)).ok_or_else(|| {
        let names: Vec<&str> = m.clips.iter().map(|c| c.name.as_str()).collect();
        format!(
            "the model has no clip {name:?}; it has: {}",
            names.join(", ")
        )
    })
}

/// Puts the player's clips in the order its code expects (standing, walking, running, actions,
/// then the moves it makes by itself);
/// returns how fast the walk and the run go, how far each action carries it, and which of its
/// moves are played by themselves (see `REACTS`), by number among the actions (0: none).
#[allow(clippy::type_complexity)]
fn cast(
    m: &mut rr_format::Model,
    p: &Player,
) -> Result<([[f32; 2]; 2], Vec<f32>, [usize; 2]), String> {
    let mut clips = Vec::new();
    for name in [&p.stand, &p.walk, &p.run] {
        let mut c = m.clips[find_clip(m, name).map_err(|e| format!("player: {e}"))?.0].clone();
        c.looped = true;
        clips.push(c);
    }
    let mut carry = Vec::new();
    for a in &p.actions {
        let (clip, far) = find_clip(m, a).map_err(|e| format!("player: {e}"))?;
        let far = far.unwrap_or(0.0);
        if !(0.0..=20.0).contains(&far) {
            return Err(format!("player: {a:?} should go between 0 and 20 metres"));
        }
        clips.push(m.clips[clip].clone());
        carry.push(far);
    }
    // The moves made by itself, when the model has them and they are not keys of their own.
    let mut reacts = [0; 2];
    for (slot, name) in REACTS.iter().enumerate() {
        if p.actions
            .iter()
            .any(|a| a.split_whitespace().next() == Some(name))
        {
            continue;
        }
        if let Ok((clip, _)) = find_clip(m, name) {
            clips.push(m.clips[clip].clone());
            carry.push(0.0);
            reacts[slot] = carry.len();
        }
    }
    (m.clips, m.show) = (clips, rr_format::Show::default());
    let mut speeds = [1, 2].map(|c| rr_play::ground_speed(m, c));
    for (s, given) in speeds.iter_mut().zip([p.walk_speed, p.run_speed]) {
        if let Some(v) = given {
            if !(0.2..=20.0).contains(&v) {
                return Err(format!("player: speeds go from 0.2 to 20 m/s, not {v}"));
            }
            *s = [v, 0.0];
        }
    }
    for (name, v) in [(&p.walk, speeds[0]), (&p.run, speeds[1])] {
        if !(0.2..=20.0).contains(&v[0].hypot(v[1])) {
            return Err(format!(
                "player: clip {name:?} should walk on the spot (in kımıltı: yürü or koş with no distance); its feet go {:.2} m/s",
                v[0].hypot(v[1])
            ));
        }
    }
    Ok((speeds, carry, reacts))
}

/// Moves the character makes by itself, when its model has them (made in kımıltı): shaken when
/// caught, and falling when the game is lost.
const REACTS: [&str; 2] = ["sarsıl", "öl"];

/// Gives the model its show from the recipe and drops the clips it does not use.
fn direct(m: &mut rr_format::Model, cr: &Crowd) -> Result<(), String> {
    let mut steps: Vec<(usize, f32)> = Vec::new();
    for p in &cr.play {
        let (clip, seconds) = find_clip(m, p).map_err(|e| format!("crowd: {e}"))?;
        let seconds = seconds.unwrap_or(m.clips[clip].seconds);
        if !(0.05..=3600.0).contains(&seconds) {
            return Err(format!(
                "crowd: {p:?} should last between 0.05 and 3600 seconds"
            ));
        }
        steps.push((clip, seconds));
    }
    if steps.is_empty()
        && let Some(c) = m.clips.first_mut()
    {
        c.looped = true;
        steps.push((0, c.seconds));
    }
    let mut used: Vec<usize> = steps.iter().map(|s| s.0).collect();
    used.sort_unstable();
    used.dedup();
    let mut i = 0..;
    m.clips.retain(|_| used.contains(&i.next().unwrap_or(0)));
    m.show = rr_format::Show {
        steps: steps
            .iter()
            .map(|&(clip, seconds)| rr_format::Step {
                clip: used.partition_point(|&u| u < clip) as u32,
                seconds,
            })
            .collect(),
        again: cr.again,
        blend: cr.blend,
    };
    Ok(())
}

/// The walk of a model: where its root nodes go during its clips (their translation keys).
fn walk_path(m: &rr_format::Model) -> Vec<[f32; 3]> {
    let root = |n: usize| m.nodes[n].parent.is_none();
    let goes = (m.clips.iter().flat_map(|c| &c.channels))
        .filter(|c| root(c.node as usize) && c.path == rr_format::Path::Translation);
    let path: Vec<[f32; 3]> = goes
        .flat_map(|c| c.values.as_chunks::<3>().0.to_vec())
        .collect();
    if path.is_empty() {
        let first = m.nodes.iter().find(|n| n.parent.is_none());
        return vec![first.map_or([0.0; 3], |n| n.translation)];
    }
    path
}

/// Where the camera stands to see the crowd, and what it looks at: the side from which the most of
/// them are in plain sight.
fn crowd_view(map: &rr_format::MapMesh, people: &[[f32; 3]]) -> Result<[[f32; 3]; 2], String> {
    let o = rr_physics::Obstacles::new(map)?;
    let n = people.len().max(1) as f32;
    let mid: [f32; 3] = std::array::from_fn(|k| people.iter().map(|p| p[k]).sum::<f32>() / n);
    let far = |p: &[f32; 3]| (p[0] - mid[0]).hypot(p[2] - mid[2]);
    let back = people.iter().map(far).fold(0.0, f32::max) * 1.3 + 6.0;
    let mut best = (-1, [0.0; 3]);
    for i in 0..16 {
        let a = i as f32 * std::f32::consts::TAU / 16.0;
        let eye = [
            mid[0] + back * a.sin(),
            mid[1] + 1.8 + back * 0.3,
            mid[2] + back * a.cos(),
        ];
        let seen = people
            .iter()
            .filter(|p| o.sees(eye, [p[0], p[1] + 1.2, p[2]]));
        let seen = seen.count() as i32;
        if seen > best.0 {
            best = (seen, eye);
        }
    }
    Ok([best.1, [mid[0], mid[1] + 0.9, mid[2]]])
}

/// Walking speed that matches the walk animation: the length of its walk over its duration.
fn walk_speed(m: &rr_format::Model) -> f32 {
    // How fast its legs carry it, from its feet; the clip's own path can go faster than its legs
    // (round its corners), and walkers going that fast slide their feet.
    if let Some((_, legs)) = rr_play::stride(m) {
        return legs;
    }
    let path = walk_path(m);
    let len: f32 = path
        .windows(2)
        .map(|p| ((p[1][0] - p[0][0]).powi(2) + (p[1][2] - p[0][2]).powi(2)).sqrt())
        .sum();
    let duration = m.clips.first().map_or(0.0, |c| c.seconds);
    if duration > 0.0 && len > 0.0 {
        len / duration
    } else {
        1.4
    }
}

/// Cell size and highest step of the ground grid, metres.
const CELL: f32 = 1.0;
const STEP: f32 = 0.4;

/// The ground walkers can use: for each 1 m cell the floor with room to stand on it (also under a
/// tree), kept only where all eight neighbours are within a step of it with no wall, trunk or
/// anything else between (so a metre clear of those, kerbs too high and edges) and only in the
/// largest connected piece (insides of buildings and closed yards drop out). Works on hills:
/// nothing assumes the ground is flat. Also says which cells have open sky, one bit each.
fn ground_grid(map: &rr_format::MapMesh) -> Result<(rr_nav::NavGrid, Vec<u8>), String> {
    if map.positions.is_empty() {
        let nothing = rr_nav::NavGrid {
            origin: [0.0; 2],
            cell: CELL,
            w: 0,
            h: 0,
            max_step: STEP,
            heights: Vec::new(),
        };
        return Ok((nothing, Vec::new()));
    }
    // Heights from the same packed map the player gets, with the same code (rr_nav::floors), so
    // the ground file needs only which cells are walkable.
    let map = &rr_format::decode(&rr_format::encode(map))?;
    let obstacles = rr_physics::Obstacles::new(map)?;
    let (origin, w, h) = rr_nav::layout(&map.positions, CELL);
    let at = |i: usize| {
        [
            origin[0] + (i % w) as f32 * CELL,
            origin[1] + (i / w) as f32 * CELL,
        ]
    };
    let (first, open) = rr_nav::floors(
        &map.positions,
        &map.indices,
        origin,
        CELL,
        w,
        h,
        rr_nav::ROOM,
    );
    let over: Vec<bool> = open.iter().map(|o| !o).collect();
    // A camera needs a metre of open sky around it too, not to brush through leaves.
    let mut sky = vec![0u8; (w * h).div_ceil(8)];
    for i in 0..w * h {
        let (x, z) = (i % w, i / w);
        let near = (z.max(1) - 1..=(z + 1).min(h - 1))
            .flat_map(|b| (x.max(1) - 1..=(x + 1).min(w - 1)).map(move |a| b * w + a));
        let open = near.into_iter().all(|j| !over[j]);
        sky[i / 8] |= u8::from(open) << (i % 8);
    }
    // A metre clear of every edge: all eight neighbours there and within a step.
    let mut heights: Vec<f32> = (0..w * h)
        .map(|i| {
            let (x, z) = ((i % w) as i64, (i / w) as i64);
            let here = first[i];
            let clear = (-1..=1).all(|dz| {
                (-1..=1).all(|dx| {
                    let (a, b) = (x + dx, z + dz);
                    a >= 0 && b >= 0 && (a as usize) < w && (b as usize) < h && {
                        let j = b as usize * w + a as usize;
                        let n = first[j];
                        // Nothing between the two at knee and chest height.
                        let (p, q) = (at(i), at(j));
                        let free = |up| {
                            j == i || obstacles.sees([p[0], here + up, p[1]], [q[0], n + up, q[1]])
                        };
                        !n.is_nan() && (n - here).abs() <= STEP && free(0.5) && free(1.3)
                    }
                })
            });
            if clear { here } else { f32::NAN }
        })
        .collect();
    // Keep the largest piece you can walk around in.
    let mut piece = vec![u32::MAX; w * h];
    let (mut best, mut best_size, mut id) = (u32::MAX, 0usize, 0u32);
    for s in 0..w * h {
        if heights[s].is_nan() || piece[s] != u32::MAX {
            continue;
        }
        let (mut size, mut todo) = (0usize, vec![s]);
        piece[s] = id;
        while let Some(i) = todo.pop() {
            size += 1;
            let (x, z) = (i % w, i / w);
            let near = [
                (x > 0).then(|| i - 1),
                (x + 1 < w).then(|| i + 1),
                (z > 0).then(|| i - w),
                (z + 1 < h).then(|| i + w),
            ];
            for j in near.into_iter().flatten() {
                if piece[j] == u32::MAX
                    && !heights[j].is_nan()
                    && (heights[j] - heights[i]).abs() <= STEP
                {
                    piece[j] = id;
                    todo.push(j);
                }
            }
        }
        if size > best_size {
            (best, best_size) = (id, size);
        }
        id += 1;
    }
    for (hgt, p) in heights.iter_mut().zip(&piece) {
        if *p != best {
            *hgt = f32::NAN;
        }
    }
    let grid = rr_nav::NavGrid {
        origin,
        cell: CELL,
        w,
        h,
        max_step: STEP,
        heights,
    };
    Ok((grid, sky))
}

/// Which cells of `ground` are road: under a flat, dark grey part of the map (asphalt) at the
/// height people stand there. Cars drive on these.
fn road_cells(map: &rr_format::MapMesh, ground: &rr_nav::NavGrid) -> Vec<bool> {
    let mut colour = vec![[1.0f32; 3]; map.positions.len()];
    for g in &map.groups {
        colour[g.first as usize..(g.first + g.count) as usize].fill(g.color);
    }
    let asphalt = |c: [f32; 3]| {
        let (hi, lo) = (c[0].max(c[1]).max(c[2]), c[0].min(c[1]).min(c[2]));
        hi < 0.06 && hi - lo < 0.02
    };
    let mut road = vec![false; ground.w * ground.h];
    for t in map.indices.as_chunks::<3>().0 {
        if !asphalt(colour[t[0] as usize]) {
            continue;
        }
        let p = t.map(|i| glam::Vec3::from(map.positions[i as usize]));
        let n = (p[1] - p[0]).cross(p[2] - p[0]);
        if n.y.abs() < 0.9 * n.length() || n.y.abs() < 1e-6 {
            continue;
        }
        let (lo, hi) = (p[0].min(p[1]).min(p[2]), p[0].max(p[1]).max(p[2]));
        let (Some(a), Some(b)) = (ground.cell_of([lo.x, lo.z]), ground.cell_of([hi.x, hi.z]))
        else {
            continue;
        };
        for z in (a / ground.w).saturating_sub(1)..=(b / ground.w + 1).min(ground.h - 1) {
            for x in (a % ground.w).saturating_sub(1)..=(b % ground.w + 1).min(ground.w - 1) {
                let i = z * ground.w + x;
                if road[i] || !ground.walkable(i) {
                    continue;
                }
                let c = ground.centre(i);
                // Inside the triangle (along the ground), and at the ground's height there.
                let w = |a: glam::Vec3, b: glam::Vec3| {
                    (b.x - a.x) * (c[1] - a.z) - (b.z - a.z) * (c[0] - a.x)
                };
                let (w0, w1, w2) = (w(p[1], p[2]), w(p[2], p[0]), w(p[0], p[1]));
                let inside =
                    (w0 >= 0.0 && w1 >= 0.0 && w2 >= 0.0) || (w0 <= 0.0 && w1 <= 0.0 && w2 <= 0.0);
                let sum = w0 + w1 + w2;
                if inside && sum.abs() > 1e-9 {
                    let y = (w0 * p[0].y + w1 * p[1].y + w2 * p[2].y) / sum;
                    if (y - ground.heights[i]).abs() < 0.3 {
                        road[i] = true;
                    }
                }
            }
        }
    }
    road
}

/// Street lamps are this far apart (at least), metres.
const LAMP_SPACING: f32 = 22.0;
/// At most this many lamps on a map.
const MOST_LAMPS: usize = 600;

/// Where street lamps stand (x, ground height, z): on the edge of the ground people walk on, a
/// little way from a wall (as on a pavement), under open sky, `LAMP_SPACING` apart. Their cells
/// become ground nobody walks through.
fn lamp_places(g: &mut rr_nav::NavGrid, sky: &[u8]) -> Vec<[f32; 3]> {
    let (w, h) = (g.w as i64, g.h as i64);
    let open = |i: usize| sky.get(i / 8).is_some_and(|b| b >> (i % 8) & 1 == 1);
    let walk = |g: &rr_nav::NavGrid, x: i64, z: i64| {
        x >= 0 && z >= 0 && x < w && z < h && g.walkable((z * w + x) as usize)
    };
    // Kept apart by a coarse grid of the lamps already placed.
    let every = ((LAMP_SPACING / g.cell).ceil() as i64).max(1);
    let (bw, bh) = (w / every + 1, h / every + 1);
    let mut taken: Vec<Vec<[f32; 2]>> = vec![Vec::new(); (bw * bh) as usize];
    let mut out = Vec::new();
    for z in 0..h {
        for x in 0..w {
            let i = (z * w + x) as usize;
            if out.len() >= MOST_LAMPS || !g.walkable(i) || !open(i) {
                continue;
            }
            // Walkable all round (not in a doorway), with a wall two cells away on some side.
            let round = (-1..=1).all(|dz| (-1..=1).all(|dx| walk(g, x + dx, z + dz)));
            let wall = [(2, 0), (-2, 0), (0, 2), (0, -2)].iter().any(|(dx, dz)| {
                !walk(g, x + dx, z + dz) && x + dx >= 0 && z + dz >= 0 && x + dx < w && z + dz < h
            });
            if !round || !wall {
                continue;
            }
            let p = g.centre(i);
            let (bx, bz) = (x / every, z / every);
            let near = (-1..=1).any(|dz: i64| {
                (-1..=1).any(|dx: i64| {
                    let (cx, cz) = (bx + dx, bz + dz);
                    cx >= 0
                        && cz >= 0
                        && cx < bw
                        && cz < bh
                        && taken[(cz * bw + cx) as usize].iter().any(|q| {
                            (q[0] - p[0]).powi(2) + (q[1] - p[1]).powi(2)
                                < LAMP_SPACING * LAMP_SPACING
                        })
                })
            });
            if near {
                continue;
            }
            taken[(bz * bw + bx) as usize].push(p);
            out.push([p[0], g.heights[i], p[1]]);
            g.heights[i] = f32::NAN;
        }
    }
    out
}

/// Starting places, `spacing` apart, nearest the map's centre first, on ground walkers can use.
fn start_places(g: &rr_nav::NavGrid, spacing: f32, max: usize) -> Vec<[f32; 2]> {
    let every = ((spacing / g.cell).round() as usize).max(1);
    let (cx, cz) = (g.w as f32 / 2.0, g.h as f32 / 2.0);
    let mut cells: Vec<usize> = (0..g.w * g.h)
        .filter(|i| {
            (i % g.w).is_multiple_of(every) && (i / g.w).is_multiple_of(every) && g.walkable(*i)
        })
        .collect();
    cells.sort_by(|a, b| {
        let d = |i: &usize| ((i % g.w) as f32 - cx).powi(2) + ((i / g.w) as f32 - cz).powi(2);
        d(a).total_cmp(&d(b))
    });
    cells.into_iter().take(max).map(|i| g.centre(i)).collect()
}

fn gzip(data: &[u8]) -> Vec<u8> {
    use std::io::Write;
    let mut e = flate2::write::GzEncoder::new(Vec::new(), flate2::Compression::best());
    e.write_all(data).expect("writing to memory");
    e.finish().expect("writing to memory")
}

/// A name made at run time, kept for the rest of the build (the file list holds static names).
fn leak(s: String) -> &'static str {
    Box::leak(s.into_boxed_str())
}

fn json_str(s: &str) -> String {
    let mut o = String::from("\"");
    for ch in s.chars() {
        match ch {
            '"' => o += "\\\"",
            '\\' => o += "\\\\",
            '<' => o += "\\u003c",
            c if (c as u32) < 0x20 => o += &format!("\\u{:04x}", c as u32),
            c => o.push(c),
        }
    }
    o + "\""
}

struct Opts {
    out: PathBuf,
    player: PathBuf,
    fl0wers: String,
    kimilti: String,
    sculta: Option<String>,
}

/// Tellforge's NOTICE, put next to every game built (Apache License 2.0, section 4(d)): a game is
/// made of Tellforge's player, so it carries the notice wherever it is shared.
const NOTICE: &str = include_str!("../../NOTICE");

fn notice(out: &Path) -> Result<(), String> {
    fs::write(out.join("NOTICE"), NOTICE)
        .map_err(|e| format!("{}: {e}", out.join("NOTICE").display()))
}

/// Who must be credited for the data a game is made of, as the game shows it: OpenStreetMap for a
/// map from it (by place, or an .osm file that is not one of Fl0wers' own made-up samples), and the
/// source of a terrain file when a `<terrain>.source.txt` next to it says.
fn credits(dir: &Path, r: &Recipe) -> Vec<String> {
    let mut out = Vec::new();
    let osm = match (&r.map.osm, &r.map.place) {
        (_, Some(_)) => true,
        (Some(f), _) => {
            let head: String = fs::read_to_string(dir.join(f))
                .unwrap_or_default()
                .chars()
                .take(2000)
                .collect();
            !head.contains("(synthetic)")
        }
        _ => false,
    };
    if osm {
        out.push("Harita verisi © OpenStreetMap katkıcıları (ODbL)".to_string());
    }
    if let Some(t) = &r.map.terrain {
        let note = dir.join(t).with_extension("source.txt");
        if let Ok(text) = fs::read_to_string(note) {
            let text = text.trim();
            if !text.is_empty() {
                out.push(format!("Yükseklik verisi: {text}"));
            }
        }
    }
    out
}

/// The town the recipe asks for, made by Fl0wers.
fn fl0wers_map(
    dir: &Path,
    r: &Recipe,
    o: &Opts,
    work: &Path,
    painted: &mut bool,
) -> Result<rr_format::MapMesh, String> {
    let map_glb = work.join("map.glb");
    let mut c = Command::new(&o.fl0wers);
    c.arg("build");
    match (&r.map.osm, &r.map.place) {
        (Some(f), _) => {
            c.arg(dir.join(f));
        }
        (_, Some(p)) => {
            c.args([
                "--place",
                p,
                "--radius",
                &r.map.radius.unwrap_or(250).to_string(),
            ]);
        }
        _ => {}
    }
    c.arg("-o").arg(&map_glb);
    if let Some(s) = &r.map.season {
        c.args(["--season", s]);
    }
    if let Some(s) = &r.map.ruin {
        c.args(["--ruin", s]);
    }
    if let Some(t) = &r.map.terrain {
        c.arg("--terrain").arg(dir.join(t));
    }
    if let Some(l) = r.map.ruin_level {
        c.args(["--ruin-level", &l.to_string()]);
    }
    c.args(&r.map.extra);
    // A place's streets come from the internet.
    let waits: &[u64] = if r.map.place.is_some() { &[2, 6] } else { &[] };
    run_patiently("map (Fl0wers)", c, waits)?;
    let glb = fs::read(&map_glb).map_err(|e| format!("{}: {e}", map_glb.display()))?;
    *painted = paints_roads(&glb);
    map_from_glb(&glb)
}

/// An empty, flat field `size` metres across, centred on the origin: grass (dry in autumn, snowy
/// in winter) in 10 m squares of two shades, so it reads as ground.
fn field(size: f32, season: Option<&str>) -> rr_format::MapMesh {
    let (a, b) = match season {
        Some("winter") => ([0.86, 0.88, 0.9], [0.82, 0.84, 0.87]),
        Some("autumn") => ([0.48, 0.5, 0.26], [0.44, 0.46, 0.24]),
        _ => ([0.3, 0.52, 0.24], [0.27, 0.48, 0.22]),
    };
    let tile = 10.0f32;
    let n = (size / tile).ceil() as i32;
    let half = n as f32 * tile / 2.0;
    let mut m = rr_format::MapMesh::default();
    for shade in [a, b] {
        let first = m.positions.len() as u32;
        for j in 0..n {
            for i in 0..n {
                if ((i + j) % 2 == 0) != (shade == a) {
                    continue;
                }
                let (x, z) = (i as f32 * tile - half, j as f32 * tile - half);
                let k = m.positions.len() as u32;
                m.positions.extend([
                    [x, 0.0, z],
                    [x + tile, 0.0, z],
                    [x + tile, 0.0, z + tile],
                    [x, 0.0, z + tile],
                ]);
                m.indices.extend([k, k + 2, k + 1, k, k + 3, k + 2]);
            }
        }
        m.groups.push(rr_format::Group {
            first,
            count: m.positions.len() as u32 - first,
            color: shade,
            material: rr_format::material::GROUND,
        });
    }
    m
}

fn build(recipe: &Path, r: &Recipe, o: &Opts) -> Result<(), String> {
    let dir = recipe.parent().unwrap_or(Path::new("."));
    let work = o.out.join(".work");
    fs::create_dir_all(&work).map_err(|e| format!("{}: {e}", work.display()))?;
    // 1. The level: an empty field, or a town from Fl0wers.
    // Whether the map paints its own road lines (Fl0wers 0.11 and later): then the players
    // draw none of theirs over them.
    let mut painted = false;
    let map = match r.map.field {
        Some(f) => {
            say::tell(&format!("  field {f:.0} m"));
            field(f, r.map.season.as_deref())
        }
        None => fl0wers_map(dir, r, o, &work, &mut painted)?,
    };
    let mut spots = Vec::new();
    let mut eye = None;
    let mut speed = 0.0f32;
    let mut lamps: Vec<[f32; 3]> = Vec::new();
    let mut files = vec![("map.rrm.gz", gzip(&rr_format::encode(&map)))];

    // 2. The ground people can walk on; they find their own ways over it in the game.
    let ground = if r.crowd.is_empty() && r.player.is_none() {
        None
    } else {
        let t = std::time::Instant::now();
        let (mut ground, sky) = ground_grid(&map)?;
        if r.light.lamps {
            lamps = lamp_places(&mut ground, &sky);
            say::tell(&format!("  street lamps: {}", lamps.len()));
        }
        if r.traffic.cars > 0 {
            let roads = road_cells(&map, &ground);
            let n = roads.iter().filter(|b| **b).count();
            say::tell(&format!("  roads: {n} m² cars can drive on"));
            if n < 200 {
                return Err("traffic: this map has too little road for cars".into());
            }
            let mut bits = vec![0u8; roads.len().div_ceil(8)];
            for (i, b) in roads.iter().enumerate() {
                bits[i / 8] |= u8::from(*b) << (i % 8);
            }
            files.push(("roads.bits.gz", gzip(&bits)));
        }
        let walkable = ground.heights.iter().filter(|h| !h.is_nan()).count();
        say::tell(&format!(
            "  ground: {walkable} of {} m² walkable, found in {:.1} s",
            ground.w * ground.h,
            t.elapsed().as_secs_f32()
        ));
        files.push(("ground.rrn.gz", gzip(&rr_nav::encode(&ground))));
        // Where a camera can be: the player's, and one following a walker.
        files.push(("sky.bits.gz", gzip(&sky)));
        Some(ground)
    };
    let model = |who: &str, file: &Path| -> Result<rr_format::Model, String> {
        // A .glb made elsewhere (with its own moves) is taken as it is.
        if file.extension().is_some_and(|e| e == "glb") {
            return model_from_glb(
                &fs::read(dir.join(file)).map_err(|e| format!("{who}: {}: {e}", file.display()))?,
            );
        }
        let glb = work.join("model.glb");
        // Its plain boxes given form first (`rr_play::form`): a face, hands, shoes, paws.
        let file = dir.join(file);
        let text =
            fs::read_to_string(&file).map_err(|e| format!("{who}: {}: {e}", file.display()))?;
        let formed = work.join("model.kimilti");
        fs::write(&formed, rr_play::form::give(&text))
            .map_err(|e| format!("{}: {e}", formed.display()))?;
        let mut c = Command::new(&o.kimilti);
        c.arg("build").arg(&formed).arg("-o").arg(&glb);
        c.arg("--quiet");
        if let Some(s) = &o.sculta {
            c.args(["--sculta", s]);
        }
        run(&format!("{who} (kımıltı + Sculta-TR)"), c)?;
        model_from_glb(&fs::read(&glb).map_err(|e| format!("{}: {e}", glb.display()))?)
    };

    // 3. The player, at the open place nearest the middle of the map.
    let mut hero = String::new();
    if let (Some(p), Some(ground)) = (&r.player, &ground) {
        let mut m = model("player", &p.model)?;
        let ([w, n], carry, reacts) = cast(&mut m, p)?;
        files.push(("hero.rra.gz", gzip(&rr_format::encode_model(&m))));
        let Some([x, z]) = start_places(ground, 1.0, 1).first().copied() else {
            return Err("player: this map has no open ground to stand on".into());
        };
        say::tell(&format!(
            "  player walks {:.2} m/s, runs {:.2} m/s",
            w[0].hypot(w[1]),
            n[0].hypot(n[1])
        ));
        let numbers: Vec<String> = [w[0], w[1], n[0], n[1], x, z]
            .iter()
            .chain(&carry)
            .map(|v| format!("{v:.3}"))
            .collect();
        // The keys' actions only; the moves made by itself come after them.
        let names: Vec<String> = m.clips[3..3 + p.actions.len()]
            .iter()
            .map(|c| json_str(&c.name))
            .collect();
        hero = format!(
            ",\"player\":[{}],\"actions\":[{}],\"reacts\":[{},{}],\"heli\":{}",
            numbers.join(","),
            names.join(","),
            reacts[0],
            reacts[1],
            p.heli
        );
        // Others to play as: each its own model, starting at the same place.
        let mut others = Vec::new();
        for (k, (name, c)) in r.characters.iter().enumerate() {
            let mut m = model(&format!("character {name}"), &c.model)?;
            let ([w, n], carry, reacts) = cast(&mut m, c)?;
            files.push((
                leak(format!("hero-{k}.rra.gz")),
                gzip(&rr_format::encode_model(&m)),
            ));
            let numbers: Vec<String> = [w[0], w[1], n[0], n[1], x, z]
                .iter()
                .chain(&carry)
                .map(|v| format!("{v:.3}"))
                .collect();
            let names: Vec<String> = m.clips[3..3 + c.actions.len()]
                .iter()
                .map(|c| json_str(&c.name))
                .collect();
            say::tell(&format!(
                "  {name} walks {:.2} m/s, runs {:.2} m/s",
                w[0].hypot(w[1]),
                n[0].hypot(n[1])
            ));
            others.push(format!(
                "{{\"name\":{},\"file\":\"hero-{k}.rra\",\"player\":[{}],\"actions\":[{}],\"reacts\":[{},{}]}}",
                json_str(name),
                numbers.join(","),
                names.join(","),
                reacts[0],
                reacts[1]
            ));
        }
        if !others.is_empty() {
            hero += &format!(",\"characters\":[{}]", others.join(","));
        }
        if let Some(goal) = &r.goal {
            let run = n[0].hypot(n[1]);
            let (gems, secs) = if goal.reach {
                let far = rr_play::rules::far_place(
                    ground,
                    [x, z],
                    run,
                    goal.time.map_or(40.0, |t| t * 0.7),
                )
                .ok_or("goal: no place to get to on this map")?;
                let secs = (far[0] - x).hypot(far[2] - z) / run;
                (vec![far], secs)
            } else {
                // A race without a clock still fits a good run into about 2 minutes.
                let fit = goal
                    .time
                    .or(goal.ordered.then_some(rr_play::rules::RACE_FIT));
                rr_play::rules::gems_for(ground, [x, z], goal.collect, fit, run)
            };
            if !goal.reach && gems.len() < goal.collect {
                return Err(format!(
                    "goal: room for only {} gems on this map's open ground",
                    gems.len()
                ));
            }
            // A race: in the order a good run takes them.
            let gems: Vec<[f32; 3]> = if goal.ordered {
                let flat: Vec<f32> = gems.iter().flatten().copied().collect();
                rr_play::rules::tour([x, z], &flat)
                    .as_chunks::<3>()
                    .0
                    .to_vec()
            } else {
                gems
            };
            let list: Vec<String> = gems
                .iter()
                .map(|g| format!("{:.2},{:.2},{:.2}", g[0], g[1], g[2]))
                .collect();
            let num = |v: Option<String>| v.unwrap_or_else(|| "null".into());
            hero += &format!(
                ",\"goal\":{{\"gems\":[{}],\"time\":{},\"lives\":{},\"reach\":{},\"ordered\":{}}}",
                list.join(","),
                num(goal.time.map(|t| format!("{t}"))),
                num(goal.lives.map(|l| format!("{l}"))),
                goal.reach,
                goal.ordered
            );
            if goal.reach {
                say::tell(&format!(
                    "  goal: a place {:.0} m away (straight line)",
                    secs * run
                ));
            } else if goal.collect == 0 && !r.rule.is_empty() {
                say::tell("  goal: the game's own rules");
            } else if goal.collect == 0 {
                say::tell("  goal: hold out");
            } else {
                say::tell(&format!(
                    "  goal: {} gems; a good run takes about {secs:.0} s",
                    gems.len()
                ));
            }
            if let Some(t) = goal.time
                && secs > t
            {
                return Err(format!(
                    "goal: {} gems take about {secs:.0} s even nearby; give more time or fewer gems",
                    goal.collect
                ));
            }
        }
        // Things and rules of the game's own.
        if !r.thing.is_empty() || !r.rule.is_empty() {
            let metres: Vec<f32> = r
                .thing
                .iter()
                .map(Thing::metres)
                .collect::<Result<_, _>>()?;
            let places = rr_play::script::places(ground, [x, z], &metres);
            if places.len() < r.thing.len() {
                return Err(format!(
                    "thing: room for only {} things on this map's open ground",
                    places.len()
                ));
            }
            for (t, p) in r.thing.iter().zip(&places) {
                say::tell(&format!(
                    "  thing {} ({}) {:.0} m from the start (straight line)",
                    t.name,
                    t.kind()?,
                    (p[0] - x).hypot(p[2] - z)
                ));
            }
            hero += &format!(
                ",\"script\":{}",
                json_str(&script_text(&r.thing, &r.rule, &places)?)
            );
            // Rules alone are a game too.
            if r.goal.is_none() {
                hero += ",\"goal\":{\"gems\":[],\"time\":null,\"lives\":null}";
            }
        }
    }

    // 4. The crowd.
    if let (Some(cr), Some(ground)) = (r.crowd.first(), &ground) {
        let mut model = model("crowd", &cr.model)?;
        direct(&mut model, cr)?;
        files.push(("walker.rra.gz", gzip(&rr_format::encode_model(&model))));
        // Without moves of their own they walk about; with them they stay and play those.
        if cr.play.is_empty() {
            speed = walk_speed(&model);
        }
        // Room for more than asked, for the page's robot-count buttons.
        spots = start_places(ground, cr.spacing, cr.count.max(1000));
        let placed = spots.len().min(cr.count);
        if speed > 0.0 {
            say::tell(&format!("  crowd walks {speed:.2} m/s"));
        }
        if r.camera.view == View::Crowd {
            let at: Vec<_> = spots[..placed]
                .iter()
                .map(|s| [s[0], ground.height_at(*s).unwrap_or(0.0), s[1]])
                .collect();
            eye = Some(crowd_view(&map, &at)?);
        }
        if placed < cr.count {
            say::tell(&format!(
                "  warning: room for only {placed} of {} walkers on this map",
                cr.count
            ));
        }
    }

    // 4a. Bodies for chasers, by what they are; files go by number.
    let mut body_names = Vec::new();
    for (k, (name, file)) in r.bodies.iter().enumerate() {
        let mut m = model(&format!("body {name}"), file)?;
        if let Some(c) = m.clips.first_mut() {
            c.looped = true;
            m.show = rr_format::Show {
                steps: vec![rr_format::Step {
                    clip: 0,
                    seconds: c.seconds,
                }],
                again: true,
                blend: 0.0,
            };
            m.clips.truncate(1);
        }
        files.push((
            leak(format!("body-{k}.rra.gz")),
            gzip(&rr_format::encode_model(&m)),
        ));
        body_names.push(json_str(name));
    }
    if !body_names.is_empty() {
        hero += &format!(",\"bodies\":[{}]", body_names.join(","));
    }

    // 4b. Models for things, by name: each baked whole as it stands, drawn where the thing is.
    let mut looks: Vec<(String, PathBuf)> = r
        .looks
        .iter()
        .map(|(n, f)| (n.clone(), f.clone()))
        .collect();
    for t in &r.thing {
        if let Some(m) = &t.model {
            looks.retain(|l| l.0 != t.name);
            looks.push((t.name.clone(), m.clone()));
        }
    }
    let mut look_names = Vec::new();
    // Looks that move (kımıltı's döndür, git, yol …): kept whole, with their clips, too.
    let mut moving = Vec::new();
    for (k, (name, file)) in looks.iter().enumerate() {
        let m = match file.extension().and_then(|e| e.to_str()) {
            Some("kimilti") => model(&format!("look {name}"), file)?,
            Some("sculta") => {
                let glb = work.join("look.glb");
                let mut c = Command::new(o.sculta.as_deref().unwrap_or("sculta"));
                c.args(["eval", "--scene", "--out"])
                    .arg(&glb)
                    .arg(dir.join(file));
                run(&format!("look {name} (Sculta-TR)"), c)?;
                model_from_glb(&fs::read(&glb).map_err(|e| format!("{}: {e}", glb.display()))?)?
            }
            _ => model_from_glb(
                &fs::read(dir.join(file)).map_err(|e| format!("{}: {e}", file.display()))?,
            )?,
        };
        let v = rr_play::baked(&m);
        let bytes: Vec<u8> = v.iter().flat_map(|f| f.to_le_bytes()).collect();
        // Names may have Turkish letters; files go by number.
        files.push((leak(format!("look-{k}.bin.gz")), gzip(&bytes)));
        if !m.clips.is_empty() {
            files.push((
                leak(format!("look-{k}.rra.gz")),
                gzip(&rr_format::encode_model(&m)),
            ));
            moving.push(k.to_string());
        }
        look_names.push(json_str(name));
    }
    if !look_names.is_empty() {
        hero += &format!(",\"looks\":[{}]", look_names.join(","));
    }
    if !moving.is_empty() {
        hero += &format!(",\"moving\":[{}]", moving.join(","));
    }

    // 5. The player program, and game.js with the settings and the models.
    // Only a game that asks for physics gets the (much larger) player built with it.
    let player = match &r.physics {
        Some(_) => {
            let mut p = o.player.clone().into_os_string();
            p.push("-physics");
            PathBuf::from(p)
        }
        None => o.player.clone(),
    };
    for f in ["index.html", "rr.js", "rr_bg.wasm"] {
        fs::copy(player.join(f), o.out.join(f)).map_err(|e| {
            let how = match r.physics {
                Some(_) => " with physics: scripts/build-player.sh <player> physics",
                None => ": scripts/build-player.sh <player>",
            };
            format!(
                "player file {}: {e} (build the player first{how})",
                player.join(f).display()
            )
        })?;
    }
    let (walkers, spacing) = r.crowd.first().map_or((0, 16.0), |c| (c.count, c.spacing));
    let light = if r.light.shadows {
        ""
    } else {
        ",\"shadows\":false"
    };
    let sound = if r.sound.on {
        format!(
            ",\"sound\":{}{}",
            json_str(&r.sound.ambient),
            if r.sound.music {
                ""
            } else {
                ",\"music\":false"
            }
        )
    } else {
        ",\"sound\":false".to_string()
    };
    let weather = r.weather.falls().map_or(String::new(), |w| {
        format!(",\"weather\":[\"{w}\",{}]", r.weather.amount)
    });
    let physics = r.physics.as_ref().map_or(String::new(), |p| {
        format!(
            ",\"physics\":{{\"boxes\":{},\"box_size\":{},\"spread\":{}}}",
            p.boxes, p.box_size, p.spread
        )
    });
    let walk = if speed > 0.0 {
        format!(",\"speed\":{speed:.3}")
    } else {
        String::new()
    };
    let spots = if spots.is_empty() {
        String::new()
    } else {
        let list: Vec<String> = spots
            .iter()
            .map(|s| format!("[{:.2},{:.2}]", s[0], s[1]))
            .collect();
        format!(",\"spots\":[{}]", list.join(","))
    };
    let lamps = if lamps.is_empty() {
        String::new()
    } else {
        let list: Vec<String> = lamps
            .iter()
            .map(|l| format!("{:.1},{:.2},{:.1}", l[0], l[1], l[2]))
            .collect();
        format!(",\"lamps\":[{}]", list.join(","))
    };
    let painted = if painted { ",\"painted\":true" } else { "" };
    let credits = credits(dir, r);
    let credits = if credits.is_empty() {
        String::new()
    } else {
        let list: Vec<String> = credits.iter().map(|c| json_str(c)).collect();
        format!(",\"credits\":[{}]", list.join(","))
    };
    let night = match (r.light.night(), r.light.smooth) {
        (true, true) => ",\"night\":true",
        (true, false) => ",\"night\":true,\"smooth\":false",
        (false, true) => "",
        (false, false) => ",\"smooth\":false",
    };
    let night = format!(
        "{night}{}",
        if r.traffic.cars > 0 {
            format!(",\"cars\":{}", r.traffic.cars)
        } else {
            String::new()
        }
    );
    let night = match r.crowd.first().map_or(0, |c| c.chasers) {
        0 => night,
        n => format!("{night},\"chasers\":{n}"),
    };
    let night = match r.crowd.first().filter(|c| c.animals > 0) {
        Some(c) => format!(
            "{night},\"animals\":{},\"animal\":{}",
            c.animals,
            json_str(c.animal.as_deref().unwrap_or("köpek"))
        ),
        None => night,
    };
    let night = match r.crowd.first().and_then(|c| c.chaser_look.as_deref()) {
        Some(l) => format!("{night},\"chaser_look\":{}", json_str(l)),
        None => night,
    };
    let night = format!(
        "{night}{}",
        if r.light.detail {
            ""
        } else {
            ",\"detail\":false"
        }
    );
    let eye = eye.map_or(String::new(), |[[a, b, c], [x, y, z]]| {
        format!(",\"eye\":[{a:.2},{b:.2},{c:.2},{x:.2},{y:.2},{z:.2}]")
    });
    let mut js = format!(
        "export const config = {{\"name\":{},\"walkers\":{walkers},\"spacing\":{spacing},\"near\":{}{light}{night}{credits}{painted}{lamps}{sound}{weather}{physics}{spots}{walk}{eye}{hero}}};\nexport const files = {{\n",
        json_str(&r.name),
        r.camera.view == View::Near
    );
    for (name, data) in &files {
        js += &format!("{}:\"{}\",\n", json_str(name), base64(data));
    }
    js += "};\n";
    fs::write(o.out.join("game.js"), &js).map_err(|e| e.to_string())?;
    fs::remove_dir_all(&work).ok();
    notice(&o.out)?;

    // 6. What makes it an app: a manifest, an icon, and a service worker that keeps its files.
    let write = |f: &str, data: &[u8]| fs::write(o.out.join(f), data).map_err(|e| e.to_string());
    for size in [192, 512] {
        write(
            &format!("icon-{size}.png"),
            &app::png(size, size, &app::icon(size)),
        )?;
    }
    write(
        "manifest.webmanifest",
        app::manifest(&r.name, json_str).as_bytes(),
    )?;
    let wasm = fs::read(o.out.join("rr_bg.wasm")).unwrap_or_default();
    let page = fs::read(o.out.join("index.html")).unwrap_or_default();
    write(
        "sw.js",
        app::service_worker(&app::version(&[js.as_bytes(), &wasm, &page])).as_bytes(),
    )?;

    let size = |f: &str| fs::metadata(o.out.join(f)).map_or(0, |m| m.len());
    let total: u64 = ["index.html", "rr.js", "rr_bg.wasm", "game.js"]
        .iter()
        .map(|f| size(f))
        .sum();
    println!(
        "{}",
        say::t(&format!(
            "Built {} -> {} ({:.1} MB: player {:.1} MB, models {:.1} MB)",
            r.name,
            o.out.display(),
            total as f64 / 1e6,
            (size("rr.js") + size("rr_bg.wasm")) as f64 / 1e6,
            size("game.js") as f64 / 1e6
        ))
    );
    Ok(())
}

fn main() -> ExitCode {
    let mut args: Vec<String> = env::args().skip(1).collect();
    // The language it speaks in: --lang tr|en|uk, else RR_LANG or the system's.
    let lang = args.iter().position(|a| a == "--lang").map(|i| {
        let v = args.get(i + 1).cloned().unwrap_or_default();
        args.drain(i..(i + 2).min(args.len()));
        v
    });
    say::set(lang.as_deref());
    let usage = |m: &str| {
        eprintln!("{m}\n\n{HELP}");
        ExitCode::from(2)
    };
    let (cmd, rest) = match args.split_first() {
        Some((c, r)) => (c.as_str(), r),
        None => return usage("missing command"),
    };
    if matches!(cmd, "-h" | "--help" | "help") {
        println!("{HELP}");
        return ExitCode::SUCCESS;
    }
    if cmd == "--version" {
        println!("rr {}", env!("CARGO_PKG_VERSION"));
        return ExitCode::SUCCESS;
    }
    if cmd == "serve" {
        let (root, start) = match rest {
            [root] => (root.as_str(), ""),
            [root, start] => (root.as_str(), start.as_str()),
            _ => return usage("serve needs a folder (and a page in it to open)"),
        };
        return match serve(Path::new(root), start) {
            Ok(()) => ExitCode::SUCCESS,
            Err(e) => {
                say::tell(&format!("serve error: {e}"));
                ExitCode::from(1)
            }
        };
    }
    let mut recipe = None;
    let mut flags = std::collections::HashMap::new();
    let mut it = rest.iter();
    while let Some(a) = it.next() {
        match a.as_str() {
            "-o" | "--out" | "--player" | "--fl0wers" | "--kimilti" | "--sculta" => match it.next()
            {
                Some(v) => {
                    flags.insert(if a == "-o" { "--out" } else { a.as_str() }, v.clone());
                }
                None => return usage(&format!("{a} needs a value")),
            },
            s if s.starts_with('-') => return usage(&format!("unknown option {s}")),
            s if recipe.is_none() => recipe = Some(PathBuf::from(s)),
            s => return usage(&format!("unexpected argument {s}")),
        }
    }
    let Some(recipe) = recipe else {
        return usage("missing recipe file");
    };
    let r = match load(&recipe) {
        Ok(r) => r,
        Err(e) => {
            say::tell(&format!("recipe error: {e}"));
            return ExitCode::from(1);
        }
    };
    match cmd {
        "check" => {
            print!("{}", summary(&r));
            ExitCode::SUCCESS
        }
        "build" => {
            let Some(out) = flags.get("--out") else {
                return usage("build needs -o <dir>");
            };
            let o = Opts {
                out: out.into(),
                player: flags
                    .get("--player")
                    .map_or("players/thin/pkg".into(), PathBuf::from),
                fl0wers: tool(
                    flags.get("--fl0wers").map(String::as_str),
                    &["RR_FL0WERS"],
                    "fl0wers",
                ),
                kimilti: tool(
                    flags.get("--kimilti").map(String::as_str),
                    &["RR_KIMILTI"],
                    "kimilti",
                ),
                sculta: flags
                    .get("--sculta")
                    .cloned()
                    .or_else(|| {
                        ["RR_SCULTA", "SCULTA"]
                            .iter()
                            .find_map(|v| env::var(v).ok())
                    })
                    .or_else(|| beside("sculta")),
            };
            eprint!("{}", summary(&r));
            match build(&recipe, &r, &o) {
                Ok(()) => ExitCode::SUCCESS,
                Err(e) => {
                    say::tell(&format!("build error: {e}"));
                    ExitCode::from(1)
                }
            }
        }
        c => usage(&format!("unknown command {c}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recipes_can_be_written_in_three_languages() {
        let en = "name='Night'\n[map]\nosm='a'\nseason='autumn'\n[light]\ntime='night'\n[[crowd]]\nmodel='w.kimilti'\ncount=40\nchasers=5\nchaser_look='zombie'";
        let tr = "ad='Night'\n[harita]\nosm='a'\nmevsim='sonbahar'\n[isik]\nsaat='gece'\n[[kalabalik]]\nmodel='w.kimilti'\nsayi=40\nkovalayanlar=5\nkovalayan_gorunusu='zombi'";
        let uk = "\"назва\"='Night'\n[\"мапа\"]\nosm='a'\n\"пора_року\"='осінь'\n[\"світло\"]\n\"час\"='ніч'\n[[\"натовп\"]]\nmodel='w.kimilti'\n\"кількість\"=40\n\"переслідувачі\"=5\n\"вигляд_переслідувачів\"='зомбі'";
        for text in [en, tr, uk] {
            let mut r: Recipe = toml::from_str(text).unwrap();
            same_words(&mut r);
            assert_eq!(r.name, "Night");
            assert_eq!(r.map.season.as_deref(), Some("autumn"), "{text}");
            assert!(r.light.night(), "{text}");
            assert_eq!(r.crowd[0].count, 40);
            assert_eq!(r.crowd[0].chasers, 5);
            assert_eq!(r.crowd[0].chaser_look.as_deref(), Some("zombi"), "{text}");
        }
    }

    #[test]
    fn people_say_their_lines_and_doors_need_keys() {
        let text = "name='a'\n[map]\nosm='a'\n\
            [[esya]]\nad='imam'\ntur='kişi'\nder=['Selam.', 'Anahtar doğuda.']\n\
            [[esya]]\nad='kapı'\ntur='bölge'\ngerekli='anahtar'\n\
            [[esya]]\nad='anahtar'\n\
            [[kural]]\nne_zaman='ulaştı kapı'\nyap=['kazan']";
        let r: Recipe = toml::from_str(text).unwrap();
        let s = script_text(&r.thing, &r.rule, &[[0.0; 3]; 3]).unwrap();
        assert!(
            s.contains("thing imam zone 0.00 0.00 0.00 shown person\n"),
            "{s}"
        );
        assert!(
            s.contains("thing kapı zone 0.00 0.00 0.00 shown needs anahtar\n"),
            "{s}"
        );
        assert!(
            s.contains("rule reached imam => say İmam: Selam.; say İmam: Anahtar doğuda.\n"),
            "{s}"
        );
        let sc = rr_play::script::Script::parse(&s).unwrap();
        assert!(sc.things[0].person);
        // Only a person says things.
        let bad: Recipe =
            toml::from_str("name='a'\n[map]\nosm='a'\n[[thing]]\nname='kapı'\nsays='x'").unwrap();
        assert!(script_text(&bad.thing, &bad.rule, &[[0.0; 3]]).is_err());
    }

    #[test]
    fn an_empty_field_is_flat_ground_to_walk_on() {
        let m = field(100.0, Some("winter"));
        assert_eq!(m.positions.len(), 100 * 4, "10 m squares");
        assert!(m.positions.iter().all(|p| p[1] == 0.0));
        assert_eq!(m.groups.len(), 2);
        let (ground, _) = ground_grid(&m).unwrap();
        let open = (0..ground.w * ground.h)
            .filter(|&i| ground.walkable(i))
            .count();
        assert!(open as f32 * CELL * CELL > 0.9 * 100.0 * 100.0, "{open}");
        let r: Recipe = toml::from_str("name='a'\n[harita]\nalan=300").unwrap();
        assert_eq!(r.map.field, Some(300.0));
    }

    #[test]
    fn served_files_stay_in_their_folder() {
        let root = std::env::temp_dir().join("rr-serve-test");
        fs::create_dir_all(root.join("oyun")).unwrap();
        fs::write(root.join("oyun/index.html"), "x").unwrap();
        fs::write(root.join("a b.js"), "x").unwrap();
        assert_eq!(
            file_for(&root, "/oyun/?p=1"),
            Some(root.join("oyun/index.html"))
        );
        assert_eq!(file_for(&root, "/a%20b.js"), Some(root.join("a b.js")));
        assert_eq!(file_for(&root, "/../etc/passwd"), None);
        assert_eq!(file_for(&root, "/%2e%2e/x"), None);
        assert_eq!(file_for(&root, "/yok.js"), None);
        assert_eq!(content_type(Path::new("rr_bg.wasm")), "application/wasm");
    }

    #[test]
    fn base64_matches_known_values() {
        assert_eq!(base64(b""), "");
        assert_eq!(base64(b"f"), "Zg==");
        assert_eq!(base64(b"fo"), "Zm8=");
        assert_eq!(base64(b"foo"), "Zm9v");
        assert_eq!(base64(b"foobar"), "Zm9vYmFy");
    }

    #[test]
    fn example_recipe_loads() {
        let r = load(Path::new(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../games/mahalle/recipe.toml"
        )))
        .unwrap();
        assert_eq!(r.crowd[0].count, 100);
        assert!(summary(&r).contains("Mahalle"));
    }

    #[test]
    fn physics_recipe_loads_and_is_checked() {
        let r = load(Path::new(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../games/kutu-yagmuru/recipe.toml"
        )))
        .unwrap();
        assert!(r.physics.as_ref().is_some_and(|p| p.boxes > 0));
        assert!(summary(&r).contains("Rapier"));
        let bad =
            toml::from_str::<Recipe>("name='x'\n[map]\nosm='a'\n[physics]\nbox_size=0").unwrap();
        assert!(bad.physics.unwrap().box_size == 0.0); // parses; load() refuses it
    }

    #[test]
    fn sound_settings_are_read_and_checked() {
        let r: Recipe =
            toml::from_str("name='x'\n[map]\nosm='a'\n[sound]\nambient='wind'").unwrap();
        assert!(r.sound.on && r.sound.ambient == "wind" && summary(&r).contains("Sound: wind"));
        let r: Recipe = toml::from_str("name='x'\n[map]\nosm='a'\n[sound]\non=false").unwrap();
        assert!(!r.sound.on);
        let r: Recipe = toml::from_str("name='x'\n[map]\nosm='a'").unwrap();
        assert!(r.sound.on && r.sound.ambient == "city" && r.sound.music);
        let r: Recipe = toml::from_str("name='x'\n[map]\nosm='a'\n[sound]\nmusic=false").unwrap();
        assert!(!r.sound.music && summary(&r).contains("no music"));
    }

    #[test]
    fn weather_is_read_and_checked() {
        let r: Recipe =
            toml::from_str("name='x'\n[map]\nosm='a'\n[weather]\nkind='yağmur'\namount=0.5")
                .unwrap();
        assert_eq!(r.weather.falls(), Some("rain"));
        assert!(summary(&r).contains("Weather: rain (50%)"));
        let r: Recipe = toml::from_str("name='x'\n[map]\nosm='a'").unwrap();
        assert_eq!(r.weather.falls(), None);
        assert!(!summary(&r).contains("Weather"));
        let r: Recipe = toml::from_str("name='x'\n[map]\nosm='a'\n[weather]\nkind='hail'").unwrap();
        assert!(r.weather.check().unwrap_err().contains("weather"));
        let r: Recipe =
            toml::from_str("name='x'\n[map]\nosm='a'\n[weather]\nkind='kar'\namount=2").unwrap();
        assert!(r.weather.check().unwrap_err().contains("amount"));
    }

    #[test]
    fn lamps_stand_by_the_walls_apart_and_out_of_the_way() {
        let glb = fs::read(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../assets/test/map.glb"
        ))
        .unwrap();
        let map = map_from_glb(&glb).unwrap();
        let (mut g, sky) = ground_grid(&map).unwrap();
        let before = g.clone();
        let lamps = lamp_places(&mut g, &sky);
        assert!(!lamps.is_empty());
        for (k, l) in lamps.iter().enumerate() {
            let i = before.cell_of([l[0], l[2]]).unwrap();
            // It stood on walkable ground at that height, which nobody walks through now.
            assert!(before.walkable(i) && !g.walkable(i));
            assert!((before.heights[i] - l[1]).abs() < 1e-4);
            for m in &lamps[k + 1..] {
                let d = ((l[0] - m[0]).powi(2) + (l[2] - m[2]).powi(2)).sqrt();
                assert!(d >= LAMP_SPACING - 1e-3, "lamps {d} m apart");
            }
        }
        // Only those cells changed: the ground stays as walkable as it was, less one cell a lamp.
        let lost = (0..g.heights.len())
            .filter(|&i| before.walkable(i) && !g.walkable(i))
            .count();
        assert_eq!(lost, lamps.len());
    }

    #[test]
    fn gems_are_spread_over_reachable_ground() {
        let glb = fs::read(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../assets/test/map.glb"
        ))
        .unwrap();
        let (g, _) = ground_grid(&map_from_glb(&glb).unwrap()).unwrap();
        let start = start_places(&g, 1.0, 1)[0];
        let gems = rr_play::rules::gem_places(&g, start, 12, 1e6);
        assert_eq!(gems.len(), 12);
        let mut nearest = f32::MAX;
        for (k, a) in gems.iter().enumerate() {
            let i = g.cell_of([a[0], a[2]]).unwrap();
            assert!(g.walkable(i) && (g.heights[i] - a[1]).abs() < 1e-4);
            assert!((a[0] - start[0]).hypot(a[2] - start[1]) >= 15.0);
            for b in &gems[k + 1..] {
                nearest = nearest.min((a[0] - b[0]).hypot(a[2] - b[2]));
            }
        }
        assert!(nearest > 5.0, "gems only {nearest} m apart");
        // The same every time.
        assert_eq!(gems, rr_play::rules::gem_places(&g, start, 12, 1e6));
        // With a clock: near enough for a good run to fit.
        let (near, secs) = rr_play::rules::gems_for(&g, start, 12, Some(120.0), 5.0);
        assert_eq!(near.len(), 12);
        assert!(secs <= 84.0, "a good run takes {secs} s");
        assert!(secs < rr_play::rules::gem_run(start, &gems, 5.0));
    }

    #[test]
    fn things_and_rules_are_read_and_checked() {
        let r: Recipe = toml::from_str(include_str!("../../games/anahtar/recipe.toml")).unwrap();
        assert_eq!((r.thing.len(), r.rule.len()), (2, 4));
        assert_eq!(r.thing[1].kind().unwrap(), "zone");
        assert_eq!(r.thing[0].metres().unwrap(), 200.0);
        let text = script_text(&r.thing, &r.rule, &[[1.0, 0.0, 2.0], [3.0, 0.0, 4.0]]).unwrap();
        assert!(text.starts_with("thing anahtar item 1.00 0.00 2.00 shown\nthing kapı zone"));
        assert!(text.contains("rule aldı anahtar => göster kapı; söyle Anahtarı buldun!"));
        // A rule naming a thing that is not there, and a word it does not know.
        let bad = |when: &str, then: &str| {
            script_text(
                &r.thing,
                &[Rule {
                    when: when.into(),
                    then: vec![then.into()],
                }],
                &[[0.0; 3]; 2],
            )
            .unwrap_err()
        };
        assert!(bad("aldı altın", "kazan").contains("altın"));
        assert!(bad("aldı anahtar", "uç").contains("unknown"));
        assert!(bad("aldı anahtar", "söyle a; b").contains("no ;"));
        // Models for things: a Sculta-TR, kımıltı or .glb file that is there.
        let dir = std::env::temp_dir().join("rr-looks-test");
        fs::create_dir_all(&dir).unwrap();
        fs::write(dir.join("a"), "").unwrap();
        fs::write(dir.join("k.png"), "").unwrap();
        let f = dir.join("recipe.toml");
        for (body, says) in [
            ("ejder = 'a'", "zombi, polis"),
            ("kedi = 'yok.kimilti'", "not found"),
            ("zombi = 'yok.kimilti'", "not found"),
            ("zombi = 'k.png'", ".kimilti or .glb"),
        ] {
            fs::write(&f, format!("name='x'\n[map]\nosm='a'\n[bodies]\n{body}")).unwrap();
            let e = load(&f).unwrap_err();
            assert!(e.contains(says), "{e}");
        }
        for (look, says) in [
            ("'yok.sculta'", "not found"),
            ("'k.png'", ".sculta, .kimilti or .glb"),
        ] {
            fs::write(
                &f,
                format!("name='x'\n[map]\nosm='a'\n[looks]\n\"kapı\" = {look}"),
            )
            .unwrap();
            let e = load(&f).unwrap_err();
            assert!(e.contains(says), "{e}");
        }
    }

    #[test]
    fn goals_are_read_and_checked() {
        let r: Recipe = toml::from_str(
            "name='x'\n[map]\nosm='a'\n[player]\nmodel='p.kimilti'\n[goal]\ncollect=5\ntime=90\nlives=3",
        )
        .unwrap();
        let g = r.goal.as_ref().unwrap();
        assert!(g.check(true, false).is_ok());
        assert!(summary(&r).contains("Goal: collect 5 gems in 90 s, 3 lives"));
        assert!(g.check(false, false).unwrap_err().contains("[player]"));
        let r: Recipe = toml::from_str("name='x'\n[map]\nosm='a'\n[goal]\ncollect=0").unwrap();
        assert!(
            r.goal
                .unwrap()
                .check(true, false)
                .unwrap_err()
                .contains("collect")
        );
        // Holding out (nothing to collect, a clock) and getting somewhere.
        let r: Recipe = toml::from_str(
            "name='x'\n[map]\nosm='a'\n[player]\nmodel='p.kimilti'\n[[crowd]]\nmodel='w.kimilti'\ncount=40\nchasers=6\n[goal]\ncollect=0\ntime=120\nlives=3",
        )
        .unwrap();
        assert!(r.goal.as_ref().unwrap().check(true, false).is_ok());
        let s = summary(&r);
        assert!(
            s.contains("Chasers: 6 of the walkers") && s.contains("Goal: hold out for 120 s"),
            "{s}"
        );
        let r: Recipe =
            toml::from_str("name='x'\n[map]\nosm='a'\n[goal]\nreach=true\ntime=90").unwrap();
        assert!(r.goal.as_ref().unwrap().check(true, false).is_ok());
        assert!(summary(&r).contains("Goal: get to a place far away in 90 s"));
        let r: Recipe =
            toml::from_str("name='x'\n[map]\nosm='a'\n[goal]\ncollect=6\nordered=true").unwrap();
        assert!(summary(&r).contains("Goal: a race through 6 checkpoints"));
        let dir = std::env::temp_dir().join("rr-chasers-test");
        std::fs::create_dir_all(&dir).unwrap();
        let f = dir.join("recipe.toml");
        std::fs::write(dir.join("a"), "").unwrap();
        std::fs::write(dir.join("w.kimilti"), "").unwrap();
        for (crowd, says) in [
            ("count=4\nchasers=6", "no more than count"),
            ("count=40\nchasers=6", "need a [player]"),
        ] {
            std::fs::write(
                &f,
                format!("name='x'\n[map]\nosm='a'\n[[crowd]]\nmodel='w.kimilti'\n{crowd}"),
            )
            .unwrap();
            let e = load(&f).unwrap_err();
            assert!(e.contains(says), "{crowd}: {e}");
        }
    }

    #[test]
    fn every_source_file_carries_the_copyright_line() {
        // Apache-2.0, section 4(c): the lines are kept by whoever changes the code, so every file
        // has to start with them.
        fn walk(dir: &Path, out: &mut Vec<std::path::PathBuf>) {
            for e in fs::read_dir(dir).into_iter().flatten().flatten() {
                let p = e.path();
                let name = p.file_name().and_then(|n| n.to_str()).unwrap_or("");
                if p.is_dir() {
                    if ![
                        "target",
                        "out",
                        "dist",
                        "pkg",
                        "pkg-physics",
                        ".git",
                        "node_modules",
                    ]
                    .contains(&name)
                    {
                        walk(&p, out);
                    }
                } else if name.ends_with(".rs") {
                    out.push(p);
                }
            }
        }
        let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("..");
        let mut files = Vec::new();
        walk(&root, &mut files);
        assert!(files.len() > 40, "{}", files.len());
        for f in files {
            let text = fs::read_to_string(&f).unwrap();
            let head: Vec<&str> = text.lines().take(2).collect();
            let head = head.join("\n");
            assert!(
                head.contains("Copyright 2026 Kaan Aykol and the Tellforge contributors")
                    && head.contains("SPDX-License-Identifier: Apache-2.0"),
                "{} has no copyright line",
                f.display()
            );
        }
    }

    #[test]
    fn every_game_carries_tellforges_notice() {
        let out = std::env::temp_dir().join(format!("rr-notice-{}", std::process::id()));
        fs::create_dir_all(&out).unwrap();
        notice(&out).unwrap();
        let n = fs::read_to_string(out.join("NOTICE")).unwrap();
        assert!(n.contains("Tellforge") && n.contains("https://github.com/cykaan/tellforge"));
        assert_eq!(
            n,
            fs::read_to_string(Path::new(env!("CARGO_MANIFEST_DIR")).join("../NOTICE")).unwrap()
        );
        fs::remove_dir_all(&out).ok();
    }

    #[test]
    fn games_credit_the_data_they_are_made_of() {
        let games = Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../games"));
        let read = |g: &str| -> Recipe {
            toml::from_str(&fs::read_to_string(games.join(g).join("recipe.toml")).unwrap()).unwrap()
        };
        // Fl0wers' made-up sample town: nothing to credit.
        assert!(credits(&games.join("mahalle"), &read("mahalle")).is_empty());
        // Malatya from OpenStreetMap, hills from Copernicus.
        let c = credits(&games.join("tepe"), &read("tepe"));
        assert_eq!(c.len(), 2, "{c:?}");
        assert!(c[0].contains("OpenStreetMap") && c[1].contains("Copernicus"));
        // A map by place name comes from OpenStreetMap too.
        let r: Recipe = toml::from_str("name='x'\n[map]\nplace='Malatya'").unwrap();
        assert!(credits(Path::new("."), &r)[0].contains("OpenStreetMap"));
    }

    #[test]
    fn roads_are_found_on_the_test_town() {
        let glb = fs::read(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../assets/test/map.glb"
        ))
        .unwrap();
        let map = map_from_glb(&glb).unwrap();
        let (g, _) = ground_grid(&map).unwrap();
        let roads = road_cells(&map, &g);
        let n = roads.iter().filter(|b| **b).count();
        let walk = g.heights.iter().filter(|h| !h.is_nan()).count();
        eprintln!("{n} road cells of {walk} walkable");
        // Some of the ground is road, not all of it, and every road cell can be stood on.
        assert!(n > 100 && n < walk, "{n} of {walk}");
        assert!(roads.iter().enumerate().all(|(i, r)| !r || g.walkable(i)));
        let r: Recipe = toml::from_str("name='x'\n[map]\nosm='a'\n[traffic]\ncars=12").unwrap();
        assert!(summary(&r).contains("Traffic: 12 cars"));
    }

    #[test]
    fn night_is_read_and_checked() {
        let r: Recipe = toml::from_str("name='x'\n[map]\nosm='a'\n[light]\ntime='gece'").unwrap();
        assert!(r.light.night() && r.light.lamps && summary(&r).contains("Light: night"));
        let r: Recipe = toml::from_str("name='x'\n[map]\nosm='a'\n[light]\ntime='dusk'").unwrap();
        assert!(r.light.check().unwrap_err().contains("day or night"));
        let r: Recipe = toml::from_str("name='x'\n[map]\nosm='a'").unwrap();
        assert!(!r.light.night() && r.light.lamps && r.light.smooth);
        let r: Recipe = toml::from_str("name='x'\n[map]\nosm='a'\n[light]\nsmooth=false").unwrap();
        assert!(!r.light.smooth && summary(&r).contains("rough edges"));
        let r: Recipe = toml::from_str("name='x'\n[map]\nosm='a'\n[light]\ndetail=false").unwrap();
        assert!(!r.light.detail && summary(&r).contains("plain surfaces"));
    }

    #[test]
    fn shadows_can_be_turned_off() {
        let r: Recipe = toml::from_str("name='x'\n[map]\nosm='a'\n[light]\nshadows=false").unwrap();
        assert!(!r.light.shadows && summary(&r).contains("no shadows"));
        let r: Recipe = toml::from_str("name='x'\n[map]\nosm='a'").unwrap();
        assert!(r.light.shadows);
    }

    #[test]
    fn unknown_keys_are_refused() {
        let e = toml::from_str::<Recipe>("name='x'\n[map]\nosm='a'\nseasn='winter'").unwrap_err();
        assert!(e.to_string().contains("seasn"));
    }

    #[test]
    fn test_map_shrinks_and_reads_back() {
        let glb = fs::read(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../assets/test/map.glb"
        ))
        .unwrap();
        let m = map_from_glb(&glb).unwrap();
        assert_eq!(m.indices.len(), 110_568);
        let packed = gzip(&rr_format::encode(&m));
        assert!(packed.len() * 10 < glb.len(), "{} bytes", packed.len());
        assert_eq!(
            rr_format::decode(&rr_format::encode(&m)).unwrap().indices,
            m.indices
        );
    }

    #[test]
    fn test_walker_converts_with_its_animation() {
        let glb = fs::read(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../assets/test/walker.glb"
        ))
        .unwrap();
        let m = model_from_glb(&glb).unwrap();
        assert_eq!(m.nodes.len(), 12);
        assert_eq!(
            m.parts.iter().map(|p| p.vertices.len()).sum::<usize>(),
            3204
        );
        assert_eq!(m.clips.len(), 1);
        assert!(!m.clips[0].channels.is_empty());
        assert_eq!(
            rr_format::decode_model(&rr_format::encode_model(&m)).unwrap(),
            m
        );
    }

    /// Physics on the real test town: 200 boxes, 15 seconds.
    #[test]
    fn boxes_land_in_the_test_town() {
        let glb = fs::read(concat!(
            env!("CARGO_MANIFEST_DIR"),
            "/../assets/test/map.glb"
        ))
        .unwrap();
        let map = map_from_glb(&glb).unwrap();
        let drop = rr_physics::Drop {
            count: 200,
            ..Default::default()
        };
        let t = std::time::Instant::now();
        let mut w = rr_physics::World::new(&map, &drop).unwrap();
        let built = t.elapsed();
        for _ in 0..15 * 60 {
            w.advance(1.0 / 60.0);
        }
        let mut poses = Vec::new();
        w.box_poses(&mut poses);
        let ground = map.positions.iter().map(|p| p[1]).fold(f32::MAX, f32::min);
        let lowest = poses.iter().map(|p| p.0[1]).fold(f32::MAX, f32::min);
        eprintln!(
            "built in {built:?}, 15 s simulated in {:?}, lowest box {lowest:.2} m, {} still moving",
            t.elapsed() - built,
            w.awake()
        );
        assert!(
            lowest > ground - 0.5,
            "a box fell through the map ({lowest} < {ground})"
        );
        assert!(
            poses.iter().all(|p| p.0[1] < 60.0),
            "every box has come down"
        );
    }

    /// The test town's ground: streets walkable, roofs and the park under the trees not, all in
    /// one piece, and the walkers' starts on it.
    #[test]
    fn ground_of_the_test_town() {
        let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../assets/test/");
        let map = map_from_glb(&fs::read(format!("{dir}map.glb")).unwrap()).unwrap();
        let mut model = model_from_glb(&fs::read(format!("{dir}walker.glb")).unwrap()).unwrap();
        direct(&mut model, &crowd("")).unwrap();
        let t = std::time::Instant::now();
        let (g, sky) = ground_grid(&map).unwrap();
        let walkable = g.heights.iter().filter(|h| !h.is_nan()).count();
        eprintln!(
            "{} x {} cells, {walkable} walkable, in {:?}",
            g.w,
            g.h,
            t.elapsed()
        );
        assert!(walkable * 2 > g.w * g.h, "most of the town is open ground");
        assert!(
            g.heights.iter().all(|h| h.is_nan() || h.abs() < 1.0),
            "nothing walkable up high (roofs)"
        );
        // Under the trees too, but never inside a building: whoever is under cover can get out
        // from under it within a few steps.
        let open = |i: usize| sky[i / 8] >> (i % 8) & 1 == 1;
        let covered: Vec<usize> = (0..g.w * g.h)
            .filter(|&i| g.walkable(i) && !open(i))
            .collect();
        eprintln!("{} cells under or beside trees", covered.len());
        assert!(covered.len() > 300);
        for &i in &covered {
            let way_out = (1..=8usize).any(|d| {
                [
                    i.checked_sub(d),
                    Some(i + d),
                    i.checked_sub(d * g.w),
                    Some(i + d * g.w),
                ]
                .into_iter()
                .flatten()
                .any(|j| g.walkable(j) && open(j))
            });
            assert!(way_out, "cell {i} looks like the inside of a building");
        }
        let starts = start_places(&g, 16.0, 1000);
        assert!(starts.len() >= 400, "{} starts", starts.len());
        let packed = gzip(&rr_nav::encode(&g));
        eprintln!("ground file {} bytes gzipped", packed.len());
        assert!(packed.len() < 5_000);
        let v = walk_speed(&model);
        assert!((1.0..4.0).contains(&v), "walking speed {v}");
    }

    /// Footsteps of the test walker on the test town: about two a second each, on the ground.
    #[test]
    fn footsteps_of_walkers() {
        let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../assets/test/");
        let map = map_from_glb(&fs::read(format!("{dir}map.glb")).unwrap()).unwrap();
        let mut model = model_from_glb(&fs::read(format!("{dir}walker.glb")).unwrap()).unwrap();
        direct(&mut model, &crowd("")).unwrap();
        let (g, _) = ground_grid(&map).unwrap();
        let starts = start_places(&g, 16.0, 50);
        let check = g.clone();
        let mut ws = rr_play::Walkers::own_way(&model, g, &starts, walk_speed(&model));
        let (mut steps, mut all) = (Vec::new(), Vec::new());
        for f in 0..600 {
            ws.update(f as f32 / 60.0, 1.0 / 60.0);
            steps.clear();
            ws.footsteps(&mut steps);
            if f > 60 {
                all.extend(steps.iter().copied());
            }
        }
        let per_second = all.len() as f32 / 50.0 / 9.0;
        let off = all
            .iter()
            .filter(|p| {
                check
                    .height_at([p.x, p.z])
                    .is_some_and(|y| (p.y - y).abs() > 0.2)
            })
            .count();
        eprintln!(
            "{per_second:.2} steps a second per walker, {off} of {} off the ground",
            all.len()
        );
        assert!(
            (1.0..5.0).contains(&per_second),
            "{per_second} steps a second"
        );
        assert!(
            off * 20 < all.len(),
            "{off} of {} footsteps not on the ground",
            all.len()
        );
    }

    /// What walkers finding their own way cost per frame, on the test town (native, release).
    /// How walkers move, frame by frame: jumps (farther in a frame than they can walk), going
    /// sideways (more than 40° off the way they face while walking), and walking on the spot.
    fn crowd_motion(spacing: f32, count: usize) -> (f32, f32, f32, usize) {
        let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../assets/test/");
        let map = map_from_glb(&fs::read(format!("{dir}map.glb")).unwrap()).unwrap();
        let mut model = model_from_glb(&fs::read(format!("{dir}walker.glb")).unwrap()).unwrap();
        direct(&mut model, &crowd("")).unwrap();
        let (g, _) = ground_grid(&map).unwrap();
        let speed = walk_speed(&model);
        let starts = start_places(&g, spacing, count);
        let mut c = rr_nav::Crowd::new(&g, &starts, speed, 7);
        let dt = 1.0 / 60.0;
        let (mut jumps, mut side, mut spot, mut moving, mut all) =
            (0usize, 0usize, 0usize, 0usize, 0usize);
        let mut biggest = 0.0f32;
        let mut yjumps = 0usize;
        for f in 0..1800 {
            let before: Vec<([f32; 2], f32)> = c.walkers.iter().map(|w| (w.pos, w.y)).collect();
            c.step(&g, dt);
            if f < 60 {
                continue;
            }
            for (w, (p, y0)) in c.walkers.iter().zip(&before) {
                let (dx, dz) = (w.pos[0] - p[0], w.pos[1] - p[1]);
                let d = dx.hypot(dz);
                if (w.y - y0).abs() > 0.25 {
                    yjumps += 1;
                }
                all += 1;
                biggest = biggest.max(d);
                if d > speed * dt * 2.0 + 0.02 {
                    jumps += 1;
                }
                if d / dt > 0.5 * speed {
                    moving += 1;
                    let face = [w.yaw.sin(), w.yaw.cos()];
                    if (face[0] * dx + face[1] * dz) / d < 40f32.to_radians().cos() {
                        side += 1;
                    }
                } else {
                    spot += 1;
                }
            }
        }
        eprintln!(
            "{} walkers {spacing} m apart: up or down jumps {yjumps}, jumps {jumps} of {all} (biggest {biggest:.2} m in a frame), sideways {side} of {moving} moving, slow or still {spot} of {all}",
            c.walkers.len()
        );
        (
            jumps as f32 / all as f32,
            side as f32 / moving.max(1) as f32,
            spot as f32 / all as f32,
            c.walkers.len(),
        )
    }

    #[test]
    fn the_walker_faces_where_its_legs_carry_it() {
        let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../assets/test/");
        let mut model = model_from_glb(&fs::read(format!("{dir}walker.glb")).unwrap()).unwrap();
        direct(&mut model, &crowd("")).unwrap();
        let (facing, legs) = rr_play::stride(&model).unwrap();
        // kımıltı models face along one of their own axes.
        let off_axis = facing.x.abs().min(facing.z.abs());
        assert!(off_axis < 0.09, "faces {facing:?}");
        assert!((0.8..2.5).contains(&legs), "legs carry it {legs} m/s");
        assert_eq!(walk_speed(&model), legs);
    }

    #[test]
    fn walkers_move_the_way_they_face() {
        for (spacing, count) in [(16.0, 50), (4.0, 300)] {
            let (jumps, side, _, _) = crowd_motion(spacing, count);
            assert_eq!(jumps, 0.0);
            assert!(
                side < 0.05,
                "{:.1}% of moving frames sideways",
                side * 100.0
            );
        }
    }

    #[test]
    fn own_way_cost_per_frame() {
        let dir = concat!(env!("CARGO_MANIFEST_DIR"), "/../assets/test/");
        let map = map_from_glb(&fs::read(format!("{dir}map.glb")).unwrap()).unwrap();
        let mut model = model_from_glb(&fs::read(format!("{dir}walker.glb")).unwrap()).unwrap();
        direct(&mut model, &crowd("")).unwrap();
        let (g, _) = ground_grid(&map).unwrap();
        let starts = start_places(&g, 16.0, 400);
        let mut ws = rr_play::Walkers::own_way(&model, g, &starts, walk_speed(&model));
        let t = std::time::Instant::now();
        let frames = 600;
        for f in 0..frames {
            ws.update(f as f32 / 60.0, 1.0 / 60.0);
        }
        let ms = t.elapsed().as_secs_f64() * 1000.0 / frames as f64;
        eprintln!("400 walkers: {ms:.2} ms per frame");
        assert!(ms < 8.0);
    }

    /// A model with three clips: one that loops, two that do not.
    fn actor() -> rr_format::Model {
        let clip = |name: &str, looped, seconds| rr_format::Clip {
            name: name.into(),
            looped,
            seconds,
            channels: vec![],
        };
        rr_format::Model {
            clips: vec![
                clip("bekle", true, 3.0),
                clip("vur", false, 0.6),
                clip("koş 2", true, 0.7),
            ],
            ..Default::default()
        }
    }

    fn crowd(more: &str) -> Crowd {
        toml::from_str(&format!("model='a.kimilti'\n{more}")).unwrap()
    }

    #[test]
    fn recipe_says_what_the_model_plays() {
        let mut m = actor();
        direct(
            &mut m,
            &crowd("play=['koş 2', 'vur', 'koş 2 1.5']\nagain=false"),
        )
        .unwrap();
        let names: Vec<_> = m.clips.iter().map(|c| c.name.as_str()).collect();
        assert_eq!(names, ["vur", "koş 2"], "only what is played is packed");
        let steps: Vec<_> = m.show.steps.iter().map(|s| (s.clip, s.seconds)).collect();
        assert_eq!(steps, [(1, 0.7), (0, 0.6), (1, 1.5)]);
        assert!(!m.show.again && m.show.blend == 0.2);

        // Nothing said: the first clip, over and over.
        let mut m = actor();
        m.clips.remove(0);
        direct(&mut m, &crowd("")).unwrap();
        assert!(m.clips.len() == 1 && m.clips[0].looped && m.show.again);

        for (play, want) in [
            ("play=['uç']", "it has: bekle, vur"),
            ("play=['vur 0']", "0.05"),
            ("play=['vur nan']", "0.05"),
        ] {
            let e = direct(&mut actor(), &crowd(play)).unwrap_err();
            assert!(e.contains(want), "{play}: {e}");
        }
    }

    #[test]
    fn player_gets_its_clips_in_order() {
        let player = |more: &str| -> Player {
            toml::from_str(&format!("model='a.kimilti'\n{more}")).unwrap()
        };
        let e = cast(&mut actor(), &player("")).unwrap_err();
        assert!(e.contains("no clip \"yürü\"; it has: bekle, vur"), "{e}");
        // These clips do not move at all.
        let e = cast(&mut actor(), &player("walk='bekle'\nrun='koş 2'")).unwrap_err();
        assert!(e.contains("on the spot"), "{e}");
        let e = cast(
            &mut actor(),
            &player("walk='bekle'\nrun='koş 2'\nactions=['vur 50']"),
        )
        .unwrap_err();
        assert!(e.contains("20 metres"), "{e}");
        assert_eq!(find_clip(&actor(), "vur 1.5"), Ok((1, Some(1.5))));
        assert_eq!(find_clip(&actor(), "koş 2"), Ok((2, None)));
    }

    #[test]
    fn channels_that_never_change_are_left_out() {
        let rest = rr_format::Node {
            parent: None,
            translation: [1.0, 2.0, 3.0],
            rotation: [0.0, 0.0, 0.0, 1.0],
            scale: [1.0; 3],
        };
        let ch = |values: Vec<f32>| rr_format::Channel {
            node: 0,
            path: rr_format::Path::Translation,
            times: vec![0.0, 1.0],
            values,
        };
        assert!(still(&mut ch(vec![1.0, 2.0, 3.0, 1.0, 2.0, 3.0]), &rest));
        let mut moved = ch(vec![4.0, 2.0, 3.0, 4.0, 2.0, 3.0]);
        assert!(!still(&mut moved, &rest) && moved.times.len() == 1);
        let mut moves = ch(vec![1.0, 2.0, 3.0, 1.0, 2.5, 3.0]);
        assert!(!still(&mut moves, &rest) && moves.times.len() == 2);
    }

    #[test]
    fn camera_finds_the_side_with_a_clear_view() {
        // A wall along x, 2 m in front of the crowd (towards +z).
        let wall = rr_format::MapMesh {
            positions: vec![
                [-50.0, 0.0, 2.0],
                [50.0, 0.0, 2.0],
                [50.0, 30.0, 2.0],
                [-50.0, 30.0, 2.0],
            ],
            indices: vec![0, 1, 2, 0, 2, 3],
            groups: vec![],
        };
        let [eye, target] = crowd_view(&wall, &[[-2.0, 0.0, 0.0], [2.0, 0.0, 0.0]]).unwrap();
        assert!(eye[2] < 2.0 && eye[1] > 1.8, "{eye:?}");
        assert_eq!(target, [0.0, 0.9, 0.0]);
    }

    #[test]
    fn names_are_escaped_for_the_page() {
        assert_eq!(json_str("a\"</script>"), "\"a\\\"\\u003c/script>\"");
    }

    #[cfg(unix)]
    #[test]
    fn a_busy_service_is_asked_again() {
        let dir = std::env::temp_dir().join(format!("rr-again-{}", std::process::id()));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        // Fails the first time, works the second.
        let ask = |said: &str| {
            let mut c = Command::new("sh");
            c.current_dir(&dir).args([
                "-c",
                &format!(
                    "echo x >> tries; [ $(wc -l < tries) -ge 2 ] || {{ echo '{said}'; exit 1; }}"
                ),
            ]);
            c
        };
        assert!(run_patiently("map", ask("ERR: place search: expected value"), &[0, 0]).is_ok());
        fs::remove_file(dir.join("tries")).unwrap();
        assert!(run_patiently("map", ask("ERR: no place called that"), &[0, 0]).is_err());
        assert_eq!(fs::read_to_string(dir.join("tries")).unwrap(), "x\n");
        let _ = fs::remove_dir_all(&dir);
    }

    #[test]
    fn a_player_told_in_words_gets_a_model_made_for_it() {
        let mut r: Recipe = toml::from_str(
            "name='a'\n[harita]\nosm='a'\n[oyuncu]\ngorunus='kırmızı şapkalı dev bir şövalye'\n[characters.\"şövalye\"]\nmodel='s.kimilti'\nwalk='yürü2'\nactions=['savur']",
        )
        .unwrap();
        same_words(&mut r);
        told_look(&mut r).unwrap();
        let p = r.player.as_ref().unwrap();
        let text = fs::read_to_string(&p.model).unwrap();
        assert!(text.starts_with("# dev kırmızı şapkalı şövalye"), "{text}");
        assert!(text.contains("--- hareket ---") && text.contains("scale(1.600"));
        // The knight's clips and actions, as the recipe gives them.
        assert_eq!(
            (p.walk.as_str(), p.actions.clone()),
            ("yürü2", vec!["savur".to_string()])
        );
        // Words that say nothing about a character, and no model at all, are told so.
        let mut r: Recipe =
            toml::from_str("name='a'\n[map]\nosm='a'\n[player]\nlook='bir şey'").unwrap();
        assert!(told_look(&mut r).unwrap_err().contains("says nothing"));
        let mut r: Recipe = toml::from_str("name='a'\n[map]\nosm='a'\n[player]\nwalk='x'").unwrap();
        assert!(told_look(&mut r).unwrap_err().contains("model"));
    }
}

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

/// What to collect, in how long, with how many lives.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Goal {
    pub collect: usize,
    pub seconds: Option<f32>,
    pub lives: Option<u32>,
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
    /// Someone to play as.
    pub player: bool,
    pub goal: Option<Goal>,
}

impl Default for Plan {
    fn default() -> Plan {
        Plan {
            base: Base::Mahalle,
            night: false,
            weather: None,
            walkers: 60,
            cars: 0,
            player: false,
            goal: None,
        }
    }
}

/// Lower case the Turkish way (I to ı, İ to i), letters and digits only, split into words.
fn words(text: &str) -> Vec<String> {
    let lower: String = text
        .chars()
        .map(|c| match c {
            'I' => 'ı',
            'İ' => 'i',
            c => c.to_lowercase().next().unwrap_or(c),
        })
        .collect();
    lower
        .split(|c: char| !c.is_alphanumeric())
        .filter(|w| !w.is_empty())
        .map(str::to_string)
        .collect()
}

/// A number written as digits or as Turkish words ("on iki", "yüz"), starting at `words[i]`:
/// its value and how many words it took.
fn number_at(words: &[String], i: usize) -> Option<(usize, usize)> {
    let w = words.get(i)?;
    if let Ok(n) = w.parse::<usize>() {
        return Some((n, 1));
    }
    let unit = |w: &str| {
        let ones = [
            "bir", "iki", "üç", "dört", "beş", "altı", "yedi", "sekiz", "dokuz",
        ];
        ones.iter().position(|o| w == *o).map(|k| k + 1)
    };
    let ten = |w: &str| {
        let tens = [
            "on", "yirmi", "otuz", "kırk", "elli", "altmış", "yetmiş", "seksen", "doksan",
        ];
        tens.iter().position(|t| w == *t).map(|k| (k + 1) * 10)
    };
    if w == "yüz" {
        return Some((100, 1));
    }
    if let Some(t) = ten(w) {
        return match words.get(i + 1).and_then(|n| unit(n)) {
            Some(u) => Some((t + u, 2)),
            None => Some((t, 1)),
        };
    }
    unit(w).map(|u| (u, 1))
}

/// The number just before the word at `i` (the longest one ending there: "on iki taş" is 12), or
/// with one word in between ("12 altın taş").
fn number_before(words: &[String], i: usize) -> Option<usize> {
    for gap in [0, 1] {
        for back in (1..=3).rev() {
            let Some(start) = i.checked_sub(back + gap) else {
                continue;
            };
            if let Some((n, len)) = number_at(words, start)
                && start + len + gap == i
            {
                return Some(n);
            }
        }
    }
    None
}

/// Whether a word is one of these stems with a Turkish ending ("araba" matches "arabalar").
fn is(word: &str, stems: &[&str]) -> bool {
    stems.iter().any(|s| word.starts_with(s))
}

/// Understands a description of a game.
pub fn describe(text: &str) -> Plan {
    let w = words(text);
    let mut p = Plan::default();
    let mut weather_amount = 0.7;
    for (i, word) in w.iter().enumerate() {
        let word = word.as_str();
        // The map.
        if is(word, &["tepe", "yokuş", "malatya", "dağ"]) {
            p.base = Base::Tepe;
        }
        if is(word, &["harabe", "yıkık", "kıyamet", "enkaz"]) {
            p.base = Base::Harabe;
        }
        // Day or night.
        if is(word, &["gece", "akşam", "karanlık"]) {
            p.night = true;
        }
        if is(word, &["gündüz", "sabah", "öğle"]) {
            p.night = false;
        }
        // The weather ("kar" but not "karakter", "karanlık", "karşı").
        if is(word, &["yağmur", "sağanak"]) {
            p.weather = Some(("rain", 0.0));
        }
        if word == "kar" || word == "karı" || is(word, &["karlı", "karla", "kardan", "tipi"]) {
            p.weather = Some(("snow", 0.0));
        }
        if is(word, &["hafif", "çisenti", "biraz"]) {
            weather_amount = 0.4;
        }
        if is(
            word,
            &["şiddetli", "sağanak", "yoğun", "bol", "tipi", "fırtına"],
        ) {
            weather_amount = 1.0;
        }
        if is(word, &["güneş", "açık"]) && p.weather.is_none() {
            weather_amount = 0.7;
        }
        // People.
        if is(word, &["robot", "kişi", "insan", "yaya", "adam"])
            && let Some(n) = number_before(&w, i)
        {
            p.walkers = n;
        }
        if is(word, &["kalabal"]) {
            p.walkers = p.walkers.max(250);
        }
        if is(word, &["tenha", "ıssız", "sessiz", "sakin"]) {
            p.walkers = 15;
        }
        // Cars.
        if is(word, &["araba", "araç", "otomobil"]) {
            p.cars = number_before(&w, i).unwrap_or(12);
        }
        if is(word, &["trafik"]) && p.cars == 0 {
            p.cars = 20;
        }
        if is(word, &["arabasız", "trafiksiz", "araçsız"]) {
            p.cars = 0;
        }
        // Someone to play as.
        if is(word, &["oyna", "karakter", "kahraman", "kontrol", "yönet"]) {
            p.player = true;
        }
        // The goal: gems, a clock, lives.
        if is(
            word,
            &["taş", "elmas", "altın", "hazine", "mücevher", "jeton"],
        ) {
            let n = number_before(&w, i).unwrap_or(10);
            p.goal = Some(Goal {
                collect: n,
                ..p.goal.unwrap_or(Goal {
                    collect: n,
                    seconds: None,
                    lives: None,
                })
            });
        }
        if is(word, &["topla", "bul"]) && p.goal.is_none() {
            p.goal = Some(Goal {
                collect: 10,
                seconds: None,
                lives: None,
            });
        }
        let clock = if is(word, &["dakika", "dk"]) {
            Some(60.0)
        } else if is(word, &["saniye", "sn"]) {
            Some(1.0)
        } else {
            None
        };
        if let (Some(unit), Some(n)) = (clock, number_before(&w, i)) {
            let g = p.goal.get_or_insert(Goal {
                collect: 10,
                seconds: None,
                lives: None,
            });
            g.seconds = Some(n as f32 * unit);
        }
        if (word == "can" || is(word, &["canım", "canı", "canla", "hak"]))
            && let Some(n) = number_before(&w, i)
        {
            let g = p.goal.get_or_insert(Goal {
                collect: 10,
                seconds: None,
                lives: None,
            });
            g.lives = Some(n as u32);
        }
        if is(word, &["yakalan", "kaç", "dokunma", "çarpma"])
            && let Some(g) = &mut p.goal
            && g.lives.is_none()
        {
            g.lives = Some(3);
        }
    }
    if let Some((kind, _)) = p.weather {
        p.weather = Some((kind, weather_amount));
    }
    if p.goal.is_some() {
        p.player = true;
    }
    // Within what the engine and the maps allow.
    p.walkers = p.walkers.clamp(1, 400);
    p.cars = p.cars.min(60);
    if let Some(g) = &mut p.goal {
        g.collect = g.collect.clamp(1, 40);
        g.seconds = g.seconds.map(|s| s.clamp(20.0, 1800.0));
        g.lives = g.lives.map(|l| l.clamp(1, 9));
    }
    p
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
        out.push(if self.cars > 0 {
            format!("{} araba yollarda", self.cars)
        } else {
            "Araba yok".to_string()
        });
        if self.player {
            out.push("Sen bir karakteri oynuyorsun".to_string());
        } else {
            out.push("Sen izliyorsun (oynanan karakter yok)".to_string());
        }
        if let Some(g) = self.goal {
            let mut s = format!("Görev: {} taş topla", g.collect);
            if let Some(t) = g.seconds {
                let (m, sec) = ((t / 60.0) as u32, (t % 60.0) as u32);
                s += &match (m, sec) {
                    (0, s2) => format!(", {s2} saniyede"),
                    (m, 0) => format!(", {m} dakikada"),
                    (m, s2) => format!(", {m} dakika {s2} saniyede"),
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
        parts.push(match (self.goal.is_some(), self.base) {
            (true, _) => "taş avı",
            (false, Base::Tepe) => "tepe",
            (false, Base::Harabe) => "harabe",
            (false, Base::Mahalle) => "mahalle",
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
            "{{\"name\":\"{}\",\"walkers\":{},\"cars\":{},\"night\":{}",
            self.name(),
            self.walkers,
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
                    ",\"goal\":{{\"collect\":{},\"time\":{},\"lives\":{}}}",
                    g.collect,
                    num(g.seconds.map(|t| format!("{t}"))),
                    num(g.lives.map(|l| format!("{l}")))
                );
            }
            None => s += ",\"goal\":null",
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
        assert_eq!(number_at(&w, 0), Some((12, 2)));
        assert_eq!(number_at(&w, 3), Some((25, 1)));
        assert_eq!(number_at(&w, 5), Some((100, 1)));
        assert_eq!(number_at(&w, 7), Some((3, 1)));
        assert_eq!(words("IŞIK İzmir"), vec!["ışık", "izmir"]);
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
                lives: Some(3)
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
        // Nothing understood: the default town.
        assert_eq!(describe("merhaba"), Plan::default());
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
                lives: Some(3)
            })
        );
        let p = describe("harabe, gündüz, hafif yağmur, 120 robot, izle");
        assert_eq!(p.base, Base::Harabe);
        assert_eq!(p.weather, Some(("rain", 0.4)));
        assert!(!p.night && !p.player && p.cars == 0 && p.walkers == 120);
        let p = describe("mahalle, gündüz, açık hava, 60 robot");
        assert!(p.weather.is_none());
    }

    #[test]
    fn limits_hold_and_settings_read_back() {
        let p = describe("5000 robot ve 900 araba, 100 taş, 1 saniye");
        assert_eq!((p.walkers, p.cars), (400, 60));
        let g = p.goal.unwrap();
        assert_eq!((g.collect, g.seconds), (40, Some(20.0)));
        let s = describe("hafif kar, 30 robot, 8 taş topla").settings();
        assert!(s.contains("\"weather\":[\"snow\",0.4]") && s.contains("\"walkers\":30"));
        assert!(s.contains("\"goal\":{\"collect\":8,\"time\":null,\"lives\":null}"));
    }
}

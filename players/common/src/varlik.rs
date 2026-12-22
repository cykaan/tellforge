// Copyright 2026 Kaan Aykol and the Tellforge contributors (github.com/cykaan/tellforge)
// SPDX-License-Identifier: Apache-2.0

//! Beings told by name with no model of them in the game ("dinozor", "a penguin", "слон"): what
//! each looks like is kept in a table (`varliklar.txt`: a body, its measures, its colours and
//! what it has, one line each, with its names in Turkish, English and Ukrainian), and its
//! kımıltı model is made from that: Sculta-TR shapes for the parts, named as kımıltı's figures
//! name them, and the motion of the game's person (two legs) or wolf (four legs).

use std::sync::OnceLock;

use crate::describe::fold;

/// A colour, 0 to 1.
pub type Colour = [f32; 3];

/// How a being stands.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Body {
    /// On two legs, with arms.
    Two,
    /// On four legs, with a neck, a head and a tail.
    Four,
    /// On two legs, its arms wings, with a beak.
    Bird,
    /// No legs to be seen (a snake, a fish): four short ones hidden in its body.
    Legless,
}

/// A being as the table tells it.
#[derive(Clone, Debug)]
pub struct Being {
    /// Its names: Turkish, English, Ukrainian (folded); the first Turkish one is its name.
    pub names: [Vec<String>; 3],
    /// Its name, and how it is said in English and Ukrainian.
    pub name: &'static str,
    pub said: [&'static str; 2],
    pub body: Body,
    /// Two legs: how tall; four: how high at the shoulder (metres).
    pub tall: f32,
    /// Four legs: how long its body is (metres).
    pub long: f32,
    pub wide: f32,
    pub head: f32,
    pub neck: f32,
    pub tail: f32,
    pub leg: f32,
    pub arm: f32,
    pub colour: Colour,
    pub head_colour: Colour,
    pub leg_colour: Colour,
    pub extra_colour: Colour,
    /// What it has: a feature's name and its value ("kulak" and "uzun", "cizgi" and a colour).
    pub has: Vec<(&'static str, &'static str)>,
    /// The game's own character nearest to it, to play where it cannot be made.
    pub near: Option<&'static str>,
}

static TABLE: &str = include_str!("varliklar.txt");

/// All the beings of the table.
pub fn all() -> &'static [Being] {
    static ALL: OnceLock<Vec<Being>> = OnceLock::new();
    ALL.get_or_init(|| {
        TABLE
            .lines()
            .map(str::trim)
            .filter(|l| !l.is_empty() && !l.starts_with('#'))
            .filter_map(read_line)
            .collect()
    })
}

/// A colour by name (Turkish) or as "r,g,b".
pub fn colour_named(v: &str) -> Option<Colour> {
    if let Some(c) = crate::kilik::colour_of_name(v) {
        return Some(c);
    }
    let n: Vec<f32> = v.split(',').filter_map(|x| x.trim().parse().ok()).collect();
    (n.len() == 3).then(|| [n[0], n[1], n[2]])
}

fn read_line(line: &'static str) -> Option<Being> {
    let (names, rest) = line.split_once(" : ")?;
    let langs: Vec<&'static str> = names.split('|').map(str::trim).collect();
    if langs.len() != 3 {
        return None;
    }
    let list = |s: &'static str| -> Vec<&'static str> {
        s.split(',')
            .map(str::trim)
            .filter(|x| !x.is_empty())
            .collect()
    };
    let [tr, en, uk] = [list(langs[0]), list(langs[1]), list(langs[2])];
    let mut b = Being {
        names: [
            tr.iter().map(|x| fold(x)).collect(),
            en.iter().map(|x| fold(x)).collect(),
            uk.iter().map(|x| fold(x)).collect(),
        ],
        name: tr.first()?,
        said: [en.first()?, uk.first()?],
        body: Body::Two,
        tall: 1.9,
        long: 1.2,
        wide: 1.0,
        head: 1.0,
        neck: 0.0,
        tail: 0.0,
        leg: 1.0,
        arm: 1.0,
        colour: [0.6, 0.6, 0.6],
        head_colour: [0.6, 0.6, 0.6],
        leg_colour: [0.6, 0.6, 0.6],
        extra_colour: [0.3, 0.3, 0.3],
        has: Vec::new(),
        near: None,
    };
    for word in rest.split_whitespace() {
        let (k, v) = word.split_once('=').unwrap_or((word, ""));
        let num = v.parse::<f32>().ok();
        match (k, num) {
            ("iki", _) => b.body = Body::Two,
            ("dort", _) => b.body = Body::Four,
            ("kus", _) => b.body = Body::Bird,
            ("ayaksiz", _) => b.body = Body::Legless,
            ("boy", Some(n)) => b.tall = n,
            ("uzun", Some(n)) => b.long = n,
            ("en", Some(n)) => b.wide = n,
            ("kafa", Some(n)) => b.head = n,
            ("boyun", Some(n)) => b.neck = n,
            ("kuyruk", Some(n)) => b.tail = n,
            ("bacak", Some(n)) => b.leg = n,
            ("kol", Some(n)) => b.arm = n,
            ("renk", _) => b.colour = colour_named(v)?,
            ("bas", _) => b.head_colour = colour_named(v)?,
            ("alt", _) => b.leg_colour = colour_named(v)?,
            ("ek", _) => b.extra_colour = colour_named(v)?,
            ("yakin", _) => b.near = Some(v),
            _ => b.has.push((k, v)),
        }
    }
    Some(b)
}

/// Whether `word` (folded) is `name` with an ending: Turkish case endings ("dinozoru"),
/// English plurals ("penguins"), Ukrainian endings after a stem of 3 letters and more ("слона").
fn named(word: &str, name: &str, lang: usize) -> bool {
    if word == name {
        return true;
    }
    let Some(rest) = word.strip_prefix(name) else {
        return false;
    };
    let n = rest.chars().count();
    match lang {
        0 => name.chars().count() >= 3 && n <= 4,
        1 => ["s", "es"].contains(&rest),
        _ => name.chars().count() >= 3 && n <= 4,
    }
}

/// The being the first words name (each folded), and how many words its name takes: the
/// longest name that fits, so "kutup ayısı" is a polar bear, not a bear.
pub fn find(words: &[&str]) -> Option<(&'static Being, usize)> {
    let mut best: Option<(&'static Being, usize, usize)> = None;
    for b in all() {
        for (lang, names) in b.names.iter().enumerate() {
            for name in names {
                let parts: Vec<&str> = name
                    .split(|c: char| !c.is_alphanumeric())
                    .filter(|p| !p.is_empty())
                    .collect();
                if parts.is_empty() || parts.len() > words.len() {
                    continue;
                }
                let fits = parts.iter().enumerate().all(|(i, p)| {
                    if i + 1 == parts.len() {
                        named(words[i], p, lang)
                    } else {
                        words[i] == *p
                    }
                });
                let len = name.chars().count();
                if fits && best.is_none_or(|(_, _, l)| len > l) {
                    best = Some((b, parts.len(), len));
                }
            }
        }
    }
    best.map(|(b, n, _)| (b, n))
}

/// A being by its name.
pub fn by_name(name: &str) -> Option<&'static Being> {
    all().iter().find(|b| b.name == name)
}

fn bx(x: f32, y: f32, z: f32) -> String {
    format!(
        "box({:.3}, {:.3}, {:.3})",
        x.max(0.01),
        y.max(0.01),
        z.max(0.01)
    )
}

fn col(c: Colour) -> String {
    format!("({:.2}, {:.2}, {:.2})", c[0], c[1], c[2])
}

/// A part's line: its shape, colour and place.
fn part(name: &str, shape: &str, c: Colour, at: [f32; 3]) -> String {
    format!(
        "{name} = {shape} | mat(\"{name}\", color={}) | move({:.3}, {:.3}, {:.3})",
        col(c),
        at[0],
        at[1],
        at[2]
    )
}

impl Being {
    fn has(&self, what: &str) -> Option<&'static str> {
        self.has.iter().find(|h| h.0 == what).map(|h| h.1)
    }

    /// The things of the game's characters it has ("sapka", "kilic"...).
    pub fn extras(&self) -> Vec<crate::kilik::Extra> {
        self.has
            .iter()
            .filter_map(|h| crate::kilik::extra_named(h.0))
            .collect()
    }

    /// Whether it stands on four legs (its moves are a wolf's).
    pub fn four_legged(&self) -> bool {
        matches!(self.body, Body::Four | Body::Legless)
    }

    /// How fast it walks and runs, metres per second, at its size times `size`.
    pub fn speeds(&self, size: f32) -> (f32, f32) {
        let k = (self.tall.max(self.long * 0.5) * size / 0.9).clamp(0.25, 4.0);
        let slow = if self.body == Body::Legless { 0.5 } else { 1.0 };
        (1.2 * k * slow, 5.5 * k.sqrt() * slow)
    }

    /// Its kımıltı model: its parts, then the motion.
    pub fn kimilti(&self) -> String {
        let mut lines = Vec::new();
        let mut ties: Vec<(String, &str)> = Vec::new();
        let (head, body, figure, motion) = match self.body {
            Body::Two | Body::Bird => self.two(&mut lines),
            Body::Four | Body::Legless => self.four(&mut lines),
        };
        self.features(&mut lines, &mut ties, head, body);
        let mut out = format!("# {} (Tellforge varlık tablosu)\n", self.name);
        for l in &lines {
            out += l;
            out.push('\n');
        }
        out += "\n--- hareket ---\n";
        out += &figure;
        out.push('\n');
        for (n, to) in &ties {
            out += &format!("bağla {n} -> {to}\n");
        }
        out += motion;
        out
    }

    /// A person's body, scaled: gives where its head and body are (middle, half size), the
    /// figure's line and the clips.
    fn two(&self, lines: &mut Vec<String>) -> (Place, Place, String, &'static str) {
        let s = self.tall / 2.0;
        let (w, b, a, k) = (self.wide, self.leg, self.arm, self.head);
        let bird = self.body == Body::Bird;
        let hip = 0.85 * b;
        let top = hip + 0.7;
        let r = 0.2 * k;
        let head_z = top + 0.03 + r;
        let leg_w = if bird { 0.07 } else { 0.18 * w.sqrt() };
        let (c, h, l) = (self.colour, self.head_colour, self.leg_colour);
        let at = |x: f32, y: f32, z: f32| [x * s, y * s, z * s];
        let scaled = |x: f32, y: f32, z: f32| bx(x * s, y * s, z * s);
        lines.push(part(
            "govde",
            &scaled(0.32 * w, 0.5 * w, 0.7),
            c,
            at(0.0, 0.0, hip + 0.35),
        ));
        let head_shape = if self.has("kutukafa").is_some() {
            scaled(2.0 * r, 2.0 * r, 2.0 * r)
        } else {
            format!("sphere({:.3})", r * s)
        };
        lines.push(part("kafa", &head_shape, h, at(0.0, 0.0, head_z)));
        for (side, y) in [("sol", 1.0f32), ("sag", -1.0)] {
            let ly = y * 0.14 * w;
            lines.push(part(
                &format!("{side}_uyluk"),
                &scaled(leg_w, leg_w, 0.45 * b),
                l,
                at(0.0, ly, 0.625 * b),
            ));
            lines.push(part(
                &format!("{side}_baldir"),
                &scaled(leg_w * 0.9, leg_w * 0.9, 0.4 * b),
                l,
                at(0.0, ly, 0.2 * b),
            ));
            let ay = y * (0.25 * w + 0.08);
            let (upper, lower, hand) = if bird {
                (scaled(0.3, 0.04, 0.35 * a), scaled(0.26, 0.04, 0.32 * a), c)
            } else {
                (
                    scaled(0.13, 0.13, 0.35 * a),
                    scaled(0.11, 0.11, 0.32 * a),
                    h,
                )
            };
            lines.push(part(
                &format!("{side}_kol"),
                &upper,
                c,
                at(0.0, ay, top - 0.175 * a),
            ));
            lines.push(part(
                &format!("{side}_on_kol"),
                &lower,
                hand,
                at(0.0, ay, top - 0.51 * a),
            ));
        }
        if self.tail > 0.0 {
            let t = self.tail / s;
            lines.push(format!(
                "kuyruk = {} | rotate(0, 15, 0) | mat(\"kuyruk\", color={}) | move({:.3}, 0, {:.3})",
                scaled(t, 0.14 * w, 0.14),
                col(c),
                -(0.16 * w + t * 0.45) * s,
                (hip + 0.05) * s
            ));
        }
        let figure = "figür govde: bacaklar=sol_uyluk sag_uyluk, dizler=sol_baldir sag_baldir, kollar=sol_kol sag_kol, dirsekler=sol_on_kol sag_on_kol, kafa=kafa".to_string();
        (
            Some(([0.0, 0.0, head_z * s], [r * s; 3])),
            Some((
                [0.0, 0.0, (hip + 0.35) * s],
                [0.16 * w * s, 0.25 * w * s, 0.35 * s],
            )),
            figure
                + if self.tail > 0.0 {
                    "\nbağla kuyruk -> govde"
                } else {
                    ""
                },
            TWO_LEGS,
        )
    }

    /// A four-legged body: gives where its head and body are, the figure's line and the clips.
    fn four(&self, lines: &mut Vec<String>) -> (Place, Place, String, &'static str) {
        let hgt = self.tall;
        let legless = self.body == Body::Legless;
        let leg = if legless {
            0.04
        } else {
            (hgt * 0.55 * self.leg).min(hgt - 0.08)
        };
        let bh = (hgt - leg).max(0.08);
        let len = self.long;
        let w = (bh * 0.85 * self.wide).max(0.06);
        let mid = leg + bh / 2.0;
        let (c, h, l) = (self.colour, self.head_colour, self.leg_colour);
        lines.push(part("govde", &bx(len, w, bh), c, [0.0, 0.0, mid]));
        let lt = (w * 0.3).min(len * 0.15).max(0.03);
        for (fb, x) in [("on", 1.0f32), ("arka", -1.0)] {
            for (side, y) in [("sol", 1.0f32), ("sag", -1.0)] {
                let (px, py) = (x * (len / 2.0 - lt), y * (w / 2.0 - lt / 2.0));
                let lc = if legless { c } else { l };
                lines.push(part(
                    &format!("{side}_{fb}_ust"),
                    &bx(lt, lt * 0.85, leg / 2.0),
                    lc,
                    [px, py, leg * 0.75],
                ));
                lines.push(part(
                    &format!("{side}_{fb}_alt"),
                    &bx(lt * 0.75, lt * 0.7, leg / 2.0),
                    lc,
                    [px, py, leg * 0.25],
                ));
            }
        }
        // The neck: from the front of the body, up and forward.
        let n = self.neck.max(bh * 0.12);
        let up: f32 = if self.neck > 1.5 {
            62.0
        } else if legless {
            0.0
        } else {
            35.0
        };
        let (ca, sa) = (up.to_radians().cos(), up.to_radians().sin());
        let base = [
            len / 2.0 - n.min(len * 0.2) * 0.3,
            mid + bh * 0.25 * f32::from(!legless),
        ];
        let neck_mid = [base[0] + ca * n / 2.0, base[1] + sa * n / 2.0];
        let neck_end = [base[0] + ca * n, base[1] + sa * n];
        lines.push(format!(
            "boyun = {} | rotate(0, {:.1}, 0) | mat(\"boyun\", color={}) | move({:.3}, 0, {:.3})",
            bx(n, w * 0.45, w * 0.5),
            -up,
            col(c),
            neck_mid[0],
            neck_mid[1]
        ));
        let hs = (bh * 0.55 * self.head).max(0.05);
        let head_at = [neck_end[0] + hs * 0.4, 0.0, neck_end[1] + hs * 0.15];
        let mut head = bx(hs * 1.25, hs, hs);
        if self.has("burun").is_some() {
            head += &format!(
                " | add({}, at=({:.3}, 0, {:.3}))",
                bx(hs * 0.7, hs * 0.6, hs * 0.5),
                hs * 0.9,
                -hs * 0.18
            );
        }
        lines.push(format!(
            "kafa = {head} | mat(\"kafa\", color={}) | move({:.3}, 0, {:.3})",
            col(h),
            head_at[0],
            head_at[2]
        ));
        let mut figure = "figür govde: ön-bacaklar=sol_on_ust sag_on_ust, ön-dizler=sol_on_alt sag_on_alt, arka-bacaklar=sol_arka_ust sag_arka_ust, arka-dizler=sol_arka_alt sag_arka_alt, boyun=boyun, kafa=kafa".to_string();
        if self.tail > 0.0 {
            let t = self.tail;
            let tilt: f32 = if legless || t > len * 0.7 { 6.0 } else { -30.0 };
            let (ct, st) = (tilt.to_radians().cos(), tilt.to_radians().sin());
            lines.push(format!(
                "kuyruk = {} | rotate(0, {:.1}, 0) | mat(\"kuyruk\", color={}) | move({:.3}, 0, {:.3})",
                bx(t, (w * 0.3).max(0.03), (bh * 0.3).max(0.03)),
                tilt,
                col(c),
                -len / 2.0 - ct * t * 0.45 + 0.02,
                mid + bh * 0.15 + st * t * 0.45
            ));
            figure += ", kuyruk=kuyruk";
        }
        (
            Some((head_at, [hs * 0.62, hs / 2.0, hs / 2.0])),
            Some(([0.0, 0.0, mid], [len / 2.0, w / 2.0, bh / 2.0])),
            figure,
            FOUR_LEGS,
        )
    }

    /// What it has, on its head and body (eyes too, unless it has none).
    fn features(
        &self,
        lines: &mut Vec<String>,
        ties: &mut Vec<(String, &'static str)>,
        head: Place,
        body: Place,
    ) {
        let (Some((hc, hh)), Some((bc, bh))) = (head, body) else {
            return;
        };
        let e = self.extra_colour;
        let mut add = |name: String, shape: String, c: Colour, at: [f32; 3], to: &'static str| {
            lines.push(part(&name, &shape, c, at));
            ties.push((name, to));
        };
        let front = hc[0] + hh[0];
        if self.has("gozsuz").is_none() {
            for (i, y) in [1.0f32, -1.0].iter().enumerate() {
                add(
                    format!("goz{i}"),
                    bx(0.02, hh[1] * 0.25, hh[2] * 0.25),
                    [0.05, 0.05, 0.06],
                    [front + 0.005, hc[1] + y * hh[1] * 0.45, hc[2] + hh[2] * 0.3],
                    "kafa",
                );
            }
        }
        let top = hc[2] + hh[2];
        if let Some(kind) = self.has("kulak") {
            for (i, y) in [1.0f32, -1.0].iter().enumerate() {
                let (shape, at) = match kind {
                    "uzun" => (
                        bx(hh[0] * 0.25, hh[1] * 0.3, hh[2] * 1.4),
                        [hc[0] - hh[0] * 0.3, y * hh[1] * 0.5, top + hh[2] * 0.6],
                    ),
                    "buyuk" => (
                        bx(hh[0] * 0.2, hh[1] * 1.2, hh[2] * 1.6),
                        [hc[0] - hh[0] * 0.4, y * hh[1] * 1.4, hc[2]],
                    ),
                    "yuvarlak" => (
                        format!("sphere({:.3})", hh[2] * 0.3),
                        [hc[0] - hh[0] * 0.2, y * hh[1] * 0.7, top],
                    ),
                    _ => (
                        bx(hh[0] * 0.25, hh[1] * 0.3, hh[2] * 0.6),
                        [hc[0] - hh[0] * 0.2, y * hh[1] * 0.55, top + hh[2] * 0.2],
                    ),
                };
                add(format!("kulak{i}"), shape, self.colour, at, "kafa");
            }
        }
        if self.has("boynuz").is_some() {
            for (i, y) in [1.0f32, -1.0].iter().enumerate() {
                add(
                    format!("boynuz{i}"),
                    bx(hh[0] * 0.18, hh[1] * 0.18, hh[2] * 0.9),
                    e,
                    [hc[0], y * hh[1] * 0.45, top + hh[2] * 0.4],
                    "kafa",
                );
            }
        }
        if self.has("anten").is_some() {
            for (i, y) in [1.0f32, -1.0].iter().enumerate() {
                add(
                    format!("anten{i}"),
                    bx(0.02, 0.02, hh[2] * 1.6),
                    e,
                    [hc[0], y * hh[1] * 0.4, top + hh[2] * 0.8],
                    "kafa",
                );
            }
        }
        if self.has("hortum").is_some() {
            let long = self.tall * 0.55;
            add(
                "hortum".into(),
                bx(hh[1] * 0.35, hh[1] * 0.35, long),
                self.head_colour,
                [front + hh[1] * 0.1, 0.0, hc[2] - long / 2.0 + hh[2] * 0.2],
                "kafa",
            );
        }
        if self.has("gaga").is_some() || self.body == Body::Bird {
            add(
                "gaga".into(),
                bx(hh[0] * 0.6, hh[1] * 0.35, hh[2] * 0.3),
                e,
                [front + hh[0] * 0.25, 0.0, hc[2] - hh[2] * 0.1],
                "kafa",
            );
        }
        if self.has("yele").is_some() {
            add(
                "yele".into(),
                bx(hh[0] * 1.2, hh[1] * 2.6, hh[2] * 2.6),
                e,
                [hc[0] - hh[0] * 0.8, 0.0, hc[2]],
                "kafa",
            );
        }
        let btop = bc[2] + bh[2];
        if self.has("kanat").is_some() {
            for (i, y) in [1.0f32, -1.0].iter().enumerate() {
                let span = (bh[0].max(bh[1]) * 2.2).max(0.3);
                let c = self.colour.map(|v| v * 0.8);
                add(
                    format!("kanat{i}"),
                    bx(bh[0] * 1.2, span, 0.04),
                    c,
                    [bc[0], y * (bh[1] + span / 2.0), btop],
                    "govde",
                );
            }
        }
        if self.has("diken").is_some() {
            let four = self.four_legged();
            for i in 0..5 {
                let t = i as f32 / 4.0 - 0.5;
                let s = (bh[2] * 0.35).max(0.03);
                let at = if four {
                    [bc[0] + t * bh[0] * 1.6, 0.0, btop + s * 0.4]
                } else {
                    [bc[0] - bh[0] - s * 0.3, 0.0, bc[2] + t * bh[2] * 1.6]
                };
                add(format!("diken{i}"), bx(s, s * 0.4, s), e, at, "govde");
            }
        }
        if self.has("yuzgec").is_some() {
            add(
                "yuzgec".into(),
                bx(bh[0] * 0.6, 0.03, bh[2] * 0.9),
                e,
                [bc[0], 0.0, btop + bh[2] * 0.4],
                "govde",
            );
        }
        if self.has("kabuk").is_some() {
            add(
                "kabuk".into(),
                bx(bh[0] * 1.8, bh[1] * 2.2, bh[2] * 1.2),
                e,
                [bc[0], 0.0, btop],
                "govde",
            );
        }
        if let Some(c) = self.has("cizgi").and_then(colour_named) {
            for i in 0..4 {
                let t = (i as f32 + 0.5) / 4.0 - 0.5;
                let at = if self.four_legged() {
                    [bc[0] + t * bh[0] * 1.6, 0.0, bc[2]]
                } else {
                    [bc[0], 0.0, bc[2] + t * bh[2] * 1.6]
                };
                let shape = if self.four_legged() {
                    bx(bh[0] * 0.12, bh[1] * 2.04, bh[2] * 2.04)
                } else {
                    bx(bh[0] * 2.04, bh[1] * 2.04, bh[2] * 0.12)
                };
                add(format!("cizgi{i}"), shape, c, at, "govde");
            }
        }
        if let Some(c) = self.has("benek").and_then(colour_named) {
            for i in 0..6 {
                let y = if i % 2 == 0 { 1.0 } else { -1.0 };
                let t = (i / 2) as f32 / 2.0 - 0.5;
                let (x, z) = if self.four_legged() {
                    (
                        bc[0] + t * bh[0] * 1.3,
                        bc[2] + (i as f32 * 0.37).sin() * bh[2] * 0.4,
                    )
                } else {
                    (bc[0] + bh[0] * 0.3 * y, bc[2] + t * bh[2] * 1.3)
                };
                add(
                    format!("benek{i}"),
                    bx(bh[0] * 0.25, 0.02, bh[2] * 0.3),
                    c,
                    [x, y * (bh[1] + 0.01), z],
                    "govde",
                );
            }
        }
    }
}

/// Where a part is: its middle and half its size.
type Place = Option<([f32; 3], [f32; 3])>;

/// The person's clips.
const TWO_LEGS: &str = "
klip bekle, döngü
süre 3
govde: bekle

klip yürü, döngü
govde: yürü

klip koş, döngü
govde: koş

klip savur
govde: savur

klip tekme
govde: tekme

klip takla
govde: yuvarlan, yerinde

klip selam
govde: selamla, sol

klip ateş
govde: ateş, sol

klip çömel
govde: çömel

klip savun
govde: savun

klip sarsıl
govde: sarsıl

klip öl
govde: öl
";

/// The wolf's clips.
const FOUR_LEGS: &str = "
klip bekle, döngü
govde: bekle

klip yürü, döngü
govde: yürü

klip tırıs, döngü
govde: tırıs

klip koş, döngü
govde: koş

klip saldır
govde: saldır

klip ulu
govde: ulu

klip atla
govde: atla (2,0,0)

klip sarsıl
govde: sarsıl

klip öl
govde: öl
";

/// The actions a four-legged being does on the keys 1, 2, 3.
pub const FOUR_ACTIONS: [&str; 3] = ["saldır", "ulu", "atla 2"];

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_table_reads_whole() {
        let all = all();
        assert!(all.len() >= 90, "{}", all.len());
        for b in all {
            assert!(b.tall > 0.05 && b.long > 0.05, "{}", b.name);
            assert!(
                !b.names[1].is_empty() && !b.names[2].is_empty(),
                "{}",
                b.name
            );
        }
        let names: Vec<&str> = all.iter().map(|b| b.name).collect();
        for n in [
            "dinozor", "ejderha", "penguen", "fil", "yılan", "robot", "kral",
        ] {
            assert!(names.contains(&n), "{n}");
        }
    }

    #[test]
    fn beings_are_found_by_their_names_in_three_languages() {
        let f = |t: &str| {
            let w: Vec<String> = t.split_whitespace().map(fold).collect();
            let w: Vec<&str> = w.iter().map(String::as_str).collect();
            find(&w).map(|(b, n)| (b.name, n))
        };
        assert_eq!(f("dinozoru"), Some(("dinozor", 1)));
        assert_eq!(f("kutup ayısı"), Some(("kutup ayısı", 2)));
        assert_eq!(f("ayılar"), Some(("ayı", 1)));
        assert_eq!(f("kraliçe"), Some(("kraliçe", 1)));
        assert_eq!(f("penguins"), Some(("penguen", 1)));
        assert_eq!(f("polar bear"), Some(("kutup ayısı", 2)));
        assert_eq!(f("слона"), Some(("fil", 1)));
        assert_eq!(f("драконом"), Some(("ejderha", 1)));
        assert_eq!(f("masa"), None);
    }

    #[test]
    fn a_model_has_the_parts_its_figure_moves() {
        for b in all() {
            let k = b.kimilti();
            let (model, motion) = k.split_once("--- hareket ---").unwrap();
            let figure = motion.lines().find(|l| l.starts_with("figür ")).unwrap();
            for name in figure
                .split([':', ',', '='])
                .skip(1)
                .flat_map(|p| p.split_whitespace())
                .filter(|w| w.contains('_') || ["kafa", "boyun", "kuyruk"].contains(w))
            {
                assert!(
                    model.contains(&format!("\n{name} = ")),
                    "{}: {name}",
                    b.name
                );
            }
            for l in motion.lines().filter(|l| l.starts_with("bağla ")) {
                let name = l[7..].split(" -> ").next().unwrap();
                assert!(model.contains(&format!("\n{name} = ")), "{}: {l}", b.name);
            }
            assert!(motion.contains("klip yürü") && motion.contains("klip koş"));
        }
    }
}

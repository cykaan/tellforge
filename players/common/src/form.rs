// Copyright 2026 Kaan Aykol and the Tellforge contributors (github.com/cykaan/tellforge)
// SPDX-License-Identifier: Apache-2.0

//! A figure's plain boxes given form. The figures of `games/`, the ones made from words
//! ([`crate::kilik`]) and the beings of the table ([`crate::varlik`]) are all written as boxes and
//! balls with known names (`govde`, `kafa`, `sol_uyluk`...). Just before kımıltı builds one, its
//! lines are rewritten here: a body with a waist and shoulders, a head with a face and hair,
//! hands, shoes, paws. Names, places and joints stay as they are, so every move fits as before.
//!
//! A person has about 2200 triangles (the old one 1068, 960 of them in its ball of a head); far
//! ones are drawn plainly ([`crate::plain`]) as before.

type Rgb = [f32; 3];

/// The grey the game's own people were made in: it is skin now.
const GREY: Rgb = [0.6, 0.62, 0.66];
/// Told apart from clothes by the players' `recolour`, which gives each walker its own tone.
pub const SKIN: Rgb = [0.87, 0.64, 0.5];
const HAIR: Rgb = [0.2, 0.13, 0.09];
const SHOE: Rgb = [0.13, 0.12, 0.13];
const DARK: Rgb = [0.05, 0.04, 0.05];

/// One line of a model, read: `name = shape | mat("m", color=(r, g, b)) | rest`.
struct Line<'a> {
    name: &'a str,
    shape: &'a str,
    colour: Rgb,
    /// From the material on: ` | move(...)`, and anything before it.
    rest: &'a str,
}

fn read(l: &str) -> Option<Line<'_>> {
    let (name, right) = l.split_once(" = ")?;
    let (shape, m) = right.split_once(" | mat(")?;
    let c = m.split_once("color=(")?.1;
    let (c, _) = c.split_once(')')?;
    let mut n = c.split(',').map(|v| v.trim().parse::<f32>());
    let mut next = || n.next()?.ok();
    let colour = [next()?, next()?, next()?];
    // `mat("m", color=(..))`: closed by the second bracket after the colour.
    let rest = m.split_once("))").map_or("", |r| r.1);
    Some(Line {
        name: name.trim(),
        shape: shape.trim(),
        colour,
        rest,
    })
}

/// The numbers of `what(a, b, c)` when the shape is that and nothing more.
fn only(shape: &str, what: &str) -> Option<Vec<f32>> {
    let s = shape.strip_prefix(what)?.strip_prefix('(')?;
    let (n, after) = s.split_once(')')?;
    if !after.trim().is_empty() {
        return None;
    }
    n.split(',').map(|v| v.trim().parse().ok()).collect()
}

fn boxed(shape: &str) -> Option<[f32; 3]> {
    let n = only(shape, "box")?;
    (n.len() == 3).then(|| [n[0], n[1], n[2]])
}

/// One level of a turned shape: how high, half its depth (x) and width (y), and how far forward.
type Ring = (f32, f32, f32, f32);

/// A shape through eight-cornered rings, closed at both ends.
fn loft(rings: &[Ring], c: Rgb) -> String {
    let mut s = String::from("loft([");
    for (k, (z, a, b, x)) in rings.iter().enumerate() {
        if k > 0 {
            s.push_str(", ");
        }
        s += &format!("({z:.4}, [");
        for (i, (p, q)) in [
            (1.0, 0.5),
            (0.55, 1.0),
            (-0.55, 1.0),
            (-1.0, 0.5),
            (-1.0, -0.5),
            (-0.55, -1.0),
            (0.55, -1.0),
            (1.0, -0.5),
        ]
        .iter()
        .enumerate()
        {
            if i > 0 {
                s.push_str(", ");
            }
            s += &format!("({:.4}, {:.4})", x + p * a, q * b);
        }
        s += "])";
    }
    s + "])" + &paint(c)
}

fn paint(c: Rgb) -> String {
    // One material a colour, named by it.
    let n = c.map(|v| (v * 100.0).round() as i32);
    format!(
        " | mat(\"r{}_{}_{}\", color=({:.3}, {:.3}, {:.3}))",
        n[0], n[1], n[2], c[0], c[1], c[2]
    )
}

/// A box with soft edges.
fn soft(d: [f32; 3], c: Rgb, at: [f32; 3]) -> String {
    format!(
        "box({:.4}, {:.4}, {:.4}){} | move({:.4}, {:.4}, {:.4})",
        d[0],
        d[1],
        d[2],
        paint(c),
        at[0],
        at[1],
        at[2]
    )
}

fn shade(c: Rgb, k: f32) -> Rgb {
    c.map(|v| (v * k).min(1.0))
}

fn near(a: Rgb, b: Rgb) -> bool {
    a.iter().zip(b).all(|(x, y)| (x - y).abs() < 0.02)
}

/// Several shapes as one part.
fn all(parts: &[String]) -> String {
    format!("[{}] | smooth(48)", parts.join(", "))
}

/// What the whole model says about its parts.
struct Who {
    /// A person (or a zombie, a knight...), not an animal or a being of the table.
    person: bool,
    bones: bool,
    hair: bool,
    /// Under a hat or a crown: only what shows below it.
    hat: bool,
    face: bool,
    skin: Rgb,
    trousers: Rgb,
}

/// The body: hips, waist, chest, shoulders and a neck, with a belt.
fn torso(d: [f32; 3], c: Rgb, w: &Who) -> String {
    let [a, b, h] = [d[0] / 2.0, d[1] / 2.0, d[2] / 2.0];
    let low = -h - 0.05 * d[2];
    let mut p = vec![loft(
        &[
            (-0.72 * h, 0.9 * a, 0.88 * b, 0.0),
            (-0.3 * h, 0.86 * a, 0.86 * b, 0.0),
            (0.35 * h, 1.02 * a, 1.0 * b, 0.02 * a),
            (0.68 * h, 0.95 * a, 1.13 * b, 0.0),
            (0.86 * h, 0.76 * a, 1.02 * b, -0.02 * a),
            (h, 0.46 * a, 0.36 * b, 0.0),
        ],
        c,
    )];
    if w.person {
        // The hips are the trousers', under a belt; the neck is skin.
        p.push(loft(
            &[
                (low, 0.72 * a, 0.7 * b, 0.0),
                (-0.92 * h, 0.95 * a, 0.92 * b, 0.0),
                (-0.7 * h, 0.89 * a, 0.87 * b, 0.0),
            ],
            w.trousers,
        ));
        p.push(loft(
            &[
                (-0.78 * h, 0.97 * a, 0.94 * b, 0.0),
                (-0.68 * h, 0.96 * a, 0.93 * b, 0.0),
            ],
            shade(w.trousers, 0.45),
        ));
        p.push(loft(
            &[
                (0.9 * h, 0.4 * a, 0.27 * b, 0.0),
                (1.16 * h, 0.36 * a, 0.24 * b, 0.05 * a),
            ],
            w.skin,
        ));
    } else {
        p.push(loft(
            &[
                (low, 0.7 * a, 0.68 * b, 0.0),
                (-0.68 * h, 0.91 * a, 0.89 * b, 0.0),
            ],
            c,
        ));
    }
    all(&p)
}

/// A head in the place of a ball of radius `r`: a jaw, a brow, ears, a nose, eyes and hair.
fn head(r: f32, c: Rgb, w: &Who) -> String {
    let mut p = vec![loft(
        &[
            (-r, 0.42 * r, 0.36 * r, 0.22 * r),
            (-0.72 * r, 0.72 * r, 0.62 * r, 0.1 * r),
            (-0.2 * r, 0.88 * r, 0.8 * r, 0.02 * r),
            (0.35 * r, 0.93 * r, 0.84 * r, 0.0),
            (0.75 * r, 0.74 * r, 0.68 * r, -0.03 * r),
            (r, 0.34 * r, 0.32 * r, -0.05 * r),
        ],
        c,
    )];
    if w.person {
        for s in [1.0, -1.0] {
            p.push(soft(
                [0.2 * r, 0.16 * r, 0.36 * r],
                shade(c, 0.93),
                [-0.02 * r, s * 0.84 * r, 0.02 * r],
            ));
        }
        p.push(soft(
            [0.26 * r, 0.2 * r, 0.3 * r],
            shade(c, 0.95),
            [0.92 * r, 0.0, -0.06 * r],
        ));
    }
    if w.face {
        for s in [1.0, -1.0] {
            p.push(soft(
                [0.1 * r, 0.2 * r, 0.22 * r],
                DARK,
                [0.9 * r, s * 0.34 * r, 0.1 * r],
            ));
            p.push(soft(
                [0.1 * r, 0.28 * r, 0.06 * r],
                HAIR,
                [0.91 * r, s * 0.34 * r, 0.31 * r],
            ));
        }
        p.push(soft(
            [0.1 * r, 0.38 * r, 0.07 * r],
            shade(c, 0.55),
            [0.82 * r, 0.0, -0.44 * r],
        ));
    }
    if w.hair {
        // A cap over the top and down the back.
        let low = (0.48 * r, 0.99 * r, 0.93 * r, -0.04 * r);
        let high = (0.8 * r, 0.86 * r, 0.79 * r, -0.02 * r);
        let top = (1.1 * r, 0.42 * r, 0.4 * r, -0.04 * r);
        p.push(if w.hat {
            loft(&[low, high], HAIR)
        } else {
            loft(&[low, high, top], HAIR)
        });
        p.push(loft(
            &[
                (-0.42 * r, 0.3 * r, 0.6 * r, -0.62 * r),
                (0.05 * r, 0.42 * r, 0.86 * r, -0.6 * r),
                (0.5 * r, 0.44 * r, 0.9 * r, -0.58 * r),
            ],
            HAIR,
        ));
    }
    all(&p)
}

/// An upper arm: a round shoulder, a sleeve.
fn upper_arm(d: [f32; 3], c: Rgb, w: &Who) -> String {
    let k = if w.bones { 0.6 } else { 1.0 };
    let [a, b, h] = [d[0] / 2.0 * k, d[1] / 2.0 * k, d[2] / 2.0];
    all(&[loft(
        &[
            (-h - 0.5 * a, 0.62 * a, 0.62 * b, 0.0),
            (-h + 0.3 * a, 0.86 * a, 0.86 * b, 0.0),
            (0.3 * h, 1.02 * a, 1.0 * b, 0.0),
            (0.62 * h, 1.12 * a, 1.08 * b, 0.0),
            (0.94 * h, 0.66 * a, 0.7 * b, -0.02 * a),
        ],
        c,
    )])
}

/// A forearm and its hand.
fn forearm(d: [f32; 3], c: Rgb, sleeve: Rgb, side: f32, w: &Who) -> String {
    let k = if w.bones { 0.6 } else { 1.0 };
    let [a, b, h] = [d[0] / 2.0 * k, d[1] / 2.0 * k, d[2] / 2.0];
    let mut p = vec![
        loft(
            &[
                (-0.52 * h, 0.66 * a, 0.62 * b, 0.0),
                (0.35 * h, 0.95 * a, 0.92 * b, 0.0),
                (0.9 * h, 0.96 * a, 0.95 * b, 0.0),
                (h + 0.55 * a, 0.6 * a, 0.6 * b, 0.0),
            ],
            c,
        ),
        // The hand, a little forward.
        loft(
            &[
                (-h, 0.62 * a, 0.46 * b, 0.12 * a),
                (-0.82 * h, 0.96 * a, 0.66 * b, 0.1 * a),
                (-0.55 * h, 0.9 * a, 0.68 * b, 0.04 * a),
                (-0.42 * h, 0.6 * a, 0.56 * b, 0.0),
            ],
            shade(c, 0.97),
        ),
    ];
    if w.person && !w.bones {
        p.push(soft(
            [0.5 * a, 0.4 * b, 0.34 * h],
            shade(c, 0.95),
            [0.85 * a, -side * 0.5 * b, -0.6 * h],
        ));
        if !near(c, sleeve) {
            p.push(loft(
                &[
                    (0.42 * h, 1.12 * a, 1.1 * b, 0.0),
                    (1.0 * h, 1.1 * a, 1.08 * b, 0.0),
                ],
                sleeve,
            ));
        }
    }
    all(&p)
}

fn thigh(d: [f32; 3], c: Rgb, w: &Who) -> String {
    let k = if w.bones { 0.55 } else { 1.0 };
    let [a, b, h] = [d[0] / 2.0 * k, d[1] / 2.0 * k, d[2] / 2.0];
    all(&[loft(
        &[
            (-h - 0.35 * a, 0.62 * a, 0.62 * b, 0.0),
            (-h + 0.3 * a, 0.88 * a, 0.86 * b, 0.02 * a),
            (0.25 * h, 1.08 * a, 1.02 * b, 0.0),
            (0.8 * h, 1.12 * a, 1.04 * b, 0.0),
            (h + 0.35 * a, 0.7 * a, 0.7 * b, 0.0),
        ],
        c,
    )])
}

/// A shin and its foot. A shin in the skin's colour is bare under the trousers' end; the game's
/// own people wear the trousers down to dark shoes; any other colour is a boot's.
fn shin(d: [f32; 3], c: Rgb, grey: bool, w: &Who) -> String {
    let k = if w.bones { 0.55 } else { 1.0 };
    let [a, b, h] = [d[0] / 2.0 * k, d[1] / 2.0 * k, d[2] / 2.0];
    let (leg, foot, boot) = if !w.person || w.bones {
        (c, shade(c, 0.85), false)
    } else if grey {
        (w.trousers, SHOE, false)
    } else if near(c, w.skin) {
        (c, shade(c, 0.9), false)
    } else {
        (w.trousers, shade(c, 0.92), true)
    };
    let mut p = vec![
        loft(
            &[
                (-0.86 * h, 0.66 * a, 0.68 * b, -0.08 * a),
                (-0.1 * h, 0.84 * a, 0.82 * b, -0.04 * a),
                (0.5 * h, 1.0 * a, 0.94 * b, -0.06 * a),
                (0.92 * h, 0.96 * a, 0.92 * b, 0.0),
                (h + 0.4 * a, 0.6 * a, 0.6 * b, 0.0),
            ],
            leg,
        ),
        // The foot, its toe forward.
        loft(
            &[
                (-h, 1.5 * a, 0.86 * b, 0.62 * a),
                (-0.84 * h, 1.52 * a, 0.92 * b, 0.6 * a),
                (-0.7 * h, 1.2 * a, 0.86 * b, 0.36 * a),
                (-0.52 * h, 0.76 * a, 0.76 * b, -0.06 * a),
            ],
            foot,
        ),
    ];
    if boot {
        p.push(loft(
            &[
                (-0.6 * h, 0.84 * a, 0.86 * b, -0.07 * a),
                (0.3 * h, 1.06 * a, 1.02 * b, -0.05 * a),
                (0.42 * h, 1.12 * a, 1.08 * b, -0.05 * a),
            ],
            foot,
        ));
    } else if w.person && !w.bones && !grey {
        // Torn off under the knee.
        p.push(loft(
            &[
                (0.25 * h, 1.08 * a, 1.04 * b, -0.05 * a),
                (0.95 * h, 1.08 * a, 1.03 * b, 0.0),
            ],
            w.trousers,
        ));
    }
    all(&p)
}

/// An animal's leg: `low` its lower half, with a paw or a hoof.
fn leg(d: [f32; 3], c: Rgb, low: bool) -> String {
    let [a, b, h] = [d[0] / 2.0, d[1] / 2.0, d[2] / 2.0];
    if low {
        all(&[
            loft(
                &[
                    (-0.9 * h, 0.66 * a, 0.7 * b, 0.0),
                    (0.4 * h, 0.8 * a, 0.86 * b, 0.0),
                    (h + 0.4 * a, 0.7 * a, 0.7 * b, 0.0),
                ],
                c,
            ),
            loft(
                &[
                    (-h, 1.15 * a, 1.05 * b, 0.3 * a),
                    (-0.84 * h, 1.12 * a, 1.05 * b, 0.26 * a),
                    (-0.66 * h, 0.72 * a, 0.78 * b, 0.02 * a),
                ],
                shade(c, 0.72),
            ),
        ])
    } else {
        all(&[loft(
            &[
                (-h - 0.35 * a, 0.62 * a, 0.7 * b, 0.0),
                (-0.3 * h, 0.86 * a, 0.92 * b, 0.0),
                (0.5 * h, 1.2 * a, 1.12 * b, 0.0),
                (h + 0.3 * a, 0.85 * a, 0.8 * b, 0.0),
            ],
            c,
        )])
    }
}

/// An animal's body: a deep chest in front, a lighter belly, a round rump.
fn barrel(d: [f32; 3], c: Rgb) -> String {
    let [l, b, h] = [d[0] / 2.0, d[1] / 2.0, d[2] / 2.0];
    // Turned from standing (z) to lying along x: what was forward (x) is down.
    all(&[loft(
        &[
            (-l, 0.84 * h, 0.8 * b, 0.05 * h),
            (-0.8 * l, 0.98 * h, 0.96 * b, 0.0),
            (-0.3 * l, 0.9 * h, 0.94 * b, -0.06 * h),
            (0.35 * l, 1.06 * h, 1.02 * b, 0.05 * h),
            (0.8 * l, 0.98 * h, 0.94 * b, 0.02 * h),
            (l, 0.72 * h, 0.72 * b, -0.02 * h),
        ],
        c,
    )])
    .replace("| smooth(48)", "| rot(0, 90, 0) | smooth(48)")
}

/// A thing round the body (a belt, a vest, ribs), in the body's own outline.
fn wrap(d: [f32; 3], c: Rgb) -> String {
    let [a, b, h] = [d[0] / 2.0, d[1] / 2.0, d[2] / 2.0];
    all(&[loft(&[(-h, a, b, 0.0), (h, a, b, 0.0)], c)])
}

/// Every plain box in a shape made of several, its edges softened.
fn soften(shape: &str) -> String {
    let mut out = String::new();
    let mut s = shape;
    while let Some(i) = s.find("box(") {
        let Some(j) = s[i..].find(')') else { break };
        let j = i + j + 1;
        out += &s[..j];
        let least = boxed(&s[i..j]).map_or(0.0, |d| d[0].min(d[1]).min(d[2]));
        if least >= 0.035 {
            out += &format!(" | bevel(all, {:.4})", least * 0.24);
        }
        s = &s[j..];
    }
    out + s
}

/// The model with its parts given form; the motion after it as it is. A model with no parts by
/// the figures' names comes back as it was.
pub fn give(kimilti: &str) -> String {
    let Some((model, motion)) = kimilti.split_once("--- hareket ---") else {
        return kimilti.to_string();
    };
    let lines: Vec<&str> = model.lines().collect();
    let part = |n: &str| lines.iter().filter_map(|l| read(l)).find(|l| l.name == n);
    let Some(body) = part("govde") else {
        return kimilti.to_string();
    };
    let has = |names: &[&str]| {
        lines
            .iter()
            .filter_map(|l| l.split_once(" = "))
            .any(|(n, _)| names.iter().any(|x| n.trim().starts_with(x)))
    };
    let from_table = kimilti.starts_with('#')
        && kimilti
            .lines()
            .next()
            .is_some_and(|l| l.contains("varlık tablosu"));
    let two = part("sol_uyluk").is_some() || part("sol_kol").is_some();
    let bones = has(&["kaburga"]);
    let skin = part("kafa").map_or(GREY, |k| k.colour);
    let grey = near(skin, GREY) && !from_table && !has(&["migfer"]);
    // The table's people (a king, a cowboy) are known by their skin.
    let fair = skin[0] > 0.6 && (0.5..0.85).contains(&(skin[1] / skin[0])) && skin[2] < skin[1];
    let person = two && (!from_table || (fair && !has(&["kuyruk"])));
    let tied_on_head = motion
        .lines()
        .any(|l| l.trim_start().starts_with("bağla ek") && l.trim_end().ends_with("kafa"));
    let covered = has(&[
        "sapka", "siper", "kasket", "bere", "migfer", "sac", "bandana", "fes", "bas_bagi", "tepe",
        "kukul", "kapson", "sorguc", "kenar",
    ]);
    let who = Who {
        person,
        bones,
        // A head in the clothes' own colour is a hood, a helmet or a ghost's.
        hair: person
            && !near(skin, body.colour)
            && !bones
            && !covered
            && part("sol_uyluk").is_some()
            && !has(&["yirtik"]),
        hat: tied_on_head,
        face: person && !bones && !has(&["sol_goz", "goz", "migfer", "maske"]),
        skin: if grey { SKIN } else { skin },
        trousers: part("sol_uyluk").map_or(body.colour, |t| t.colour),
    };
    let around = boxed(body.shape);
    let mut out = String::new();
    for l in &lines {
        let made = read(l).and_then(|p| {
            // The grey of the game's own people is skin.
            let c = if grey && near(p.colour, GREY) {
                SKIN
            } else {
                p.colour
            };
            let side = if p.name.starts_with("sol") { 1.0 } else { -1.0 };
            let limb = p
                .name
                .strip_prefix("sol_")
                .or_else(|| p.name.strip_prefix("sag_"));
            if p.name == "kafa"
                && let Some(r) = only(p.shape, "sphere").and_then(|n| n.first().copied())
                && person
            {
                return Some((p.name, head(r, c, &who), p.rest));
            }
            let d = boxed(p.shape)?;
            let upright = d[2] > d[0];
            let wing = d[0] > 3.0 * d[1];
            let shape = match limb {
                Some("uyluk") => thigh(d, c, &who),
                Some("baldir") => shin(d, c, grey && near(p.colour, GREY), &who),
                Some("kol") if upright && !wing => upper_arm(d, c, &who),
                Some("on_kol") if upright && !wing => {
                    let sleeve = part("sol_kol").map_or(c, |a| a.colour);
                    forearm(d, c, sleeve, side, &who)
                }
                // A person's face is flatter than the ball its eyes were put on.
                Some("goz") if from_table && person => {
                    let r = part("kafa").and_then(|k| only(k.shape, "sphere"))?[0];
                    soft(
                        [0.1 * r, 0.2 * r, 0.22 * r],
                        c,
                        [-0.24 * r, -side * 0.1 * r, -0.06 * r],
                    )
                }
                // A wing.
                Some("kol" | "on_kol") if upright => wrap(d, c),
                Some("on_ust" | "arka_ust") => leg(d, c, false),
                Some("on_alt" | "arka_alt") => leg(d, c, true),
                Some("on" | "arka") if upright => leg(d, c, true),
                None if p.name == "govde" && two => torso(d, c, &who),
                None if p.name == "govde" => barrel(d, c),
                None if two
                    && around.is_some_and(|b| {
                        d[0] >= b[0] && d[1] >= b[1] && d[0] < b[0] * 1.6 && d[2] < b[2]
                    }) =>
                {
                    wrap(d, c)
                }
                // Hats, crowns, hair: round, as heads are.
                None if two
                    && p.name != "kafa"
                    && d[0].min(d[1]) > 0.18
                    && (d[0] - d[1]).abs() < 0.13 =>
                {
                    wrap(d, c)
                }
                _ => return None,
            };
            Some((p.name, shape, p.rest))
        });
        match made {
            Some((name, shape, rest)) => out += &format!("{name} = {shape}{rest}"),
            None => match l.split_once(" | mat(") {
                Some((shape, m)) if shape.contains("box(") => {
                    out += &format!("{} | smooth(40) | mat({m}", soften(shape));
                }
                // A plain ball has 960 triangles of its own accord.
                Some((shape, m))
                    if only(shape.split(" = ").nth(1).unwrap_or(""), "sphere").is_some() =>
                {
                    out += &format!(
                        "{}, segs=14, rings=9) | smooth(60) | mat({m}",
                        &shape[..shape.len() - 1]
                    );
                }
                _ => out += l,
            },
        }
        out.push('\n');
    }
    out + "--- hareket ---" + motion
}

#[cfg(test)]
mod tests {
    use super::*;

    const HERO: &str = include_str!("../../../games/kahraman/kahraman.kimilti");

    #[test]
    fn a_person_gets_a_face_hands_and_shoes_and_keeps_its_joints() {
        let m = give(HERO);
        let line = |n: &str| {
            m.lines()
                .find(|l| l.starts_with(&format!("{n} = ")))
                .unwrap()
        };
        // Every part is still there, once, where it was.
        for l in HERO.lines().filter(|l| l.contains(" = ")) {
            let (n, _) = l.split_once(" = ").unwrap();
            let at = &l[l.rfind("| move(").unwrap()..];
            assert!(line(n).ends_with(at), "{n}");
        }
        assert_eq!(
            m.split_once("--- hareket ---").unwrap().1,
            HERO.split_once("--- hareket ---").unwrap().1
        );
        // Skin in the place of grey, hair, shoes; the shirt's blue as it was.
        let skin = paint(SKIN);
        assert!(line("kafa").contains(&skin) && line("kafa").contains(&paint(HAIR)));
        assert!(line("sol_on_kol").contains(&skin));
        assert!(line("sol_baldir").contains(&paint(SHOE)));
        assert!(line("govde").contains("(0.100, 0.350, 0.800)"));
    }

    #[test]
    fn beings_and_animals_get_no_human_face() {
        let p = crate::varlik::by_name("penguen").unwrap().kimilti();
        assert!(!give(&p).contains(&paint(HAIR)));
        let wolf = include_str!("../../../games/karakterler/kurt.kimilti");
        let m = give(wolf);
        assert!(!m.contains(&paint(HAIR)));
        // Its body lies along, its head keeps its muzzle and ears.
        assert!(m.contains("rot(0, 90, 0)") && m.matches("bevel(all").count() >= 4);
    }

    #[test]
    fn a_model_of_other_parts_stays_as_it_is() {
        let m = "kutu = cyl(0.1, 1) | mat(\"a\", color=(1, 0, 0))\n--- hareket ---\nsüre 1\n";
        assert_eq!(give(m), m);
    }
}

//! A game saved to go on later: where the character stands, how the game stands (time, lives,
//! gems), how its rules stand (things shown and taken, the bag, its numbers, which rules have
//! happened) and how many chasers there are, as a few lines of text the page keeps.
//!
//! Balls, crates, doors and chains are kept where they are (and those the code made), at rest.
//!
//! What is not kept: where the walkers, chasers and cars are (they start again from their own
//! places), walls and barrels broken in play, and actions the rules put off with `wait`.

use crate::props::Props;
use crate::rules::Game;
use crate::script::Script;

/// The first line of a saved game, with its version.
const HEAD: &str = "rr-save 1";

/// The character's place and way, as a saved game holds it.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Place {
    pub pos: [f32; 2],
    pub yaw: f32,
}

/// The saved game as text.
pub fn save(
    place: Place,
    game: Option<&Game>,
    script: Option<&Script>,
    chasers: usize,
    props: Option<&Props>,
) -> String {
    let mut out = vec![
        HEAD.to_string(),
        format!("hero {} {} {}", place.pos[0], place.pos[1], place.yaw),
        format!("chasers {chasers}"),
    ];
    if let Some(g) = game {
        out.push(g.save_line());
    }
    if let Some(s) = script {
        out.extend(s.save_lines());
    }
    if let Some(p) = props {
        out.extend(p.save_lines());
    }
    out.join("\n") + "\n"
}

/// What a loaded game asks of the player besides the game and its rules: where the character
/// goes, and how many chasers there are.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Loaded {
    pub place: Place,
    pub chasers: usize,
}

/// Takes up a saved game into `game` and `script`, or says why it cannot (another game's, or
/// spoilt). Nothing is changed when it cannot.
pub fn load(
    text: &str,
    game: Option<&mut Game>,
    script: Option<&mut Script>,
    props: Option<&mut Props>,
) -> Result<Loaded, String> {
    let mut lines = text.lines().filter(|l| !l.trim().is_empty());
    if lines.next() != Some(HEAD) {
        return Err("not a saved game".into());
    }
    let mut place = None;
    let mut chasers = 0;
    let mut game_line = None;
    let mut script_lines = Vec::new();
    let mut prop_lines = Vec::new();
    for line in lines {
        let words: Vec<&str> = line.split_whitespace().collect();
        match words.first().copied() {
            Some("hero") => {
                let n = |i: usize| {
                    words
                        .get(i)
                        .and_then(|v| v.parse::<f32>().ok())
                        .ok_or_else(|| format!("hero: {line:?}"))
                };
                place = Some(Place {
                    pos: [n(1)?, n(2)?],
                    yaw: n(3)?,
                });
            }
            Some("chasers") => {
                chasers = words
                    .get(1)
                    .and_then(|v| v.parse().ok())
                    .ok_or_else(|| format!("chasers: {line:?}"))?;
            }
            Some("game") => game_line = Some(words[1..].to_vec()),
            Some("prop") => prop_lines.push(line),
            _ => script_lines.push(line),
        }
    }
    let place = place.ok_or("no place for the character")?;
    // Tried on copies first, so a game that does not fit is left as it was.
    if let Some(g) = &game {
        let mut copy = (*g).clone();
        if let Some(w) = &game_line {
            copy.load_line(w)?;
        }
    }
    if game.is_some() != game_line.is_some() {
        return Err("another game's save".into());
    }
    if let Some(s) = &script {
        let mut copy = (*s).clone();
        for l in &script_lines {
            copy.load_line(l)?;
        }
    } else if !script_lines.is_empty() {
        return Err("another game's save".into());
    }
    let mut kept = Props::default();
    kept.load_lines(&prop_lines)?;
    if let (Some(g), Some(w)) = (game, &game_line) {
        g.load_line(w)?;
    }
    if let Some(s) = script {
        for l in &script_lines {
            s.load_line(l)?;
        }
        // The props the lines put down are in the save already, where they had got to.
        if !prop_lines.is_empty() {
            s.props.clear();
        }
    }
    if let Some(p) = props
        && !prop_lines.is_empty()
    {
        *p = kept;
    }
    Ok(Loaded { place, chasers })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::rules::{Events, State};
    use crate::script::{Do, Seen};
    use glam::Vec3;

    const RULES: &str = "
        thing anahtar item 10 0 0 shown
        thing kapı zone 0 0 20 hidden
        rule took anahtar => show kapı; puan +5
        rule after 2 => söyle Acele et
        rule ulaştı kapı => kazan
    ";

    #[test]
    fn a_game_saved_goes_on_where_it_was() {
        let mut game = Game::new(
            vec![Vec3::new(3.0, 0.0, 0.0), Vec3::new(50.0, 0.0, 0.0)],
            Some(120.0),
            Some(3),
        );
        let mut ev = Events::default();
        let mut script = Script::parse(RULES).unwrap();
        let mut todo = Vec::new();
        // Play: take the first gem and the key, let the "after 2" rule happen.
        for _ in 0..30 {
            game.step(0.1, Vec3::new(3.0, 0.0, 0.0), &[], &mut ev);
            let mut now = Vec::new();
            script.step(0.1, Vec3::new(10.0, 0.0, 0.0), &Seen::default(), &mut now);
            todo.extend(now);
        }
        assert_eq!(game.taken(), 1);
        assert!(todo.contains(&Do::Say("Acele et".into())));
        let place = Place {
            pos: [10.0, 0.5],
            yaw: 1.2,
        };
        let text = save(place, Some(&game), Some(&script), 6, None);

        // A new start of the same game, loaded.
        let mut game2 = Game::new(
            vec![Vec3::new(3.0, 0.0, 0.0), Vec3::new(50.0, 0.0, 0.0)],
            Some(120.0),
            Some(3),
        );
        let mut script2 = Script::parse(RULES).unwrap();
        let got = load(&text, Some(&mut game2), Some(&mut script2), None).unwrap();
        assert_eq!(got, Loaded { place, chasers: 6 });
        assert_eq!(game2.taken(), 1);
        assert_eq!(game2.state, State::Playing);
        assert!(game2.time.unwrap() < 118.0, "{:?}", game2.time);
        assert_eq!(script2.bag, script.bag);
        assert!(script2.things[1].shown, "the door stays open");
        assert_eq!(script2.numbers, script.numbers);
        // The same saved again is the same.
        assert_eq!(save(place, Some(&game2), Some(&script2), 6, None), text);
        // Rules that happened do not happen again.
        let mut again = Vec::new();
        script2.step(0.1, Vec3::new(10.0, 0.0, 0.0), &Seen::default(), &mut again);
        assert!(
            !again.iter().any(|d| matches!(d, Do::Say(_) | Do::Show(_))),
            "{again:?}"
        );
    }

    #[test]
    fn another_games_save_is_refused_and_changes_nothing() {
        let mut game = Game::new(vec![Vec3::ZERO], None, None);
        let mut script = Script::parse(RULES).unwrap();
        let text = save(
            Place {
                pos: [0.0, 0.0],
                yaw: 0.0,
            },
            Some(&game),
            Some(&script),
            0,
            None,
        );
        // Fewer gems: refused.
        let mut other = Game::new(vec![Vec3::ZERO, Vec3::X], None, None);
        assert!(load(&text, Some(&mut other), Some(&mut script), None).is_err());
        // Other rules: refused, and the game is not touched.
        let mut fewer = Script::parse("thing a item 1 0 0 shown\nrule took a => kazan").unwrap();
        let before = game.save_line();
        assert!(load(&text, Some(&mut game), Some(&mut fewer), None).is_err());
        assert_eq!(game.save_line(), before);
        assert!(load("hello", Some(&mut game), None, None).is_err());
        // A game with no gems at all saves and loads too.
        let mut bare = Game::new(Vec::new(), Some(60.0), Some(2));
        let text = save(
            Place {
                pos: [1.0, 2.0],
                yaw: 0.5,
            },
            Some(&bare),
            None,
            1,
            None,
        );
        let mut again = Game::new(Vec::new(), Some(60.0), Some(2));
        assert!(load(&text, Some(&mut again), None, None).is_ok(), "{text}");
        assert_eq!(again.save_line(), bare.save_line());
        bare.lives = Some(1);
        assert_ne!(again.save_line(), bare.save_line());
    }

    #[test]
    fn balls_and_doors_are_kept_where_they_got_to() {
        let mut script = Script::parse("prop ball 1 0 1\nprop door 0 0 4").unwrap();
        let mut props = Props::default();
        crate::script::apply_props(&mut script, &mut props, &[]);
        props.all[0].pos = Vec3::new(5.0, 0.35, 7.0);
        props.doors[0].open = -0.8;
        let place = Place {
            pos: [0.0, 0.0],
            yaw: 0.0,
        };
        let text = save(place, None, Some(&script), 0, Some(&props));
        // A new start of the same game: its lines would put the ball back where it began.
        let mut script2 = Script::parse("prop ball 1 0 1\nprop door 0 0 4").unwrap();
        let mut props2 = Props::default();
        load(&text, None, Some(&mut script2), Some(&mut props2)).unwrap();
        crate::script::apply_props(&mut script2, &mut props2, &[]);
        assert_eq!(props2.all.len(), 1);
        assert_eq!(props2.all[0].pos, Vec3::new(5.0, 0.35, 7.0));
        assert!((props2.doors[0].open + 0.8).abs() < 1e-6);
        // A spoilt prop line: refused, nothing changed.
        let bad = text.replace("prop door", "prop dooor");
        let mut props3 = Props::default();
        assert!(load(&bad, None, Some(&mut script2), Some(&mut props3)).is_err());
        assert!(props3.all.is_empty());
    }
}

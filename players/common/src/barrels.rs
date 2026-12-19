// Copyright 2026 Kaan Aykol and the Tellforge contributors (github.com/cykaan/tellforge)
// SPDX-License-Identifier: Apache-2.0

//! Barrels that blow up, and what any explosion does to the things around it.
//!
//! A barrel is a built piece (`built::Kind::Barrel`). It goes up when it is shot, when a car
//! runs into it, or when another explosion is near: each of these lights a short fuse, so a row
//! of barrels goes up one after another rather than all at once. Explosions from the rules
//! (`patlat`) and from burning cars come through here too.

use crate::built::{BARREL_R, Kind, Piece};
use crate::traffic::Traffic;
use glam::Vec3;

/// How long a barrel waits after it is lit: shot, run into, near a blast.
pub const SHOT_FUSE: f32 = 0.05;
pub const CAR_FUSE: f32 = 0.1;
pub const BLAST_FUSE: f32 = 0.3;
/// A car this fast (m/s) sets off a barrel it runs into.
pub const CAR_SETS_OFF: f32 = 2.0;
/// Within this part of a blast's reach, barrels go up and cars catch fire.
pub const CHAINS: f32 = 0.6;
/// How big a barrel's explosion is (as `Debris::explode` takes it); a car's is 3.
pub const SIZE: f32 = 2.2;

/// Barrels lit and waiting to go up.
#[derive(Default)]
pub struct Fuses {
    lit: Vec<(Vec3, f32)>,
}

impl Fuses {
    /// Light the barrel standing at `at` (once: a barrel already lit keeps its fuse).
    pub fn light(&mut self, at: Vec3, after: f32) {
        if !self.lit.iter().any(|(p, _)| p.distance(at) < 0.05) {
            self.lit.push((at, after));
        }
    }

    pub fn is_empty(&self) -> bool {
        self.lit.is_empty()
    }

    /// The barrels whose fuse has burnt down this step: where they stood.
    pub fn step(&mut self, dt: f32) -> Vec<Vec3> {
        let mut due = Vec::new();
        self.lit.retain_mut(|(at, left)| {
            *left -= dt;
            if *left <= 0.0 {
                due.push(*at);
                false
            } else {
                true
            }
        });
        due
    }
}

/// The barrels among `built`, where they stand.
pub fn all(built: &[Piece]) -> impl Iterator<Item = Vec3> + '_ {
    built.iter().filter(|p| p.kind == Kind::Barrel).map(|p| p.a)
}

/// The barrel a shot from `from` to `to` (on the ground) passes through first, if any.
pub fn shot(built: &[Piece], from: [f32; 2], to: [f32; 2]) -> Option<Vec3> {
    let (dx, dz) = (to[0] - from[0], to[1] - from[1]);
    let len2 = (dx * dx + dz * dz).max(1e-6);
    all(built)
        .filter_map(|b| {
            let t = (((b.x - from[0]) * dx + (b.z - from[1]) * dz) / len2).clamp(0.0, 1.0);
            let (px, pz) = (from[0] + dx * t, from[1] + dz * t);
            ((b.x - px).hypot(b.z - pz) < BARREL_R + 0.25).then_some((t, b))
        })
        .min_by(|a, b| a.0.total_cmp(&b.0))
        .map(|(_, b)| b)
}

/// The barrels a car is up against: along it, from its back to its front, a little wider than
/// it is.
pub fn by_car(built: &[Piece], c: &crate::traffic::Car) -> Vec<Vec3> {
    let reach = crate::traffic::LENGTH / 2.0;
    let (s, co) = c.yaw.sin_cos();
    all(built)
        .filter(|b| {
            (-1..=2).any(|k| {
                let f = reach * k as f32 / 2.0;
                let (x, z) = (c.pos[0] + s * f, c.pos[1] + co * f);
                (b.x - x).hypot(b.z - z) < BARREL_R + 1.0
            })
        })
        .collect()
}

/// The barrels the cars run into: those against a car moving faster than `CAR_SETS_OFF`.
pub fn run_into(built: &[Piece], traffic: &Traffic) -> Vec<Vec3> {
    traffic
        .cars
        .iter()
        .filter(|c| c.speed.abs() >= CAR_SETS_OFF)
        .flat_map(|c| by_car(built, c))
        .collect()
}

/// What an explosion at `at` sets off: barrels near it are lit, and cars near it are hurt
/// (close by, they catch fire and in time blow up themselves).
pub fn blast_reaches(built: &[Piece], traffic: Option<&mut Traffic>, at: Vec3, fuses: &mut Fuses) {
    let reach = crate::BLAST_REACH * CHAINS;
    for b in all(built) {
        let d = (b.x - at.x).hypot(b.z - at.z);
        if d > 0.1 && d < reach {
            fuses.light(b, BLAST_FUSE + 0.04 * d);
        }
    }
    if let Some(t) = traffic {
        for c in &mut t.cars {
            let d = (c.pos[0] - at.x).hypot(c.pos[1] - at.z);
            if d < reach && !c.ride.blown {
                let r = &mut c.ride;
                r.damage = r.damage.max(crate::traffic::BURNS);
            } else if d < crate::BLAST_REACH {
                c.ride.damage += crate::traffic::SMOKES * (1.0 - d / crate::BLAST_REACH);
            }
        }
    }
}

/// Take the barrel at `at` out of `built` (it has gone up). False if there was none.
pub fn remove(built: &mut Vec<Piece>, at: Vec3) -> bool {
    match built
        .iter()
        .position(|p| p.kind == Kind::Barrel && p.a.distance(at) < 0.05)
    {
        Some(k) => {
            built.remove(k);
            true
        }
        None => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn barrel(x: f32, z: f32) -> Piece {
        Piece {
            kind: Kind::Barrel,
            a: Vec3::new(x, 0.0, z),
            b: [x, z],
            height: 1.0,
        }
    }

    #[test]
    fn a_shot_finds_the_first_barrel_in_its_way() {
        let built = vec![barrel(10.0, 0.3), barrel(5.0, -0.2), barrel(3.0, 4.0)];
        let hit = shot(&built, [0.0, 0.0], [20.0, 0.0]).unwrap();
        assert_eq!(hit, Vec3::new(5.0, 0.0, -0.2));
        // Short of it, or wide of it: nothing.
        assert!(shot(&built, [0.0, 0.0], [4.0, 0.0]).is_none());
        assert!(shot(&built, [0.0, 2.0], [20.0, 2.0]).is_none());
    }

    #[test]
    fn barrels_go_up_one_after_another() {
        let mut built = vec![
            barrel(0.0, 0.0),
            barrel(2.0, 0.0),
            barrel(4.0, 0.0),
            barrel(30.0, 0.0),
        ];
        let mut fuses = Fuses::default();
        fuses.light(built[0].a, SHOT_FUSE);
        let mut went = Vec::new();
        let mut t = 0.0;
        while !fuses.is_empty() && t < 5.0 {
            for at in fuses.step(0.02) {
                assert!(remove(&mut built, at));
                blast_reaches(&built, None, at, &mut fuses);
                went.push((t, at.x));
            }
            t += 0.02;
        }
        let xs: Vec<f32> = went.iter().map(|w| w.1).collect();
        assert_eq!(xs, [0.0, 2.0, 4.0], "{went:?}");
        // Not at once: the farther, the later.
        assert!(
            went[1].0 > went[0].0 + 0.25 && went[2].0 > went[1].0 + 0.04,
            "{went:?}"
        );
        // The far one is left standing.
        assert_eq!(built.len(), 1);
    }
}

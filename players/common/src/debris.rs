//! Bits of things that break: a lamp's glass and post, a car's paint and lights when it crashes.
//! Each bit is a small box thrown out from where it broke; it flies, spins, bounces on the ground,
//! slides to rest, lies a while and sinks away. The players draw the bits of each kind (colour)
//! as copies of one box.

use glam::{Mat4, Quat, Vec3};
use rr_nav::NavGrid;

/// At most this many bits at once (the oldest go first).
pub const MOST: usize = 240;
/// Seconds a bit lies still before it sinks away, and how long that takes.
const LIES: f32 = 10.0;
const SINKS: f32 = 2.0;
const FALL: f32 = 9.8;

/// What bits are made of: their colour (above 1 glows).
pub const KINDS: [[f32; 3]; 8] = [
    [0.12, 0.12, 0.13], // dark metal (a lamp's post)
    [0.75, 0.88, 0.95], // glass
    [2.0, 1.7, 1.2],    // a lamp's glowing head
    // A car's paint, as `traffic::COLOURS`.
    [0.55, 0.06, 0.05],
    [0.08, 0.18, 0.45],
    [0.75, 0.75, 0.72],
    [0.06, 0.06, 0.07],
    crate::built::WALL, // a wall built in the editor
];
pub const METAL: usize = 0;
pub const GLASS: usize = 1;
pub const LAMP: usize = 2;
/// The first of the car paints: paint `p` is `PAINT + p`.
pub const PAINT: usize = 3;
pub const WALL: usize = PAINT + crate::traffic::PAINTS;

#[derive(Clone, Copy, Debug)]
struct Bit {
    pos: Vec3,
    vel: Vec3,
    turn: Quat,
    spin: Vec3,
    size: Vec3,
    kind: usize,
    /// Seconds at rest (0 while it moves).
    still: f32,
    /// Where the ground is under it, if the map has none there (a roof, the edge).
    floor: f32,
}

/// All the bits lying or flying about.
#[derive(Default)]
pub struct Debris {
    bits: Vec<Bit>,
    next: usize,
    seed: u32,
}

impl Debris {
    /// `n` bits of `kind` about `size` metres, thrown out from `at`: along `vel` (the speed of what
    /// broke them) and scattered every way at up to `spread` metres per second.
    pub fn burst(&mut self, at: Vec3, vel: Vec3, n: usize, kind: usize, size: f32, spread: f32) {
        for _ in 0..n {
            let r = Vec3::new(
                self.rand() * 2.0 - 1.0,
                self.rand(),
                self.rand() * 2.0 - 1.0,
            );
            let bit = Bit {
                pos: at + Vec3::new(r.x, r.y - 0.5, r.z) * size * 2.0,
                vel: vel + r * spread + Vec3::Y * spread * 0.4,
                turn: Quat::from_rotation_y(self.rand() * 6.3),
                spin: Vec3::new(self.rand() - 0.5, self.rand() - 0.5, self.rand() - 0.5) * 24.0,
                size: Vec3::new(
                    size * (0.5 + self.rand()),
                    size * (0.3 + self.rand() * 0.5),
                    size * (0.5 + self.rand()),
                ),
                kind: kind.min(KINDS.len() - 1),
                still: 0.0,
                floor: at.y - 0.5,
            };
            if self.bits.len() < MOST {
                self.bits.push(bit);
            } else {
                self.bits[self.next] = bit;
                self.next = (self.next + 1) % MOST;
            }
        }
    }

    /// A number from 0 to 1, the same every run.
    fn rand(&mut self) -> f32 {
        self.seed = self
            .seed
            .wrapping_mul(1_664_525)
            .wrapping_add(1_013_904_223);
        (self.seed >> 8) as f32 / (1u32 << 24) as f32
    }

    /// Moves every bit `dt` seconds on, over `ground` (bits off it fall to where they started).
    pub fn step(&mut self, dt: f32, ground: Option<&NavGrid>) {
        let dt = dt.clamp(0.0, 0.1);
        for b in &mut self.bits {
            let floor = ground
                .and_then(|g| g.height_at([b.pos.x, b.pos.z]))
                .unwrap_or(b.floor);
            let low = floor + b.size.y / 2.0;
            if b.still > 0.0 {
                b.still += dt;
                if b.still > LIES {
                    b.pos.y = low - b.size.y * ((b.still - LIES) / SINKS).min(1.0) * 1.5;
                }
                continue;
            }
            b.vel.y -= FALL * dt;
            b.pos += b.vel * dt;
            b.turn = (Quat::from_scaled_axis(b.spin * dt) * b.turn).normalize();
            if b.pos.y < low {
                b.pos.y = low;
                // Bounce, losing most of it; slide, rubbing; spin less.
                b.vel.y = -b.vel.y * 0.3;
                b.vel.x *= 0.6;
                b.vel.z *= 0.6;
                b.spin *= 0.5;
                if b.vel.length() < 0.6 {
                    // Lying flat on its widest side.
                    let (yaw, _, _) = b.turn.to_euler(glam::EulerRot::YXZ);
                    b.turn = Quat::from_rotation_y(yaw);
                    b.still = dt;
                }
            }
        }
        self.bits.retain(|b| b.still < LIES + SINKS);
        self.next %= self.bits.len().max(1);
    }

    /// The bits of `kind` as matrices (16 floats each), appended to `out`.
    pub fn instances(&self, kind: usize, out: &mut Vec<f32>) {
        for b in self.bits.iter().filter(|b| b.kind == kind) {
            let m = Mat4::from_scale_rotation_translation(b.size, b.turn, b.pos);
            out.extend(m.to_cols_array());
        }
    }

    pub fn count(&self, kind: usize) -> usize {
        self.bits.iter().filter(|b| b.kind == kind).count()
    }

    /// How many bits there are in all, and how many are still moving.
    pub fn moving(&self) -> (usize, usize) {
        (
            self.bits.len(),
            self.bits.iter().filter(|b| b.still == 0.0).count(),
        )
    }
}

/// What the driven car `car` broke this step, `hit` being how hard it ran into something (metres
/// per second) and `rolls` whether it just began to roll over: the lamps it ran into fall, their
/// glass and heads shatter and the car loses some speed; a hard crash or a roll sheds bits of its
/// paint and lights. Returns how many lamps it knocked over and whether it crashed.
pub fn car_breaks(
    car: &mut crate::traffic::Car,
    lamps: Option<&mut crate::lamps::Lamps>,
    debris: &mut Debris,
    hit: f32,
    rolls: bool,
) -> (usize, bool) {
    use crate::traffic::{LENGTH, WIDTH};
    let vel = Vec3::new(car.ride.vel[0], 0.0, car.ride.vel[1]);
    let mut knocked = 0;
    if let Some(l) = lamps {
        let half = [LENGTH / 2.0, WIDTH / 2.0];
        for i in l.run_into(car.pos, car.yaw, half, car.ride.vel) {
            let p = l.places[i];
            let head = p + Vec3::Y * crate::lamps::HEAD;
            debris.burst(head, vel * 0.5, 12, GLASS, 0.06, 3.0);
            debris.burst(head, vel * 0.5, 4, LAMP, 0.1, 2.0);
            debris.burst(p + Vec3::Y * 0.8, vel * 0.3, 3, METAL, 0.12, 1.5);
            car.ride.vel = [car.ride.vel[0] * 0.7, car.ride.vel[1] * 0.7];
            knocked += 1;
        }
    }
    let crashed = hit > 7.0 || rolls;
    if crashed {
        let (s, c) = car.yaw.sin_cos();
        let front = Vec3::new(
            car.pos[0] + s * LENGTH / 2.0,
            car.y + 0.7,
            car.pos[1] + c * LENGTH / 2.0,
        );
        let at = if rolls {
            Vec3::new(car.pos[0], car.y + 0.8, car.pos[1])
        } else {
            front
        };
        let n = if rolls {
            10
        } else {
            (hit * 0.8).clamp(4.0, 14.0) as usize
        };
        let paint = PAINT + car.paint.min(crate::traffic::PAINTS - 1);
        debris.burst(at, vel * 0.3, n, paint, 0.14, 3.0);
        debris.burst(at, vel * 0.3, n / 2 + 2, GLASS, 0.05, 3.5);
    }
    (knocked, crashed)
}

/// A box of 1 m each way, centred, for each kind (vertices as the players take them: position,
/// normal, colour).
pub fn meshes() -> Vec<Vec<f32>> {
    KINDS.iter().map(|c| crate::effects::cube(*c)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn bits_fly_bounce_come_to_rest_and_sink_away() {
        let g = NavGrid {
            origin: [0.0, 0.0],
            cell: 1.0,
            w: 60,
            h: 60,
            max_step: 0.4,
            heights: vec![0.0; 3600],
        };
        let mut d = Debris::default();
        d.burst(
            Vec3::new(30.0, 4.0, 30.0),
            Vec3::new(5.0, 0.0, 0.0),
            20,
            GLASS,
            0.1,
            3.0,
        );
        assert_eq!(d.count(GLASS), 20);
        assert_eq!(d.moving(), (20, 20));
        let mut out = Vec::new();
        d.instances(GLASS, &mut out);
        assert_eq!(out.len(), 20 * 16);
        // A few seconds on: all lie on the ground, mostly along the way they were thrown.
        for _ in 0..300 {
            d.step(1.0 / 60.0, Some(&g));
        }
        assert_eq!(d.moving().1, 0, "all at rest");
        let mut sum = Vec3::ZERO;
        for b in &d.bits {
            assert!(b.pos.y > -0.01 && b.pos.y < 0.2, "{}", b.pos);
            sum += b.pos;
        }
        assert!(sum.x / 20.0 > 32.0, "thrown on: {}", sum / 20.0);
        // Then they sink and go.
        for _ in 0..(13 * 60) {
            d.step(1.0 / 60.0, Some(&g));
        }
        assert_eq!(d.moving().0, 0);
        // Never more than MOST: the oldest give way.
        for _ in 0..30 {
            d.burst(Vec3::Y, Vec3::ZERO, 10, METAL, 0.1, 1.0);
        }
        assert_eq!(d.moving().0, MOST);
        assert_eq!(meshes().len(), KINDS.len());
        assert_eq!(KINDS[WALL], crate::built::WALL);
        for (p, c) in crate::traffic::COLOURS.iter().enumerate() {
            assert_eq!(KINDS[PAINT + p], *c);
        }
    }

    #[test]
    fn a_driven_car_breaks_lamps_and_sheds_bits_in_a_crash() {
        let mut car = crate::traffic::Car::parked([10.0, 0.0], 0.0, 1);
        car.ride.vel = [0.0, 12.0];
        let mut lamps = crate::lamps::Lamps::from_flat(&[10.3, 0.0, 2.0]);
        let mut d = Debris::default();
        let (k, crashed) = car_breaks(&mut car, Some(&mut lamps), &mut d, 0.0, false);
        assert_eq!((k, crashed), (1, false));
        assert!(lamps.is_down(0));
        assert!((car.ride.vel[1] - 8.4).abs() < 1e-4, "it slowed");
        assert_eq!((d.count(GLASS), d.count(LAMP), d.count(METAL)), (12, 4, 3));
        // A hard crash sheds its paint (blue) and glass.
        let (k, crashed) = car_breaks(&mut car, Some(&mut lamps), &mut d, 12.0, false);
        assert_eq!((k, crashed), (0, true));
        assert_eq!(d.count(PAINT + 1), 9);
        // A soft bump sheds nothing.
        let before = d.moving().0;
        car_breaks(&mut car, None, &mut d, 3.0, false);
        assert_eq!(d.moving().0, before);
    }
}

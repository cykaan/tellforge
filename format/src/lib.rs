// Copyright 2026 Kaan Aykol and the Tellforge contributors (github.com/cykaan/tellforge)
// SPDX-License-Identifier: Apache-2.0

//! The `.rrm` map format: a level that never moves, made small for download.
//!
//! - positions are 16-bit steps inside the map's bounding box (about 7 mm on a 480 m map), stored
//!   as all x, then all y, then all z, which compresses far better than x,y,z,x,y,z;
//! - indices are stored as the difference from the one before, mostly small numbers;
//! - normals are not stored: the player works them out from the triangles ([`normals`]);
//! - colours are one per group of vertices (one group per material).
//!
//! The factory gzips the result; together that is about 18 times smaller than the `.glb`.
//!
//! The `.rra` format (below [`Model`]) holds a small moving model: its node tree, its meshes,
//! its clips and the order to play them in, so the player needs no `.glb` reader at all.
//!
//! Layout (little-endian): `RRM2`, u32 vertices, u32 indices, u32 groups, f32×3 low corner,
//! f32×3 high corner, groups (u32 first vertex, u32 vertex count, f32×3 colour, and from `RRM2` a u32
//! material, see [`material`]), u16 x[], u16 y[], u16 z[], i32 index deltas[]. `RRM1` files (no
//! material) are still read.

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Group {
    pub first: u32,
    pub count: u32,
    pub color: [f32; 3],
    /// What it is made of, for how it is drawn (see [`material`]).
    pub material: u8,
}

/// What a part of the map is made of: the players draw a pattern of its own on each (bricks,
/// tiles, asphalt...) without any picture files.
pub mod material {
    pub const PLAIN: u8 = 0;
    pub const GROUND: u8 = 1;
    pub const ROAD: u8 = 2;
    /// A building's plastered walls.
    pub const WALL: u8 = 3;
    pub const ROOF: u8 = 4;
    /// Stone slabs on a front.
    pub const STONE: u8 = 5;
    pub const LEAVES: u8 = 6;
    pub const BARK: u8 = 7;
    pub const GLASS: u8 = 8;

    /// The material of a part of a map by its name in the `.glb` (as Fl0wers names them:
    /// "ground", "roads", "walls_…", "roofs_…", "facade_slabs", "facade_glass", "trees_…",
    /// "tree_trunks…").
    pub fn of_name(name: &str) -> u8 {
        let n = name.to_ascii_lowercase();
        // Paint on the roads (Fl0wers' lane lines and crossings) is plain white, not asphalt.
        if n.starts_with("road_paint") || n.starts_with("lane_marking") {
            PLAIN
        } else if n.starts_with("ground") || n.starts_with("grass") || n.starts_with("terrain") {
            GROUND
        } else if n.starts_with("road") || n.starts_with("street") || n.starts_with("path") {
            ROAD
        } else if n.starts_with("wall") {
            WALL
        } else if n.starts_with("roof") {
            ROOF
        } else if n.starts_with("facade_slab") || n.starts_with("stone") {
            STONE
        } else if n.starts_with("facade_glass") || n.starts_with("glass") || n.starts_with("window")
        {
            GLASS
        } else if n.starts_with("tree_trunk") || n.starts_with("trunk") {
            BARK
        } else if n.starts_with("tree") || n.starts_with("leaves") || n.starts_with("bush") {
            LEAVES
        } else {
            PLAIN
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct MapMesh {
    pub positions: Vec<[f32; 3]>,
    pub indices: Vec<u32>,
    pub groups: Vec<Group>,
}

const MAGIC: &[u8; 4] = b"RRM2";
const MAGIC_1: &[u8; 4] = b"RRM1";

pub fn encode(m: &MapMesh) -> Vec<u8> {
    let (mut lo, mut hi) = ([f32::MAX; 3], [f32::MIN; 3]);
    for p in &m.positions {
        for a in 0..3 {
            lo[a] = lo[a].min(p[a]);
            hi[a] = hi[a].max(p[a]);
        }
    }
    if m.positions.is_empty() {
        (lo, hi) = ([0.0; 3], [0.0; 3]);
    }
    let mut o = Vec::with_capacity(48 + m.positions.len() * 6 + m.indices.len() * 4);
    o.extend_from_slice(MAGIC);
    for n in [m.positions.len(), m.indices.len(), m.groups.len()] {
        o.extend_from_slice(&(n as u32).to_le_bytes());
    }
    for v in lo.iter().chain(&hi) {
        o.extend_from_slice(&v.to_le_bytes());
    }
    for g in &m.groups {
        o.extend_from_slice(&g.first.to_le_bytes());
        o.extend_from_slice(&g.count.to_le_bytes());
        for c in g.color {
            o.extend_from_slice(&c.to_le_bytes());
        }
        o.extend_from_slice(&u32::from(g.material).to_le_bytes());
    }
    for a in 0..3 {
        let span = hi[a] - lo[a];
        for p in &m.positions {
            let q = if span > 0.0 {
                ((p[a] - lo[a]) / span * 65535.0).round()
            } else {
                0.0
            };
            o.extend_from_slice(&(q as u16).to_le_bytes());
        }
    }
    let mut prev = 0i64;
    for &i in &m.indices {
        o.extend_from_slice(&((i as i64 - prev) as i32).to_le_bytes());
        prev = i as i64;
    }
    o
}

pub fn decode(b: &[u8]) -> Result<MapMesh, String> {
    let mut at = 0usize;
    let mut take = |n: usize| -> Result<&[u8], String> {
        let s = at
            .checked_add(n)
            .and_then(|end| b.get(at..end))
            .ok_or("map file is cut short")?;
        at += n;
        Ok(s)
    };
    let magic = take(4)?;
    let with_material = magic == MAGIC;
    if !with_material && magic != MAGIC_1 {
        return Err("not a Tellforge map (.rrm) file".into());
    }
    let mut u32s = |n: usize| -> Result<Vec<u32>, String> {
        Ok(take(n.checked_mul(4).ok_or("map file is broken")?)?
            .as_chunks::<4>()
            .0
            .iter()
            .map(|c| u32::from_le_bytes(*c))
            .collect())
    };
    let head = u32s(3)?;
    let (nv, ni, ng) = (head[0] as usize, head[1] as usize, head[2] as usize);
    let f = |x: u32| f32::from_bits(x);
    let corners: Vec<f32> = u32s(6)?.into_iter().map(f).collect();
    let mut groups = Vec::with_capacity(ng);
    for _ in 0..ng.min(b.len()) {
        let g = u32s(if with_material { 6 } else { 5 })?;
        groups.push(Group {
            first: g[0],
            count: g[1],
            color: [f(g[2]), f(g[3]), f(g[4])],
            material: g.get(5).map_or(0, |&m| m.min(255) as u8),
        });
    }
    let q = take(nv.checked_mul(6).ok_or("map file is broken")?)?;
    let axis = |a: usize, i: usize| {
        let s = u16::from_le_bytes([q[(a * nv + i) * 2], q[(a * nv + i) * 2 + 1]]) as f32;
        corners[a] + s / 65535.0 * (corners[a + 3] - corners[a])
    };
    let positions = (0..nv)
        .map(|i| [axis(0, i), axis(1, i), axis(2, i)])
        .collect();
    let mut prev = 0i64;
    let mut indices = Vec::with_capacity(ni);
    for c in take(ni.checked_mul(4).ok_or("map file is broken")?)?
        .as_chunks::<4>()
        .0
    {
        prev += i32::from_le_bytes(*c) as i64;
        if prev < 0 || prev as usize >= nv {
            return Err("map file has a bad triangle".into());
        }
        indices.push(prev as u32);
    }
    for g in &groups {
        if g.first as usize + g.count as usize > nv {
            return Err("map file has a bad colour group".into());
        }
    }
    Ok(MapMesh {
        positions,
        indices,
        groups,
    })
}

/// Smooth normals from the triangles (each face weighted by its area). Where the original model
/// had a hard edge its vertices are already separate, so those edges stay hard.
pub fn normals(m: &MapMesh) -> Vec<[f32; 3]> {
    let mut n = vec![[0.0f32; 3]; m.positions.len()];
    for t in m.indices.as_chunks::<3>().0 {
        let [a, b, c] = [t[0], t[1], t[2]].map(|i| m.positions[i as usize]);
        let (u, v) = (
            [b[0] - a[0], b[1] - a[1], b[2] - a[2]],
            [c[0] - a[0], c[1] - a[1], c[2] - a[2]],
        );
        let f = [
            u[1] * v[2] - u[2] * v[1],
            u[2] * v[0] - u[0] * v[2],
            u[0] * v[1] - u[1] * v[0],
        ];
        for &i in t {
            for k in 0..3 {
                n[i as usize][k] += f[k];
            }
        }
    }
    for v in &mut n {
        let l = (v[0] * v[0] + v[1] * v[1] + v[2] * v[2]).sqrt();
        *v = if l > 0.0 {
            [v[0] / l, v[1] / l, v[2] / l]
        } else {
            [0.0, 1.0, 0.0]
        };
    }
    n
}

/// A moving model: nodes with their rest pose, one mesh per drawn node, its clips, and the order
/// they are played in.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Model {
    pub nodes: Vec<Node>,
    pub parts: Vec<Part>,
    pub clips: Vec<Clip>,
    pub show: Show,
}

/// One animation. Nodes it does not mention stay in their rest pose.
#[derive(Debug, Clone, PartialEq)]
pub struct Clip {
    pub name: String,
    /// Goes round and round; otherwise it stops at its end and stays there.
    pub looped: bool,
    pub seconds: f32,
    pub channels: Vec<Channel>,
}

/// What the model does: clips one after another.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Show {
    pub steps: Vec<Step>,
    /// From the top again after the last one; otherwise it stays in the last one.
    pub again: bool,
    /// Seconds to ease from one clip into the next.
    pub blend: f32,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Step {
    pub clip: u32,
    pub seconds: f32,
}

#[derive(Debug, Clone, PartialEq)]
pub struct Node {
    pub parent: Option<u32>,
    pub translation: [f32; 3],
    pub rotation: [f32; 4],
    pub scale: [f32; 3],
}

/// Triangles of one node, ready to draw: position, normal and colour per vertex (9 floats).
#[derive(Debug, Clone, PartialEq)]
pub struct Part {
    pub node: u32,
    pub vertices: Vec<[f32; 9]>,
}

#[derive(Debug, Clone, Copy, PartialEq)]
pub enum Path {
    Translation,
    Rotation,
    Scale,
}

/// Keyframes of one property of one node: `values` has 3 floats per key (4 for rotation).
#[derive(Debug, Clone, PartialEq)]
pub struct Channel {
    pub node: u32,
    pub path: Path,
    pub times: Vec<f32>,
    pub values: Vec<f32>,
}

const MODEL_MAGIC: &[u8; 4] = b"RRA2";

impl Path {
    pub fn width(self) -> usize {
        if self == Path::Rotation { 4 } else { 3 }
    }
}

pub fn encode_model(m: &Model) -> Vec<u8> {
    let mut o = MODEL_MAGIC.to_vec();
    let u = |o: &mut Vec<u8>, v: u32| o.extend_from_slice(&v.to_le_bytes());
    let f =
        |o: &mut Vec<u8>, v: &[f32]| v.iter().for_each(|x| o.extend_from_slice(&x.to_le_bytes()));
    u(&mut o, m.nodes.len() as u32);
    for n in &m.nodes {
        u(&mut o, n.parent.unwrap_or(u32::MAX));
        f(&mut o, &n.translation);
        f(&mut o, &n.rotation);
        f(&mut o, &n.scale);
    }
    u(&mut o, m.parts.len() as u32);
    for p in &m.parts {
        u(&mut o, p.node);
        u(&mut o, p.vertices.len() as u32);
        p.vertices.iter().for_each(|v| f(&mut o, v));
    }
    u(&mut o, m.clips.len() as u32);
    for c in &m.clips {
        u(&mut o, c.name.len() as u32);
        o.extend_from_slice(c.name.as_bytes());
        u(&mut o, c.looped as u32);
        f(&mut o, &[c.seconds]);
        u(&mut o, c.channels.len() as u32);
        for c in &c.channels {
            u(&mut o, c.node);
            u(&mut o, c.path as u32);
            u(&mut o, c.times.len() as u32);
            f(&mut o, &c.times);
            f(&mut o, &c.values);
        }
    }
    u(&mut o, m.show.steps.len() as u32);
    for s in &m.show.steps {
        u(&mut o, s.clip);
        f(&mut o, &[s.seconds]);
    }
    u(&mut o, m.show.again as u32);
    f(&mut o, &[m.show.blend]);
    o
}

pub fn decode_model(b: &[u8]) -> Result<Model, String> {
    let mut rd = Reader { b, at: 0 };
    if rd.take(4)? != MODEL_MAGIC {
        return Err("not a Tellforge model (.rra) file".into());
    }
    let mut model = Model::default();
    // Counts come from the file; every read is checked, so a broken count only ends in an error.
    let nn = rd.u32()? as usize;
    for _ in 0..nn.min(b.len()) {
        let parent = rd.u32()?;
        let v = rd.floats(10)?;
        model.nodes.push(Node {
            parent: (parent != u32::MAX).then_some(parent),
            translation: [v[0], v[1], v[2]],
            rotation: [v[3], v[4], v[5], v[6]],
            scale: [v[7], v[8], v[9]],
        });
    }
    let np = rd.u32()? as usize;
    for _ in 0..np.min(b.len()) {
        let node = rd.u32()?;
        let nv = rd.u32()? as usize;
        let v = rd.floats(nv.checked_mul(9).ok_or("model file is broken")?)?;
        let vertices = v.as_chunks::<9>().0.to_vec();
        model.parts.push(Part { node, vertices });
    }
    let nc = rd.u32()? as usize;
    for _ in 0..nc.min(b.len()) {
        let n = rd.u32()? as usize;
        let name = String::from_utf8(rd.take(n)?.to_vec())
            .map_err(|_| "model file has a broken clip name")?;
        let looped = rd.u32()? != 0;
        let seconds = rd.floats(1)?[0];
        let channels = channels(&mut rd)?;
        model.clips.push(Clip {
            name,
            looped,
            seconds,
            channels,
        });
    }
    let ns = rd.u32()? as usize;
    for _ in 0..ns.min(b.len()) {
        let clip = rd.u32()?;
        let seconds = rd.floats(1)?[0];
        model.show.steps.push(Step { clip, seconds });
    }
    model.show.again = rd.u32()? != 0;
    model.show.blend = rd.floats(1)?[0];
    let n = model.nodes.len() as u32;
    let bad_parent = model.nodes.iter().any(|x| x.parent.is_some_and(|p| p >= n));
    let mut moved = model.clips.iter().flat_map(|c| &c.channels);
    if bad_parent
        || model.parts.iter().any(|p| p.node >= n)
        || moved.any(|c| c.node >= n)
        || (model.show.steps.iter()).any(|s| s.clip as usize >= model.clips.len())
    {
        return Err("model file points at a node or clip it does not have".into());
    }
    // Times are added up and divided by: only plain, forward ones.
    let mut times = (model.clips.iter().map(|c| c.seconds))
        .chain(model.show.steps.iter().map(|s| s.seconds))
        .chain([model.show.blend]);
    if times.any(|t| !t.is_finite() || t < 0.0) {
        return Err("model file has a broken clip length".into());
    }
    Ok(model)
}

fn channels(rd: &mut Reader) -> Result<Vec<Channel>, String> {
    let mut out = Vec::new();
    let n = rd.u32()? as usize;
    for _ in 0..n.min(rd.b.len()) {
        let node = rd.u32()?;
        let path = match rd.u32()? {
            0 => Path::Translation,
            1 => Path::Rotation,
            2 => Path::Scale,
            _ => return Err("model file has an unknown animation kind".into()),
        };
        let nk = rd.u32()? as usize;
        let times = rd.floats(nk)?;
        let values = rd.floats(nk.checked_mul(path.width()).ok_or("model file is broken")?)?;
        out.push(Channel {
            node,
            path,
            times,
            values,
        });
    }
    Ok(out)
}

struct Reader<'a> {
    b: &'a [u8],
    at: usize,
}

impl Reader<'_> {
    fn take(&mut self, n: usize) -> Result<&[u8], String> {
        let s = self
            .at
            .checked_add(n)
            .and_then(|end| self.b.get(self.at..end))
            .ok_or("model file is cut short")?;
        self.at += n;
        Ok(s)
    }
    fn u32(&mut self) -> Result<u32, String> {
        Ok(u32::from_le_bytes(self.take(4)?.try_into().unwrap()))
    }
    fn floats(&mut self, n: usize) -> Result<Vec<f32>, String> {
        let s = self.take(n.checked_mul(4).ok_or("model file is broken")?)?;
        Ok(s.as_chunks::<4>()
            .0
            .iter()
            .map(|c| f32::from_le_bytes(*c))
            .collect())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn sample() -> MapMesh {
        MapMesh {
            positions: vec![
                [-200.0, 0.0, -150.0],
                [240.0, 0.0, -150.0],
                [0.0, 42.0, 150.0],
                [1.234, 5.678, 9.1011],
            ],
            indices: vec![0, 1, 2, 3, 2, 1],
            groups: vec![
                Group {
                    first: 0,
                    count: 3,
                    color: [1.0, 0.5, 0.25],
                    material: material::ROOF,
                },
                Group {
                    first: 3,
                    count: 1,
                    color: [0.0, 0.0, 1.0],
                    material: material::PLAIN,
                },
            ],
        }
    }

    #[test]
    fn old_maps_without_materials_are_still_read() {
        let m = sample();
        // An `RRM1` file: the same, without the material after each group's colour.
        let new = encode(&m);
        let mut old = b"RRM1".to_vec();
        let head = 4 + 12 + 24;
        old.extend_from_slice(&new[4..head]);
        let mut at = head;
        for _ in &m.groups {
            old.extend_from_slice(&new[at..at + 20]);
            at += 24;
        }
        old.extend_from_slice(&new[at..]);
        let d = decode(&old).unwrap();
        assert_eq!(d.indices, m.indices);
        assert!(d.groups.iter().all(|g| g.material == material::PLAIN));
        assert_eq!(d.groups[0].color, m.groups[0].color);
    }

    #[test]
    fn materials_by_name() {
        use material::*;
        for (name, want) in [
            ("ground", GROUND),
            ("roads", ROAD),
            ("walls_e9e2d0", WALL),
            ("roofs_7a261f", ROOF),
            ("facade_slabs", STONE),
            ("facade_glass", GLASS),
            ("facade_doors", PLAIN),
            ("trees_broadleaf_0", LEAVES),
            ("tree_trunks_birch", BARK),
        ] {
            assert_eq!(of_name(name), want, "{name}");
        }
    }

    #[test]
    fn round_trip_keeps_everything_within_a_centimetre() {
        let m = sample();
        let d = decode(&encode(&m)).unwrap();
        assert_eq!(d.indices, m.indices);
        assert_eq!(d.groups, m.groups);
        for (a, b) in d.positions.iter().zip(&m.positions) {
            for k in 0..3 {
                assert!((a[k] - b[k]).abs() < 0.01, "{a:?} vs {b:?}");
            }
        }
    }

    #[test]
    fn broken_files_are_refused_not_crashed_on() {
        let e = encode(&sample());
        assert!(decode(b"GLB!").is_err());
        for cut in [3, 10, 40, e.len() - 1] {
            assert!(decode(&e[..cut]).is_err(), "cut at {cut}");
        }
        let mut bad = e.clone();
        let n = bad.len();
        bad[n - 4..].copy_from_slice(&1000i32.to_le_bytes());
        assert!(decode(&bad).is_err());
    }

    #[test]
    fn empty_map_round_trips() {
        assert_eq!(
            decode(&encode(&MapMesh::default())).unwrap(),
            MapMesh::default()
        );
    }

    fn walker() -> Model {
        Model {
            nodes: vec![
                Node {
                    parent: None,
                    translation: [0.0; 3],
                    rotation: [0.0, 0.0, 0.0, 1.0],
                    scale: [1.0; 3],
                },
                Node {
                    parent: Some(0),
                    translation: [0.0, 1.0, 0.0],
                    rotation: [0.0, 0.0, 0.0, 1.0],
                    scale: [1.0; 3],
                },
            ],
            parts: vec![Part {
                node: 1,
                vertices: vec![[1.0, 2.0, 3.0, 0.0, 1.0, 0.0, 1.0, 0.5, 0.0]; 3],
            }],
            clips: vec![Clip {
                name: "yürü".into(),
                looped: true,
                seconds: 1.0,
                channels: vec![
                    Channel {
                        node: 1,
                        path: Path::Rotation,
                        times: vec![0.0, 1.0],
                        values: vec![0.0, 0.0, 0.0, 1.0, 0.0, 1.0, 0.0, 0.0],
                    },
                    Channel {
                        node: 0,
                        path: Path::Translation,
                        times: vec![0.0],
                        values: vec![1.0, 2.0, 3.0],
                    },
                ],
            }],
            show: Show {
                steps: vec![Step {
                    clip: 0,
                    seconds: 2.5,
                }],
                again: true,
                blend: 0.2,
            },
        }
    }

    #[test]
    fn model_round_trips_exactly() {
        let m = walker();
        assert_eq!(decode_model(&encode_model(&m)).unwrap(), m);
    }

    #[test]
    fn broken_model_files_are_refused_not_crashed_on() {
        let e = encode_model(&walker());
        assert!(decode_model(b"RRM1").is_err());
        for cut in 0..e.len() {
            assert!(decode_model(&e[..cut]).is_err(), "cut at {cut}");
        }
        let mut bad = e.clone();
        bad[8..12].copy_from_slice(&7u32.to_le_bytes()); // first node's parent: no node 7
        assert!(decode_model(&bad).is_err());
        // The show: one step (clip, seconds), again, blend.
        let n = e.len();
        let mut no_clip = e.clone();
        no_clip[n - 16..n - 12].copy_from_slice(&3u32.to_le_bytes());
        assert!(decode_model(&no_clip).is_err());
        for (at, bad) in [(n - 12, f32::NAN), (n - 4, -1.0)] {
            let mut e = e.clone();
            e[at..at + 4].copy_from_slice(&bad.to_le_bytes());
            assert!(decode_model(&e).is_err(), "{bad}");
        }
        let mut huge = e.clone();
        huge[4..8].copy_from_slice(&u32::MAX.to_le_bytes()); // absurd node count
        assert!(decode_model(&huge).is_err());
    }

    #[test]
    fn normals_face_up_on_flat_ground() {
        let m = MapMesh {
            positions: vec![[0.0, 0.0, 0.0], [0.0, 0.0, 1.0], [1.0, 0.0, 0.0]],
            indices: vec![0, 1, 2],
            groups: vec![],
        };
        assert_eq!(normals(&m)[0], [0.0, 1.0, 0.0]);
    }
}

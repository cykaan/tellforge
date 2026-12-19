// Copyright 2026 Kaan Aykol and the Tellforge contributors (github.com/cykaan/tellforge)
// SPDX-License-Identifier: Apache-2.0

//! Pictures of models of one's own, drawn as real textures (sharp up close).
//!
//! The page reads a `.glb`'s pictures and hands them over in `textures.bin`: each one SIZE × SIZE
//! pixels, four bytes a pixel (red, green, blue, alpha; sRGB), one after another. A model's
//! corners drawn from a picture are coloured (u, v, -1 - which), see the players' shaders.

/// Each picture's width and height, in pixels.
pub const SIZE: u32 = 512;
/// At most this many pictures in a game.
pub const MOST: u32 = 8;

/// The pictures in `bytes` (as many whole ones as there are, at most MOST).
pub fn count(bytes: &[u8]) -> u32 {
    ((bytes.len() / (SIZE * SIZE * 4) as usize) as u32).min(MOST)
}

/// Picture `k` of `bytes`, with its smaller copies for far away: SIZE, SIZE / 2, … 1 pixels
/// across, each pixel the average of four of the one before (averaged as light, not as sRGB
/// numbers, so a fine pattern does not darken far away).
pub fn levels(bytes: &[u8], k: u32) -> Vec<Vec<u8>> {
    let n = (SIZE * SIZE * 4) as usize;
    let first = bytes[k as usize * n..(k as usize + 1) * n].to_vec();
    let mut out = vec![first];
    let mut size = SIZE as usize;
    while size > 1 {
        let half = size / 2;
        let last = out.last().expect("one at least");
        let mut next = vec![0u8; half * half * 4];
        for y in 0..half {
            for x in 0..half {
                for c in 0..4 {
                    let at =
                        |dx: usize, dy: usize| last[((2 * y + dy) * size + 2 * x + dx) * 4 + c];
                    let four = [at(0, 0), at(1, 0), at(0, 1), at(1, 1)];
                    next[(y * half + x) * 4 + c] = if c == 3 {
                        (four.iter().map(|&v| u32::from(v)).sum::<u32>() / 4) as u8
                    } else {
                        to_srgb(four.iter().map(|&v| to_light(v)).sum::<f32>() / 4.0)
                    };
                }
            }
        }
        out.push(next);
        size = half;
    }
    out
}

fn to_light(v: u8) -> f32 {
    (f32::from(v) / 255.0).powf(2.2)
}

fn to_srgb(l: f32) -> u8 {
    (l.powf(1.0 / 2.2) * 255.0).round().clamp(0.0, 255.0) as u8
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_picture_gets_its_smaller_copies() {
        let n = (SIZE * SIZE * 4) as usize;
        // Two pictures: black and white squares one pixel big, then all red.
        let mut bytes = vec![0u8; 2 * n];
        for i in 0..(SIZE * SIZE) as usize {
            let (x, y) = (i % SIZE as usize, i / SIZE as usize);
            let v = if (x + y) % 2 == 0 { 255 } else { 0 };
            bytes[i * 4..i * 4 + 4].copy_from_slice(&[v, v, v, 255]);
            bytes[n + i * 4..n + i * 4 + 4].copy_from_slice(&[255, 0, 0, 255]);
        }
        bytes.extend([1, 2, 3]); // a broken end is left out
        assert_eq!(count(&bytes), 2);
        let first = levels(&bytes, 0);
        assert_eq!(first.len(), 10); // 512, 256, … 1
        assert_eq!(first[9].len(), 4);
        // Half light, not half the number: 186, not 128.
        assert!((first[1][0] as i32 - 186).abs() <= 1, "{}", first[1][0]);
        assert_eq!(levels(&bytes, 1)[9], vec![255, 0, 0, 255]);
        assert_eq!(count(&vec![0u8; 20 * n]), MOST);
    }
}

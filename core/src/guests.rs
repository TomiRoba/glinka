//! Who comes to the auction: every time other people, in clothes of other
//! colours. Their portraits are kept with white clothes, the dye comes here.

use crate::crowd::{ACROSS, CELL};
use crate::order::PEOPLE;
use crate::rng::Rng;

/// Pictures one after the other, each with its length before it.
const PACK: &[u8] = include_bytes!("../assets/guests.bin");
pub const GUESTS: usize = 24;

const DYES: [u32; 16] = [0xC0503C, 0x3F7F78, 0xD9A441, 0x4A6A92, 0x7D5A8A, 0x6E8E52, 0xC46A8A, 0xB87A48, 0x3A3F52, 0xE6DCC8, 0x8E3B46, 0x5FA0A8, 0xE08A5A, 0x9DB4C8, 0x55684A, 0x2F6E4E];

/// The people of one auction and their picture, laid out like that of the customers.
pub struct Cast { pub who: [u8; PEOPLE], pub size: (usize, usize), pub px: Vec<u8> }

fn picture(k: usize) -> &'static [u8] {
    let mut p = PACK;
    for i in 0.. {
        let (n, rest) = p.split_at(4);
        let n = u32::from_le_bytes([n[0], n[1], n[2], n[3]]) as usize;
        if i == k { return &rest[..n] }
        p = &rest[n..];
    }
    &[]
}

/// Chooses people who were not there the last time. The same seed gives the same people.
pub fn choose(seed: u64, last: &[u8]) -> [u8; PEOPLE] {
    let mut rng = Rng::new(seed);
    let mut free: Vec<u8> = (0..GUESTS as u8).filter(|k| !last.contains(k)).collect();
    std::array::from_fn(|_| free.swap_remove(rng.below(free.len())))
}

/// Takes a moment, so it is done beside the game.
pub fn cast(seed: u64, last: &[u8]) -> Cast {
    let who = choose(seed, last);
    let mut rng = Rng::new(seed ^ 0xD7E5);
    let (w, h) = (ACROSS * CELL, PEOPLE * 4 / ACROSS * CELL);
    let mut px = vec![0u8; w * h * 4];
    // Nobody wants to wear what somebody else wears.
    let mut dyes: Vec<u32> = Vec::new();
    for (slot, k) in who.iter().enumerate() {
        if dyes.len() < 2 { dyes = DYES.to_vec(); }
        let mut dye = || { let c = dyes.swap_remove(rng.below(dyes.len())); [16, 8, 0].map(|s| (c >> s & 255) as i32 * 256 / 224) };
        let dye = [dye(), dye()];
        let (pw, _, src) = crate::draw::decode_rgba(picture(*k as usize));
        let (x0, y0) = (slot * 4 % ACROSS * CELL, slot * 4 / ACROSS * CELL);
        for y in 0..CELL {
            let color = &src[y * pw * 4..][..pw * 4];
            let mask = &src[(y + CELL) * pw * 4..][..pw * 4];
            let out = &mut px[((y0 + y) * w + x0) * 4..][..pw * 4];
            for ((o, c), m) in out.chunks_exact_mut(4).zip(color.chunks_exact(4)).zip(mask.chunks_exact(4)) {
                let a = c[3] as i32;
                if a == 0 { continue }
                for i in 0..3 {
                    let t = 256 + (m[0] as i32 * (dye[0][i] - 256) + m[1] as i32 * (dye[1][i] - 256)) / 255;
                    o[i] = ((c[i] as i32 * t >> 8).clamp(0, 255) * a / 255) as u8;
                }
                o[3] = a as u8;
            }
        }
    }
    Cast { who, size: (w, h), px }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn other_people_every_time() {
        let mut last = [255u8; PEOPLE];
        for seed in 0..200 {
            let now = choose(seed, &last);
            for (i, k) in now.iter().enumerate() { assert!((*k as usize) < GUESTS && !last.contains(k) && !now[..i].contains(k)); }
            last = now;
        }
    }

    #[test]
    fn clothes_change_and_faces_stay() {
        let (a, b) = (cast(1, &[]), cast(1, &[]));
        assert!(a.px == b.px && a.px.len() == a.size.0 * a.size.1 * 4);
        // Every cell shows somebody, and no colour is brighter than its cover.
        for k in 0..PEOPLE * 4 {
            let (x, y) = (k % ACROSS * CELL + CELL / 2, k / ACROSS * CELL + CELL * 3 / 4);
            assert!(a.px[(y * a.size.0 + x) * 4 + 3] > 200, "{k}");
        }
        assert!(a.px.chunks_exact(4).all(|p| p[..3].iter().all(|c| *c <= p[3])));
        for k in 0..GUESTS { assert_eq!(crate::draw::decode_rgba(picture(k)).0, CELL * 4); }
    }
}

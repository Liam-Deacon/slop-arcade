//! HOT KEYS: a typing test for trotters.
use super::kit::*;
use crate::gfx::*;
use crate::sim::*;

const TIME: u32 = 40 * 60;
const ROW: usize = 6;

#[derive(Clone, Copy, Default)]
struct Pad {
    row: [u8; ROW],
    at: u8,
    jam: u8,
    good: u8,
    think: u8,
    streak: u8,
}

#[derive(Clone)]
pub struct Keys {
    pads: [Pad; 4],
    /// Everyone gets the same rows, so nobody can blame the deal.
    rows: [[u8; ROW]; 40],
    n: [u8; 4],
    left: u32,
}

impl Keys {
    pub fn new(c: &mut Ctx) -> Self {
        let mut rows = [[0u8; ROW]; 40];
        for r in rows.iter_mut().flatten() {
            *r = c.rng.below(4) as u8;
        }
        let pad = Pad { row: rows[0], think: 30, ..Default::default() };
        Keys { pads: [pad; 4], rows, n: [0; 4], left: TIME }
    }

    pub fn step(&mut self, c: &mut Ctx, ins: &[In; 4]) -> bool {
        self.left -= 1;
        beep(c, self.left);
        for p in c.seats() {
            let k = &mut self.pads[p];
            k.jam = k.jam.saturating_sub(1);
            k.good = k.good.saturating_sub(1);
            let tap = ins[p].tap & (UP | DOWN | LEFT | RIGHT);
            // Two arrows at once is a stick rolling through a diagonal, or somebody mashing.
            if tap.count_ones() != 1 || k.jam > 0 {
                continue;
            }
            let want = [UP, RIGHT, DOWN, LEFT][k.row[k.at as usize] as usize];
            let (x, y) = Self::home(p);
            if tap & want != 0 {
                k.at += 1;
                k.good = 8;
                c.score[p] += 1;
                c.snd(snd::PLACE);
                if k.at as usize == ROW {
                    k.at = 0;
                    k.streak = k.streak.saturating_add(1);
                    // A clean run of rows pays better and better.
                    c.score[p] += (k.streak as i32).min(4);
                    self.n[p] = (self.n[p] + 1) % 40;
                    k.row = self.rows[self.n[p] as usize];
                    c.snd(snd::PICKUP);
                    c.burst(x, y, TEAM[p].1, 14, 2.0);
                }
            } else {
                k.jam = 32;
                k.streak = 0;
                k.at = 0;
                c.snd(snd::BUMP);
            }
        }
        self.left == 0
    }

    pub fn bot(&mut self, c: &mut Ctx, p: usize) -> u8 {
        let k = &mut self.pads[p];
        if k.think > 0 {
            k.think -= 1;
            return 0;
        }
        k.think = 11 + c.rng.below(15) as u8;
        let d = if c.rng.below(24) == 0 { c.rng.below(4) as usize } else { k.row[k.at as usize] as usize };
        [UP, RIGHT, DOWN, LEFT][d]
    }

    fn home(p: usize) -> (f32, f32) {
        (80.0 + (p % 2) as f32 * 160.0, 40.0 + (p / 2) as f32 * 84.0)
    }
    pub fn at(&self, p: usize) -> Option<(f32, f32)> {
        Some(Self::home(p))
    }
    pub fn clock(&self) -> Option<u32> {
        Some(self.left)
    }
    pub fn draw(&self, g: &mut Gfx, c: &Ctx) {
        g.rect(-8, HUD, W + 16, H, INK);
        for p in 0..4 {
            let (x, y) = ((p % 2) as i32 * 160, HUD + (p / 2) as i32 * 84);
            let (d, m, l) = TEAM[p];
            let k = self.pads[p];
            let on = c.on(p);
            g.rect(x + 1, y + 1, 158, 82, mix(d, INK, if on { 0.35 } else { 0.85 }));
            if !on {
                continue;
            }
            let (hx, hy) = Self::home(p);
            let hop = if k.good > 0 { 3.0 } else { 0.0 };
            g.oval(hx, hy + 7.0, 8.0, 2.0, INK);
            pig(g, hx, hy - hop, p, k.jam > 0 && c.frame / 3 % 2 == 0, None);
            if k.streak > 1 {
                g.text(hx as i32 + 16, hy as i32 - 2, &format!("X{}", k.streak.min(4)), GOLD);
            }
            for i in 0..ROW {
                let (bx, by) = (x + 9 + i as i32 * 24, y + 46);
                let done = i < k.at as usize;
                let now = i == k.at as usize;
                let face = if k.jam > 0 { RED } else if done { m } else if now { CREAM } else { GREY };
                g.rect(bx, by, 22, 24, INK);
                g.rect(bx + 1, by + 1, 20, if now { 20 } else { 21 }, face);
                g.rect(bx + 1, by + 19, 20, 4, mix(face, INK, 0.4));
                let ink = if done { l } else { INK };
                let (cx, cy) = (bx + 11, by + 10);
                for s in 0..6 {
                    match k.row[i] {
                        0 => g.rect(cx - s, cy - 6 + s, s * 2 + 1, 1, ink),
                        2 => g.rect(cx - s, cy + 6 - s, s * 2 + 1, 1, ink),
                        1 => g.rect(cx + 6 - s, cy - s, 1, s * 2 + 1, ink),
                        _ => g.rect(cx - 6 + s, cy - s, 1, s * 2 + 1, ink),
                    }
                }
                match k.row[i] {
                    0 => g.rect(cx - 1, cy, 3, 7, ink),
                    2 => g.rect(cx - 1, cy - 6, 3, 7, ink),
                    1 => g.rect(cx - 6, cy - 1, 7, 3, ink),
                    _ => g.rect(cx, cy - 1, 7, 3, ink),
                }
            }
        }
    }
}

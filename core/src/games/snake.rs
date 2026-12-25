//! SAUSAGE LINKS: you are what you eat, and then what you hit.
use super::kit::*;
use crate::gfx::*;
use crate::sim::*;

const GW: i32 = 40;
const GH: i32 = 20;
const T: i32 = 8;
const TOP: i32 = 16;
const MAX: usize = 44;
const TIME: u32 = 60 * 60;
const D: [(i32, i32); 4] = [(0, -1), (1, 0), (0, 1), (-1, 0)];
type Cell = (u8, u8);
const NONE: Cell = (99, 99);

#[derive(Clone, Copy)]
struct Link {
    body: [Cell; MAX],
    len: u8,
    dir: u8,
    want: u8,
    wait: i8,
    down: u8,
    puff: u8,
}

#[derive(Clone)]
pub struct Snake {
    s: [Link; 4],
    food: [Cell; 32],
    left: u32,
}

fn go(a: Cell, d: u8) -> Cell {
    let (dx, dy) = D[d as usize % 4];
    ((a.0 as i32 + dx).rem_euclid(GW) as u8, (a.1 as i32 + dy).rem_euclid(GH) as u8)
}

impl Snake {
    pub fn new(c: &mut Ctx) -> Self {
        let blank = Link { body: [NONE; MAX], len: 0, dir: 1, want: 1, wait: 7, down: 0, puff: 0 };
        let mut s = Snake { s: [blank; 4], food: [NONE; 32], left: TIME };
        for (p, k) in deal(c).into_iter().enumerate() {
            let (x, d) = if k % 2 == 0 { (6, 1) } else { (33, 3) };
            s.s[p] = Link { body: [(x, if k < 2 { 5 } else { 14 }); MAX], len: 4, dir: d, want: d, ..blank };
        }
        for _ in 0..9 {
            s.feed(c);
        }
        s
    }
    fn owner(&self, a: Cell) -> Option<usize> {
        (0..4).find(|&p| self.s[p].down == 0 && self.s[p].body[..self.s[p].len as usize].contains(&a))
    }
    fn free(&self, c: &mut Ctx) -> Cell {
        for _ in 0..12 {
            let a = (c.rng.below(GW as u32) as u8, c.rng.below(GH as u32) as u8);
            if self.owner(a).is_none() && !self.food.contains(&a) {
                return a;
            }
        }
        (c.rng.below(GW as u32) as u8, c.rng.below(GH as u32) as u8)
    }
    fn feed(&mut self, c: &mut Ctx) {
        let a = self.free(c);
        if let Some(f) = self.food.iter_mut().find(|f| **f == NONE) {
            *f = a;
        }
    }

    pub fn step(&mut self, c: &mut Ctx, ins: &[In; 4]) -> bool {
        self.left -= 1;
        beep(c, self.left);
        let mut head = [NONE; 4];
        for p in c.seats() {
            if self.s[p].down > 0 {
                self.s[p].down -= 1;
                if self.s[p].down == 0 {
                    let a = self.free(c);
                    let d = if a.0 < 20 { 1 } else { 3 };
                    self.s[p] = Link { body: [a; MAX], len: 4, dir: d, want: d, wait: 30, down: 0, puff: 0 };
                }
                continue;
            }
            let i = ins[p];
            let s = &mut self.s[p];
            if s.dir % 2 == 0 && i.dx != 0 {
                s.want = if i.dx > 0 { 1 } else { 3 };
            } else if s.dir % 2 == 1 && i.dy != 0 {
                s.want = if i.dy > 0 { 2 } else { 0 };
            }
            let turbo = i.fire && s.len > 4;
            s.wait -= if turbo { 2 } else { 1 };
            if s.wait <= 0 {
                s.wait = 7;
                s.dir = s.want;
                head[p] = go(s.body[0], s.dir);
                if turbo {
                    // Speed costs sausage.
                    s.puff += 1;
                    if s.puff >= 8 {
                        s.puff = 0;
                        s.len -= 1;
                    }
                }
            }
        }
        // Everybody moves, then everybody finds out.
        for p in (0..4).filter(|&p| head[p] != NONE) {
            let s = &mut self.s[p];
            s.body.copy_within(0..MAX - 1, 1);
            s.body[0] = head[p];
        }
        let mut dead = [None; 4];
        for p in (0..4).filter(|&p| head[p] != NONE) {
            for q in (0..4).filter(|&q| c.on(q) && self.s[q].down == 0) {
                let from = if p == q { 1 } else { 0 };
                if self.s[q].body[from..self.s[q].len as usize].contains(&head[p]) {
                    dead[p] = Some(q);
                }
            }
        }
        for p in 0..4 {
            let Some(q) = dead[p] else { continue };
            if q != p {
                c.score[q] += 3;
            }
            let s = self.s[p];
            for k in (0..s.len as usize).step_by(2) {
                if let Some(f) = self.food.iter_mut().find(|f| **f == NONE) {
                    *f = s.body[k];
                }
            }
            splat(c, s.body[0].0 as f32 * 8.0 + 4.0, s.body[0].1 as f32 * 8.0 + 20.0, p);
            self.s[p].down = 70;
        }
        for p in (0..4).filter(|&p| head[p] != NONE && dead[p].is_none()) {
            if let Some(f) = self.food.iter_mut().find(|f| **f == head[p]) {
                *f = NONE;
                self.s[p].len = (self.s[p].len + 1).min(MAX as u8);
                c.score[p] += 1;
                c.snd(snd::PICKUP);
            }
        }
        if self.food.iter().filter(|f| **f != NONE).count() < 9 {
            self.feed(c);
        }
        self.left == 0
    }

    pub fn bot(&mut self, c: &mut Ctx, p: usize) -> u8 {
        let s = self.s[p];
        if s.down > 0 || s.wait > 1 {
            return 0;
        }
        let near = |a: Cell| {
            self.food.iter().filter(|f| **f != NONE).map(|f| {
                let (dx, dy) = ((a.0 as i32 - f.0 as i32).abs(), (a.1 as i32 - f.1 as i32).abs());
                dx.min(GW - dx) + dy.min(GH - dy)
            }).min().unwrap_or(0)
        };
        let mut best = (-9999, s.dir);
        for d in [s.dir, (s.dir + 1) % 4, (s.dir + 3) % 4] {
            let mut a = s.body[0];
            let mut room = 0;
            for _ in 0..7 {
                a = go(a, d);
                if self.owner(a).is_some() {
                    break;
                }
                room += 1;
            }
            let v = room.min(5) * 9 + if room == 0 { -900 } else { 0 } - near(go(s.body[0], d)) * 3 + c.rng.below(5) as i32;
            if v > best.0 {
                best = (v, d);
            }
        }
        // Now and then a bot simply is not looking.
        if c.rng.below(90) == 0 { 0 } else { [UP, RIGHT, DOWN, LEFT][best.1 as usize] }
    }

    pub fn at(&self, p: usize) -> Option<(f32, f32)> {
        let a = self.s[p].body[0];
        (self.s[p].down == 0).then(|| (a.0 as f32 * 8.0 + 4.0, a.1 as f32 * 8.0 + 20.0))
    }
    pub fn clock(&self) -> Option<u32> {
        Some(self.left)
    }
    pub fn draw(&self, g: &mut Gfx, c: &Ctx) {
        tiles(g, 16, 0x23402C, 0x1F3A28);
        for f in self.food.iter().filter(|f| **f != NONE) {
            let (x, y) = (f.0 as i32 * T, TOP + f.1 as i32 * T - ((c.frame / 16 + f.0 as u32) % 2) as i32);
            g.rect(x + 1, y + 1, 6, 6, INK);
            g.rect(x + 2, y + 2, 4, 4, GOLD);
            g.rect(x + 4, y, 2, 2, SLOP);
        }
        for p in (0..4).filter(|&p| c.on(p) && self.s[p].down == 0) {
            let s = self.s[p];
            let (d, m, l) = TEAM[p];
            for k in (1..s.len as usize).rev() {
                let (x, y) = (s.body[k].0 as f32 * 8.0 + 4.0, s.body[k].1 as f32 * 8.0 + 20.0);
                g.disc(x, y, 4.6, INK);
                g.disc(x, y, 3.6, if k % 2 == 0 { m } else { d });
                g.rect(x as i32 - 1, y as i32 - 2, 2, 1, l);
            }
            head(g, s.body[0].0 as i32 * T - 2, TOP + s.body[0].1 as i32 * T - 2, p);
        }
    }
}

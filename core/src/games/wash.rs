//! HOG WASH: paint the floor, splat your friends.
use super::steer;
use crate::gfx::*;
use crate::sim::*;
use crate::util::dist2;

const GW: usize = 80;
const GH: usize = 42;
const WALL: u8 = 9;
const TIME: u32 = 45 * 60;

#[derive(Clone, Copy, Default)]
struct Hog {
    x: f32,
    y: f32,
    fx: f32,
    fy: f32,
    left: bool,
    walk: u8,
    moving: bool,
    stun: u8,
    cd: u8,
    tx: f32,
    ty: f32,
    think: u8,
}

#[derive(Clone, Copy, Default)]
struct Glob {
    x: f32,
    y: f32,
    vx: f32,
    vy: f32,
    life: u8,
    who: u8,
}

#[derive(Clone)]
pub struct Wash {
    grid: [u8; GW * GH],
    hogs: [Hog; 4],
    globs: [Glob; 8],
    bucket: (f32, f32, bool),
    next: u16,
    left: u32,
}

impl Wash {
    pub fn new(c: &mut Ctx) -> Self {
        let mut grid = [0u8; GW * GH];
        // Mirror a few random crates so the map is fair for all four corners.
        for _ in 0..3 {
            let (w, h) = (2 + c.rng.below(5) as usize, 2 + c.rng.below(4) as usize);
            let x = 12 + c.rng.below(20) as usize;
            let y = 7 + c.rng.below(9) as usize;
            for yy in y..y + h {
                for xx in x..x + w {
                    for (a, b) in [(xx, yy), (GW - 1 - xx, yy), (xx, GH - 1 - yy), (GW - 1 - xx, GH - 1 - yy)] {
                        grid[b * GW + a] = WALL;
                    }
                }
            }
        }
        let mut hogs = [Hog::default(); 4];
        for (p, h) in hogs.iter_mut().enumerate() {
            h.x = [24.0, 296.0, 296.0, 24.0][p];
            h.y = [32.0, 160.0, 32.0, 160.0][p];
            h.left = h.x > 160.0;
            h.fx = if h.left { -1.0 } else { 1.0 };
            (h.tx, h.ty) = (160.0, 96.0);
        }
        Wash { grid, hogs, globs: Default::default(), bucket: (0.0, 0.0, false), next: 240, left: TIME }
    }

    fn cell(&self, x: f32, y: f32) -> u8 {
        let (cx, cy) = ((x / 4.0).floor() as i32, ((y - HUD as f32) / 4.0).floor() as i32);
        if cx < 0 || cy < 0 || cx >= GW as i32 || cy >= GH as i32 {
            WALL
        } else {
            self.grid[cy as usize * GW + cx as usize]
        }
    }

    fn paint(&mut self, x: f32, y: f32, r: f32, who: u8) {
        let y = y - HUD as f32;
        let (x0, x1) = (((x - r) / 4.0).max(0.0) as usize, ((x + r) / 4.0).max(0.0) as usize);
        let (y0, y1) = (((y - r) / 4.0).max(0.0) as usize, ((y + r) / 4.0).max(0.0) as usize);
        for cy in y0..=y1.min(GH - 1) {
            for cx in x0..=x1.min(GW - 1) {
                let cell = &mut self.grid[cy * GW + cx];
                if *cell != WALL && dist2(cx as f32 * 4.0 + 2.0, cy as f32 * 4.0 + 2.0, x, y) <= r * r {
                    *cell = who + 1;
                }
            }
        }
    }

    fn open(&self, x: f32, y: f32) -> bool {
        [(-5.0, -4.0), (5.0, -4.0), (-5.0, 5.0), (5.0, 5.0)].iter().all(|(a, b)| self.cell(x + a, y + b) != WALL)
    }

    fn splat(&mut self, c: &mut Ctx, x: f32, y: f32, r: f32, who: usize) {
        self.paint(x, y, r, who as u8);
        c.burst(x, y, TEAM[who].1, 12, 2.2);
        c.snd(snd::SPLAT);
        for p in 0..4 {
            let h = &mut self.hogs[p];
            if p != who && c.on(p) && h.stun == 0 && dist2(h.x, h.y, x, y) < (r + 4.0) * (r + 4.0) {
                h.stun = 70;
                c.snd(snd::HIT);
                c.quake(8);
            }
        }
    }

    pub fn step(&mut self, c: &mut Ctx, ins: &[In; 4]) -> bool {
        for p in 0..4 {
            if !c.on(p) {
                continue;
            }
            let mut h = self.hogs[p];
            h.cd = h.cd.saturating_sub(1);
            h.moving = false;
            if h.stun > 0 {
                h.stun -= 1;
            }
            // The last stretch of a stun is a mercy window: you can move, not be re-hit.
            if h.stun < 25 {
                let i = ins[p];
                if i.dx != 0 || i.dy != 0 {
                    let k = if i.dx != 0 && i.dy != 0 { 0.707 } else { 1.0 };
                    (h.fx, h.fy) = (i.dx as f32 * k, i.dy as f32 * k);
                    let under = self.cell(h.x, h.y);
                    let v = if under == p as u8 + 1 { 1.75 } else if under == 0 { 1.45 } else { 1.05 };
                    let (nx, ny) = (h.x + h.fx * v, h.y + h.fy * v);
                    if self.open(nx, h.y) {
                        h.x = nx;
                    }
                    if self.open(h.x, ny) {
                        h.y = ny;
                    }
                    if i.dx != 0 {
                        h.left = i.dx < 0;
                    }
                    h.moving = true;
                    h.walk = h.walk.wrapping_add(1);
                }
                if i.hit && h.cd == 0 {
                    if let Some(gl) = self.globs.iter_mut().find(|g| g.life == 0) {
                        *gl = Glob { x: h.x + h.fx * 8.0, y: h.y + h.fy * 8.0, vx: h.fx * 3.4, vy: h.fy * 3.4, life: 22, who: p as u8 };
                        h.cd = 38;
                        c.snd(snd::THROW);
                    }
                }
            }
            self.hogs[p] = h;
            self.paint(h.x, h.y, 7.0, p as u8);
            if self.bucket.2 && dist2(h.x, h.y, self.bucket.0, self.bucket.1) < 144.0 {
                self.bucket.2 = false;
                self.next = 300 + c.rng.below(200) as u16;
                c.snd(snd::PICKUP);
                c.quake(12);
                self.splat(c, h.x, h.y, 40.0, p);
            }
        }
        for i in 0..self.globs.len() {
            let mut g = self.globs[i];
            if g.life == 0 {
                continue;
            }
            g.x += g.vx;
            g.y += g.vy;
            g.life -= 1;
            let who = g.who as usize;
            let bonk = (0..4).any(|p| p != who && c.on(p) && self.hogs[p].stun == 0 && dist2(self.hogs[p].x, self.hogs[p].y, g.x, g.y) < 90.0);
            if bonk || g.life == 0 || self.cell(g.x, g.y) == WALL {
                g.life = 0;
                self.splat(c, g.x, g.y, 15.0, who);
            } else {
                self.paint(g.x, g.y, 3.0, g.who);
            }
            self.globs[i] = g;
        }
        if !self.bucket.2 {
            self.next = self.next.saturating_sub(1);
            if self.next == 0 {
                let (x, y) = (c.rng.span(50.0, 270.0), c.rng.span(40.0, 150.0));
                if self.open(x, y) {
                    self.bucket = (x, y, true);
                }
            }
        }
        self.left -= 1;
        if self.left < 600 && self.left % 60 == 0 {
            c.snd(snd::TICK);
        }
        if self.left % 6 == 0 {
            let mut n = [0i32; 5];
            for &v in self.grid.iter().filter(|&&v| v < 5) {
                n[v as usize] += 1;
            }
            let total: i32 = n.iter().sum();
            for p in 0..4 {
                c.score[p] = n[p + 1] * 100 / total;
            }
        }
        self.left == 0
    }

    pub fn bot(&mut self, c: &mut Ctx, p: usize) -> u8 {
        let h = self.hogs[p];
        let mut out = 0;
        let near = dist2(h.x, h.y, h.tx, h.ty) < 60.0;
        self.hogs[p].think = h.think.saturating_sub(1);
        if near || h.think == 0 {
            let mut best = (-1e9, 160.0, 96.0);
            for _ in 0..10 {
                let (x, y) = (c.rng.span(10.0, 310.0), c.rng.span(22.0, 170.0));
                let mut gain = 0.0;
                for (a, b) in [(0.0, 0.0), (10.0, 0.0), (-10.0, 0.0), (0.0, 10.0), (0.0, -10.0)] {
                    let v = self.cell(x + a, y + b);
                    gain += if v == p as u8 + 1 || v == WALL { 0.0 } else if v == 0 { 20.0 } else { 26.0 };
                }
                let s = gain - dist2(x, y, h.x, h.y).sqrt() * 0.7;
                if s > best.0 {
                    best = (s, x, y);
                }
            }
            self.hogs[p].tx = best.1;
            self.hogs[p].ty = best.2;
            self.hogs[p].think = 50 + c.rng.below(40) as u8;
        }
        let (mut tx, mut ty) = (self.hogs[p].tx, self.hogs[p].ty);
        if self.bucket.2 && dist2(h.x, h.y, self.bucket.0, self.bucket.1) < 110.0 * 110.0 {
            (tx, ty) = (self.bucket.0, self.bucket.1);
        }
        for q in 0..4 {
            let e = self.hogs[q];
            let (dx, dy) = (e.x - h.x, e.y - h.y);
            let d = (dx * dx + dy * dy).sqrt();
            if q != p && c.on(q) && e.stun == 0 && d < 70.0 && d > 1.0 && h.cd == 0 && (dx * h.fx + dy * h.fy) / d > 0.93 && c.rng.below(9) == 0 {
                out |= FIRE;
            }
        }
        // Slide round crates instead of grinding against them.
        let s = steer(tx - h.x, ty - h.y);
        let ahead = self.cell(h.x + h.fx * 9.0, h.y + h.fy * 9.0) == WALL;
        if ahead && h.think % 24 < 12 {
            return out | if h.fx.abs() > h.fy.abs() { if h.y > 96.0 { UP } else { DOWN } } else if h.x > 160.0 { LEFT } else { RIGHT };
        }
        out | s
    }

    pub fn at(&self, p: usize) -> Option<(f32, f32)> {
        Some((self.hogs[p].x, self.hogs[p].y))
    }
    pub fn clock(&self) -> Option<u32> {
        Some(self.left)
    }

    pub fn draw(&self, g: &mut Gfx, c: &Ctx) {
        g.rect(-8, HUD, W + 16, H, 0x4B3A2E);
        for cy in 0..GH {
            for cx in 0..GW {
                let v = self.grid[cy * GW + cx];
                let (x, y) = (cx as i32 * 4, cy as i32 * 4 + HUD);
                match v {
                    0 => {
                        if (cx * 7 + cy * 13) % 11 == 0 {
                            g.rect(x, y, 2, 1, 0x5E4A3A);
                        }
                    }
                    WALL => {
                        let top = cy == 0 || self.grid[(cy - 1) * GW + cx] != WALL;
                        g.rect(x, y, 4, 4, 0x8A5A2B);
                        g.rect(x, y, 4, 1, if top { 0xD79A50 } else { 0x6E441C });
                    }
                    _ => {
                        let (d, m, l) = TEAM[v as usize - 1];
                        g.rect(x, y, 4, 4, mix(m, d, 0.25));
                        // Wet rim where the paint meets anything else.
                        if cy == 0 || self.grid[(cy - 1) * GW + cx] != v {
                            g.rect(x, y, 4, 1, l);
                        }
                        if cy + 1 == GH || self.grid[(cy + 1) * GW + cx] != v {
                            g.rect(x, y + 3, 4, 1, d);
                        }
                        // Per-team texture, so colour is not the only cue.
                        let k = match v {
                            1 => cx % 4 == 1 && cy % 4 == 1,
                            2 => (cx + cy) % 5 == 0,
                            3 => cy % 4 == 2 && cx % 3 != 0,
                            _ => cx % 4 == 2 && cy % 2 == 0,
                        };
                        if k {
                            g.rect(x + 1, y + 1, 2, 1, l);
                        }
                    }
                }
            }
        }
        if self.bucket.2 {
            let (x, y) = (self.bucket.0 as i32 - 6, self.bucket.1 as i32 - 7 - (c.frame / 10 % 2) as i32);
            g.rect(x - 1, y - 1, 14, 14, INK);
            g.rect(x, y, 12, 12, 0xB9C4D0);
            g.rect(x, y, 12, 4, SLOP);
            g.rect(x + 2, y + 4, 2, 3, SLOP);
            g.rect(x + 8, y + 4, 2, 2, SLOP);
        }
        for gl in self.globs.iter().filter(|g| g.life > 0) {
            g.disc(gl.x, gl.y, 4.0, INK);
            g.disc(gl.x, gl.y, 3.0, TEAM[gl.who as usize].2);
        }
        for p in 0..4 {
            if !c.on(p) {
                continue;
            }
            let h = self.hogs[p];
            if h.stun > 0 && h.stun < 25 && c.frame / 3 % 2 == 0 {
                continue;
            }
            g.oval(h.x, h.y + 6.0, 6.0, 2.0, INK);
            pig(g, h.x, h.y, p, h.left, h.moving.then_some(h.walk as u32));
            if h.stun >= 25 {
                for k in 0..3 {
                    let a = c.frame as f32 * 0.2 + k as f32 * 2.1;
                    g.rect((h.x + a.cos() * 8.0) as i32, (h.y - 10.0 + a.sin() * 2.0) as i32, 2, 2, GOLD);
                }
            }
        }
    }
}

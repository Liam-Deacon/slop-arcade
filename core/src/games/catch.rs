//! TROUGH LUCK: it is raining lunch, and ironmongery.
use super::kit::*;
use crate::gfx::*;
use crate::sim::*;

const TIME: u32 = 45 * 60;
const FLOOR: f32 = 160.0;

#[derive(Clone, Copy, Default)]
struct Drop {
    /// 0 none, 1 apple, 2 cake, 3 anvil.
    kind: u8,
    x: f32,
    y: f32,
    vy: f32,
}

#[derive(Clone)]
pub struct Catch {
    hogs: [Hog; 4],
    drops: [Drop; 24],
    left: u32,
}

impl Catch {
    pub fn new(c: &mut Ctx) -> Self {
        let hogs = deal(c).map(|s| Hog { x: 50.0 + s as f32 * 73.0, y: FLOOR, ..Default::default() });
        Catch { hogs, drops: Default::default(), left: TIME }
    }

    pub fn step(&mut self, c: &mut Ctx, ins: &[In; 4]) -> bool {
        self.left -= 1;
        beep(c, self.left);
        let t = TIME - self.left;
        if t % (24 - t / 220).max(10) == 0 {
            let r = c.rng.below(20);
            let d = Drop { kind: if r < 11 { 1 } else if r < 13 { 2 } else { 3 }, x: c.rng.span(14.0, 306.0), y: 6.0, vy: c.rng.span(0.6, 1.1) + t as f32 / 2700.0 };
            if let Some(s) = self.drops.iter_mut().find(|s| s.kind == 0) {
                *s = d;
            }
        }
        for p in c.seats() {
            let mut i = ins[p];
            i.dy = 0;
            let h = &mut self.hogs[p];
            h.tick();
            if h.stun > 0 {
                i.dx = 0;
                i.hit = false;
            }
            h.charge(c, &i, 4.6, 50);
            h.slide(&i, 0.32, 0.87);
            h.keep_in(10.0, FLOOR, 310.0, FLOOR);
        }
        jostle(c, &mut self.hogs, c.active, 9.0);
        for h in self.hogs.iter_mut() {
            (h.y, h.vy) = (FLOOR, 0.0);
            h.x = h.x.clamp(10.0, 310.0);
        }
        for k in 0..self.drops.len() {
            let mut d = self.drops[k];
            if d.kind == 0 {
                continue;
            }
            d.vy += 0.012;
            d.y += d.vy;
            let who = (0..4).filter(|&p| c.on(p) && (self.hogs[p].x - d.x).abs() < 13.0).min_by(|&a, &b| (self.hogs[a].x - d.x).abs().total_cmp(&(self.hogs[b].x - d.x).abs()));
            if let Some(p) = who.filter(|&p| d.y > FLOOR - 17.0 && d.y < FLOOR && self.hogs[p].stun == 0) {
                match d.kind {
                    3 => {
                        c.score[p] = (c.score[p] - 2).max(0);
                        self.hogs[p].stun = 55;
                        c.snd(snd::HIT);
                        c.quake(10);
                        c.burst(d.x, d.y, GREY, 12, 2.0);
                    }
                    n => {
                        c.score[p] += if n == 2 { 3 } else { 1 };
                        c.snd(snd::PICKUP);
                        c.burst(d.x, d.y, if n == 2 { GOLD } else { SLOP }, 6, 1.4);
                    }
                }
                d.kind = 0;
            } else if d.y > FLOOR + 6.0 {
                c.burst(d.x, FLOOR + 6.0, if d.kind == 3 { GREY } else { CREAM }, 5, 1.2);
                c.snd(if d.kind == 3 { snd::BUMP } else { snd::SPLAT });
                d.kind = 0;
            }
            self.drops[k] = d;
        }
        self.left == 0
    }

    pub fn bot(&mut self, c: &mut Ctx, p: usize) -> u8 {
        let h = self.hogs[p];
        if h.think > 0 {
            self.hogs[p].think -= 1;
        } else {
            self.hogs[p].think = 8 + c.rng.below(10) as u8;
            let mut best = (0.0, h.x);
            for d in self.drops.iter().filter(|d| d.kind == 1 || d.kind == 2) {
                let time = (FLOOR - 12.0 - d.y) / (d.vy + 0.4);
                let far = (d.x - h.x).abs();
                if time < 0.0 || far / 1.9 > time + 6.0 {
                    continue;
                }
                let v = d.kind as f32 / (20.0 + time + far * 0.4) * c.rng.span(0.8, 1.2);
                if v > best.0 {
                    best = (v, d.x);
                }
            }
            self.hogs[p].tx = best.1;
        }
        let mut dx = self.hogs[p].tx - h.x;
        for d in self.drops.iter().filter(|d| d.kind == 3 && d.y > 90.0 && (d.x - h.x).abs() < 19.0) {
            dx = if h.x > d.x { 20.0 } else { -20.0 };
        }
        let side = if dx.abs() < 3.0 { 0 } else if dx > 0.0 { RIGHT } else { LEFT };
        side | if dx.abs() > 55.0 && c.rng.below(40) == 0 { FIRE } else { 0 }
    }

    pub fn at(&self, p: usize) -> Option<(f32, f32)> {
        Some((self.hogs[p].x, self.hogs[p].y - 4.0))
    }
    pub fn clock(&self) -> Option<u32> {
        Some(self.left)
    }
    pub fn draw(&self, g: &mut Gfx, c: &Ctx) {
        for y in HUD..H {
            g.rect(-8, y, W + 16, 1, mix(0x7A4A9A, 0xF2A07A, (y - HUD) as f32 / 160.0));
        }
        for k in 0..6 {
            g.disc(k as f32 * 64.0 + 10.0, 172.0, 34.0, 0x8A4A7A);
        }
        g.rect(-8, FLOOR as i32 + 7, W + 16, 14, 0x6A3A22);
        g.rect(-8, FLOOR as i32 + 7, W + 16, 3, 0x7CC02A);
        for d in self.drops.iter().filter(|d| d.kind > 0) {
            let (x, y) = (d.x as i32, d.y as i32);
            match d.kind {
                1 => {
                    g.disc(d.x, d.y, 5.0, INK);
                    g.disc(d.x, d.y, 4.0, SLOP);
                    g.rect(x - 2, y - 3, 2, 2, 0xE8FFB0);
                    g.rect(x, y - 7, 1, 3, 0x6A3A22);
                }
                2 => {
                    g.rect(x - 6, y - 4, 13, 10, INK);
                    g.rect(x - 5, y - 3, 11, 3, 0xFFFFFF);
                    g.rect(x - 5, y, 11, 2, RED);
                    g.rect(x - 5, y + 2, 11, 3, GOLD);
                    g.rect(x, y - 7, 1, 3, RED);
                }
                _ => {
                    g.rect(x - 8, y - 5, 17, 5, INK);
                    g.rect(x - 7, y - 4, 15, 3, 0x7A7A8C);
                    g.rect(x - 3, y - 1, 7, 4, 0x5A5A6A);
                    g.rect(x - 6, y + 3, 13, 4, INK);
                    g.rect(x - 5, y + 3, 11, 3, 0x6A6A7C);
                }
            }
            if d.y < 40.0 && d.kind == 3 {
                g.text(x - 2, 16, "!", RED);
            }
        }
        for p in c.seats() {
            let h = self.hogs[p];
            h.draw(g, c, p, 0.0);
            let (d, m, _) = TEAM[p];
            let (x, y) = (h.x as i32, h.y as i32 - 15);
            g.rect(x - 11, y, 23, 7, INK);
            g.rect(x - 10, y + 1, 21, 5, m);
            g.rect(x - 9, y + 1, 19, 2, d);
        }
    }
}

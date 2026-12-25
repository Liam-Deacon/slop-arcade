//! CRUMBLE: every tile you touch falls away.
use super::kit::*;
use crate::gfx::*;
use crate::sim::*;

const GW: i32 = 20;
const GH: i32 = 10;
const T: i32 = 16;
const TOP: i32 = 16;
const SOLID: u8 = 255;
const AIR: u8 = 27;

#[derive(Clone)]
pub struct Crumble {
    tile: [u8; (GW * GH) as usize],
    hogs: [Hog; 4],
    air: [u8; 4],
    fall: [u8; 4],
    keep: [u8; 4],
    st: Standing,
    t: u32,
}

impl Crumble {
    pub fn new(c: &mut Ctx) -> Self {
        let hogs = ring(c, 160.0, 96.0, 110.0, 56.0);
        Crumble { tile: [SOLID; (GW * GH) as usize], hogs, air: [0; 4], fall: [0; 4], keep: [0; 4], st: Standing::new(c), t: 0 }
    }
    fn idx(x: f32, y: f32) -> Option<usize> {
        let (cx, cy) = ((x / T as f32).floor() as i32, ((y - TOP as f32) / T as f32).floor() as i32);
        (cx >= 0 && cy >= 0 && cx < GW && cy < GH).then_some((cy * GW + cx) as usize)
    }
    fn ok(&self, x: f32, y: f32) -> bool {
        Self::idx(x, y).is_some_and(|i| self.tile[i] > 0)
    }

    pub fn step(&mut self, c: &mut Ctx, ins: &[In; 4]) -> bool {
        self.t += 1;
        for v in self.tile.iter_mut().filter(|v| **v > 0 && **v < SOLID) {
            *v -= 1;
        }
        // The arena rots by itself, faster and faster, so nobody can camp.
        if self.t > 400 && self.t % (24 - (self.t / 120).min(18)) == 0 {
            let i = c.rng.below((GW * GH) as u32) as usize;
            if self.tile[i] == SOLID {
                self.tile[i] = 40;
            }
        }
        let mut died = 0;
        for p in 0..4 {
            self.fall[p] = self.fall[p].saturating_sub(1);
            if !self.st.has(p) {
                continue;
            }
            let h = &mut self.hogs[p];
            h.tick();
            h.stroll(&ins[p], 1.5);
            h.keep_in(4.0, TOP as f32 + 2.0, 316.0, 174.0);
            if ins[p].hit && h.cd == 0 && self.air[p] == 0 {
                self.air[p] = AIR;
                h.cd = 62;
                c.snd(snd::HOP);
            }
            self.air[p] = self.air[p].saturating_sub(1);
            if self.air[p] > 0 {
                continue;
            }
            let (x, y) = (self.hogs[p].x, self.hogs[p].y + 4.0);
            match Self::idx(x, y) {
                Some(i) if self.tile[i] > 0 => {
                    if self.tile[i] == SOLID {
                        self.tile[i] = 34;
                    }
                }
                _ => {
                    died |= 1 << p;
                    self.fall[p] = 30;
                    c.snd(snd::FALL);
                    c.burst(x, y, TEAM[p].1, 14, 1.8);
                }
            }
        }
        self.st.settle(c, died)
    }

    pub fn bot(&mut self, c: &mut Ctx, p: usize) -> u8 {
        if !self.st.has(p) {
            return 0;
        }
        let h = self.hogs[p];
        self.hogs[p].think = h.think.saturating_sub(1);
        let mut best = (-99.0, 0u8);
        for d in 0..8 {
            let a = d as f32 * std::f32::consts::FRAC_PI_4;
            let (dx, dy) = (a.cos(), a.sin());
            let key = super::steer(dx, dy);
            let mut s = if key == self.keep[p] { 1.5 } else { 0.0 } + c.rng.unit();
            for k in 1..7 {
                let (x, y) = (h.x + dx * k as f32 * 11.0, h.y + 4.0 + dy * k as f32 * 11.0);
                let good = Self::idx(x, y).is_some_and(|i| self.tile[i] == SOLID || (self.tile[i] > 20 && k == 1));
                s += if good { 2.0 } else { -4.0 / k as f32 };
                if !good && k < 3 {
                    s -= 3.0;
                }
            }
            if s > best.0 {
                best = (s, key);
            }
        }
        if h.think == 0 || !self.ok(h.x, h.y + 4.0) {
            self.keep[p] = best.1;
            self.hogs[p].think = 5 + c.rng.below(6) as u8;
        }
        let k = self.keep[p];
        let bit = |m: u8| (k & m != 0) as i32 as f32;
        let (dx, dy) = (bit(RIGHT) - bit(LEFT), bit(DOWN) - bit(UP));
        let ahead = self.ok(h.x + dx * 9.0, h.y + 4.0 + dy * 9.0);
        k | if !ahead && c.rng.below(5) != 0 { FIRE } else { 0 }
    }

    pub fn at(&self, p: usize) -> Option<(f32, f32)> {
        self.st.has(p).then(|| (self.hogs[p].x, self.hogs[p].y))
    }
    pub fn clock(&self) -> Option<u32> {
        None
    }
    pub fn draw(&self, g: &mut Gfx, c: &Ctx) {
        g.rect(-8, HUD, W + 16, H, 0x1A0E2E);
        for k in 0..40i32 {
            g.rect(k * 97 % W, HUD + (k * 53 + c.frame as i32 / 2) % 168, 2, 2, 0x2E1C4C);
        }
        for p in 0..4 {
            if self.fall[p] > 0 {
                let h = self.hogs[p];
                pig(g, h.x, h.y + (30 - self.fall[p]) as f32 * 2.0, p, c.frame / 4 % 2 == 0, Some(c.frame * 3));
            }
        }
        for i in 0..self.tile.len() as i32 {
            let v = self.tile[i as usize];
            if v == 0 {
                continue;
            }
            let (x, y) = (i % GW * T, TOP + i / GW * T);
            let jig = if v < SOLID { (c.frame as i32 / 2 + i) % 2 } else { 0 };
            let sink = if v < 12 { 12 - v as i32 } else { 0 };
            let (top, side) = if v == SOLID {
                if (i % GW + i / GW) % 2 == 0 { (0xF0D9A8, 0xA9834A) } else { (0xE2C68E, 0x9A7440) }
            } else {
                (0xE8705A, 0x8A2F2A)
            };
            g.rect(x + jig + sink / 2, y + sink + 12, T - 1 - sink, 4, side);
            g.rect(x + jig + sink / 2, y + sink, T - 1 - sink, 13 - sink / 2, top);
            if v < SOLID && v > 12 {
                g.rect(x + 4, y + 4, 5, 1, 0x8A2F2A);
                g.rect(x + 8, y + 5, 1, 4, 0x8A2F2A);
            }
        }
        for p in (0..4).filter(|&p| self.st.has(p)) {
            let k = self.air[p] as f32 / AIR as f32;
            self.hogs[p].draw(g, c, p, (k * std::f32::consts::PI).sin() * 13.0);
            self.hogs[p].meter(g, 62);
        }
    }
}

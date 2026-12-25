//! WHY DID THE PIG: eight lanes of traffic between you and the answer.
use super::kit::*;
use crate::gfx::*;
use crate::sim::*;

const TIME: u32 = 50 * 60;
const SPAN: f32 = 400.0;
const LH: f32 = 15.0;

#[derive(Clone, Copy, Default)]
struct Lane {
    v: f32,
    off: f32,
    n: u8,
    len: f32,
}

#[derive(Clone)]
pub struct Cross {
    lanes: [Lane; 8],
    hogs: [Hog; 4],
    /// Heading for the far side when true.
    up: [bool; 4],
    down: [u8; 4],
    t: u32,
}

fn lane_of(y: f32) -> Option<usize> {
    if (30.0..90.0).contains(&y) {
        Some(((y - 30.0) / LH) as usize)
    } else if (104.0..164.0).contains(&y) {
        Some(4 + ((y - 104.0) / LH) as usize)
    } else {
        None
    }
}
fn lane_y(i: usize) -> f32 {
    if i < 4 { 30.0 + i as f32 * LH } else { 44.0 + i as f32 * LH }
}

impl Cross {
    pub fn new(c: &mut Ctx) -> Self {
        let mut lanes = [Lane::default(); 8];
        for (i, l) in lanes.iter_mut().enumerate() {
            let truck = c.rng.below(3) == 0;
            let v = c.rng.span(0.9, 2.3) * if truck { 0.7 } else { 1.0 };
            *l = Lane { v: if i < 4 { v } else { -v }, off: c.rng.span(0.0, SPAN), n: 2 + c.rng.below(2) as u8, len: if truck { 44.0 } else { 24.0 } };
        }
        let hogs = deal(c).map(|s| Hog { x: 70.0 + s as f32 * 60.0, y: 171.0, ..Default::default() });
        Cross { lanes, hogs, up: [true; 4], down: [0; 4], t: 0 }
    }
    fn car(&self, i: usize, k: u8, t: f32) -> f32 {
        let l = self.lanes[i];
        (l.off + l.v * t + k as f32 * SPAN / l.n as f32).rem_euclid(SPAN) - 40.0
    }
    fn hit(&self, i: usize, x: f32, t: f32, pad: f32) -> bool {
        (0..self.lanes[i].n).any(|k| (self.car(i, k, t) - x).abs() < self.lanes[i].len / 2.0 + pad)
    }

    pub fn step(&mut self, c: &mut Ctx, ins: &[In; 4]) -> bool {
        self.t += 1;
        beep(c, TIME - self.t);
        for p in c.seats() {
            if self.down[p] > 0 {
                self.down[p] -= 1;
                if self.down[p] == 0 {
                    self.hogs[p].y = if self.up[p] { 171.0 } else { 22.0 };
                }
                continue;
            }
            let h = &mut self.hogs[p];
            h.tick();
            if ins[p].hit && h.cd == 0 {
                h.dash = 18;
                h.cd = 110;
                c.snd(snd::DASH);
            }
            h.stroll(&ins[p], if h.dash > 0 { 2.5 } else { 1.2 });
            h.keep_in(8.0, 20.0, 312.0, 173.0);
            let h = *h;
            if lane_of(h.y).is_some_and(|i| self.hit(i, h.x, self.t as f32, 4.0)) {
                splat(c, h.x, h.y, p);
                c.snd(snd::HIT);
                self.down[p] = 55;
            } else if (self.up[p] && h.y < 27.0) || (!self.up[p] && h.y > 166.0) {
                self.up[p] = !self.up[p];
                c.score[p] += 1;
                c.snd(snd::PICKUP);
                c.burst(h.x, h.y, GOLD, 12, 1.8);
            }
        }
        self.t >= TIME
    }

    pub fn bot(&mut self, c: &mut Ctx, p: usize) -> u8 {
        let h = self.hogs[p];
        let s = if self.up[p] { -1.0 } else { 1.0 };
        if h.think > 0 {
            self.hogs[p].think -= 1;
            return if h.tx > 0.0 { if s < 0.0 { UP } else { DOWN } } else { 0 };
        }
        let t = self.t as f32;
        let ahead = (0..3).all(|k| {
            // Walk forward in time through the next lane or so.
            let dt = k as f32 * 7.0 + 4.0;
            lane_of(h.y + s * dt * 1.2).is_none_or(|i| !self.hit(i, h.x, t + dt, 7.0))
        });
        let brave = c.rng.below(60) == 0;
        self.hogs[p].tx = (ahead || brave) as i32 as f32;
        self.hogs[p].think = if ahead { 5 } else { 2 };
        if ahead || brave {
            return if s < 0.0 { UP } else { DOWN };
        }
        // Blocked: step back if this lane is about to get busy.
        let danger = lane_of(h.y).is_some_and(|i| (1..5).any(|k| self.hit(i, h.x, t + k as f32 * 4.0, 6.0)));
        if danger {
            let back = if s < 0.0 { DOWN } else { UP };
            return back | if h.cd == 0 { FIRE } else { 0 };
        }
        0
    }

    pub fn at(&self, p: usize) -> Option<(f32, f32)> {
        (self.down[p] == 0).then(|| (self.hogs[p].x, self.hogs[p].y))
    }
    pub fn clock(&self) -> Option<u32> {
        Some(TIME - self.t.min(TIME))
    }
    pub fn draw(&self, g: &mut Gfx, c: &Ctx) {
        g.rect(-8, HUD, W + 16, H, 0x3C3C48);
        for (y, h) in [(HUD, 18), (90, 14), (164, 20)] {
            g.rect(-8, y, W + 16, h, 0x5CA83A);
            g.rect(-8, y + h - 2, W + 16, 2, 0xC8C8D4);
            g.rect(-8, y, W + 16, 1, 0xC8C8D4);
            for k in 0..20 {
                g.rect(k * 17 + y % 7, y + 4 + k * 5 % 7, 2, 2, 0x7CD04A);
            }
        }
        for i in [1, 2, 3, 5, 6, 7] {
            for k in 0..14 {
                g.rect(k * 24 + 4, lane_y(i) as i32, 12, 1, 0x8A8A98);
            }
        }
        for p in c.seats() {
            let h = self.hogs[p];
            if self.down[p] > 0 {
                g.oval(h.x, h.y + 3.0, 9.0, 3.0, TEAM[p].0);
                g.oval(h.x, h.y + 2.0, 7.0, 2.0, TEAM[p].1);
                continue;
            }
            h.draw(g, c, p, 0.0);
            let (x, y) = (h.x as i32, if self.up[p] { h.y as i32 - 14 } else { h.y as i32 + 11 });
            for k in 0..3 {
                g.rect(x - k, if self.up[p] { y + k } else { y + 2 - k }, k * 2 + 1, 1, GOLD);
            }
        }
        for i in 0..8 {
            let l = self.lanes[i];
            for k in 0..l.n {
                let x = (self.car(i, k, self.t as f32) - l.len / 2.0) as i32;
                let (y, w) = (lane_y(i) as i32 + 2, l.len as i32);
                let col = [RED, 0x3C8CF0, GOLD, 0xF4F4FF, 0x9C50E0][(i * 3 + k as usize) % 5];
                let f = l.v > 0.0;
                g.rect(x - 1, y - 1, w + 2, 13, INK);
                g.rect(x, y, w, 11, col);
                g.rect(x, y + 9, w, 2, mix(col, INK, 0.4));
                if w > 30 {
                    g.rect(if f { x } else { x + 12 }, y, w - 12, 11, 0xE8E0D0);
                    g.text(if f { x + 4 } else { x + 16 }, y + 2, "SLOP", 0x9A4A3A);
                } else {
                    g.rect(x + 6, y + 1, 12, 7, mix(col, 0xFFFFFF, 0.3));
                }
                g.rect(if f { x + w - 7 } else { x + 4 }, y + 1, 3, 8, 0x202838);
                g.rect(if f { x + w - 1 } else { x }, y + 1, 1, 2, 0xFFFFC0);
                g.rect(if f { x + w - 1 } else { x }, y + 7, 1, 2, 0xFFFFC0);
            }
        }
    }
}

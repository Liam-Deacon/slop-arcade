//! HOG BALL: two teams, one ball, no offside.
use super::kit::*;
use super::steer;
use crate::gfx::*;
use crate::sim::*;
use crate::util::dist2;

const TIME: u32 = 60 * 60;
const X0: f32 = 22.0;
const X1: f32 = 298.0;
const Y0: f32 = 24.0;
const Y1: f32 = 172.0;
const MOUTH: f32 = 27.0;
const MID: f32 = 98.0;

#[derive(Clone)]
pub struct Ball {
    hogs: [Hog; 4],
    side: [u8; 4],
    x: f32,
    y: f32,
    vx: f32,
    vy: f32,
    roll: f32,
    wait: u8,
    left: u32,
}

impl Ball {
    pub fn new(c: &mut Ctx) -> Self {
        // Teams alternate through whoever is here, so two players always face each other.
        let mut side = [0u8; 4];
        let flip = c.rng.below(2) as u8;
        let mut n = 0;
        for (p, s) in side.iter_mut().enumerate() {
            if c.on(p) {
                *s = (n + flip) % 2;
                n += 1;
            }
        }
        let mut s = Ball { hogs: Default::default(), side, x: 0.0, y: 0.0, vx: 0.0, vy: 0.0, roll: 0.0, wait: 30, left: TIME };
        s.kick_off();
        s
    }
    fn kick_off(&mut self) {
        (self.x, self.y, self.vx, self.vy) = (160.0, MID, 0.0, 0.0);
        self.wait = 40;
        let mut n = [0; 2];
        for p in 0..4 {
            let t = self.side[p] as usize;
            let deep = n[t] == 1;
            n[t] += 1;
            let x = if deep { 60.0 } else { 118.0 };
            self.hogs[p] = Hog { x: if t == 0 { x } else { 320.0 - x }, y: MID + if deep { 14.0 } else { -8.0 }, left: t == 1, ..Default::default() };
        }
    }

    pub fn step(&mut self, c: &mut Ctx, ins: &[In; 4]) -> bool {
        self.left -= 1;
        beep(c, self.left);
        if self.wait > 0 {
            self.wait -= 1;
            return self.left == 0;
        }
        for p in 0..4 {
            if !c.on(p) {
                continue;
            }
            let i = ins[p];
            let mut h = self.hogs[p];
            h.tick();
            h.slide(&i, 0.26, 0.86);
            h.keep_in(X0 - 6.0, Y0 - 2.0, X1 + 6.0, Y1 + 2.0);
            let d2 = h.d2(self.x, self.y);
            let d = d2.sqrt().max(0.1);
            let (nx, ny) = ((self.x - h.x) / d, (self.y - h.y) / d);
            if i.hit && h.cd == 0 {
                h.cd = 24;
                h.dash = 8;
                if d < 19.0 {
                    let (ux, uy) = unit(&i);
                    let (kx, ky) = if h.moving { (nx * 0.4 + ux * 0.8, ny * 0.4 + uy * 0.8) } else { (nx, ny) };
                    (self.vx, self.vy) = (kx * 4.6, ky * 4.6);
                    c.snd(snd::HIT);
                    c.burst(self.x, self.y, CREAM, 6, 1.5);
                } else {
                    c.snd(snd::THROW);
                }
            }
            if d < 11.5 {
                self.x = h.x + nx * 11.5;
                self.y = h.y + ny * 11.5;
                let rel = (h.vx - self.vx) * nx + (h.vy - self.vy) * ny;
                if rel > 0.0 {
                    self.vx += nx * (rel * 1.25 + 0.1);
                    self.vy += ny * (rel * 1.25 + 0.1);
                }
            }
            self.hogs[p] = h;
        }
        jostle(c, &mut self.hogs, c.active, 6.5);
        self.vx *= 0.982;
        self.vy *= 0.982;
        self.x += self.vx;
        self.y += self.vy;
        self.roll += self.vx.abs() + self.vy.abs();
        if self.y < Y0 + 4.0 || self.y > Y1 - 4.0 {
            self.y = self.y.clamp(Y0 + 4.0, Y1 - 4.0);
            self.vy = -self.vy * 0.8;
            c.snd(snd::BOUNCE);
        }
        let open = (self.y - MID).abs() < MOUTH;
        if !open && (self.x < X0 + 4.0 || self.x > X1 - 4.0) {
            self.x = self.x.clamp(X0 + 4.0, X1 - 4.0);
            self.vx = -self.vx * 0.8;
            c.snd(snd::BOUNCE);
        }
        if self.x < X0 - 5.0 || self.x > X1 + 5.0 {
            let team = (self.x < X0) as u8;
            for p in 0..4 {
                if c.on(p) && self.side[p] == team {
                    c.score[p] += 1;
                }
            }
            c.burst(self.x, self.y, GOLD, 26, 3.0);
            c.snd(snd::WIN);
            c.quake(16);
            self.kick_off();
        }
        self.left == 0
    }

    pub fn bot(&mut self, c: &mut Ctx, p: usize) -> u8 {
        let h = self.hogs[p];
        let goal = if self.side[p] == 0 { X1 } else { X0 };
        let s = if self.side[p] == 0 { 1.0 } else { -1.0 };
        let d = h.d2(self.x, self.y).sqrt();
        let first = !(0..4).any(|q| q != p && c.on(q) && self.side[q] == self.side[p] && self.hogs[q].d2(self.x, self.y) < d * d);
        if h.think == 0 {
            self.hogs[p].tx = c.rng.span(-10.0, 10.0);
            self.hogs[p].think = 30;
        }
        self.hogs[p].think -= 1;
        if !first {
            // Hang back between the ball and home.
            let (gx, gy) = ((self.x - s * 70.0).clamp(X0 + 10.0, X1 - 10.0), MID + (self.y - MID) * 0.6);
            return if dist2(h.x, h.y, gx, gy) > 60.0 { steer(gx - h.x, gy - h.y) } else { 0 };
        }
        let (gx, gy) = (goal - self.x, MID - self.y + h.tx);
        let l = (gx * gx + gy * gy).sqrt().max(1.0);
        let (bx, by) = (self.x + self.vx * 4.0 - gx / l * 12.0, self.y + self.vy * 4.0 - gy / l * 12.0);
        let behind = (self.x - h.x) * gx + (self.y - h.y) * gy > 0.6 * d * l;
        if behind && d < 18.0 {
            return steer(gx, gy) | if c.rng.below(12) == 0 { FIRE } else { 0 };
        }
        if (h.x - self.x) * s > 0.0 && (h.y - self.y).abs() < 14.0 {
            // Wrong side of the ball: go round, not through.
            return steer(-s * 1.0, if h.y > self.y { 1.0 } else { -1.0 });
        }
        steer(bx - h.x, by - h.y)
    }

    pub fn at(&self, p: usize) -> Option<(f32, f32)> {
        Some((self.hogs[p].x, self.hogs[p].y))
    }
    pub fn clock(&self) -> Option<u32> {
        Some(self.left)
    }
    pub fn draw(&self, g: &mut Gfx, c: &Ctx) {
        tiles(g, 24, 0x3E9A48, 0x379040);
        let (x0, x1, y0, y1) = (X0 as i32, X1 as i32, Y0 as i32, Y1 as i32);
        g.frame(x0, y0, x1 - x0, y1 - y0, CREAM);
        g.rect(159, y0, 2, y1 - y0, CREAM);
        g.disc(160.0, MID, 24.0, CREAM);
        g.disc(160.0, MID, 22.5, 0x3E9A48);
        g.rect(159, y0, 2, y1 - y0, CREAM);
        let m = MOUTH as i32;
        for (x, col) in [(x0 - 14, 0x38C6FF), (x1, 0xFFA024)] {
            g.rect(x, MID as i32 - m, 14, m * 2, 0x1E5A28);
            for k in 0..m / 3 {
                g.rect(x, MID as i32 - m + k * 6, 14, 1, 0x9AD0A0);
            }
            g.rect(x, MID as i32 - m - 2, 14, 3, col);
            g.rect(x, MID as i32 + m - 1, 14, 3, col);
        }
        for p in c.seats() {
            let h = self.hogs[p];
            let col = if self.side[p] == 0 { 0x38C6FF } else { 0xFFA024 };
            g.oval(h.x, h.y + 6.0, 10.0, 4.5, INK);
            g.oval(h.x, h.y + 6.0, 9.0, 3.5, col);
            h.draw(g, c, p, 0.0);
        }
        g.oval(self.x, self.y + 4.0, 5.0, 2.0, 0x1E5A28);
        g.disc(self.x, self.y, 5.4, INK);
        g.disc(self.x, self.y, 4.4, 0xFFFFFF);
        let k = (self.roll * 0.12).sin() * 2.5;
        g.disc(self.x + k, self.y, 1.6, INK);
        if self.wait > 0 {
            let s = [0, 1].map(|t| (0..4).find(|&p| c.on(p) && self.side[p] == t).map_or(0, |p| c.score[p]));
            g.title(160, 64, &format!("{} - {}", s[0], s[1]), GOLD, 3);
        }
    }
}

//! HAMSTEROIDS: big hams become small hams.
use super::kit::*;
use super::steer;
use crate::gfx::*;
use crate::sim::*;
use crate::util::dist2;

const TIME: u32 = 55 * 60;
const TOP: f32 = 12.0;

#[derive(Clone, Copy, Default)]
struct Ham {
    size: u8,
    x: f32,
    y: f32,
    vx: f32,
    vy: f32,
}

#[derive(Clone, Copy, Default)]
struct Shot {
    life: u8,
    who: u8,
    x: f32,
    y: f32,
    vx: f32,
    vy: f32,
}

#[derive(Clone)]
pub struct Hamst {
    hogs: [Hog; 4],
    ang: [f32; 4],
    down: [u8; 4],
    hams: [Ham; 26],
    shots: [Shot; 28],
    left: u32,
}

fn wrap(x: &mut f32, y: &mut f32) {
    *x = x.rem_euclid(320.0);
    *y = (*y - TOP).rem_euclid(168.0) + TOP;
}
const R: [f32; 4] = [0.0, 5.0, 8.5, 14.0];

impl Hamst {
    pub fn new(c: &mut Ctx) -> Self {
        let mut s = Hamst { hogs: ring(c, 160.0, 96.0, 90.0, 50.0), ang: [0.0; 4], down: [0; 4], hams: Default::default(), shots: Default::default(), left: TIME };
        for p in 0..4 {
            s.ang[p] = (s.hogs[p].y - 96.0).atan2(s.hogs[p].x - 160.0);
            s.hogs[p].stun = 90;
        }
        for _ in 0..5 {
            s.spawn(c);
        }
        s
    }
    fn spawn(&mut self, c: &mut Ctx) {
        let a = c.rng.unit() * std::f32::consts::TAU;
        let v = c.rng.span(0.4, 0.9);
        let edge = if c.rng.below(2) == 0 { (0.0, c.rng.span(TOP, 180.0)) } else { (c.rng.span(0.0, 320.0), TOP) };
        if let Some(h) = self.hams.iter_mut().find(|h| h.size == 0) {
            *h = Ham { size: 3, x: edge.0, y: edge.1, vx: a.cos() * v, vy: a.sin() * v };
        }
    }

    pub fn step(&mut self, c: &mut Ctx, ins: &[In; 4]) -> bool {
        self.left -= 1;
        let mass: u32 = self.hams.iter().map(|h| h.size as u32).sum();
        if mass < 12 && self.left % 30 == 0 {
            self.spawn(c);
        }
        for h in self.hams.iter_mut().filter(|h| h.size > 0) {
            h.x += h.vx;
            h.y += h.vy;
            wrap(&mut h.x, &mut h.y);
        }
        for p in 0..4 {
            if !c.on(p) {
                continue;
            }
            let i = ins[p];
            let mut h = self.hogs[p];
            h.tick();
            if self.down[p] > 0 {
                self.down[p] -= 1;
                if self.down[p] == 0 {
                    (h.x, h.y, h.vx, h.vy) = (c.rng.span(40.0, 280.0), c.rng.span(40.0, 150.0), 0.0, 0.0);
                    h.stun = 100;
                }
                self.hogs[p] = h;
                continue;
            }
            h.moving = i.dx != 0 || i.dy != 0;
            if h.moving {
                let mut d = (i.dy as f32).atan2(i.dx as f32) - self.ang[p];
                d -= (d / std::f32::consts::TAU).round() * std::f32::consts::TAU;
                self.ang[p] += d.clamp(-0.14, 0.14);
                h.vx += self.ang[p].cos() * 0.07;
                h.vy += self.ang[p].sin() * 0.07;
            }
            h.vx *= 0.985;
            h.vy *= 0.985;
            h.x += h.vx;
            h.y += h.vy;
            wrap(&mut h.x, &mut h.y);
            if i.fire && h.cd == 0 {
                if let Some(s) = self.shots.iter_mut().find(|s| s.life == 0) {
                    let (co, si) = (self.ang[p].cos(), self.ang[p].sin());
                    *s = Shot { life: 48, who: p as u8, x: h.x + co * 9.0, y: h.y + si * 9.0, vx: co * 3.6 + h.vx * 0.4, vy: si * 3.6 + h.vy * 0.4 };
                    h.cd = 14;
                    c.snd(snd::SHOOT);
                }
            }
            self.hogs[p] = h;
        }
        for k in 0..self.shots.len() {
            let mut s = self.shots[k];
            if s.life == 0 {
                continue;
            }
            s.life -= 1;
            s.x += s.vx;
            s.y += s.vy;
            wrap(&mut s.x, &mut s.y);
            let who = s.who as usize;
            if let Some(j) = self.hams.iter().position(|h| h.size > 0 && dist2(h.x, h.y, s.x, s.y) < R[h.size as usize].powi(2) + 8.0) {
                s.life = 0;
                let h = self.hams[j];
                c.score[who] += 4 - h.size as i32;
                c.burst(h.x, h.y, 0xF07A84, 6 + h.size as u32 * 3, 2.0);
                c.snd(snd::KILL);
                self.hams[j].size = 0;
                if h.size > 1 {
                    for sgn in [1.0, -1.0] {
                        if let Some(n) = self.hams.iter_mut().find(|h| h.size == 0) {
                            let (vx, vy) = (h.vx * 0.7 - s.vy * 0.22 * sgn, h.vy * 0.7 + s.vx * 0.22 * sgn);
                            *n = Ham { size: h.size - 1, x: h.x + vx * 4.0, y: h.y + vy * 4.0, vx, vy };
                        }
                    }
                }
            }
            for p in 0..4 {
                let h = self.hogs[p];
                if s.life > 0 && p != who && c.on(p) && self.down[p] == 0 && h.stun == 0 && h.d2(s.x, s.y) < 64.0 {
                    s.life = 0;
                    c.score[who] += 5;
                    self.pop(c, p);
                }
            }
            self.shots[k] = s;
        }
        for p in 0..4 {
            let h = self.hogs[p];
            if c.on(p) && self.down[p] == 0 && h.stun == 0 && self.hams.iter().any(|k| k.size > 0 && h.d2(k.x, k.y) < (R[k.size as usize] + 5.0).powi(2)) {
                self.pop(c, p);
            }
        }
        beep(c, self.left);
        self.left == 0
    }
    fn pop(&mut self, c: &mut Ctx, p: usize) {
        splat(c, self.hogs[p].x, self.hogs[p].y, p);
        self.down[p] = 70;
        c.score[p] = (c.score[p] - 3).max(0);
    }

    pub fn bot(&mut self, c: &mut Ctx, p: usize) -> u8 {
        let h = self.hogs[p];
        if self.down[p] > 0 {
            return 0;
        }
        let near = |x: f32, y: f32| {
            // Shortest way round the wrapped field.
            let dx = (x - h.x + 160.0).rem_euclid(320.0) - 160.0;
            let dy = (y - h.y + 84.0).rem_euclid(168.0) - 84.0;
            (dx, dy, (dx * dx + dy * dy).sqrt())
        };
        let mut best = (1e9, 1.0, 0.0);
        for k in self.hams.iter().filter(|k| k.size > 0) {
            let (dx, dy, d) = near(k.x + k.vx * 12.0, k.y + k.vy * 12.0);
            if d < R[k.size as usize] + 20.0 {
                let fire = if c.rng.below(3) == 0 { FIRE } else { 0 };
                return steer(-dx, -dy) | fire;
            }
            if d < best.0 {
                best = (d, dx, dy);
            }
        }
        for q in (0..4).filter(|&q| q != p && c.on(q) && self.down[q] == 0 && self.hogs[q].stun == 0) {
            let e = self.hogs[q];
            let (dx, dy, d) = near(e.x + e.vx * 12.0, e.y + e.vy * 12.0);
            if d < best.0 * 0.9 {
                best = (d, dx, dy);
            }
        }
        let want = best.2.atan2(best.1);
        let mut d = want - self.ang[p];
        d -= (d / std::f32::consts::TAU).round() * std::f32::consts::TAU;
        let lined = d.abs() < 0.25 && best.0 < 150.0;
        let mv = if d.abs() > 0.2 || best.0 > 90.0 { steer(best.1, best.2) } else { 0 };
        mv | if lined && c.rng.below(3) != 0 { FIRE } else { 0 }
    }

    pub fn at(&self, p: usize) -> Option<(f32, f32)> {
        Some((self.hogs[p].x, self.hogs[p].y))
    }
    pub fn clock(&self) -> Option<u32> {
        Some(self.left)
    }
    pub fn draw(&self, g: &mut Gfx, c: &Ctx) {
        g.rect(-8, HUD, W + 16, H, 0x0A0C1E);
        for k in 0..80i32 {
            g.rect(k * 131 % W, HUD + k * 59 % 168, 1, 1, if (k + c.frame as i32 / 20) % 7 == 0 { 0xFFFFFF } else { 0x5A5E8C });
        }
        for h in self.hams.iter().filter(|h| h.size > 0) {
            let r = R[h.size as usize];
            g.disc(h.x, h.y, r + 1.5, INK);
            g.disc(h.x, h.y, r, 0xE0606E);
            g.disc(h.x - r * 0.15, h.y - r * 0.15, r * 0.75, 0xF79AA0);
            g.disc(h.x + r * 0.2, h.y + r * 0.1, r * 0.3, CREAM);
            g.rect((h.x + r * 0.7) as i32, (h.y - r) as i32, 2 + h.size as i32, 2 + h.size as i32, CREAM);
        }
        for s in self.shots.iter().filter(|s| s.life > 0) {
            g.rect(s.x as i32 - 1, s.y as i32 - 1, 3, 3, TEAM[s.who as usize].2);
        }
        for p in (0..4).filter(|&p| c.on(p) && self.down[p] == 0) {
            let h = self.hogs[p];
            if h.stun > 0 && c.frame / 4 % 2 == 0 {
                continue;
            }
            let (co, si) = (self.ang[p].cos(), self.ang[p].sin());
            let (d, m, l) = TEAM[p];
            if h.moving && c.frame / 2 % 2 == 0 {
                g.disc(h.x - co * 11.0, h.y - si * 11.0, 2.5, GOLD);
            }
            for k in -8..10 {
                let w = 5.5 - (k + 8) as f32 * 0.27;
                g.disc(h.x + co * k as f32, h.y + si * k as f32, w + 1.0, INK);
            }
            for k in -8..10 {
                let w = 5.5 - (k + 8) as f32 * 0.27;
                g.disc(h.x + co * k as f32, h.y + si * k as f32, w, if k > 6 { l } else if k < -5 { d } else { m });
            }
            head(g, h.x as i32 - 6, h.y as i32 - 7, p);
        }
    }
}

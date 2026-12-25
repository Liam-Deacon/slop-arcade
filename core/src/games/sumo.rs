//! SUMO SWINE: momentum, a shrinking plate, and no manners.
use super::steer;
use crate::gfx::*;
use crate::sim::*;
use crate::util::dist2;

const CX: f32 = 160.0;
const CY: f32 = 98.0;
const R: f32 = 8.5;

#[derive(Clone, Copy, Default)]
struct Rikishi {
    x: f32,
    y: f32,
    vx: f32,
    vy: f32,
    alive: bool,
    left: bool,
    dash: u8,
    cd: u8,
    fall: u8,
    walk: u8,
    last: u8,
}

#[derive(Clone)]
pub struct Sumo {
    pigs: [Rikishi; 4],
    size: f32,
    t: u32,
    over: u8,
}

impl Sumo {
    pub fn new(c: &mut Ctx) -> Self {
        let mut pigs = [Rikishi::default(); 4];
        for (p, r) in pigs.iter_mut().enumerate() {
            let s = (p + c.round as usize) % 4;
            r.x = CX + [-70.0, 70.0, 0.0, 0.0][s];
            r.y = CY + [0.0, 0.0, -42.0, 42.0][s];
            r.left = r.x > CX;
            r.alive = c.on(p);
            r.last = 9;
        }
        Sumo { pigs, size: 1.0, t: 0, over: 0 }
    }
    fn radii(&self) -> (f32, f32) {
        (128.0 * self.size, 68.0 * self.size)
    }
    /// 0 at the centre, 1 on the rim.
    fn rim(&self, x: f32, y: f32) -> f32 {
        let (rx, ry) = self.radii();
        let (a, b) = ((x - CX) / rx, (y - CY) / ry);
        (a * a + b * b).sqrt()
    }

    pub fn step(&mut self, c: &mut Ctx, ins: &[In; 4]) -> bool {
        self.t += 1;
        if self.t > 240 {
            self.size = (self.size - 0.00052).max(0.22);
        }
        let before = (0..4).filter(|&p| self.pigs[p].alive).count();
        for p in 0..4 {
            let mut r = self.pigs[p];
            if r.fall > 0 {
                r.fall -= 1;
                r.y += 1.6;
                self.pigs[p] = r;
                continue;
            }
            if !r.alive {
                continue;
            }
            let i = ins[p];
            r.cd = r.cd.saturating_sub(1);
            r.dash = r.dash.saturating_sub(1);
            let k = if i.dx != 0 && i.dy != 0 { 0.707 } else { 1.0 };
            let (dx, dy) = (i.dx as f32 * k, i.dy as f32 * k);
            if i.hit && r.cd == 0 {
                let (fx, fy) = if dx != 0.0 || dy != 0.0 { (dx, dy) } else { (if r.left { -1.0 } else { 1.0 }, 0.0) };
                r.vx = r.vx * 0.3 + fx * 4.3;
                r.vy = r.vy * 0.3 + fy * 4.3;
                r.dash = 16;
                r.cd = 70;
                c.snd(snd::DASH);
                c.burst(r.x, r.y + 5.0, 0x8A5A3A, 5, 1.0);
            }
            r.vx += dx * 0.15;
            r.vy += dy * 0.15;
            let f = if r.dash > 0 { 0.975 } else { 0.93 };
            r.vx *= f;
            r.vy *= f;
            r.x += r.vx;
            r.y += r.vy;
            if i.dx != 0 {
                r.left = i.dx < 0;
            }
            if i.dx != 0 || i.dy != 0 {
                r.walk = r.walk.wrapping_add(1);
            }
            self.pigs[p] = r;
        }
        for a in 0..4 {
            for b in a + 1..4 {
                let (mut p, mut q) = (self.pigs[a], self.pigs[b]);
                if !p.alive || !q.alive {
                    continue;
                }
                let d2 = dist2(p.x, p.y, q.x, q.y);
                if d2 >= 4.0 * R * R {
                    continue;
                }
                let d = d2.sqrt().max(0.01);
                let (nx, ny) = ((q.x - p.x) / d, (q.y - p.y) / d);
                let push = R - d / 2.0;
                p.x -= nx * push;
                p.y -= ny * push;
                q.x += nx * push;
                q.y += ny * push;
                let rel = (p.vx - q.vx) * nx + (p.vy - q.vy) * ny;
                if rel > 0.0 {
                    let mut ja = rel * 1.0 + 0.5;
                    let mut jb = ja;
                    // A charging pig barely feels it. Its target very much does.
                    if p.dash > 0 && q.dash == 0 {
                        jb = rel * 1.45 + 1.2;
                        ja = rel * 0.75;
                    } else if q.dash > 0 && p.dash == 0 {
                        ja = rel * 1.45 + 1.2;
                        jb = rel * 0.75;
                    }
                    p.vx -= nx * ja;
                    p.vy -= ny * ja;
                    q.vx += nx * jb;
                    q.vy += ny * jb;
                    (p.last, q.last) = (b as u8, a as u8);
                    let big = rel > 2.2;
                    c.snd(if big { snd::HIT } else { snd::BUMP });
                    if big {
                        c.quake(9);
                        c.burst(p.x + nx * R, p.y + ny * R, GOLD, 8, 2.0);
                    }
                }
                self.pigs[a] = p;
                self.pigs[b] = q;
            }
        }
        let mut died = 0;
        for p in 0..4 {
            let r = self.pigs[p];
            if r.alive && self.rim(r.x, r.y) > 1.02 {
                self.pigs[p].alive = false;
                self.pigs[p].fall = 40;
                died += 1;
                c.snd(snd::FALL);
                c.burst(r.x, r.y, TEAM[p].1, 14, 2.0);
            }
        }
        if died > 0 {
            let alive = (0..4).fold(0u8, |m, p| m | (self.pigs[p].alive as u8) << p);
            c.outlast(alive, died);
        }
        let left = (0..4).filter(|&p| self.pigs[p].alive).count();
        if self.over == 0 && (left == 0 || (left == 1 && before > 1)) {
            self.over = 50;
        }
        if self.over > 0 {
            self.over -= 1;
            return self.over == 0;
        }
        false
    }

    pub fn bot(&mut self, c: &mut Ctx, p: usize) -> u8 {
        let r = self.pigs[p];
        if !r.alive {
            return 0;
        }
        let here = self.rim(r.x + r.vx * 9.0, r.y + r.vy * 9.0);
        if here > 0.8 {
            let esc = if here > 1.05 && r.cd == 0 && c.rng.below(3) == 0 { FIRE } else { 0 };
            return steer(CX - r.x, CY - r.y) | esc;
        }
        let foe = (0..4).filter(|&q| q != p && self.pigs[q].alive).min_by(|&a, &b| {
            let k = |q: usize| dist2(self.pigs[q].x, self.pigs[q].y, r.x, r.y) - self.rim(self.pigs[q].x, self.pigs[q].y) * 900.0;
            k(a).total_cmp(&k(b))
        });
        let Some(q) = foe else { return steer(CX - r.x, CY - r.y) };
        let e = self.pigs[q];
        // Get between them and the middle, then shove outward.
        let (ox, oy) = (e.x - CX, e.y - CY);
        let l = (ox * ox + oy * oy).sqrt().max(1.0);
        let (gx, gy) = (e.x - ox / l * 22.0, e.y - oy / l * 22.0);
        let d = dist2(e.x, e.y, r.x, r.y).sqrt();
        let lined = ((e.x - r.x) * ox + (e.y - r.y) * oy) / (d.max(1.0) * l) > 0.5;
        if d < 48.0 && (lined || c.rng.below(30) == 0) {
            let go = if r.cd == 0 && c.rng.below(8) == 0 { FIRE } else { 0 };
            return steer(e.x - r.x, e.y - r.y) | go;
        }
        if d < 40.0 && !lined {
            return steer(gx - r.x, gy - r.y);
        }
        steer(e.x - r.x, e.y - r.y)
    }

    pub fn at(&self, p: usize) -> Option<(f32, f32)> {
        self.pigs[p].alive.then(|| (self.pigs[p].x, self.pigs[p].y))
    }
    pub fn clock(&self) -> Option<u32> {
        None
    }

    pub fn draw(&self, g: &mut Gfx, c: &Ctx) {
        // Bubbling slop pit.
        for y in HUD..H + 6 {
            let w = ((y as f32 * 0.21 + c.frame as f32 * 0.03).sin() * 2.0 + (y - HUD) as f32 / 40.0) as i32;
            g.rect(-8, y, W + 16, 1, [0x2F5A10, 0x376813, 0x427A17, 0x4E8A1C, 0x4E8A1C, 0x5A9A22][(w + 1).clamp(0, 5) as usize]);
        }
        for k in 0..14i32 {
            let ph = (c.frame as i32 + k * 41) % 90;
            let (x, y) = ((k * 97 + (c.frame as i32 + k * 41) / 90 * 53) % 320, HUD + 8 + (k * 61) % 156);
            if ph < 60 {
                g.disc(x as f32, y as f32, 1.0 + ph as f32 / 14.0, 0x7CC02A);
                g.rect(x - 1, y - 1 - ph / 20, 2, 1, 0xDCFF8C);
            }
        }
        let falling = |g: &mut Gfx, back: bool| {
            for p in 0..4 {
                let r = self.pigs[p];
                if r.fall > 0 && (r.y - (40 - r.fall) as f32 * 1.6 < CY) == back {
                    pig(g, r.x, r.y, p, c.frame / 4 % 2 == 0, Some(c.frame * 3));
                }
            }
        };
        falling(g, true);
        let (rx, ry) = self.radii();
        let warn = self.t > 240 && self.size > 0.22 && c.frame / 10 % 2 == 0;
        for i in 0..12 {
            g.oval(CX, CY + 12.0 - i as f32, rx, ry, if i < 9 { 0x3E2418 } else { 0x5B3524 });
        }
        g.oval(CX, CY, rx, ry, if warn { RED } else { 0xF4E2C0 });
        g.oval(CX, CY, rx - 3.0, ry - 3.0, 0xC98B54);
        g.oval(CX, CY, rx * 0.72, ry * 0.72, 0xBA7A45);
        g.oval(CX, CY, rx * 0.72 - 2.0, ry * 0.72 - 2.0, 0xC98B54);
        if self.size > 0.4 {
            g.rect(CX as i32 - 14, CY as i32 - 8, 3, 16, 0xF4E2C0);
            g.rect(CX as i32 + 11, CY as i32 - 8, 3, 16, 0xF4E2C0);
        }
        let mut order = [0, 1, 2, 3];
        order.sort_by(|&a: &usize, &b| self.pigs[a].y.total_cmp(&self.pigs[b].y));
        for p in order {
            let r = self.pigs[p];
            if !r.alive {
                continue;
            }
            g.oval(r.x, r.y + 6.0, 8.0, 3.0, 0x6E4225);
            if r.dash > 0 {
                for k in 1..4 {
                    g.disc(r.x - r.vx * k as f32 * 2.0, r.y - r.vy * k as f32 * 2.0, 5.0 - k as f32, TEAM[p].2);
                }
            }
            pig(g, r.x, r.y, p, r.left, Some(r.walk as u32 + if r.dash > 0 { c.frame * 2 } else { 0 }));
            let w = (70 - r.cd as i32) * 12 / 70;
            g.rect(r.x as i32 - 6, r.y as i32 + 9, 12, 1, INK);
            g.rect(r.x as i32 - 6, r.y as i32 + 9, w, 1, if w == 12 { CREAM } else { GREY });
        }
        falling(g, false);
    }
}

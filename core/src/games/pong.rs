//! PORK PONG: four walls, four pigs, too many hams.
use crate::gfx::*;
use crate::sim::*;

// Arena and goal mouths. Every goal is the same width, so every wall is fair.
const X0: f32 = 70.0;
const X1: f32 = 250.0;
const Y0: f32 = 28.0;
const Y1: f32 = 164.0;
const CORNER_X: f32 = 41.0;
const CORNER_Y: f32 = 19.0;
const HALF: f32 = 13.0;
const REACH: f32 = 36.0;
const BR: f32 = 3.0;

#[derive(Clone, Copy, Default)]
struct Keeper {
    /// Offset of the paddle from the middle of its wall.
    pos: f32,
    vel: f32,
    lives: u8,
    smash: u8,
    cd: u8,
    hurt: u8,
    err: f32,
}

#[derive(Clone, Copy, Default)]
struct Ball {
    on: bool,
    x: f32,
    y: f32,
    vx: f32,
    vy: f32,
    wait: u8,
    last: u8,
    hot: u8,
}

#[derive(Clone)]
pub struct Pong {
    keep: [Keeper; 4],
    balls: [Ball; 4],
    t: u32,
    over: u8,
}

/// Wall for each slot: 0 left, 1 right, 2 top, 3 bottom.
fn spot(p: usize, off: f32) -> (f32, f32) {
    let (mx, my) = ((X0 + X1) / 2.0, (Y0 + Y1) / 2.0);
    match p {
        0 => (X0, my + off),
        1 => (X1, my + off),
        2 => (mx + off, Y0),
        _ => (mx + off, Y1),
    }
}

impl Pong {
    pub fn new(c: &mut Ctx) -> Self {
        let mut keep = [Keeper::default(); 4];
        for (p, k) in keep.iter_mut().enumerate() {
            k.lives = if c.on(p) { 4 } else { 0 };
        }
        let mut s = Pong { keep, balls: Default::default(), t: 0, over: 0 };
        s.serve(c, 0, 1);
        s
    }

    fn serve(&mut self, c: &mut Ctx, i: usize, wait: u8) {
        let live: Vec<usize> = (0..4).filter(|&p| self.keep[p].lives > 0).collect();
        let at = if live.is_empty() { 0 } else { live[c.rng.below(live.len() as u32) as usize] };
        let (tx, ty) = spot(at, c.rng.span(-26.0, 26.0));
        let (x, y) = ((X0 + X1) / 2.0, (Y0 + Y1) / 2.0);
        let d = ((tx - x).powi(2) + (ty - y).powi(2)).sqrt();
        let v = 1.5 + (self.t as f32 / 3600.0).min(1.0);
        self.balls[i] = Ball { on: true, x, y, vx: (tx - x) / d * v, vy: (ty - y) / d * v, wait, last: 9, hot: 0 };
    }

    pub fn step(&mut self, c: &mut Ctx, ins: &[In; 4]) -> bool {
        self.t += 1;
        for p in 0..4 {
            let k = &mut self.keep[p];
            k.hurt = k.hurt.saturating_sub(1);
            if k.lives == 0 {
                continue;
            }
            let i = if p < 2 { ins[p].dy } else { ins[p].dx };
            k.vel = k.vel * 0.72 + i as f32 * 0.85;
            k.pos = (k.pos + k.vel).clamp(-REACH, REACH);
            k.smash = k.smash.saturating_sub(1);
            k.cd = k.cd.saturating_sub(1);
            if ins[p].hit && k.cd == 0 {
                k.smash = 14;
                k.cd = 40;
                c.snd(snd::DASH);
            }
        }
        let want = 1 + (self.t / 660).min(2) as usize;
        for i in 0..want {
            if !self.balls[i].on {
                self.serve(c, i, 50);
            }
        }
        for i in 0..self.balls.len() {
            if self.balls[i].on {
                self.fly(c, i);
            }
        }
        let live = self.keep.iter().filter(|k| k.lives > 0).count();
        if self.over == 0 && live <= 1 {
            self.over = 60;
        }
        if self.over > 0 {
            self.over -= 1;
            return self.over == 0;
        }
        false
    }

    fn fly(&mut self, c: &mut Ctx, i: usize) {
        let mut b = self.balls[i];
        b.hot = b.hot.saturating_sub(1);
        if b.wait > 0 {
            b.wait -= 1;
            self.balls[i] = b;
            return;
        }
        // Two half steps so a smashed ham cannot tunnel through a paddle.
        for _ in 0..2 {
            b.x += b.vx * 0.5;
            b.y += b.vy * 0.5;
            // Corner blocks.
            let left = b.x < (X0 + X1) / 2.0;
            let top = b.y < (Y0 + Y1) / 2.0;
            let ex = if left { b.x - BR - (X0 + CORNER_X) } else { X1 - CORNER_X - b.x - BR };
            let ey = if top { b.y - BR - (Y0 + CORNER_Y) } else { Y1 - CORNER_Y - b.y - BR };
            if ex < 0.0 && ey < 0.0 {
                if ex > ey {
                    b.vx = b.vx.abs() * if left { 1.0 } else { -1.0 };
                    b.x -= ex * if left { 1.0 } else { -1.0 };
                } else {
                    b.vy = b.vy.abs() * if top { 1.0 } else { -1.0 };
                    b.y -= ey * if top { 1.0 } else { -1.0 };
                }
                c.snd(snd::BOUNCE);
            }
            for p in 0..4 {
                let (wx, wy) = spot(p, 0.0);
                // Depth past the wall line (positive = inside the goal) and motion toward it.
                let (depth, toward, along) = match p {
                    0 => (wx - (b.x - BR), b.vx < 0.0, b.y - wy),
                    1 => ((b.x + BR) - wx, b.vx > 0.0, b.y - wy),
                    2 => (wy - (b.y - BR), b.vy < 0.0, b.x - wx),
                    _ => ((b.y + BR) - wy, b.vy > 0.0, b.x - wx),
                };
                if depth < 0.0 || !toward {
                    continue;
                }
                let k = self.keep[p];
                if k.lives == 0 {
                    if p < 2 { b.vx = -b.vx } else { b.vy = -b.vy }
                    c.snd(snd::BOUNCE);
                    continue;
                }
                let off = along - k.pos;
                if depth < 6.0 && off.abs() < HALF + BR {
                    let sp = (b.vx * b.vx + b.vy * b.vy).sqrt();
                    let base = 1.7 + (self.t as f32 / 1800.0).min(1.6);
                    let mut v = (sp * 0.96).max(base) + 0.08;
                    if k.smash > 0 {
                        v = (v * 1.55).min(5.2);
                        b.hot = 50;
                        c.quake(8);
                        c.snd(snd::HIT);
                        c.burst(b.x, b.y, GOLD, 10, 2.0);
                    } else {
                        v = v.min(3.8);
                        c.snd(snd::BUMP);
                    }
                    let a = (off / (HALF + BR)) * 1.0 + k.vel * 0.05;
                    let (n, s) = (a.cos() * v, a.sin() * v);
                    (b.vx, b.vy) = match p {
                        0 => (n, s),
                        1 => (-n, s),
                        2 => (s, n),
                        _ => (s, -n),
                    };
                    b.last = p as u8;
                } else if depth > 13.0 {
                    let was = (0..4).filter(|&q| self.keep[q].lives > 0).count();
                    self.keep[p].lives -= 1;
                    self.keep[p].hurt = 40;
                    c.snd(snd::FALL);
                    c.quake(12);
                    c.burst(b.x, b.y, TEAM[p].1, 18, 2.6);
                    b.on = false;
                    if self.keep[p].lives == 0 && was > 1 {
                        c.snd(snd::DIE);
                        let alive = (0..4).fold(0u8, |m, q| m | ((self.keep[q].lives > 0) as u8) << q);
                        c.outlast(alive, 1);
                    }
                    self.balls[i] = b;
                    return;
                }
            }
        }
        // Never let a ham settle into an endless wall-to-wall rally.
        if b.vx.abs() < 0.25 {
            b.vx += if c.rng.below(2) == 0 { 0.3 } else { -0.3 };
        }
        if b.vy.abs() < 0.25 {
            b.vy += if c.rng.below(2) == 0 { 0.3 } else { -0.3 };
        }
        self.balls[i] = b;
    }

    pub fn bot(&mut self, c: &mut Ctx, p: usize) -> u8 {
        let k = self.keep[p];
        if k.lives == 0 {
            return 0;
        }
        if self.t % 30 == p as u32 * 7 {
            self.keep[p].err = c.rng.span(-13.0, 13.0);
        }
        let mut best = (90.0, 0.0);
        for b in self.balls.iter().filter(|b| b.on && b.wait == 0) {
            let (wx, wy) = spot(p, 0.0);
            let (gap, v, along, slide) = match p {
                0 => (b.x - wx, -b.vx, b.y - wy, b.vy),
                1 => (wx - b.x, b.vx, b.y - wy, b.vy),
                2 => (b.y - wy, -b.vy, b.x - wx, b.vx),
                _ => (wy - b.y, b.vy, b.x - wx, b.vx),
            };
            if v > 0.05 {
                let eta = gap / v;
                if eta < best.0 {
                    best = (eta, along + slide * eta.min(24.0));
                }
            }
        }
        let aim = if best.0 < 90.0 { best.1.clamp(-REACH, REACH) + self.keep[p].err } else { 0.0 };
        let d = aim - k.pos;
        let mut out = 0;
        if d.abs() > 4.0 {
            out |= match (p < 2, d > 0.0) {
                (true, true) => DOWN,
                (true, false) => UP,
                (false, true) => RIGHT,
                (false, false) => LEFT,
            };
        }
        if best.0 < 8.0 && k.cd == 0 && c.rng.below(14) == 0 {
            out |= FIRE;
        }
        out
    }

    pub fn at(&self, p: usize) -> Option<(f32, f32)> {
        let (x, y) = spot(p, self.keep[p].pos);
        (self.keep[p].lives > 0).then_some(match p {
            0 => (x - 10.0, y),
            1 => (x + 10.0, y),
            2 => (x, y + 22.0),
            _ => (x, y),
        })
    }
    pub fn clock(&self) -> Option<u32> {
        None
    }

    pub fn draw(&self, g: &mut Gfx, c: &Ctx) {
        g.rect(-8, HUD, W + 16, H, 0x241A4A);
        for y in (HUD..H + 8).step_by(10) {
            for x in ((y / 10 % 2) * 10..W).step_by(20) {
                g.rect(x + 3, y + 3, 4, 4, 0x2E225C);
            }
        }
        let (x0, y0, x1, y1) = (X0 as i32, Y0 as i32, X1 as i32, Y1 as i32);
        g.rect(x0 - 14, y0 - 14, x1 - x0 + 28, y1 - y0 + 28, INK);
        g.rect(x0, y0, x1 - x0, y1 - y0, 0x2F6FB0);
        for y in y0..y1 {
            for x in x0..x1 {
                if (x + y * 2 + c.frame as i32 / 6) % 23 == 0 && y % 3 == 0 {
                    g.px(x, y, 0x3F86CC);
                }
            }
        }
        g.disc(160.0, 96.0, 18.0, 0x5CA6E8);
        g.disc(160.0, 96.0, 16.0, 0x2F6FB0);
        let (cx, cy) = (CORNER_X as i32, CORNER_Y as i32);
        for (x, y) in [(x0 - 14, y0 - 14), (x1 - cx, y0 - 14), (x0 - 14, y1 - cy), (x1 - cx, y1 - cy)] {
            g.rect(x, y, cx + 14, cy + 14, 0x57407E);
            g.rect(x, y, cx + 14, 2, 0x9A82C8);
            g.rect(x, y + cy + 12, cx + 14, 2, 0x38265A);
        }
        for p in 0..4 {
            let k = self.keep[p];
            let (d, m, l) = TEAM[p];
            let (wx, wy) = spot(p, 0.0);
            let (gw, gh) = (((X1 - X0) / 2.0 - CORNER_X) as i32, ((Y1 - Y0) / 2.0 - CORNER_Y) as i32);
            if k.lives == 0 {
                // Walled up.
                let (x, y, w, h) = match p {
                    0 => (x0 - 14, wy as i32 - gh, 14, gh * 2),
                    1 => (x1, wy as i32 - gh, 14, gh * 2),
                    2 => (wx as i32 - gw, y0 - 14, gw * 2, 14),
                    _ => (wx as i32 - gw, y1, gw * 2, 14),
                };
                g.rect(x, y, w, h, 0x57407E);
                g.rect(x, y, w, 1, 0x9A82C8);
                continue;
            }
            let (x, y) = spot(p, k.pos);
            let (x, y) = (x as i32, y as i32);
            let h = HALF as i32;
            let kick = if k.smash > 0 { 3 } else { 0 };
            let col = if k.smash > 0 { GOLD } else if k.hurt / 4 % 2 == 1 { RED } else { m };
            let (px, py, pw, ph) = match p {
                0 => (x - 4 + kick, y - h, 5, h * 2),
                1 => (x - 1 - kick, y - h, 5, h * 2),
                2 => (x - h, y - 4 + kick, h * 2, 5),
                _ => (x - h, y - 1 - kick, h * 2, 5),
            };
            g.rect(px - 1, py - 1, pw + 2, ph + 2, INK);
            g.rect(px, py, pw, ph, col);
            g.rect(px, py, pw, 1, l);
            let (hx, hy) = match p {
                0 => (x - 11, y),
                1 => (x + 11, y),
                2 => (x, y - 9),
                _ => (x, y + 9),
            };
            pig(g, hx as f32, hy as f32, p, if p == 1 { true } else { p != 0 && k.vel < 0.0 }, (k.vel.abs() > 0.3).then_some(self.t));
            for n in 0..4 {
                let (lx, ly) = match p {
                    0 => (24, wy as i32 - 14 + n * 8),
                    1 => (290, wy as i32 - 14 + n * 8),
                    2 => (x1 + 18 + n * 8, y0 - 10),
                    _ => (x0 - 48 + n * 8, y1 + 6),
                };
                g.rect(lx, ly, 6, 6, INK);
                g.rect(lx + 1, ly + 1, 4, 4, if n < k.lives as i32 { m } else { d & 0x3F3F3F });
            }
        }
        for b in self.balls.iter().filter(|b| b.on) {
            if b.wait > 0 && b.wait / 5 % 2 == 0 {
                continue;
            }
            if b.hot > 0 {
                for k in 1..5 {
                    g.disc(b.x - b.vx * k as f32 * 1.4, b.y - b.vy * k as f32 * 1.4, 3.6 - k as f32 * 0.6, if k % 2 == 0 { RED } else { GOLD });
                }
            }
            g.disc(b.x, b.y, 4.6, INK);
            g.disc(b.x, b.y, 3.6, 0xF07A84);
            g.rect(b.x as i32 - 2, b.y as i32 - 2, 2, 2, 0xFFD0C0);
        }
    }
}

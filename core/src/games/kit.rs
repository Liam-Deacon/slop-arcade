//! Parts shared by most games: a pig that runs, bumps and gets out.
use crate::gfx::*;
use crate::sim::*;

#[derive(Clone, Copy, Default)]
pub struct Hog {
    pub x: f32,
    pub y: f32,
    pub vx: f32,
    pub vy: f32,
    pub left: bool,
    pub moving: bool,
    pub walk: u8,
    pub stun: u8,
    pub cd: u8,
    pub dash: u8,
    /// Scratch for bots: a target and a think timer.
    pub tx: f32,
    pub ty: f32,
    pub think: u8,
}

impl Hog {
    pub fn tick(&mut self) {
        self.stun = self.stun.saturating_sub(1);
        self.cd = self.cd.saturating_sub(1);
        self.dash = self.dash.saturating_sub(1);
    }
    pub fn face(&mut self, i: &In) {
        if i.dx != 0 {
            self.left = i.dx < 0;
        }
        self.moving = i.dx != 0 || i.dy != 0;
        if self.moving {
            self.walk = self.walk.wrapping_add(1);
        }
    }
    /// Direct, no-slide movement.
    pub fn stroll(&mut self, i: &In, speed: f32) {
        self.face(i);
        let (dx, dy) = unit(i);
        self.x += dx * speed;
        self.y += dy * speed;
    }
    /// Momentum movement. `grip` near 1 is icy.
    pub fn slide(&mut self, i: &In, push: f32, grip: f32) {
        self.face(i);
        let (dx, dy) = unit(i);
        self.vx = (self.vx + dx * push) * grip;
        self.vy = (self.vy + dy * push) * grip;
        self.x += self.vx;
        self.y += self.vy;
    }
    /// Lunge in the held direction, or the way we face.
    pub fn charge(&mut self, c: &mut Ctx, i: &In, power: f32, cd: u8) {
        if !i.hit || self.cd > 0 {
            return;
        }
        let (dx, dy) = if i.dx != 0 || i.dy != 0 { unit(i) } else { (if self.left { -1.0 } else { 1.0 }, 0.0) };
        self.vx = self.vx * 0.3 + dx * power;
        self.vy = self.vy * 0.3 + dy * power;
        self.dash = 14;
        self.cd = cd;
        c.snd(snd::DASH);
        c.burst(self.x, self.y + 5.0, CREAM, 4, 1.0);
    }
    pub fn keep_in(&mut self, x0: f32, y0: f32, x1: f32, y1: f32) {
        self.x = self.x.clamp(x0, x1);
        self.y = self.y.clamp(y0, y1);
    }
    pub fn d2(&self, x: f32, y: f32) -> f32 {
        crate::util::dist2(self.x, self.y, x, y)
    }
    pub fn draw(&self, g: &mut Gfx, c: &Ctx, p: usize, lift: f32) {
        g.oval(self.x, self.y + 6.0, 6.0 - lift * 0.08, 2.0, INK);
        if self.stun > 0 && c.frame / 3 % 2 == 0 {
            return;
        }
        pig(g, self.x, self.y - lift, p, self.left, self.moving.then_some(self.walk as u32));
    }
    pub fn meter(&self, g: &mut Gfx, full: u8) {
        let w = (full.saturating_sub(self.cd)) as i32 * 10 / full as i32;
        g.rect(self.x as i32 - 5, self.y as i32 + 9, 10, 1, INK);
        g.rect(self.x as i32 - 5, self.y as i32 + 9, w, 1, if w == 10 { CREAM } else { GREY });
    }
}

pub fn unit(i: &In) -> (f32, f32) {
    let k = if i.dx != 0 && i.dy != 0 { 0.707 } else { 1.0 };
    (i.dx as f32 * k, i.dy as f32 * k)
}

/// Which corner each slot gets this round, dealt at random.
pub fn deal(c: &mut Ctx) -> [usize; 4] {
    let mut s = [0, 1, 2, 3];
    for i in (1..4).rev() {
        s.swap(i, c.rng.below(i as u32 + 1) as usize);
    }
    s
}

/// Four hogs in the corners of a box, all the same distance from the middle.
pub fn ring(c: &mut Ctx, cx: f32, cy: f32, rx: f32, ry: f32) -> [Hog; 4] {
    let (rx, ry) = (rx * 0.75, ry * 0.85);
    deal(c).map(|s| {
        let x = cx + [-rx, rx, rx, -rx][s];
        Hog { x, y: cy + [-ry, ry, -ry, ry][s], left: x > cx, cd: 30, tx: cx, ty: cy, ..Default::default() }
    })
}

/// Bouncy pig-on-pig contact. A charging pig hits harder and feels it less.
pub fn jostle(c: &mut Ctx, h: &mut [Hog; 4], live: u8, r: f32) {
    for a in 0..4 {
        for b in a + 1..4 {
            if live >> a & 1 == 0 || live >> b & 1 == 0 {
                continue;
            }
            let (mut p, mut q) = (h[a], h[b]);
            let d2 = p.d2(q.x, q.y);
            if d2 >= 4.0 * r * r {
                continue;
            }
            let d = d2.sqrt().max(0.01);
            let (nx, ny) = ((q.x - p.x) / d, (q.y - p.y) / d);
            let push = r - d / 2.0;
            (p.x, p.y) = (p.x - nx * push, p.y - ny * push);
            (q.x, q.y) = (q.x + nx * push, q.y + ny * push);
            let rel = (p.vx - q.vx) * nx + (p.vy - q.vy) * ny;
            if rel > 0.0 {
                let hit = |me: u8, you: u8| if you > 0 && me == 0 { rel * 1.45 + 1.0 } else if me > 0 && you == 0 { rel * 0.7 } else { rel + 0.4 };
                let (ja, jb) = (hit(p.dash, q.dash), hit(q.dash, p.dash));
                (p.vx, p.vy) = (p.vx - nx * ja, p.vy - ny * ja);
                (q.vx, q.vy) = (q.vx + nx * jb, q.vy + ny * jb);
                c.snd(if rel > 2.2 { snd::HIT } else { snd::BUMP });
                if rel > 2.2 {
                    c.quake(7);
                    c.burst(p.x + nx * r, p.y + ny * r, GOLD, 7, 1.8);
                }
            }
            (h[a], h[b]) = (p, q);
        }
    }
}

/// Last-pig-standing bookkeeping, scoring and the pause before a round ends.
#[derive(Clone, Copy, Default)]
pub struct Standing {
    pub alive: u8,
    over: u8,
}

impl Standing {
    pub fn new(c: &Ctx) -> Self {
        Standing { alive: c.active, over: 0 }
    }
    pub fn has(&self, p: usize) -> bool {
        self.alive >> p & 1 == 1
    }
    /// Feed in who went out this frame. True when the round is finished.
    pub fn settle(&mut self, c: &mut Ctx, died: u8) -> bool {
        let before = self.alive;
        let died = died & before;
        self.alive &= !died;
        if died != 0 {
            c.outlast(self.alive, died.count_ones());
        }
        let n = self.alive.count_ones();
        if self.over == 0 && (n == 0 || (n == 1 && before.count_ones() > 1)) {
            self.over = 50;
        }
        if self.over > 0 {
            self.over -= 1;
            return self.over == 0;
        }
        false
    }
}

pub fn splat(c: &mut Ctx, x: f32, y: f32, p: usize) {
    c.burst(x, y, TEAM[p].1, 20, 2.6);
    c.snd(snd::DIE);
    c.quake(12);
}

/// Countdown beeps for the last ten seconds of timed games.
pub fn beep(c: &mut Ctx, left: u32) {
    if left < 600 && left % 60 == 0 {
        c.snd(snd::TICK);
    }
}

/// Checkerboard floor.
pub fn tiles(g: &mut Gfx, size: i32, a: u32, b: u32) {
    for y in 0..(H - HUD) / size + 1 {
        for x in 0..W / size + 1 {
            g.rect(x * size, HUD + y * size, size, size, if (x + y) % 2 == 0 { a } else { b });
        }
    }
}

/// First step (0 up, 1 right, 2 down, 3 left) of the shortest path on a small grid.
pub fn path(w: usize, h: usize, from: usize, to: usize, solid: impl Fn(usize) -> bool) -> Option<usize> {
    let mut via = [9u8; 256];
    let mut q = [0u8; 256];
    let (mut a, mut b) = (0, 1);
    q[0] = to as u8;
    via[to] = 8;
    // Search back from the goal, so the first hit on `from` names the step to take.
    while a < b {
        let i = q[a] as usize;
        a += 1;
        for (d, (dx, dy)) in [(0i32, 1i32), (-1, 0), (0, -1), (1, 0)].into_iter().enumerate() {
            let (x, y) = ((i % w) as i32 + dx, (i / w) as i32 + dy);
            if x < 0 || y < 0 || x >= w as i32 || y >= h as i32 {
                continue;
            }
            let n = y as usize * w + x as usize;
            if via[n] != 9 || (solid(n) && n != from) {
                continue;
            }
            if n == from {
                return Some(d);
            }
            via[n] = d as u8;
            q[b] = n as u8;
            b += 1;
        }
    }
    None
}

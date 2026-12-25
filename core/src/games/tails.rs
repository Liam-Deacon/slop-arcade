//! PIGTAILS: light-cycles, but the trail is your own tail.
use crate::gfx::*;
use crate::sim::*;

const GW: i32 = 80;
const GH: i32 = 42;
const DIRS: [(i32, i32); 4] = [(0, -1), (1, 0), (0, 1), (-1, 0)];
const HOP_LEN: u8 = 4;
const HOP_CD: u8 = 150;

#[derive(Clone, Copy, Default)]
struct Rider {
    x: i32,
    y: i32,
    dir: usize,
    want: usize,
    alive: bool,
    air: u8,
    hop: bool,
    cd: u8,
}

#[derive(Clone)]
pub struct Tails {
    grid: [u8; (GW * GH) as usize],
    pigs: [Rider; 4],
    truffle: Option<(i32, i32)>,
    t: u32,
    tick: u8,
    over: u8,
}

impl Tails {
    pub fn new(c: &mut Ctx) -> Self {
        let mut pigs = [Rider::default(); 4];
        // Rotate starts every round so nobody keeps the same corner.
        for (p, r) in pigs.iter_mut().enumerate() {
            let s = (p + c.round as usize) % 4;
            (r.x, r.y, r.dir) = [(12, 10, 1), (GW - 13, GH - 11, 3), (GW - 13, 10, 3), (12, GH - 11, 1)][s];
            r.want = r.dir;
            r.alive = c.on(p);
            r.cd = 40;
        }
        Tails { grid: [0; (GW * GH) as usize], pigs, truffle: None, t: 0, tick: 0, over: 0 }
    }
    fn get(&self, x: i32, y: i32) -> u8 {
        if x < 0 || y < 0 || x >= GW || y >= GH {
            9
        } else {
            self.grid[(y * GW + x) as usize]
        }
    }
    fn alive(&self) -> u8 {
        (0..4).fold(0, |m, p| m | (self.pigs[p].alive as u8) << p)
    }

    pub fn step(&mut self, c: &mut Ctx, ins: &[In; 4]) -> bool {
        self.t += 1;
        for p in 0..4 {
            let r = &mut self.pigs[p];
            if !r.alive {
                continue;
            }
            let i = ins[p];
            for (d, (dx, dy)) in DIRS.iter().enumerate() {
                let same = d % 2 == r.dir % 2;
                if !same && ((*dx != 0 && *dx == i.dx) || (*dy != 0 && *dy == i.dy)) {
                    r.want = d;
                }
            }
            r.cd = r.cd.saturating_sub(1);
            if i.hit && r.cd == 0 && r.air == 0 {
                r.hop = true;
            }
        }
        if self.over > 0 {
            self.over -= 1;
            return self.over == 0;
        }
        self.tick += 1;
        let pace = if self.t < 700 { 3 } else { 2 };
        if self.tick < pace {
            return false;
        }
        self.tick = 0;

        let before = self.alive();
        let mut dead = 0u8;
        for p in 0..4 {
            let mut r = self.pigs[p];
            if !r.alive {
                continue;
            }
            if r.air == 0 {
                self.grid[(r.y * GW + r.x) as usize] = p as u8 + 1;
            }
            r.dir = r.want;
            if r.hop {
                r.hop = false;
                r.air = HOP_LEN + 1;
                r.cd = HOP_CD;
                c.snd(snd::HOP);
            }
            r.air = r.air.saturating_sub(1);
            r.x += DIRS[r.dir].0;
            r.y += DIRS[r.dir].1;
            self.pigs[p] = r;
        }
        // Resolve after everyone moved, so slot order gives no advantage.
        for p in 0..4 {
            let r = self.pigs[p];
            if !r.alive {
                continue;
            }
            let v = self.get(r.x, r.y);
            let clash = (0..4).any(|q| q != p && self.pigs[q].alive && self.pigs[q].air == 0 && (self.pigs[q].x, self.pigs[q].y) == (r.x, r.y));
            if v == 9 || (r.air == 0 && (v != 0 || clash)) {
                dead |= 1 << p;
            }
        }
        for p in 0..4 {
            let r = self.pigs[p];
            if dead >> p & 1 == 1 {
                self.pigs[p].alive = false;
                c.burst(r.x as f32 * 4.0, r.y as f32 * 4.0 + 14.0, TEAM[p].1, 20, 3.0);
                c.snd(snd::DIE);
                c.quake(14);
            } else if r.alive && r.air == 0 {
                if let Some((x, y)) = self.truffle {
                    if (x - r.x).abs() <= 1 && (y - r.y).abs() <= 1 {
                        self.truffle = None;
                        for v in self.grid.iter_mut().filter(|v| **v == p as u8 + 1) {
                            *v = 0;
                        }
                        c.burst(r.x as f32 * 4.0, r.y as f32 * 4.0 + 14.0, GOLD, 14, 2.4);
                        c.snd(snd::PICKUP);
                    }
                }
            }
        }
        if dead != 0 {
            c.outlast(before & !dead, dead.count_ones());
        }
        if self.truffle.is_none() && c.rng.below(110) == 0 {
            let (x, y) = (4 + c.rng.below(72) as i32, 4 + c.rng.below(34) as i32);
            if self.get(x, y) == 0 {
                self.truffle = Some((x, y));
            }
        }
        let left = self.alive().count_ones();
        if left == 0 || (left == 1 && before.count_ones() > 1) {
            self.over = 45;
        }
        false
    }

    fn reach(&self, mut x: i32, mut y: i32, d: usize, max: i32) -> i32 {
        for n in 0..max {
            x += DIRS[d].0;
            y += DIRS[d].1;
            if self.get(x, y) != 0 {
                return n;
            }
        }
        max
    }

    pub fn bot(&mut self, c: &mut Ctx, p: usize) -> u8 {
        let r = self.pigs[p];
        if !r.alive {
            return 0;
        }
        let key = |d: usize| [UP, RIGHT, DOWN, LEFT][d];
        let score = |s: &Self, d: usize| {
            let f = s.reach(r.x, r.y, d, 26);
            if f == 0 {
                return -50;
            }
            // Look sideways from a few cells along: corridors score badly.
            let n = f.min(5);
            let (x, y) = (r.x + DIRS[d].0 * n, r.y + DIRS[d].1 * n);
            let mut v = f * 2 + s.reach(x, y, (d + 1) % 4, 14).max(s.reach(x, y, (d + 3) % 4, 14)) * 2;
            if let Some((tx, ty)) = s.truffle {
                let closer = (tx - r.x) * DIRS[d].0 + (ty - r.y) * DIRS[d].1;
                if closer > 0 && (tx - r.x).abs() + (ty - r.y).abs() < 30 {
                    v += 14;
                }
            }
            v
        };
        let fwd = self.reach(r.x, r.y, r.dir, 26);
        let (a, b) = ((r.dir + 1) % 4, (r.dir + 3) % 4);
        if fwd <= 1 && r.cd == 0 && self.reach(r.x, r.y, a, 6) < 4 && self.reach(r.x, r.y, b, 6) < 4 {
            return FIRE;
        }
        if fwd > 7 && c.rng.below(26) != 0 {
            return 0;
        }
        let (sf, sa, sb) = (score(self, r.dir) + 6, score(self, a), score(self, b));
        // Bots misjudge now and then, otherwise nobody would ever beat them.
        if fwd > 1 && c.rng.below(12) == 0 {
            return 0;
        }
        if sa > sf && sa >= sb {
            key(a)
        } else if sb > sf {
            key(b)
        } else {
            0
        }
    }

    pub fn at(&self, p: usize) -> Option<(f32, f32)> {
        self.pigs[p].alive.then(|| (self.pigs[p].x as f32 * 4.0 + 2.0, self.pigs[p].y as f32 * 4.0 + 14.0))
    }
    pub fn clock(&self) -> Option<u32> {
        None
    }

    pub fn draw(&self, g: &mut Gfx, c: &Ctx) {
        g.rect(-8, HUD, W + 16, H, 0x12241C);
        for y in (HUD..H).step_by(12) {
            for x in (0..W).step_by(12) {
                g.rect(x, y, 1, 1, 0x2C5A40);
            }
        }
        g.frame(0, HUD, W, H - HUD, if self.t / 8 % 2 == 0 { 0x3E8F5E } else { 0x2C5A40 });
        for y in 0..GH {
            for x in 0..GW {
                let v = self.get(x, y);
                if v == 0 {
                    continue;
                }
                let (d, m, l) = TEAM[v as usize - 1];
                let (sx, sy) = (x * 4, y * 4 + HUD);
                g.rect(sx, sy, 4, 4, m);
                g.rect(sx, sy + 3, 4, 1, d);
                if (x + y) % 2 == 0 {
                    g.rect(sx + 1, sy + 1, 2, 1, l);
                }
            }
        }
        if let Some((x, y)) = self.truffle {
            let (x, y) = (x as f32 * 4.0 + 2.0, y as f32 * 4.0 + 14.0);
            g.disc(x, y, 6.0 + (c.frame / 8 % 2) as f32, INK);
            g.disc(x, y, 5.0, 0x7A4A22);
            g.rect(x as i32 - 2, y as i32 - 3, 2, 2, 0xD9A060);
            g.rect(x as i32 + 1, y as i32 + 1, 2, 1, GOLD);
        }
        for p in 0..4 {
            let r = self.pigs[p];
            if !r.alive {
                continue;
            }
            let pace = if self.t < 700 { 3.0 } else { 2.0 };
            let k = if c.phase == Phase::Play { self.tick as f32 / pace * 4.0 } else { 0.0 };
            let x = r.x as f32 * 4.0 + 2.0 + DIRS[r.dir].0 as f32 * k;
            let y = r.y as f32 * 4.0 + 14.0 + DIRS[r.dir].1 as f32 * k;
            let z = if r.air > 0 { 9.0 - (r.air as f32 - 2.5).abs() * 2.0 } else { 0.0 };
            if r.air > 0 {
                g.oval(x, y + 4.0, 5.0, 2.0, INK);
            }
            pig(g, x, y - 2.0 - z, p, r.dir == 3, Some(self.t * 2));
            // Hop meter.
            let w = (HOP_CD - r.cd) as i32 * 10 / HOP_CD as i32;
            g.rect(x as i32 - 5, y as i32 + 7, 10, 1, INK);
            g.rect(x as i32 - 5, y as i32 + 7, w, 1, if w == 10 { CREAM } else { GREY });
        }
    }
}

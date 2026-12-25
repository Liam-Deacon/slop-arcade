//! HAM GRENADE: crates, chains, and regret.
use crate::gfx::*;
use crate::sim::*;

const GW: usize = 19;
const GH: usize = 11;
const N: usize = GW * GH;
const T: i32 = 14;
const OX: i32 = 27;
const OY: i32 = 19;
const FUSE: u8 = 120;
const BURN: u8 = 26;
const SUDDEN: u32 = 40 * 60;

const FLOOR: u8 = 0;
const PILLAR: u8 = 1;
const CRATE: u8 = 2;

#[derive(Clone, Copy, Default)]
struct Pig {
    x: f32,
    y: f32,
    alive: bool,
    left: bool,
    moving: bool,
    walk: u8,
    range: u8,
    max: u8,
    spd: f32,
    goal: (u8, u8),
    wait: u8,
}

#[derive(Clone, Copy, Default)]
struct Ham {
    at: u8,
    fuse: u8,
    range: u8,
    who: u8,
}

#[derive(Clone)]
pub struct Grenade {
    tile: [u8; N],
    item: [u8; N],
    fire: [u8; N],
    hams: [Ham; 24],
    pigs: [Pig; 4],
    t: u32,
    shut: u8,
    over: u8,
}

fn mid(cx: usize, cy: usize) -> (f32, f32) {
    ((OX + cx as i32 * T + T / 2) as f32, (OY + cy as i32 * T + T / 2) as f32)
}

/// n-th cell of a clockwise spiral from the top-left corner.
fn spiral(n: usize) -> usize {
    let (mut x0, mut y0, mut x1, mut y1) = (0i32, 0i32, GW as i32 - 1, GH as i32 - 1);
    let mut n = n as i32;
    loop {
        let (w, h) = (x1 - x0, y1 - y0);
        if w <= 0 || h <= 0 {
            return (y0 * GW as i32 + (x0 + n).min(x1)) as usize;
        }
        let ring = 2 * (w + h);
        if n < ring {
            let (x, y) = if n < w {
                (x0 + n, y0)
            } else if n < w + h {
                (x1, y0 + n - w)
            } else if n < 2 * w + h {
                (x1 - (n - w - h), y1)
            } else {
                (x0, y1 - (n - 2 * w - h))
            };
            return (y * GW as i32 + x) as usize;
        }
        n -= ring;
        x0 += 1;
        y0 += 1;
        x1 -= 1;
        y1 -= 1;
    }
}

const STEP: [(i32, i32, u8); 4] = [(0, -1, UP), (1, 0, RIGHT), (0, 1, DOWN), (-1, 0, LEFT)];

fn hop(i: usize, dx: i32, dy: i32) -> Option<usize> {
    let (x, y) = ((i % GW) as i32 + dx, (i / GW) as i32 + dy);
    (x >= 0 && y >= 0 && x < GW as i32 && y < GH as i32).then_some(y as usize * GW + x as usize)
}

impl Grenade {
    pub fn new(c: &mut Ctx) -> Self {
        let mut tile = [FLOOR; N];
        let mut item = [0u8; N];
        for i in 0..N {
            let (x, y) = (i % GW, i / GW);
            let corner = x.min(GW - 1 - x) + y.min(GH - 1 - y) < 3;
            if x % 2 == 1 && y % 2 == 1 {
                tile[i] = PILLAR;
            } else if !corner && c.rng.below(100) < 62 {
                tile[i] = CRATE;
                let r = c.rng.below(100);
                item[i] = if r < 14 { 1 } else if r < 27 { 2 } else if r < 36 { 3 } else { 0 };
            }
        }
        let mut pigs = [Pig::default(); 4];
        for (p, h) in pigs.iter_mut().enumerate() {
            let s = (p + c.round as usize) % 4;
            let (x, y) = [(0, 0), (GW - 1, GH - 1), (GW - 1, 0), (0, GH - 1)][s];
            (h.x, h.y) = mid(x, y);
            h.goal = (x as u8, y as u8);
            h.left = x > 0;
            h.alive = c.on(p);
            h.range = 2;
            h.max = 1;
            h.spd = 1.15;
        }
        Grenade { tile, item, fire: [0; N], hams: [Ham::default(); 24], pigs, t: 0, shut: 0, over: 0 }
    }

    fn cell(&self, x: f32, y: f32) -> usize {
        let cx = ((x as i32 - OX) / T).clamp(0, GW as i32 - 1);
        let cy = ((y as i32 - OY) / T).clamp(0, GH as i32 - 1);
        cy as usize * GW + cx as usize
    }
    fn ham_at(&self, i: usize) -> bool {
        self.hams.iter().any(|h| h.fuse > 0 && h.at as usize == i)
    }
    fn solid(&self, i: Option<usize>, from: usize) -> bool {
        match i {
            None => true,
            Some(i) => self.tile[i] != FLOOR || (i != from && self.ham_at(i)),
        }
    }

    /// Lane-based movement with corner assist, so you never snag on a pillar.
    fn walk(&self, h: &mut Pig, dx: i32, dy: i32) {
        let here = self.cell(h.x, h.y);
        let (mx, my) = mid(here % GW, here / GW);
        let s = h.spd;
        let ease = |v: f32, to: f32| if (to - v).abs() <= s { to } else { v + s * (to - v).signum() };
        let go = |g: &Self, dx: i32, dy: i32, h: &mut Pig| -> bool {
            let horiz = dx != 0;
            let (pos, lane, centre) = if horiz { (h.x, h.y, mx) } else { (h.y, h.x, my) };
            let lane_mid = if horiz { my } else { mx };
            let sign = (dx + dy) as f32;
            let blocked = g.solid(hop(here, dx, dy), here);
            let off = lane - lane_mid;
            if blocked && (centre - pos) * sign <= 0.0 {
                // Flush against something: slide toward an open neighbour lane.
                if off.abs() > 1.5 {
                    let (sx, sy) = if horiz { (0, off.signum() as i32) } else { (off.signum() as i32, 0) };
                    if !g.solid(hop(here, sx, sy), here) && !g.solid(hop(here, dx + sx, dy + sy), here) {
                        let v = lane + s * off.signum();
                        if horiz { h.y = v } else { h.x = v }
                        return true;
                    }
                }
                return false;
            }
            let v = if blocked { ease(pos, centre) } else { pos + s * sign };
            let l = ease(lane, lane_mid);
            if horiz {
                (h.x, h.y) = (v, l)
            } else {
                (h.y, h.x) = (v, l)
            }
            true
        };
        let _ = (dx != 0 && go(self, dx, 0, h)) || (dy != 0 && go(self, 0, dy, h));
    }

    fn blast(&mut self, c: &mut Ctx, k: usize) {
        let h = self.hams[k];
        self.hams[k].fuse = 0;
        let at = h.at as usize;
        self.fire[at] = BURN;
        c.snd(snd::BOOM);
        c.quake(10);
        for (dx, dy, _) in STEP {
            let mut i = at;
            for _ in 0..h.range {
                let Some(n) = hop(i, dx, dy) else { break };
                if self.tile[n] == PILLAR {
                    break;
                }
                self.fire[n] = BURN;
                i = n;
                if self.tile[n] == CRATE {
                    self.tile[n] = FLOOR;
                    let (x, y) = mid(n % GW, n / GW);
                    c.burst(x, y, 0xD79A50, 6, 1.8);
                    break;
                }
                if self.item[n] > 0 {
                    self.item[n] = 0;
                    break;
                }
            }
        }
    }

    pub fn step(&mut self, c: &mut Ctx, ins: &[In; 4]) -> bool {
        self.t += 1;
        for f in self.fire.iter_mut() {
            *f = f.saturating_sub(1);
        }
        for p in 0..4 {
            let mut h = self.pigs[p];
            if !h.alive {
                continue;
            }
            let i = ins[p];
            h.moving = i.dx != 0 || i.dy != 0;
            if h.moving {
                self.walk(&mut h, i.dx, i.dy);
                h.walk = h.walk.wrapping_add(1);
                if i.dx != 0 {
                    h.left = i.dx < 0;
                }
            }
            let at = self.cell(h.x, h.y);
            if i.hit && !self.ham_at(at) {
                let mine = self.hams.iter().filter(|b| b.fuse > 0 && b.who as usize == p).count();
                if mine < h.max as usize {
                    if let Some(b) = self.hams.iter_mut().find(|b| b.fuse == 0) {
                        *b = Ham { at: at as u8, fuse: FUSE, range: h.range, who: p as u8 };
                        c.snd(snd::PLACE);
                    }
                }
            }
            if self.item[at] > 0 && self.tile[at] == FLOOR {
                match self.item[at] {
                    1 => h.range = (h.range + 1).min(8),
                    2 => h.max = (h.max + 1).min(5),
                    _ => h.spd = (h.spd + 0.2).min(1.95),
                }
                self.item[at] = 0;
                c.snd(snd::PICKUP);
                c.burst(h.x, h.y, GOLD, 6, 1.4);
            }
            self.pigs[p] = h;
        }
        for b in self.hams.iter_mut() {
            b.fuse = b.fuse.saturating_sub((b.fuse > 1) as u8);
        }
        // Keep going until the chain reaction settles.
        while let Some(k) = (0..self.hams.len()).find(|&k| {
            let b = self.hams[k];
            b.fuse == 1 || (b.fuse > 0 && self.fire[b.at as usize] > 0)
        }) {
            self.blast(c, k);
        }
        if self.t > SUDDEN && self.t % 9 == 0 && (self.shut as usize) < N {
            let i = spiral(self.shut as usize);
            self.shut += 1;
            self.tile[i] = PILLAR;
            self.item[i] = 0;
            for b in self.hams.iter_mut().filter(|b| b.at as usize == i) {
                b.fuse = 0;
            }
            c.snd(snd::BUMP);
        }
        let before = (0..4).filter(|&p| self.pigs[p].alive).count();
        let mut died = 0;
        for p in 0..4 {
            let h = self.pigs[p];
            let i = self.cell(h.x, h.y);
            if h.alive && (self.fire[i] > 4 || self.tile[i] == PILLAR) {
                self.pigs[p].alive = false;
                died += 1;
                c.snd(snd::DIE);
                c.quake(16);
                c.burst(h.x, h.y, TEAM[p].1, 22, 2.8);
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

    /// Frames until each cell burns (255 = safe), including chain reactions.
    fn danger(&self, extra: Option<Ham>) -> [u8; N] {
        let mut d = [255u8; N];
        let mut hams: [Ham; 25] = [Ham::default(); 25];
        hams[..24].copy_from_slice(&self.hams);
        if let Some(e) = extra {
            hams[24] = e;
        }
        for _ in 0..3 {
            for h in hams.iter().filter(|h| h.fuse > 0) {
                let f = h.fuse.min(d[h.at as usize]);
                d[h.at as usize] = f;
                for (dx, dy, _) in STEP {
                    let mut i = h.at as usize;
                    for _ in 0..h.range {
                        match hop(i, dx, dy) {
                            Some(n) if self.tile[n] == FLOOR => {
                                d[n] = d[n].min(f);
                                i = n;
                            }
                            _ => break,
                        }
                    }
                }
            }
        }
        if self.t + 90 > SUDDEN {
            for k in self.shut as usize..(self.shut as usize + 10).min(N) {
                let i = spiral(k);
                d[i] = d[i].min(60);
            }
        }
        d
    }

    /// Breadth-first search that respects fuse timing. Returns (distance, first step) per cell.
    fn flood(&self, from: usize, d: &[u8; N], pace: i32) -> [(u8, u8); N] {
        let mut out = [(255u8, 9u8); N];
        let mut q = [0u8; N];
        let (mut a, mut b) = (0, 1);
        q[0] = from as u8;
        out[from] = (0, 9);
        while a < b {
            let i = q[a] as usize;
            a += 1;
            for (k, (dx, dy, _)) in STEP.iter().enumerate() {
                let Some(n) = hop(i, *dx, *dy) else { continue };
                if out[n].0 != 255 || self.solid(Some(n), from) {
                    continue;
                }
                let at = (out[i].0 as i32 + 1) * pace;
                let boom = d[n] as i32;
                if (self.fire[n] as i32) > at - pace || (boom != 255 && boom < at + pace + 4 && boom + BURN as i32 > at - pace) {
                    continue;
                }
                out[n] = (out[i].0 + 1, if out[i].1 == 9 { k as u8 } else { out[i].1 });
                q[b] = n as u8;
                b += 1;
            }
        }
        out
    }

    pub fn bot(&mut self, c: &mut Ctx, p: usize) -> u8 {
        let h = self.pigs[p];
        if !h.alive {
            return 0;
        }
        let (gx, gy) = mid(h.goal.0 as usize, h.goal.1 as usize);
        let goal = h.goal.1 as usize * GW + h.goal.0 as usize;
        let here = self.cell(h.x, h.y);
        let there = (h.x - gx).abs() + (h.y - gy).abs() < 1.6;
        if !there && !self.solid(Some(goal), here) && (goal == here || self.fire[goal] == 0) {
            return if (h.x - gx).abs() > 0.8 {
                if gx > h.x { RIGHT } else { LEFT }
            } else if gy > h.y {
                DOWN
            } else {
                UP
            };
        }
        let go = |s: &mut Self, k: u8| -> u8 {
            let (dx, dy, key) = STEP[k as usize];
            if let Some(n) = hop(here, dx, dy) {
                s.pigs[p].goal = ((n % GW) as u8, (n / GW) as u8);
            }
            key
        };
        let pace = (T as f32 / h.spd) as i32 + 1;
        let d = self.danger(None);
        let f = self.flood(here, &d, pace);
        if d[here] != 255 {
            let run = (0..N).filter(|&i| f[i].0 != 255 && d[i] == 255).min_by_key(|&i| f[i].0);
            return match run {
                Some(i) if f[i].1 < 4 => go(self, f[i].1),
                _ => 0,
            };
        }
        if h.wait > 0 {
            self.pigs[p].wait -= 1;
            return 0;
        }
        let mut best = (-999i32, here);
        for i in 0..N {
            if f[i].0 == 255 || d[i] != 255 {
                continue;
            }
            let crates = STEP.iter().filter(|(x, y, _)| hop(i, *x, *y).is_some_and(|n| self.tile[n] == CRATE)).count() as i32;
            let mut v = crates * 9 - f[i].0 as i32 * 3 + c.rng.below(5) as i32;
            if self.item[i] > 0 && self.tile[i] == FLOOR {
                v += 40;
            }
            for q in 0..4 {
                if q != p && self.pigs[q].alive {
                    let e = self.cell(self.pigs[q].x, self.pigs[q].y);
                    let (ax, ay) = ((e % GW).abs_diff(i % GW), (e / GW).abs_diff(i / GW));
                    if (ax == 0 && ay <= 2) || (ay == 0 && ax <= 2) {
                        v += 16;
                    }
                    v -= (ax + ay) as i32 / 3;
                }
            }
            if v > best.0 {
                best = (v, i);
            }
        }
        if best.1 != here {
            return if f[best.1].1 < 4 { go(self, f[best.1].1) } else { 0 };
        }
        // Standing on the best spot. Only drop a ham if there is a way out.
        let mine = self.hams.iter().filter(|b| b.fuse > 0 && b.who as usize == p).count();
        if mine < h.max as usize && best.0 > 5 {
            let d2 = self.danger(Some(Ham { at: here as u8, fuse: FUSE, range: h.range, who: p as u8 }));
            let f2 = self.flood(here, &d2, pace);
            if (0..N).any(|i| f2[i].0 != 255 && d2[i] == 255) {
                return FIRE;
            }
        }
        self.pigs[p].wait = 6 + c.rng.below(14) as u8;
        0
    }

    pub fn at(&self, p: usize) -> Option<(f32, f32)> {
        self.pigs[p].alive.then(|| (self.pigs[p].x, self.pigs[p].y))
    }
    pub fn clock(&self) -> Option<u32> {
        Some(SUDDEN.saturating_sub(self.t))
    }

    pub fn draw(&self, g: &mut Gfx, c: &Ctx) {
        g.rect(-8, HUD, W + 16, H, 0x2B1C3A);
        for y in (HUD..H + 8).step_by(8) {
            for x in ((y / 8 % 2) * 8..W).step_by(16) {
                g.rect(x, y, 8, 8, 0x32224A);
            }
        }
        let (fw, fh) = (GW as i32 * T, GH as i32 * T);
        g.rect(OX - 4, OY - 4, fw + 8, fh + 8, INK);
        g.rect(OX - 3, OY - 3, fw + 6, fh + 6, 0x8E7BB0);
        for i in 0..N {
            let (cx, cy) = (i % GW, i / GW);
            let (x, y) = (OX + cx as i32 * T, OY + cy as i32 * T);
            g.rect(x, y, T, T, if (cx + cy) % 2 == 0 { 0x3F8F62 } else { 0x378258 });
            match self.tile[i] {
                PILLAR => {
                    g.rect(x, y, T, T, 0x5A5470);
                    g.rect(x + 1, y + 1, T - 2, T - 5, 0xB8B2D0);
                    g.rect(x + 1, y + 1, T - 2, 1, 0xF0ECFF);
                    g.rect(x + 3, y + 3, 2, 2, 0x7D7698);
                    g.rect(x + 9, y + 6, 2, 1, 0x7D7698);
                }
                CRATE => {
                    g.rect(x, y, T, T, 0x5E3712);
                    g.rect(x + 1, y + 1, T - 2, T - 3, 0xC98B45);
                    g.rect(x + 1, y + 4, T - 2, 1, 0x8A5522);
                    g.rect(x + 1, y + 8, T - 2, 1, 0x8A5522);
                    g.rect(x + 1, y + 1, T - 2, 1, 0xF0B870);
                    g.rect(x + 5, y + 5, 4, 3, SLOP);
                }
                _ if self.item[i] > 0 => {
                    let b = (c.frame / 12 % 2) as i32;
                    g.rect(x + 1, y + 1 - b, 12, 12, INK);
                    let (col, s) = [(RED, "R"), (0x38C6FF, "H"), (GOLD, "S")][self.item[i] as usize - 1];
                    g.rect(x + 2, y + 2 - b, 10, 10, col);
                    g.text(x + 5, y + 4 - b, s, INK);
                }
                _ => {}
            }
        }
        for h in self.hams.iter().filter(|h| h.fuse > 0) {
            let (x, y) = mid(h.at as usize % GW, h.at as usize / GW);
            let r = 4.6 + ((h.fuse as f32 * 0.22).sin()) * 0.8;
            g.oval(x, y + 5.0, 5.0, 2.0, INK);
            g.disc(x, y, r + 1.0, INK);
            g.disc(x, y, r, if h.fuse < 30 && h.fuse / 4 % 2 == 0 { CREAM } else { 0xE8707A });
            g.disc(x - 1.0, y - 1.0, r * 0.45, 0xFFC4B0);
            g.rect(x as i32 + 3, y as i32 - 7, 2, 4, CREAM);
            g.rect(x as i32 + 3, y as i32 - 9 + (c.frame / 3 % 2) as i32, 2, 2, GOLD);
        }
        for i in (0..N).filter(|&i| self.fire[i] > 0) {
            let (x, y) = (OX + (i % GW) as i32 * T, OY + (i / GW) as i32 * T);
            let k = ((BURN - self.fire[i]) / 5).min(4) as i32;
            g.rect(x + k / 2, y + k / 2, T - k, T - k, 0xFF7A1A);
            g.rect(x + 2 + k / 2, y + 2 + k / 2, (T - 4 - k).max(1), (T - 4 - k).max(1), GOLD);
            g.rect(x + 5, y + 5, 4, 4, CREAM);
        }
        for p in 0..4 {
            let h = self.pigs[p];
            if h.alive {
                g.oval(h.x, h.y + 6.0, 6.0, 2.0, 0x1F5238);
                pig(g, h.x, h.y - 1.0, p, h.left, h.moving.then_some(h.walk as u32));
            }
        }
        if self.t > SUDDEN && self.t < SUDDEN + 100 && self.t / 10 % 2 == 0 {
            g.title(160, 86, "SUDDEN SLOP", RED, 3);
        }
    }
}

//! TANKS FOR NOTHING: ricochets are nobody's friend.
use super::kit::*;
use crate::gfx::*;
use crate::sim::*;
use crate::util::dist2;

const GW: usize = 20;
const GH: usize = 10;
const T: f32 = 16.0;
const TOP: f32 = 16.0;
const LIMIT: u32 = 40 * 60;
const DIR: [(f32, f32, u8); 4] = [(0.0, -1.0, UP), (1.0, 0.0, RIGHT), (0.0, 1.0, DOWN), (-1.0, 0.0, LEFT)];

#[derive(Clone, Copy, Default)]
struct Shell {
    life: u8,
    age: u8,
    who: u8,
    x: f32,
    y: f32,
    vx: f32,
    vy: f32,
}

#[derive(Clone)]
pub struct Tanks {
    wall: [bool; GW * GH],
    hogs: [Hog; 4],
    face: [(f32, f32); 4],
    shells: [Shell; 12],
    st: Standing,
    t: u32,
}

impl Tanks {
    pub fn new(c: &mut Ctx) -> Self {
        let mut wall = [false; GW * GH];
        for _ in 0..9 {
            let (x, y) = (2 + c.rng.below(8) as usize, 1 + c.rng.below(4) as usize);
            let (w, h) = if c.rng.below(2) == 0 { (1 + c.rng.below(3) as usize, 1) } else { (1, 1 + c.rng.below(2) as usize) };
            for yy in y..(y + h).min(5) {
                for xx in x..(x + w).min(10) {
                    for (a, b) in [(xx, yy), (GW - 1 - xx, yy), (xx, GH - 1 - yy), (GW - 1 - xx, GH - 1 - yy)] {
                        wall[b * GW + a] = true;
                    }
                }
            }
        }
        // Keep the middle cross open so every corner can reach every other.
        for x in 0..GW {
            wall[4 * GW + x] = false;
            wall[5 * GW + x] = false;
        }
        for y in 0..GH {
            wall[y * GW + 1] = false;
            wall[y * GW + GW - 2] = false;
        }
        let hogs: [Hog; 4] = deal(c).map(|s| {
            let (x, y) = [(0, 0), (GW - 1, GH - 1), (GW - 1, 0), (0, GH - 1)][s];
            Hog { x: x as f32 * T + 8.0, y: y as f32 * T + 8.0 + TOP, left: x > 0, cd: 40, ..Default::default() }
        });
        let face = std::array::from_fn(|p| if hogs[p].left { (-1.0, 0.0) } else { (1.0, 0.0) });
        Tanks { wall, hogs, face, shells: Default::default(), st: Standing::new(c), t: 0 }
    }
    fn solid(&self, x: f32, y: f32) -> bool {
        let (cx, cy) = ((x / T).floor(), ((y - TOP) / T).floor());
        cx < 0.0 || cy < 0.0 || cx >= GW as f32 || cy >= GH as f32 || self.wall[cy as usize * GW + cx as usize]
    }
    fn fits(&self, x: f32, y: f32) -> bool {
        [(-6.0, -6.0), (6.0, -6.0), (-6.0, 6.0), (6.0, 6.0)].iter().all(|(a, b)| !self.solid(x + a, y + b))
    }
    fn cell(&self, p: usize) -> usize {
        let h = self.hogs[p];
        (((h.y - TOP) / T) as usize).min(GH - 1) * GW + ((h.x / T) as usize).min(GW - 1)
    }
    /// Clear straight line between two points?
    fn sees(&self, a: Hog, b: Hog) -> bool {
        let n = (dist2(a.x, a.y, b.x, b.y).sqrt() / 5.0) as i32 + 1;
        (0..=n).all(|k| {
            let t = k as f32 / n as f32;
            !self.solid(a.x + (b.x - a.x) * t, a.y + (b.y - a.y) * t)
        })
    }

    pub fn step(&mut self, c: &mut Ctx, ins: &[In; 4]) -> bool {
        self.t += 1;
        for p in 0..4 {
            if !self.st.has(p) {
                continue;
            }
            let i = ins[p];
            let mut h = self.hogs[p];
            h.tick();
            h.face(&i);
            if h.moving {
                let (dx, dy) = unit(&i);
                self.face[p] = (dx, dy);
                if self.fits(h.x + dx * 1.1, h.y) {
                    h.x += dx * 1.1;
                } else if i.dy == 0 {
                    // Nudge toward the lane centre so doorways are forgiving.
                    let mid = ((h.y - TOP) / T).floor() * T + 8.0 + TOP;
                    h.y += (mid - h.y).clamp(-0.8, 0.8);
                }
                if self.fits(h.x, h.y + dy * 1.1) {
                    h.y += dy * 1.1;
                } else if i.dx == 0 {
                    let mid = (h.x / T).floor() * T + 8.0;
                    h.x += (mid - h.x).clamp(-0.8, 0.8);
                }
            }
            if i.hit && h.cd == 0 && self.shells.iter().filter(|s| s.life > 0 && s.who as usize == p).count() < 3 {
                let (fx, fy) = self.face[p];
                let (x, y) = (h.x + fx * 8.0, h.y + fy * 8.0);
                if !self.solid(x, y) {
                    if let Some(s) = self.shells.iter_mut().find(|s| s.life == 0) {
                        *s = Shell { life: 3, age: 0, who: p as u8, x, y, vx: fx * 2.5, vy: fy * 2.5 };
                        h.cd = 34;
                        c.snd(snd::THROW);
                    }
                }
            }
            self.hogs[p] = h;
        }
        let mut died = 0;
        for k in 0..self.shells.len() {
            let mut s = self.shells[k];
            if s.life == 0 {
                continue;
            }
            s.age = s.age.saturating_add(1);
            let mut knock = false;
            if self.solid(s.x + s.vx, s.y) {
                s.vx = -s.vx;
                knock = true;
            }
            if self.solid(s.x, s.y + s.vy) {
                s.vy = -s.vy;
                knock = true;
            }
            if knock {
                s.life -= 1;
                c.snd(snd::BOUNCE);
                c.burst(s.x, s.y, CREAM, 3, 1.0);
            }
            s.x += s.vx;
            s.y += s.vy;
            for p in 0..4 {
                if s.life > 0 && self.st.has(p) && died >> p & 1 == 0 && (s.who as usize != p || s.age > 14) && self.hogs[p].d2(s.x, s.y) < 60.0 {
                    died |= 1 << p;
                    s.life = 0;
                    c.snd(snd::BOOM);
                    splat(c, self.hogs[p].x, self.hogs[p].y, p);
                }
            }
            self.shells[k] = s;
        }
        // Stalemates end in a draw for whoever is left.
        self.st.settle(c, died) || self.t >= LIMIT
    }

    pub fn bot(&mut self, c: &mut Ctx, p: usize) -> u8 {
        if !self.st.has(p) {
            return 0;
        }
        let h = self.hogs[p];
        for s in self.shells.iter().filter(|s| s.life > 0) {
            let (rx, ry) = (h.x - s.x, h.y - s.y);
            let ahead = (rx * s.vx + ry * s.vy) / 2.5;
            let side = (rx * s.vy - ry * s.vx) / 2.5;
            if ahead > 0.0 && ahead < 60.0 && side.abs() < 10.0 && (s.who as usize != p || s.age > 14) && c.rng.below(4) != 0 {
                let k = if side >= 0.0 { 1.0 } else { -1.0 };
                return super::steer(s.vy * k, -s.vx * k);
            }
        }
        let foe = (0..4).filter(|&q| q != p && self.st.has(q)).min_by(|&a, &b| h.d2(self.hogs[a].x, self.hogs[a].y).total_cmp(&h.d2(self.hogs[b].x, self.hogs[b].y)));
        let Some(q) = foe else { return 0 };
        let e = self.hogs[q];
        let (dx, dy) = (e.x - h.x, e.y - h.y);
        let d = (dx * dx + dy * dy).sqrt().max(1.0);
        if self.sees(h, e) {
            // Eight-way guns: shoot when the line is close enough to one of them.
            let key = super::steer(dx, dy);
            let (kx, ky) = ((key & RIGHT != 0) as i32 as f32 - (key & LEFT != 0) as i32 as f32, (key & DOWN != 0) as i32 as f32 - (key & UP != 0) as i32 as f32);
            let l = (kx * kx + ky * ky).sqrt();
            if (dx * kx + dy * ky) / (d * l) > 0.985 {
                if h.cd == 0 && c.rng.below(14) == 0 {
                    return key | FIRE;
                }
                return if d < 50.0 { 0 } else { key };
            }
            let line = if dx.abs() < dy.abs() { super::steer(dx, 0.0) } else { super::steer(0.0, dy) };
            return line;
        }
        match path(GW, GH, self.cell(p), self.cell(q), |i| self.wall[i]) {
            Some(k) => {
                // Stay in lane while cornering.
                let (mx, my) = ((h.x / T).floor() * T + 8.0, ((h.y - TOP) / T).floor() * T + 8.0 + TOP);
                let fix = if k % 2 == 0 && (h.x - mx).abs() > 1.6 { super::steer(mx - h.x, 0.0) } else if k % 2 == 1 && (h.y - my).abs() > 1.6 { super::steer(0.0, my - h.y) } else { DIR[k].2 };
                fix | if h.cd == 0 && c.rng.below(150) == 0 { FIRE } else { 0 }
            }
            None => 0,
        }
    }

    pub fn at(&self, p: usize) -> Option<(f32, f32)> {
        self.st.has(p).then(|| (self.hogs[p].x, self.hogs[p].y))
    }
    pub fn clock(&self) -> Option<u32> {
        Some(LIMIT - self.t.min(LIMIT))
    }
    pub fn draw(&self, g: &mut Gfx, _c: &Ctx) {
        tiles(g, 16, 0xD9B26A, 0xD0A860);
        for i in 0..GW * GH {
            if !self.wall[i] {
                continue;
            }
            let (x, y) = ((i % GW) as i32 * 16, (i / GW) as i32 * 16 + TOP as i32);
            g.rect(x, y, 16, 16, 0x6A4A26);
            g.rect(x, y - 3, 16, 14, 0xA9793E);
            g.rect(x, y - 3, 16, 2, 0xE0B070);
            g.rect(x + 3, y + 2, 4, 2, 0x8A5F2E);
            g.rect(x + 9, y + 6, 4, 2, 0x8A5F2E);
        }
        for s in self.shells.iter().filter(|s| s.life > 0) {
            g.disc(s.x, s.y, 3.4, INK);
            g.disc(s.x, s.y, 2.4, TEAM[s.who as usize].2);
        }
        for p in (0..4).filter(|&p| self.st.has(p)) {
            let (h, (fx, fy)) = (self.hogs[p], self.face[p]);
            let (d, m, _) = TEAM[p];
            let (x, y) = (h.x as i32, h.y as i32);
            let roll = if h.moving { (self.t / 3 % 2) as i32 } else { 0 };
            g.rect(x - 8, y - 6, 16, 13, INK);
            for k in 0..4 {
                g.rect(x - 7, y - 5 + k * 3 + roll, 3, 2, GREY);
                g.rect(x + 4, y - 5 + k * 3 + roll, 3, 2, GREY);
            }
            g.rect(x - 4, y - 5, 8, 11, d);
            for k in 3..11 {
                g.disc(h.x + fx * k as f32, h.y + fy * k as f32, 2.2, INK);
            }
            for k in 3..11 {
                g.disc(h.x + fx * k as f32, h.y + fy * k as f32, 1.3, m);
            }
            head(g, x - 6, y - 10, p);
        }
    }
}

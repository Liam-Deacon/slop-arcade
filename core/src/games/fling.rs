//! SWINE FLUNG: dodgeball without the team spirit.
use super::kit::*;
use super::steer;
use crate::gfx::*;
use crate::sim::*;

const LIMIT: u32 = 35 * 60;

#[derive(Clone, Copy, Default)]
struct Orb {
    x: f32,
    y: f32,
    vx: f32,
    vy: f32,
    /// Slot + 1 while carried or live, 0 when free.
    held: u8,
    live: u8,
}

#[derive(Clone)]
pub struct Fling {
    hogs: [Hog; 4],
    face: [(f32, f32); 4],
    orbs: [Orb; 5],
    st: Standing,
    t: u32,
}

impl Fling {
    pub fn new(c: &mut Ctx) -> Self {
        let mut orbs = [Orb::default(); 5];
        for (i, o) in orbs.iter_mut().enumerate() {
            (o.x, o.y) = [(160.0, 96.0), (110.0, 60.0), (210.0, 132.0), (210.0, 60.0), (110.0, 132.0)][i];
        }
        let hogs = ring(c, 160.0, 96.0, 135.0, 62.0);
        let face = std::array::from_fn(|p| if hogs[p].left { (-1.0, 0.0) } else { (1.0, 0.0) });
        Fling { hogs, face, orbs, st: Standing::new(c), t: 0 }
    }
    fn mine(&self, p: usize) -> Option<usize> {
        self.orbs.iter().position(|o| o.held as usize == p + 1)
    }

    pub fn step(&mut self, c: &mut Ctx, ins: &[In; 4]) -> bool {
        self.t += 1;
        for p in 0..4 {
            if !self.st.has(p) {
                continue;
            }
            let i = ins[p];
            let got = self.mine(p);
            let mut h = self.hogs[p];
            h.tick();
            h.stroll(&i, if got.is_some() { 1.3 } else { 1.6 });
            h.keep_in(8.0, 22.0, 312.0, 171.0);
            if h.moving {
                self.face[p] = unit(&i);
            }
            let (fx, fy) = self.face[p];
            if let Some(k) = got {
                let o = &mut self.orbs[k];
                (o.x, o.y) = (h.x + fx * 6.0, h.y - 4.0 + fy * 6.0);
                if i.hit && h.cd == 0 {
                    *o = Orb { x: h.x + fx * 10.0, y: h.y + fy * 10.0, vx: fx * 4.4, vy: fy * 4.4, held: 0, live: p as u8 + 1 };
                    h.cd = 20;
                    c.snd(snd::THROW);
                }
            } else if h.cd == 0 {
                if let Some(o) = self.orbs.iter_mut().find(|o| o.held == 0 && o.live == 0 && h.d2(o.x, o.y) < 130.0) {
                    o.held = p as u8 + 1;
                    h.cd = 14;
                    c.snd(snd::PLACE);
                }
            }
            self.hogs[p] = h;
        }
        let mut died = 0;
        for k in 0..self.orbs.len() {
            let mut o = self.orbs[k];
            if o.held > 0 {
                continue;
            }
            o.x += o.vx;
            o.y += o.vy;
            o.vx *= 0.978;
            o.vy *= 0.978;
            if o.x < 5.0 || o.x > 315.0 {
                o.x = o.x.clamp(5.0, 315.0);
                o.vx = -o.vx * 0.7;
                c.snd(snd::BOUNCE);
            }
            if o.y < 18.0 || o.y > 174.0 {
                o.y = o.y.clamp(18.0, 174.0);
                o.vy = -o.vy * 0.7;
                c.snd(snd::BOUNCE);
            }
            if o.vx * o.vx + o.vy * o.vy < 2.6 {
                o.live = 0;
            }
            if o.live > 0 {
                for p in 0..4 {
                    let h = self.hogs[p];
                    if self.st.has(p) && died >> p & 1 == 0 && o.live as usize != p + 1 && h.d2(o.x, o.y) < 100.0 {
                        died |= 1 << p;
                        splat(c, h.x, h.y, p);
                        c.snd(snd::HIT);
                        (o.vx, o.vy, o.live) = (-o.vx * 0.3, -o.vy * 0.3, 0);
                    }
                }
            }
            self.orbs[k] = o;
        }
        for p in (0..4).filter(|p| died >> p & 1 == 1) {
            if let Some(k) = self.mine(p) {
                self.orbs[k].held = 0;
                (self.orbs[k].vx, self.orbs[k].vy) = (0.0, 0.0);
            }
        }
        self.st.settle(c, died) || self.t >= LIMIT
    }

    pub fn bot(&mut self, c: &mut Ctx, p: usize) -> u8 {
        if !self.st.has(p) {
            return 0;
        }
        let h = self.hogs[p];
        for o in self.orbs.iter().filter(|o| o.live > 0 && o.live as usize != p + 1) {
            let v = (o.vx * o.vx + o.vy * o.vy).sqrt();
            let (rx, ry) = (h.x - o.x, h.y - o.y);
            let (ahead, side) = ((rx * o.vx + ry * o.vy) / v, (rx * o.vy - ry * o.vx) / v);
            if ahead > 0.0 && ahead < 90.0 && side.abs() < 13.0 && (self.t / 8 + p as u32 * 3) % 5 < 3 {
                let k = if side >= 0.0 { 1.0 } else { -1.0 };
                return steer(o.vy * k, -o.vx * k);
            }
        }
        let foe = (0..4).filter(|&q| q != p && self.st.has(q)).min_by(|&a, &b| h.d2(self.hogs[a].x, self.hogs[a].y).total_cmp(&h.d2(self.hogs[b].x, self.hogs[b].y)));
        let Some(q) = foe else { return 0 };
        let e = self.hogs[q];
        if self.mine(p).is_none() {
            let near = self.orbs.iter().filter(|o| o.held == 0 && o.live == 0).min_by(|a, b| h.d2(a.x, a.y).total_cmp(&h.d2(b.x, b.y)));
            return match near {
                Some(o) => steer(o.x - h.x, o.y - h.y),
                None => steer(h.x - e.x + (160.0 - h.x) * 0.5, h.y - e.y + (96.0 - h.y) * 0.5),
            };
        }
        let (dx, dy) = (e.x - h.x, e.y - h.y);
        let d = (dx * dx + dy * dy).sqrt().max(1.0);
        let (fx, fy) = self.face[p];
        if d < 130.0 && (dx * fx + dy * fy) / d > 0.975 && h.cd == 0 && c.rng.below(10) == 0 {
            return FIRE;
        }
        steer(dx, dy)
    }

    pub fn at(&self, p: usize) -> Option<(f32, f32)> {
        self.st.has(p).then(|| (self.hogs[p].x, self.hogs[p].y))
    }
    pub fn clock(&self) -> Option<u32> {
        Some(LIMIT - self.t.min(LIMIT))
    }
    pub fn draw(&self, g: &mut Gfx, c: &Ctx) {
        g.rect(-8, HUD, W + 16, H, 0xC98B54);
        for y in 0..14 {
            g.rect(-8, HUD + y * 12, W + 16, 1, 0xA9703E);
            for x in 0..8 {
                g.rect(x * 44 + (y % 2) * 22, HUD + y * 12, 1, 12, 0xA9703E);
            }
        }
        g.frame(3, 16, 314, 160, CREAM);
        g.rect(159, 16, 2, 160, CREAM);
        g.disc(160.0, 96.0, 20.0, CREAM);
        g.disc(160.0, 96.0, 18.0, 0xD9A066);
        let orb = |g: &mut Gfx, o: &Orb| {
            if o.live > 0 {
                for k in 1..4 {
                    g.disc(o.x - o.vx * k as f32, o.y - o.vy * k as f32, 4.0 - k as f32 * 0.7, TEAM[o.live as usize - 1].2);
                }
            }
            g.disc(o.x, o.y, 5.2, INK);
            g.disc(o.x, o.y, 4.2, RED);
            g.rect(o.x as i32 - 2, o.y as i32 - 3, 2, 2, 0xFFC0C8);
        };
        self.orbs.iter().filter(|o| o.held == 0).for_each(|o| orb(g, o));
        for p in (0..4).filter(|&p| self.st.has(p)) {
            self.hogs[p].draw(g, c, p, 0.0);
            if let Some(k) = self.mine(p) {
                orb(g, &self.orbs[k]);
            }
        }
    }
}

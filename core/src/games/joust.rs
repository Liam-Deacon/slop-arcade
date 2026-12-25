//! HOG JOUST: height is the only argument that matters.
use super::kit::*;
use crate::gfx::*;
use crate::sim::*;

const TIME: u32 = 55 * 60;
/// x, y, width.
const LEDGE: [(f32, f32, f32); 7] = [(0.0, 172.0, 320.0), (0.0, 74.0, 62.0), (258.0, 74.0, 62.0), (112.0, 58.0, 96.0), (56.0, 122.0, 70.0), (194.0, 122.0, 70.0), (136.0, 98.0, 48.0)];

#[derive(Clone)]
pub struct Joust {
    hogs: [Hog; 4],
    ground: [bool; 4],
    down: [u8; 4],
    left: u32,
}

impl Joust {
    pub fn new(c: &mut Ctx) -> Self {
        let hogs = deal(c).map(|p| Hog { x: [30.0, 290.0, 130.0, 190.0][p], y: [67.0, 67.0, 51.0, 51.0][p], left: p % 2 == 1, stun: 60, ..Default::default() });
        Joust { hogs, ground: [true; 4], down: [0; 4], left: TIME }
    }

    pub fn step(&mut self, c: &mut Ctx, ins: &[In; 4]) -> bool {
        self.left -= 1;
        for p in 0..4 {
            if !c.on(p) {
                continue;
            }
            let mut h = self.hogs[p];
            h.tick();
            if self.down[p] > 0 {
                self.down[p] -= 1;
                if self.down[p] == 0 {
                    let k = 1 + c.rng.below(6) as usize;
                    h = Hog { x: LEDGE[k].0 + LEDGE[k].2 / 2.0, y: LEDGE[k].1 - 7.0, stun: 80, think: 0, ..Default::default() };
                }
                self.hogs[p] = h;
                continue;
            }
            let i = ins[p];
            h.face(&i);
            let push = if self.ground[p] { 0.22 } else { 0.12 };
            h.vx = (h.vx + i.dx as f32 * push).clamp(-2.6, 2.6) * if self.ground[p] && i.dx == 0 { 0.8 } else { 0.985 };
            if i.hit {
                h.vy = (h.vy - 1.75).max(-2.7);
                h.dash = 7;
                c.snd(snd::THROW);
            }
            h.vy = (h.vy + 0.095).min(3.0);
            h.x = (h.x + h.vx).rem_euclid(320.0);
            let was = h.y;
            h.y += h.vy;
            if h.y < HUD as f32 + 8.0 {
                h.y = HUD as f32 + 8.0;
                h.vy = h.vy.abs() * 0.5;
            }
            self.ground[p] = false;
            for (x, y, w) in LEDGE {
                if h.x < x - 4.0 || h.x > x + w + 4.0 {
                    continue;
                }
                if h.vy >= 0.0 && was <= y - 6.9 && h.y >= y - 7.0 {
                    h.y = y - 7.0;
                    h.vy = 0.0;
                    self.ground[p] = true;
                } else if h.vy < 0.0 && was >= y + 11.0 && h.y < y + 11.0 {
                    h.y = y + 11.0;
                    h.vy = 0.8;
                    c.snd(snd::BUMP);
                }
            }
            self.hogs[p] = h;
        }
        for a in 0..4 {
            for b in a + 1..4 {
                if !c.on(a) || !c.on(b) || self.down[a] > 0 || self.down[b] > 0 {
                    continue;
                }
                let (p, q) = (self.hogs[a], self.hogs[b]);
                if (p.x - q.x).abs() > 12.0 || (p.y - q.y).abs() > 11.0 {
                    continue;
                }
                let gap = q.y - p.y;
                if gap.abs() < 3.0 || p.stun > 0 || q.stun > 0 {
                    // Lances meet: bounce off.
                    let s = if p.x < q.x { -1.0 } else { 1.0 };
                    (self.hogs[a].vx, self.hogs[b].vx) = (s * 2.0, -s * 2.0);
                    self.hogs[a].x += s * 2.0;
                    self.hogs[b].x -= s * 2.0;
                    c.snd(snd::BUMP);
                } else {
                    let (w, l) = if gap > 0.0 { (a, b) } else { (b, a) };
                    c.score[w] += 1;
                    self.hogs[w].vy = -2.2;
                    splat(c, self.hogs[l].x, self.hogs[l].y, l);
                    self.down[l] = 60;
                }
            }
        }
        beep(c, self.left);
        self.left == 0
    }

    pub fn bot(&mut self, c: &mut Ctx, p: usize) -> u8 {
        let h = self.hogs[p];
        if self.down[p] > 0 {
            return 0;
        }
        let gap = |q: usize| ((self.hogs[q].x - h.x + 160.0).rem_euclid(320.0) - 160.0, self.hogs[q].y - h.y);
        let foe = (0..4).filter(|&q| q != p && c.on(q) && self.down[q] == 0).min_by(|&a, &b| {
            let k = |q: usize| gap(q).0.abs() + gap(q).1.abs() * 1.3;
            k(a).total_cmp(&k(b))
        });
        let Some(q) = foe else { return if h.vy > 0.8 { FIRE } else { 0 } };
        let (dx, dy) = gap(q);
        let flap = c.rng.below(6) == 0;
        // Below them and close: get out. Otherwise climb above, then drop in.
        let flee = dy < 2.0 && dx.abs() < 40.0;
        let side = if (dx > 0.0) != flee { RIGHT } else { LEFT };
        let climb = dy < 14.0 || h.y > 160.0;
        side | if climb && flap && h.vy > -1.6 { FIRE } else { 0 }
    }

    pub fn at(&self, p: usize) -> Option<(f32, f32)> {
        (self.down[p] == 0).then(|| (self.hogs[p].x, self.hogs[p].y))
    }
    pub fn clock(&self) -> Option<u32> {
        Some(self.left)
    }
    pub fn draw(&self, g: &mut Gfx, c: &Ctx) {
        for y in HUD..H {
            g.rect(-8, y, W + 16, 1, mix(0x40204E, 0xE8705A, (y - HUD) as f32 / 190.0));
        }
        g.disc(236.0, 60.0, 22.0, 0xF6B26A);
        for k in 0..12 {
            let x = k * 30;
            g.rect(x, 150 - k * 47 % 26, 22, 40, 0x5A2A50);
            for j in 0..3 {
                g.rect(x + j * 8, 146 - k * 47 % 26, 5, 4, 0x5A2A50);
            }
        }
        for (x, y, w) in LEDGE {
            let (x, y, w) = (x as i32, y as i32, w as i32);
            g.rect(x, y, w, 8, INK);
            g.rect(x, y, w, 6, 0x8E7BB0);
            g.rect(x, y, w, 2, 0xD8CCF0);
            for k in 0..w / 12 {
                g.rect(x + k * 12, y + 2, 1, 4, 0x5E4C80);
            }
        }
        for p in (0..4).filter(|&p| c.on(p) && self.down[p] == 0) {
            let h = self.hogs[p];
            if h.stun > 0 && c.frame / 4 % 2 == 0 {
                continue;
            }
            let s = if h.left { -1 } else { 1 };
            let (x, y) = (h.x as i32, h.y as i32);
            pig(g, h.x, h.y, p, h.left, (self.ground[p] && h.vx.abs() > 0.3).then_some(h.walk as u32));
            g.rect(if s > 0 { x + 3 } else { x - 14 }, y + 1, 12, 2, INK);
            g.rect(if s > 0 { x + 3 } else { x - 14 }, y + 1, 12, 1, 0xE8E8F4);
            let up = h.dash > 0;
            g.rect(x - s * 3 - 3, y - if up { 9 } else { 1 }, 7, 6, INK);
            g.rect(x - s * 3 - 2, y - if up { 8 } else { 0 }, 5, 4, CREAM);
        }
    }
}

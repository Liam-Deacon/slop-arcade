//! HOG THE SPOT: king of a very small hill.
use super::kit::*;
use super::steer;
use crate::gfx::*;
use crate::sim::*;
use crate::util::dist2;

const TIME: u32 = 45 * 60;
const MOVE: u32 = 7 * 60;

#[derive(Clone)]
pub struct Spot {
    hogs: [Hog; 4],
    x: f32,
    y: f32,
    nx: f32,
    ny: f32,
    king: u8,
    left: u32,
}

impl Spot {
    pub fn new(c: &mut Ctx) -> Self {
        Spot { hogs: ring(c, 160.0, 96.0, 120.0, 62.0), x: 160.0, y: 96.0, nx: 160.0, ny: 96.0, king: 0, left: TIME }
    }

    pub fn step(&mut self, c: &mut Ctx, ins: &[In; 4]) -> bool {
        self.left -= 1;
        beep(c, self.left);
        let t = TIME - self.left;
        if t % MOVE == 0 {
            (self.nx, self.ny) = (c.rng.span(50.0, 270.0), c.rng.span(50.0, 142.0));
            c.snd(snd::ROUND);
        }
        let d = dist2(self.x, self.y, self.nx, self.ny).sqrt();
        if d > 1.0 {
            self.x += (self.nx - self.x) / d;
            self.y += (self.ny - self.y) / d;
        }
        for p in c.seats() {
            let h = &mut self.hogs[p];
            h.tick();
            h.charge(c, &ins[p], 4.4, 60);
            h.slide(&ins[p], 0.24, 0.88);
            h.keep_in(8.0, 22.0, 312.0, 171.0);
        }
        jostle(c, &mut self.hogs, c.active, 6.5);
        let r2 = 26.0 * 26.0;
        self.king = (0..4)
            .filter(|&p| c.on(p) && self.hogs[p].d2(self.x, self.y) < r2)
            .min_by(|&a, &b| self.hogs[a].d2(self.x, self.y).total_cmp(&self.hogs[b].d2(self.x, self.y)))
            .map_or(0, |p| p as u8 + 1);
        if self.king > 0 && t % 20 == 0 {
            let p = self.king as usize - 1;
            c.score[p] += 1;
            c.burst(self.x, self.y - 6.0, TEAM[p].1, 2, 1.2);
        }
        self.left == 0
    }

    pub fn bot(&mut self, c: &mut Ctx, p: usize) -> u8 {
        let h = self.hogs[p];
        let (dx, dy) = (self.x - h.x, self.y - h.y);
        let d = (dx * dx + dy * dy).sqrt();
        let rival = c.seats().filter(|&q| q != p).map(|q| self.hogs[q]).filter(|e| {
            let (ex, ey) = (e.x - h.x, e.y - h.y);
            ex * ex + ey * ey < 900.0 && (ex * dx + ey * dy > 0.0 || d < 14.0)
        }).min_by(|a, b| h.d2(a.x, a.y).total_cmp(&h.d2(b.x, b.y)));
        if let Some(e) = rival {
            if h.cd == 0 && c.rng.below(16) == 0 {
                return steer(e.x - h.x, e.y - h.y) | FIRE;
            }
        }
        if d < 5.0 { 0 } else { steer(dx, dy) }
    }

    pub fn at(&self, p: usize) -> Option<(f32, f32)> {
        Some((self.hogs[p].x, self.hogs[p].y))
    }
    pub fn clock(&self) -> Option<u32> {
        Some(self.left)
    }
    pub fn draw(&self, g: &mut Gfx, c: &Ctx) {
        tiles(g, 16, 0x5A4A86, 0x524280);
        let col = if self.king > 0 { TEAM[self.king as usize - 1].1 } else { CREAM };
        let pulse = (c.frame as f32 * 0.12).sin() * 1.5;
        g.disc(self.x, self.y + 4.0, 29.0 + pulse, INK);
        g.disc(self.x, self.y + 4.0, 27.0 + pulse, col);
        g.disc(self.x, self.y + 4.0, 23.0, 0x3A2A60);
        g.disc(self.x, self.y + 4.0, 14.0, mix(col, 0x3A2A60, 0.5));
        g.disc(self.x, self.y + 4.0, 5.0, col);
        for p in c.seats() {
            let h = self.hogs[p];
            h.draw(g, c, p, 0.0);
            h.meter(g, 60);
            if self.king as usize == p + 1 {
                let (x, y) = (h.x as i32, h.y as i32 - 13);
                g.rect(x - 5, y, 11, 5, INK);
                g.rect(x - 4, y + 2, 9, 2, GOLD);
                for k in [-4, 0, 4] {
                    g.rect(x + k, y, 1, 3, GOLD);
                }
            }
        }
    }
}

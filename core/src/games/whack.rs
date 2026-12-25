//! WHACK-A-BOT: manual moderation.
use super::kit::*;
use super::steer;
use crate::gfx::*;
use crate::sim::*;
use crate::util::dist2;

const TIME: u32 = 45 * 60;
const N: usize = 15;

#[derive(Clone, Copy, Default)]
struct Hole {
    /// 0 empty, 1 bot, 2 gold bot, 3 bomb.
    kind: u8,
    t: u8,
}

#[derive(Clone)]
pub struct Whack {
    hogs: [Hog; 4],
    face: [(f32, f32); 4],
    holes: [Hole; N],
    left: u32,
}

fn spot(i: usize) -> (f32, f32) {
    (40.0 + (i % 5) as f32 * 60.0, 52.0 + (i / 5) as f32 * 48.0)
}

impl Whack {
    pub fn new(c: &mut Ctx) -> Self {
        Whack { hogs: ring(c, 160.0, 98.0, 90.0, 48.0), face: [(0.0, 1.0); 4], holes: Default::default(), left: TIME }
    }

    pub fn step(&mut self, c: &mut Ctx, ins: &[In; 4]) -> bool {
        self.left -= 1;
        beep(c, self.left);
        let t = TIME - self.left;
        if t % (30 - t / 180).max(13) == 0 {
            let i = c.rng.below(N as u32) as usize;
            if self.holes[i].kind == 0 {
                let r = c.rng.below(16);
                self.holes[i] = Hole { kind: if r < 10 { 1 } else if r < 12 { 2 } else { 3 }, t: if r < 10 { 130 } else { 95 } };
            }
        }
        for h in self.holes.iter_mut().filter(|h| h.kind > 0) {
            h.t -= 1;
            if h.t == 0 {
                h.kind = 0;
            }
        }
        // Take turns going first, so simultaneous bonks are not decided by seat.
        for k in 0..4 {
            let p = (k + t as usize) % 4;
            if !c.on(p) {
                continue;
            }
            let i = ins[p];
            let mut h = self.hogs[p];
            h.tick();
            if h.stun > 0 {
                self.hogs[p] = h;
                continue;
            }
            h.stroll(&i, 1.6);
            h.keep_in(8.0, 24.0, 312.0, 171.0);
            if h.moving {
                self.face[p] = unit(&i);
            }
            self.hogs[p] = h;
            if !i.hit || h.cd > 0 {
                continue;
            }
            self.hogs[p].cd = 24;
            self.hogs[p].dash = 9;
            let (x, y) = (h.x + self.face[p].0 * 9.0, h.y + self.face[p].1 * 9.0);
            let near = (0..N).filter(|&j| self.holes[j].kind > 0).map(|j| (dist2(spot(j).0, spot(j).1, x, y), j)).filter(|d| d.0 < 256.0).min_by(|a, b| a.0.total_cmp(&b.0));
            if let Some((_, j)) = near {
                let (hx, hy) = spot(j);
                match self.holes[j].kind {
                    3 => {
                        c.score[p] = (c.score[p] - 3).max(0);
                        self.hogs[p].stun = 70;
                        c.snd(snd::BOOM);
                        c.quake(16);
                        c.burst(hx, hy, RED, 24, 3.0);
                    }
                    n => {
                        c.score[p] += if n == 2 { 3 } else { 1 };
                        c.snd(snd::KILL);
                        c.burst(hx, hy, if n == 2 { GOLD } else { 0x9AD8F0 }, 12, 2.2);
                    }
                }
                self.holes[j].kind = 0;
            } else {
                c.snd(snd::THROW);
            }
            for q in c.seats().filter(|&q| q != p) {
                if self.hogs[q].stun == 0 && self.hogs[q].d2(x, y) < 110.0 {
                    self.hogs[q].stun = 45;
                    c.snd(snd::OINK);
                    c.burst(self.hogs[q].x, self.hogs[q].y - 6.0, GOLD, 8, 1.6);
                }
            }
        }
        self.left == 0
    }

    pub fn bot(&mut self, c: &mut Ctx, p: usize) -> u8 {
        let h = self.hogs[p];
        self.hogs[p].think = h.think.saturating_sub(1);
        let seen = |j: &usize| matches!(self.holes[*j].kind, 1 | 2) && self.holes[*j].t < 118;
        let near = (0..N).filter(seen).min_by(|&a, &b| {
            let k = |j: usize| h.d2(spot(j).0, spot(j).1).sqrt() - if self.holes[j].kind == 2 { 60.0 } else { 0.0 };
            k(a).total_cmp(&k(b))
        });
        let Some(j) = near else { return if h.d2(160.0, 98.0) > 2500.0 { steer(160.0 - h.x, 98.0 - h.y) } else { 0 } };
        let (x, y) = spot(j);
        let (fx, fy) = self.face[p];
        if dist2(h.x + fx * 9.0, h.y + fy * 9.0, x, y) < 150.0 {
            if h.think == 0 {
                self.hogs[p].think = 10 + c.rng.below(22) as u8;
                return FIRE;
            }
            return 0;
        }
        if h.think == 0 {
            self.hogs[p].think = 6;
        }
        steer(x - h.x, y - h.y)
    }

    pub fn at(&self, p: usize) -> Option<(f32, f32)> {
        Some((self.hogs[p].x, self.hogs[p].y))
    }
    pub fn clock(&self) -> Option<u32> {
        Some(self.left)
    }
    pub fn draw(&self, g: &mut Gfx, c: &Ctx) {
        tiles(g, 20, 0x9A6A3A, 0x926334);
        for j in 0..N {
            let (x, y) = spot(j);
            let (ix, iy) = (x as i32, y as i32);
            g.oval(x, y + 5.0, 15.0, 7.0, 0x6A4422);
            g.oval(x, y + 5.0, 12.0, 5.0, INK);
            let h = self.holes[j];
            if h.kind == 0 {
                continue;
            }
            let rise = (h.t as i32).min(8);
            if h.kind == 3 {
                g.disc(x, y + 8.0 - rise as f32, 8.0, 0x2A2A38);
                g.disc(x - 2.0, y + 5.0 - rise as f32, 2.0, 0x8A8AA0);
                g.rect(ix, iy - rise - 4, 1, 5, CREAM);
                g.rect(ix - 1, iy - rise - 6, 3, 3, if c.frame / 4 % 2 == 0 { GOLD } else { RED });
            } else {
                let col = if h.kind == 2 { GOLD } else { 0x9AD8F0 };
                let top = iy + 6 - rise * 2;
                g.rect(ix - 8, top - 1, 17, 6 + rise * 2, INK);
                g.rect(ix - 7, top, 15, 4 + rise * 2, col);
                g.rect(ix - 5, top + 3, 11, 6, INK);
                let on = (c.frame / 12 + j as u32) % 5 != 0;
                if on {
                    g.rect(ix - 3, top + 4, 2, 3, SLOP);
                    g.rect(ix + 2, top + 4, 2, 3, SLOP);
                }
                g.rect(ix, top - 4, 1, 4, INK);
                g.rect(ix - 1, top - 6, 3, 3, RED);
            }
        }
        for p in c.seats() {
            let h = self.hogs[p];
            h.draw(g, c, p, 0.0);
            let (fx, fy) = self.face[p];
            let r = if h.dash > 0 { 11.0 } else { 6.0 };
            let (x, y) = (h.x + fx * r, h.y + fy * r - if h.dash > 0 { 0.0 } else { 8.0 });
            g.rect(x as i32 - 5, y as i32 - 3, 11, 7, INK);
            g.rect(x as i32 - 4, y as i32 - 2, 9, 5, TEAM[p].2);
            g.rect(x as i32 - 4, y as i32 - 2, 2, 5, RED);
            g.rect(x as i32 + 3, y as i32 - 2, 2, 5, RED);
        }
    }
}

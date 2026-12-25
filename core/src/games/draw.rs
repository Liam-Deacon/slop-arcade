//! QUICK DRAW: high noon, low standards.
use crate::gfx::*;
use crate::sim::*;

const DUELS: u8 = 7;
const FAKES: [&str; 6] = ["OINT", "BOINK", "OLNK", "0INK", "MOO", "OINKN'T"];
const EARLY: u8 = 255;

#[derive(Clone)]
pub struct Draw {
    /// Frames until the real word.
    wait: i32,
    fake: i32,
    word: u8,
    /// 0 has not fired, EARLY jumped the gun, otherwise reaction time in frames.
    shot: [u8; 4],
    aim: [u8; 4],
    dupe: [bool; 4],
    duel: u8,
}

impl Draw {
    pub fn new(c: &mut Ctx) -> Self {
        let mut s = Draw { wait: 0, fake: 0, word: 0, shot: [0; 4], aim: [0; 4], dupe: [false; 4], duel: 0 };
        s.deal(c);
        s
    }
    fn deal(&mut self, c: &mut Ctx) {
        self.wait = 90 + c.rng.below(190) as i32;
        self.fake = if c.rng.below(3) > 0 { self.wait - 45 - c.rng.below(40) as i32 } else { -999 };
        self.word = c.rng.below(FAKES.len() as u32) as u8;
        self.shot = [0; 4];
        for p in 0..4 {
            self.aim[p] = 14 + c.rng.below(22) as u8;
            self.dupe[p] = c.rng.below(7) == 0;
        }
    }
    fn faking(&self) -> bool {
        self.fake > 0 && self.wait > 0 && (self.fake - 34..=self.fake).contains(&(self.wait - 45))
    }

    pub fn step(&mut self, c: &mut Ctx, ins: &[In; 4]) -> bool {
        self.wait -= 1;
        if self.wait == 0 {
            c.snd(snd::OINK);
            c.quake(6);
        }
        let earlier = (0..4).filter(|&p| c.on(p) && self.shot[p] > 0 && self.shot[p] != EARLY).count() as i32;
        for p in c.seats() {
            if !ins[p].hit || self.shot[p] > 0 {
                continue;
            }
            if self.wait > 0 {
                self.shot[p] = EARLY;
                c.score[p] = (c.score[p] - 1).max(0);
                c.snd(snd::BUMP);
            } else {
                self.shot[p] = (1 - self.wait).clamp(1, 250) as u8;
                // Same frame, same prize.
                c.score[p] += (3 - earlier).max(0);
                c.snd(snd::SHOOT);
                let (x, y) = Self::seat(p);
                c.burst(x, y - 10.0, GOLD, 14, 2.2);
            }
        }
        let all = (0..4).all(|p| !c.on(p) || self.shot[p] > 0);
        if self.wait < -110 || (all && self.wait < -50) || (all && self.wait > 60) {
            self.duel += 1;
            if self.duel == DUELS {
                return true;
            }
            self.deal(c);
        }
        false
    }

    pub fn bot(&mut self, _c: &mut Ctx, p: usize) -> u8 {
        if self.wait > 0 {
            return if self.dupe[p] && self.faking() && self.wait % 7 == p as i32 { FIRE } else { 0 };
        }
        if -self.wait == self.aim[p] as i32 { FIRE } else { 0 }
    }

    fn seat(p: usize) -> (f32, f32) {
        (52.0 + p as f32 * 72.0, 146.0)
    }
    pub fn at(&self, p: usize) -> Option<(f32, f32)> {
        Some(Self::seat(p))
    }
    pub fn clock(&self) -> Option<u32> {
        None
    }
    pub fn draw(&self, g: &mut Gfx, c: &Ctx) {
        for y in HUD..130 {
            g.rect(-8, y, W + 16, 1, mix(0xE85A3A, 0xF8C86A, (y - HUD) as f32 / 118.0));
        }
        g.disc(160.0, 122.0, 34.0, 0xFFE8A0);
        g.rect(-8, 124, W + 16, 60, 0xC8864A);
        g.rect(-8, 124, W + 16, 2, 0xE8B070);
        for (x, w, h) in [(4, 46, 48), (54, 34, 36), (232, 34, 38), (270, 48, 52)] {
            g.rect(x, 124 - h, w, h, 0x6A3A2A);
            g.rect(x - 2, 124 - h, w + 4, 4, 0x4A2418);
            g.rect(x + 6, 134 - h, 8, 9, 0xF8D88A);
            g.rect(x + w - 14, 134 - h, 8, 9, 0xF8D88A);
            g.rect(x + w / 2 - 4, 110, 8, 14, 0x2A140E);
        }
        let live = self.wait <= 0;
        let word = if live { "OINK!" } else if self.faking() { FAKES[self.word as usize] } else { "..." };
        let k = if live { 5 } else { 4 };
        g.title(160, 34, word, if live { SLOP } else { CREAM }, k);
        let s = format!("DUEL {} OF {}", (self.duel + 1).min(DUELS), DUELS);
        g.text(160 - Gfx::width(&s, 1) / 2, 18, &s, INK);
        for p in c.seats() {
            let (x, y) = Self::seat(p);
            let (ix, iy) = (x as i32, y as i32);
            g.oval(x, y + 7.0, 9.0, 3.0, 0x8A5426);
            pig(g, x, y, p, false, None);
            g.rect(ix - 8, iy - 9, 16, 2, INK);
            g.rect(ix - 4, iy - 13, 8, 5, INK);
            g.rect(ix - 4, iy - 10, 8, 1, TEAM[p].1);
            match self.shot[p] {
                0 => {}
                EARLY => g.title(ix, iy + 12, "TOO SOON", RED, 1),
                n => {
                    g.rect(ix + 7, iy - 1, 9, 3, INK);
                    if live && -self.wait - (n as i32) < 8 {
                        g.disc(x + 19.0, y, 4.0, GOLD);
                    }
                    g.title(ix, iy + 12, &format!("{} MS", (n as u32 - 1) * 50 / 3), CREAM, 1);
                }
            }
        }
    }
}

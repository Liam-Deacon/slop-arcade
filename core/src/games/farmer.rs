//! FARMER'S LOOKING: act natural.
use super::kit::*;
use crate::gfx::*;
use crate::sim::*;

const GOAL: f32 = 268.0;
const START: f32 = 26.0;
const LIMIT: u32 = 45 * 60;

#[derive(Clone, Copy, PartialEq)]
enum Eye {
    Away,
    Turning,
    Looking,
}

#[derive(Clone)]
pub struct Farmer {
    hogs: [Hog; 4],
    eye: Eye,
    hold: u32,
    t: u32,
    home: [u8; 4],
    n: u8,
    stop: u32,
}

impl Farmer {
    pub fn new(c: &mut Ctx) -> Self {
        let hogs = deal(c).map(|s| Hog { x: START, y: 46.0 + s as f32 * 35.0, ..Default::default() });
        Farmer { hogs, eye: Eye::Away, hold: 80, t: 0, home: [0; 4], n: 0, stop: LIMIT }
    }

    pub fn step(&mut self, c: &mut Ctx, ins: &[In; 4]) -> bool {
        self.t += 1;
        self.hold -= 1;
        if self.hold == 0 {
            (self.eye, self.hold) = match self.eye {
                Eye::Away => {
                    c.snd(snd::TICK);
                    (Eye::Turning, 24 + c.rng.below(16))
                }
                Eye::Turning => {
                    c.snd(snd::OINK);
                    (Eye::Looking, 45 + c.rng.below(50))
                }
                Eye::Looking => (Eye::Away, 40 + c.rng.below(100)),
            };
        }
        for p in c.seats() {
            let i = ins[p];
            let mut h = self.hogs[p];
            h.tick();
            h.cd = 0;
            if self.home[p] > 0 {
                h.x += (GOAL + 16.0 - h.x) * 0.1;
                self.hogs[p] = h;
                continue;
            }
            let go = if h.stun > 0 { 0 } else { i.dx };
            h.moving = go != 0;
            // Sprinting is quick, but trotters do not have brakes.
            let (push, grip) = if i.fire { (0.105, 0.94) } else { (0.16, 0.82) };
            h.vx = (h.vx + go as f32 * push) * if go == 0 { if h.vx.abs() > 0.95 { 0.93 } else { 0.8 } } else { grip };
            h.x = (h.x + h.vx).max(START);
            h.left = go < 0;
            if h.moving {
                h.walk = h.walk.wrapping_add(if i.fire { 2 } else { 1 });
            }
            if self.eye == Eye::Looking && h.vx.abs() > 0.12 && h.stun == 0 && h.x > START + 1.0 {
                c.snd(snd::SHOOT);
                c.snd(snd::DIE);
                c.quake(8);
                c.burst(h.x, h.y, GOLD, 16, 2.4);
                h.x = START + (h.x - START) * 0.45;
                h.vx = 0.0;
                h.stun = 50;
            }
            if h.x >= GOAL {
                self.n += 1;
                self.home[p] = self.n;
                self.stop = self.stop.min(self.t + 300);
                c.snd(snd::PICKUP);
                c.burst(h.x, h.y, TEAM[p].1, 20, 2.4);
            }
            self.hogs[p] = h;
        }
        let done = self.t >= self.stop || self.n as u32 >= c.active.count_ones();
        if done {
            // Finishers first, in order, then whoever got closest.
            let key = |p: usize| if self.home[p] > 0 { 9000.0 - self.home[p] as f32 } else { self.hogs[p].x };
            for p in c.seats() {
                c.score[p] += (0..4).filter(|&q| q != p && c.on(q) && key(q) < key(p)).count() as i32;
            }
        }
        done
    }

    pub fn bot(&mut self, c: &mut Ctx, p: usize) -> u8 {
        let h = self.hogs[p];
        match self.eye {
            Eye::Away => {
                // Decide now how sharp to be when he turns.
                self.hogs[p].think = 9 + c.rng.below(14) as u8 + if c.rng.below(7) == 0 { 14 } else { 0 };
                RIGHT | if (self.hold + h.y as u32) % 60 > 22 { FIRE } else { 0 }
            }
            Eye::Turning => {
                self.hogs[p].think = h.think.saturating_sub(1);
                if h.think > 0 { RIGHT } else { 0 }
            }
            Eye::Looking => {
                self.hogs[p].think = h.think.saturating_sub(1);
                if h.think > 10 { RIGHT } else { 0 }
            }
        }
    }

    pub fn at(&self, p: usize) -> Option<(f32, f32)> {
        Some((self.hogs[p].x, self.hogs[p].y))
    }
    pub fn clock(&self) -> Option<u32> {
        Some(self.stop.saturating_sub(self.t))
    }
    pub fn draw(&self, g: &mut Gfx, c: &Ctx) {
        let look = self.eye == Eye::Looking;
        g.rect(-8, HUD, W + 16, H, 0x5CA83A);
        for r in 0..4 {
            let y = 30 + r * 35;
            // His lantern lights up the whole field.
            let lit = if look { 0.38 } else { 0.0 };
            g.rect(0, y, GOAL as i32, 32, mix(0x7A5230, 0xFFE08A, lit));
            for k in 0..5 {
                g.rect(0, y + 3 + k * 6, GOAL as i32, 2, mix(0x6A4426, 0xFFE08A, lit));
            }
            for k in 0..9 {
                let x = k * 30 + 14;
                g.rect(x, y + 1, 2, 4, 0x3E8A2A);
                g.rect(x - 2, y, 6, 2, SLOP);
            }
        }
        for k in 0..15 {
            let y = HUD + k * 12;
            g.rect(GOAL as i32, y, 6, 6, CREAM);
            g.rect(GOAL as i32, y + 6, 6, 6, INK);
        }
        let (x, y) = (296, 84);
        let turn = self.eye == Eye::Turning;
        g.oval(x as f32, y as f32 + 32.0, 14.0, 4.0, 0x3E7A2A);
        g.rect(x - 9, y + 2, 19, 29, INK);
        g.rect(x - 8, y + 3, 17, 14, RED);
        g.rect(x - 8, y + 13, 17, 14, 0x2A4AA0);
        g.rect(x - 7, y + 26, 6, 5, 0x6A3A1A);
        g.rect(x + 2, y + 26, 6, 5, 0x6A3A1A);
        g.rect(x - 7, y - 12, 15, 15, INK);
        g.rect(x - 6, y - 11, 13, 13, if look { 0xF6C8A0 } else { 0x8A5A2A });
        g.rect(x - 12, y - 14, 25, 4, INK);
        g.rect(x - 11, y - 13, 23, 2, GOLD);
        g.rect(x - 6, y - 19, 13, 6, INK);
        g.rect(x - 5, y - 18, 11, 5, GOLD);
        if look {
            g.rect(x - 5, y - 7, 4, 4, 0xFFFFFF);
            g.rect(x + 1, y - 7, 4, 4, 0xFFFFFF);
            g.rect(x - 5, y - 6, 2, 2, INK);
            g.rect(x + 1, y - 6, 2, 2, INK);
            g.rect(x - 4, y - 1, 8, 1, RED);
            g.rect(x - 30, y + 8, 24, 3, INK);
        }
        if turn && c.frame / 4 % 2 == 0 {
            g.title(x, y - 38, "?", GOLD, 2);
        } else if look {
            g.title(x, y - 38, "!", RED, 2);
        }
        for p in c.seats() {
            self.hogs[p].draw(g, c, p, 0.0);
        }
    }
}

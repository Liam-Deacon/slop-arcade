//! PROMPT INVADERS: shoot the extra fingers off everything.
use super::steer;
use crate::gfx::*;
use crate::sim::*;
use crate::util::dist2;

const TIME: u32 = 60 * 60;
const BOSS_AT: u32 = 30 * 60;

#[derive(Clone, Copy, Default)]
struct Ship {
    x: f32,
    y: f32,
    cd: u8,
    down: u8,
    safe: u8,
    triple: u16,
    aim: f32,
}

#[derive(Clone, Copy, Default)]
struct Foe {
    on: bool,
    hp: u8,
    kind: u8,
    i: u8,
    x: f32,
    y: f32,
    flash: u8,
}

#[derive(Clone, Copy, Default)]
struct Shot {
    on: bool,
    x: f32,
    y: f32,
    vx: f32,
    vy: f32,
    who: u8,
}

#[derive(Clone)]
pub struct Invaders {
    ships: [Ship; 4],
    foes: [Foe; 24],
    shots: [Shot; 48],
    goo: [Shot; 32],
    gift: Shot,
    pat: u8,
    wt: u32,
    left: u32,
    boss: i32,
    boss_max: i32,
    bx: f32,
    by: f32,
    bflash: u8,
}

const HAND: [&str; 11] = [
    "o.o.o.o.o..",
    "opopopopopo",
    "opopopopopo",
    "opopopopopo",
    "opppppppppo",
    "opppkppkppo",
    "opppkppkppo",
    ".opppppppo.",
    ".oppkkkppo.",
    "..opppppo..",
    "...ooooo...",
];
const FACE: [&str; 10] = [
    "..ooooooo..",
    ".oqqqqqqqo.",
    "oqwwqqqwwqo",
    "oqwkqqqkwqo",
    "oqqqqqqqqqo",
    "oqwkqkkkkqo",
    "oqqqqkwkwqo",
    ".oqqqqqqqo.",
    ".oqoqqoqqo.",
    "..o.oo.oo..",
];
const BLOB: [&str; 9] = [
    "...ooooo...",
    ".oosssssoo.",
    "osswwwwwsso",
    "oswwkkkwwso",
    "oswwkkkwwso",
    "osswwwwwsso",
    ".ossssssso.",
    ".oso.oso.o.",
    "..o...o....",
];

impl Invaders {
    pub fn new(c: &mut Ctx) -> Self {
        let mut ships = [Ship::default(); 4];
        for (p, s) in ships.iter_mut().enumerate() {
            s.x = 64.0 + p as f32 * 64.0;
            s.y = 160.0;
            s.aim = s.x;
        }
        let n = c.active.count_ones() as i32;
        let hp = 50 + n * 35;
        let mut s = Invaders {
            ships,
            foes: Default::default(),
            shots: [Shot::default(); 48],
            goo: [Shot::default(); 32],
            gift: Shot::default(),
            pat: c.rng.below(3) as u8,
            wt: 0,
            left: TIME,
            boss: 0,
            boss_max: hp,
            bx: 160.0,
            by: -40.0,
            bflash: 0,
        };
        s.wave();
        s
    }

    fn wave(&mut self) {
        self.wt = 0;
        self.pat = (self.pat + 1) % 3;
        let n = if self.boss > 0 { 8 } else { 24 };
        for (i, f) in self.foes.iter_mut().enumerate() {
            let kind = ((i / 8) as u8 + self.pat) % 3;
            *f = Foe { on: i < n, hp: 1 + (kind == 1) as u8, kind, i: i as u8, x: -50.0, y: -50.0, flash: 0 };
        }
    }

    fn path(pat: u8, i: u8, t: f32) -> (f32, f32) {
        let (i, row, col) = (i as f32, (i / 8) as f32, (i % 8) as f32);
        match pat {
            0 => (160.0 + (col - 3.5) * 27.0 + (t * 0.022).sin() * 44.0, -46.0 + row * 17.0 + t * 0.24 + ((t * 0.05 + col).sin() * 3.0)),
            1 => (160.0 + (t * 0.028 + i * 0.3).sin() * 130.0, -10.0 - i * 9.0 + t * 0.62),
            _ => {
                let side = if i as u32 % 2 == 0 { 1.0 } else { -1.0 };
                let k = (i / 2.0).floor();
                (160.0 + side * k * 11.0 * (0.6 + 0.4 * (t * 0.02).cos()) + (t * 0.017).sin() * 50.0, -10.0 - k * 11.0 + t * 0.46)
            }
        }
    }

    fn spit(&mut self, x: f32, y: f32, vx: f32, vy: f32) {
        if let Some(g) = self.goo.iter_mut().find(|g| !g.on) {
            *g = Shot { on: true, x, y, vx, vy, who: 0 };
        }
    }

    pub fn step(&mut self, c: &mut Ctx, ins: &[In; 4]) -> bool {
        self.left -= 1;
        self.wt += 1;
        self.bflash = self.bflash.saturating_sub(1);
        for p in 0..4 {
            if !c.on(p) {
                continue;
            }
            let mut s = self.ships[p];
            s.cd = s.cd.saturating_sub(1);
            s.safe = s.safe.saturating_sub(1);
            s.triple = s.triple.saturating_sub(1);
            if s.down > 0 {
                s.down -= 1;
                if s.down == 0 {
                    s.safe = 80;
                }
                self.ships[p] = s;
                continue;
            }
            let i = ins[p];
            let k = if i.dx != 0 && i.dy != 0 { 0.75 } else { 1.0 };
            s.x = (s.x + i.dx as f32 * 2.3 * k).clamp(9.0, 311.0);
            s.y = (s.y + i.dy as f32 * 1.9 * k).clamp(88.0, 170.0);
            if i.fire && s.cd == 0 {
                s.cd = 10;
                c.snd(snd::SHOOT);
                let fan: &[f32] = if s.triple > 0 { &[-0.9, 0.0, 0.9] } else { &[0.0] };
                for vx in fan {
                    if let Some(b) = self.shots.iter_mut().find(|b| !b.on) {
                        *b = Shot { on: true, x: s.x, y: s.y - 9.0, vx: *vx, vy: -5.0, who: p as u8 };
                    }
                }
            }
            self.ships[p] = s;
        }

        let mut any = false;
        for k in 0..self.foes.len() {
            let mut f = self.foes[k];
            if !f.on {
                continue;
            }
            f.flash = f.flash.saturating_sub(1);
            (f.x, f.y) = Self::path(self.pat, f.i, self.wt as f32);
            if f.y > 190.0 {
                f.on = false;
            } else {
                any = true;
                if f.y > 14.0 && f.y < 130.0 && c.rng.below(420) == 0 {
                    self.spit(f.x, f.y + 6.0, 0.0, 1.5);
                }
            }
            self.foes[k] = f;
        }
        if !any {
            self.wave();
        }

        if self.left == BOSS_AT {
            self.boss = self.boss_max;
            c.quake(30);
            c.snd(snd::BOOM);
        }
        if self.boss > 0 {
            let t = (BOSS_AT - self.left) as f32;
            self.by = (-40.0 + t * 0.6).min(56.0);
            self.bx = 160.0 + (t * 0.013).sin() * 105.0;
            if t > 130.0 && self.left % 70 == 0 {
                let off = c.rng.span(-0.3, 0.3);
                for k in -2..=2 {
                    let a = k as f32 * 0.42 + off;
                    self.spit(self.bx, self.by + 18.0, a.sin() * 1.5, a.cos() * 1.5);
                }
            }
        }

        for k in 0..self.shots.len() {
            let mut b = self.shots[k];
            if !b.on {
                continue;
            }
            b.x += b.vx;
            b.y += b.vy;
            if b.y < HUD as f32 {
                b.on = false;
            }
            let who = b.who as usize;
            if b.on && self.boss > 0 && dist2(b.x, b.y, self.bx, self.by) < 22.0 * 22.0 {
                b.on = false;
                self.boss -= 1;
                self.bflash = 3;
                c.score[who] += 1;
                c.burst(b.x, b.y, CREAM, 2, 1.0);
                c.snd(snd::BUMP);
                if self.boss == 0 {
                    c.score[who] += 25;
                    c.snd(snd::BOOM);
                    c.quake(40);
                    for _ in 0..4 {
                        let (x, y) = (self.bx + c.rng.span(-20.0, 20.0), self.by + c.rng.span(-18.0, 18.0));
                        c.burst(x, y, SLOP, 18, 3.5);
                    }
                }
            }
            if b.on {
                if let Some(f) = self.foes.iter_mut().find(|f| f.on && dist2(f.x, f.y, b.x, b.y) < 64.0) {
                    b.on = false;
                    f.hp -= 1;
                    f.flash = 4;
                    let (fx, fy, kind, dead) = (f.x, f.y, f.kind, f.hp == 0);
                    if dead {
                        f.on = false;
                        c.score[who] += [2, 4, 3][kind as usize];
                        c.burst(fx, fy, [0xF2A98A, 0xB48CFF, SLOP][kind as usize], 10, 2.0);
                        c.snd(snd::KILL);
                        if !self.gift.on && c.rng.below(13) == 0 {
                            self.gift = Shot { on: true, x: fx, y: fy, vx: 0.0, vy: 0.9, who: 0 };
                        }
                    } else {
                        c.snd(snd::BUMP);
                    }
                }
            }
            self.shots[k] = b;
        }

        for p in 0..4 {
            let s = self.ships[p];
            if !c.on(p) || s.down > 0 {
                continue;
            }
            if self.gift.on && dist2(self.gift.x, self.gift.y, s.x, s.y) < 170.0 {
                self.gift.on = false;
                self.ships[p].triple = 540;
                c.snd(snd::PICKUP);
            }
            if s.safe > 0 {
                continue;
            }
            let goo = self.goo.iter().position(|g| g.on && dist2(g.x, g.y, s.x, s.y) < 42.0);
            let bump = self.foes.iter().any(|f| f.on && dist2(f.x, f.y, s.x, s.y) < 90.0);
            if goo.is_some() || bump {
                if let Some(k) = goo {
                    self.goo[k].on = false;
                }
                self.ships[p].down = 70;
                self.ships[p].triple = 0;
                c.score[p] = (c.score[p] - 8).max(0);
                c.burst(s.x, s.y, TEAM[p].1, 18, 2.4);
                c.snd(snd::DIE);
                c.quake(10);
            }
        }
        for g in self.goo.iter_mut().filter(|g| g.on) {
            g.x += g.vx;
            g.y += g.vy;
            g.on = g.y < 184.0 && g.x > -6.0 && g.x < 326.0;
        }
        if self.gift.on {
            self.gift.y += self.gift.vy;
            self.gift.on = self.gift.y < 184.0;
        }
        if self.left < 600 && self.left % 60 == 0 {
            c.snd(snd::TICK);
        }
        self.left == 0
    }

    pub fn bot(&mut self, c: &mut Ctx, p: usize) -> u8 {
        let s = self.ships[p];
        for g in self.goo.iter().filter(|g| g.on) {
            let (dx, dy) = (g.x + g.vx * 10.0 - s.x, s.y - g.y);
            if dx.abs() < 11.0 && (-4.0..38.0).contains(&dy) {
                return FIRE | if (dx > 0.0 && s.x > 20.0) || s.x > 300.0 { LEFT } else { RIGHT };
            }
        }
        if self.left % 24 == p as u32 * 6 {
            let mut best = (1e9, 160.0);
            for f in self.foes.iter().filter(|f| f.on && f.y > 12.0 && f.y < s.y - 10.0) {
                let d = (f.x - s.x).abs() + c.rng.span(0.0, 50.0);
                if d < best.0 {
                    best = (d, f.x);
                }
            }
            if self.boss > 0 && c.rng.below(2) == 0 {
                best.1 = self.bx + c.rng.span(-14.0, 14.0);
            }
            self.ships[p].aim = best.1;
        }
        let dx = self.ships[p].aim - s.x;
        let home = 158.0 - s.y;
        let mv = if dx.abs() > 4.0 { steer(dx, 0.0) } else { 0 } | if home.abs() > 6.0 { steer(0.0, home) } else { 0 };
        mv | if c.rng.below(5) != 0 { FIRE } else { 0 }
    }

    pub fn at(&self, p: usize) -> Option<(f32, f32)> {
        Some((self.ships[p].x, self.ships[p].y))
    }
    pub fn clock(&self) -> Option<u32> {
        Some(self.left)
    }

    pub fn draw(&self, g: &mut Gfx, c: &Ctx) {
        g.rect(-8, HUD, W + 16, H, 0x0E0A24);
        for k in 0..70i32 {
            let sp = 1 + k % 3;
            let y = HUD + (k * 47 + c.frame as i32 * sp / 3) % (H - HUD);
            g.rect(k * 83 % W, y, 1, sp, [0x3A3470, 0x6C62B0, 0xC8C0FF][(sp - 1) as usize]);
        }
        for f in self.foes.iter().filter(|f| f.on) {
            let art: &[&str] = [&HAND[..], &FACE[..], &BLOB[..]][f.kind as usize];
            let wob = ((c.frame / 10 + f.i as u32) % 2) as i32;
            let hot = f.flash > 0;
            g.art(art, f.x as i32 - 5, f.y as i32 - 5 + wob, f.i % 2 == 1, |ch| {
                Some(match ch {
                    b'.' => return None,
                    b'o' => INK,
                    _ if hot => 0xFFFFFF,
                    b'p' => 0xF2A98A,
                    b'q' => 0xB48CFF,
                    b's' => SLOP,
                    b'w' => 0xFFFFFF,
                    _ => 0x241030,
                })
            });
        }
        if self.boss > 0 {
            self.draw_boss(g, c);
        }
        for b in self.shots.iter().filter(|b| b.on) {
            let (_, m, l) = TEAM[b.who as usize];
            g.rect(b.x as i32 - 1, b.y as i32 - 3, 3, 7, m);
            g.rect(b.x as i32, b.y as i32 - 3, 1, 5, l);
        }
        for s in self.goo.iter().filter(|s| s.on) {
            g.disc(s.x, s.y, 3.5, INK);
            g.disc(s.x, s.y, 2.5 + (c.frame / 6 % 2) as f32 * 0.6, RED);
            g.rect(s.x as i32 - 1, s.y as i32 - 1, 1, 1, CREAM);
        }
        if self.gift.on {
            let (x, y) = (self.gift.x as i32, self.gift.y as i32);
            g.rect(x - 6, y - 6, 13, 13, if c.frame / 6 % 2 == 0 { CREAM } else { GOLD });
            g.rect(x - 5, y - 5, 11, 11, 0x7A3FD0);
            g.text(x - 2, y - 3, "3", CREAM);
        }
        for p in 0..4 {
            let s = self.ships[p];
            if !c.on(p) || s.down > 0 || (s.safe > 0 && c.frame / 4 % 2 == 0) {
                continue;
            }
            let (d, m, l) = TEAM[p];
            let (x, y) = (s.x as i32, s.y as i32);
            // A pig in a rocket-powered trough.
            g.rect(x - 1, y + 8, 3, 3 + (c.frame / 3 % 3) as i32, GOLD);
            head(g, x - 6, y - 8, p);
            g.rect(x - 9, y + 2, 19, 6, INK);
            g.rect(x - 8, y + 2, 17, 5, 0xB9C4D0);
            g.rect(x - 8, y + 4, 17, 2, m);
            g.rect(x - 8, y + 2, 17, 1, l);
            g.rect(x - 11, y + 4, 3, 5, d);
            g.rect(x + 9, y + 4, 3, 5, d);
        }
    }

    fn draw_boss(&self, g: &mut Gfx, c: &Ctx) {
        let (x, y) = (self.bx, self.by);
        let hot = self.bflash > 0;
        let skin = if hot { 0xFFFFFF } else { 0xF2A98A };
        let t = c.frame as f32 * 0.08;
        for k in 0..6 {
            let a = -2.75 + k as f32 * 0.47 + (t + k as f32).sin() * 0.06;
            for r in (14..34).step_by(3) {
                g.disc(x + a.cos() * r as f32, y + a.sin() * r as f32, 6.0, INK);
            }
            for r in (12..34).step_by(2) {
                g.disc(x + a.cos() * r as f32, y + a.sin() * r as f32, 4.6, skin);
            }
        }
        g.disc(x, y, 22.0, INK);
        g.disc(x, y, 20.5, skin);
        g.oval(x, y, 14.0, 10.0, INK);
        g.oval(x, y, 12.5, 8.5, 0xFFFFFF);
        let near = (0..4).filter(|&p| c.on(p)).min_by(|&a, &b| (self.ships[a].x - x).abs().total_cmp(&(self.ships[b].x - x).abs()));
        let look = near.map_or(0.0, |p| ((self.ships[p].x - x) / 20.0).clamp(-6.0, 6.0));
        g.disc(x + look, y + 2.0, 5.5, SLOP);
        g.disc(x + look, y + 2.0, 2.8, INK);
        let w = self.boss * 120 / self.boss_max;
        g.rect(99, HUD + 3, 122, 5, INK);
        g.rect(100, HUD + 4, w, 3, RED);
        if self.left > BOSS_AT - 200 {
            g.title(160, 100, "THE ALGORITHM HAS ARRIVED", RED, 1);
        }
    }
}

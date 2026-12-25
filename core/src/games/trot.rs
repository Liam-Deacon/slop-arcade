//! HOT TROTTERS: four treadmills, one conveyor of bad news.
use super::kit::*;
use crate::gfx::*;
use crate::sim::*;

const LANE: f32 = 42.0;
const X: f32 = 54.0;

#[derive(Clone, Copy, Default)]
struct Junk {
    x: f32,
    /// 0 unused, 1 crate, 2 tall crate, 3 overhead pipe.
    kind: u8,
}

#[derive(Clone, Copy, Default)]
struct Legs {
    z: f32,
    vz: f32,
    duck: bool,
    lag: f32,
    slip: bool,
}

#[derive(Clone)]
pub struct Trot {
    legs: [Legs; 4],
    junk: [Junk; 8],
    gap: f32,
    st: Standing,
    t: u32,
    scroll: f32,
}

impl Trot {
    pub fn new(c: &mut Ctx) -> Self {
        Trot { legs: Default::default(), junk: Default::default(), gap: 40.0, st: Standing::new(c), t: 0, scroll: 0.0 }
    }
    fn speed(&self) -> f32 {
        2.5 + (self.t as f32 / 620.0).min(3.6)
    }

    pub fn step(&mut self, c: &mut Ctx, ins: &[In; 4]) -> bool {
        self.t += 1;
        let v = self.speed();
        self.scroll += v;
        self.gap -= v;
        if self.gap <= 0.0 {
            let kind = 1 + c.rng.below(if self.t > 240 { 3 } else { 2 }) as u8;
            if let Some(j) = self.junk.iter_mut().find(|j| j.kind == 0) {
                *j = Junk { x: 335.0, kind };
            }
            self.gap = v * c.rng.span(44.0, 74.0);
        }
        for j in self.junk.iter_mut().filter(|j| j.kind > 0) {
            let was = j.x;
            j.x -= v;
            if was > 190.0 && j.x <= 190.0 {
                // Bots size each obstacle up as it reaches mid-screen.
                for l in self.legs.iter_mut() {
                    l.lag = c.rng.span(-2.0, 4.0);
                    l.slip = c.rng.below(1000) < 25 + self.t / 14;
                }
            }
            if j.x < -20.0 {
                j.kind = 0;
            }
        }
        let mut died = 0;
        for p in 0..4 {
            if !self.st.has(p) {
                continue;
            }
            let i = ins[p];
            let l = &mut self.legs[p];
            l.duck = i.dy > 0 && l.z == 0.0;
            if (i.hit || i.dy < 0) && l.z == 0.0 {
                l.vz = 3.3;
                c.snd(snd::HOP);
            }
            // Let go early for a short hop, press down to drop fast.
            l.vz -= if i.dy > 0 { 0.6 } else if !i.fire && i.dy >= 0 && l.vz > 0.0 { 0.34 } else { 0.205 };
            l.z = (l.z + l.vz).max(0.0);
            let l = *l;
            let hit = self.junk.iter().any(|j| {
                (j.x - X).abs() < 11.0
                    && match j.kind {
                        1 => l.z < 8.0,
                        2 => l.z < 14.0,
                        3 => !l.duck && l.z < 40.0,
                        _ => false,
                    }
            });
            if hit {
                died |= 1 << p;
                splat(c, X, p as f32 * LANE + 38.0, p);
            }
        }
        self.st.settle(c, died)
    }

    pub fn bot(&mut self, _c: &mut Ctx, p: usize) -> u8 {
        let l = self.legs[p];
        let v = self.speed();
        for j in self.junk.iter().filter(|j| j.kind > 0 && j.x > X - 12.0) {
            let eta = (j.x - X) / v;
            if l.slip && eta < 20.0 {
                return 0;
            }
            if j.kind == 3 {
                if eta < 12.0 + l.lag {
                    return DOWN;
                }
            } else if eta < 14.0 + l.lag {
                return if l.z == 0.0 && l.vz < 0.0 && eta < 12.0 + l.lag { FIRE } else if l.z > 0.0 { FIRE } else { 0 };
            }
        }
        if l.z > 0.0 { FIRE } else { 0 }
    }

    pub fn at(&self, p: usize) -> Option<(f32, f32)> {
        self.st.has(p).then(|| (X, p as f32 * LANE + 38.0 - self.legs[p].z))
    }
    pub fn clock(&self) -> Option<u32> {
        None
    }
    pub fn draw(&self, g: &mut Gfx, c: &Ctx) {
        for p in 0..4i32 {
            let y = HUD + p * 42;
            let (d, m, _) = TEAM[p as usize];
            let on = self.st.has(p as usize);
            g.rect(-8, y, W + 16, 42, mix(d, INK, if on { 0.55 } else { 0.85 }));
            for k in 0..9 {
                let x = (k * 44 - (self.scroll * 0.4) as i32).rem_euclid(396) - 40;
                g.rect(x, y + 6, 22, 14, mix(d, INK, if on { 0.42 } else { 0.8 }));
            }
            g.rect(-8, y + 33, W + 16, 9, INK);
            g.rect(-8, y + 33, W + 16, 2, if on { m } else { GREY });
            for k in 0..24 {
                g.rect((k * 15 - self.scroll as i32).rem_euclid(360) - 15, y + 37, 8, 2, 0x4A3A5C);
            }
            for j in self.junk.iter().filter(|j| j.kind > 0) {
                let x = j.x as i32;
                match j.kind {
                    3 => {
                        g.rect(x - 5, y, 10, 21, INK);
                        g.rect(x - 4, y, 8, 20, 0xB9C4D0);
                        g.rect(x - 4, y, 2, 20, 0xFFFFFF);
                        g.rect(x - 7, y + 16, 14, 5, RED);
                    }
                    k => {
                        let h = if k == 1 { 10 } else { 16 };
                        g.rect(x - 6, y + 33 - h, 12, h, INK);
                        g.rect(x - 5, y + 34 - h, 10, h - 2, 0xC98B45);
                        g.rect(x - 5, y + 36 - h, 10, 1, 0x8A5522);
                        g.rect(x - 5, y + 34 - h, 10, 1, 0xF0B870);
                    }
                }
            }
            if on {
                let l = self.legs[p as usize];
                g.oval(X, y as f32 + 34.0, 7.0, 2.0, INK);
                if l.duck {
                    // Belly down: same pig, much less of it.
                    g.rect(X as i32 - 8, y + 26, 16, 7, INK);
                    g.rect(X as i32 - 7, y + 27, 14, 5, m);
                    g.rect(X as i32 + 4, y + 28, 3, 3, CREAM);
                    g.px(X as i32 + 1, y + 28, INK);
                } else {
                    let walk = if l.z > 0.0 { None } else { Some(c.frame * 3) };
                    pig(g, X, y as f32 + 28.0 - l.z, p as usize, false, walk);
                }
            }
        }
    }
}

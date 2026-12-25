//! PIGS MIGHT FLY: briefly.
use super::kit::*;
use crate::gfx::*;
use crate::sim::*;

const FLOOR: f32 = 172.0;

#[derive(Clone, Copy, Default)]
struct Pipe {
    x: f32,
    gap: f32,
    half: f32,
}

#[derive(Clone)]
pub struct Flappy {
    hogs: [Hog; 4],
    aim: [f32; 4],
    pipes: [Pipe; 5],
    st: Standing,
    t: u32,
    scroll: f32,
}

impl Flappy {
    pub fn new(c: &mut Ctx) -> Self {
        let hogs = deal(c).map(|s| Hog { x: 52.0 + s as f32 * 13.0, y: 70.0 + s as f32 * 9.0, ..Default::default() });
        let mut s = Flappy { hogs, aim: [0.0; 4], pipes: [Pipe::default(); 5], st: Standing::new(c), t: 0, scroll: 0.0 };
        for i in 0..5 {
            s.pipes[i] = Pipe { x: 230.0 + i as f32 * 92.0, gap: c.rng.span(60.0, 125.0), half: 31.0 };
        }
        s
    }
    fn speed(&self) -> f32 {
        1.35 + (self.t as f32 / 1800.0).min(1.3)
    }

    pub fn step(&mut self, c: &mut Ctx, ins: &[In; 4]) -> bool {
        self.t += 1;
        let v = self.speed();
        self.scroll += v;
        let far = self.pipes.iter().fold(0.0, |m: f32, p| m.max(p.x));
        for i in 0..5 {
            self.pipes[i].x -= v;
            if self.pipes[i].x < -24.0 {
                let half = (30.0 - self.t as f32 / 260.0).max(18.0);
                self.pipes[i] = Pipe { x: far + 92.0, gap: c.rng.span(50.0, 134.0), half };
                for p in 0..4 {
                    self.aim[p] = c.rng.span(-1.0, 1.0);
                }
            }
        }
        let mut died = 0;
        for p in 0..4 {
            if !self.st.has(p) {
                continue;
            }
            let h = &mut self.hogs[p];
            h.walk = h.walk.wrapping_add(1);
            h.cd = h.cd.saturating_sub(1);
            if ins[p].hit {
                h.vy = -2.35;
                h.cd = 10;
                c.snd(snd::THROW);
            }
            h.vy = (h.vy + 0.135).min(3.6);
            h.y = (h.y + h.vy).max(HUD as f32 + 6.0);
            let h = *h;
            let hit = self.pipes.iter().any(|q| (h.x - q.x).abs() < 15.0 && (h.y - q.gap).abs() > q.half - 5.0);
            if hit || h.y > FLOOR - 4.0 {
                died |= 1 << p;
                splat(c, h.x, h.y, p);
            }
        }
        self.st.settle(c, died)
    }

    pub fn bot(&mut self, _c: &mut Ctx, p: usize) -> u8 {
        let h = self.hogs[p];
        let next = self.pipes.iter().filter(|q| q.x > h.x - 17.0).min_by(|a, b| a.x.total_cmp(&b.x));
        let Some(q) = next else { return 0 };
        // Aim a touch below centre, with a wobble that is fatal once gaps get tight.
        let want = q.gap + 7.0 + self.aim[p] * 14.5;
        if h.y + h.vy * 2.0 > want && h.cd == 0 { FIRE } else { 0 }
    }

    pub fn at(&self, p: usize) -> Option<(f32, f32)> {
        self.st.has(p).then(|| (self.hogs[p].x, self.hogs[p].y))
    }
    pub fn clock(&self) -> Option<u32> {
        None
    }
    pub fn draw(&self, g: &mut Gfx, _c: &Ctx) {
        for y in HUD..H {
            g.rect(-8, y, W + 16, 1, mix(0x5CC8F0, 0xD8F4E0, (y - HUD) as f32 / 168.0));
        }
        for k in 0..5 {
            let x = (k * 83 - (self.scroll * 0.25) as i32).rem_euclid(400) - 40;
            let y = 34 + k * 23 % 60;
            g.disc(x as f32, y as f32, 9.0, 0xFFFFFF);
            g.disc(x as f32 + 11.0, y as f32 + 2.0, 7.0, 0xFFFFFF);
            g.disc(x as f32 - 10.0, y as f32 + 3.0, 6.0, 0xFFFFFF);
        }
        for q in &self.pipes {
            let x = q.x as i32 - 11;
            let (a, b) = ((q.gap - q.half) as i32, (q.gap + q.half) as i32);
            for (y, h) in [(HUD, a - HUD), (b, FLOOR as i32 - b)] {
                g.rect(x - 1, y, 24, h, INK);
                g.rect(x, y, 22, h, 0x5A9A22);
                g.rect(x + 3, y, 4, h, 0xB6F05A);
                g.rect(x + 17, y, 5, h, 0x3E6E14);
            }
            for y in [a - 9, b] {
                g.rect(x - 4, y, 30, 9, INK);
                g.rect(x - 3, y + 1, 28, 7, SLOP);
                g.rect(x - 3, y + 1, 28, 2, 0xDCFF8C);
            }
        }
        g.rect(-8, FLOOR as i32, W + 16, 12, 0x8A5A2B);
        for k in 0..28 {
            g.rect((k * 12 - self.scroll as i32).rem_euclid(336) - 12, FLOOR as i32, 6, 3, 0x7CC02A);
        }
        for p in (0..4).filter(|&p| self.st.has(p)) {
            let h = self.hogs[p];
            pig(g, h.x, h.y, p, false, None);
            let up = h.cd > 4;
            let (x, y) = (h.x as i32 - 4, h.y as i32 - if up { 7 } else { 1 });
            g.rect(x - 1, y - 1, 7, 6, INK);
            g.rect(x, y, 5, 4, CREAM);
        }
    }
}

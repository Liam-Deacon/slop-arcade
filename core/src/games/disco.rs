//! DISCO SWINEFERNO: the floor lies about most of its colours.
use super::kit::*;
use super::steer;
use crate::gfx::*;
use crate::sim::*;

const GW: usize = 10;
const GH: usize = 5;
const N: usize = GW * GH;
/// Tile width and height. The strip above the floor holds the call.
const T: i32 = 32;
const TH: i32 = 29;
const TOP: i32 = 34;
const HUES: [(u32, u32, &str); 4] = [(0xE8384F, 0x8A1626, "RED"), (0xF2C230, 0x9A7410, "GOLD"), (0x3C8CF0, 0x174A94, "BLUE"), (0x9C50E0, 0x552088, "PURPLE")];

#[derive(Clone)]
pub struct Disco {
    tile: [u8; N],
    call: u8,
    /// Counts down: colours on show, then the drop, then a fresh floor.
    t: i32,
    span: i32,
    cycle: u32,
    hogs: [Hog; 4],
    fall: [u8; 4],
    st: Standing,
}

impl Disco {
    pub fn new(c: &mut Ctx) -> Self {
        let mut s = Disco { tile: [0; N], call: 0, t: 0, span: 190, cycle: 0, hogs: ring(c, 160.0, 104.0, 90.0, 44.0), fall: [0; 4], st: Standing::new(c) };
        s.shuffle(c);
        s
    }
    fn shuffle(&mut self, c: &mut Ctx) {
        self.call = c.rng.below(4) as u8;
        self.t = self.span;
        // Fewer and fewer safe tiles as the night goes on.
        let safe = (11 - self.cycle.min(9)) as usize;
        for t in self.tile.iter_mut() {
            *t = (self.call + 1 + c.rng.below(3) as u8) % 4;
        }
        for _ in 0..safe {
            self.tile[c.rng.below(N as u32) as usize] = self.call;
        }
        for p in 0..4 {
            self.hogs[p].think = 14 + c.rng.below(30) as u8;
            self.hogs[p].stun = 0;
            self.pick(c, p);
        }
    }
    fn pick(&mut self, c: &mut Ctx, p: usize) {
        let h = self.hogs[p];
        let near = (0..N).filter(|&i| self.tile[i] == self.call).min_by(|&a, &b| {
            let k = |i: usize| h.d2(Self::mid(i).0, Self::mid(i).1);
            k(a).total_cmp(&k(b))
        });
        if let Some(i) = near {
            self.hogs[p].tx = Self::mid(i).0 + c.rng.span(-9.0, 9.0);
            self.hogs[p].ty = Self::mid(i).1 - 4.0 + c.rng.span(-6.0, 6.0);
        }
    }
    fn mid(i: usize) -> (f32, f32) {
        ((i % GW) as f32 * T as f32 + 16.0, (TOP + (i / GW) as i32 * TH) as f32 + 14.5)
    }
    fn tile_at(x: f32, y: f32) -> usize {
        let cy = (((y + 4.0) as i32 - TOP) / TH).clamp(0, GH as i32 - 1);
        cy as usize * GW + ((x as i32 / T).clamp(0, GW as i32 - 1)) as usize
    }

    pub fn step(&mut self, c: &mut Ctx, ins: &[In; 4]) -> bool {
        self.t -= 1;
        if self.t == -50 {
            self.cycle += 1;
            self.span = (self.span * 86 / 100).max(48);
            self.shuffle(c);
            c.snd(snd::PICKUP);
        }
        if self.t == 0 {
            c.snd(snd::BOOM);
            c.quake(8);
        } else if self.t > 0 && self.t < 90 && self.t % 22 == 0 {
            c.snd(snd::TICK);
        }
        let mut died = 0;
        for p in 0..4 {
            self.fall[p] = self.fall[p].saturating_sub(1);
            if !self.st.has(p) {
                continue;
            }
            let h = &mut self.hogs[p];
            h.tick();
            h.charge(c, &ins[p], 3.6, 70);
            h.slide(&ins[p], 0.42, 0.78);
            h.keep_in(6.0, TOP as f32 + 3.0, 314.0, 172.0);
        }
        jostle(c, &mut self.hogs, self.st.alive, 6.5);
        let mut doomed = 0u8;
        if (-44..=-3).contains(&self.t) && self.st.alive.count_ones() > 1 {
            for p in (0..4).filter(|&p| self.st.has(p)) {
                doomed |= ((self.tile[Self::tile_at(self.hogs[p].x, self.hogs[p].y)] != self.call) as u8) << p;
            }
        }
        if doomed != 0 && doomed == self.st.alive {
            // The whole herd missed. Whoever got closest hangs on, so a round is never a wash.
            let miss = |p: usize| {
                let safe = (0..N).filter(|&i| self.tile[i] == self.call);
                safe.map(|i| self.hogs[p].d2(Self::mid(i).0, Self::mid(i).1 - 4.0)).fold(1e9, f32::min)
            };
            let best = (0..4).filter(|&p| self.st.has(p)).min_by(|&a, &b| miss(a).total_cmp(&miss(b)));
            doomed &= !(1 << best.unwrap_or(0));
        }
        for p in (0..4).filter(|p| doomed >> p & 1 == 1) {
            died |= 1 << p;
            self.fall[p] = 34;
            let h = self.hogs[p];
            c.snd(snd::FALL);
            c.burst(h.x, h.y, TEAM[p].1, 14, 2.0);
        }
        self.st.settle(c, died)
    }

    pub fn bot(&mut self, c: &mut Ctx, p: usize) -> u8 {
        let h = self.hogs[p];
        self.hogs[p].think = h.think.saturating_sub(1);
        if !self.st.has(p) || h.think > 0 {
            return 0;
        }
        let there = h.d2(h.tx, h.ty) < 16.0;
        if there {
            // Safe and smug: try to bump somebody off.
            let rival = (0..4).any(|q| q != p && self.st.has(q) && h.d2(self.hogs[q].x, self.hogs[q].y) < 300.0);
            return if rival && c.rng.below(50) == 0 { FIRE } else { 0 };
        }
        steer(h.tx - h.x, h.ty - h.y)
    }

    pub fn at(&self, p: usize) -> Option<(f32, f32)> {
        self.st.has(p).then(|| (self.hogs[p].x, self.hogs[p].y))
    }
    pub fn clock(&self) -> Option<u32> {
        None
    }
    pub fn draw(&self, g: &mut Gfx, c: &Ctx) {
        g.rect(-8, HUD, W + 16, H, 0x0D0818);
        for (p, f) in self.fall.iter().enumerate().filter(|(_, f)| **f > 0) {
            pig(g, self.hogs[p].x, self.hogs[p].y + (34 - f) as f32 * 1.6, p, c.frame / 4 % 2 == 0, Some(c.frame * 3));
        }
        for i in 0..N {
            let (x, y) = ((i % GW) as i32 * T, TOP + (i / GW) as i32 * TH);
            let v = self.tile[i];
            if self.t <= 0 && v != self.call {
                continue;
            }
            let (m, d, _) = HUES[v as usize];
            let pulse = (c.frame / 14 + i as u32 / 3).is_multiple_of(4);
            g.rect(x, y, T, TH, INK);
            g.rect(x + 1, y + 1, T - 2, TH - 2, if pulse { mix(m, 0xFFFFFF, 0.22) } else { m });
            g.rect(x + 1, y + TH - 5, T - 2, 4, d);
            // A symbol per colour, for anyone who cannot tell them apart.
            let (a, b) = (x + 12, y + 8);
            match v {
                0 => g.disc(a as f32 + 4.0, b as f32 + 4.0, 4.0, d),
                1 => g.rect(a, b, 8, 8, d),
                2 => (0..5).for_each(|k| g.rect(a + 4 - k, b + k * 2, k * 2 + 1, 2, d)),
                _ => {
                    g.rect(a + 3, b, 3, 9, d);
                    g.rect(a, b + 3, 9, 3, d);
                }
            }
        }
        for p in (0..4).filter(|&p| self.st.has(p)) {
            self.hogs[p].draw(g, c, p, if c.frame / 10 % 2 == 0 { 1.0 } else { 0.0 });
        }
        let (m, _, name) = HUES[self.call as usize];
        if self.t > 0 {
            g.rect(-8, HUD, W + 16, TOP - HUD - 1, mix(m, INK, 0.55));
            g.title(160, HUD + 2, name, 0xFFFFFF, 2);
            let w = 100 * self.t / self.span;
            for (x, side) in [(10, 100 - w), (210, 0)] {
                g.rect(x, HUD + 7, 100, 6, INK);
                g.rect(x + side, HUD + 7, w, 6, m);
            }
        }
    }
}

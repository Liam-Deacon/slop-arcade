//! SLOP GRAND PRIX: hold where you want to go and hope.
use super::kit::*;
use crate::gfx::*;
use crate::sim::*;
use crate::util::dist2;

const LAPS: u16 = 3;
const HALF: f32 = 15.0;
const N: usize = 14;
const TRACKS: [[(f32, f32); N]; 3] = [
    [(60.0, 158.0), (30.0, 140.0), (28.0, 90.0), (44.0, 48.0), (90.0, 34.0), (136.0, 46.0), (160.0, 84.0), (190.0, 96.0), (214.0, 62.0), (252.0, 36.0), (290.0, 60.0), (292.0, 116.0), (258.0, 152.0), (160.0, 158.0)],
    [(100.0, 158.0), (46.0, 156.0), (28.0, 124.0), (58.0, 100.0), (96.0, 88.0), (90.0, 58.0), (46.0, 50.0), (70.0, 32.0), (150.0, 34.0), (232.0, 34.0), (288.0, 46.0), (278.0, 88.0), (292.0, 134.0), (220.0, 158.0)],
    [(120.0, 158.0), (50.0, 154.0), (28.0, 110.0), (40.0, 50.0), (90.0, 34.0), (118.0, 66.0), (126.0, 108.0), (164.0, 118.0), (190.0, 86.0), (196.0, 46.0), (240.0, 32.0), (290.0, 58.0), (292.0, 130.0), (240.0, 158.0)],
];

#[derive(Clone, Copy, Default)]
struct Car {
    ang: f32,
    v: f32,
    next: u16,
    boost: u8,
    burn: u8,
    done: u8,
    line: f32,
}

#[derive(Clone)]
pub struct Racer {
    hogs: [Hog; 4],
    cars: [Car; 4],
    map: u8,
    flip: bool,
    t: u32,
    home: u8,
    cut: u32,
}

impl Racer {
    pub fn new(c: &mut Ctx) -> Self {
        let mut s = Racer { hogs: Default::default(), cars: Default::default(), map: c.rng.below(3) as u8, flip: c.rng.below(2) == 1, t: 0, home: 0, cut: 80 * 60 };
        let (a, b) = (s.pt(N - 1), s.pt(0));
        let ang = (b.1 - a.1).atan2(b.0 - a.0);
        let first = c.rng.below(4) as usize;
        for p in 0..4 {
            let k = ((p + first) % 4) as f32;
            let back = 14.0 + (k / 2.0).floor() * 16.0;
            let side = if k as u32 % 2 == 0 { 6.0 } else { -6.0 };
            s.hogs[p].x = b.0 - ang.cos() * back - ang.sin() * side;
            s.hogs[p].y = b.1 - ang.sin() * back + ang.cos() * side;
            s.cars[p] = Car { ang, boost: 3, line: c.rng.span(-7.0, 7.0), ..Default::default() };
        }
        s
    }
    fn pt(&self, i: usize) -> (f32, f32) {
        let (x, y) = TRACKS[self.map as usize][i % N];
        if self.flip { (320.0 - x, y + 2.0) } else { (x, y + 2.0) }
    }
    fn off_road(&self, x: f32, y: f32) -> f32 {
        (0..N).map(|i| {
            let (a, b) = (self.pt(i), self.pt(i + 1));
            let (dx, dy) = (b.0 - a.0, b.1 - a.1);
            let k = (((x - a.0) * dx + (y - a.1) * dy) / (dx * dx + dy * dy)).clamp(0.0, 1.0);
            dist2(x, y, a.0 + dx * k, a.1 + dy * k)
        }).fold(1e9, f32::min).sqrt()
    }
    fn progress(&self, p: usize) -> f32 {
        let k = self.cars[p];
        let to = self.pt(k.next as usize);
        k.next as f32 * 1000.0 - self.hogs[p].d2(to.0, to.1).sqrt() + if k.done > 0 { 1e6 - k.done as f32 * 1e5 } else { 0.0 }
    }

    pub fn step(&mut self, c: &mut Ctx, ins: &[In; 4]) -> bool {
        self.t += 1;
        for p in 0..4 {
            if !c.on(p) {
                continue;
            }
            let i = ins[p];
            let mut k = self.cars[p];
            let mut h = self.hogs[p];
            k.burn = k.burn.saturating_sub(1);
            if i.hit && k.boost > 0 && k.burn == 0 && k.done == 0 {
                k.boost -= 1;
                k.burn = 45;
                c.snd(snd::DASH);
            }
            let grass = self.off_road(h.x, h.y) > HALF + 1.0;
            let go = (i.dx != 0 || i.dy != 0) && k.done == 0;
            if go {
                let want = (i.dy as f32).atan2(i.dx as f32);
                let mut d = want - k.ang;
                d -= (d / std::f32::consts::TAU).round() * std::f32::consts::TAU;
                k.ang += d.clamp(-0.085, 0.085);
                k.v += 0.055;
                h.walk = h.walk.wrapping_add(1);
            }
            let top = if k.burn > 0 { 3.1 } else { 2.15 } * if grass { 0.45 } else { 1.0 };
            if k.burn > 0 {
                k.v += 0.12;
            }
            k.v = if k.v > top { (k.v * 0.93).max(top) } else { k.v } * if go { 1.0 } else { 0.96 };
            // Drift: velocity chases the nose rather than snapping to it.
            h.vx += (k.ang.cos() * k.v - h.vx) * 0.16;
            h.vy += (k.ang.sin() * k.v - h.vy) * 0.16;
            h.x += h.vx;
            h.y += h.vy;
            h.keep_in(8.0, 21.0, 312.0, 172.0);
            let to = self.pt(k.next as usize);
            if h.d2(to.0, to.1) < 26.0 * 26.0 && k.done == 0 {
                k.next += 1;
                if k.next as usize == LAPS as usize * N + 1 {
                    self.home += 1;
                    k.done = self.home;
                    self.cut = self.cut.min(self.t + 540);
                    c.snd(if self.home == 1 { snd::WIN } else { snd::PICKUP });
                    c.burst(h.x, h.y, TEAM[p].1, 20, 2.5);
                } else if k.next as usize % N == 1 && k.next > 1 {
                    c.snd(snd::PICKUP);
                }
            }
            if k.burn > 0 && self.t % 3 == 0 {
                c.burst(h.x - h.vx * 3.0, h.y - h.vy * 3.0, GOLD, 1, 0.5);
            }
            self.cars[p] = k;
            self.hogs[p] = h;
        }
        jostle(c, &mut self.hogs, c.active, 6.0);
        for p in c.seats() {
            c.score[p] = (0..4).filter(|&q| q != p && c.on(q) && self.progress(q) < self.progress(p)).count() as i32;
        }
        self.t >= self.cut || self.home as u32 >= c.active.count_ones()
    }

    pub fn bot(&mut self, c: &mut Ctx, p: usize) -> u8 {
        let (h, k) = (self.hogs[p], self.cars[p]);
        if self.t % 80 == p as u32 * 20 {
            self.cars[p].line = c.rng.span(-10.0, 10.0);
        }
        let (a, b) = (self.pt(k.next as usize + N - 1), self.pt(k.next as usize));
        let d = dist2(a.0, a.1, b.0, b.1).sqrt();
        let (nx, ny) = (-(b.1 - a.1) / d, (b.0 - a.0) / d);
        let (tx, ty) = (b.0 + nx * k.line, b.1 + ny * k.line);
        // Pick the stick direction closest to the target heading, dithering between two
        // for in-between angles.
        let want = (ty - h.y).atan2(tx - h.x) / std::f32::consts::FRAC_PI_4 + c.rng.span(-0.42, 0.42);
        let key = [RIGHT, RIGHT | DOWN, DOWN, DOWN | LEFT, LEFT, LEFT | UP, UP, UP | RIGHT][want.round().rem_euclid(8.0) as usize % 8];
        let long = d > 60.0 && h.d2(b.0, b.1) > 2500.0;
        // Everybody lifts off now and then.
        if (self.t / 9 + p as u32 * 5) % 23 == 0 {
            return 0;
        }
        key | if long && k.boost > 0 && c.rng.below(140) == 0 { FIRE } else { 0 }
    }

    pub fn at(&self, p: usize) -> Option<(f32, f32)> {
        Some((self.hogs[p].x, self.hogs[p].y))
    }
    pub fn clock(&self) -> Option<u32> {
        (self.home > 0).then(|| self.cut.saturating_sub(self.t))
    }
    pub fn draw(&self, g: &mut Gfx, c: &Ctx) {
        tiles(g, 16, 0x4E9A3A, 0x468E34);
        for (r, col) in [(HALF + 4.0, INK), (HALF + 3.0, CREAM), (HALF, 0x4A4A58)] {
            for i in 0..N {
                let (a, b) = (self.pt(i), self.pt(i + 1));
                let n = (dist2(a.0, a.1, b.0, b.1).sqrt() / 4.0) as i32 + 1;
                for k in 0..n {
                    let t = k as f32 / n as f32;
                    let kerb = if col == CREAM && (k / 2 + i as i32) % 2 == 0 { RED } else { col };
                    g.disc(a.0 + (b.0 - a.0) * t, a.1 + (b.1 - a.1) * t, r, kerb);
                }
            }
        }
        for i in 0..N {
            let (a, b) = (self.pt(i), self.pt(i + 1));
            for k in [0.2, 0.5, 0.8] {
                g.rect((a.0 + (b.0 - a.0) * k) as i32 - 1, (a.1 + (b.1 - a.1) * k) as i32 - 1, 3, 2, 0x8A8A9C);
            }
        }
        let (a, b) = (self.pt(N - 1), self.pt(0));
        let ang = (b.1 - a.1).atan2(b.0 - a.0);
        for k in -7..7 {
            for j in 0..2 {
                let (s, f) = (k as f32 * 2.0, j as f32 * 3.0);
                let (x, y) = (b.0 - ang.sin() * s + ang.cos() * f, b.1 + ang.cos() * s + ang.sin() * f);
                g.rect(x as i32, y as i32, 3, 3, if (k + j) % 2 == 0 { CREAM } else { INK });
            }
        }
        for p in c.seats() {
            let (h, k) = (self.hogs[p], self.cars[p]);
            let (co, si) = (k.ang.cos(), k.ang.sin());
            let (d, m, l) = TEAM[p];
            let at = |f: f32, s: f32| (h.x + co * f - si * s, h.y + si * f + co * s);
            for (f, s) in [(4.0, 5.0), (4.0, -5.0), (-5.0, 5.0), (-5.0, -5.0)] {
                let (x, y) = at(f, s);
                g.disc(x, y, 2.4, INK);
            }
            for i in -7..8 {
                let (x, y) = at(i as f32, 0.0);
                g.disc(x, y, 4.6 - (i as f32).abs() * 0.18, if i > 4 { l } else if i < -5 { d } else { m });
            }
            let (x, y) = at(-1.0, 0.0);
            head(g, x as i32 - 6, y as i32 - 9, p);
            for n in 0..k.boost as i32 {
                g.rect(h.x as i32 - 4 + n * 3, h.y as i32 + 10, 2, 2, GOLD);
            }
            if k.done == 0 {
                let lap = (k.next.saturating_sub(1) / N as u16 + 1).min(LAPS);
                g.title(h.x as i32, h.y as i32 - 19, &lap.to_string(), l, 1);
            }
        }
    }
}

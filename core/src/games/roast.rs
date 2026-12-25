//! SPIT ROAST: hop the spit, or become dinner.
use super::kit::*;
use super::steer;
use crate::gfx::*;
use crate::sim::*;

const CX: f32 = 160.0;
const CY: f32 = 98.0;
const RX: f32 = 116.0;
const RY: f32 = 62.0;

#[derive(Clone)]
pub struct Roast {
    hogs: [Hog; 4],
    z: [f32; 4],
    vz: [f32; 4],
    nerve: [u8; 4],
    out: [(f32, f32, f32, f32, u8); 4],
    st: Standing,
    ang: f32,
    spin: f32,
    arms: u8,
    t: u32,
}

impl Roast {
    pub fn new(c: &mut Ctx) -> Self {
        let dir = if c.rng.below(2) == 0 { 1.0 } else { -1.0 };
        Roast { hogs: ring(c, CX, CY, 78.0, 42.0), z: [0.0; 4], vz: [0.0; 4], nerve: [0; 4], out: Default::default(), st: Standing::new(c), ang: 0.0, spin: 0.018 * dir, arms: 1, t: 0 }
    }
    /// Unsquashed plate coordinates, -1..1.
    fn flat(x: f32, y: f32) -> (f32, f32) {
        ((x - CX) / RX, (y - CY) / RY)
    }

    pub fn step(&mut self, c: &mut Ctx, ins: &[In; 4]) -> bool {
        self.t += 1;
        self.spin = self.spin.signum() * (self.spin.abs() + 0.000022).min(0.085);
        if self.t % 420 == 0 {
            self.spin = -self.spin;
            c.snd(snd::ROUND);
        }
        if self.t == 900 {
            self.arms = 2;
            c.snd(snd::GO);
        }
        self.ang += self.spin;
        let mut died = 0;
        for p in 0..4 {
            self.out[p].4 = self.out[p].4.saturating_sub(1);
            self.out[p].0 += self.out[p].2;
            self.out[p].1 += self.out[p].3;
            if !self.st.has(p) {
                continue;
            }
            let h = &mut self.hogs[p];
            h.tick();
            h.slide(&ins[p], 0.2, 0.86);
            let (u, v) = Self::flat(h.x, h.y);
            let r = (u * u + v * v).sqrt().max(0.01);
            let k = r.clamp(0.2, 0.93) / r;
            (h.x, h.y) = (CX + u * k * RX, CY + v * k * RY);
            if ins[p].hit && self.z[p] == 0.0 {
                self.vz[p] = 2.5;
                c.snd(snd::HOP);
            }
            self.vz[p] -= 0.17;
            self.z[p] = (self.z[p] + self.vz[p]).max(0.0);
            for a in 0..self.arms {
                let t = self.ang + a as f32 * std::f32::consts::FRAC_PI_2;
                let off = (u * t.sin() - v * t.cos()).abs();
                if off < 0.045 && self.z[p] < 6.0 && self.t > 20 {
                    died |= 1 << p;
                    let s = self.spin.signum() * 3.4;
                    self.out[p] = (self.hogs[p].x, self.hogs[p].y, -v / r * s + u, u / r * s - 2.2, 45);
                    splat(c, self.hogs[p].x, self.hogs[p].y, p);
                    break;
                }
            }
        }
        jostle(c, &mut self.hogs, self.st.alive, 6.5);
        self.st.settle(c, died)
    }

    pub fn bot(&mut self, c: &mut Ctx, p: usize) -> u8 {
        if !self.st.has(p) {
            return 0;
        }
        let h = self.hogs[p];
        let (u, v) = Self::flat(h.x, h.y);
        let me = v.atan2(u);
        let mut eta = 999.0f32;
        for a in 0..self.arms {
            let gap = (me - self.ang - a as f32 * std::f32::consts::FRAC_PI_2) * self.spin.signum();
            eta = eta.min(gap.rem_euclid(std::f32::consts::PI) / self.spin.abs());
        }
        if h.think == 0 {
            // Reaction window for the next pass. Low numbers are too late.
            self.nerve[p] = 6 + c.rng.below(9) as u8 - if c.rng.below(9) == 0 { 6 } else { 0 };
            self.hogs[p].think = 1;
        }
        if self.z[p] > 0.0 {
            self.hogs[p].think = 0;
        }
        let drift = if self.t % 90 < 30 { steer(CX + (me + 0.8).cos() * 74.0 - h.x, CY + (me + 0.8).sin() * 40.0 - h.y) } else { 0 };
        drift | if eta < self.nerve[p] as f32 { FIRE } else { 0 }
    }

    pub fn at(&self, p: usize) -> Option<(f32, f32)> {
        self.st.has(p).then(|| (self.hogs[p].x, self.hogs[p].y))
    }
    pub fn clock(&self) -> Option<u32> {
        None
    }
    pub fn draw(&self, g: &mut Gfx, c: &Ctx) {
        g.rect(-8, HUD, W + 16, H, 0x3A1010);
        for k in 0..60i32 {
            let y = 178 - (k * 37 + c.frame as i32 * (1 + k % 3)) % 170;
            g.rect(k * 71 % W + ((y / 9 + k) % 3), y, 2, 2, [0xFF7A1A, 0xB03010, GOLD][(k % 3) as usize]);
        }
        for i in 0..9 {
            g.oval(CX, CY + 9.0 - i as f32, RX + 6.0, RY + 5.0, if i < 7 { 0x30303C } else { 0x8C8CA0 });
        }
        g.oval(CX, CY, RX + 2.0, RY + 2.0, 0x565668);
        g.oval(CX, CY, RX - 12.0, RY - 7.0, 0x616176);
        let order = {
            let mut o = [0usize, 1, 2, 3];
            o.sort_by(|&a, &b| self.hogs[a].y.total_cmp(&self.hogs[b].y));
            o
        };
        let arm = |g: &mut Gfx, front: bool| {
            for a in 0..self.arms * 2 {
                let t = self.ang + a as f32 * std::f32::consts::PI / self.arms as f32;
                if (t.sin() > 0.0) != front {
                    continue;
                }
                for k in 3..40 {
                    let r = k as f32 / 40.0;
                    let (x, y) = (CX + t.cos() * RX * r, CY + t.sin() * RY * r);
                    g.disc(x, y + 3.0, 2.5, 0x3A3A48);
                    g.disc(x, y - 3.0, 3.0, if k % 6 < 3 { RED } else { CREAM });
                }
            }
        };
        let hog = |g: &mut Gfx, p: usize| {
            if self.st.has(p) {
                self.hogs[p].draw(g, c, p, self.z[p]);
            }
        };
        order.iter().filter(|&&p| self.hogs[p].y < CY).for_each(|&p| hog(g, p));
        arm(g, false);
        g.rect(CX as i32 - 6, CY as i32 - 22, 12, 26, INK);
        g.rect(CX as i32 - 5, CY as i32 - 21, 10, 24, 0xB9C4D0);
        g.rect(CX as i32 - 5, CY as i32 - 21, 3, 24, 0xEAF2FF);
        arm(g, true);
        order.iter().filter(|&&p| self.hogs[p].y >= CY).for_each(|&p| hog(g, p));
        for (p, o) in self.out.iter().enumerate().filter(|(_, o)| o.4 > 0) {
            pig(g, o.0, o.1, p, c.frame / 3 % 2 == 0, Some(c.frame * 4));
        }
    }
}

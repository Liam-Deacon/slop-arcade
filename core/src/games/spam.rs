//! SPAM FILTER: unsubscribe with your feet.
use super::kit::*;
use super::steer;
use crate::gfx::*;
use crate::sim::*;

#[derive(Clone, Copy, Default)]
struct Mail {
    on: bool,
    big: bool,
    x: f32,
    y: f32,
    vx: f32,
    vy: f32,
}

#[derive(Clone)]
pub struct Spam {
    hogs: [Hog; 4],
    mail: [Mail; 72],
    st: Standing,
    t: u32,
}

impl Spam {
    pub fn new(c: &mut Ctx) -> Self {
        Spam { hogs: ring(c, 160.0, 96.0, 50.0, 30.0), mail: [Mail::default(); 72], st: Standing::new(c), t: 0 }
    }

    fn post(&mut self, c: &mut Ctx) {
        let (x, y) = match c.rng.below(4) {
            0 => (-10.0, c.rng.span(20.0, 172.0)),
            1 => (330.0, c.rng.span(20.0, 172.0)),
            2 => (c.rng.span(8.0, 312.0), 4.0),
            _ => (c.rng.span(8.0, 312.0), 190.0),
        };
        let live: Vec<usize> = (0..4).filter(|&p| self.st.has(p)).collect();
        // Half the post is addressed to somebody, half just blows through.
        let (tx, ty) = if c.rng.below(2) == 0 && !live.is_empty() {
            let h = self.hogs[live[c.rng.below(live.len() as u32) as usize]];
            (h.x, h.y)
        } else {
            (c.rng.span(60.0, 260.0), c.rng.span(50.0, 140.0))
        };
        let d = ((tx - x).powi(2) + (ty - y).powi(2)).sqrt().max(1.0);
        let big = c.rng.below(9) == 0;
        let v = (1.1 + self.t as f32 / 1500.0).min(2.6) * if big { 0.6 } else { c.rng.span(0.85, 1.2) };
        if let Some(m) = self.mail.iter_mut().find(|m| !m.on) {
            *m = Mail { on: true, big, x, y, vx: (tx - x) / d * v, vy: (ty - y) / d * v };
        }
    }

    pub fn step(&mut self, c: &mut Ctx, ins: &[In; 4]) -> bool {
        self.t += 1;
        let gap = 26u32.saturating_sub(self.t / 75).max(5);
        if self.t % gap == 0 {
            self.post(c);
        }
        for m in self.mail.iter_mut().filter(|m| m.on) {
            m.x += m.vx;
            m.y += m.vy;
            m.on = m.x > -20.0 && m.x < 340.0 && m.y > -10.0 && m.y < 200.0;
        }
        let mut died = 0;
        for p in 0..4 {
            if !self.st.has(p) {
                continue;
            }
            let h = &mut self.hogs[p];
            h.tick();
            if ins[p].hit && h.cd == 0 && (ins[p].dx != 0 || ins[p].dy != 0) {
                h.dash = 16;
                h.cd = 100;
                c.snd(snd::DASH);
            }
            h.stroll(&ins[p], if h.dash > 0 { 3.0 } else { 1.55 });
            h.keep_in(7.0, 21.0, 313.0, 172.0);
            let h = *h;
            if h.dash == 0 && self.mail.iter().any(|m| m.on && h.d2(m.x, m.y) < if m.big { 190.0 } else { 72.0 }) {
                died |= 1 << p;
                splat(c, h.x, h.y, p);
            }
        }
        self.st.settle(c, died)
    }

    pub fn bot(&mut self, c: &mut Ctx, p: usize) -> u8 {
        if !self.st.has(p) {
            return 0;
        }
        let h = self.hogs[p];
        if h.think > 0 {
            self.hogs[p].think -= 1;
            return steer(h.tx, h.ty);
        }
        let (mut fx, mut fy) = ((160.0 - h.x) * 0.006, (96.0 - h.y) * 0.010);
        let mut panic = false;
        for m in self.mail.iter().filter(|m| m.on) {
            let (rx, ry) = (h.x - m.x, h.y - m.y);
            let v = (m.vx * m.vx + m.vy * m.vy).sqrt();
            let ahead = (rx * m.vx + ry * m.vy) / v;
            let side = (rx * m.vy - ry * m.vx) / v;
            let room = if m.big { 22.0 } else { 15.0 };
            if ahead > -4.0 && ahead < 58.0 && side.abs() < room {
                let w = (room - side.abs()) / (ahead.max(4.0)) * 1.6;
                let s = if side >= 0.0 { 1.0 } else { -1.0 };
                fx += m.vy / v * s * w;
                fy -= m.vx / v * s * w;
                panic |= ahead < 14.0 && side.abs() < 7.0;
            }
        }
        self.hogs[p].tx = fx;
        self.hogs[p].ty = fy;
        self.hogs[p].think = 3 + c.rng.below(5) as u8;
        if fx.abs() + fy.abs() < 0.25 {
            (self.hogs[p].tx, self.hogs[p].ty) = (0.0, 0.0);
            return 0;
        }
        steer(fx, fy) | if panic && c.rng.below(3) == 0 { FIRE } else { 0 }
    }

    pub fn at(&self, p: usize) -> Option<(f32, f32)> {
        self.st.has(p).then(|| (self.hogs[p].x, self.hogs[p].y))
    }
    pub fn clock(&self) -> Option<u32> {
        None
    }
    pub fn draw(&self, g: &mut Gfx, c: &Ctx) {
        g.rect(-8, HUD, W + 16, H, 0xDCE6F2);
        for y in 0..11 {
            g.rect(0, HUD + y * 16, W, 1, 0xBFD0E4);
            g.rect(6, HUD + 5 + y * 16, 6, 6, 0xB4C6DC);
            g.rect(20, HUD + 7 + y * 16, 40 + y * 37 % 60, 2, 0xC4D3E6);
            g.rect(110, HUD + 7 + y * 16, 70 + y * 53 % 110, 2, 0xCEDBEB);
        }
        for p in (0..4).filter(|&p| self.st.has(p)) {
            let h = self.hogs[p];
            if h.dash > 0 {
                g.disc(h.x, h.y, 9.0, TEAM[p].2);
            }
            h.draw(g, c, p, 0.0);
            h.meter(g, 100);
        }
        for m in self.mail.iter().filter(|m| m.on) {
            let k = if m.big { 2 } else { 1 };
            let (x, y) = (m.x as i32 - 6 * k, m.y as i32 - 4 * k);
            g.rect(x - 1, y - 1, 12 * k + 2, 8 * k + 2, INK);
            g.rect(x, y, 12 * k, 8 * k, if m.big { 0xFFB0B8 } else { 0xFFFFFF });
            for i in 0..6 * k {
                g.rect(x + i, y + i * 2 / 3, 1, 1, RED);
                g.rect(x + 12 * k - 1 - i, y + i * 2 / 3, 1, 1, RED);
            }
            if m.big {
                g.text(x + 4, y + 8, "WIN", RED);
            }
        }
    }
}

//! Deterministic helpers. Every peer runs this exact wasm binary, and wasm float
//! maths is IEEE-exact, so f32 is safe in the simulation. Never use wall time or
//! host randomness in here.

#[derive(Clone, Copy)]
pub struct Rng(pub u32);

impl Rng {
    pub fn new(seed: u32) -> Self {
        let mut r = Rng(seed ^ 0x9E37_79B9);
        if r.0 == 0 {
            r.0 = 0x51_0B;
        }
        for _ in 0..4 {
            r.next();
        }
        r
    }
    pub fn next(&mut self) -> u32 {
        let mut x = self.0;
        x ^= x << 13;
        x ^= x >> 17;
        x ^= x << 5;
        self.0 = x;
        x.wrapping_mul(0x9E37_79B1) >> 3
    }
    pub fn below(&mut self, n: u32) -> u32 {
        self.next() % n
    }
    /// 0.0..1.0
    pub fn unit(&mut self) -> f32 {
        (self.next() & 0xFFFF) as f32 / 65536.0
    }
    pub fn span(&mut self, a: f32, b: f32) -> f32 {
        a + (b - a) * self.unit()
    }
}

pub struct Digest(pub u32);

impl Digest {
    pub fn u(&mut self, v: u32) {
        self.0 = (self.0 ^ v).wrapping_mul(0x0100_0193).rotate_left(5);
    }
    pub fn f(&mut self, v: f32) {
        self.u(v.to_bits());
    }
}

pub fn dist2(ax: f32, ay: f32, bx: f32, by: f32) -> f32 {
    (ax - bx) * (ax - bx) + (ay - by) * (ay - by)
}

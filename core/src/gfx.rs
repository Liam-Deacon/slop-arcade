//! Software renderer: 320x180 RGBA framebuffer that JS only has to blit.

pub const W: i32 = 320;
pub const H: i32 = 180;
/// Height of the score strip at the top of the screen.
pub const HUD: i32 = 12;

pub const INK: u32 = 0x170B1F;
pub const PLUM: u32 = 0x2A1638;
pub const PLUM2: u32 = 0x3A2050;
pub const CREAM: u32 = 0xFFF1D6;
pub const GREY: u32 = 0x8C7A9C;
pub const SLOP: u32 = 0x9BE22D;
pub const RED: u32 = 0xFF3B4E;
pub const GOLD: u32 = 0xFFD23F;

/// (dark, main, light) per player slot.
pub const TEAM: [(u32, u32, u32); 4] = [
    (0xB02E6C, 0xFF6FAE, 0xFFC0DC),
    (0x4A8412, 0x9BE22D, 0xDCFF8C),
    (0x146AA8, 0x38C6FF, 0xB0EEFF),
    (0xB05400, 0xFFA024, 0xFFDC90),
];

const FONT: [[u8; 5]; 59] = [
    [0x00, 0x00, 0x00, 0x00, 0x00],
    [0x00, 0x00, 0x5F, 0x00, 0x00],
    [0x00, 0x07, 0x00, 0x07, 0x00],
    [0x14, 0x7F, 0x14, 0x7F, 0x14],
    [0x24, 0x2A, 0x7F, 0x2A, 0x12],
    [0x23, 0x13, 0x08, 0x64, 0x62],
    [0x36, 0x49, 0x56, 0x20, 0x50],
    [0x00, 0x00, 0x07, 0x00, 0x00],
    [0x00, 0x1C, 0x22, 0x41, 0x00],
    [0x00, 0x41, 0x22, 0x1C, 0x00],
    [0x2A, 0x1C, 0x7F, 0x1C, 0x2A],
    [0x08, 0x08, 0x3E, 0x08, 0x08],
    [0x00, 0x40, 0x30, 0x00, 0x00],
    [0x08, 0x08, 0x08, 0x08, 0x08],
    [0x00, 0x00, 0x60, 0x60, 0x00],
    [0x20, 0x10, 0x08, 0x04, 0x02],
    [0x3E, 0x51, 0x49, 0x45, 0x3E],
    [0x00, 0x42, 0x7F, 0x40, 0x00],
    [0x72, 0x49, 0x49, 0x49, 0x46],
    [0x21, 0x41, 0x49, 0x4D, 0x33],
    [0x18, 0x14, 0x12, 0x7F, 0x10],
    [0x27, 0x45, 0x45, 0x45, 0x39],
    [0x3C, 0x4A, 0x49, 0x49, 0x31],
    [0x41, 0x21, 0x11, 0x09, 0x07],
    [0x36, 0x49, 0x49, 0x49, 0x36],
    [0x46, 0x49, 0x49, 0x29, 0x1E],
    [0x00, 0x00, 0x14, 0x00, 0x00],
    [0x00, 0x40, 0x34, 0x00, 0x00],
    [0x00, 0x08, 0x14, 0x22, 0x41],
    [0x14, 0x14, 0x14, 0x14, 0x14],
    [0x00, 0x41, 0x22, 0x14, 0x08],
    [0x02, 0x01, 0x59, 0x09, 0x06],
    [0x3E, 0x41, 0x5D, 0x59, 0x4E],
    [0x7C, 0x12, 0x11, 0x12, 0x7C],
    [0x7F, 0x49, 0x49, 0x49, 0x36],
    [0x3E, 0x41, 0x41, 0x41, 0x22],
    [0x7F, 0x41, 0x41, 0x41, 0x3E],
    [0x7F, 0x49, 0x49, 0x49, 0x41],
    [0x7F, 0x09, 0x09, 0x09, 0x01],
    [0x3E, 0x41, 0x41, 0x51, 0x73],
    [0x7F, 0x08, 0x08, 0x08, 0x7F],
    [0x00, 0x41, 0x7F, 0x41, 0x00],
    [0x20, 0x40, 0x41, 0x3F, 0x01],
    [0x7F, 0x08, 0x14, 0x22, 0x41],
    [0x7F, 0x40, 0x40, 0x40, 0x40],
    [0x7F, 0x02, 0x1C, 0x02, 0x7F],
    [0x7F, 0x04, 0x08, 0x10, 0x7F],
    [0x3E, 0x41, 0x41, 0x41, 0x3E],
    [0x7F, 0x09, 0x09, 0x09, 0x06],
    [0x3E, 0x41, 0x51, 0x21, 0x5E],
    [0x7F, 0x09, 0x19, 0x29, 0x46],
    [0x26, 0x49, 0x49, 0x49, 0x32],
    [0x03, 0x01, 0x7F, 0x01, 0x03],
    [0x3F, 0x40, 0x40, 0x40, 0x3F],
    [0x1F, 0x20, 0x40, 0x20, 0x1F],
    [0x3F, 0x40, 0x38, 0x40, 0x3F],
    [0x63, 0x14, 0x08, 0x14, 0x63],
    [0x03, 0x04, 0x78, 0x04, 0x03],
    [0x61, 0x59, 0x49, 0x4D, 0x43],
];

fn glyph(ch: u8) -> &'static [u8; 5] {
    let c = ch.to_ascii_uppercase();
    if (0x20..0x20 + 59).contains(&c) {
        &FONT[(c - 0x20) as usize]
    } else {
        &FONT[31]
    }
}

fn abgr(rgb: u32) -> u32 {
    0xFF00_0000 | (rgb & 0xFF) << 16 | (rgb & 0xFF00) | (rgb >> 16 & 0xFF)
}

pub fn mix(a: u32, b: u32, t: f32) -> u32 {
    let l = |s: u32| {
        let (x, y) = ((a >> s & 255) as f32, (b >> s & 255) as f32);
        ((x + (y - x) * t) as u32 & 255) << s
    };
    l(16) | l(8) | l(0)
}

pub struct Gfx {
    pub fb: Vec<u32>,
    pub w: i32,
    pub h: i32,
    pub ox: i32,
    pub oy: i32,
}

impl Gfx {
    pub fn new(w: i32, h: i32) -> Self {
        Gfx { fb: vec![0; (w * h) as usize], w, h, ox: 0, oy: 0 }
    }
    pub fn clear(&mut self, c: u32) {
        self.fb.fill(abgr(c));
    }
    pub fn wipe(&mut self) {
        self.fb.fill(0);
    }
    pub fn px(&mut self, x: i32, y: i32, c: u32) {
        let (x, y) = (x + self.ox, y + self.oy);
        if x >= 0 && y >= 0 && x < self.w && y < self.h {
            self.fb[(y * self.w + x) as usize] = abgr(c);
        }
    }
    pub fn rect(&mut self, x: i32, y: i32, w: i32, h: i32, c: u32) {
        let (x0, y0) = ((x + self.ox).max(0), (y + self.oy).max(0));
        let (x1, y1) = ((x + self.ox + w).min(self.w), (y + self.oy + h).min(self.h));
        if x0 >= x1 {
            return;
        }
        let c = abgr(c);
        for yy in y0..y1 {
            let r = (yy * self.w) as usize;
            self.fb[r + x0 as usize..r + x1 as usize].fill(c);
        }
    }
    pub fn frame(&mut self, x: i32, y: i32, w: i32, h: i32, c: u32) {
        self.rect(x, y, w, 1, c);
        self.rect(x, y + h - 1, w, 1, c);
        self.rect(x, y, 1, h, c);
        self.rect(x + w - 1, y, 1, h, c);
    }
    pub fn oval(&mut self, cx: f32, cy: f32, rx: f32, ry: f32, c: u32) {
        if rx <= 0.0 || ry <= 0.0 {
            return;
        }
        for y in (cy - ry) as i32..=(cy + ry) as i32 {
            let dy = (y as f32 - cy) / ry;
            let k = 1.0 - dy * dy;
            if k > 0.0 {
                let hw = rx * k.sqrt();
                let x0 = (cx - hw + 0.5) as i32;
                self.rect(x0, y, (cx + hw + 0.5) as i32 - x0, 1, c);
            }
        }
    }
    pub fn disc(&mut self, cx: f32, cy: f32, r: f32, c: u32) {
        self.oval(cx, cy, r, r, c);
    }
    /// Checkerboard dim, the cheap retro way to push the background back.
    pub fn dim(&mut self, y0: i32, y1: i32) {
        for y in y0.max(0)..y1.min(self.h) {
            for x in 0..self.w {
                let i = (y * self.w + x) as usize;
                let v = self.fb[i];
                self.fb[i] = if (x + y) & 1 == 0 {
                    0xFF00_0000 | (v >> 2 & 0x003F_3F3F)
                } else {
                    0xFF00_0000 | (v >> 1 & 0x007F_7F7F)
                };
            }
        }
    }
    pub fn text(&mut self, x: i32, y: i32, s: &str, c: u32) {
        self.big(x, y, s, c, 1);
    }
    pub fn big(&mut self, x: i32, y: i32, s: &str, c: u32, k: i32) {
        for (i, ch) in s.bytes().enumerate() {
            let gl = glyph(ch);
            for (cx, bits) in gl.iter().enumerate() {
                for cy in 0..7 {
                    if bits >> cy & 1 == 1 {
                        self.rect(x + (i as i32 * 6 + cx as i32) * k, y + cy * k, k, k, c);
                    }
                }
            }
        }
    }
    pub fn width(s: &str, k: i32) -> i32 {
        (s.len() as i32 * 6 - 1) * k
    }
    /// Centred text with a chunky dark outline so it reads on any background.
    pub fn title(&mut self, cx: i32, y: i32, s: &str, c: u32, k: i32) {
        let x = cx - Self::width(s, k) / 2;
        for dy in -1..=1 {
            for dx in -1..=1 {
                self.big(x + dx, y + dy, s, INK, k);
            }
        }
        self.big(x + k.min(2) - 1, y + k.min(2), s, INK, k);
        self.big(x, y, s, c, k);
    }
    pub fn art(&mut self, art: &[&str], x: i32, y: i32, flip: bool, pal: impl Fn(u8) -> Option<u32>) {
        for (yy, row) in art.iter().enumerate() {
            let w = row.len() as i32;
            for (xx, ch) in row.bytes().enumerate() {
                if let Some(c) = pal(ch) {
                    let xx = if flip { w - 1 - xx as i32 } else { xx as i32 };
                    self.px(x + xx, y + yy as i32, c);
                }
            }
        }
    }
}

const PIG_BODY: [&str; 9] = [
    "........oo.oo.",
    ".......odbobdo",
    "..ooooobbbbbbo",
    ".olllbbbbkbbko",
    "tobbbbbbblpppo",
    ".obbbbbbbbpkpk",
    "tobbbbbbbbpppo",
    ".obbbbbbbbbbo.",
    ".odbbbbbbbbo..",
];
const LEGS: [[&str; 3]; 3] = [
    ["..obdoobdo....", "..obdoobdo....", "...oo..oo....."],
    [".obdo..obdo...", ".oboo...odo...", "..o......o...."],
    ["...obdbdo.....", "...oobdo......", ".....oo......."],
];
const HEAD: [&str; 12] = [
    ".oo......oo.",
    "odbo.oo.obdo",
    "odbboooobbdo",
    ".obbllllbbo.",
    "obbbbbbbbbbo",
    "obkkbbbbkkbo",
    "obkwbbbbkwbo",
    "obbppppppbbo",
    "obbpkppkpbbo",
    ".obppppppbo.",
    "..obbbbbbo..",
    "...oooooo...",
];

fn pig_pal(ch: u8, p: usize) -> Option<u32> {
    let (d, m, l) = TEAM[p];
    Some(match ch {
        b'o' => INK,
        b'k' => 0x241030,
        b'w' => 0xFFFFFF,
        b'b' => m,
        b'd' => d,
        b'l' => l,
        b'p' => mix(l, 0xFFFFFF, 0.25),
        b't' => d,
        _ => return None,
    })
}

/// Side-on pig centred on (x, y). `walk` is a free-running counter, `None` = idle.
pub fn pig(g: &mut Gfx, x: f32, y: f32, p: usize, left: bool, walk: Option<u32>) {
    let (x, y) = (x as i32 - 7, y as i32 - 7);
    let f = match walk {
        None => 0,
        Some(w) => 1 + (w / 5 % 2) as usize,
    };
    let bob = if f == 2 { 1 } else { 0 };
    g.art(&LEGS[f], x, y + 9, left, |c| pig_pal(c, p));
    g.art(&PIG_BODY, x, y + bob, left, |c| pig_pal(c, p));
    hat(g, if left { x + 1 } else { x + 8 }, y + bob, p);
}

/// Each slot wears something different, so colour is never the only cue.
fn hat(g: &mut Gfx, x: i32, y: i32, p: usize) {
    match p {
        0 => {
            g.rect(x, y - 1, 2, 3, RED);
            g.rect(x + 3, y - 1, 2, 3, RED);
            g.px(x + 2, y, CREAM);
        }
        1 => {
            g.rect(x, y - 2, 5, 3, 0x7A3FD0);
            g.rect(x - 1, y + 1, 7, 1, 0x4A2090);
        }
        2 => {
            g.rect(x, y - 1, 5, 2, GOLD);
            g.px(x, y - 2, GOLD);
            g.px(x + 2, y - 2, GOLD);
            g.px(x + 4, y - 2, GOLD);
        }
        _ => {
            g.rect(x - 1, y - 2, 1, 3, CREAM);
            g.rect(x + 5, y - 2, 1, 3, CREAM);
            g.rect(x, y + 1, 5, 1, CREAM);
        }
    }
}

pub fn head(g: &mut Gfx, x: i32, y: i32, p: usize) {
    g.art(&HEAD, x, y, false, |c| pig_pal(c, p));
    hat(g, x + 4, y + 1, p);
}

/// Dripping logo for the menu. Drawn on a transparent surface.
pub fn logo(g: &mut Gfx, t: u32) {
    g.wipe();
    let draw = |g: &mut Gfx, dx: i32, dy: i32, c: u32| g.big(8 + dx, 4 + dy, "SLOP", c, 7);
    for (dx, dy) in [(-2, 0), (2, 0), (0, -2), (0, 2), (-2, -2), (2, 2), (2, -2), (-2, 2), (0, 5), (2, 5), (-2, 5)] {
        draw(g, dx, dy, INK);
    }
    draw(g, 0, 3, 0x4A8412);
    draw(g, 0, 0, SLOP);
    // Highlights and drips follow the underside of the letters.
    for x in 8..174i32 {
        let col = ((x * 37) ^ (x / 7 * 91)) & 63;
        let on = |g: &Gfx, y: i32| g.fb[(y * g.w + x) as usize] == abgr(SLOP);
        let tops: Vec<i32> = (4..54).filter(|&y| on(g, y) && !on(g, y - 1)).collect();
        for y in tops {
            g.px(x, y, 0xDCFF8C);
        }
        if col < 11 && x % 3 == 0 {
            let speed = 0.012 + col as f32 * 0.002;
            let ph = (t as f32 * speed + col as f32 * 0.7) % 1.6;
            let len = (ph.min(1.0) * (6.0 + col as f32)) as i32;
            if let Some(y0) = (8..56).rev().find(|&y| on(g, y)) {
                for i in 0..len {
                    g.rect(x, y0 + i, 2, 1, SLOP);
                }
                g.rect(x - 1, y0 + len, 4, 3, SLOP);
                g.px(x, y0 + len, 0xDCFF8C);
            }
        }
    }
    let wob = ((t as f32 * 0.05).sin() * 1.5) as i32;
    g.title(91, 67 + wob, "ARCADE", 0xFF6FAE, 3);
}

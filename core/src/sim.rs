//! The deterministic world: match flow, scoring, effects, and dispatch to games.
use crate::gfx::*;
use crate::util::{Digest, Rng};

pub const UP: u8 = 1;
pub const DOWN: u8 = 2;
pub const LEFT: u8 = 4;
pub const RIGHT: u8 = 8;
pub const FIRE: u8 = 16;
/// Set on a slot's input when the host has handed that pig to the computer.
pub const BOT: u8 = 128;

/// Six random games.
pub const CUP: u32 = 100;
/// Every game there is.
pub const MEGA: u32 = 101;
/// One game, chosen by the seed.
pub const LUCKY: u32 = 102;
const CUP_LEGS: usize = 6;

/// Sound effects are a bitmask per frame so rollback can replay without repeats.
pub mod snd {
    pub const COUNT: u32 = 0;
    pub const GO: u32 = 1;
    pub const SPLAT: u32 = 2;
    pub const THROW: u32 = 3;
    pub const HIT: u32 = 4;
    pub const PICKUP: u32 = 5;
    pub const HOP: u32 = 6;
    pub const DIE: u32 = 7;
    pub const DASH: u32 = 8;
    pub const BUMP: u32 = 9;
    pub const FALL: u32 = 10;
    pub const BOOM: u32 = 11;
    pub const PLACE: u32 = 12;
    pub const SHOOT: u32 = 13;
    pub const KILL: u32 = 14;
    pub const OINK: u32 = 15;
    pub const WIN: u32 = 16;
    pub const ROUND: u32 = 17;
    pub const TICK: u32 = 18;
    pub const BOUNCE: u32 = 19;
    pub const N: u32 = 20;
}

#[derive(Clone, Copy, Default)]
pub struct In {
    pub dx: i32,
    pub dy: i32,
    pub fire: bool,
    pub hit: bool,
    /// Buttons that went down this frame.
    pub tap: u8,
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Phase {
    Title,
    Count,
    Play,
    RoundEnd,
    Podium,
    Final,
    Done,
}

#[derive(Clone, Copy)]
pub struct Part {
    x: f32,
    y: f32,
    vx: f32,
    vy: f32,
    life: u8,
    size: u8,
    col: u32,
}

const PARTS: usize = 96;

/// Everything games share. Cloned for every rollback snapshot, so keep it flat.
#[derive(Clone)]
pub struct Ctx {
    pub rng: Rng,
    pub frame: u32,
    pub t: u32,
    pub phase: Phase,
    pub active: u8,
    pub score: [i32; 4],
    pub cup: [i32; 4],
    pub place: [u8; 4],
    pub round: u8,
    pub sfx: u32,
    pub shake: u8,
    prev: [u8; 4],
    parts: [Part; PARTS],
    part_i: u8,
}

impl Ctx {
    /// Slots in play. Holds no borrow, so the loop body can still use the context.
    pub fn seats(&self) -> std::iter::Filter<std::ops::Range<usize>, impl FnMut(&usize) -> bool> {
        let a = self.active;
        (0..4).filter(move |p: &usize| a >> *p & 1 == 1)
    }
    pub fn on(&self, p: usize) -> bool {
        self.active >> p & 1 == 1
    }
    pub fn snd(&mut self, id: u32) {
        self.sfx |= 1 << id;
    }
    pub fn quake(&mut self, n: u8) {
        self.shake = self.shake.max(n);
    }
    pub fn burst(&mut self, x: f32, y: f32, col: u32, n: u32, speed: f32) {
        for _ in 0..n {
            let a = self.rng.unit() * std::f32::consts::TAU;
            let v = speed * (0.3 + 0.7 * self.rng.unit());
            let life = 14 + self.rng.below(20) as u8;
            let size = 1 + self.rng.below(3) as u8;
            self.parts[self.part_i as usize] =
                Part { x, y, vx: a.cos() * v, vy: a.sin() * v - 0.4, life, size, col };
            self.part_i = (self.part_i + 1) % PARTS as u8;
        }
    }
    /// Survival scoring: every pig still standing gets a point per pig that just went out.
    pub fn outlast(&mut self, alive: u8, died: u32) {
        for p in 0..4 {
            if alive >> p & 1 == 1 {
                self.score[p] += died as i32;
            }
        }
    }
    fn enter(&mut self, p: Phase) {
        self.phase = p;
        self.t = 0;
    }
}

pub struct Info {
    pub name: &'static str,
    pub how: &'static str,
    pub key: &'static str,
    pub joke: &'static str,
    pub rounds: u8,
    /// Frames of play before the picker tile's snapshot is taken.
    pub thumb: u32,
}

/// The whole cabinet list lives here. Each line is a module in games/, its struct,
/// and the title card. Order is the id used over the wire and in the picker.
macro_rules! cabinets {
    ($($m:ident $t:ident $rounds:literal $thumb:literal $name:literal $how:literal $key:literal $joke:literal)*) => {
        #[derive(Clone)]
        // Snapshots clone in place, so variants stay inline rather than boxed.
        #[allow(clippy::large_enum_variant)]
        pub enum Game { $($t(crate::games::$m::$t)),* }
        pub const INFO: &[Info] = &[$(Info { name: $name, how: $how, key: $key, joke: $joke, rounds: $rounds, thumb: $thumb }),*];
        pub const GAMES: usize = INFO.len();
        fn make(id: u8, c: &mut Ctx) -> Game {
            let makers: [fn(&mut Ctx) -> Game; GAMES] = [$(|c| Game::$t(crate::games::$m::$t::new(c))),*];
            makers[id as usize % GAMES](c)
        }
        macro_rules! each {
            ($g:expr, $v:ident => $e:expr) => { match $g { $(Game::$t($v) => $e),* } };
        }
    };
}

cabinets! {
    wash Wash 1 900 "HOG WASH" "PAINT THE FLOOR. MOST MESS WINS." "FIRE = THROW SLOP" "HAND-CRAFTED BY MACHINES"
    tails Tails 3 150 "PIGTAILS" "DON'T HIT A TAIL. LAST PIG WINS." "FIRE = HOP OVER" "INSPIRED BY EVERYTHING"
    sumo Sumo 4 80 "SUMO SWINE" "SHOVE THEM OFF THE PLATE." "FIRE = BELLY CHARGE" "NOW WITH REAL WEIGHTS"
    grenade Grenade 2 420 "HAM GRENADE" "BLOW UP CRATES. AND FRIENDS." "FIRE = DROP A HAM" "MAY CONTAIN 6 FINGERS"
    invaders Invaders 1 330 "PROMPT INVADERS" "SHOOT THE SLOP. TOP SCORE WINS." "HOLD FIRE = SHOOT" "AS A LARGE PIG MODEL..."
    pong Pong 1 300 "PORK PONG" "GUARD YOUR WALL. 4 LIVES EACH." "FIRE = SMASH HIT" "4K ULTRA TRENDING RETRO"
    crumble Crumble 3 420 "CRUMBLE" "THE FLOOR IS LEAVING. DON'T STOP." "FIRE = HOP A GAP" "TEMPORARILY LOAD-BEARING"
    roast Roast 3 200 "SPIT ROAST" "JUMP THE SPINNING SPIT." "FIRE = JUMP" "SLOW COOKED, BADLY"
    disco Disco 2 250 "DISCO SWINEFERNO" "STAND ON THE CALLED COLOUR." "FIRE = HIP BUMP" "CERTIFIED 100% VIBES"
    spam Spam 3 500 "SPAM FILTER" "DODGE THE JUNK MAIL." "FIRE = BARREL ROLL" "YOU HAVE WON A PRIZE"
    flappy Flappy 3 260 "PIGS MIGHT FLY" "MIND THE GAPS. LAST PIG WINS." "FIRE = FLAP" "PROBABILITY: LOW"
    trot Trot 3 260 "HOT TROTTERS" "JUMP THE CRATES. DUCK THE PIPES." "FIRE = JUMP  DOWN = DUCK" "FRESH FROM THE TREADMILL"
    racer Racer 1 420 "SLOP GRAND PRIX" "THREE LAPS. NO MANNERS." "FIRE = BOOST (3)" "FORMULA: UNKNOWN"
    tanks Tanks 3 300 "TANKS FOR NOTHING" "SHELLS BOUNCE. LAST PIG WINS." "FIRE = SHOOT" "YOU'RE WELCOME"
    hamst Hamst 1 500 "HAMSTEROIDS" "SHOOT HAMS. SHOOT EACH OTHER." "FIRE = SHOOT" "IN SPACE, NO ONE CAN OINK"
    joust Joust 1 400 "HOG JOUST" "LAND ON HEADS FROM ABOVE." "FIRE = FLAP" "EMOTIONAL SUPPORT LANCE"
    ball Ball 1 300 "HOG BALL" "TWO TEAMS. ONE BALL. NO RULES." "FIRE = KICK" "THE BEAUTIFUL GAME, UGLY"
    fling Fling 3 200 "SWINE FLUNG" "GRAB A BALL. HIT A PIG." "FIRE = THROW" "CONTAGIOUS FUN"
    spot Spot 1 500 "HOG THE SPOT" "NEAREST THE MIDDLE SCORES." "FIRE = BELLY CHARGE" "PRIME REAL ESTATE"
    snake Snake 1 900 "SAUSAGE LINKS" "EAT. GROW. DON'T CRASH." "HOLD FIRE = TURBO" "KNOWN ISSUE: KEEPS GROWING"
    cross Cross 1 400 "WHY DID THE PIG" "CROSS THE ROAD. THEN DO IT AGAIN." "FIRE = SPRINT" "TO TRAIN THE MODEL"
    catch Catch 1 500 "TROUGH LUCK" "CATCH LUNCH. NOT ANVILS." "FIRE = DASH" "GLUTEN: PROBABLY"
    whack Whack 1 400 "WHACK-A-BOT" "BONK THE BOTS. NOT THE BOMBS." "FIRE = BONK" "HUMAN IN THE LOOP"
    farmer Farmer 2 260 "FARMER'S LOOKING" "RUN. FREEZE WHEN HE TURNS." "HOLD FIRE = SPRINT" "NOTHING TO SEE HERE"
    draw Draw 1 200 "QUICK DRAW" "WAIT FOR 'OINK'. THEN FIRE FIRST." "FIRE = DRAW" "LATENCY IS A STATE OF MIND"
    keys Keys 1 400 "HOT KEYS" "TYPE THE ARROWS. DON'T FUMBLE." "ARROWS ONLY" "PROMPT ENGINEERING, FINALLY"
}

#[derive(Clone)]
pub struct World {
    pub c: Ctx,
    pub game: Game,
    pub id: u8,
    order: [u8; GAMES],
    leg: u8,
    legs: u8,
    bots: u8,
}

pub const TITLE_T: u32 = 170;
const COUNT_T: u32 = 108;

/// What the renderer knows that the simulation must not.
pub struct View {
    pub names: [String; 4],
    pub mine: u8,
    /// Attract mode: playfield only, no words or scores.
    pub bare: bool,
}

impl World {
    pub fn new(seed: u32, mode: u32, active: u8, bots: u8) -> Self {
        let mut c = Ctx {
            rng: Rng::new(seed),
            frame: 0,
            t: 0,
            phase: Phase::Title,
            active,
            score: [0; 4],
            cup: [0; 4],
            place: [0; 4],
            round: 0,
            sfx: 0,
            shake: 0,
            prev: [0; 4],
            parts: [Part { x: 0.0, y: 0.0, vx: 0.0, vy: 0.0, life: 0, size: 0, col: 0 }; PARTS],
            part_i: 0,
        };
        let mut order: [u8; GAMES] = std::array::from_fn(|i| i as u8);
        let legs = if mode == CUP || mode == MEGA {
            for i in (1..GAMES).rev() {
                order.swap(i, c.rng.below(i as u32 + 1) as usize);
            }
            if mode == MEGA { GAMES as u8 } else { CUP_LEGS as u8 }
        } else {
            order[0] = if mode == LUCKY { c.rng.below(GAMES as u32) as u8 } else { (mode as usize % GAMES) as u8 };
            1
        };
        let id = order[0];
        let game = make(id, &mut c);
        World { c, game, id, order, leg: 0, legs, bots }
    }

    /// The game on screen now.
    pub fn game_id(&self) -> u8 {
        self.id
    }
    pub fn is_cup(&self) -> bool {
        self.legs > 1
    }

    pub fn step(&mut self, raw: [u8; 4]) {
        let c = &mut self.c;
        c.sfx = 0;
        c.frame = c.frame.wrapping_add(1);
        c.t += 1;
        c.shake = c.shake.saturating_sub(1);
        for p in c.parts.iter_mut().filter(|p| p.life > 0) {
            p.life -= 1;
            p.x += p.vx;
            p.y += p.vy;
            p.vy += 0.09;
            p.vx *= 0.97;
        }
        match c.phase {
            Phase::Title => {
                if c.t >= TITLE_T {
                    c.enter(Phase::Count);
                }
            }
            Phase::Count => {
                if c.t % 36 == 1 && c.t < COUNT_T {
                    c.snd(snd::COUNT);
                }
                if c.t >= COUNT_T {
                    c.snd(snd::GO);
                    c.enter(Phase::Play);
                }
            }
            Phase::Play => {
                let mut ins = [In::default(); 4];
                for p in 0..4 {
                    if !c.on(p) {
                        continue;
                    }
                    let b = if self.bots >> p & 1 == 1 || raw[p] & BOT != 0 {
                        each!(&mut self.game, g => g.bot(c, p))
                    } else {
                        raw[p]
                    };
                    let bit = |m: u8| (b & m != 0) as i32;
                    ins[p] = In {
                        dx: bit(RIGHT) - bit(LEFT),
                        dy: bit(DOWN) - bit(UP),
                        fire: b & FIRE != 0,
                        hit: b & FIRE != 0 && c.prev[p] & FIRE == 0,
                        tap: b & !c.prev[p],
                    };
                    c.prev[p] = b;
                }
                if each!(&mut self.game, g => g.step(c, &ins)) {
                    c.snd(snd::ROUND);
                    c.enter(Phase::RoundEnd);
                }
            }
            Phase::RoundEnd => {
                if c.t >= 90 {
                    if c.round + 1 < INFO[self.id as usize].rounds {
                        c.round += 1;
                        self.game = make(self.id, c);
                        c.enter(Phase::Count);
                    } else {
                        c.place = rank(&c.score, c.active);
                        for p in 0..4 {
                            if c.on(p) {
                                c.cup[p] += [5, 3, 2, 1][c.place[p] as usize];
                            }
                        }
                        c.snd(snd::WIN);
                        c.enter(Phase::Podium);
                    }
                }
            }
            Phase::Podium => {
                if c.t >= 270 {
                    if self.leg + 1 < self.legs {
                        self.leg += 1;
                        self.id = self.order[self.leg as usize];
                        c.score = [0; 4];
                        c.round = 0;
                        self.game = make(self.id, c);
                        c.enter(Phase::Title);
                    } else if self.legs > 1 {
                        c.place = rank(&c.cup, c.active);
                        c.snd(snd::WIN);
                        c.enter(Phase::Final);
                    } else {
                        c.enter(Phase::Done);
                    }
                }
            }
            Phase::Final => {
                if c.t >= 420 {
                    c.enter(Phase::Done);
                }
            }
            Phase::Done => {}
        }
        if matches!(self.c.phase, Phase::Podium | Phase::Final) && self.c.t % 9 == 0 {
            let (x, y) = (self.c.rng.span(20.0, 300.0), self.c.rng.span(20.0, 70.0));
            let k = self.c.rng.below(4) as usize;
            self.c.burst(x, y, TEAM[k].1, 5, 1.8);
        }
    }

    pub fn digest(&self) -> u32 {
        let mut h = Digest(0x811C_9DC5);
        let c = &self.c;
        h.u(c.rng.0);
        h.u(c.frame);
        h.u(c.phase as u32 ^ c.t << 4);
        for p in 0..4 {
            h.u(c.score[p] as u32);
            h.u(c.cup[p] as u32);
            if let Some((x, y)) = each!(&self.game, g => g.at(p)) {
                h.f(x);
                h.f(y);
            }
        }
        h.0
    }

    pub fn draw(&self, g: &mut Gfx, v: &View) {
        let c = &self.c;
        g.ox = 0;
        g.oy = 0;
        g.clear(INK);
        if matches!(c.phase, Phase::Podium | Phase::Final | Phase::Done) {
            return self.draw_podium(g, v);
        }
        if c.shake > 0 {
            let s = (c.shake as i32 / 4 + 1).min(4);
            g.ox = (c.frame as i32 * 7 % (2 * s + 1)) - s;
            g.oy = (c.frame as i32 * 5 % (2 * s + 1)) - s;
        }
        each!(&self.game, k => k.draw(g, c));
        draw_parts(g, c);
        g.ox = 0;
        g.oy = 0;
        if v.bare {
            return g.rect(0, 0, W, HUD, INK);
        }
        self.draw_hud(g, v);
        let info = &INFO[self.id as usize];
        match c.phase {
            Phase::Title => {
                g.dim(HUD, H);
                let slide = (24 - c.t as i32).max(0) * 14;
                let k = if info.name.len() > 16 { 2 } else if info.name.len() > 11 { 3 } else { 4 };
                g.title(160 - slide, 40, info.name, SLOP, k);
                g.title(160 + slide, 82, info.how, CREAM, 1);
                g.title(160 - slide, 97, info.key, GOLD, 1);
                g.title(160 + slide, 124, info.joke, GREY, 1);
                if self.is_cup() {
                    let s = format!("{}  GAME {} OF {}", if self.legs as usize == GAMES { "WHOLE HOG" } else { "SLOP CUP" }, self.leg + 1, self.legs);
                    g.title(160, 22, &s, TEAM[0].1, 1);
                }
                let pct = (c.t * 100 / TITLE_T) as i32;
                g.rect(109, 148, 102, 7, INK);
                g.rect(110, 149, pct, 5, SLOP);
                g.title(160, 160, "GENERATING...", GREY, 1);
            }
            Phase::Count => {
                let n = 3 - (c.t / 36) as i32;
                if n > 0 {
                    let k = 8 - (c.t % 36 / 9) as i32;
                    g.title(160, 96 - k * 4, ["1", "2", "3"][(n - 1) as usize], GOLD, k);
                }
                if info.rounds > 1 {
                    g.title(160, 18, &format!("ROUND {} OF {}", c.round + 1, info.rounds), CREAM, 1);
                }
                self.draw_tags(g, v, true);
            }
            Phase::Play => {
                if c.t < 40 {
                    g.title(160, 66, "GO!", SLOP, 6);
                }
                if c.t < 150 {
                    self.draw_tags(g, v, false);
                }
            }
            Phase::RoundEnd => {
                let s = if info.rounds > 1 { "ROUND OVER" } else { "TIME!" };
                g.title(160, 78, s, GOLD, 3);
            }
            _ => {}
        }
    }

    fn draw_tags(&self, g: &mut Gfx, v: &View, all: bool) {
        for p in 0..4 {
            let mine = v.mine >> p & 1 == 1;
            if !self.c.on(p) || !(all || mine) {
                continue;
            }
            if let Some((x, y)) = each!(&self.game, k => k.at(p)) {
                let (x, y) = (x as i32, y as i32);
                let bob = (self.c.frame / 8 % 2) as i32;
                let half = Gfx::width(&v.names[p], 1) / 2;
                let x = x.clamp(half + 3, W - half - 3);
                let y = (y - 22 - bob).max(HUD + 3);
                g.title(x, y, &v.names[p], if mine { CREAM } else { TEAM[p].1 }, 1);
                if mine {
                    g.rect(x - 2, y + 9, 5, 1, CREAM);
                    g.rect(x - 1, y + 10, 3, 1, CREAM);
                    g.px(x, y + 11, CREAM);
                }
            }
        }
    }

    fn draw_hud(&self, g: &mut Gfx, v: &View) {
        g.rect(0, 0, W, HUD, INK);
        for p in 0..4 {
            let x = [0, 71, 178, 249][p];
            if !self.c.on(p) {
                continue;
            }
            let mine = v.mine >> p & 1 == 1;
            let (d, m, _) = TEAM[p];
            g.rect(x, 0, 70, 11, d);
            g.rect(x, 0, 3, 11, m);
            if mine {
                g.frame(x, 0, 70, 11, CREAM);
            }
            let s = self.c.score[p].to_string();
            let room = ((70 - 8 - Gfx::width(&s, 1)) / 6).max(0) as usize;
            let n = &v.names[p];
            g.text(x + 5, 2, &n[..n.len().min(room)], CREAM);
            g.text(x + 68 - Gfx::width(&s, 1), 2, &s, GOLD);
        }
        if let Some(t) = each!(&self.game, k => k.clock()) {
            let s = t.div_ceil(60).to_string();
            let hot = t < 600 && t / 15 % 2 == 0;
            g.title(160, 2, &s, if hot { RED } else { CREAM }, 1);
        }
    }

    fn draw_podium(&self, g: &mut Gfx, v: &View) {
        let c = &self.c;
        let fin = self.is_cup() && c.phase != Phase::Podium;
        // Sunburst.
        for y in 0..H {
            for x in (0..W).step_by(2) {
                let (dx, dy) = ((x - 160) as f32, (y - 150) as f32);
                let a = dy.atan2(dx) * 5.1 + c.t as f32 * 0.012;
                g.rect(x, y, 2, 1, if a.sin() > 0.0 { PLUM } else { PLUM2 });
            }
        }
        let pts = if fin { &c.cup } else { &c.score };
        let mut who: Vec<usize> = (0..4).filter(|&p| c.on(p)).collect();
        who.sort_by_key(|&p| (c.place[p], p));
        let n = who.len() as i32;
        for (i, &p) in who.iter().enumerate() {
            let x = 160 - n * 32 + i as i32 * 64 + 4;
            let full = [70, 50, 34, 20][c.place[p] as usize];
            let rise = ((c.t as i32 - i as i32 * 12) * 3).clamp(0, full);
            let y = H - 14 - rise;
            let (d, m, l) = TEAM[p];
            g.rect(x, y, 56, rise + 14, d);
            g.rect(x, y, 56, 3, l);
            g.rect(x, y + 3, 3, rise + 11, m);
            let hop = if c.place[p] == 0 { ((c.t as f32 * 0.16).sin().abs() * 9.0) as i32 } else { 0 };
            head(g, x + 22, y - 13 - hop, p);
            g.title(x + 28, y + 6, &v.names[p], CREAM, 1);
            g.title(x + 28, y + 17, &pts[p].to_string(), GOLD, 1);
        }
        draw_parts(g, c);
        let top = who.first().copied().unwrap_or(0);
        let tie = who.iter().filter(|&&p| c.place[p] == 0).count() > 1;
        let head = if tie { "IT'S A DRAW".into() } else { format!("{} WINS", v.names[top]) };
        g.title(160, 12, &head, TEAM[top].1, 3);
        let sub = if fin {
            format!("{} CHAMPION", if self.legs as usize == GAMES { "WHOLE HOG" } else { "SLOP CUP" })
        } else if self.is_cup() {
            let l: Vec<String> = who.iter().map(|&p| format!("{} {}", v.names[p], c.cup[p])).collect();
            format!("CUP: {}", l.join("  "))
        } else {
            INFO[self.id as usize].name.to_string()
        };
        g.title(160, 40, &sub, CREAM, 1);
    }
}

fn draw_parts(g: &mut Gfx, c: &Ctx) {
    for p in c.parts.iter().filter(|p| p.life > 0) {
        let s = if p.life < 8 { 1 } else { p.size as i32 };
        g.rect(p.x as i32, p.y as i32, s, s, p.col);
    }
}

/// Dense ranking with shared places: scores 9 9 4 1 give 0 0 2 3.
pub fn rank(pts: &[i32; 4], active: u8) -> [u8; 4] {
    let mut out = [3u8; 4];
    for p in 0..4 {
        if active >> p & 1 == 1 {
            out[p] = (0..4).filter(|&q| active >> q & 1 == 1 && pts[q] > pts[p]).count() as u8;
        }
    }
    out
}

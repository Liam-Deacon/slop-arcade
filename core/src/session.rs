//! Rollback netcode over a star: slot owners send inputs, the host relays them.
//!
//! Every peer simulates ahead using guessed inputs for everyone else, then rewinds
//! and replays when a guess was wrong. Packets carry every input the other side has
//! not acknowledged, so loss and reordering need no retransmission logic.
use crate::sim::{Phase, World, BOT};

/// How far we may run ahead of the slowest confirmed player.
pub const MAX_AHEAD: u32 = 14;
const RING: usize = 64;
const HIST: usize = 512;
const CHECK: u32 = 32;
const HEADER: usize = 33;
pub const HOST: u8 = 0;

#[derive(Clone, Copy, Default)]
struct Peer {
    ack: [u32; 4],
    frame: u32,
    lead: i32,
    heard: bool,
    chk: (u32, u32),
    checked: u32,
}

pub struct Session {
    pub world: World,
    pub frame: u32,
    pub id: u8,
    pub me: u8,
    pub sfx: u32,
    pub desync: bool,
    /// How many remote checksums we have actually checked.
    pub compared: u32,
    pub rollbacks: u32,
    pub deepest: u32,
    pub drift: f32,
    delay: u32,
    active: u8,
    bots: u8,
    owner: [u8; 4],
    /// Slots the host took over after their player left.
    adopted: u8,
    snaps: Vec<World>,
    inp: Box<[[u8; HIST]; 4]>,
    used: Box<[[u8; HIST]; 4]>,
    have: [u32; 4],
    dirty: u32,
    played: [u32; RING],
    peers: [Peer; 4],
    next_chk: u32,
    chks: [(u32, u32); 32],
}

pub struct Setup {
    pub seed: u32,
    pub mode: u32,
    pub active: u8,
    pub bots: u8,
    pub owner: [u8; 4],
    pub me: u8,
    pub id: u8,
    pub delay: u32,
}

impl Session {
    pub fn new(s: Setup) -> Self {
        let world = World::new(s.seed, s.mode, s.active, s.bots);
        Session {
            snaps: vec![world.clone(); RING],
            world,
            frame: 0,
            id: s.id,
            me: s.me,
            sfx: 0,
            desync: false,
            compared: 0,
            rollbacks: 0,
            deepest: 0,
            drift: 0.0,
            delay: s.delay,
            active: s.active,
            bots: s.bots,
            owner: s.owner,
            adopted: 0,
            inp: Box::new([[0; HIST]; 4]),
            used: Box::new([[0; HIST]; 4]),
            have: [0; 4],
            dirty: u32::MAX,
            played: [0; RING],
            peers: Default::default(),
            next_chk: 0,
            chks: [(u32::MAX, 0); 32],
        }
    }

    /// Slots driven by inputs, as opposed to empty ones and bots known from the start.
    fn live(&self) -> impl Iterator<Item = usize> {
        let m = self.active & !self.bots;
        (0..4).filter(move |s| m >> s & 1 == 1)
    }

    pub fn confirmed(&self) -> u32 {
        self.live().map(|s| self.have[s]).min().unwrap_or(self.frame)
    }

    pub fn known(&self, s: usize) -> u32 {
        self.have[s]
    }

    fn learn(&mut self, s: usize, v: u8) {
        let f = self.have[s];
        self.inp[s][f as usize % HIST] = v;
        self.have[s] = f + 1;
        if f < self.frame && self.used[s][f as usize % HIST] != v {
            self.dirty = self.dirty.min(f);
        }
    }

    fn sim(&mut self, replay: bool) {
        let f = self.frame;
        let mut raw = [0u8; 4];
        for s in self.live() {
            // Best guess for the unknown: they are still holding whatever they last held.
            raw[s] = match self.have[s] {
                h if f < h => self.inp[s][f as usize % HIST],
                0 => 0,
                h => self.inp[s][(h - 1) as usize % HIST],
            };
            self.used[s][f as usize % HIST] = raw[s];
        }
        let r = f as usize % RING;
        self.snaps[r].clone_from(&self.world);
        self.world.step(raw);
        if !replay {
            self.played[r] = 0;
        }
        let fresh = self.world.c.sfx & !self.played[r];
        self.played[r] |= fresh;
        self.sfx |= fresh;
        self.frame += 1;
    }

    /// Advance one 60 Hz tick. Returns false if we had to wait for someone.
    pub fn tick(&mut self, local: [u8; 4]) -> bool {
        if self.dirty < self.frame {
            let to = self.frame;
            self.rollbacks += 1;
            self.deepest = self.deepest.max(to - self.dirty);
            self.frame = self.dirty;
            let r = self.frame as usize % RING;
            self.world.clone_from(&self.snaps[r]);
            while self.frame < to {
                self.sim(true);
            }
        }
        self.dirty = u32::MAX;
        self.checksum();
        if self.frame >= self.confirmed().saturating_add(MAX_AHEAD) {
            return false;
        }
        for s in self.live() {
            if self.owner[s] == self.me {
                let v = if self.adopted >> s & 1 == 1 { BOT } else { local[s] & !BOT };
                while self.have[s] <= self.frame + self.delay {
                    self.learn(s, v);
                }
            }
        }
        self.sim(false);
        true
    }

    fn checksum(&mut self) {
        let safe = self.confirmed().min(self.frame.saturating_sub(1));
        while self.next_chk < safe {
            let f = self.next_chk;
            let h = self.snaps[f as usize % RING].digest();
            self.chks[(f / CHECK) as usize % 32] = (f, h);
            self.next_chk += CHECK;
        }
        for p in self.peers.iter_mut() {
            let (f, h) = p.chk;
            let mine = self.chks[(f / CHECK) as usize % 32];
            if p.heard && f != u32::MAX && mine.0 == f && f >= p.checked {
                p.checked = f + 1;
                self.compared += 1;
                self.desync |= mine.1 != h;
            }
        }
    }

    /// The host adopts a leaver's pig: from here on its input is just "be a bot".
    pub fn adopt(&mut self, peer: u8) {
        // Only slots a person was driving. Rewriting a bot's or empty slot's past would
        // ask for a rewind far beyond the snapshots we keep.
        let human = self.active & !self.bots;
        for s in 0..4 {
            if self.owner[s] == peer && human >> s & 1 == 1 {
                self.owner[s] = self.me;
                while self.have[s] <= self.frame + self.delay {
                    self.learn(s, BOT);
                }
                self.adopted |= 1 << s;
            }
        }
        self.peers[peer as usize & 3].heard = false;
    }

    /// Clients nudge their clock toward the host so neither side always predicts.
    pub fn pace(&mut self) -> f32 {
        let h = self.peers[HOST as usize];
        if self.me == HOST || !h.heard {
            return 1.0;
        }
        let mine = self.frame as i32 - h.frame as i32;
        let ahead = (mine - h.lead) as f32 / 2.0;
        self.drift += (ahead - self.drift) * 0.05;
        if self.drift.abs() < 0.6 {
            1.0
        } else {
            1.0 - (self.drift * 0.02).clamp(-0.10, 0.10)
        }
    }

    pub fn finished(&self) -> bool {
        self.world.c.phase == Phase::Done && self.world.c.t > MAX_AHEAD * 2
    }

    pub fn packet(&self, to: u8, out: &mut Vec<u8>) {
        let peer = &self.peers[to as usize & 3];
        out.clear();
        out.push(1);
        out.push(self.id);
        out.extend(self.frame.to_le_bytes());
        let lead = self.frame as i32 - peer.frame as i32;
        out.extend((lead.clamp(-30000, 30000) as i16).to_le_bytes());
        let last = self.next_chk.checked_sub(CHECK);
        let (f, h) = last.map_or((u32::MAX, 0), |f| self.chks[(f / CHECK) as usize % 32]);
        out.extend(f.to_le_bytes());
        out.extend(h.to_le_bytes());
        for s in 0..4 {
            out.extend(self.have[s].to_le_bytes());
        }
        let at = out.len();
        out.push(0);
        for s in self.live() {
            let send = if self.me == HOST { self.owner[s] != to } else { self.owner[s] == self.me };
            let from = peer.ack[s].min(self.have[s]);
            let n = (self.have[s] - from).min(96);
            if !send || n == 0 {
                continue;
            }
            out[at] |= 1 << s;
            out.extend(from.to_le_bytes());
            out.push(n as u8);
            for f in from..from + n {
                out.push(self.inp[s][f as usize % HIST]);
            }
        }
    }

    /// Returns false for anything malformed or not for this match.
    pub fn receive(&mut self, from: u8, b: &[u8]) -> bool {
        let from = from as usize & 3;
        if b.len() < HEADER || b[0] != 1 || b[1] != self.id {
            return false;
        }
        let u = |i: usize| u32::from_le_bytes([b[i], b[i + 1], b[i + 2], b[i + 3]]);
        let frame = u(2);
        if !self.peers[from].heard || frame >= self.peers[from].frame {
            let p = &mut self.peers[from];
            p.heard = true;
            p.frame = frame;
            p.lead = i16::from_le_bytes([b[6], b[7]]) as i32;
            p.chk = (u(8), u(12));
        }
        for s in 0..4 {
            let a = u(16 + s * 4).min(self.have[s]);
            self.peers[from].ack[s] = self.peers[from].ack[s].max(a);
        }
        let mask = b[32];
        let mut i = HEADER;
        for s in 0..4 {
            if mask >> s & 1 == 0 {
                continue;
            }
            if i + 5 > b.len() {
                return false;
            }
            let (start, n) = (u(i), b[i + 4] as usize);
            i += 5;
            if i + n > b.len() {
                return false;
            }
            // Clients trust only the host; the host only takes a slot from its owner.
            let ok = self.owner[s] != self.me && if self.me == HOST { self.owner[s] == from as u8 } else { from as u8 == HOST };
            if ok && start <= self.have[s] {
                for k in (self.have[s] - start) as usize..n {
                    if self.have[s] > self.frame + HIST as u32 / 4 {
                        break;
                    }
                    self.learn(s, b[i + k]);
                }
            }
            i += n;
        }
        true
    }
}

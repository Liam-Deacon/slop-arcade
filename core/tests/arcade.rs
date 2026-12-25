//! Plays whole matches headlessly, including over a horrible simulated network.
use slop_core::session::{Session, Setup};
use slop_core::sim::{Phase, World, CUP, GAMES, INFO, LUCKY, MEGA};
use slop_core::util::Rng;

fn play(seed: u32, mode: u32, active: u8) -> World {
    let mut w = World::new(seed, mode, active, active);
    for _ in 0..60 * 60 * 20 {
        w.step([0; 4]);
        if w.c.phase == Phase::Done {
            return w;
        }
    }
    panic!("{} seed {seed} never finished", INFO[w.id as usize].name);
}

#[test]
fn bots_finish_every_game_with_any_head_count() {
    for g in 0..GAMES as u32 {
        for (i, active) in [0b11u8, 0b111, 0b1111, 0b1010].into_iter().enumerate() {
            let w = play(100 + g * 10 + i as u32, g, active);
            assert!(w.c.score.iter().any(|&s| s > 0), "{} scored nothing", INFO[g as usize].name);
        }
    }
}

#[test]
fn no_slot_is_favoured() {
    // Bots are identical, so wins should spread. Catches unfair spawns and slot-order bugs.
    for g in 0..GAMES as u32 {
        let mut wins = [0; 4];
        let mut secs = 0;
        for seed in 0..60 {
            let w = play(9000 + seed * 7 + g, g, 15);
            secs += w.c.frame / 60;
            for p in 0..4 {
                wins[p] += (w.c.place[p] == 0) as i32;
            }
        }
        println!("{:16} wins {wins:?}  avg {}s", INFO[g as usize].name, secs / 60);
        assert!(wins.iter().all(|&w| w >= 5), "{} looks lopsided: {wins:?}", INFO[g as usize].name);
    }
}

#[test]
fn same_seed_same_result() {
    assert_eq!(play(5, CUP, 15).digest(), play(5, CUP, 15).digest());
}

struct Net {
    rng: Rng,
    wire: Vec<(u32, usize, usize, Vec<u8>)>,
    loss: u32,
    lag: (u32, u32),
}

impl Net {
    fn send(&mut self, now: u32, from: usize, to: usize, b: &[u8]) {
        if self.rng.below(100) >= self.loss {
            let at = now + self.lag.0 + self.rng.below(self.lag.1 - self.lag.0 + 1);
            self.wire.push((at, from, to, b.to_vec()));
        }
    }
    fn due(&mut self, now: u32) -> Vec<(usize, usize, Vec<u8>)> {
        let (go, stay) = std::mem::take(&mut self.wire).into_iter().partition(|m| m.0 <= now);
        self.wire = stay;
        let go: Vec<(u32, usize, usize, Vec<u8>)> = go;
        go.into_iter().map(|m| (m.1, m.2, m.3)).collect()
    }
}

/// Runs a 4-peer match; `quit` makes that peer vanish at the given time.
fn online(seed: u32, mode: u32, loss: u32, lag: (u32, u32), quit: Option<(usize, u32)>) -> Vec<Session> {
    let mut s: Vec<Session> = (0..4)
        .map(|me| Session::new(Setup { seed, mode, active: 15, bots: 0, owner: [0, 1, 2, 3], me, id: 7, delay: 2 }))
        .collect();
    let mut net = Net { rng: Rng::new(seed ^ 77), wire: vec![], loss, lag };
    let mut keys = [0u8; 4];
    let mut pads = Rng::new(seed ^ 99);
    let mut due = [0f32; 4];
    let mut buf = vec![];
    // Average drift per peer once pacing has had ten seconds to settle. One frame's reading
    // is mostly network jitter.
    let (mut drift, mut n) = ([0f32; 4], 0f32);
    for now in 0..60 * 60 * 25 {
        let gone = |p: usize| quit.is_some_and(|(q, t)| q == p && now >= t);
        if let Some((q, t)) = quit {
            if now == t + 90 {
                s[0].adopt(q as u8);
            }
        }
        for (from, to, b) in net.due(now) {
            if !gone(to) {
                assert!(s[to].receive(from as u8, &b));
            }
        }
        for p in 0..4 {
            if gone(p) {
                continue;
            }
            if pads.below(9) == 0 {
                keys[p] = (pads.next() & 31) as u8;
            }
            let mut local = [0; 4];
            local[p] = keys[p];
            // Peer 2 starts late and peer 3 has a slow clock.
            due[p] += s[p].pace() * if p == 3 { 0.985 } else { 1.0 };
            while due[p] >= 1.0 {
                due[p] -= 1.0;
                if p != 2 || now > 20 {
                    s[p].tick(local);
                }
            }
            let to: &[usize] = if p == 0 { &[1, 2, 3] } else { &[0] };
            for &t in to {
                s[p].packet(t as u8, &mut buf);
                net.send(now, p, t, &buf);
            }
        }
        if now > 600 {
            n += 1.0;
            (0..4).for_each(|p| drift[p] += (s[p].drift - drift[p]) / n);
        }
        if (0..4).all(|p| gone(p) || s[p].finished()) {
            assert!((0..4).all(|p| gone(p) || drift[p].abs() < 2.0), "clients failed to pace themselves to the host: {drift:?}");
            return s;
        }
    }
    panic!("match stalled: frames {:?}", s.iter().map(|x| (x.frame, x.confirmed())).collect::<Vec<_>>());
}

#[test]
fn peers_agree_on_a_bad_network() {
    for g in 0..GAMES as u32 {
        // 60 to 130 ms each way with 15% loss.
        let s = online(40 + g, g, 15, (4, 8), None);
        for p in &s {
            assert!(!p.desync);
            assert_eq!(p.world.c.score, s[0].world.c.score, "{}", INFO[g as usize].name);
            assert_eq!(p.world.c.place, s[0].world.c.place);
        }
        assert!(s.iter().any(|p| p.rollbacks > 50), "the test never exercised rollback");
        println!("{:16} rollbacks {:?} deepest {:?}", INFO[g as usize].name, s.iter().map(|p| p.rollbacks).collect::<Vec<_>>(), s.iter().map(|p| p.deepest).collect::<Vec<_>>());
    }
}

#[test]
fn a_leaver_becomes_a_bot_everywhere() {
    for g in 0..GAMES as u32 {
        let s = online(80 + g, g, 10, (2, 5), Some((2, 900)));
        for p in [1, 3] {
            assert!(!s[p].desync);
            assert_eq!(s[p].world.c.score, s[0].world.c.score, "{}", INFO[g as usize].name);
        }
    }
}

#[test]
fn a_late_joiner_leaving_does_not_disturb_the_match() {
    // Slot 3 was a bot from the start. A latecomer takes that seat in the lobby, then
    // leaves, and the host adopts "their" pig. That must be a no-op.
    let setup = || Setup { seed: 11, mode: 2, active: 15, bots: 0b1110, owner: [0, 1, 2, 3], me: 0, id: 1, delay: 2 };
    let (mut a, mut b) = (Session::new(setup()), Session::new(setup()));
    for n in 0..1500 {
        if n == 700 {
            a.adopt(3);
        }
        a.tick([0; 4]);
        b.tick([0; 4]);
        assert_eq!(a.frame, b.frame);
    }
    assert_eq!(a.world.digest(), b.world.digest());
}

#[test]
fn whole_cup_stays_in_sync() {
    let s = online(3, CUP, 5, (1, 4), None);
    assert!(s.iter().all(|p| !p.desync && p.world.c.cup == s[0].world.c.cup));
}

#[test]
fn junk_packets_are_ignored() {
    let mut s = Session::new(Setup { seed: 1, mode: 0, active: 3, bots: 0, owner: [0, 1, 0, 0], me: 0, id: 1, delay: 2 });
    let mut r = Rng::new(4);
    for n in 0..20_000 {
        let mut b: Vec<u8> = (0..r.below(120)).map(|_| r.next() as u8).collect();
        if b.len() > 2 && n % 2 == 0 {
            b[0] = 1;
            b[1] = 1;
        }
        s.receive(r.below(6) as u8, &b);
        if n % 4 == 0 {
            s.tick([0; 4]);
        }
    }
    let mut out = vec![];
    s.packet(1, &mut out);
}

#[test]
fn modes_deal_the_right_games() {
    let names = |mode: u32, seed: u32| {
        let mut w = World::new(seed, mode, 15, 15);
        let mut seen = vec![w.game_id()];
        while w.c.phase != Phase::Done {
            w.step([0; 4]);
            if *seen.last().unwrap() != w.game_id() {
                seen.push(w.game_id());
            }
        }
        seen
    };
    let distinct = |v: &[u8]| v.iter().collect::<std::collections::HashSet<_>>().len();
    let cup = names(CUP, 3);
    assert_eq!((cup.len(), distinct(&cup)), (6, 6));
    assert_eq!(distinct(&names(MEGA, 3)), GAMES);
    let lucky: Vec<u8> = (0..60).map(|s| World::new(s, LUCKY, 15, 15).game_id()).collect();
    assert!(distinct(&lucky) > GAMES / 2, "pot luck keeps dealing the same few games");
}

#[test]
fn nobody_can_stall_a_game() {
    // Two humans who wandered off, then four leaning on the buttons at random.
    for g in 0..GAMES as u32 {
        for (active, mash) in [(0b11u8, false), (0b1111, true)] {
            let mut w = World::new(70 + g, g, active, 0);
            let mut pads = Rng::new(g);
            let mut keys = [0u8; 4];
            while w.c.phase != Phase::Done {
                if mash && pads.below(6) == 0 {
                    keys[pads.below(4) as usize] = (pads.next() & 31) as u8;
                }
                w.step(keys);
                assert!(w.c.frame < 60 * 60 * 6, "{} never ends (mash: {mash})", INFO[g as usize].name);
            }
        }
    }
}

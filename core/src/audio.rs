//! Chip synth. Renders whole buffers of mono f32 for JS to play.
use crate::sim::snd;
use crate::util::Rng;

pub const RATE: f32 = 22050.0;

#[derive(Clone, Copy)]
enum Wave {
    Pulse(f32),
    Tri,
    Noise,
}

struct Osc {
    ph: f32,
    held: f32,
    rng: Rng,
}

impl Osc {
    fn new(seed: u32) -> Self {
        Osc { ph: 0.0, held: 0.0, rng: Rng::new(seed) }
    }
    fn next(&mut self, w: Wave, f: f32) -> f32 {
        self.ph += f / RATE;
        let wrap = self.ph >= 1.0;
        self.ph = self.ph.fract();
        match w {
            Wave::Pulse(d) => if self.ph < d { 1.0 } else { -1.0 },
            Wave::Tri => 4.0 * (self.ph - 0.5).abs() - 1.0,
            Wave::Noise => {
                if wrap {
                    self.held = self.rng.unit() * 2.0 - 1.0;
                }
                self.held
            }
        }
    }
}

/// (wave, start Hz, end Hz, seconds, volume, delay) layered per effect.
type Layer = (Wave, f32, f32, f32, f32, f32);

fn layers(id: u32) -> Vec<Layer> {
    use Wave::*;
    match id {
        snd::COUNT => vec![(Pulse(0.5), 440.0, 440.0, 0.12, 0.4, 0.0)],
        snd::GO => vec![(Pulse(0.5), 880.0, 880.0, 0.35, 0.4, 0.0), (Pulse(0.25), 1320.0, 1320.0, 0.35, 0.2, 0.0)],
        snd::SPLAT => vec![(Noise, 5000.0, 700.0, 0.2, 0.5, 0.0), (Tri, 240.0, 70.0, 0.16, 0.6, 0.0)],
        snd::THROW => vec![(Tri, 300.0, 760.0, 0.1, 0.5, 0.0)],
        snd::HIT => vec![(Noise, 9000.0, 1200.0, 0.14, 0.6, 0.0), (Pulse(0.5), 300.0, 80.0, 0.2, 0.5, 0.0)],
        snd::PICKUP => vec![(Pulse(0.25), 660.0, 660.0, 0.07, 0.35, 0.0), (Pulse(0.25), 990.0, 990.0, 0.07, 0.35, 0.07), (Pulse(0.25), 1320.0, 1320.0, 0.14, 0.35, 0.14)],
        snd::HOP => vec![(Pulse(0.5), 220.0, 720.0, 0.17, 0.35, 0.0)],
        snd::DIE => vec![(Pulse(0.5), 700.0, 60.0, 0.5, 0.45, 0.0), (Noise, 6000.0, 400.0, 0.4, 0.4, 0.0)],
        snd::DASH => vec![(Noise, 2500.0, 9000.0, 0.14, 0.35, 0.0)],
        snd::BUMP => vec![(Tri, 200.0, 110.0, 0.08, 0.7, 0.0)],
        snd::FALL => vec![(Pulse(0.25), 900.0, 110.0, 0.6, 0.35, 0.0)],
        snd::BOOM => vec![(Noise, 4500.0, 200.0, 0.55, 0.8, 0.0), (Tri, 130.0, 35.0, 0.45, 0.9, 0.0)],
        snd::PLACE => vec![(Tri, 160.0, 260.0, 0.09, 0.7, 0.0)],
        snd::SHOOT => vec![(Pulse(0.25), 1500.0, 420.0, 0.07, 0.16, 0.0)],
        snd::KILL => vec![(Noise, 7000.0, 1500.0, 0.12, 0.35, 0.0), (Pulse(0.5), 520.0, 180.0, 0.1, 0.25, 0.0)],
        snd::OINK => vec![(Pulse(0.3), 210.0, 330.0, 0.09, 0.5, 0.0), (Noise, 1500.0, 900.0, 0.08, 0.3, 0.0), (Pulse(0.3), 260.0, 150.0, 0.16, 0.5, 0.12), (Noise, 1300.0, 700.0, 0.14, 0.3, 0.12)],
        snd::WIN => [523.0, 659.0, 784.0, 1047.0, 784.0, 1047.0]
            .iter()
            .enumerate()
            .map(|(i, &f)| (Pulse(0.25), f, f, if i == 5 { 0.5 } else { 0.11 }, 0.35, i as f32 * 0.11))
            .collect(),
        snd::ROUND => vec![(Pulse(0.5), 784.0, 784.0, 0.1, 0.35, 0.0), (Pulse(0.5), 523.0, 523.0, 0.28, 0.35, 0.11)],
        snd::TICK => vec![(Pulse(0.125), 1200.0, 1200.0, 0.04, 0.3, 0.0)],
        _ => vec![(Tri, 520.0, 420.0, 0.05, 0.5, 0.0)],
    }
}

pub fn effect(id: u32) -> Vec<f32> {
    let ls = layers(id);
    let len = ls.iter().map(|l| l.3 + l.5).fold(0.0, f32::max);
    let mut out = vec![0.0; (len * RATE) as usize + 64];
    for (k, &(w, f0, f1, dur, vol, at)) in ls.iter().enumerate() {
        let mut o = Osc::new(id * 31 + k as u32);
        let n = (dur * RATE) as usize;
        let off = (at * RATE) as usize;
        for i in 0..n {
            let t = i as f32 / n as f32;
            let env = (1.0 - t).powf(1.4) * (i as f32 / 40.0).min(1.0);
            if let Some(s) = out.get_mut(off + i) {
                *s += o.next(w, f0 * (f1 / f0).powf(t)) * vol * env;
            }
        }
    }
    out
}

fn hz(note: i32) -> f32 {
    440.0 * 2f32.powf((note - 69) as f32 / 12.0)
}

/// An endless supply of adequate music: a fresh 16-bar loop from every seed.
pub fn song(seed: u32) -> Vec<f32> {
    let mut r = Rng::new(seed);
    let bpm = 126.0 + r.below(6) as f32 * 7.0;
    let step = (60.0 / bpm / 4.0 * RATE) as usize;
    let total = step * 16 * 16;
    let mut out = vec![0.0f32; total];
    let root = 45 + r.below(8) as i32;
    let minor = r.below(3) != 0;
    // Chord roots as semitone offsets, all known to loop nicely.
    let prog: [i32; 4] = if minor {
        [[0, -4, 3, -2], [0, 3, -2, 5], [0, -2, -4, -5], [0, 5, -4, -2]][r.below(4) as usize]
    } else {
        [[0, 7, 9, 5], [0, 5, 9, 7], [0, 9, 5, 7], [0, 4, 5, 7]][r.below(4) as usize]
    };
    let scale: [i32; 5] = if minor { [0, 3, 5, 7, 10] } else { [0, 2, 4, 7, 9] };
    let triad = |ch: i32| -> [i32; 3] {
        let maj = if minor { matches!(ch, 3 | -4 | -2) } else { !matches!(ch, 9 | 4) };
        [0, if maj { 4 } else { 3 }, 7]
    };

    let mut put = |at: usize, dur: usize, w: Wave, f0: f32, f1: f32, vol: f32, vib: f32| {
        let mut o = Osc::new(at as u32 + 7);
        for i in 0..dur {
            let t = i as f32 / dur as f32;
            let env = (i as f32 / 30.0).min(1.0) * (1.0 - t).powf(0.7);
            let v = 1.0 + (i as f32 / RATE * 34.0).sin() * vib * (t * 2.0).min(1.0);
            // Notes that ring past the end wrap round, so the loop is seamless.
            out[(at + i) % total] += o.next(w, f0 * (f1 / f0).powf(t) * v) * vol * env;
        }
    };

    let bass_pat = [0b1001_0010_1001_0010u32, 0b1010_1010_1010_1010, 0b1000_1011_1000_1011, 0b1101_1010_1101_1010][r.below(4) as usize];
    let kick_pat = [0b0001_0001_0001_0001u32, 0b0100_0001_0100_0001, 0b0000_0101_0100_0001][r.below(3) as usize];
    let arp_duty = [0.125, 0.25, 0.5][r.below(3) as usize];
    // Two 2-bar motifs: (step, length, scale degree).
    let motif = |r: &mut Rng| -> Vec<(usize, usize, i32)> {
        let (mut v, mut s, mut d) = (vec![], 0usize, r.below(5) as i32 + 3);
        while s < 32 {
            let l = [2, 2, 3, 4, 1, 6][r.below(6) as usize];
            if r.below(5) != 0 {
                v.push((s, l, d));
            }
            d = (d + r.below(5) as i32 - 2).clamp(0, 11);
            s += l;
        }
        v
    };
    let (a, b) = (motif(&mut r), motif(&mut r));

    for bar in 0..16usize {
        let ch = prog[bar % 4];
        let tri = triad(ch);
        let quiet = (8..10).contains(&bar);
        for s in 0..16usize {
            let at = (bar * 16 + s) * step;
            if bass_pat >> (15 - s) & 1 == 1 {
                let oct = if s % 8 == 6 { 12 } else { 0 };
                put(at, step * 2 - step / 3, Wave::Tri, hz(root - 12 + ch + oct), hz(root - 12 + ch + oct), 0.42, 0.0);
            }
            if bar >= 2 || s >= 8 {
                let n = tri[s % 3] + if s % 6 >= 3 { 12 } else { 0 };
                let f = hz(root + 12 + ch + n);
                put(at, step, Wave::Pulse(arp_duty), f, f, 0.075, 0.0);
            }
            if !quiet {
                if kick_pat >> s & 1 == 1 {
                    put(at, step * 2, Wave::Tri, 190.0, 38.0, 0.75, 0.0);
                }
                if s % 8 == 4 {
                    put(at, step * 2, Wave::Noise, 7000.0, 3500.0, 0.24, 0.0);
                }
            }
            if s % 2 == 0 {
                put(at, step / 2, Wave::Noise, 16000.0, 16000.0, if s % 4 == 2 { 0.10 } else { 0.05 }, 0.0);
            }
            if bar % 8 == 7 && s >= 12 {
                put(at, step, Wave::Noise, 9000.0 - s as f32 * 400.0, 3000.0, 0.2, 0.0);
            }
        }
    }
    for part in 0..8usize {
        let m = [&a, &a, &b, &a, &b, &a, &b, &b][part];
        if part == 0 {
            continue;
        }
        for &(s, l, d) in m {
            let n = root + 12 + scale[d as usize % 5] + 12 * (d / 5);
            put((part * 32 + s) * step, l * step, Wave::Pulse(0.5), hz(n), hz(n), 0.13, 0.008);
        }
    }
    for s in out.iter_mut() {
        *s = (*s * 0.9).tanh();
    }
    out
}

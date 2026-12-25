//! SLOP ARCADE core. Plain C ABI, no bindgen: JS passes numbers and reads memory.
pub mod audio;
pub mod games;
pub mod gfx;
pub mod session;
pub mod sim;
pub mod util;

use gfx::{Gfx, H, W};
use session::{Session, Setup};
use sim::{View, World};
use std::cell::UnsafeCell;

struct Engine {
    screen: Gfx,
    logo: Gfx,
    icon: Gfx,
    demo: World,
    demo_seed: u32,
    demo_mode: u32,
    game: Option<Session>,
    view: View,
    io: Vec<u8>,
    pkt: Vec<u8>,
    pcm: Vec<f32>,
}

struct Global(UnsafeCell<Option<Engine>>);
// The wasm module is single threaded; JS is the only caller.
unsafe impl Sync for Global {}
static ENGINE: Global = Global(UnsafeCell::new(None));

fn demo(seed: u32) -> World {
    World::new(seed, seed % sim::GAMES as u32, 15, 15)
}

#[allow(clippy::mut_from_ref)]
fn e() -> &'static mut Engine {
    let slot = unsafe { &mut *ENGINE.0.get() };
    slot.get_or_insert_with(|| Engine {
        screen: Gfx::new(W, H),
        logo: Gfx::new(182, 92),
        icon: Gfx::new(16, 16),
        demo: demo(1),
        demo_seed: 1,
        demo_mode: sim::CUP,
        game: None,
        view: View { names: ["GUS", "HAM", "RIND", "CHOP"].map(String::from), mine: 0, bare: false },
        io: vec![0; 4096],
        pkt: Vec::with_capacity(1024),
        pcm: vec![],
    })
}

#[no_mangle]
pub extern "C" fn screen_ptr() -> *const u32 {
    e().screen.fb.as_ptr()
}
#[no_mangle]
pub extern "C" fn logo_ptr() -> *const u32 {
    e().logo.fb.as_ptr()
}
#[no_mangle]
pub extern "C" fn icon_ptr() -> *const u32 {
    e().icon.fb.as_ptr()
}
#[no_mangle]
pub extern "C" fn io_ptr() -> *mut u8 {
    e().io.as_mut_ptr()
}
#[no_mangle]
pub extern "C" fn pkt_ptr() -> *const u8 {
    e().pkt.as_ptr()
}
#[no_mangle]
pub extern "C" fn pcm_ptr() -> *const f32 {
    e().pcm.as_ptr()
}

/// Name for a slot, read from the io buffer.
#[no_mangle]
pub extern "C" fn set_name(slot: u32, len: u32) {
    let en = e();
    let raw = &en.io[..(len as usize).min(8)];
    let s: String = raw.iter().filter(|b| (0x20..0x7F).contains(*b)).map(|&b| b.to_ascii_uppercase() as char).collect();
    en.view.names[slot as usize & 3] = if s.trim().is_empty() { "PIG".into() } else { s };
}

/// `owners` packs one peer index per slot, one byte each.
#[no_mangle]
pub extern "C" fn start(seed: u32, mode: u32, active: u32, bots: u32, owners: u32, me: u32, id: u32, delay: u32) {
    let en = e();
    let owner = owners.to_le_bytes();
    let human = (active & !bots) as u8;
    en.view.mine = (0..4).fold(0, |m, s| m | ((human >> s & 1 == 1 && owner[s] == me as u8) as u8) << s);
    en.game = Some(Session::new(Setup { seed, mode, active: active as u8, bots: bots as u8, owner, me: me as u8, id: id as u8, delay }));
}

#[no_mangle]
pub extern "C" fn stop() {
    let en = e();
    en.game = None;
    en.view.mine = 0;
}

/// One 60 Hz step of the match. Status bits: 1 waiting, 2 finished, 4 desync.
#[no_mangle]
pub extern "C" fn tick(local: u32) -> u32 {
    match &mut e().game {
        Some(s) => {
            let ran = s.tick(local.to_le_bytes());
            (!ran) as u32 | (s.finished() as u32) << 1 | (s.desync as u32) << 2
        }
        None => 0,
    }
}

/// One step of the bots-only attract mode behind the menu.
#[no_mangle]
pub extern "C" fn tick_demo(seed: u32) {
    let en = e();
    en.demo.step([0; 4]);
    if en.demo.c.phase == sim::Phase::Podium {
        en.demo_seed = en.demo_seed.wrapping_add(1 + seed % 5);
        en.demo = if en.demo_mode >= sim::CUP { demo(en.demo_seed) } else { World::new(en.demo_seed, en.demo_mode, 15, 15) };
        skip_intro(&mut en.demo);
    }
}

/// Point attract mode at one game (or CUP for a mix), used while browsing the lobby.
#[no_mangle]
pub extern "C" fn demo_pick(mode: u32) {
    let en = e();
    en.demo_seed = en.demo_seed.wrapping_add(1);
    en.demo_mode = mode;
    en.demo = if mode >= sim::CUP { demo(en.demo_seed) } else { World::new(en.demo_seed, mode, 15, 15) };
    skip_intro(&mut en.demo);
}

fn skip_intro(w: &mut World) {
    while w.c.phase != sim::Phase::Play {
        w.step([0; 4]);
    }
}

#[no_mangle]
pub extern "C" fn game_count() -> u32 {
    sim::GAMES as u32
}
/// Writes a game's name to the packet buffer and returns its length.
#[no_mangle]
pub extern "C" fn game_name(id: u32) -> u32 {
    let en = e();
    en.pkt.clear();
    en.pkt.extend(sim::INFO[id as usize % sim::GAMES].name.bytes());
    en.pkt.len() as u32
}

/// Draws a mid-match still of a game into the screen buffer, for the picker tiles.
#[no_mangle]
pub extern "C" fn thumb(mode: u32) {
    let en = e();
    let mut w = World::new(4 + mode, mode, 15, 15);
    skip_intro(&mut w);
    for _ in 0..sim::INFO[mode as usize % sim::GAMES].thumb {
        w.step([0; 4]);
    }
    en.view.bare = true;
    w.draw(&mut en.screen, &en.view);
}

#[no_mangle]
pub extern "C" fn render() {
    let en = e();
    en.view.bare = en.game.is_none();
    let w = en.game.as_ref().map_or(&en.demo, |s| &s.world);
    w.draw(&mut en.screen, &en.view);
}
#[no_mangle]
pub extern "C" fn render_logo(t: u32) {
    gfx::logo(&mut e().logo, t);
}
#[no_mangle]
pub extern "C" fn render_icon(slot: u32) {
    let g = &mut e().icon;
    g.wipe();
    gfx::head(g, 2, 3, slot as usize & 3);
}

#[no_mangle]
pub extern "C" fn pace() -> f32 {
    e().game.as_mut().map_or(1.0, |s| s.pace())
}
#[no_mangle]
pub extern "C" fn take_sfx() -> u32 {
    e().game.as_mut().map_or(0, |s| std::mem::take(&mut s.sfx))
}
#[no_mangle]
pub extern "C" fn packet(to: u32) -> u32 {
    let en = e();
    match &en.game {
        Some(s) => {
            s.packet(to as u8, &mut en.pkt);
            en.pkt.len() as u32
        }
        None => 0,
    }
}
#[no_mangle]
pub extern "C" fn receive(from: u32, len: u32) -> u32 {
    let en = e();
    let n = (len as usize).min(en.io.len());
    en.game.as_mut().map_or(0, |s| s.receive(from as u8, &en.io[..n]) as u32)
}
#[no_mangle]
pub extern "C" fn adopt(peer: u32) {
    if let Some(s) = &mut e().game {
        s.adopt(peer as u8);
    }
}
/// 0..4 score, 4..8 place, 8 frame, 9 confirmed, 10 rollbacks, 11 deepest, 12 digest, 13 game id, 14 phase, 15 drift*100, 16..20 inputs known per slot, 20 checksums compared
#[no_mangle]
pub extern "C" fn stat(k: u32) -> i32 {
    let Some(s) = &e().game else { return -1 };
    let c = &s.world.c;
    match k {
        0..=3 => if s.world.is_cup() { c.cup[k as usize] } else { c.score[k as usize] },
        4..=7 => c.place[k as usize - 4] as i32,
        8 => s.frame as i32,
        9 => s.confirmed() as i32,
        10 => s.rollbacks as i32,
        11 => s.deepest as i32,
        12 => s.world.digest() as i32,
        13 => s.world.id as i32,
        14 => c.phase as i32,
        20 => s.compared as i32,
        16..=19 => s.known(k as usize - 16) as i32,
        _ => (s.drift * 100.0) as i32,
    }
}
#[no_mangle]
pub extern "C" fn render_sfx(id: u32) -> u32 {
    e().pcm = audio::effect(id);
    e().pcm.len() as u32
}
#[no_mangle]
pub extern "C" fn render_song(seed: u32) -> u32 {
    e().pcm = audio::song(seed);
    e().pcm.len() as u32
}

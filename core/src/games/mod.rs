//! One file per game. Each is a struct with `new`, `step`, `bot`, `draw`, `at` and `clock`,
//! listed in the `cabinets!` table in sim.rs.
pub mod ball;
pub mod catch;
pub mod crumble;
pub mod cross;
pub mod disco;
pub mod draw;
pub mod farmer;
pub mod flappy;
pub mod fling;
pub mod grenade;
pub mod hamst;
pub mod invaders;
pub mod joust;
pub mod keys;
pub mod kit;
pub mod pong;
pub mod racer;
pub mod roast;
pub mod snake;
pub mod spam;
pub mod spot;
pub mod sumo;
pub mod tails;
pub mod tanks;
pub mod trot;
pub mod wash;
pub mod whack;

use crate::sim::{DOWN, LEFT, RIGHT, UP};

/// Eight-way stick input that heads along (dx, dy).
pub fn steer(dx: f32, dy: f32) -> u8 {
    let mut b = 0;
    if dx.abs() > dy.abs() * 0.4 {
        b |= if dx > 0.0 { RIGHT } else { LEFT };
    }
    if dy.abs() > dx.abs() * 0.4 {
        b |= if dy > 0.0 { DOWN } else { UP };
    }
    b
}

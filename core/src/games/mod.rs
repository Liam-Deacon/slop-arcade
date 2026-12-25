pub mod grenade;
pub mod invaders;
pub mod pong;
pub mod sumo;
pub mod tails;
pub mod wash;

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

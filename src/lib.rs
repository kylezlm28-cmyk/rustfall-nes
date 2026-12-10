//! Mechanics of A-Type and B-Type (one player) of NES Tetris, frame by frame.
//! The rules and addresses cited come from `analysis/REPORT.md`.

pub mod board;
pub mod cpu;
pub mod demo;
pub mod game;
pub mod input;
pub mod piece;
pub mod rng;
pub mod score;

pub use board::Board;
pub use demo::Demo;
pub use game::{Game, State};
pub use input::Buttons;
pub use piece::{Block, Orientation};
pub use rng::{PieceRandomizer, Rng};
pub use score::{Lines, Score};

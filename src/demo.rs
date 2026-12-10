//! Demo: an A-Type game with pieces and input recorded in the ROM, read at
//! run time.

use crate::game::Game;
use crate::input::Buttons;
use crate::rng::Rng;

/// Pairs of buttons and duration (`$DD00`), up to the piece table.
const INPUT: usize = 0xdd00;
const INPUT_END: usize = 0xdf00;
/// Recorded pieces (`$DF00`) and the table that turns them into orientations.
const PIECES: usize = 0xdf00;
const PIECE_IDS: usize = 0x994e;
const LEVEL: u8 = 0;
/// The demo always starts at the same phase: the frame counter and the field
/// redraw have already advanced while the screen was being prepared.
const FIRST_FRAME: u16 = 5;
const ROWS_DRAWN: u8 = 4;

#[derive(Clone)]
pub struct Demo {
    pub game: Game,
    input: Vec<u8>,
    at: usize,
    remaining: u8,
    held: Buttons,
}

impl Demo {
    /// `prg` is the cartridge's 32 KiB of program.
    pub fn new(prg: &[u8], rng: Rng) -> Option<Demo> {
        let slice = |from: usize, len: usize| prg.get(from - 0x8000..from - 0x8000 + len);
        let ids = slice(PIECE_IDS, 8)?;
        let pieces = slice(PIECES, 256)?
            .iter()
            .map(|&b| ids[usize::from(b >> 4 & 7)])
            .collect();
        let mut game = Game::scripted(LEVEL, pieces, rng)?;
        game.frame = FIRST_FRAME;
        game.redraw_row = ROWS_DRAWN;
        Some(Demo {
            game,
            input: slice(INPUT, INPUT_END - INPUT)?.to_vec(),
            at: 0,
            remaining: 0,
            held: Buttons::NONE,
        })
    }

    /// Advances one frame. Returns `false` when the recording ends.
    pub fn step(&mut self) -> bool {
        if self.remaining > 0 {
            self.remaining -= 1;
        } else {
            let Some(&[buttons, duration]) = self.input.get(self.at..self.at + 2) else {
                return false;
            };
            self.at += 2;
            // The original leaves as soon as it loads the last pair.
            if self.at >= self.input.len() {
                return false;
            }
            self.held = Buttons(buttons);
            self.remaining = duration;
        }
        self.game.step(self.held);
        true
    }
}

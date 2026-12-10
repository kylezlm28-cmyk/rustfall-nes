//! Pseudorandom generator (`$AB47`) and piece selection (`$9907`).

use crate::piece::SPAWN;

pub const SEED: u16 = 0x8988;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Rng(pub u16);

impl Default for Rng {
    fn default() -> Self {
        Rng(SEED)
    }
}

impl Rng {
    pub fn advance(&mut self) {
        let bit = ((self.0 >> 9) ^ (self.0 >> 1)) & 1;
        self.0 = (self.0 >> 1) | (bit << 15);
    }

    pub fn high(self) -> u8 {
        (self.0 >> 8) as u8
    }
}

#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
pub struct PieceRandomizer {
    /// Counter of pieces drawn (`$1A`).
    pub count: u8,
    /// Orientation of the previously drawn piece (`$19`); 0 at the start of a game.
    pub previous: u8,
}

impl PieceRandomizer {
    /// Returns the spawn orientation of the next piece.
    pub fn next(&mut self, rng: &mut Rng) -> u8 {
        self.count = self.count.wrapping_add(1);
        let mut i = rng.high().wrapping_add(self.count) & 7;
        if i == 7 || SPAWN[i as usize] == self.previous {
            rng.advance();
            i = ((rng.high() & 7) + self.previous) % 7;
        }
        self.previous = SPAWN[i as usize];
        self.previous
    }
}

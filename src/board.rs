//! The 10x20 playfield, stored as the original's 256-byte page.
//!
//! Bytes outside the visible field are used the way the game uses them: rows
//! above the top (indices that wrap around in 8 bits) and rows 20 and 21.

use crate::piece::ORIENTATIONS;

pub const WIDTH: u8 = 10;
pub const HEIGHT: u8 = 20;
pub const EMPTY: u8 = 0xef;

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Board {
    cells: [u8; 256],
}

impl Default for Board {
    fn default() -> Self {
        Board {
            cells: [EMPTY; 256],
        }
    }
}

fn index(x: u8, y: u8) -> u8 {
    y.wrapping_mul(WIDTH).wrapping_add(x)
}

impl Board {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn raw(&self) -> &[u8; 256] {
        &self.cells
    }

    pub fn filled(&self, x: u8, y: u8) -> bool {
        self.cells[index(x, y) as usize] < EMPTY
    }

    pub fn set(&mut self, x: u8, y: u8, tile: u8) {
        self.cells[index(x, y) as usize] = tile;
    }

    /// `$948B`: does the piece fit in this position?
    pub fn fits(&self, orientation: u8, x: u8, y: u8) -> bool {
        ORIENTATIONS[orientation as usize].blocks.iter().all(|b| {
            let (dx, dy) = (b.dx as u8, b.dy as u8);
            // Accepts rows from -2 to 19.
            if dy.wrapping_add(y).wrapping_add(2) >= HEIGHT + 2 {
                return false;
            }
            let cell = index(x, y).wrapping_add(index(dx, dy));
            self.cells[cell as usize] >= EMPTY && dx.wrapping_add(x) < WIDTH
        })
    }

    /// Writes the four blocks of the piece to the field (`$99A2`).
    pub fn place(&mut self, orientation: u8, x: u8, y: u8) {
        let o = &ORIENTATIONS[orientation as usize];
        for b in o.blocks {
            let cell = index(x, y).wrapping_add(index(b.dx as u8, b.dy as u8));
            self.cells[cell as usize] = o.tile;
        }
    }

    pub fn row_full(&self, row: u8) -> bool {
        let start = row.wrapping_mul(WIDTH);
        (0..WIDTH).all(|x| self.cells[start.wrapping_add(x) as usize] != EMPTY)
    }

    /// `$9AA0`: removes the row, moving everything above it down.
    pub fn remove_row(&mut self, row: u8) {
        // For row 0 the original's counter wraps around and shifts the whole page;
        // that behavior is reproduced here.
        let mut i = row.wrapping_mul(WIDTH).wrapping_sub(1);
        loop {
            if let Some(dst) = i.checked_add(WIDTH) {
                self.cells[dst as usize] = self.cells[i as usize];
            }
            if i == 0 {
                break;
            }
            i -= 1;
        }
        self.cells[..WIDTH as usize].fill(EMPTY);
    }
}

//! Orientations (`$8A9C`), rotation (`$88EE`) and spawning (`$994E`, `$9956`).

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Block {
    pub dx: i8,
    pub dy: i8,
}

#[derive(Clone, Copy, Debug)]
pub struct Orientation {
    /// Value written to the field when the piece locks.
    pub tile: u8,
    pub blocks: [Block; 4],
    /// Target orientation with B (counterclockwise).
    pub ccw: u8,
    /// Target orientation with A (clockwise).
    pub cw: u8,
}

const fn o(tile: u8, b: [(i8, i8); 4], ccw: u8, cw: u8) -> Orientation {
    const fn k(p: (i8, i8)) -> Block {
        Block { dx: p.0, dy: p.1 }
    }
    Orientation {
        tile,
        blocks: [k(b[0]), k(b[1]), k(b[2]), k(b[3])],
        ccw,
        cw,
    }
}

pub const ORIENTATIONS: [Orientation; 19] = [
    // T
    o(0x7b, [(-1, 0), (0, 0), (1, 0), (0, -1)], 3, 1),
    o(0x7b, [(0, -1), (0, 0), (1, 0), (0, 1)], 0, 2),
    o(0x7b, [(-1, 0), (0, 0), (1, 0), (0, 1)], 1, 3),
    o(0x7b, [(0, -1), (-1, 0), (0, 0), (0, 1)], 2, 0),
    // J
    o(0x7d, [(0, -1), (0, 0), (-1, 1), (0, 1)], 7, 5),
    o(0x7d, [(-1, -1), (-1, 0), (0, 0), (1, 0)], 4, 6),
    o(0x7d, [(0, -1), (1, -1), (0, 0), (0, 1)], 5, 7),
    o(0x7d, [(-1, 0), (0, 0), (1, 0), (1, 1)], 6, 4),
    // Z
    o(0x7c, [(-1, 0), (0, 0), (0, 1), (1, 1)], 9, 9),
    o(0x7c, [(1, -1), (0, 0), (1, 0), (0, 1)], 8, 8),
    // O
    o(0x7b, [(-1, 0), (0, 0), (-1, 1), (0, 1)], 10, 10),
    // S
    o(0x7d, [(0, 0), (1, 0), (-1, 1), (0, 1)], 12, 12),
    o(0x7d, [(0, -1), (0, 0), (1, 0), (1, 1)], 11, 11),
    // L
    o(0x7c, [(0, -1), (0, 0), (0, 1), (1, 1)], 16, 14),
    o(0x7c, [(-1, 0), (0, 0), (1, 0), (-1, 1)], 13, 15),
    o(0x7c, [(-1, -1), (0, -1), (0, 0), (0, 1)], 14, 16),
    o(0x7c, [(1, -1), (-1, 0), (0, 0), (1, 0)], 15, 13),
    // I
    o(0x7b, [(0, -2), (0, -1), (0, 0), (0, 1)], 18, 18),
    o(0x7b, [(-2, 0), (-1, 0), (0, 0), (1, 0)], 17, 17),
];

/// Starting orientation of each piece: T, J, Z, O, S, L, I.
pub const SPAWN: [u8; 7] = [2, 7, 8, 10, 11, 14, 18];

/// Converts any orientation into the spawn orientation of the same piece.
pub const SPAWN_OF: [u8; 19] = [
    2, 2, 2, 2, 7, 7, 7, 7, 8, 8, 10, 11, 11, 14, 14, 14, 14, 18, 18,
];

pub const SPAWN_X: u8 = 5;
pub const SPAWN_Y: u8 = 0;

/// Orientation the game uses for "no visible piece" after clearing lines.
pub const HIDDEN: u8 = 19;

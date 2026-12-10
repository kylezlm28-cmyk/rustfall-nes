//! Controller buttons, in the bit order used by the game.

use std::ops::BitOr;

#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
pub struct Buttons(pub u8);

impl Buttons {
    pub const NONE: Buttons = Buttons(0);
    pub const RIGHT: Buttons = Buttons(0x01);
    pub const LEFT: Buttons = Buttons(0x02);
    pub const DOWN: Buttons = Buttons(0x04);
    pub const UP: Buttons = Buttons(0x08);
    pub const B: Buttons = Buttons(0x40);
    pub const A: Buttons = Buttons(0x80);

    pub fn any(self, other: Buttons) -> bool {
        self.0 & other.0 != 0
    }

    /// True if Down is the only one of the four directions being held.
    pub fn only_down(self) -> bool {
        self.0 & 0x0f == Self::DOWN.0
    }
}

impl BitOr for Buttons {
    type Output = Buttons;
    fn bitor(self, rhs: Buttons) -> Buttons {
        Buttons(self.0 | rhs.0)
    }
}

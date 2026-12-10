//! Lines, level and score (`$9B58`), with the same BCD arithmetic.

/// Points for 0 to 4 lines, in BCD: (low byte, middle byte). Table `$9CA5`.
const LINE_POINTS: [(u8, u8); 5] = [
    (0x00, 0x00),
    (0x40, 0x00),
    (0x00, 0x01),
    (0x00, 0x03),
    (0x00, 0x12),
];

/// B-Type victory bonus (`$9E47`): 1000 points per unit of level and per step
/// of height.
pub fn b_type_bonus(level: u8, height: u8) -> u32 {
    (u32::from(level % 10) + u32::from(height)) * 1000
}

/// Score in three BCD bytes, from least to most significant.
#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
pub struct Score(pub [u8; 3]);

fn fix_low_digit(v: u8) -> u8 {
    if v & 0x0f >= 10 {
        v.wrapping_add(6)
    } else {
        v
    }
}

impl Score {
    pub fn from_value(v: u32) -> Self {
        let bcd = |n: u32| (((n / 10 % 10) << 4) | (n % 10)) as u8;
        Score([bcd(v % 100), bcd(v / 100 % 100), bcd(v / 10_000 % 100)])
    }

    pub fn value(self) -> u32 {
        let dec = |b: u8| u32::from(b >> 4) * 10 + u32::from(b & 0x0f);
        dec(self.0[0]) + dec(self.0[1]) * 100 + dec(self.0[2]) * 10_000
    }

    /// Soft drop points. They only count from 2 up.
    pub fn add_soft_drop(&mut self, held: u8) {
        if (held.wrapping_sub(2) as i8) < 0 {
            return;
        }
        let mut low = fix_low_digit(held.wrapping_add(self.0[0].wrapping_sub(1)));
        if low & 0xf0 >= 0xa0 {
            // Quirk of the original: the units digit is lost here.
            low = (low & 0xf0).wrapping_add(0x60);
            self.0[1] = self.0[1].wrapping_add(1);
        }
        self.0[0] = low;
    }

    /// Adds the points for `cleared` lines, `level + 1` times.
    pub fn add_lines(&mut self, cleared: u8, level: u8) {
        let (points_low, points_mid) = LINE_POINTS[cleared as usize];
        let mut times = level.wrapping_add(1);
        loop {
            let [low, mid, high] = &mut self.0;
            *low = low.wrapping_add(points_low);
            if *low >= 0xa0 {
                *low = low.wrapping_add(0x60);
                *mid = mid.wrapping_add(1);
            }
            *mid = fix_low_digit(mid.wrapping_add(points_mid));
            if *mid & 0xf0 >= 0xa0 {
                *mid = mid.wrapping_add(0x60);
                *high = high.wrapping_add(1);
            }
            *high = fix_low_digit(*high);
            if *high & 0xf0 >= 0xa0 {
                self.0 = [0x99; 3];
            }
            times = times.wrapping_sub(1);
            if times == 0 {
                break;
            }
        }
    }
}

/// Line total: tens and units in BCD, hundreds in binary.
#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
pub struct Lines {
    pub low: u8,
    pub hundreds: u8,
}

impl Lines {
    pub fn from_value(v: u16) -> Self {
        Lines {
            low: (((v / 10 % 10) << 4) | (v % 10)) as u8,
            hundreds: (v / 100) as u8,
        }
    }

    pub fn value(self) -> u16 {
        u16::from(self.hundreds) * 100 + u16::from(self.low >> 4) * 10 + u16::from(self.low & 0x0f)
    }

    /// Takes lines off in B-Type (`$9B80`), stopping at zero.
    pub fn remove(&mut self, count: u8) {
        let low = self.low.wrapping_sub(count);
        self.low = if low & 0x80 != 0 {
            0
        } else if low & 0x0f >= 10 {
            low - 6
        } else {
            low
        };
    }

    /// Counts one line and raises the level when the original's rule says so.
    pub fn add_one(&mut self, level: &mut u8) {
        self.low = fix_low_digit(self.low.wrapping_add(1));
        if self.low & 0x0f == 0 && self.low & 0xf0 >= 0xa0 {
            self.low &= 0x0f;
            self.hundreds = self.hundreds.wrapping_add(1);
        }
        if self.low & 0x0f == 0 {
            let threshold = (u16::from_le_bytes([self.low, self.hundreds]) >> 4) as u8;
            if (level.wrapping_sub(threshold) as i8) < 0 {
                *level = level.wrapping_add(1);
            }
        }
    }
}

//! Gamepads translated into NES buttons: XInput compatible ones and, through
//! the Windows joystick API, Sony ones (DualSense and DualShock 4).

use crate::app::Keys;
use rustfall::Buttons;

// Bits of `XINPUT_GAMEPAD.wButtons`.
const DPAD: [(u16, Buttons); 4] = [
    (0x0001, Buttons::UP),
    (0x0002, Buttons::DOWN),
    (0x0004, Buttons::LEFT),
    (0x0008, Buttons::RIGHT),
];
const START: u16 = 0x0010;
const VIEW: u16 = 0x0020;
/// LB or L1: plays the role of Esc, to go back to the menu and quit without a keyboard.
const SHOULDER: u16 = 0x0100;
/// Buttons follow their position on the NES controller: A right, B left.
/// Right (B) and top (Y) are A; bottom (A) and left (X) are B.
const NES_A: u16 = 0x2000 | 0x8000;
const NES_B: u16 = 0x1000 | 0x4000;

/// How far the stick must move from the center (half of its travel).
const THRESHOLD: i32 = 16_384;

/// Translates the state of a gamepad. `x` and `y` are the left stick, with
/// `y` positive upwards.
pub fn keys(buttons: u16, x: i16, y: i16) -> Keys {
    let mut pad = Buttons::NONE;
    for (bit, button) in DPAD {
        if buttons & bit != 0 {
            pad = pad | button;
        }
    }
    // Only the more tilted axis counts: an unintended diagonal would get in the
    // way of soft drop and sideways movement.
    let (x, y) = (i32::from(x), i32::from(y));
    if x.abs().max(y.abs()) >= THRESHOLD {
        pad = pad
            | match (x.abs() > y.abs(), x > 0, y > 0) {
                (true, true, _) => Buttons::RIGHT,
                (true, false, _) => Buttons::LEFT,
                (false, _, true) => Buttons::UP,
                (false, _, false) => Buttons::DOWN,
            };
    }
    if buttons & NES_A != 0 {
        pad = pad | Buttons::A;
    }
    if buttons & NES_B != 0 {
        pad = pad | Buttons::B;
    }
    Keys {
        pad,
        start: buttons & START != 0,
        select: buttons & VIEW != 0,
        back: buttons & SHOULDER != 0,
        ..Keys::default()
    }
}

/// Positions of the buttons in the report of Sony gamepads.
const SONY: [(u32, u16); 7] = [
    (0, 0x4000),   // square: left
    (1, 0x1000),   // cross: bottom
    (2, 0x2000),   // circle: right
    (3, 0x8000),   // triangle: top
    (4, SHOULDER), // L1
    (8, VIEW),     // Create or Share
    (9, START),    // Options
];

/// Translates the state of a Sony gamepad. `pov` is the D-pad direction in
/// hundredths of a degree (above 36000, released); axes go from 0 to 65535,
/// with `y` growing downwards.
pub fn sony_keys(buttons: u32, pov: u32, x: u32, y: u32) -> Keys {
    let mut translated = 0;
    for (position, bit) in SONY {
        if buttons & (1 << position) != 0 {
            translated |= bit;
        }
    }
    if pov < 36_000 {
        // Each direction also covers the two neighboring diagonals.
        for (center, (bit, _)) in [0, 18_000, 27_000, 9_000].into_iter().zip(DPAD) {
            let distance = pov.abs_diff(center);
            if distance.min(36_000 - distance) <= 4_500 {
                translated |= bit;
            }
        }
    }
    let centered = |v: u32| v.min(65_535) as i32 - 32_768;
    let up = (-1 - centered(y)) as i16;
    keys(translated, centered(x) as i16, up)
}

#[cfg(windows)]
pub use device::Gamepads;

#[cfg(windows)]
mod device {
    use super::*;

    #[repr(C)]
    #[derive(Default)]
    struct State {
        packet: u32,
        buttons: u16,
        left_trigger: u8,
        right_trigger: u8,
        left_x: i16,
        left_y: i16,
        right_x: i16,
        right_y: i16,
    }

    #[link(name = "xinput9_1_0")]
    extern "system" {
        fn XInputGetState(user: u32, state: *mut State) -> u32;
    }

    /// `JOYINFOEX`.
    #[repr(C)]
    #[derive(Default)]
    struct JoyState {
        size: u32,
        flags: u32,
        x: u32,
        y: u32,
        other_axes: [u32; 4],
        buttons: u32,
        button_number: u32,
        pov: u32,
        reserved: [u32; 2],
    }

    /// `JOYCAPSW`, of which only the manufacturer matters.
    #[repr(C, align(4))]
    struct JoyCaps {
        manufacturer: u16,
        rest: [u16; 363],
    }

    #[link(name = "winmm")]
    extern "system" {
        fn joyGetPosEx(id: u32, state: *mut JoyState) -> u32;
        fn joyGetDevCapsW(id: usize, caps: *mut JoyCaps, size: u32) -> u32;
    }

    const SONY_VENDOR: u16 = 0x054c;
    const RETURN_ALL: u32 = 0xff;

    const USERS: u32 = 4;
    const JOYSTICKS: u32 = 16;
    /// Asking about an absent gamepad is slow, so the search is spread out.
    const SEARCH_FRAMES: u32 = 15;

    #[derive(Default)]
    pub struct Gamepads {
        connected: [bool; USERS as usize],
        sony: [bool; JOYSTICKS as usize],
        frames: u32,
        next: u32,
    }

    fn joystick(id: u32) -> Option<JoyState> {
        let mut state = JoyState {
            size: std::mem::size_of::<JoyState>() as u32,
            flags: RETURN_ALL,
            ..JoyState::default()
        };
        // SAFETY: structure with the stated layout and size.
        (unsafe { joyGetPosEx(id, &mut state) } == 0).then_some(state)
    }

    fn is_sony(id: u32) -> bool {
        let mut caps = JoyCaps {
            manufacturer: 0,
            rest: [0; 363],
        };
        let size = std::mem::size_of::<JoyCaps>() as u32;
        // SAFETY: structure with the stated layout and size.
        let found = unsafe { joyGetDevCapsW(id as usize, &mut caps, size) } == 0;
        found && caps.manufacturer == SONY_VENDOR && joystick(id).is_some()
    }

    fn state(user: u32) -> Option<State> {
        let mut state = State::default();
        // SAFETY: `state` has the layout of `XINPUT_STATE` and lives through the call.
        (unsafe { XInputGetState(user, &mut state) } == 0).then_some(state)
    }

    impl Gamepads {
        fn search(&mut self, id: u32) {
            if id < USERS && !self.connected[id as usize] {
                self.connected[id as usize] = state(id).is_some();
            }
            if !self.sony[id as usize] {
                self.sony[id as usize] = is_sony(id);
            }
        }

        /// Combines the buttons of every connected gamepad. Call once per frame.
        pub fn read(&mut self) -> Keys {
            if self.frames == 0 {
                // On opening, searches every slot at once.
                (0..JOYSTICKS).for_each(|id| self.search(id));
            } else if self.frames.is_multiple_of(SEARCH_FRAMES) {
                // Afterwards, one at a time, to find gamepads connected later.
                self.search(self.next);
                self.next = (self.next + 1) % JOYSTICKS;
            }
            self.frames = self.frames.wrapping_add(1);
            let mut all = Keys::default();
            for user in 0..USERS {
                if !self.connected[user as usize] {
                    continue;
                }
                match state(user) {
                    Some(s) => all = all.merge(keys(s.buttons, s.left_x, s.left_y)),
                    None => self.connected[user as usize] = false,
                }
            }
            for id in 0..JOYSTICKS {
                if !self.sony[id as usize] {
                    continue;
                }
                match joystick(id) {
                    Some(s) => all = all.merge(sony_keys(s.buttons, s.pov, s.x, s.y)),
                    None => self.sony[id as usize] = false,
                }
            }
            all
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn reading_works_with_or_without_a_gamepad() {
            let mut pads = Gamepads::default();
            let mut held = Keys::default();
            for _ in 0..SEARCH_FRAMES * JOYSTICKS + 1 {
                held = pads.read();
            }
            let count = |list: &[bool]| list.iter().filter(|&&c| c).count();
            println!(
                "connected gamepads: {} XInput, {} Sony; buttons now {:02x}, start {}",
                count(&pads.connected),
                count(&pads.sony),
                held.pad.0,
                held.start
            );
            assert_eq!(std::mem::size_of::<JoyState>(), 52);
            assert_eq!(std::mem::size_of::<JoyCaps>(), 728);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn buttons_follow_the_nes_positions() {
        assert_eq!(keys(0x2000, 0, 0).pad, Buttons::A);
        assert_eq!(keys(0x1000, 0, 0).pad, Buttons::B);
        assert_eq!(keys(0x8000, 0, 0).pad, Buttons::A);
        assert_eq!(keys(0x4000, 0, 0).pad, Buttons::B);
        let k = keys(START | VIEW, 0, 0);
        assert!(k.start && k.select && !k.back && !k.up_rotates);
        for (bit, button) in DPAD {
            assert_eq!(keys(bit, 0, 0).pad, button);
        }
        let k = keys(SHOULDER, 0, 0);
        assert!(k.back && !k.start && k.pad == Buttons::NONE);
    }

    #[test]
    fn sony_gamepad_is_translated_by_position() {
        const REST: u32 = 65_535;
        let at = |buttons, pov| sony_keys(buttons, pov, 32_767, 32_767);
        assert_eq!(at(0, REST).pad, Buttons::NONE, "at rest");
        assert_eq!(at(1 << 2, REST).pad, Buttons::A);
        assert_eq!(at(1 << 3, REST).pad, Buttons::A);
        assert_eq!(at(1 << 1, REST).pad, Buttons::B);
        assert_eq!(at(1 << 0, REST).pad, Buttons::B);
        assert!(at(1 << 9, REST).start && at(1 << 8, REST).select);
        assert!(at(1 << 4, REST).back && !at(1 << 9, REST).back);
        assert_eq!(at(0, 0).pad, Buttons::UP);
        assert_eq!(at(0, 9_000).pad, Buttons::RIGHT);
        assert_eq!(at(0, 18_000).pad, Buttons::DOWN);
        assert_eq!(at(0, 27_000).pad, Buttons::LEFT);
        assert_eq!(at(0, 31_500).pad, Buttons::UP | Buttons::LEFT);
        // Stick: y grows downwards.
        assert_eq!(sony_keys(0, REST, 32_767, 65_535).pad, Buttons::DOWN);
        assert_eq!(sony_keys(0, REST, 32_767, 0).pad, Buttons::UP);
        assert_eq!(sony_keys(0, REST, 0, 32_767).pad, Buttons::LEFT);
        assert_eq!(sony_keys(0, REST, 65_535, 32_767).pad, Buttons::RIGHT);
    }

    #[test]
    fn stick_counts_one_axis_at_a_time_beyond_the_dead_zone() {
        assert_eq!(keys(0, 16_000, -16_000).pad, Buttons::NONE);
        assert_eq!(keys(0, 20_000, -17_000).pad, Buttons::RIGHT);
        assert_eq!(keys(0, -17_000, -20_000).pad, Buttons::DOWN);
        assert_eq!(keys(0, i16::MIN, 0).pad, Buttons::LEFT);
        assert_eq!(keys(0, 0, i16::MAX).pad, Buttons::UP);
    }
}

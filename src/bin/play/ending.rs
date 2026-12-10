//! Endings: the B-Type bonus count (`$9E49`) and the A-Type rocket (`$A926`).
//! Whatever moves on them is animated by the original code.

use rustfall::cpu::Cpu;
use rustfall::score::b_type_bonus;
use rustfall::Score;

/// Music of the screen (`$06F5`).
pub const MUSIC: u8 = 10;
const COUNT: u8 = 1;
const CHIME: u8 = 2;

/// Original routines that set up the characters and the rocket, and the one
/// that moves both (`$C1` chooses which).
const SET_UP: u16 = 0xa463;
const SET_UP_ROCKET: u16 = 0xa96e;
const ANIMATE: u16 = 0xa527;
/// Minimum frames on the rocket screen before Start is accepted.
const ROCKET_INTRO: u32 = 0x80;

const INTRO_FRAMES: u16 = 0x80;
const PAUSE_FRAMES: u16 = 0x40;
const STEP_FRAMES: u16 = 2;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Stage {
    Intro,
    Level,
    Height,
    HeightDone,
    Done,
}

pub struct Ending {
    /// Last digit of the level, which chooses the background.
    pub level: u8,
    pub height: u8,
    /// The numbers on the screen: points, what is left to count and total.
    pub score: u32,
    pub level_left: u8,
    pub height_left: u8,
    pub total: u32,
    base: u32,
    stage: Stage,
    wait: u16,
    /// Without the ROM there are no characters.
    animation: Option<Animation>,
}

impl Ending {
    pub fn new(level: u8, height: u8, score: u32, prg: Option<&[u8]>) -> Self {
        let level = level % 10;
        let variables = [(0x44, level), (0x59, height), (0x79, height), (0xc1, 1)];
        let animation = prg.and_then(|prg| Animation::new(prg, SET_UP, &variables));
        Ending {
            level,
            height,
            score,
            level_left: level * 10,
            height_left: height * 10,
            total: 0,
            base: score,
            stage: Stage::Intro,
            wait: INTRO_FRAMES,
            animation,
        }
    }

    /// Score at the end of the count.
    pub fn final_score(&self) -> u32 {
        (self.base + b_type_bonus(self.level, self.height)).min(999_999)
    }

    /// The count is over and Start is accepted.
    pub fn ready(&self) -> bool {
        self.stage == Stage::Done && self.wait == 0
    }

    /// One frame. Returns the requested effects (`$06F0` and `$06F1`).
    pub fn step(&mut self) -> [u8; 2] {
        let mut effects = [self.animation.as_mut().map_or(0, Animation::step), 0];
        if self.wait > 0 {
            self.wait -= 1;
            return effects;
        }
        match self.stage {
            Stage::Intro => {
                self.total = self.score;
                self.score = 0;
                effects[1] = CHIME;
                self.wait = PAUSE_FRAMES;
                self.stage = Stage::Level;
            }
            Stage::Level if self.level_left == 0 => self.stage = Stage::Height,
            Stage::Level => {
                self.level_left -= 1;
                effects[1] = self.add_hundred();
                if self.level_left == 0 {
                    self.wait += PAUSE_FRAMES;
                    self.stage = Stage::Height;
                }
            }
            Stage::Height if self.height_left == 0 => self.stage = Stage::Done,
            Stage::Height => {
                self.height_left -= 1;
                effects[1] = self.add_hundred();
                if self.height_left == 0 {
                    self.stage = Stage::HeightDone;
                }
            }
            Stage::HeightDone => {
                effects[1] = CHIME;
                self.wait = PAUSE_FRAMES;
                self.stage = Stage::Done;
            }
            Stage::Done => {}
        }
        effects
    }

    fn add_hundred(&mut self) -> u8 {
        self.total = (self.total + 100).min(999_999);
        self.wait = STEP_FRAMES;
        COUNT
    }

    pub fn sprites(&self) -> &[[u8; 4]] {
        sprites(&self.animation)
    }
}

/// Size of the rocket, from 0 to 4, according to the score (`$A96E`).
pub fn rocket_size(score: u32) -> u8 {
    [50_000, 70_000, 100_000, 120_000]
        .iter()
        .filter(|&&limit| score >= limit)
        .count() as u8
}

/// Launch at the end of an A-Type game with 30,000 points or more.
pub struct Rocket {
    pub score: u32,
    pub size: u8,
    frames: u32,
    animation: Option<Animation>,
}

impl Rocket {
    pub fn new(score: u32, prg: Option<&[u8]>) -> Self {
        // The routine reads the two highest digits of the score, in BCD.
        let high = Score::from_value(score).0[2];
        let animation = prg.and_then(|prg| Animation::new(prg, SET_UP_ROCKET, &[(0x75, high)]));
        Rocket {
            score,
            size: rocket_size(score),
            frames: 0,
            animation,
        }
    }

    /// One frame. Returns the requested effects.
    pub fn step(&mut self) -> [u8; 2] {
        self.frames = self.frames.saturating_add(1);
        [self.animation.as_mut().map_or(0, Animation::step), 0]
    }

    /// The rocket is gone (`$C5` reached zero) and Start is accepted.
    pub fn ready(&self) -> bool {
        self.frames > ROCKET_INTRO && self.animation.as_ref().is_none_or(|a| a.cpu.mem[0xc5] == 0)
    }

    pub fn sprites(&self) -> &[[u8; 4]] {
        sprites(&self.animation)
    }
}

fn sprites(animation: &Option<Animation>) -> &[[u8; 4]] {
    animation.as_ref().map_or(&[], |a| &a.sprites)
}

/// The ROM's animation routines running in the interpreter.
struct Animation {
    cpu: Cpu,
    /// Sprites of the frame, as in OAM: y, tile, attributes, x.
    sprites: Vec<[u8; 4]>,
    failed: bool,
}

impl Animation {
    fn new(prg: &[u8], set_up: u16, variables: &[(usize, u8)]) -> Option<Self> {
        let mut cpu = Cpu::new(prg);
        cpu.skip_calls_from = 0xe000;
        for &(address, v) in variables {
            cpu.mem[address] = v;
        }
        cpu.call(set_up).ok()?;
        Some(Animation {
            cpu,
            sprites: Vec::new(),
            failed: false,
        })
    }

    /// Runs one frame and returns the effect the animation asks for.
    fn step(&mut self) -> u8 {
        if self.failed {
            return 0;
        }
        let cpu = &mut self.cpu;
        cpu.mem[0x200..0x300].fill(0xff);
        cpu.mem[0xb3] = 0;
        cpu.mem[0x6f0] = 0;
        if cpu.call(ANIMATE).is_err() {
            self.failed = true;
            self.sprites.clear();
            cpu.mem[0xc5] = 0;
            return 0;
        }
        cpu.mem[0xb1] = cpu.mem[0xb1].wrapping_add(1);
        self.sprites = cpu.mem[0x200..0x300]
            .as_chunks::<4>()
            .0
            .iter()
            .filter(|s| s[0] < 0xef)
            .map(|s| [s[0], s[1], s[2], s[3]])
            .collect();
        cpu.mem[0x6f0]
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::assets::test_assets;

    fn finish(ending: &mut Ending) {
        let mut frames = 0;
        while !ending.ready() {
            ending.step();
            frames += 1;
            assert!(frames < 2_000, "the count does not end");
        }
    }

    #[test]
    fn count_adds_the_bonus_to_the_total() {
        for level in 0..20 {
            for height in 0..6 {
                let mut e = Ending::new(level, height, 12_345, None);
                finish(&mut e);
                assert_eq!(e.total, 12_345 + b_type_bonus(level, height));
                assert_eq!(e.total, e.final_score());
                assert_eq!((e.score, e.level_left, e.height_left), (0, 0, 0));
            }
        }
    }

    #[test]
    fn original_characters_appear_on_every_background() {
        let Some(assets) = test_assets() else { return };
        for level in 0..10 {
            for height in 0..6 {
                let mut e = Ending::new(level, height, 0, Some(assets.prg()));
                let mut most = 0;
                for _ in 0..3_000 {
                    e.step();
                    most = most.max(e.sprites().len());
                }
                assert!(
                    e.animation.as_ref().is_some_and(|a| !a.failed),
                    "animation failed: level {level}, height {height}"
                );
                assert!(most > 0, "no sprites: level {level}, height {height}");
            }
        }
    }

    #[test]
    fn rocket_size_matches_the_original() {
        let Some(assets) = test_assets() else { return };
        for score in (30_000..=999_999).step_by(997).chain([
            49_999, 50_000, 69_999, 70_000, 99_999, 100_000, 119_999, 120_000,
        ]) {
            let rocket = Rocket::new(score, Some(assets.prg()));
            let original = rocket.animation.as_ref().unwrap().cpu.mem[0xc4];
            assert_eq!(rocket.size, original, "{score} points");
        }
    }

    #[test]
    fn each_rocket_waits_rises_and_disappears() {
        let Some(assets) = test_assets() else { return };
        for score in [30_000, 50_000, 70_000, 100_000, 120_000] {
            let mut rocket = Rocket::new(score, Some(assets.prg()));
            rocket.step();
            let pad = rocket.sprites()[0][0];
            let (mut frames, mut roared) = (1, false);
            while !rocket.ready() {
                roared |= rocket.step()[0] == 3;
                // Standing on the pad for 240 frames.
                if frames < 240 {
                    assert_eq!(rocket.sprites()[0][0], pad, "frame {frames}");
                }
                frames += 1;
                assert!(
                    frames < 1_000,
                    "the rocket for {score} points did not take off"
                );
            }
            rocket.step();
            assert!(roared && rocket.sprites().is_empty(), "{score} points");
        }
    }

    #[test]
    fn without_the_rom_the_rocket_only_waits() {
        let mut rocket = Rocket::new(30_000, None);
        for _ in 0..ROCKET_INTRO {
            rocket.step();
            assert!(!rocket.ready());
        }
        rocket.step();
        assert!(rocket.ready());
    }
}

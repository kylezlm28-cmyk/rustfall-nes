//! A game: one state per frame (`$81B2`), followed by the NMI work.

use crate::board::{Board, EMPTY, HEIGHT, WIDTH};
use crate::input::Buttons;
use crate::piece::{HIDDEN, ORIENTATIONS, SPAWN_OF, SPAWN_X, SPAWN_Y};
use crate::rng::{PieceRandomizer, Rng};
use crate::score::{Lines, Score};

/// Numbers of the effects the game asks the sound driver for.
pub mod sound {
    pub const GAME_OVER: u8 = 2;
    pub const SHIFT: u8 = 3;
    pub const TETRIS: u8 = 4;
    pub const ROTATE: u8 = 5;
    pub const LEVEL_UP: u8 = 6;
    pub const LOCK: u8 = 7;
    pub const FLASH: u8 = 9;
    pub const LINE: u8 = 10;
}

/// Lines to clear in B-Type, in BCD.
const B_GOAL: u8 = 0x25;
/// Cells drawn at random for the initial garbage (`$887C`).
const GARBAGE: [u8; 8] = [EMPTY, 0x7b, EMPTY, 0x7c, 0x7d, 0x7d, EMPTY, EMPTY];
/// Last index of the emptied part of the field for each height (`$8876`).
const CLEARED_UP_TO: [u8; 6] = [200, 170, 150, 120, 100, 80];
pub const MAX_HEIGHT: u8 = 5;
/// "SUCCESS!" frame written from row 7 on winning (`$A42E`).
const SUCCESS: [u8; 30] = [
    0x38, 0x39, 0x39, 0x39, 0x39, 0x39, 0x39, 0x39, 0x39, 0x3a, 0x3b, 0x1c, 0x1e, 0x0c, 0x0c, 0x0e,
    0x1c, 0x1c, 0x28, 0x3c, 0x3d, 0x3e, 0x3e, 0x3e, 0x3e, 0x3e, 0x3e, 0x3e, 0x3e, 0x3f,
];

/// Frames per row on levels 0 to 28 (`$898E`).
const GRAVITY: [u8; 29] = [
    48, 43, 38, 33, 28, 23, 18, 13, 8, 6, 5, 5, 5, 4, 4, 4, 3, 3, 3, 2, 2, 2, 2, 2, 2, 2, 2, 2, 2,
];

pub fn frames_per_drop(level: u8) -> u8 {
    GRAVITY.get(level as usize).copied().unwrap_or(1)
}

pub const DAS_DELAY: u8 = 16;
pub const DAS_RELOAD: u8 = 10;
/// Initial value of the soft drop counter: a 96-frame wait.
pub const FIRST_PIECE_DELAY: u8 = 0xa0;
/// Marks "field redraw finished" in `redraw_row`.
pub const REDRAW_DONE: u8 = 0x20;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum State {
    Control,
    Lock,
    CheckRows,
    Animate,
    UpdateScore,
    /// B-Type goal check; in A-Type it only spends a frame.
    BTypeCheck,
    /// Lines sent by the opponent; with one player it only spends a frame.
    Garbage,
    Spawn,
    GameOver,
    /// B-Type goal reached.
    Won,
}

#[derive(Clone, Debug)]
pub struct Game {
    pub board: Board,
    /// Height of the initial garbage in B-Type; `None` in A-Type.
    pub height: Option<u8>,
    pub state: State,
    pub x: u8,
    pub y: u8,
    pub orientation: u8,
    pub next: u8,
    pub level: u8,
    pub lines: Lines,
    pub score: Score,
    pub rng: Rng,
    pub randomizer: PieceRandomizer,
    pub fall_timer: u8,
    pub das: u8,
    /// Soft drop counter (`$4E`); negative during the initial wait.
    pub down_timer: u8,
    /// Rows moved down while holding Down (`$4F`).
    pub soft_drop: u8,
    /// Next row to redraw (`$49`). Delays locking and spawning.
    pub redraw_row: u8,
    pub row_offset: u8,
    pub cleared: u8,
    pub animation_step: u8,
    pub frame: u16,
    /// Effects requested in this frame (`$06F0` and `$06F1`); 0 means none.
    pub sounds: [u8; 2],
    /// There are blocks near the top, which speeds up the music (`$BA`).
    pub danger: bool,
    flash_sound: u8,
    held: Buttons,
    /// Recorded pieces, used instead of random ones, and how many have come out.
    script: Option<(Vec<u8>, u8)>,
}

impl Game {
    /// Starts a game. `rng` depends on how many frames went by in the original's
    /// menus, so it is a parameter.
    pub fn new(level: u8, mut rng: Rng) -> Self {
        let mut randomizer = PieceRandomizer::default();
        let orientation = randomizer.next(&mut rng);
        rng.advance();
        let next = randomizer.next(&mut rng);
        Game {
            board: Board::new(),
            height: None,
            state: State::Control,
            x: SPAWN_X,
            y: SPAWN_Y,
            orientation,
            next,
            level,
            lines: Lines::default(),
            score: Score::default(),
            rng,
            randomizer,
            fall_timer: 0,
            das: 0,
            down_timer: FIRST_PIECE_DELAY,
            soft_drop: 0,
            redraw_row: 0,
            row_offset: 0,
            cleared: 0,
            animation_step: 0,
            frame: 0,
            sounds: [0, 0],
            danger: false,
            flash_sound: 0,
            held: Buttons::NONE,
            script: None,
        }
    }

    /// A-Type game whose pieces come from a list of 256 orientations, as in the
    /// demo (`$98EB`).
    pub fn scripted(level: u8, pieces: Vec<u8>, rng: Rng) -> Option<Self> {
        if pieces.len() != 256 || pieces.iter().any(|&p| usize::from(p) >= ORIENTATIONS.len()) {
            return None;
        }
        let mut game = Game::new(level, rng);
        game.orientation = pieces[0];
        game.next = pieces[1];
        game.script = Some((pieces, 2));
        Some(game)
    }

    fn draw_piece(&mut self) -> u8 {
        match &mut self.script {
            Some((pieces, at)) => {
                let piece = pieces[usize::from(*at)];
                *at = at.wrapping_add(1);
                piece
            }
            None => self.randomizer.next(&mut self.rng),
        }
    }

    /// Starts a B-Type game: 25 lines, with garbage up to the given height.
    pub fn new_b(level: u8, height: u8, rng: Rng) -> Self {
        let mut game = Game::new(level, rng);
        let height = height.min(MAX_HEIGHT);
        game.height = Some(height);
        game.lines = Lines {
            low: B_GOAL,
            hundreds: 0,
        };
        game.rng.advance();
        game.add_garbage(height);
        game
    }

    /// `$87DC`: fills the bottom 12 rows at random, then empties down to the height.
    fn add_garbage(&mut self, height: u8) {
        for row in 8..HEIGHT {
            for x in (0..WIDTH).rev() {
                self.rng.advance();
                self.board
                    .set(x, row, GARBAGE[usize::from(self.rng.high() & 7)]);
            }
            // Every row gets at least one hole.
            let gap = loop {
                self.rng.advance();
                let x = self.rng.high() & 0x0f;
                if x < WIDTH {
                    break x;
                }
            };
            self.board.set(gap, row, EMPTY);
            // The original waits one frame between rows.
            self.rng.advance();
        }
        for i in 0..=CLEARED_UP_TO[usize::from(height)] {
            self.board.set(i, 0, EMPTY);
        }
    }

    /// Advances one frame with the buttons held during it.
    pub fn step(&mut self, held: Buttons) {
        let pressed = Buttons(held.0 & !self.held.0);
        self.held = held;
        self.sounds = [0, std::mem::take(&mut self.flash_sound)];
        self.fall_timer = self.fall_timer.wrapping_add(1);
        match self.state {
            State::Control => {
                self.shift(held, pressed);
                self.rotate(pressed);
                self.fall(held, pressed);
            }
            State::Lock => self.lock(),
            State::CheckRows => self.check_row(),
            State::Animate => {}
            State::UpdateScore => self.update_score(),
            State::BTypeCheck => self.check_goal(),
            State::Garbage => self.state = State::Spawn,
            State::Spawn => self.spawn(),
            State::GameOver | State::Won => {}
        }
        self.vblank();
    }

    /// `$A3F2`: in B-Type, whoever brings the line counter to zero wins.
    fn check_goal(&mut self) {
        if self.height.is_some() && self.lines.low == 0 {
            for (i, &tile) in SUCCESS.iter().enumerate() {
                self.board.set(70 + i as u8, 0, tile);
            }
            // The redraw still running since the animation will show the frame.
            self.state = State::Won;
        } else {
            self.state = State::Garbage;
        }
    }

    /// `$89AE`
    fn shift(&mut self, held: Buttons, pressed: Buttons) {
        let sides = Buttons::LEFT | Buttons::RIGHT;
        if held.any(Buttons::DOWN) {
            return;
        }
        if pressed.any(sides) {
            self.das = 0;
        } else if held.any(sides) {
            self.das = self.das.wrapping_add(1);
            if (self.das.wrapping_sub(DAS_DELAY) as i8) < 0 {
                return;
            }
            self.das = DAS_RELOAD;
        } else {
            return;
        }
        let target = if held.any(Buttons::RIGHT) {
            self.x.wrapping_add(1)
        } else if held.any(Buttons::LEFT) {
            self.x.wrapping_sub(1)
        } else {
            return;
        };
        if self.board.fits(self.orientation, target, self.y) {
            self.x = target;
            self.sounds[1] = sound::SHIFT;
        } else {
            self.das = DAS_DELAY;
        }
    }

    /// `$88AB`
    fn rotate(&mut self, pressed: Buttons) {
        let current = &ORIENTATIONS[self.orientation as usize];
        let target = if pressed.any(Buttons::A) {
            current.cw
        } else if pressed.any(Buttons::B) {
            current.ccw
        } else {
            return;
        };
        if self.board.fits(target, self.x, self.y) {
            self.orientation = target;
            self.sounds[1] = sound::ROTATE;
        }
    }

    /// `$8914`
    fn fall(&mut self, held: Buttons, pressed: Buttons) {
        if (self.down_timer as i8) < 0 {
            if !pressed.any(Buttons::DOWN) {
                self.down_timer = self.down_timer.wrapping_add(1);
                return;
            }
            self.down_timer = 0;
        }
        if self.down_timer == 0 {
            if !held.any(Buttons::LEFT | Buttons::RIGHT) && pressed.only_down() {
                self.down_timer = 1;
            }
        } else if held.only_down() {
            self.down_timer += 1;
            if self.down_timer >= 3 {
                self.down_timer = 1;
                self.soft_drop = self.soft_drop.wrapping_add(1);
                self.descend();
                return;
            }
        } else {
            self.down_timer = 0;
            self.soft_drop = 0;
        }
        if (self.fall_timer.wrapping_sub(frames_per_drop(self.level)) as i8) >= 0 {
            self.descend();
        }
    }

    fn descend(&mut self) {
        self.fall_timer = 0;
        let below = self.y.wrapping_add(1);
        if self.board.fits(self.orientation, self.x, below) {
            self.y = below;
        } else {
            self.state = State::Lock;
            self.request_redraw();
        }
    }

    /// `$9CAF`: the redraw restarts two rows above the piece.
    fn request_redraw(&mut self) {
        let first = (self.y.wrapping_sub(2) as i8).max(0) as u8;
        if (first.wrapping_sub(self.redraw_row) as i8) < 0 {
            self.redraw_row = first;
        }
    }

    fn redraw_pending(&self) -> bool {
        (self.redraw_row.wrapping_sub(REDRAW_DONE) as i8) < 0
    }

    /// `$99A2`
    fn lock(&mut self) {
        if !self.board.fits(self.orientation, self.x, self.y) {
            self.state = State::GameOver;
            self.sounds[0] = sound::GAME_OVER;
            return;
        }
        if self.redraw_pending() {
            return;
        }
        self.board.place(self.orientation, self.x, self.y);
        self.row_offset = 0;
        self.request_redraw();
        self.update_danger();
        self.state = State::CheckRows;
    }

    /// `$9A6B`: examines one row per frame, four in total.
    fn check_row(&mut self) {
        if self.redraw_pending() {
            return;
        }
        let first = (self.y.wrapping_sub(2) as i8).max(0) as u8;
        let row = first.wrapping_add(self.row_offset);
        if self.board.row_full(row) {
            self.cleared += 1;
            self.board.remove_row(row);
            self.orientation = HIDDEN;
            self.sounds[1] = sound::LINE;
        }
        self.row_offset += 1;
        if self.row_offset < 4 {
            return;
        }
        self.redraw_row = 0;
        self.animation_step = 0;
        match self.cleared {
            0 => self.sounds[1] = sound::LOCK,
            4 => self.sounds[1] = sound::TETRIS,
            _ => {}
        }
        self.state = if self.cleared > 0 {
            State::Animate
        } else {
            State::UpdateScore
        };
    }

    /// `$9B58`
    fn update_score(&mut self) {
        self.update_danger();
        let level = self.level;
        if self.height.is_some() {
            // In B-Type the counter goes down and the level does not change.
            if self.cleared > 0 {
                self.lines.remove(self.cleared);
            }
        } else {
            for _ in 0..self.cleared {
                self.lines.add_one(&mut self.level);
            }
        }
        if self.level != level {
            self.sounds[1] = sound::LEVEL_UP;
        }
        self.score.add_soft_drop(self.soft_drop);
        self.soft_drop = 0;
        self.score.add_lines(self.cleared, self.level);
        self.cleared = 0;
        self.state = State::BTypeCheck;
    }

    /// `$9D17`: is there any block in row 5?
    fn update_danger(&mut self) {
        self.danger = (0..WIDTH).any(|x| self.board.raw()[usize::from(5 * WIDTH + x)] != EMPTY);
    }

    /// `$988E`
    fn spawn(&mut self) {
        if self.redraw_pending() {
            return;
        }
        self.fall_timer = 0;
        self.down_timer = 0;
        self.x = SPAWN_X;
        self.y = SPAWN_Y;
        self.orientation = SPAWN_OF[self.next as usize];
        self.next = self.draw_piece();
        self.state = State::Control;
    }

    /// NMI work: animation or redraw of 4 rows, counter and RNG.
    fn vblank(&mut self) {
        if self.state == State::Animate {
            if self.frame & 3 == 0 {
                self.animation_step += 1;
                if self.animation_step >= 5 {
                    self.state = State::UpdateScore;
                }
            }
        } else {
            for _ in 0..4 {
                if (self.redraw_row.wrapping_sub(0x15) as i8) >= 0 {
                    continue;
                }
                self.redraw_row = self.redraw_row.wrapping_add(1);
                if (self.redraw_row.wrapping_sub(0x14) as i8) >= 0 {
                    self.redraw_row = REDRAW_DONE;
                }
            }
        }
        if self.cleared == 4 && self.frame & 7 == 0 {
            self.flash_sound = sound::FLASH;
        }
        self.frame = self.frame.wrapping_add(1);
        self.rng.advance();
    }
}

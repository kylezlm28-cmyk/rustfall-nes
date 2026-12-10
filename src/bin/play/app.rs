//! The game's screens: level selection, play, pause and ending.

use crate::ending::{self, Ending, Rocket};
use crate::prefs::Choices;
use crate::records::{Records, CHARACTERS, NAME_LENGTH};
use crate::sound::{Request, FAST_MUSIC, MUSIC};
use rustfall::game::MAX_HEIGHT;
use rustfall::{Board, Buttons, Demo, Game, Rng, Score, State};

/// Menu effects.
const MENU_MOVE: u8 = 1;
const MENU_CONFIRM: u8 = 2;
const RECORD_MUSIC: u8 = 9;
const VICTORY_MUSIC: u8 = 2;

/// The legal screen lasts twice this; Start shortens the second half.
const LEGAL_HALF: u32 = 0xff;
/// Frames of the title screen without Start until the demo (`$8296`).
const TITLE_IDLE: u32 = 5 * 256;

/// Frames showing the success box before the count (`$A415`).
const SUCCESS_FRAMES: u32 = 0x14 + 0x80;
/// Frames of curtain and wait before the count after a game over.
const LOST_FINALE_FRAMES: u32 = 144 + 0x80;
/// A game over with this many points leads to the mode's ending (`$9A4D`).
const FINALE_SCORE: u32 = 30_000;

/// Keys active in one frame.
#[derive(Clone, Copy, Default)]
pub struct Keys {
    /// Controller buttons (directions, A and B).
    pub pad: Buttons,
    pub start: bool,
    pub select: bool,
    pub back: bool,
    /// Up came from the keyboard and also rotates; on a gamepad it does not.
    pub up_rotates: bool,
}

impl Keys {
    /// Whatever is pressed in either of the two sources.
    pub fn merge(self, other: Keys) -> Keys {
        Keys {
            pad: self.pad | other.pad,
            start: self.start || other.start,
            select: self.select || other.select,
            back: self.back || other.back,
            up_rotates: self.up_rotates || other.up_rotates,
        }
    }
}

pub enum Screen {
    /// The opening's copyright notice.
    Legal,
    Title,
    /// Game recorded in the ROM, shown when the title is left idle.
    Demo,
    /// Music selection, as on the original's game type screen.
    MusicType,
    Menu,
    Playing,
    Paused,
    /// B-Type bonus count.
    Ending,
    /// A-Type rocket.
    Rocket,
    /// Entering the name for a new high score.
    NameEntry,
}

pub struct App {
    pub screen: Screen,
    pub start_level: u8,
    /// Selected mode: `false` is A, `true` is B.
    pub b_type: bool,
    /// Height of the garbage in B-Type.
    pub height: u8,
    /// In the B-Type menu, the arrows change the height.
    pub height_focus: bool,
    pub ending: Option<Ending>,
    pub rocket: Option<Rocket>,
    demo: Option<Demo>,
    /// Frames on this opening screen.
    idle: u32,
    /// Select hid the next piece (`$DF`); lasts until returning to the title.
    pub hide_next: bool,
    /// ROM program, to animate the bonus screen.
    program: Option<Vec<u8>>,
    pub game: Option<Game>,
    /// The field as it was before clearing lines, used in the animation.
    pub frozen: Board,
    /// Best score of each mode.
    best: [u32; 2],
    /// How many pieces of each kind have appeared: T, J, Z, O, S, L, I.
    pub statistics: [u32; 7],
    /// Frames since the program opened.
    pub ticks: u32,
    /// Selected music: 0 to 2, or 3 for silence.
    pub music: usize,
    /// Last confirmed choices, to be remembered on the next run. The demo
    /// changes the mode and level, but not this.
    pub choices: Choices,
    /// What the audio must do in this frame.
    pub request: Request,
    titled: bool,
    /// High score tables of A-Type and B-Type; they only exist with the ROM.
    pub records: Option<[Records; 2]>,
    /// Position in the table and letter of the name being edited.
    pub entry: (usize, usize),
    over_frames: u32,
    rng: Rng,
    previous: Keys,
}

impl App {
    pub fn new() -> Self {
        App {
            screen: Screen::Menu,
            start_level: 0,
            b_type: false,
            height: 0,
            height_focus: false,
            ending: None,
            rocket: None,
            demo: None,
            idle: 0,
            hide_next: false,
            program: None,
            game: None,
            frozen: Board::new(),
            best: [0; 2],
            statistics: [0; 7],
            ticks: 0,
            music: 0,
            choices: Choices::default(),
            request: Request::default(),
            titled: false,
            records: None,
            entry: (0, 0),
            over_frames: 0,
            rng: Rng::default(),
            previous: Keys::default(),
        }
    }

    /// Starts at the opening, which only exists with the ROM's graphics.
    pub fn with_title() -> Self {
        App {
            screen: Screen::Legal,
            titled: true,
            ..App::new()
        }
    }

    /// Puts the choices from a previous run back into the menus.
    pub fn restore(&mut self, choices: Choices) {
        self.choices = choices;
        self.b_type = choices.b_type;
        self.music = choices.music;
        self.start_level = choices.level;
        self.height = choices.height;
    }

    fn open_title(&mut self) {
        self.screen = Screen::Title;
        self.idle = 0;
        self.demo = None;
        self.hide_next = false;
        self.request.stop = true;
    }

    /// Starts the demo (`$9DF6`), which leaves A-Type at level 0.
    fn open_demo(&mut self) {
        let Some(demo) = self
            .program
            .as_deref()
            .and_then(|prg| Demo::new(prg, self.rng))
        else {
            return;
        };
        self.b_type = false;
        self.start_level = 0;
        self.statistics = [0; 7];
        self.count(demo.game.orientation);
        self.frozen = Board::new();
        self.game = Some(demo.game.clone());
        self.over_frames = 0;
        self.demo = Some(demo);
        self.screen = Screen::Demo;
        // The demo has only the effects.
        self.request.stop = true;
    }

    fn run_demo(&mut self) {
        let (Some(demo), Some(shown)) = (self.demo.as_mut(), self.game.as_ref()) else {
            self.open_title();
            return;
        };
        let before = shown.state;
        if !demo.step() {
            self.game = None;
            self.open_title();
            return;
        }
        let game = demo.game.clone();
        self.request.effects = game.sounds;
        self.follow(before, &game);
        self.game = Some(game);
    }

    /// Keeps track of what the interface stores on each frame of play.
    fn follow(&mut self, before: State, game: &Game) {
        if before == State::Lock && game.state == State::CheckRows {
            self.frozen = game.board.clone();
        }
        if before == State::Spawn && game.state == State::Control {
            self.count(game.orientation);
        }
    }

    pub fn set_records(&mut self, records: [Records; 2]) {
        self.best = [records[0].top(), records[1].top()];
        self.records = Some(records);
    }

    pub fn set_program(&mut self, prg: &[u8]) {
        self.program = Some(prg.to_vec());
    }

    fn mode(&self) -> usize {
        usize::from(self.b_type)
    }

    /// Best score of the selected mode.
    pub fn best(&self) -> u32 {
        self.best[self.mode()]
    }

    /// Table of the selected mode.
    pub fn table(&self) -> Option<&Records> {
        self.records.as_ref().map(|r| &r[self.mode()])
    }

    fn table_mut(&mut self) -> Option<&mut Records> {
        let mode = self.mode();
        self.records.as_mut().map(|r| &mut r[mode])
    }

    fn keep_best(&mut self, score: u32) {
        let mode = self.mode();
        self.best[mode] = self.best[mode].max(score);
    }

    /// Failing to save does not interrupt the game; it is only logged.
    fn save_records(&self) {
        if let Some(Err(e)) = self.table().map(Records::save) {
            eprintln!("could not save the high scores: {e}");
        }
    }

    /// Puts the finished game in the table, if the score deserves it.
    fn claim_record(&mut self) -> bool {
        let Some((score, level)) = self.game.as_ref().map(|g| (g.score.value(), g.level)) else {
            return false;
        };
        let Some(rank) = self.table_mut().and_then(|r| r.insert(score, level)) else {
            return false;
        };
        self.entry = (rank, 0);
        self.save_records();
        true
    }

    fn leave_finished_game(&mut self) {
        self.request.stop = true;
        if self.claim_record() {
            self.screen = Screen::NameEntry;
            self.request.music = Some(RECORD_MUSIC);
        } else {
            self.open_menu();
        }
    }

    /// Called when the program closes, so that a high score is not lost.
    pub fn shutdown(&mut self) {
        let finished = self
            .game
            .as_ref()
            .is_some_and(|g| matches!(g.state, State::GameOver | State::Won));
        match self.screen {
            Screen::Playing if finished => {
                if self.finale_due() {
                    self.start_finale();
                }
                self.claim_record();
            }
            // The game's score is already complete.
            Screen::Ending | Screen::Rocket => {
                self.claim_record();
            }
            Screen::NameEntry => self.save_records(),
            _ => {}
        }
    }

    /// The finished game still has an ending screen to show.
    fn finale_due(&self) -> bool {
        self.game.as_ref().is_some_and(|g| {
            (g.state == State::Won && g.height.is_some())
                || (g.state == State::GameOver && g.score.value() >= FINALE_SCORE)
        })
    }

    /// Opens the rocket (A-Type) or the count (B-Type); in the latter, the game
    /// gets the final score right away.
    fn start_finale(&mut self) {
        let Some(game) = self.game.as_mut() else {
            return;
        };
        let prg = self.program.as_deref();
        if let Some(height) = game.height {
            let ending = Ending::new(game.level, height, game.score.value(), prg);
            game.score = Score::from_value(ending.final_score());
            let score = ending.final_score();
            self.ending = Some(ending);
            self.screen = Screen::Ending;
            self.keep_best(score);
        } else {
            self.rocket = Some(Rocket::new(game.score.value(), prg));
            self.screen = Screen::Rocket;
        }
        self.request.stop = true;
        self.request.music = Some(ending::MUSIC);
    }

    /// `$A26D`: Enter confirms; A/right and B/left change letter; up and down
    /// change the character.
    fn edit_name(&mut self, keys: Keys, pressed: Buttons, confirm: bool) {
        if confirm {
            self.effect(MENU_CONFIRM);
            self.save_records();
            self.request.stop = true;
            self.open_menu();
            return;
        }
        let (rank, mut at) = self.entry;
        if pressed.any(Buttons::A | Buttons::RIGHT) {
            at = (at + 1) % NAME_LENGTH;
            self.effect(MENU_MOVE);
        }
        if pressed.any(Buttons::B | Buttons::LEFT) {
            at = (at + NAME_LENGTH - 1) % NAME_LENGTH;
            self.effect(MENU_MOVE);
        }
        self.entry.1 = at;
        // Responds to the press and repeats every 8 frames while held.
        let repeat = self.ticks & 7 == 0;
        for (button, step) in [(Buttons::UP, 1), (Buttons::DOWN, CHARACTERS - 1)] {
            if pressed.any(button) || (repeat && keys.pad.any(button)) {
                if let Some(records) = self.table_mut() {
                    let c = &mut records.entries[rank].name[at];
                    *c = (*c + step) % CHARACTERS;
                    self.effect(MENU_MOVE);
                }
            }
        }
    }

    /// Rows already covered by the game over curtain (`$9A11`).
    pub fn curtain_rows(&self) -> u8 {
        if !self
            .game
            .as_ref()
            .is_some_and(|g| g.state == State::GameOver)
        {
            return 0;
        }
        (self.over_frames / 4).saturating_sub(16).min(20) as u8
    }

    fn count(&mut self, orientation: u8) {
        const KIND: [usize; 19] = [0, 0, 0, 0, 1, 1, 1, 1, 2, 2, 3, 4, 4, 5, 5, 5, 5, 6, 6];
        self.statistics[KIND[usize::from(orientation)]] += 1;
    }

    fn effect(&mut self, id: u8) {
        self.request.effects[1] = id;
    }

    /// A+B+Select+Start during play goes back to the opening (`$9E16`), without
    /// going through the high scores. Without the ROM there is only the menu.
    fn reset(&mut self) {
        self.game = None;
        self.request.stop = true;
        if self.titled {
            self.screen = Screen::Legal;
            self.idle = 0;
        } else {
            self.hide_next = false;
            self.open_menu();
        }
    }

    fn open_menu(&mut self) {
        self.screen = Screen::Menu;
        self.height_focus = false;
    }

    /// Directions in the level menu (`$84AE`): levels in a 5x2 grid and, in
    /// B-Type, heights in a 3x2 grid. A switches grids.
    fn choose(&mut self, pressed: Buttons) {
        if !self.b_type {
            self.height_focus = false;
        } else if pressed == Buttons::A {
            self.height_focus = !self.height_focus;
            self.effect(MENU_MOVE);
        }
        let (value, columns, last) = if self.height_focus {
            (&mut self.height, 3, MAX_HEIGHT)
        } else {
            (&mut self.start_level, 5, 9)
        };
        let before = *value;
        if pressed.any(Buttons::RIGHT) && before < last {
            *value += 1;
        } else if pressed.any(Buttons::LEFT) && before > 0 {
            *value -= 1;
        } else if pressed.any(Buttons::DOWN) && before < columns {
            *value += columns;
        } else if pressed.any(Buttons::UP) && before >= columns {
            *value -= columns;
        }
        if *value != before {
            self.effect(MENU_MOVE);
        }
    }

    fn start_game(&mut self, plus_ten: bool) {
        self.effect(MENU_CONFIRM);
        self.request.music = Some(MUSIC[self.music]);
        self.choices = Choices {
            b_type: self.b_type,
            music: self.music,
            level: self.start_level,
            height: self.height,
        };
        if plus_ten {
            self.start_level += 10;
        }
        let game = if self.b_type {
            Game::new_b(self.start_level, self.height, self.rng)
        } else {
            Game::new(self.start_level, self.rng)
        };
        self.statistics = [0; 7];
        self.count(game.orientation);
        self.frozen = game.board.clone();
        self.game = Some(game);
        self.over_frames = 0;
        self.screen = Screen::Playing;
    }

    fn open_music_type(&mut self) {
        self.screen = Screen::MusicType;
        self.request.music = Some(MUSIC[self.music]);
    }

    /// Advances one frame. Returns `false` when the player asks to quit.
    pub fn step(&mut self, keys: Keys) -> bool {
        self.request = Request::default();
        let running = self.advance(keys);
        self.request.paused = matches!(self.screen, Screen::Paused);
        running
    }

    fn advance(&mut self, keys: Keys) -> bool {
        let start = keys.start && !self.previous.start;
        let back = keys.back && !self.previous.back;
        let select = keys.select && !self.previous.select;
        // Exactly these buttons, with no direction.
        let reset = keys.start && keys.select && keys.pad == Buttons::A | Buttons::B;
        let pressed = Buttons(keys.pad.0 & !self.previous.pad.0);
        self.previous = keys;
        self.ticks = self.ticks.wrapping_add(1);

        match self.screen {
            Screen::Legal => {
                self.rng.advance();
                if back {
                    return false;
                }
                self.idle += 1;
                if self.idle >= 2 * LEGAL_HALF || (start && self.idle > LEGAL_HALF) {
                    self.open_title();
                }
            }
            Screen::Title => {
                self.rng.advance();
                if back {
                    return false;
                }
                self.idle += 1;
                if start {
                    self.effect(MENU_CONFIRM);
                    self.open_music_type();
                } else if self.idle >= TITLE_IDLE {
                    self.open_demo();
                }
            }
            Screen::Demo => {
                self.rng.advance();
                if start || back {
                    self.game = None;
                    self.open_title();
                } else {
                    self.run_demo();
                }
            }
            Screen::MusicType => {
                self.rng.advance();
                if back {
                    self.effect(MENU_CONFIRM);
                    self.open_title();
                } else if start {
                    self.effect(MENU_CONFIRM);
                    self.request.stop = true;
                    self.choices.b_type = self.b_type;
                    self.choices.music = self.music;
                    self.open_menu();
                } else if pressed == Buttons::B {
                    // B goes back to the title (`$8377`).
                    self.effect(MENU_CONFIRM);
                    self.open_title();
                } else {
                    if pressed.any(Buttons::LEFT | Buttons::RIGHT) {
                        let b_type = pressed.any(Buttons::RIGHT);
                        if b_type != self.b_type {
                            self.b_type = b_type;
                            self.effect(MENU_MOVE);
                        }
                    }
                    let before = self.music;
                    if pressed.any(Buttons::DOWN) {
                        self.music = (self.music + 1).min(MUSIC.len() - 1);
                    } else if pressed.any(Buttons::UP) {
                        self.music = self.music.saturating_sub(1);
                    }
                    if self.music != before {
                        self.effect(MENU_MOVE);
                        self.request.music = Some(MUSIC[self.music]);
                    }
                }
            }
            Screen::Menu => {
                // As in the original, the time spent in the menu decides the piece sequence.
                self.rng.advance();
                if back {
                    if !self.titled {
                        return false;
                    }
                    self.effect(MENU_CONFIRM);
                    self.open_music_type();
                    return true;
                }
                self.start_level %= 10;
                // Without the game type screen, Z switches the mode here.
                if !self.titled && pressed.any(Buttons::B) {
                    self.b_type = !self.b_type;
                    self.effect(MENU_MOVE);
                }
                self.choose(pressed);
                if start {
                    // Holding A while starting adds 10 to the level.
                    self.start_game(keys.pad.any(Buttons::A));
                } else if self.titled && pressed == Buttons::B {
                    // B goes back to the game type screen (`$847A`).
                    self.effect(MENU_CONFIRM);
                    self.open_music_type();
                }
            }
            Screen::NameEntry => self.edit_name(keys, pressed, start || back),
            Screen::Ending => {
                let Some(ending) = self.ending.as_mut() else {
                    self.open_menu();
                    return true;
                };
                self.rng.advance();
                self.request.effects = ending.step();
                if back || (start && ending.ready()) {
                    self.ending = None;
                    self.leave_finished_game();
                }
            }
            Screen::Rocket => {
                let Some(rocket) = self.rocket.as_mut() else {
                    self.open_menu();
                    return true;
                };
                self.rng.advance();
                self.request.effects = rocket.step();
                if back || (start && rocket.ready()) {
                    self.rocket = None;
                    self.leave_finished_game();
                }
            }
            Screen::Paused => {
                if back {
                    self.request.stop = true;
                    self.open_menu();
                } else if start {
                    self.screen = Screen::Playing;
                }
            }
            Screen::Playing => {
                if reset {
                    self.reset();
                    return true;
                }
                if select {
                    self.hide_next = !self.hide_next;
                }
                let Some(game) = self.game.as_mut() else {
                    self.open_menu();
                    return true;
                };
                if game.state == State::GameOver {
                    self.over_frames = self.over_frames.saturating_add(1);
                    if self.finale_due() {
                        // Start only brings the ending forward, so that the bonus is not lost.
                        if start || back || self.over_frames >= LOST_FINALE_FRAMES {
                            self.start_finale();
                        }
                    } else if start || back {
                        self.leave_finished_game();
                    }
                } else if game.state == State::Won {
                    // The field is still being redrawn.
                    game.step(Buttons::NONE);
                    self.rng = game.rng;
                    self.over_frames += 1;
                    if self.over_frames >= SUCCESS_FRAMES {
                        self.start_finale();
                    }
                } else if start || back {
                    self.screen = Screen::Paused;
                } else {
                    let before = game.state;
                    let danger = game.danger;
                    // On the keyboard, the up arrow also rotates.
                    let mut pad = keys.pad;
                    if keys.up_rotates && pad.any(Buttons::UP) {
                        pad = pad | Buttons::A;
                    }
                    game.step(pad);
                    self.request.effects = game.sounds;
                    if game.danger != danger {
                        let table = if game.danger { FAST_MUSIC } else { MUSIC };
                        self.request.music = Some(table[self.music]);
                    }
                    // Game over silences the music and leaves only the effect.
                    self.request.stop = before != State::GameOver && game.state == State::GameOver;
                    if game.state == State::Won {
                        self.request.music = Some(VICTORY_MUSIC);
                    }
                    self.rng = game.rng;
                    let now = game.clone();
                    self.follow(before, &now);
                    self.keep_best(now.score.value());
                }
            }
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::records::tests::{sample, temporary_file};
    use rustfall::Score;

    fn press(app: &mut App, keys: Keys) {
        app.step(keys);
        app.step(Keys::default());
    }

    const START: Keys = Keys {
        pad: Buttons::NONE,
        start: true,
        select: false,
        back: false,
        up_rotates: false,
    };
    const BACK: Keys = Keys {
        pad: Buttons::NONE,
        start: false,
        select: false,
        back: true,
        up_rotates: false,
    };
    const SELECT: Keys = Keys {
        pad: Buttons::NONE,
        start: false,
        select: true,
        back: false,
        up_rotates: false,
    };

    fn pad(pad: Buttons) -> Keys {
        Keys {
            pad,
            ..Keys::default()
        }
    }

    fn titled() -> App {
        let mut app = App::with_title();
        app.screen = Screen::Title;
        app
    }

    fn wait(app: &mut App, frames: u32) {
        for _ in 0..frames {
            app.step(Keys::default());
        }
    }

    #[test]
    fn legal_screen_can_only_be_shortened_in_its_second_half() {
        let mut app = App::with_title();
        press(&mut app, START);
        assert!(matches!(app.screen, Screen::Legal));
        wait(&mut app, LEGAL_HALF);
        press(&mut app, START);
        assert!(matches!(app.screen, Screen::Title));

        let mut app = App::with_title();
        wait(&mut app, 2 * LEGAL_HALF - 1);
        assert!(matches!(app.screen, Screen::Legal));
        wait(&mut app, 1);
        assert!(matches!(app.screen, Screen::Title));
    }

    #[test]
    fn idle_title_shows_the_demo_and_returns() {
        let Some(assets) = crate::assets::test_assets() else {
            return;
        };
        let mut app = titled();
        app.set_program(assets.prg());
        app.b_type = true;
        wait(&mut app, TITLE_IDLE);
        assert!(matches!(app.screen, Screen::Demo));
        assert!(!app.b_type);
        let mut frames = 0;
        let mut pieces = 0;
        while matches!(app.screen, Screen::Demo) {
            assert_eq!(app.request.music, None);
            pieces = app.statistics.iter().sum();
            app.step(Keys::default());
            frames += 1;
            assert!(frames < 20_000, "the demo does not end");
        }
        assert!(matches!(app.screen, Screen::Title) && app.game.is_none());
        assert!(
            frames > 4_000 && pieces > 20,
            "{frames} frames, {pieces} pieces"
        );

        wait(&mut app, TITLE_IDLE);
        wait(&mut app, 100);
        press(&mut app, START);
        assert!(matches!(app.screen, Screen::Title), "Start interrupts");
        assert_eq!(app.best(), 0);
    }

    #[test]
    fn select_hides_the_next_piece_until_returning_to_the_title() {
        let mut app = titled();
        for keys in [START, START, START] {
            press(&mut app, keys);
        }
        assert!(matches!(app.screen, Screen::Playing));
        press(&mut app, SELECT);
        assert!(app.hide_next);
        // It also applies to the following game.
        press(&mut app, BACK);
        press(&mut app, SELECT);
        assert!(app.hide_next, "while paused, Select does nothing");
        press(&mut app, BACK);
        press(&mut app, START);
        assert!(matches!(app.screen, Screen::Playing) && app.hide_next);
        press(&mut app, SELECT);
        assert!(!app.hide_next);
        press(&mut app, SELECT);
        app.open_title();
        assert!(!app.hide_next);
    }

    #[test]
    fn four_buttons_together_reset_the_game() {
        let combo = Keys {
            pad: Buttons::A | Buttons::B,
            start: true,
            select: true,
            back: false,
            up_rotates: false,
        };
        let mut app = titled();
        app.set_records(tables());
        for keys in [START, START, START] {
            press(&mut app, keys);
        }
        app.game.as_mut().unwrap().score = Score::from_value(50_000);
        // With a direction held too, it does not reset.
        press(
            &mut app,
            Keys {
                pad: combo.pad | Buttons::LEFT,
                ..combo
            },
        );
        assert!(app.game.is_some());
        press(&mut app, START);
        app.step(combo);
        assert!(matches!(app.screen, Screen::Legal) && app.game.is_none());
        assert!(app.request.stop);
        assert_eq!(app.records.as_ref().unwrap()[0].entries, sample());
        // Holding the buttons does not shorten the legal screen.
        for _ in 0..LEGAL_HALF + 10 {
            app.step(combo);
        }
        assert!(matches!(app.screen, Screen::Legal));

        let mut app = App::new();
        press(&mut app, START);
        press(&mut app, combo);
        assert!(matches!(app.screen, Screen::Menu));
    }

    #[test]
    fn b_goes_back_in_menus_as_in_the_original() {
        let mut app = titled();
        press(&mut app, START);
        press(&mut app, START);
        assert!(matches!(app.screen, Screen::Menu));
        press(&mut app, pad(Buttons::B));
        assert!(matches!(app.screen, Screen::MusicType));
        press(&mut app, pad(Buttons::B));
        assert!(matches!(app.screen, Screen::Title));
    }

    #[test]
    fn up_only_rotates_when_it_comes_from_the_keyboard() {
        for up_rotates in [false, true] {
            let mut app = App::new();
            press(&mut app, START);
            let before = app.game.as_ref().unwrap().orientation;
            app.step(Keys {
                pad: Buttons::UP,
                up_rotates,
                ..Keys::default()
            });
            // The first piece may be the O, which has no other position.
            let game = app.game.as_ref().unwrap();
            let turns = rustfall::piece::ORIENTATIONS[usize::from(before)].cw != before;
            assert_eq!(game.orientation != before, up_rotates && turns);
        }
    }

    fn tables() -> [Records; 2] {
        [Records::load(None, sample()), Records::load(None, sample())]
    }

    fn start_b(app: &mut App) {
        app.b_type = true;
        press(app, START);
    }

    #[test]
    fn b_type_menu_switches_between_level_and_height() {
        let mut app = titled();
        press(&mut app, START);
        press(&mut app, pad(Buttons::RIGHT));
        assert!(app.b_type);
        press(&mut app, START);
        press(&mut app, pad(Buttons::RIGHT));
        press(&mut app, pad(Buttons::A));
        for _ in 0..10 {
            press(&mut app, pad(Buttons::RIGHT));
        }
        assert_eq!((app.start_level, app.height), (1, 5));
        press(&mut app, pad(Buttons::UP));
        assert_eq!(app.height, 2);
        press(&mut app, pad(Buttons::DOWN));
        press(&mut app, pad(Buttons::A));
        press(&mut app, pad(Buttons::DOWN));
        assert_eq!((app.start_level, app.height), (6, 5));
        press(&mut app, START);
        let game = app.game.as_ref().unwrap();
        assert_eq!(
            (game.height, game.level, game.lines.value()),
            (Some(5), 6, 25)
        );
    }

    #[test]
    fn b_type_win_counts_the_bonus_and_saves_to_the_b_table() {
        let mut app = App::new();
        app.set_records(tables());
        app.start_level = 9;
        app.height = 5;
        start_b(&mut app);
        let game = app.game.as_mut().unwrap();
        game.state = State::Won;
        game.score = Score::from_value(1_000);
        for _ in 1..SUCCESS_FRAMES {
            app.step(Keys::default());
        }
        assert!(matches!(app.screen, Screen::Playing));
        app.step(Keys::default());
        assert!(matches!(app.screen, Screen::Ending));
        assert_eq!(app.request.music, Some(ending::MUSIC));
        press(&mut app, START);
        assert!(
            matches!(app.screen, Screen::Ending),
            "Start waits for the count"
        );
        for _ in 0..1_000 {
            app.step(Keys::default());
        }
        press(&mut app, START);
        assert!(matches!(app.screen, Screen::NameEntry));
        let records = app.records.as_ref().unwrap();
        assert_eq!(records[1].entries[0].score, 15_000);
        assert_eq!(records[0].entries, sample());
    }

    #[test]
    fn b_type_game_over_counts_the_bonus_only_with_30000_points() {
        for (score, bonus) in [(29_999, false), (30_000, true)] {
            let mut app = App::new();
            start_b(&mut app);
            let game = app.game.as_mut().unwrap();
            game.state = State::GameOver;
            game.score = Score::from_value(score);
            for _ in 0..LOST_FINALE_FRAMES + 5 {
                app.step(Keys::default());
            }
            assert_eq!(matches!(app.screen, Screen::Ending), bonus);
        }
    }

    #[test]
    fn a_type_with_30000_points_launches_the_rocket_then_saves() {
        for (score, launch) in [(29_999, false), (30_000, true)] {
            let mut app = App::new();
            app.set_records(tables());
            press(&mut app, START);
            let game = app.game.as_mut().unwrap();
            game.state = State::GameOver;
            game.score = Score::from_value(score);
            for _ in 0..LOST_FINALE_FRAMES + 5 {
                app.step(Keys::default());
            }
            assert_eq!(matches!(app.screen, Screen::Rocket), launch);
            if launch {
                press(&mut app, START);
                assert!(
                    matches!(app.screen, Screen::Rocket),
                    "Start waits for the rocket"
                );
                for _ in 0..1_000 {
                    app.step(Keys::default());
                }
                press(&mut app, START);
                assert!(matches!(app.screen, Screen::NameEntry));
                assert_eq!(app.records.as_ref().unwrap()[0].top(), 30_000);
            }
        }
    }

    #[test]
    fn closing_during_the_rocket_saves_the_high_score() {
        let mut app = App::new();
        app.set_records(tables());
        press(&mut app, START);
        let game = app.game.as_mut().unwrap();
        game.state = State::GameOver;
        game.score = Score::from_value(40_000);
        press(&mut app, START);
        assert!(matches!(app.screen, Screen::Rocket));
        app.shutdown();
        assert_eq!(app.records.unwrap()[0].top(), 40_000);
    }

    #[test]
    fn closing_after_a_win_saves_with_the_bonus() {
        let mut app = App::new();
        app.set_records(tables());
        app.start_level = 7;
        app.height = 3;
        start_b(&mut app);
        let game = app.game.as_mut().unwrap();
        game.state = State::Won;
        game.score = Score::from_value(2_000);
        app.shutdown();
        assert_eq!(app.records.unwrap()[1].top(), 12_000);
    }

    #[test]
    fn menu_chooses_the_level_in_a_grid_and_a_adds_ten() {
        let mut app = App::new();
        press(&mut app, pad(Buttons::LEFT));
        assert_eq!(app.start_level, 0);
        for _ in 0..30 {
            press(&mut app, pad(Buttons::RIGHT));
        }
        assert_eq!(app.start_level, 9);
        press(&mut app, pad(Buttons::UP));
        assert_eq!(app.start_level, 4);
        press(&mut app, pad(Buttons::DOWN));
        app.step(pad(Buttons::A));
        app.step(Keys {
            pad: Buttons::A,
            ..START
        });
        assert_eq!(app.game.as_ref().unwrap().level, 19);
        assert_eq!(app.statistics.iter().sum::<u32>(), 1);
    }

    #[test]
    fn menus_request_the_sounds_and_the_chosen_music() {
        let mut app = titled();
        app.step(START);
        assert_eq!(app.request.effects[1], MENU_CONFIRM);
        assert_eq!(app.request.music, Some(MUSIC[0]));
        app.step(Keys::default());
        app.step(pad(Buttons::DOWN));
        assert_eq!(app.request.music, Some(MUSIC[1]));
        press(&mut app, Keys::default());
        app.step(START);
        assert!(app.request.stop, "the level menu is silent");
        app.step(Keys::default());
        app.step(START);
        assert_eq!(app.request.music, Some(MUSIC[1]));
        app.step(Keys::default());
        app.step(START);
        assert!(app.request.paused);
    }

    #[test]
    fn music_speeds_up_near_the_top_and_stops_at_the_end() {
        let mut app = App::new();
        press(&mut app, START);
        let (mut faster, mut stopped) = (false, false);
        for _ in 0..20_000 {
            app.step(Keys::default());
            faster |= app.request.music == Some(FAST_MUSIC[0]);
            stopped |= app.request.stop;
        }
        assert!(faster && stopped);
    }

    #[test]
    fn high_score_opens_name_entry_and_is_saved() {
        let path = temporary_file("app");
        let mut app = App::new();
        app.set_records([
            Records::load(Some(path.clone()), sample()),
            Records::load(None, sample()),
        ]);
        assert_eq!(app.best(), 10_000);
        press(&mut app, START);
        let game = app.game.as_mut().unwrap();
        game.state = State::GameOver;
        game.score = Score::from_value(8_000);
        app.step(START);
        assert!(matches!(app.screen, Screen::NameEntry));
        assert_eq!(app.request.music, Some(RECORD_MUSIC));
        app.step(Keys::default());
        press(&mut app, pad(Buttons::UP));
        press(&mut app, pad(Buttons::RIGHT));
        press(&mut app, pad(Buttons::DOWN));
        press(&mut app, START);
        assert!(matches!(app.screen, Screen::Menu));
        let saved = Records::load(Some(path.clone()), sample());
        assert_eq!(saved.entries[1].score, 8_000);
        assert_eq!(saved.entries[1].name, [1, CHARACTERS - 1, 0, 0, 0, 0]);
        std::fs::remove_dir_all(path.parent().unwrap()).unwrap();
    }

    #[test]
    fn low_score_goes_straight_back_to_the_menu() {
        let mut app = App::new();
        app.set_records(tables());
        press(&mut app, START);
        app.game.as_mut().unwrap().state = State::GameOver;
        press(&mut app, START);
        assert!(matches!(app.screen, Screen::Menu));
    }

    #[test]
    fn closing_on_game_over_does_not_lose_the_high_score() {
        let mut app = App::new();
        app.set_records(tables());
        press(&mut app, START);
        let game = app.game.as_mut().unwrap();
        game.state = State::GameOver;
        game.score = Score::from_value(50_000);
        app.shutdown();
        assert_eq!(app.records.unwrap()[0].top(), 50_000);
    }

    #[test]
    fn pause_freezes_the_game() {
        let mut app = App::new();
        press(&mut app, START);
        press(&mut app, START);
        let frame = app.game.as_ref().unwrap().frame;
        for _ in 0..100 {
            app.step(Keys::default());
        }
        assert_eq!(app.game.as_ref().unwrap().frame, frame);
        press(&mut app, START);
        assert!(app.game.as_ref().unwrap().frame > frame);
    }

    #[test]
    fn game_without_input_ends_and_returns_to_the_menu() {
        let mut app = App::new();
        press(&mut app, pad(Buttons::RIGHT));
        press(&mut app, START);
        for _ in 0..20_000 {
            app.step(Keys::default());
        }
        assert!(app.game.as_ref().unwrap().state == State::GameOver);
        press(&mut app, START);
        assert!(matches!(app.screen, Screen::Menu));
    }

    #[test]
    fn choices_are_remembered_and_the_demo_does_not_erase_them() {
        let mut app = titled();
        press(&mut app, START);
        press(&mut app, pad(Buttons::RIGHT));
        press(&mut app, pad(Buttons::DOWN));
        press(&mut app, START);
        assert_eq!(
            app.choices,
            Choices {
                b_type: true,
                music: 1,
                level: 0,
                height: 0
            }
        );
        press(&mut app, pad(Buttons::RIGHT));
        press(&mut app, pad(Buttons::A));
        press(&mut app, pad(Buttons::RIGHT));
        app.step(Keys {
            pad: Buttons::A,
            ..START
        });
        let chosen = Choices {
            b_type: true,
            music: 1,
            level: 1,
            height: 1,
        };
        assert_eq!(
            app.choices, chosen,
            "the saved level is the menu's, without the ten"
        );
        assert_eq!(app.game.as_ref().unwrap().level, 11);

        if let Some(assets) = crate::assets::test_assets() {
            app.set_program(assets.prg());
            app.open_title();
            wait(&mut app, TITLE_IDLE);
            assert!(matches!(app.screen, Screen::Demo) && !app.b_type);
            assert_eq!(app.choices, chosen);
        }

        let mut again = App::with_title();
        again.restore(chosen);
        assert_eq!(
            (again.b_type, again.music, again.start_level, again.height),
            (true, 1, 1, 1)
        );
    }

    #[test]
    fn esc_pauses_then_returns_to_the_menu_and_quits() {
        let mut app = App::new();
        press(&mut app, START);
        press(&mut app, BACK);
        assert!(matches!(app.screen, Screen::Paused));
        press(&mut app, BACK);
        assert!(matches!(app.screen, Screen::Menu));
        assert!(!app.step(BACK));
    }
}

//! Drawing into a pixel buffer, with its own graphics and font.

use crate::app::{App, Screen};
use crate::prefs::MAX_VOLUME;
use rustfall::board::{HEIGHT, WIDTH};
use rustfall::piece::{HIDDEN, ORIENTATIONS};
use rustfall::{Game, State};

pub const SCREEN_W: usize = 256;
pub const SCREEN_H: usize = 240;

const CELL: i32 = 10;
const BOARD_X: i32 = 24;
const BOARD_Y: i32 = 20;
const PANEL_X: i32 = 144;

const BACKGROUND: u32 = 0x10121a;
const WELL: u32 = 0x000000;
const FRAME: u32 = 0x5a6180;
const TEXT: u32 = 0xe8e8f0;
const DIM: u32 = 0x8c92ac;
const ACCENT: u32 = 0xffc857;

/// Pairs of colors that change with each level.
const PALETTES: [(u32, u32); 10] = [
    (0x3a78f2, 0x62d2ff),
    (0x2fae5f, 0xa6e35b),
    (0xa04ad8, 0xf08ae8),
    (0x3a78f2, 0x5fd97a),
    (0xd8456b, 0x5fe0b8),
    (0x35c4a8, 0x7a86f0),
    (0xd84a3a, 0x9aa0b4),
    (0x7a3ad8, 0xa83050),
    (0x3a60e0, 0xe0503a),
    (0xe0742c, 0xf5c542),
];

pub struct Canvas {
    pub pixels: Vec<u32>,
}

impl Canvas {
    pub fn new() -> Self {
        Canvas {
            pixels: vec![0; SCREEN_W * SCREEN_H],
        }
    }

    fn rect(&mut self, x: i32, y: i32, w: i32, h: i32, color: u32) {
        for py in y.max(0)..(y + h).min(SCREEN_H as i32) {
            for px in x.max(0)..(x + w).min(SCREEN_W as i32) {
                self.pixels[py as usize * SCREEN_W + px as usize] = color;
            }
        }
    }

    fn text(&mut self, x: i32, y: i32, scale: i32, color: u32, text: &str) {
        for (i, ch) in text.chars().enumerate() {
            for (row, bits) in glyph(ch).iter().enumerate() {
                for col in 0..3 {
                    if bits & (4 >> col) != 0 {
                        self.rect(
                            x + (i as i32 * 4 + col) * scale,
                            y + row as i32 * scale,
                            scale,
                            scale,
                            color,
                        );
                    }
                }
            }
        }
    }

    fn centered(&mut self, center: i32, y: i32, scale: i32, color: u32, text: &str) {
        let width = (text.chars().count() as i32 * 4 - 1) * scale;
        self.text(center - width / 2, y, scale, color, text);
    }

    /// A block with one style for each of the three tile values.
    fn block(&mut self, x: i32, y: i32, tile: u8, level: u8) {
        let (first, second) = PALETTES[(level % 10) as usize];
        let color = if tile == 0x7c { second } else { first };
        self.rect(x, y, CELL - 1, CELL - 1, color);
        self.rect(x, y, 2, 2, 0xffffff);
        if tile == 0x7b {
            self.rect(x + 2, y + 2, CELL - 5, CELL - 5, 0xf4f4fa);
        }
    }
}

/// 3x5 font: each row uses the three low bits.
fn glyph(c: char) -> [u8; 5] {
    match c {
        '0' => [7, 5, 5, 5, 7],
        '1' => [2, 6, 2, 2, 7],
        '2' => [7, 1, 7, 4, 7],
        '3' => [7, 1, 7, 1, 7],
        '4' => [5, 5, 7, 1, 1],
        '5' => [7, 4, 7, 1, 7],
        '6' => [7, 4, 7, 5, 7],
        '7' => [7, 1, 1, 2, 2],
        '8' => [7, 5, 7, 5, 7],
        '9' => [7, 5, 7, 1, 7],
        'A' => [2, 5, 7, 5, 5],
        'B' => [6, 5, 6, 5, 6],
        'C' => [3, 4, 4, 4, 3],
        'D' => [6, 5, 5, 5, 6],
        'E' => [7, 4, 6, 4, 7],
        'F' => [7, 4, 6, 4, 4],
        'G' => [3, 4, 5, 5, 3],
        'H' => [5, 5, 7, 5, 5],
        'I' => [7, 2, 2, 2, 7],
        'J' => [1, 1, 1, 5, 2],
        'K' => [5, 5, 6, 5, 5],
        'L' => [4, 4, 4, 4, 7],
        'M' => [5, 7, 7, 5, 5],
        'N' => [6, 5, 5, 5, 5],
        'O' => [2, 5, 5, 5, 2],
        'P' => [6, 5, 6, 4, 4],
        'Q' => [2, 5, 5, 6, 3],
        'R' => [6, 5, 6, 5, 5],
        'S' => [3, 4, 2, 1, 6],
        'T' => [7, 2, 2, 2, 2],
        'U' => [5, 5, 5, 5, 7],
        'V' => [5, 5, 5, 5, 2],
        'W' => [5, 5, 7, 7, 5],
        'X' => [5, 5, 2, 5, 5],
        'Y' => [5, 5, 2, 2, 2],
        'Z' => [7, 1, 2, 4, 7],
        ':' => [0, 2, 0, 2, 0],
        '/' => [1, 1, 2, 4, 4],
        '<' => [1, 2, 4, 2, 1],
        '>' => [4, 2, 1, 2, 4],
        _ => [0; 5],
    }
}

/// Bar shown over any screen when changing the volume.
pub fn volume_bar(canvas: &mut Canvas, volume: u8, muted: bool) {
    const STEP: i32 = 6;
    let width = 24 + i32::from(MAX_VOLUME) * STEP;
    let x = (SCREEN_W as i32 - width) / 2;
    let y = 4;
    canvas.rect(x - 1, y - 1, width + 2, 15, FRAME);
    canvas.rect(x, y, width, 13, WELL);
    canvas.text(x + 4, y + 4, 1, TEXT, if muted { "MUTE" } else { "VOL" });
    for i in 0..MAX_VOLUME {
        let color = if i < volume && !muted { ACCENT } else { DIM };
        let height = if i < volume { 7 } else { 1 };
        canvas.rect(
            x + 22 + i32::from(i) * STEP,
            y + 10 - height,
            STEP - 2,
            height,
            color,
        );
    }
}

pub fn draw(canvas: &mut Canvas, app: &App) {
    canvas.pixels.fill(BACKGROUND);
    match (&app.screen, &app.game) {
        (Screen::Legal | Screen::Title | Screen::MusicType | Screen::Menu, _) | (_, None) => {
            menu(canvas, app)
        }
        (Screen::Paused, Some(game)) => {
            playfield(canvas, app, game, false);
            banner(canvas, "PAUSE", "ENTER RESUMES", "ESC MENU");
        }
        // Without the ROM there is no high score table.
        (Screen::NameEntry, Some(_)) => menu(canvas, app),
        (Screen::Ending, Some(_)) => ending(canvas, app),
        (Screen::Rocket, Some(_)) => rocket(canvas, app),
        (Screen::Playing | Screen::Demo, Some(game)) => {
            playfield(canvas, app, game, true);
            if game.state == State::GameOver {
                banner(canvas, "END", "ENTER", "FOR THE MENU");
            } else if game.state == State::Won {
                banner(canvas, "HOORAY", "25 LINES", "CLEARED");
            }
        }
    }
}

fn menu(canvas: &mut Canvas, app: &App) {
    let center = SCREEN_W as i32 / 2;
    canvas.centered(center, 30, 5, ACCENT, "RUSTTETRIS");
    let mode = if app.b_type { "Z: B TYPE" } else { "Z: A TYPE" };
    canvas.centered(center, 60, 1, ACCENT, mode);
    canvas.centered(center, 78, 2, DIM, "START LEVEL");
    let level = format!("< {:02} >", app.start_level);
    canvas.centered(
        center,
        96,
        4,
        if app.height_focus { DIM } else { TEXT },
        &level,
    );
    if app.b_type {
        let color = if app.height_focus { TEXT } else { DIM };
        canvas.centered(
            center,
            119,
            1,
            color,
            &format!("HEIGHT {}  X SWITCHES", app.height),
        );
    }
    canvas.centered(center, 132, 2, TEXT, "ENTER TO PLAY");
    canvas.centered(center, 150, 1, ACCENT, "HOLD X ON ENTER: LEVEL PLUS 10");
    let help = [
        "ARROWS: MOVE AND DROP",
        "X OR UP: ROTATE CLOCKWISE",
        "Z: ROTATE COUNTERCLOCKWISE",
        "ENTER: PAUSE  SHIFT: PREVIEW",
        "ESC: QUIT",
    ];
    for (i, line) in help.iter().enumerate() {
        canvas.centered(center, 164 + i as i32 * 12, 1, DIM, line);
    }
    if app.best() > 0 {
        canvas.centered(center, 228, 1, ACCENT, &format!("TOP {:06}", app.best()));
    }
}

fn playfield(canvas: &mut Canvas, app: &App, game: &Game, show: bool) {
    let (w, h) = (i32::from(WIDTH) * CELL, i32::from(HEIGHT) * CELL);
    canvas.rect(BOARD_X - 3, BOARD_Y - 3, w + 5, h + 5, FRAME);
    canvas.rect(BOARD_X - 1, BOARD_Y - 1, w + 1, h + 1, WELL);

    // While paused, the field is hidden.
    if show {
        let clearing = matches!(game.state, State::CheckRows | State::Animate);
        let board = if clearing { &app.frozen } else { &game.board };
        for y in 0..HEIGHT {
            let vanishing = game.state == State::Animate && board.row_full(y);
            for x in 0..WIDTH {
                // Full rows disappear from the center outwards.
                let from_center = if x < 5 { 4 - x } else { x - 5 };
                if !board.filled(x, y) || (vanishing && from_center < game.animation_step) {
                    continue;
                }
                let tile = board.raw()[usize::from(y) * 10 + usize::from(x)];
                canvas.block(cell_x(x as i32), cell_y(y as i32), tile, game.level);
            }
        }
        let falling = matches!(game.state, State::Control | State::Lock | State::GameOver);
        if falling && game.orientation != HIDDEN {
            let o = &ORIENTATIONS[usize::from(game.orientation)];
            for b in o.blocks {
                let x = i32::from(game.x as i8) + i32::from(b.dx);
                let y = i32::from(game.y as i8) + i32::from(b.dy);
                if y >= 0 {
                    canvas.block(cell_x(x), cell_y(y), o.tile, game.level);
                }
            }
        }
    }

    let stats = [
        ("SCORE", format!("{:06}", game.score.value())),
        ("LINES", format!("{:03}", game.lines.value())),
        ("LEVEL", format!("{:02}", game.level)),
        ("TOP", format!("{:06}", app.best())),
    ];
    for (i, (label, value)) in stats.iter().enumerate() {
        let y = BOARD_Y + i as i32 * 32;
        canvas.text(PANEL_X, y, 1, DIM, label);
        canvas.text(PANEL_X, y + 9, 3, TEXT, value);
    }

    canvas.text(PANEL_X, 156, 1, DIM, "NEXT");
    canvas.rect(PANEL_X, 166, 58, 48, WELL);
    if show && !app.hide_next {
        let o = &ORIENTATIONS[usize::from(game.next)];
        let min_x = o.blocks.iter().map(|b| b.dx).min().unwrap_or(0);
        let max_x = o.blocks.iter().map(|b| b.dx).max().unwrap_or(0);
        let min_y = o.blocks.iter().map(|b| b.dy).min().unwrap_or(0);
        let max_y = o.blocks.iter().map(|b| b.dy).max().unwrap_or(0);
        let left = PANEL_X + 29 - i32::from(max_x - min_x + 1) * CELL / 2;
        let top = 190 - i32::from(max_y - min_y + 1) * CELL / 2;
        for b in o.blocks {
            canvas.block(
                left + i32::from(b.dx - min_x) * CELL,
                top + i32::from(b.dy - min_y) * CELL,
                o.tile,
                game.level,
            );
        }
    }
}

fn cell_x(x: i32) -> i32 {
    BOARD_X + x * CELL
}

fn cell_y(y: i32) -> i32 {
    BOARD_Y + y * CELL
}

fn banner(canvas: &mut Canvas, title: &str, first: &str, second: &str) {
    let center = BOARD_X + i32::from(WIDTH) * CELL / 2;
    canvas.rect(BOARD_X + 2, 88, 96, 62, FRAME);
    canvas.rect(BOARD_X + 4, 90, 92, 58, BACKGROUND);
    canvas.centered(center, 98, 3, ACCENT, title);
    canvas.centered(center, 122, 1, TEXT, first);
    canvas.centered(center, 134, 1, TEXT, second);
}

fn ending(canvas: &mut Canvas, app: &App) {
    let Some(ending) = &app.ending else { return };
    let center = SCREEN_W as i32 / 2;
    canvas.centered(center, 30, 5, ACCENT, "BONUS");
    let lines = [
        format!("SCORE  {:06}", ending.score),
        format!("LEVEL    {:02}00", ending.level_left),
        format!("HEIGHT   {:02}00", ending.height_left),
        format!("TOTAL  {:06}", ending.total),
    ];
    for (i, line) in lines.iter().enumerate() {
        canvas.centered(center, 80 + i as i32 * 24, 2, TEXT, line);
    }
    if ending.ready() {
        canvas.centered(center, 200, 2, DIM, "ENTER");
    }
}

/// Without the ROM there is no rocket, only the message.
fn rocket(canvas: &mut Canvas, app: &App) {
    let Some(rocket) = &app.rocket else { return };
    let center = SCREEN_W as i32 / 2;
    canvas.centered(center, 60, 3, ACCENT, "CONGRATULATIONS");
    canvas.centered(center, 110, 4, TEXT, &format!("{:06}", rocket.score));
    if rocket.ready() {
        canvas.centered(center, 200, 2, DIM, "ENTER");
    }
}

/// Saves a BMP when `TETRIS_CAPTURES` points to a folder.
#[cfg(test)]
pub fn save(name: &str, canvas: &Canvas) {
    let Ok(dir) = std::env::var("TETRIS_CAPTURES") else {
        return;
    };
    let size = (SCREEN_W * SCREEN_H * 4) as u32;
    let mut out = b"BM".to_vec();
    for v in [
        54 + size,
        0,
        54,
        40,
        SCREEN_W as u32,
        (SCREEN_H as i32).wrapping_neg() as u32,
    ] {
        out.extend(v.to_le_bytes());
    }
    out.extend([1, 0, 32, 0]);
    out.extend([0u8; 24]);
    out.extend(canvas.pixels.iter().flat_map(|p| p.to_le_bytes()));
    std::fs::write(format!("{dir}/{name}.bmp"), out).unwrap();
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::app::Keys;
    use rustfall::Buttons;

    #[test]
    fn every_screen_is_drawn() {
        let mut app = App::new();
        let mut canvas = Canvas::new();
        draw(&mut canvas, &app);
        save("menu", &canvas);

        app.step(Keys {
            start: true,
            ..Keys::default()
        });
        let game = app.game.as_mut().unwrap();
        for y in 16..20 {
            for x in 0..10 {
                if x != (y * 3) % 10 {
                    game.board
                        .set(x, y, [0x7b, 0x7c, 0x7d][usize::from(x + y) % 3]);
                }
            }
        }
        for _ in 0..140 {
            app.step(Keys {
                pad: Buttons::NONE,
                ..Keys::default()
            });
        }
        draw(&mut canvas, &app);
        save("game", &canvas);

        app.screen = Screen::Paused;
        draw(&mut canvas, &app);
        save("pause", &canvas);
    }
}

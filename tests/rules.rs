//! One group of tests for each rule of the original.

use rustfall::board::EMPTY;
use rustfall::game::{frames_per_drop, REDRAW_DONE};
use rustfall::piece::{ORIENTATIONS, SPAWN, SPAWN_OF};
use rustfall::{Board, Buttons, Game, Lines, PieceRandomizer, Rng, Score, State};

const T_SPAWN: u8 = 2;
const I_FLAT: u8 = 18;

/// A game with a T in the middle of the field, without the initial wait.
fn game() -> Game {
    let mut g = Game::new(0, Rng::default());
    g.orientation = T_SPAWN;
    g.down_timer = 0;
    g.x = 5;
    g.y = 5;
    g
}

fn run(g: &mut Game, held: Buttons, frames: usize) {
    for _ in 0..frames {
        g.step(held);
    }
}

/// Frames (starting at 1) in which `value` changed while `held` stayed pressed.
fn changes(g: &mut Game, held: Buttons, frames: usize, value: fn(&Game) -> u8) -> Vec<usize> {
    let mut out = Vec::new();
    for frame in 1..=frames {
        let before = value(g);
        g.step(held);
        if value(g) != before {
            out.push(frame);
        }
    }
    out
}

#[test]
fn pieces_have_four_distinct_blocks_and_inverse_rotations() {
    for (i, o) in ORIENTATIONS.iter().enumerate() {
        for (j, a) in o.blocks.iter().enumerate() {
            assert!(!o.blocks[j + 1..].contains(a), "repeated block in {i}");
        }
        assert_eq!(ORIENTATIONS[o.cw as usize].ccw as usize, i);
        assert_eq!(ORIENTATIONS[o.ccw as usize].cw as usize, i);
        assert_eq!(SPAWN_OF[o.cw as usize], SPAWN_OF[i]);
    }
    for id in SPAWN {
        assert_eq!(SPAWN_OF[id as usize], id);
    }
}

#[test]
fn collision_respects_walls_floor_and_blocks() {
    let mut b = Board::new();
    assert!(b.fits(I_FLAT, 2, 0));
    assert!(!b.fits(I_FLAT, 1, 0));
    assert!(b.fits(I_FLAT, 8, 19));
    assert!(!b.fits(I_FLAT, 9, 19));
    assert!(!b.fits(I_FLAT, 5, 20));
    b.set(4, 10, 0x7b);
    assert!(!b.fits(I_FLAT, 5, 10));
}

#[test]
fn collision_accepts_blocks_up_to_two_rows_above_the_top() {
    // A vertical I occupies dy = -2..1.
    assert!(Board::new().fits(17, 5, 0));
    assert!(!Board::new().fits(17, 5, 255));
}

#[test]
fn das_moves_at_once_repeats_after_16_then_every_6() {
    let mut g = game();
    g.x = 2;
    g.level = 0;
    assert_eq!(
        changes(&mut g, Buttons::RIGHT, 29, |g| g.x),
        vec![1, 17, 23, 29]
    );
}

#[test]
fn releasing_keeps_das_but_a_new_press_resets_it() {
    let mut g = game();
    run(&mut g, Buttons::RIGHT, 9);
    let charge = g.das;
    run(&mut g, Buttons::NONE, 3);
    assert_eq!(g.das, charge);
    g.step(Buttons::LEFT);
    assert_eq!(g.das, 0);
}

#[test]
fn hitting_the_wall_charges_das() {
    let mut g = game();
    g.x = 8; // against the right wall
    g.step(Buttons::RIGHT);
    assert_eq!((g.x, g.das), (8, 16));
}

#[test]
fn holding_down_prevents_sideways_movement() {
    let mut g = game();
    g.step(Buttons::DOWN | Buttons::RIGHT);
    assert_eq!(g.x, 5);
}

#[test]
fn a_rotates_clockwise_b_counterclockwise_only_on_new_press() {
    let mut g = game();
    run(&mut g, Buttons::A, 3);
    assert_eq!(g.orientation, 3);
    g.step(Buttons::NONE);
    g.step(Buttons::B);
    assert_eq!(g.orientation, T_SPAWN);
}

#[test]
fn blocked_rotation_has_no_wall_kick() {
    let mut g = game();
    g.orientation = 17; // vertical I
    g.x = 0;
    g.step(Buttons::A);
    assert_eq!((g.orientation, g.x), (17, 0));
}

#[test]
fn gravity_table() {
    for (level, frames) in [
        (0, 48),
        (8, 8),
        (9, 6),
        (18, 3),
        (19, 2),
        (28, 2),
        (29, 1),
        (255, 1),
    ] {
        assert_eq!(frames_per_drop(level), frames, "level {level}");
    }
}

#[test]
fn piece_falls_at_the_pace_of_the_level() {
    let mut g = game();
    g.level = 9;
    assert_eq!(changes(&mut g, Buttons::NONE, 18, |g| g.y), vec![6, 12, 18]);
}

#[test]
fn first_piece_waits_96_frames() {
    let mut g = Game::new(29, Rng::default());
    assert_eq!(changes(&mut g, Buttons::NONE, 98, |g| g.y), vec![97, 98]);
}

#[test]
fn down_cancels_the_initial_wait() {
    let mut g = Game::new(0, Rng::default());
    g.step(Buttons::DOWN);
    assert_eq!(g.down_timer, 1);
}

#[test]
fn soft_drop_moves_down_every_two_frames() {
    let mut g = game();
    assert_eq!(changes(&mut g, Buttons::DOWN, 7, |g| g.y), vec![3, 5, 7]);
    assert_eq!(g.soft_drop, 3);
    g.step(Buttons::NONE);
    assert_eq!(g.soft_drop, 0);
}

#[test]
fn rng_starts_at_8988_and_has_period_32767() {
    let mut r = Rng::default();
    r.advance();
    assert_eq!(r.0, 0x44c4);
    let mut n = 1;
    while r != Rng::default() {
        r.advance();
        n += 1;
    }
    assert_eq!(n, 32767);
}

#[test]
fn draw_returns_only_spawn_orientations() {
    let mut r = Rng::default();
    let mut p = PieceRandomizer::default();
    let mut seen = [0u32; 19];
    for _ in 0..5000 {
        seen[p.next(&mut r) as usize] += 1;
        r.advance();
    }
    for (id, &n) in seen.iter().enumerate() {
        assert_eq!(n > 0, SPAWN.contains(&(id as u8)), "orientation {id}");
    }
}

#[test]
fn draw_repeats_less_than_chance() {
    let mut r = Rng::default();
    let mut p = PieceRandomizer::default();
    let (mut last, mut repeats) = (0, 0u32);
    for _ in 0..7000 {
        let piece = p.next(&mut r);
        repeats += u32::from(piece == last);
        last = piece;
        for _ in 0..37 {
            r.advance();
        }
    }
    assert!(repeats < 700, "{repeats} repeats (pure chance: ~1000)");
}

#[test]
fn line_points_are_multiplied_by_level() {
    for (cleared, base) in [(1, 40), (2, 100), (3, 300), (4, 1200)] {
        for level in [0, 9, 18] {
            let mut s = Score::default();
            s.add_lines(cleared, level);
            assert_eq!(s.value(), base * (u32::from(level) + 1));
        }
    }
}

#[test]
fn score_stops_at_999999() {
    let mut s = Score::from_value(999_000);
    s.add_lines(4, 19);
    assert_eq!(s.value(), 999_999);
}

#[test]
fn soft_drop_counts_from_two() {
    let mut s = Score::default();
    s.add_soft_drop(1);
    assert_eq!(s.value(), 0);
    s.add_soft_drop(5);
    assert_eq!(s.value(), 4);
}

#[test]
fn soft_drop_loses_the_units_when_crossing_a_hundred() {
    let mut s = Score::from_value(98);
    s.add_soft_drop(6); // correct arithmetic would give 103
    s.add_lines(0, 0); // normalizes the digits, as the game does next
    assert_eq!(s.value(), 100);
}

#[test]
fn first_level_up_depends_on_the_starting_level() {
    for (start, expected) in [
        (0, 10),
        (9, 100),
        (10, 100),
        (15, 100),
        (18, 130),
        (19, 140),
    ] {
        let (mut lines, mut level) = (Lines::default(), start);
        while level == start {
            lines.add_one(&mut level);
        }
        assert_eq!(lines.value(), expected, "start {start}");
        for _ in 0..10 {
            lines.add_one(&mut level);
        }
        assert_eq!(level, start + 2, "the following ones come every 10 lines");
    }
}

#[test]
fn full_row_disappears_and_the_ones_above_move_down() {
    let mut g = game();
    for x in (0..10).filter(|x| !(3..7).contains(x)) {
        g.board.set(x, 19, 0x7b);
    }
    g.board.set(0, 18, 0x7c);
    g.orientation = I_FLAT;
    g.y = 19;
    g.level = 3;
    while g.state != State::Spawn {
        g.step(Buttons::NONE);
    }
    assert_eq!(g.lines.value(), 1);
    assert_eq!(g.score.value(), 160);
    assert_eq!(g.board.raw()[190], 0x7c);
    assert_eq!(g.board.raw()[191], EMPTY);
}

#[test]
fn points_use_the_already_updated_level() {
    let mut g = game();
    g.lines = Lines::from_value(9);
    g.cleared = 1;
    g.state = State::UpdateScore;
    g.step(Buttons::NONE);
    assert_eq!((g.level, g.score.value()), (1, 80));
}

/// Frames between touching down and the next piece spawning.
fn entry_delay(y: u8) -> usize {
    let mut g = game();
    for x in 0..10 {
        if y < 18 {
            g.board.set(x, y + 2, 0x7b);
        }
    }
    g.board.set(0, y.saturating_add(2).min(19), EMPTY);
    g.y = y;
    g.level = 29;
    g.redraw_row = REDRAW_DONE;
    g.step(Buttons::NONE);
    assert_eq!(g.state, State::Lock);
    let mut frames = 0;
    while g.state != State::Control {
        g.step(Buttons::NONE);
        frames += 1;
    }
    frames
}

#[test]
fn delay_between_pieces_grows_with_height() {
    assert!(
        entry_delay(4) > entry_delay(18),
        "{} / {}",
        entry_delay(4),
        entry_delay(18)
    );
}

#[test]
fn new_piece_spawns_at_the_top_and_becomes_the_next() {
    let mut g = game();
    g.state = State::Spawn;
    g.redraw_row = REDRAW_DONE;
    let next = g.next;
    g.step(Buttons::NONE);
    assert_eq!(
        (g.x, g.y, g.orientation, g.state),
        (5, 0, next, State::Control)
    );
}

#[test]
fn locking_over_blocks_ends_the_game() {
    let mut g = game();
    g.board.set(5, 5, 0x7b);
    g.state = State::Lock;
    g.step(Buttons::NONE);
    assert_eq!(g.state, State::GameOver);
}

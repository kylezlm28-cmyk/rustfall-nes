//! The port's demo against the whole cartridge running in the interpreter.

mod common;

use common::{rom_prg, Machine};
use rustfall::{Demo, Rng, State};

const MODE: usize = 0xc0;
const STEP: usize = 0xa7;
const TITLE: u8 = 1;
const DEMO: u8 = 5;

fn until(m: &mut Machine, what: &str, done: impl Fn(&Machine) -> bool) -> u32 {
    for frame in 1..5_000 {
        m.frame(0, 0);
        if done(m) {
            return frame;
        }
    }
    panic!("never reached: {what}");
}

#[test]
fn legal_screen_title_and_demo_start() {
    let Some(prg) = rom_prg() else { return };
    let mut m = Machine::boot(&prg);
    let legal = until(&mut m, "title", |m| m.ram(MODE) == TITLE);
    let title = until(&mut m, "demo", |m| m.ram(MODE) == DEMO);
    println!("legal screen: {legal} frames; idle title: {title} frames");
    assert!((510..530).contains(&legal), "{legal}");
    assert!((1270..1290).contains(&title), "{title}");

    // Start shortens the second half of the legal screen, but not the first.
    let mut m = Machine::boot(&prg);
    let mut frames = 0;
    while m.ram(MODE) != TITLE {
        m.frame(if frames % 2 == 0 { 0x10 } else { 0 }, 0);
        frames += 1;
    }
    assert!((255..275).contains(&frames), "{frames}");
}

#[test]
fn demo_matches_the_original_to_the_end() {
    let Some(prg) = rom_prg() else { return };
    let mut m = Machine::boot(&prg);
    // Game setup (`$86DC`) stops at one wait before play.
    until(&mut m, "setup", |m| m.ram(MODE) == DEMO && m.ram(STEP) == 1);
    m.interrupt(0, 0);
    let mut demo = Demo::new(&prg, Rng::default()).expect("demo data");
    let mut frames = 0u32;
    let mut cleared = 0;
    loop {
        m.wait();
        let ended = m.ram(MODE) != DEMO;
        let running = demo.step();
        assert_eq!(running, !ended, "ends at different moments, frame {frames}");
        if ended {
            break;
        }
        m.interrupt(0, 0);
        let g = &demo.game;
        let state = match g.state {
            State::Control => 1,
            State::Lock => 2,
            State::CheckRows => 3,
            State::Animate => 4,
            State::UpdateScore => 5,
            State::BTypeCheck => 6,
            State::Garbage => 7,
            State::Spawn => 8,
            State::GameOver => 10,
            State::Won => 0,
        };
        // Player 1 variables, in the working copy at `$40`.
        for (address, value) in [
            (0x40, g.x),
            (0x41, g.y),
            (0x42, g.orientation),
            (0x44, g.level),
            (0x46, g.das),
            (0x48, state),
            (0x49, g.redraw_row),
            (0x4e, g.down_timer),
            (0x50, g.lines.low),
            (0x53, g.score.0[0]),
            (0x54, g.score.0[1]),
            (0x55, g.score.0[2]),
            (0xbf, g.next),
        ] {
            assert_eq!(m.ram(address), value, "${address:02x}, frame {frames}");
        }
        assert_eq!(
            &m.cpu.mem[0x400..0x4c8],
            &g.board.raw()[..200],
            "field, frame {frames}"
        );
        cleared = g.lines.value();
        frames += 1;
    }
    println!("demo: {frames} frames, {cleared} lines");
    assert!(frames > 1_000);
}

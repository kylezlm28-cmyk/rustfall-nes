//! Compares the port with the original code, frame by frame: a minimal 6502
//! interpreter runs the ROM routines with the same input as `Game`.
//! Needs a single `.nes` ROM file in the root; without one the test is skipped.

use rustfall::cpu::Cpu;
use rustfall::score::b_type_bonus;
use rustfall::{Buttons, Game, Lines, Rng, Score, State};

/// Copies the port's initial state into the game's RAM.
fn load(cpu: &mut Cpu, g: &Game) {
    cpu.mem[..0x800].fill(0);
    cpu.mem[0x400..0x500].copy_from_slice(g.board.raw());
    for (address, value) in snapshot(g) {
        cpu.mem[address] = value;
    }
    cpu.mem[0xb9] = 4;
    cpu.mem[0xbe] = 1;
    cpu.mem[0xc1] = u8::from(g.height.is_some());
}

/// One frame of the original: drop counter, game state, reading of the sound
/// requests (as the driver does) and NMI. Returns the requests.
fn emulate(cpu: &mut Cpu, held: u8, pressed: u8) -> [u8; 2] {
    let call = |cpu: &mut Cpu, routine| cpu.call(routine).expect("original routine");
    cpu.mem[0xb5] = pressed;
    cpu.mem[0xb6] = held;
    cpu.mem[0x45] = cpu.mem[0x45].wrapping_add(1);
    call(cpu, 0x81b2);
    let sounds = [cpu.mem[0x6f0], cpu.mem[0x6f1]];
    cpu.mem[0x6f0] = 0;
    cpu.mem[0x6f1] = 0;
    if cpu.mem[0x48] == 4 {
        call(cpu, 0x977f);
    } else {
        for _ in 0..4 {
            call(cpu, 0x9725);
        }
    }
    // Flash (and sound) of a four-line clear, still inside the NMI.
    call(cpu, 0x967d);
    cpu.mem[0xb1] = cpu.mem[0xb1].wrapping_add(1);
    cpu.x = 0x17;
    cpu.y = 2;
    call(cpu, 0xab47);
    sounds
}

/// The port's variables at the addresses the original uses.
fn snapshot(g: &Game) -> [(usize, u8); 23] {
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
    [
        (0x40, g.x),
        (0x41, g.y),
        (0x42, g.orientation),
        (0xbf, g.next),
        (0x44, g.level),
        (0x45, g.fall_timer),
        (0x46, g.das),
        (0x48, state),
        (0x49, g.redraw_row),
        (0x4e, g.down_timer),
        (0x4f, g.soft_drop),
        (0x50, g.lines.low),
        (0x51, g.lines.hundreds),
        (0x52, g.animation_step),
        (0x53, g.score.0[0]),
        (0x54, g.score.0[1]),
        (0x55, g.score.0[2]),
        (0x56, g.cleared),
        (0x57, g.row_offset),
        (0x17, g.rng.high()),
        (0x18, g.rng.0 as u8),
        (0x19, g.randomizer.previous),
        (0xba, if g.danger { 0xff } else { 0 }),
    ]
}

/// The test's own randomness (xorshift), for reproducible input.
struct Dice(u64);
impl Dice {
    fn roll(&mut self, n: u64) -> u64 {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        self.0 % n
    }
}

#[test]
fn port_matches_the_original_frame_by_frame() {
    let Some(prg) = rom_prg() else {
        eprintln!("ROM missing: comparison skipped");
        return;
    };
    let mut cpu = Cpu::new(&prg);
    // Audio (from $E000 up) is of no interest to the comparison.
    cpu.skip_calls_from = 0xe000;
    let mut sounds_heard = [0u64; 16];
    let mut dice = Dice(0x1234_5678_9abc_def1);
    // On winning B-Type the original starts animating and waiting for frames; for
    // the comparison, the routine ends right after writing the success frame.
    cpu.mem[0xa411..0xa416].copy_from_slice(&[0xa9, 0x00, 0x85, 0x48, 0x60]);
    let mut wins = 0u64;
    let (mut frames, mut cleared, mut level_ups, mut game_overs) = (0u64, 0u64, 0u64, 0u64);

    for round in 0..18000 {
        let level = dice.roll(31) as u8;
        let rng = Rng(1 + dice.roll(0xffff) as u16);
        let b_type = round % 3 == 2;
        let mut g = if b_type {
            Game::new_b(level, dice.roll(6) as u8, rng)
        } else {
            Game::new(level, rng)
        };
        if round % 4 != 0 {
            // Nearly full rows, to provoke line clears.
            let height = 1 + dice.roll(12) as u8;
            for y in 20 - height..20 {
                let gap = dice.roll(10) as u8;
                for x in 0..10 {
                    if x != gap && (round % 4 == 1 || dice.roll(8) != 0) {
                        g.board.set(x, y, 0x7b);
                    }
                }
            }
            // In B-Type, few lines left, so that there are wins.
            g.lines = Lines::from_value(if b_type {
                1 + dice.roll(3)
            } else {
                dice.roll(240)
            } as u16);
            g.score = Score::from_value(dice.roll(1_000_000) as u32);
        }
        load(&mut cpu, &g);
        cpu.mem[0x1a] = g.randomizer.count;

        let (mut held, mut previous) = (0u8, 0u8);
        for frame in 0..3000 {
            if dice.roll(6) == 0 {
                const CHOICES: [u8; 12] = [0, 0, 1, 2, 4, 4, 0x40, 0x80, 0x81, 0x42, 5, 3];
                held = CHOICES[dice.roll(12) as usize];
            }
            let before = (g.lines.value(), g.level);
            g.step(Buttons(held));
            let sounds = emulate(&mut cpu, held, held & !previous);
            assert_eq!(sounds, g.sounds, "sound, game {round}, frame {frame}");
            sounds_heard[usize::from(g.sounds[1])] += 1;
            previous = held;
            frames += 1;
            if !b_type {
                cleared += u64::from(g.lines.value() - before.0);
            }
            level_ups += u64::from(g.level != before.1);

            for (address, value) in snapshot(&g) {
                assert_eq!(
                    cpu.mem[address], value,
                    "${address:02x}, game {round}, frame {frame}"
                );
            }
            assert_eq!(
                cpu.mem[0x1a], g.randomizer.count,
                "game {round}, frame {frame}"
            );
            assert_eq!(
                &cpu.mem[0x400..0x500],
                g.board.raw(),
                "field, game {round}, frame {frame}"
            );
            if g.state == State::GameOver {
                game_overs += 1;
                break;
            }
            if g.state == State::Won {
                wins += 1;
                break;
            }
        }
    }
    println!("{wins} wins in B-Type");
    assert!(wins > 20, "too few wins: {wins}");
    println!("{frames} frames, {cleared} lines, {level_ups} level ups, {game_overs} game overs");
    // Moving, rotating, locking and clearing a line must have shown up.
    assert!(
        [3, 5, 7, 10].iter().all(|&s| sounds_heard[s] > 0),
        "{sounds_heard:?}"
    );
    assert!(
        cleared > 500 && level_ups > 20 && game_overs > 100,
        "not enough coverage"
    );
}

fn rom_prg() -> Option<Vec<u8>> {
    // Any single `.nes` file in the repo root; with several, none is chosen.
    let mut found = None;
    for entry in std::fs::read_dir(env!("CARGO_MANIFEST_DIR"))
        .ok()?
        .flatten()
    {
        let path = entry.path();
        let is_nes = path
            .extension()
            .is_some_and(|e| e.eq_ignore_ascii_case("nes"))
            && path.is_file();
        if is_nes {
            if found.is_some() {
                return None;
            }
            found = Some(path);
        }
    }
    let rom = std::fs::read(found?).ok()?;
    Some(rom[16..16 + 32768].to_vec())
}

#[test]
fn b_type_garbage_matches_the_original() {
    let Some(prg) = rom_prg() else { return };
    let mut cpu = Cpu::new(&prg);
    cpu.skip_calls_from = 0xe000;
    // The one-frame wait becomes just the RNG advance done in the NMI.
    cpu.mem[0xaa2f..0xaa36].copy_from_slice(&[0xa2, 0x17, 0xa0, 0x02, 0x4c, 0x47, 0xab]);
    for round in 0..600u16 {
        let (height, seed) = ((round % 6) as u8, Rng(round.wrapping_mul(97) | 1));
        let g = Game::new_b(0, height, seed);
        let mut start = Game::new(0, seed).rng;
        start.advance();
        cpu.mem[..0x800].fill(0);
        cpu.mem[0x400..0x600].fill(0xef);
        cpu.mem[0x17] = start.high();
        cpu.mem[0x18] = start.0 as u8;
        cpu.mem[0xc1] = 1;
        cpu.mem[0x79] = height;
        cpu.call(0x87dc).expect("original routine");
        assert_eq!(
            &cpu.mem[0x400..0x500],
            g.board.raw(),
            "height {height}, round {round}"
        );
        assert_eq!([cpu.mem[0x17], cpu.mem[0x18]], g.rng.0.to_be_bytes());
    }
}

#[test]
fn b_type_bonus_matches_the_original() {
    let Some(prg) = rom_prg() else { return };
    let mut cpu = Cpu::new(&prg);
    cpu.skip_calls_from = 0xe000;
    // Waits and animations become immediate returns.
    for routine in [0xa463, 0xa527, 0xa7fd, 0xaa2f, 0xaa45] {
        cpu.mem[routine] = 0x60;
    }
    for level in 0..30u8 {
        for height in 0..6u8 {
            let before = Score::from_value(u32::from(level) * 7919 + u32::from(height) * 131);
            cpu.mem[..0x800].fill(0);
            cpu.mem[0x64] = level;
            cpu.mem[0x79] = height;
            cpu.mem[0x73..0x76].copy_from_slice(&before.0);
            cpu.mem[0xf5] = 0x10; // Start, to leave the screen
            cpu.call(0x9e47).expect("original routine");
            let expected = Score::from_value(before.value() + b_type_bonus(level, height));
            assert_eq!(
                cpu.mem[0x53..0x56],
                expected.0,
                "level {level}, height {height}"
            );
        }
    }
}

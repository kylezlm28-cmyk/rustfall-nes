//! The whole cartridge in the interpreter: the ROM's own main loop, with the
//! frame interrupt fired at every wait. No PPU and no audio.

use rustfall::cpu::Cpu;

const MAIN: u16 = 0x8000;
const NMI: u16 = 0x8005;
/// Loops that wait for the frame interrupt to release `$33`.
const WAITS: [u16; 2] = [0xaa37, 0xaa4d];

pub fn rom_prg() -> Option<Vec<u8>> {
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
    let Ok(rom) = std::fs::read(found?) else {
        eprintln!("ROM missing: test skipped");
        return None;
    };
    Some(rom[16..16 + 32768].to_vec())
}

pub struct Machine {
    pub cpu: Cpu,
}

impl Machine {
    /// Powers the game on and advances to the first wait for a frame.
    pub fn boot(prg: &[u8]) -> Machine {
        let mut cpu = Cpu::new(prg);
        cpu.skip_calls_from = 0xe000;
        // The serial controller read is replaced by the values put in
        // `$F5`/`$F6` before each frame.
        cpu.mem[0xab69] = 0x60;
        cpu.mem[0xab8b] = 0x60;
        cpu.jump(MAIN);
        let mut machine = Machine { cpu };
        machine.wait();
        machine
    }

    /// One frame with the buttons held on both controllers.
    pub fn frame(&mut self, first: u8, second: u8) {
        self.interrupt(first, second);
        self.wait();
    }

    /// Only the frame interrupt, which reads the controllers for the next step.
    pub fn interrupt(&mut self, first: u8, second: u8) {
        self.cpu.mem[0xf5] = first;
        self.cpu.mem[0xf6] = second;
        let back = self.cpu.interrupt(NMI);
        self.cpu.run_to(&[back], |_| true).expect("interrupt");
    }

    /// The main loop, up to the next wait.
    pub fn wait(&mut self) {
        self.cpu
            .run_to(&WAITS, |mem| mem[0x33] == 0)
            .expect("main loop");
    }

    pub fn ram(&self, address: usize) -> u8 {
        self.cpu.mem[address]
    }
}

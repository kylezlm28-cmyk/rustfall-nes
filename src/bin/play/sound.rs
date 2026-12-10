//! Runs the original sound driver, from the ROM itself, and plays what it
//! writes to the audio registers.

use crate::apu::{Apu, CPU_HZ};
use rustfall::cpu::{Cpu, CpuError};

const UPDATE: u16 = 0xe000;
const STOP: u16 = 0xe003;
const INIT: u16 = 0xe006;

/// Music values requested from the driver (`$85D2`); `0xFF` is silence.
pub const MUSIC: [u8; 4] = [3, 4, 5, 0xff];
/// Faster versions, used when the blocks get near the top.
pub const FAST_MUSIC: [u8; 4] = [6, 7, 8, 0xff];

/// What the game asks of the audio in one frame.
#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
pub struct Request {
    /// Effects (`$06F0` and `$06F1`).
    pub effects: [u8; 2],
    /// Music change (`$06F5`).
    pub music: Option<u8>,
    /// Silences everything before handling the rest.
    pub stop: bool,
    pub paused: bool,
}

/// Frames per second of the NTSC console.
pub const FPS: f64 = 60.0988;

pub struct Driver {
    cpu: Cpu,
    apu: Apu,
    cycle_debt: f64,
}

impl Driver {
    pub fn new(prg: &[u8]) -> Result<Self, CpuError> {
        let mut driver = Driver {
            cpu: Cpu::new(prg),
            apu: Apu::new(),
            cycle_debt: 0.0,
        };
        driver.cpu.call(INIT)?;
        driver.cpu.call(STOP)?;
        driver.flush();
        Ok(driver)
    }

    fn flush(&mut self) {
        for (address, v) in self.cpu.apu_writes.drain(..) {
            self.apu.write(address, v);
        }
    }

    /// One frame of audio.
    pub fn frame(&mut self, request: Request, out: &mut Vec<i16>) -> Result<(), CpuError> {
        if request.stop {
            self.cpu.call(STOP)?;
        }
        for (address, v) in [(0x6f0, request.effects[0]), (0x6f1, request.effects[1])] {
            self.cpu.mem[address] = v;
        }
        if let Some(music) = request.music {
            self.cpu.mem[0x6f5] = music;
        }
        self.cpu.mem[0x68d] = if request.paused { 5 } else { 0 };
        self.cpu.call(UPDATE)?;
        self.flush();
        self.cycle_debt += CPU_HZ / FPS;
        let cycles = self.cycle_debt as u32;
        self.cycle_debt -= f64::from(cycles);
        self.apu.run(cycles, &self.cpu.mem, out);
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::apu::SAMPLE_RATE;
    use crate::assets::test_assets;

    /// Saves a WAV when `TETRIS_CAPTURES` points to a folder.
    fn save(name: &str, samples: &[i16]) {
        let Ok(dir) = std::env::var("TETRIS_CAPTURES") else {
            return;
        };
        let size = samples.len() as u32 * 2;
        let mut out = b"RIFF".to_vec();
        out.extend((36 + size).to_le_bytes());
        out.extend(b"WAVEfmt ");
        for v in [
            16u32,
            0x0001_0001,
            SAMPLE_RATE,
            SAMPLE_RATE * 2,
            0x0010_0002,
        ] {
            out.extend(v.to_le_bytes());
        }
        out.extend(b"data");
        out.extend(size.to_le_bytes());
        out.extend(samples.iter().flat_map(|s| s.to_le_bytes()));
        std::fs::write(format!("{dir}/{name}.wav"), out).unwrap();
    }

    fn play(prg: &[u8], first: Request, frames: usize) -> Vec<i16> {
        let mut driver = Driver::new(prg).expect("driver start-up");
        let mut out = Vec::new();
        for frame in 0..frames {
            let request = if frame == 0 {
                first
            } else {
                Request::default()
            };
            driver
                .frame(request, &mut out)
                .unwrap_or_else(|e| panic!("{e:?} at frame {frame}"));
        }
        out
    }

    fn loudness(samples: &[i16]) -> f64 {
        samples.iter().map(|&s| f64::from(s).abs()).sum::<f64>() / samples.len() as f64
    }

    #[test]
    fn the_three_songs_and_their_fast_versions_play() {
        let Some(assets) = test_assets() else { return };
        let mut heard: Vec<Vec<i16>> = Vec::new();
        // 9 is the name entry music and 10 the bonus screen music.
        for id in MUSIC[..3].iter().chain(&FAST_MUSIC[..3]).chain(&[9, 10]) {
            // Two minutes, to go through repetitions and section changes.
            let out = play(
                assets.prg(),
                Request {
                    music: Some(*id),
                    ..Request::default()
                },
                7200,
            );
            let end = &out[out.len() - SAMPLE_RATE as usize * 10..];
            assert!(
                loudness(end) > 300.0,
                "music {id} went silent: {}",
                loudness(end)
            );
            assert!(!heard.contains(&out), "music {id} equal to another");
            save(&format!("music-{id}"), &out[..SAMPLE_RATE as usize * 20]);
            heard.push(out);
        }
    }

    #[test]
    fn victory_fanfare_plays() {
        let Some(assets) = test_assets() else { return };
        let out = play(
            assets.prg(),
            Request {
                music: Some(2),
                ..Request::default()
            },
            150,
        );
        assert!(loudness(&out) > 300.0, "{}", loudness(&out));
        save("victory", &out);
    }

    #[test]
    fn each_effect_sounds_and_ends() {
        let Some(assets) = test_assets() else { return };
        let requests = [
            [2, 0],
            [0, 1],
            [0, 2],
            [0, 3],
            [0, 4],
            [0, 5],
            [0, 6],
            [0, 7],
            [0, 9],
            [0, 10],
        ];
        let mut all = Vec::new();
        for effects in requests {
            let out = play(
                assets.prg(),
                Request {
                    effects,
                    ..Request::default()
                },
                300,
            );
            assert!(
                out.iter().any(|s| s.abs() > 500),
                "effect {effects:?} silent"
            );
            assert!(
                loudness(&out[out.len() - 4000..]) < 100.0,
                "effect {effects:?} does not end"
            );
            all.extend(&out[..SAMPLE_RATE as usize]);
        }
        save("effects", &all);
    }

    #[test]
    fn pause_silences_the_music() {
        let Some(assets) = test_assets() else { return };
        let mut driver = Driver::new(assets.prg()).unwrap();
        let mut out = Vec::new();
        driver
            .frame(
                Request {
                    music: Some(MUSIC[0]),
                    ..Request::default()
                },
                &mut out,
            )
            .unwrap();
        for _ in 0..300 {
            driver.frame(Request::default(), &mut out).unwrap();
        }
        out.clear();
        for _ in 0..300 {
            driver
                .frame(
                    Request {
                        paused: true,
                        ..Request::default()
                    },
                    &mut out,
                )
                .unwrap();
        }
        assert!(loudness(&out[out.len() - 20_000..]) < 100.0);
    }
}

//! Synthesizer of the NES audio chip (2A03, NTSC), cycle by cycle.

pub const SAMPLE_RATE: u32 = 44_100;
pub const CPU_HZ: f64 = 1_789_773.0;

const LENGTHS: [u8; 32] = [
    10, 254, 20, 2, 40, 4, 80, 6, 160, 8, 60, 10, 14, 12, 26, 14, 12, 16, 24, 18, 48, 20, 96, 22,
    192, 24, 72, 26, 16, 28, 32, 30,
];
const NOISE_PERIODS: [u16; 16] = [
    4, 8, 16, 32, 64, 96, 128, 160, 202, 254, 380, 508, 762, 1016, 2034, 4068,
];
const DMC_PERIODS: [u16; 16] = [
    428, 380, 340, 320, 286, 254, 226, 214, 190, 160, 142, 128, 106, 84, 72, 54,
];
const DUTIES: [[u8; 8]; 4] = [
    [0, 1, 0, 0, 0, 0, 0, 0],
    [0, 1, 1, 0, 0, 0, 0, 0],
    [0, 1, 1, 1, 1, 0, 0, 0],
    [1, 0, 0, 1, 1, 1, 1, 1],
];

#[derive(Default)]
struct Envelope {
    /// Bits 0-5 of the first register: volume/period, constant, loop.
    control: u8,
    start: bool,
    divider: u8,
    decay: u8,
}

impl Envelope {
    fn clock(&mut self) {
        if self.start {
            self.start = false;
            self.decay = 15;
            self.divider = self.control & 15;
        } else if self.divider > 0 {
            self.divider -= 1;
        } else {
            self.divider = self.control & 15;
            if self.decay > 0 {
                self.decay -= 1;
            } else if self.control & 0x20 != 0 {
                self.decay = 15;
            }
        }
    }

    fn volume(&self) -> u8 {
        if self.control & 0x10 != 0 {
            self.control & 15
        } else {
            self.decay
        }
    }
}

#[derive(Default)]
struct Pulse {
    enabled: bool,
    envelope: Envelope,
    length: u8,
    period: u16,
    timer: u16,
    step: usize,
    sweep: u8,
    sweep_divider: u8,
    sweep_reload: bool,
    /// The first channel subtracts in ones' complement.
    first: bool,
}

impl Pulse {
    fn write(&mut self, register: u16, v: u8) {
        match register {
            0 => self.envelope.control = v,
            1 => {
                self.sweep = v;
                self.sweep_reload = true;
            }
            2 => self.period = self.period & 0x700 | u16::from(v),
            _ => {
                self.period = self.period & 0xff | u16::from(v & 7) << 8;
                if self.enabled {
                    self.length = LENGTHS[usize::from(v >> 3)];
                }
                self.step = 0;
                self.envelope.start = true;
            }
        }
    }

    fn target(&self) -> u16 {
        let change = self.period >> (self.sweep & 7);
        if self.sweep & 8 == 0 {
            self.period + change
        } else {
            self.period.saturating_sub(change + u16::from(self.first))
        }
    }

    fn muted(&self) -> bool {
        self.period < 8 || self.target() > 0x7ff
    }

    fn half(&mut self) {
        if self.sweep_divider == 0 && self.sweep & 0x80 != 0 && self.sweep & 7 != 0 && !self.muted()
        {
            self.period = self.target();
        }
        if self.sweep_divider == 0 || self.sweep_reload {
            self.sweep_divider = self.sweep >> 4 & 7;
            self.sweep_reload = false;
        } else {
            self.sweep_divider -= 1;
        }
        if self.length > 0 && self.envelope.control & 0x20 == 0 {
            self.length -= 1;
        }
    }

    /// Advances one APU cycle (two CPU cycles).
    fn tick(&mut self) {
        if self.timer == 0 {
            self.timer = self.period;
            self.step = (self.step + 1) & 7;
        } else {
            self.timer -= 1;
        }
    }

    fn output(&self) -> u8 {
        let duty = usize::from(self.envelope.control >> 6);
        if self.length == 0 || self.muted() || DUTIES[duty][self.step] == 0 {
            0
        } else {
            self.envelope.volume()
        }
    }
}

#[derive(Default)]
struct Triangle {
    enabled: bool,
    control: u8,
    length: u8,
    linear: u8,
    reload: bool,
    period: u16,
    timer: u16,
    step: u8,
}

impl Triangle {
    fn tick(&mut self) {
        if self.timer == 0 {
            self.timer = self.period;
            // Ultrasonic periods would only come out as clicks.
            if self.length > 0 && self.linear > 0 && self.period > 1 {
                self.step = (self.step + 1) & 31;
            }
        } else {
            self.timer -= 1;
        }
    }

    fn output(&self) -> u8 {
        if self.step < 16 {
            15 - self.step
        } else {
            self.step - 16
        }
    }
}

#[derive(Default)]
struct Noise {
    enabled: bool,
    envelope: Envelope,
    length: u8,
    mode: u8,
    timer: u16,
    shift: u16,
}

impl Noise {
    fn tick(&mut self) {
        if self.timer == 0 {
            self.timer = NOISE_PERIODS[usize::from(self.mode & 15)] - 1;
            let tap = if self.mode & 0x80 != 0 { 6 } else { 1 };
            let feedback = (self.shift ^ (self.shift >> tap)) & 1;
            self.shift = (self.shift >> 1) | (feedback << 14);
        } else {
            self.timer -= 1;
        }
    }

    fn output(&self) -> u8 {
        if self.length == 0 || self.shift & 1 != 0 {
            0
        } else {
            self.envelope.volume()
        }
    }
}

/// Sample channel.
#[derive(Default)]
struct Dmc {
    control: u8,
    level: u8,
    start: u8,
    size: u8,
    address: u16,
    remaining: u16,
    buffer: Option<u8>,
    shift: u8,
    bits: u8,
    silent: bool,
    timer: u16,
}

impl Dmc {
    fn restart(&mut self) {
        self.address = 0xc000 + u16::from(self.start) * 64;
        self.remaining = u16::from(self.size) * 16 + 1;
    }

    fn tick(&mut self, memory: &[u8]) {
        if self.buffer.is_none() && self.remaining > 0 {
            self.buffer = Some(memory[usize::from(self.address)]);
            self.address = self.address.checked_add(1).unwrap_or(0x8000);
            self.remaining -= 1;
            if self.remaining == 0 && self.control & 0x40 != 0 {
                self.restart();
            }
        }
        if self.timer > 0 {
            self.timer -= 1;
            return;
        }
        self.timer = DMC_PERIODS[usize::from(self.control & 15)] - 1;
        if !self.silent {
            if self.shift & 1 != 0 {
                if self.level <= 125 {
                    self.level += 2;
                }
            } else if self.level >= 2 {
                self.level -= 2;
            }
        }
        self.shift >>= 1;
        if self.bits > 0 {
            self.bits -= 1;
        }
        if self.bits == 0 {
            self.bits = 8;
            match self.buffer.take() {
                Some(b) => {
                    self.shift = b;
                    self.silent = false;
                }
                None => self.silent = true,
            }
        }
    }
}

pub struct Apu {
    pulses: [Pulse; 2],
    triangle: Triangle,
    noise: Noise,
    dmc: Dmc,
    /// CPU cycles since the frame sequencer restarted.
    sequence: u32,
    five_step: bool,
    cycle: u64,
    sample_clock: f64,
    sum: f32,
    count: u32,
    /// State of the filter that removes the DC offset.
    last_in: f32,
    last_out: f32,
}

impl Apu {
    pub fn new() -> Self {
        Apu {
            pulses: [
                Pulse {
                    first: true,
                    ..Pulse::default()
                },
                Pulse::default(),
            ],
            triangle: Triangle::default(),
            noise: Noise {
                shift: 1,
                ..Noise::default()
            },
            dmc: Dmc {
                silent: true,
                ..Dmc::default()
            },
            sequence: 0,
            five_step: false,
            cycle: 0,
            sample_clock: 0.0,
            sum: 0.0,
            count: 0,
            last_in: 0.0,
            last_out: 0.0,
        }
    }

    pub fn write(&mut self, address: u16, v: u8) {
        match address {
            0x4000..=0x4007 => {
                self.pulses[usize::from((address - 0x4000) / 4)].write(address & 3, v)
            }
            0x4008 => self.triangle.control = v,
            0x400a => self.triangle.period = self.triangle.period & 0x700 | u16::from(v),
            0x400b => {
                let t = &mut self.triangle;
                t.period = t.period & 0xff | u16::from(v & 7) << 8;
                if t.enabled {
                    t.length = LENGTHS[usize::from(v >> 3)];
                }
                t.reload = true;
            }
            0x400c => self.noise.envelope.control = v,
            0x400e => self.noise.mode = v,
            0x400f => {
                if self.noise.enabled {
                    self.noise.length = LENGTHS[usize::from(v >> 3)];
                }
                self.noise.envelope.start = true;
            }
            0x4010 => self.dmc.control = v,
            0x4011 => self.dmc.level = v & 0x7f,
            0x4012 => self.dmc.start = v,
            0x4013 => self.dmc.size = v,
            0x4015 => {
                for (i, p) in self.pulses.iter_mut().enumerate() {
                    p.enabled = v & (1 << i) != 0;
                    if !p.enabled {
                        p.length = 0;
                    }
                }
                self.triangle.enabled = v & 4 != 0;
                if !self.triangle.enabled {
                    self.triangle.length = 0;
                }
                self.noise.enabled = v & 8 != 0;
                if !self.noise.enabled {
                    self.noise.length = 0;
                }
                if v & 16 == 0 {
                    self.dmc.remaining = 0;
                } else if self.dmc.remaining == 0 {
                    self.dmc.restart();
                }
            }
            0x4017 => {
                self.five_step = v & 0x80 != 0;
                self.sequence = 0;
                if self.five_step {
                    self.quarter();
                    self.half();
                }
            }
            _ => {}
        }
    }

    fn quarter(&mut self) {
        for p in &mut self.pulses {
            p.envelope.clock();
        }
        self.noise.envelope.clock();
        let t = &mut self.triangle;
        if t.reload {
            t.linear = t.control & 0x7f;
        } else if t.linear > 0 {
            t.linear -= 1;
        }
        if t.control & 0x80 == 0 {
            t.reload = false;
        }
    }

    fn half(&mut self) {
        for p in &mut self.pulses {
            p.half();
        }
        if self.triangle.length > 0 && self.triangle.control & 0x80 == 0 {
            self.triangle.length -= 1;
        }
        if self.noise.length > 0 && self.noise.envelope.control & 0x20 == 0 {
            self.noise.length -= 1;
        }
    }

    fn frame_sequencer(&mut self) {
        self.sequence += 1;
        let last = if self.five_step { 37_281 } else { 29_829 };
        if self.sequence == 7_457 || self.sequence == 22_371 {
            self.quarter();
        } else if self.sequence == 14_913 || self.sequence == last {
            self.quarter();
            self.half();
        }
        if self.sequence >= last {
            self.sequence = 0;
        }
    }

    fn mix(&self) -> f32 {
        let pulse = f32::from(self.pulses[0].output() + self.pulses[1].output());
        let pulse = if pulse > 0.0 {
            95.88 / (8128.0 / pulse + 100.0)
        } else {
            0.0
        };
        let other = f32::from(self.triangle.output()) / 8227.0
            + f32::from(self.noise.output()) / 12241.0
            + f32::from(self.dmc.level) / 22638.0;
        let other = if other > 0.0 {
            159.79 / (1.0 / other + 100.0)
        } else {
            0.0
        };
        pulse + other
    }

    /// Runs `cycles` CPU cycles and appends the samples produced.
    pub fn run(&mut self, cycles: u32, memory: &[u8], out: &mut Vec<i16>) {
        let per_sample = CPU_HZ / f64::from(SAMPLE_RATE);
        for _ in 0..cycles {
            self.cycle += 1;
            self.frame_sequencer();
            if self.cycle & 1 == 0 {
                for p in &mut self.pulses {
                    p.tick();
                }
            }
            self.triangle.tick();
            self.noise.tick();
            self.dmc.tick(memory);
            self.sum += self.mix();
            self.count += 1;
            self.sample_clock += 1.0;
            if self.sample_clock >= per_sample {
                self.sample_clock -= per_sample;
                let input = self.sum / self.count as f32;
                (self.sum, self.count) = (0.0, 0);
                self.last_out = 0.995 * (self.last_out + input - self.last_in);
                self.last_in = input;
                out.push((self.last_out * 40_000.0).clamp(-32_767.0, 32_767.0) as i16);
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn square_wave_comes_out_at_the_requested_frequency() {
        let mut apu = Apu::new();
        // Channel 1, 50% duty, volume 15, period 253 (about 440 Hz).
        for (address, v) in [
            (0x4015, 1),
            (0x4000, 0xbf),
            (0x4001, 0x08),
            (0x4002, 253),
            (0x4003, 0x08),
        ] {
            apu.write(address, v);
        }
        let mut out = Vec::new();
        apu.run(CPU_HZ as u32, &[0; 0x10000], &mut out);
        let rising = out.windows(2).filter(|w| w[0] <= 0 && w[1] > 0).count();
        assert!((435..=445).contains(&rising), "{rising} Hz");
        assert!((out.len() as i64 - i64::from(SAMPLE_RATE)).abs() <= 1);
    }

    #[test]
    fn with_no_channels_enabled_there_is_silence() {
        let mut apu = Apu::new();
        let mut out = Vec::new();
        apu.run(100_000, &[0; 0x10000], &mut out);
        // The stopped triangle produces a DC level, which the filter removes.
        assert!(out[out.len() - 100..].iter().all(|s| s.abs() < 200));
    }
}

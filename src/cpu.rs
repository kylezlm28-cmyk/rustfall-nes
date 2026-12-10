//! Minimal 6502 interpreter, enough to run ROM routines: the sound driver in
//! the game and the original logic in the comparison tests.

/// Unsupported opcode, or (with `opcode` 0) a routine that did not return.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct CpuError {
    pub opcode: u8,
    pub address: u16,
}

pub struct Cpu {
    pub mem: Vec<u8>,
    a: u8,
    pub x: u8,
    pub y: u8,
    sp: u8,
    pc: u16,
    /// Calls to this address or above are ignored.
    pub skip_calls_from: u32,
    /// Writes to the audio registers (`$4000-$4017`), in order.
    pub apu_writes: Vec<(u16, u8)>,
    c: bool,
    z: bool,
    n: bool,
    v: bool,
}

impl Cpu {
    pub fn new(prg: &[u8]) -> Self {
        let mut mem = vec![0; 0x10000];
        mem[0x8000..].copy_from_slice(prg);
        Cpu {
            mem,
            a: 0,
            x: 0,
            y: 0,
            sp: 0xfd,
            pc: 0,
            skip_calls_from: 0x1_0000,
            apu_writes: Vec::new(),
            c: false,
            z: false,
            n: false,
            v: false,
        }
    }

    fn fetch(&mut self) -> u8 {
        let b = self.mem[self.pc as usize];
        self.pc = self.pc.wrapping_add(1);
        b
    }
    fn fetch16(&mut self) -> u16 {
        u16::from_le_bytes([self.fetch(), self.fetch()])
    }
    fn zp16(&self, p: u8) -> u16 {
        u16::from_le_bytes([self.mem[p as usize], self.mem[p.wrapping_add(1) as usize]])
    }
    fn store(&mut self, address: usize, v: u8) {
        // The ROM is not writable (the game writes there only to reach the mapper).
        if address >= 0x8000 {
            return;
        }
        if (0x4000..=0x4017).contains(&address) {
            self.apu_writes.push((address as u16, v));
        }
        self.mem[address] = v;
    }
    fn status(&self) -> u8 {
        u8::from(self.c)
            | u8::from(self.z) << 1
            | u8::from(self.v) << 6
            | u8::from(self.n) << 7
            | 0x30
    }
    fn set_status(&mut self) {
        let p = self.pop();
        self.c = p & 1 != 0;
        self.z = p & 2 != 0;
        self.v = p & 0x40 != 0;
        self.n = p & 0x80 != 0;
    }
    fn push(&mut self, v: u8) {
        self.mem[0x100 + self.sp as usize] = v;
        self.sp = self.sp.wrapping_sub(1);
    }
    fn pop(&mut self) -> u8 {
        self.sp = self.sp.wrapping_add(1);
        self.mem[0x100 + self.sp as usize]
    }
    fn nz(&mut self, v: u8) -> u8 {
        self.z = v == 0;
        self.n = v & 0x80 != 0;
        v
    }
    fn adc(&mut self, m: u8) {
        let r = u16::from(self.a) + u16::from(m) + u16::from(self.c);
        let out = r as u8;
        self.v = (!(self.a ^ m) & (self.a ^ out) & 0x80) != 0;
        self.c = r > 0xff;
        self.a = self.nz(out);
    }
    fn cmp(&mut self, r: u8, m: u8) {
        self.c = r >= m;
        self.nz(r.wrapping_sub(m));
    }

    /// Operand address in the modes used by the ALU group and the like.
    fn address(&mut self, mode: u8) -> u16 {
        match mode {
            0 => {
                let p = self.fetch().wrapping_add(self.x);
                self.zp16(p)
            }
            1 => u16::from(self.fetch()),
            2 => {
                let at = self.pc;
                self.pc += 1;
                at
            }
            3 => self.fetch16(),
            4 => {
                let p = self.fetch();
                self.zp16(p).wrapping_add(u16::from(self.y))
            }
            5 => u16::from(self.fetch().wrapping_add(self.x)),
            6 => self.fetch16().wrapping_add(u16::from(self.y)),
            _ => self.fetch16().wrapping_add(u16::from(self.x)),
        }
    }

    fn step(&mut self) -> Result<(), CpuError> {
        let at = self.pc;
        let op = self.fetch();
        match op {
            0x20 => {
                let target = self.fetch16();
                if u32::from(target) < self.skip_calls_from {
                    let ret = self.pc.wrapping_sub(1);
                    self.push((ret >> 8) as u8);
                    self.push(ret as u8);
                    self.pc = target;
                }
            }
            0x60 => {
                let ret = u16::from_le_bytes([self.pop(), self.pop()]);
                self.pc = ret.wrapping_add(1);
            }
            0x40 => {
                self.set_status();
                self.pc = u16::from_le_bytes([self.pop(), self.pop()]);
            }
            0x4c => self.pc = self.fetch16(),
            0x6c => {
                let p = self.fetch16() as usize;
                self.pc = u16::from_le_bytes([self.mem[p], self.mem[p + 1]]);
            }
            0x10 | 0x30 | 0x50 | 0x70 | 0x90 | 0xb0 | 0xd0 | 0xf0 => {
                let off = self.fetch() as i8;
                let flag = [self.n, self.v, self.c, self.z][(op >> 6) as usize];
                if flag == (op & 0x20 != 0) {
                    self.pc = self.pc.wrapping_add(off as u16);
                }
            }
            0x18 => self.c = false,
            0x38 => self.c = true,
            0xd8 | 0x78 | 0x58 | 0xea => {}
            0xb8 => self.v = false,
            0x08 => self.push(self.status()),
            0x28 => self.set_status(),
            0xb6 => {
                let at = self.fetch().wrapping_add(self.y);
                self.x = self.nz(self.mem[at as usize]);
            }
            0x96 => {
                let at = self.fetch().wrapping_add(self.y);
                self.store(at as usize, self.x);
            }
            0x48 => self.push(self.a),
            0x68 => {
                let v = self.pop();
                self.a = self.nz(v);
            }
            0x88 => self.y = self.nz(self.y.wrapping_sub(1)),
            0xc8 => self.y = self.nz(self.y.wrapping_add(1)),
            0xca => self.x = self.nz(self.x.wrapping_sub(1)),
            0xe8 => self.x = self.nz(self.x.wrapping_add(1)),
            0x8a => self.a = self.nz(self.x),
            0x98 => self.a = self.nz(self.y),
            0xa8 => self.y = self.nz(self.a),
            0xaa => self.x = self.nz(self.a),
            0x9a => self.sp = self.x,
            0xba => self.x = self.nz(self.sp),
            0x24 | 0x2c => {
                let at = self.address(if op == 0x24 { 1 } else { 3 }) as usize;
                let m = self.mem[at];
                self.z = self.a & m == 0;
                self.n = m & 0x80 != 0;
                self.v = m & 0x40 != 0;
            }
            // LDX, LDY, STX, STY, CPX, CPY
            0xa2 | 0xa6 | 0xae | 0xbe => {
                let at = self.address(
                    [2, 1, 3, 6][[0xa2, 0xa6, 0xae, 0xbe]
                        .iter()
                        .position(|&o| o == op)
                        .unwrap()],
                );
                self.x = self.nz(self.mem[at as usize]);
            }
            0xa0 | 0xa4 | 0xac | 0xb4 | 0xbc => {
                let mode = match op {
                    0xa0 => 2,
                    0xa4 => 1,
                    0xac => 3,
                    0xb4 => 5,
                    _ => 7,
                };
                let at = self.address(mode);
                self.y = self.nz(self.mem[at as usize]);
            }
            0x86 | 0x8e => {
                let at = self.address(if op == 0x86 { 1 } else { 3 });
                self.store(at as usize, self.x);
            }
            0x84 | 0x8c | 0x94 => {
                let at = self.address(match op {
                    0x84 => 1,
                    0x8c => 3,
                    _ => 5,
                });
                self.store(at as usize, self.y);
            }
            0xe0 | 0xe4 | 0xec | 0xc0 | 0xc4 | 0xcc => {
                let at = self.address(match op & 0x0f {
                    0 => 2,
                    4 => 1,
                    _ => 3,
                });
                let r = if op >= 0xe0 { self.x } else { self.y };
                self.cmp(r, self.mem[at as usize]);
            }
            _ if op & 3 == 1 => {
                let at = self.address((op >> 2) & 7) as usize;
                let m = self.mem[at];
                match op >> 5 {
                    0 => self.a = self.nz(self.a | m),
                    1 => self.a = self.nz(self.a & m),
                    2 => self.a = self.nz(self.a ^ m),
                    3 => self.adc(m),
                    4 => self.store(at, self.a),
                    5 => self.a = self.nz(m),
                    6 => self.cmp(self.a, m),
                    _ => self.adc(!m),
                }
            }
            // Shifts, DEC and INC
            _ if op & 3 == 2 => {
                let mode = (op >> 2) & 7;
                let target = match mode {
                    2 => None,
                    1 | 3 | 5 | 7 => Some(self.address(mode) as usize),
                    _ => {
                        return Err(CpuError {
                            opcode: op,
                            address: at,
                        })
                    }
                };
                let m = target.map_or(self.a, |t| self.mem[t]);
                let old_c = u8::from(self.c);
                let r = match op >> 5 {
                    0 => {
                        self.c = m & 0x80 != 0;
                        m << 1
                    }
                    1 => {
                        self.c = m & 0x80 != 0;
                        (m << 1) | old_c
                    }
                    2 => {
                        self.c = m & 1 != 0;
                        m >> 1
                    }
                    3 => {
                        self.c = m & 1 != 0;
                        (m >> 1) | (old_c << 7)
                    }
                    6 => m.wrapping_sub(1),
                    7 => m.wrapping_add(1),
                    _ => {
                        return Err(CpuError {
                            opcode: op,
                            address: at,
                        })
                    }
                };
                let r = self.nz(r);
                match target {
                    Some(t) => self.store(t, r),
                    None => self.a = r,
                }
            }
            _ => {
                return Err(CpuError {
                    opcode: op,
                    address: at,
                })
            }
        }
        Ok(())
    }

    /// Starts running from `entry` with an empty stack and no return.
    pub fn jump(&mut self, entry: u16) {
        self.sp = 0xff;
        self.pc = entry;
    }

    /// Services a non-maskable interrupt at `handler`; `RTI` comes back.
    /// Returns the interrupted address.
    pub fn interrupt(&mut self, handler: u16) -> u16 {
        let back = self.pc;
        self.push((back >> 8) as u8);
        self.push(back as u8);
        self.push(self.status());
        self.pc = handler;
        back
    }

    /// Runs at least one instruction, until reaching one of `stops` with `ready`.
    pub fn run_to(&mut self, stops: &[u16], ready: impl Fn(&[u8]) -> bool) -> Result<(), CpuError> {
        for _ in 0..4_000_000 {
            self.step()?;
            if stops.contains(&self.pc) && ready(&self.mem) {
                return Ok(());
            }
        }
        Err(CpuError {
            opcode: 0,
            address: self.pc,
        })
    }

    /// Runs a subroutine until the matching `RTS`.
    pub fn call(&mut self, routine: u16) -> Result<(), CpuError> {
        self.sp = 0xfd;
        self.push(0xff);
        self.push(0xff);
        self.pc = routine;
        for _ in 0..1_000_000 {
            if self.pc == 0 {
                return Ok(());
            }
            self.step()?;
        }
        Err(CpuError {
            opcode: 0,
            address: routine,
        })
    }
}

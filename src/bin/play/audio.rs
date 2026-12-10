//! Audio output through the Windows `waveOut` API.

use std::ffi::c_void;
use std::ptr::{addr_of, addr_of_mut, null_mut};

use crate::apu::SAMPLE_RATE;

const BUFFERS: usize = 8;
const CAPACITY: usize = 1024;
/// Beyond this much queued, frames are dropped so the delay does not grow.
const MAX_QUEUED: usize = 5;

const WHDR_INQUEUE: u32 = 0x10;

#[repr(C)]
struct WaveFormat {
    tag: u16,
    channels: u16,
    rate: u32,
    bytes_per_second: u32,
    block_align: u16,
    bits: u16,
    extra: u16,
}

#[repr(C)]
struct WaveHeader {
    data: *mut i16,
    length: u32,
    recorded: u32,
    user: usize,
    flags: u32,
    loops: u32,
    next: *mut c_void,
    reserved: usize,
}

#[link(name = "winmm")]
extern "system" {
    fn waveOutOpen(
        handle: *mut *mut c_void,
        device: u32,
        format: *const WaveFormat,
        callback: usize,
        instance: usize,
        flags: u32,
    ) -> u32;
    fn waveOutPrepareHeader(handle: *mut c_void, header: *mut WaveHeader, size: u32) -> u32;
    fn waveOutUnprepareHeader(handle: *mut c_void, header: *mut WaveHeader, size: u32) -> u32;
    fn waveOutWrite(handle: *mut c_void, header: *mut WaveHeader, size: u32) -> u32;
    fn waveOutReset(handle: *mut c_void) -> u32;
    fn waveOutClose(handle: *mut c_void) -> u32;
}

const HEADER_SIZE: u32 = std::mem::size_of::<WaveHeader>() as u32;

struct Block {
    header: *mut WaveHeader,
    data: *mut i16,
}

pub struct Output {
    handle: *mut c_void,
    blocks: Vec<Block>,
}

impl Output {
    /// `None` when there is no usable audio device.
    pub fn open() -> Option<Output> {
        let format = WaveFormat {
            tag: 1,
            channels: 1,
            rate: SAMPLE_RATE,
            bytes_per_second: SAMPLE_RATE * 2,
            block_align: 2,
            bits: 16,
            extra: 0,
        };
        let mut handle = null_mut();
        // SAFETY: `format` lives during the call; no callback.
        if unsafe { waveOutOpen(&mut handle, u32::MAX, &format, 0, 0, 0) } != 0 {
            return None;
        }
        let mut output = Output {
            handle,
            blocks: Vec::new(),
        };
        for _ in 0..BUFFERS {
            // Allocated once and pinned in memory while the device uses them.
            let data = Box::into_raw(Box::new([0i16; CAPACITY])).cast::<i16>();
            let header = Box::into_raw(Box::new(WaveHeader {
                data,
                length: (CAPACITY * 2) as u32,
                recorded: 0,
                user: 0,
                flags: 0,
                loops: 0,
                next: null_mut(),
                reserved: 0,
            }));
            output.blocks.push(Block { header, data });
            // SAFETY: header and data freshly allocated and valid.
            if unsafe { waveOutPrepareHeader(handle, header, HEADER_SIZE) } != 0 {
                return None;
            }
        }
        Some(output)
    }

    fn queued(block: &Block) -> bool {
        // SAFETY: the system changes `flags` from outside, hence the volatile read.
        unsafe { addr_of!((*block.header).flags).read_volatile() & WHDR_INQUEUE != 0 }
    }

    fn write(&mut self, samples: &[i16]) {
        let Some(block) = self.blocks.iter().find(|b| !Self::queued(b)) else {
            return;
        };
        let count = samples.len().min(CAPACITY);
        // SAFETY: the block is not queued, so only we access it.
        unsafe {
            std::ptr::copy_nonoverlapping(samples.as_ptr(), block.data, count);
            addr_of_mut!((*block.header).length).write((count * 2) as u32);
            waveOutWrite(self.handle, block.header, HEADER_SIZE);
        }
    }

    /// Queues the audio of one frame.
    pub fn push(&mut self, samples: &[i16]) {
        let queued = self.blocks.iter().filter(|b| Self::queued(b)).count();
        if queued == 0 {
            // Initial slack, so that small delays do not turn into clicks.
            self.write(&[0; CAPACITY]);
            self.write(&[0; CAPACITY]);
        } else if queued >= MAX_QUEUED {
            return;
        }
        self.write(samples);
    }
}

impl Drop for Output {
    fn drop(&mut self) {
        // SAFETY: `waveOutReset` returns every block before they are freed.
        unsafe {
            waveOutReset(self.handle);
            for block in &self.blocks {
                waveOutUnprepareHeader(self.handle, block.header, HEADER_SIZE);
                drop(Box::from_raw(block.header));
                drop(Box::from_raw(block.data.cast::<[i16; CAPACITY]>()));
            }
            waveOutClose(self.handle);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn device_accepts_silence_and_closes() {
        let Some(mut output) = Output::open() else {
            eprintln!("no audio device: test skipped");
            return;
        };
        for _ in 0..20 {
            output.push(&[0; 734]);
            std::thread::sleep(std::time::Duration::from_millis(16));
        }
    }
}

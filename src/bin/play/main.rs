// No console window in the release build.
#![cfg_attr(all(windows, not(debug_assertions)), windows_subsystem = "windows")]
#![cfg_attr(not(windows), allow(dead_code))]

mod app;
mod apu;
mod assets;
#[cfg(windows)]
mod audio;
mod ending;
#[cfg_attr(not(windows), allow(dead_code))]
mod gamepad;
mod nes;
mod prefs;
mod records;
mod render;
mod sound;
#[cfg(windows)]
mod win32;

fn main() {
    #[cfg(windows)]
    win32::run();
    #[cfg(not(windows))]
    eprintln!("The interface of this project only works on Windows.");
}

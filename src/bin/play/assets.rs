//! Reads graphics, screens, palettes and positions straight from the ROM, at
//! run time. None of it is copied into the source code or the executable.

use std::path::{Path, PathBuf};

use crate::records::Entry;

const PRG_SIZE: usize = 0x8000;
const CHR_SIZE: usize = 0x4000;

/// The single `.nes` file in any of `dirs`, if there is exactly one in total.
/// With several candidates the choice would be a guess, so there is none.
fn single_nes_file(dirs: &[PathBuf]) -> Option<PathBuf> {
    let mut found: Vec<PathBuf> = Vec::new();
    for dir in dirs {
        let Ok(entries) = std::fs::read_dir(dir) else {
            continue;
        };
        for entry in entries.flatten() {
            let path = entry.path();
            let is_nes = path
                .extension()
                .is_some_and(|e| e.eq_ignore_ascii_case("nes"))
                && path.is_file();
            if is_nes && !found.iter().any(|p| same_file(p, &path)) {
                found.push(path);
            }
        }
    }
    if found.len() == 1 {
        found.pop()
    } else {
        None
    }
}

/// ROM files to try, in order: the explicit path alone if given, else the
/// single `.nes` file in `dirs` (if there is exactly one).
fn rom_candidates(explicit: Option<PathBuf>, dirs: &[PathBuf]) -> Vec<PathBuf> {
    match explicit {
        Some(path) => vec![path],
        None => single_nes_file(dirs).into_iter().collect(),
    }
}

fn same_file(a: &Path, b: &Path) -> bool {
    match (a.canonicalize(), b.canonicalize()) {
        (Ok(x), Ok(y)) => x == y,
        _ => a == b,
    }
}

/// A ready screen: video memory, palettes and graphics bank.
#[derive(Clone)]
pub struct Picture {
    /// Nametable of 960 tiles followed by 64 attribute bytes.
    pub names: [u8; 0x400],
    pub palette: [u8; 32],
    /// 4 KiB bank of the CHR.
    pub bank: usize,
}

pub struct Assets {
    prg: Vec<u8>,
    chr: Vec<u8>,
    pub legal: Picture,
    pub title: Picture,
    pub music_menu: Picture,
    pub level_menu: Picture,
    pub level_menu_b: Picture,
    /// Backgrounds of the B-Type bonus screen: level 9 and the others.
    ending_castle: Picture,
    ending_stage: Picture,
    rocket_pad: Picture,
    pub name_entry: Picture,
    pub game: Picture,
}

impl Assets {
    pub fn from_bytes(rom: &[u8]) -> Option<Assets> {
        if rom.len() < 16 + PRG_SIZE + CHR_SIZE
            || &rom[..4] != b"NES\x1a"
            || rom[4] != 2
            || rom[5] != 2
        {
            return None;
        }
        let prg = rom[16..16 + PRG_SIZE].to_vec();
        let chr = rom[16 + PRG_SIZE..16 + PRG_SIZE + CHR_SIZE].to_vec();
        // Addresses of the PPU upload lists used on each screen.
        let legal = picture(&prg, &[0xad17, 0xadb8], 0)?;
        let title = picture(&prg, &[0xad2b, 0xb219], 0)?;
        let music_menu = picture(&prg, &[0xad2b, 0xb67a], 0)?;
        let level_menu = picture(&prg, &[0xad2b, 0xbadb, 0xc95d, 0xc7fe], 0)?;
        let level_menu_b = picture(&prg, &[0xad2b, 0xbadb, 0xc7fe], 0)?;
        let name_entry = picture(&prg, &[0xad2b, 0xc39d, 0xc7fe], 0)?;
        let ending_castle = picture(&prg, &[0xc9a6, 0xad43], 1)?;
        let ending_stage = picture(&prg, &[0xce07, 0xad43], 2)?;
        let rocket_pad = picture(&prg, &[0xd268, 0xad43], 2)?;
        let game = picture(&prg, &[0xacf3, 0xbf3c], 3)?;
        Some(Assets {
            prg,
            chr,
            legal,
            title,
            music_menu,
            level_menu,
            level_menu_b,
            ending_castle,
            ending_stage,
            rocket_pad,
            name_entry,
            game,
        })
    }

    /// Looks for the ROM at the given path, or at the single `.nes` file in
    /// the current folder or next to the executable (no fixed file name).
    /// A given path is used as-is: no fallback to the auto-picked file, so a
    /// mistyped path can never silently load a different ROM.
    pub fn find(explicit: Option<PathBuf>) -> Option<Assets> {
        let mut dirs = Vec::new();
        if let Ok(cwd) = std::env::current_dir() {
            dirs.push(cwd);
        }
        if let Ok(exe) = std::env::current_exe() {
            if let Some(dir) = exe.parent() {
                let dir = dir.to_path_buf();
                if !dirs.contains(&dir) {
                    dirs.push(dir);
                }
            }
        }
        rom_candidates(explicit, &dirs)
            .iter()
            .find_map(|path| Assets::from_bytes(&std::fs::read(path).ok()?))
    }

    /// Background of the bonus screen and the graphics bank of its sprites.
    pub fn ending(&self, level: u8, height: u8) -> (Picture, usize) {
        if level == 9 {
            let mut picture = self.ending_castle.clone();
            // The lower the height, the more figures are erased (`$A4B1`).
            for &list in [0xa834, 0xa84a, 0xa862, 0xa87a, 0xa896]
                .iter()
                .skip(usize::from(height))
            {
                self.write_blocks(list, &mut picture);
            }
            (picture, 1)
        } else {
            let sprites = if level == 2 || level == 6 { 3 } else { 2 };
            (self.ending_stage.clone(), sprites)
        }
    }

    /// Background of the A-Type rocket, of size 0 to 4.
    pub fn rocket(&self, size: u8) -> Picture {
        let mut picture = self.rocket_pad.clone();
        // The largest comes out of the cathedral, which changes its drawing (`$A99A`).
        if size == 4 {
            self.write_blocks(0xa8cc, &mut picture);
        }
        picture
    }

    /// Nametable runs: address and tiles; `$FE` opens another and `$FD` ends.
    pub fn write_blocks(&self, mut at: u16, picture: &mut Picture) {
        let end = at.wrapping_add(0x100);
        while at < end {
            let mut target = usize::from(u16::from_be_bytes([self.byte(at), self.byte(at + 1)]));
            at += 2;
            loop {
                let tile = self.byte(at);
                at += 1;
                match tile {
                    0xfe => break,
                    0xfd => return,
                    _ => picture.names[target & 0x3ff] = tile,
                }
                target += 1;
            }
        }
    }

    /// The three factory high scores of a mode (`$AD67`, `$AD97`, `$ADAF`).
    pub fn default_records(&self, b_type: bool) -> [Entry; 3] {
        // The B-Type table comes after the four A-Type positions.
        let first = if b_type { 4u16 } else { 0 };
        [first, first + 1, first + 2].map(|i| {
            let decimal = |b: u8| u32::from(b >> 4) * 10 + u32::from(b & 0x0f);
            Entry {
                name: std::array::from_fn(|c| self.byte(0xad67 + i * 6 + c as u16)),
                score: (0..3).fold(0, |n, d| n * 100 + decimal(self.byte(0xad97 + i * 3 + d))),
                level: self.byte(0xadaf + i),
            }
        })
    }

    /// The 32 KiB of program, where the sound driver and the music are.
    pub fn prg(&self) -> &[u8] {
        &self.prg
    }

    pub fn byte(&self, address: u16) -> u8 {
        self.prg[usize::from(address.wrapping_sub(0x8000)) % PRG_SIZE]
    }

    fn word(&self, address: u16) -> u16 {
        u16::from_le_bytes([self.byte(address), self.byte(address.wrapping_add(1))])
    }

    /// The 16 bytes of a tile in the bank.
    pub fn tile(&self, bank: usize, tile: u8) -> &[u8] {
        let start = bank * 0x1000 + usize::from(tile) * 16;
        &self.chr[start..start + 16]
    }

    /// Parts of a compound sprite (`$8C6C`): (dy, tile, attributes, dx).
    pub fn sprite(&self, id: u8) -> Vec<(u8, u8, u8, u8)> {
        let mut at = self.word(0x8c6c + 2 * u16::from(id));
        let mut parts = Vec::new();
        while self.byte(at) != 0xff && parts.len() < 16 {
            let b = |i| self.byte(at.wrapping_add(i));
            parts.push((b(0), b(1), b(2), b(3)));
            at = at.wrapping_add(4);
        }
        parts
    }
}

/// Runs the lists in the format of routine `$AA98` over an empty PPU.
fn picture(prg: &[u8], lists: &[u16], bank: usize) -> Option<Picture> {
    let mut vram = vec![0u8; 0x4000];
    for &list in lists {
        upload(prg, list, &mut vram, 0)?;
    }
    let mut names = [0; 0x400];
    names.copy_from_slice(&vram[0x2000..0x2400]);
    let mut palette = [0; 32];
    palette.copy_from_slice(&vram[0x3f00..0x3f20]);
    Some(Picture {
        names,
        palette,
        bank,
    })
}

fn upload(prg: &[u8], start: u16, vram: &mut [u8], depth: u8) -> Option<()> {
    let mut at = usize::from(start.checked_sub(0x8000)?);
    let mut next = || {
        let b = prg.get(at).copied();
        at += 1;
        b
    };
    loop {
        let first = next()?;
        match first {
            0x80..=0xff | 0x60 => return Some(()),
            0x4c => {
                let target = u16::from_le_bytes([next()?, next()?]);
                if depth > 4 {
                    return None;
                }
                upload(prg, target, vram, depth + 1)?;
            }
            high => {
                let mut address = usize::from(u16::from_be_bytes([high, next()?]));
                let flags = next()?;
                let step = if flags & 0x80 != 0 { 32 } else { 1 };
                let count = match flags & 0x3f {
                    0 => 64,
                    n => n,
                };
                let fill = if flags & 0x40 != 0 {
                    Some(next()?)
                } else {
                    None
                };
                for _ in 0..count {
                    let value = match fill {
                        Some(v) => v,
                        None => next()?,
                    };
                    vram[address & 0x3fff] = value;
                    address += step;
                }
            }
        }
    }
}

#[cfg(test)]
pub fn test_assets() -> Option<Assets> {
    let Some(path) = single_nes_file(&[PathBuf::from(env!("CARGO_MANIFEST_DIR"))]) else {
        eprintln!("ROM missing: test skipped");
        return None;
    };
    let Ok(rom) = std::fs::read(path) else {
        eprintln!("ROM missing: test skipped");
        return None;
    };
    Some(Assets::from_bytes(&rom).expect("ROM not recognized"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn screens_and_sprites_come_from_the_rom() {
        let Some(a) = test_assets() else { return };
        // Each screen fills the nametable and sets the background color.
        for p in [&a.title, &a.level_menu, &a.game] {
            assert!(p.names[..960].iter().filter(|&&t| t != 0).count() > 400);
            assert_eq!(p.palette[0], 0x0f);
        }
        // The inside of the field (columns 12-21, rows 6-25) starts out blank.
        for row in 6..26 {
            for &tile in &a.game.names[row * 32 + 12..row * 32 + 22] {
                assert!(a.tile(a.game.bank, tile).iter().all(|&b| b == 0));
            }
        }
        let records = a.default_records(false);
        assert_eq!(records.map(|e| e.score), [10_000, 7_500, 5_000]);
        assert_eq!(records.map(|e| e.level), [9, 5, 0]);
        let records = a.default_records(true);
        assert_eq!(records.map(|e| e.score), [2_000, 1_000, 500]);
        assert_eq!(records.map(|e| e.level), [9, 5, 0]);
        for next in 6..=12 {
            assert_eq!(a.sprite(next).len(), 4, "sprite {next}");
        }
    }

    #[test]
    fn single_nes_file_picks_the_only_candidate() {
        let dir = temp_dir("one");
        std::fs::write(dir.join("some-game.nes"), b"x").unwrap();
        std::fs::write(dir.join("notes.txt"), b"x").unwrap();
        assert_eq!(
            single_nes_file(std::slice::from_ref(&dir)),
            Some(dir.join("some-game.nes"))
        );
        std::fs::remove_dir_all(&dir).unwrap();

        // Several candidates: no guess.
        let dir = temp_dir("two");
        std::fs::write(dir.join("a.nes"), b"x").unwrap();
        std::fs::write(dir.join("b.NES"), b"x").unwrap();
        assert_eq!(single_nes_file(std::slice::from_ref(&dir)), None);
        std::fs::remove_dir_all(&dir).unwrap();

        // None at all.
        let dir = temp_dir("none");
        assert_eq!(single_nes_file(std::slice::from_ref(&dir)), None);
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn explicit_path_never_falls_back_to_the_auto_picked_file() {
        let dir = temp_dir("explicit");
        std::fs::write(dir.join("other.nes"), b"x").unwrap();
        let given = dir.join("typo.nes");
        // Even with a single .nes around, only the given path is a candidate.
        assert_eq!(
            rom_candidates(Some(given.clone()), std::slice::from_ref(&dir)),
            vec![given]
        );
        // Without a path, the single .nes file is the only candidate.
        assert_eq!(
            rom_candidates(None, std::slice::from_ref(&dir)),
            vec![dir.join("other.nes")]
        );
        std::fs::remove_dir_all(&dir).unwrap();
    }

    fn temp_dir(tag: &str) -> PathBuf {
        let dir =
            std::env::temp_dir().join(format!("rustfall-assets-test-{}-{tag}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn invalid_file_is_rejected() {
        assert!(Assets::from_bytes(b"nothing").is_none());
        assert!(Assets::from_bytes(&vec![0; 1024]).is_none());
    }
}

//! Settings kept from one run to the next; they do not come from the cartridge.

use std::path::{Path, PathBuf};

use crate::sound::MUSIC;
use rustfall::game::MAX_HEIGHT;

pub const MAX_VOLUME: u8 = 10;

/// What the player chose in the menus.
#[derive(Clone, Copy, Default, PartialEq, Eq, Debug)]
pub struct Choices {
    pub b_type: bool,
    pub music: usize,
    /// Menu level, from 0 to 9.
    pub level: u8,
    pub height: u8,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Preferences {
    pub choices: Choices,
    pub volume: u8,
    pub muted: bool,
    pub fullscreen: bool,
}

impl Default for Preferences {
    fn default() -> Self {
        Preferences {
            choices: Choices::default(),
            volume: MAX_VOLUME,
            muted: false,
            fullscreen: false,
        }
    }
}

impl Preferences {
    /// `%APPDATA%\RustTetris\settings.txt`.
    pub fn default_path() -> Option<PathBuf> {
        Some(
            PathBuf::from(std::env::var_os("APPDATA")?)
                .join("RustTetris")
                .join("settings.txt"),
        )
    }

    /// Without a file, the defaults are used.
    pub fn load(path: Option<&Path>) -> Preferences {
        path.and_then(|p| std::fs::read_to_string(p).ok())
            .map(|text| parse(&text))
            .unwrap_or_default()
    }

    pub fn save(&self, path: &Path) -> std::io::Result<()> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let c = self.choices;
        let text = format!(
            "mode={}\nmusic={}\nlevel={}\nheight={}\nvolume={}\nmuted={}\nfullscreen={}\n",
            u8::from(c.b_type),
            c.music,
            c.level,
            c.height,
            self.volume,
            u8::from(self.muted),
            u8::from(self.fullscreen),
        );
        // Writes aside and renames, so that a half-written file is never left.
        let temporary = path.with_extension("tmp");
        std::fs::write(&temporary, text)?;
        std::fs::rename(temporary, path)
    }

    /// A sample at the chosen volume. The curve is quadratic, so that the steps
    /// sound alike.
    pub fn scale(&self, sample: i16) -> i16 {
        if self.muted {
            return 0;
        }
        let (v, max) = (i32::from(self.volume), i32::from(MAX_VOLUME));
        (i32::from(sample) * v * v / (max * max)) as i16
    }

    /// One volume step up or down; changing it also unmutes.
    pub fn change_volume(&mut self, louder: bool) {
        self.volume = if louder {
            (self.volume + 1).min(MAX_VOLUME)
        } else {
            self.volume.saturating_sub(1)
        };
        self.muted = false;
    }
}

/// One `key=value` line per item; whatever is not understood keeps its default.
fn parse(text: &str) -> Preferences {
    let mut p = Preferences::default();
    for line in text.lines() {
        let Some((key, value)) = line.split_once('=') else {
            continue;
        };
        let Ok(value) = value.trim().parse::<u8>() else {
            continue;
        };
        let upto = |max: u8| (value <= max).then_some(value);
        match key.trim() {
            "mode" => p.choices.b_type = upto(1).map_or(p.choices.b_type, |v| v == 1),
            "music" => {
                let max = MUSIC.len() as u8 - 1;
                p.choices.music = upto(max).map_or(p.choices.music, usize::from);
            }
            "level" => p.choices.level = upto(9).unwrap_or(p.choices.level),
            "height" => p.choices.height = upto(MAX_HEIGHT).unwrap_or(p.choices.height),
            "volume" => p.volume = upto(MAX_VOLUME).unwrap_or(p.volume),
            "muted" => p.muted = upto(1).map_or(p.muted, |v| v == 1),
            "fullscreen" => p.fullscreen = upto(1).map_or(p.fullscreen, |v| v == 1),
            _ => {}
        }
    }
    p
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn saves_and_reads_back() {
        let path = crate::records::tests::temporary_file("prefs").with_file_name("settings.txt");
        assert_eq!(Preferences::load(Some(&path)), Preferences::default());
        let p = Preferences {
            choices: Choices {
                b_type: true,
                music: 3,
                level: 9,
                height: 5,
            },
            volume: 4,
            muted: true,
            fullscreen: true,
        };
        p.save(&path).unwrap();
        p.save(&path).unwrap(); // also over an existing file
        assert_eq!(Preferences::load(Some(&path)), p);
        std::fs::remove_dir_all(path.parent().unwrap()).unwrap();
    }

    #[test]
    fn bad_values_keep_the_default() {
        assert_eq!(parse("junk\n=\nvolume=\n"), Preferences::default());
        let p = parse("mode=7\nmusic=4\nlevel=10\nheight=6\nvolume=11\nmuted=yes\n");
        assert_eq!(p, Preferences::default());
        let p = parse("level=7\r\nnewkey=1\r\nvolume = 3\r\n");
        assert_eq!((p.choices.level, p.volume), (7, 3));
    }

    #[test]
    fn volume_has_limits_and_unmutes() {
        let mut p = Preferences::default();
        assert_eq!(p.scale(-20_000), -20_000);
        p.change_volume(true);
        assert_eq!(p.volume, MAX_VOLUME);
        p.muted = true;
        assert_eq!(p.scale(20_000), 0);
        p.change_volume(false);
        assert!(!p.muted);
        assert_eq!(p.scale(10_000), 8_100);
        for _ in 0..20 {
            p.change_volume(false);
        }
        assert_eq!((p.volume, p.scale(i16::MIN)), (0, 0));
    }
}

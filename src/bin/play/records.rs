//! High score tables (`$A0EE`), one per mode, saved to disk.

use std::path::PathBuf;

pub const NAME_LENGTH: usize = 6;
/// Number of characters that can go into a name.
pub const CHARACTERS: u8 = 44;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub struct Entry {
    /// Character indices; the ROM converts them into tiles (`$A08C`).
    pub name: [u8; NAME_LENGTH],
    pub score: u32,
    pub level: u8,
}

#[derive(Clone, Debug)]
pub struct Records {
    pub entries: [Entry; 3],
    /// Without a path, the table lasts only while the program is open.
    path: Option<PathBuf>,
}

impl Records {
    /// Reads the saved table; without a valid file, keeps the factory one.
    pub fn load(path: Option<PathBuf>, defaults: [Entry; 3]) -> Records {
        let saved = path
            .as_ref()
            .and_then(|p| std::fs::read_to_string(p).ok())
            .and_then(|text| parse(&text));
        Records {
            entries: saved.unwrap_or(defaults),
            path,
        }
    }

    /// `%APPDATA%\RustTetris\highscores.txt`, and `highscores-b.txt` in B-Type.
    pub fn default_path(b_type: bool) -> Option<PathBuf> {
        let name = if b_type {
            "highscores-b.txt"
        } else {
            "highscores.txt"
        };
        Some(
            PathBuf::from(std::env::var_os("APPDATA")?)
                .join("RustTetris")
                .join(name),
        )
    }

    pub fn top(&self) -> u32 {
        self.entries[0].score
    }

    /// Position the score would take. Ties go ahead.
    pub fn rank(&self, score: u32) -> Option<usize> {
        self.entries.iter().position(|e| score >= e.score)
    }

    /// Opens a slot with a blank name and returns the position.
    pub fn insert(&mut self, score: u32, level: u8) -> Option<usize> {
        let rank = self.rank(score)?;
        self.entries[rank..].rotate_right(1);
        self.entries[rank] = Entry {
            name: [0; NAME_LENGTH],
            score,
            level,
        };
        Some(rank)
    }

    pub fn save(&self) -> std::io::Result<()> {
        let Some(path) = &self.path else {
            return Ok(());
        };
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let text: String = self
            .entries
            .iter()
            .map(|e| {
                let name: Vec<String> = e.name.iter().map(u8::to_string).collect();
                format!("{} {} {}\n", e.score, e.level, name.join(" "))
            })
            .collect();
        // Writes aside and renames, so that a half-written file is never left.
        let temporary = path.with_extension("tmp");
        std::fs::write(&temporary, text)?;
        std::fs::rename(temporary, path)
    }
}

/// One line per position: score, level and the six characters of the name.
fn parse(text: &str) -> Option<[Entry; 3]> {
    let entries: Vec<Entry> = text
        .lines()
        .map(|line| {
            let mut fields = line.split_whitespace();
            let score: u32 = fields.next()?.parse().ok().filter(|&s| s <= 999_999)?;
            let level = fields.next()?.parse().ok()?;
            let mut name = [0; NAME_LENGTH];
            for c in &mut name {
                *c = fields.next()?.parse().ok().filter(|&c| c < CHARACTERS)?;
            }
            fields
                .next()
                .is_none()
                .then_some(Entry { name, score, level })
        })
        .collect::<Option<_>>()?;
    entries.try_into().ok()
}

#[cfg(test)]
pub mod tests {
    use super::*;

    pub fn sample() -> [Entry; 3] {
        [10_000, 7_500, 5_000].map(|score| Entry {
            name: [1; NAME_LENGTH],
            score,
            level: 0,
        })
    }

    pub fn temporary_file(name: &str) -> PathBuf {
        std::env::temp_dir()
            .join(format!("rust_tetris_{}_{name}", std::process::id()))
            .join("highscores.txt")
    }

    #[test]
    fn inserts_at_the_right_position_and_pushes_the_others() {
        let mut r = Records::load(None, sample());
        assert_eq!(r.insert(4_999, 3), None);
        assert_eq!(r.insert(7_500, 3), Some(1), "a tie goes ahead");
        assert_eq!(r.entries.map(|e| e.score), [10_000, 7_500, 7_500]);
        assert_eq!(r.entries[1].name, [0; NAME_LENGTH]);
        assert_eq!(r.insert(999_999, 19), Some(0));
        assert_eq!(r.entries.map(|e| e.score), [999_999, 10_000, 7_500]);
    }

    #[test]
    fn saves_and_reads_back() {
        let path = temporary_file("save");
        let mut r = Records::load(Some(path.clone()), sample());
        r.insert(20_000, 18);
        r.entries[0].name = [11, 25, 14, 0, 43, 1];
        r.save().unwrap();
        r.save().unwrap(); // also over an existing file
        let again = Records::load(Some(path.clone()), sample());
        assert_eq!(again.entries, r.entries);
        std::fs::remove_dir_all(path.parent().unwrap()).unwrap();
    }

    #[test]
    fn damaged_file_falls_back_to_the_factory_table() {
        for text in [
            "",
            "junk",
            "1 2 3\n",
            "1 0 99 0 0 0 0 0\n1 0 0 0 0 0 0 0\n1 0 0 0 0 0 0 0\n",
        ] {
            assert!(parse(text).is_none(), "{text:?}");
        }
    }
}

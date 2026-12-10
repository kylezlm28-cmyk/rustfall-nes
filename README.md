# Rustfall

A Rust port of **Nintendo's Tetris for the NES** (1989), built from an analysis of the ROM. The rules were reimplemented and compared with the original code; graphics, music and data are read **from your own ROM** while the program runs.

The ROM is **not part of this repository**: the program reads, at run time, a
ROM file that you legally own (dumped from your own cartridge). Without it the
game still opens with its own simple graphics, but with no sound, opening
screens, demo or high scores (see "Without the ROM").

The screens, in order: a legal screen, the title, a game-type and music
selection menu, then A-Type (clear lines against the clock) or B-Type (clear a
field that starts filled). A high score in A-Type ends with a rocket launch; a
win in B-Type ends with a bonus count and characters. No screenshots are
shipped in this repository, because with the ROM present the port draws the
original game's graphics.

## Download

Tagged releases attach `rustfall.exe` (built on `windows-latest`, no installer)
plus `rustfall.exe.sha256`. Verify the download in PowerShell:

```powershell
(Get-FileHash .\rustfall.exe -Algorithm SHA256).Hash -eq (Get-Content .\rustfall.exe.sha256).Split(' ')[0]
```

It prints `True` when they match (the comparison is case-insensitive; the
file stores the hash in lowercase). The exe still needs a ROM file that you
legally own, dumped from your own cartridge: pass its path as an argument, or
place it next to the exe — if exactly one `.nes` file is in that folder, the
program uses it (see "How to run").

## Install with your AI agent

Prefer not to do the steps above by hand? This prompt does the install for you
and stops at anything you should decide — read it first, then paste it to your
own AI agent:

```text
Install and run Rustfall for me, following these steps in order:

1. Confirm this machine runs Windows. If it does not, stop and tell me.
2. From the latest release of https://github.com/kylezlm28-cmyk/rustfall-nes ,
   download only rustfall.exe and rustfall.exe.sha256.
3. Verify the SHA-256 of rustfall.exe against rustfall.exe.sha256. If it does
   not match, stop and tell me; do not run anything.
4. Create a folder for the game (for example %USERPROFILE%\Games\Rustfall),
   put rustfall.exe in it, and optionally create a desktop shortcut to the
   exe. Work only inside that folder, apart from the optional shortcut.
5. Do not ask me for a ROM file, and do not look for one: never search for,
   download or suggest where to obtain a ROM, and do not touch any ROM file
   I may have elsewhere on this machine.
6. When the install is finished, tell me in plain words:
   - the exact full path of the game's folder;
   - that I should put a ROM file I legally own (dumped from my own
     cartridge) into that folder, next to rustfall.exe — any single .nes
     file name works, the program picks it up automatically;
   - what happens without it: the game still opens with basic graphics, but
     with no sound, demo or high scores;
   - how to start the game: double-click rustfall.exe (or the shortcut), or
     run it with the path of a ROM file stored elsewhere as an argument.
7. Ask me before anything else outside the game's folder: no admin rights,
   no system changes, no extra software.
```

## Requirements

- Windows (the interface uses the Windows API).
- To run a download: just the exe and, for the full game, a ROM file that you
  legally own, dumped from your own cartridge.
- To build from source: Rust, installed with [rustup](https://rustup.rs).
  Developed with version 1.100.1 and the `x86_64-pc-windows-msvc` target.
- No external libraries.

## How to run

From a download: pass the path of a ROM file you legally own, dumped from your
own cartridge:

```powershell
.\rustfall.exe "C:\path\to\your-rom-file"
```

Or place that file next to `rustfall.exe` (any `.nes` name) and double-click
the exe: when exactly one `.nes` file is in the folder, the program uses it.
With several `.nes` files present, pass the path explicitly instead.

From source:

1. Put a ROM file you legally own, dumped from your own cartridge, in the
   project's root folder (any `.nes` name; with exactly one such file there,
   the program finds it) — or skip this step and pass its path instead.
2. Build and run:

```powershell
cargo run --release
```

To use a ROM file stored elsewhere, pass its path:

```powershell
cargo run --release -- "C:\path\to\your-rom-file"
```

Only the ROM version used for the analysis has been tested; other versions may
not match.

### Without the ROM

The game opens with its own simple graphics and lets you play A-Type and B-Type, but there is no sound, opening screens, demo, high scores or ending characters. In the menu, **Z** switches the game type and **X** toggles between level and height.

## Controls

| Action | Keyboard | XInput gamepad | DualSense |
|---|---|---|---|
| Move and soft drop | arrow keys | D-pad or left stick | D-pad or left stick |
| Rotate clockwise (A) | X or Up | B or Y | ○ or △ |
| Rotate counterclockwise (B) | Z | A or X | ✕ or □ |
| Start and pause (Start) | Enter | Menu / Start | Options |
| Hide the next piece (Select) | Shift | View / Back | Create |
| Go back or quit | Esc | LB | L1 |
| Fullscreen | F11 | | |
| Volume | + and − | | |
| Mute | M | | |

In menus, the directions choose and the B button goes back a screen. **Esc** (or LB / L1) pauses during a game, goes back a screen in menus (from the pause screen, to the level menu) and closes the game on the title screen.

Gamepad support has been tested with a DualSense, except for L1, added later. It has not yet been tested with an XInput controller. Other kinds of controller are not recognized.

### Picture size

The picture is enlarged only by whole numbers, so that every NES pixel has the same size. In fullscreen on a 1080-line screen it is 1024×960, with black borders.

### Saved preferences

The game type, music, level and height last chosen, the volume, mute and fullscreen are remembered in `%APPDATA%\RustTetris\settings.txt`. Delete the file to go back to the defaults.

### As in the original

- On the game type screen, left and right choose A-Type or B-Type; up and down choose the music.
- In the B-Type level menu, the A button toggles between level and height.
- Holding A while starting adds 10 to the level.
- When entering a high score name: A or right moves to the next letter, B or left goes back, up and down change the character, and Start confirms.
- Holding A, B, Select and Start together, with no direction pressed, resets the game during play. The score of the game in progress is lost.

## What the port includes

- Legal screen, title and demo.
- A-Type, with the rocket launch from 30,000 points.
- B-Type, with the bonus count and the characters.
- Music and sound effects, played by the ROM's own sound driver on a synthesizer written for the port.
- High scores, saved in `%APPDATA%\RustTetris\` (the cartridge does not save them).

The cartridge offers no two-player mode. The ROM contains dormant code for one, which has not been ported.

## Known limits

- Windows only; the library builds elsewhere, but the playable interface does not.
- Only the ROM version used for the analysis has been tested. Other versions
  may not match.
- No two-player mode: the cartridge's dormant code for it was not ported.
- Gamepad support was tested on a DualSense (except L1, added later); XInput
  controllers have not been tested, and other controllers are not recognized.
- Screens, animations and sound have not been compared with an emulator or
  real console; the frame-by-frame ROM comparison covers rules, variables and
  the field (see "Tests").

## Tests

```powershell
cargo test --release
```

With a single `.nes` ROM file in the root folder, the tests run the original code in a 6502 interpreter and compare the result with the port, frame by frame, for the A-Type and B-Type rules and for the demo. Without the ROM, the tests that depend on it are skipped.

Limits: the interpreter emulates neither the console's video nor its audio. Screens, animations and sound have not been compared with an emulator.

If the `TETRIS_CAPTURES` environment variable holds a folder path, the tests save screen images and sound samples there.

## Layout

| Path | Contents |
|---|---|
| `src/` | game rules, demo and 6502 interpreter |
| `src/bin/play/` | window, drawing, sound, controls and high scores |
| `tests/` | rule tests and comparisons with the ROM |
| `analysis/` | analysis report and the tools used |

ROM addresses and behavior are documented in [analysis/REPORT.md](analysis/REPORT.md).

## License and copyright

The original code and documentation written for this project are licensed
under the MIT License (see [LICENSE](LICENSE)).

That license covers **only this project's own code**. It does not cover
Nintendo's Tetris, its ROM, graphics, music or data, which belong to their
owners; this project is not affiliated with them. The ROM is not distributed
here, and no screenshots of the original graphics are kept in the repository.
Do not add the ROM or data extracted from it; `.gitignore` already excludes
the files the analysis generates (`*.nes`, `prg.bin`, `decompiled/`).

# Analysis of an NES Tetris ROM

**Static** analysis (nothing was run in an emulator). Tools: REA 7.0.0 with Ghidra 12.2 for decompilation, plus a 6502 disassembler of our own (`dis.mjs`) to check the routines, because Ghidra's pseudocode loses details of the 6502 flags.

The names given to routines and variables are this analysis's interpretation; the ROM carries no symbols.

## 1. File

The analysis was made from a locally held copy of an NES Tetris ROM. The ROM
itself is not in this repository; locally, its PRG was extracted to `prg.bin`
(gitignored) and imported as raw 6502 at `$8000`. Ghidra was given 48 entry
points (`seeds.tsv`: vectors and the jump tables that follow `JSR $AC82`).
Result: 137 decompiled functions, no failures, in `decompiled/`. This does not
prove that all the code was found.

## 2. Main routines

| Address | Role |
|---|---|
| `$81B2` | game state machine (variable `$48`) |
| `$89AE` | sideways movement and auto-repeat (DAS) |
| `$88AB` | rotation |
| `$8914` | falling (gravity and soft drop) |
| `$948B` | collision test |
| `$99A2` | lock the piece |
| `$9A6B` | look for full rows |
| `$977F` | line clear animation |
| `$9B58` | lines, level and score |
| `$988E` | spawn the next piece |
| `$9907` | draw a piece at random |
| `$AB47` | pseudorandom generator |

States of `$48`: 1 control, 2 lock, 3 look for rows, 4 animation, 5 score, 8 new piece, 10 game over.

Variables: `$40` x, `$41` y, `$42` orientation, `$44` level, `$45` drop counter, `$46` DAS counter, `$4E` soft drop counter, `$4F` soft drop points, `$50-51` lines (BCD), `$53-55` score (BCD), `$BF` next piece.

## 3. Mechanics

Times are in frames. The count of one increment per frame (`$8884`) is inferred from the structure of the main loop.

### Field and collision
- 10 columns; an empty cell is `$EF`.
- Rows above the top are accepted (`y + dy` from -2); the lower limit allows up to row 19.
- A piece spawns at `x = 5`, `y = 0`.

### Sideways movement (DAS)
- New press: moves at once and resets the counter.
- Holding: first repeat after **16** frames, then every **6**.
- Releasing does not reset the counter; only a new press does.
- Hitting a wall or block sets the counter to 16 (charged).
- There is no sideways movement while Down is held.

### Rotation
- A = clockwise, B = counterclockwise (bit 7 = A is the NES controller convention).
- If the rotated position collides, the rotation is undone. There is no wall kick.

### Falling
Frames per row come from a table at `$898E`: one entry per level from 0 to
28, decreasing as the level rises; from level 29 on, 1 frame per row. The
values themselves are encoded in `src/game.rs`.

- At the start of a game the first piece waits **96** frames (`$A0` in `$4E`); pressing Down cancels it.
- Soft drop: begins with a new press of Down, without left or right; moves down 1 row every **2** frames.

### Piece selection
- 16-bit register, seed `$8988`. New bit 15 = bit 9 XOR bit 1; shifts right. Simulated period: 32,767.
- Advances once per NMI (frame), besides the calls made while drawing a piece.

```
count += 1                          // 8 bits
i = (rng_high + count) & 7
if i == 7 or SPAWN[i] == previous:
    advance rng
    i = ((rng_high & 7) + previous) % 7   // "previous" is the orientation ID
piece = SPAWN[i]
```

The spawn order is one of the ROM's data tables; the port encodes the order it
uses in `src/`. In demo mode the sequence comes from a table at `$DF00`.

### Lines and animation
- Examines 4 rows starting at `max(y-2, 0)`, one per pass through state 3.
- With rows cleared: a 5-step animation, one every 4 frames (about 17 to 20 frames, depending on the phase of the counter).
- The next piece only spawns after the field redraw finishes (`$49 >= $20`), so the delay between pieces depends on the height where the piece locked. The values were not measured.

### Level
On reaching each multiple of 10 lines: `threshold = low byte of (lines_BCD >> 4)`; if `(level - threshold)` has bit 7 set, `level += 1`. Because the BCD is read as binary, the first level up is:

| Starting level | 0 | 9 | 10 | 15 | 18 | 19 |
|---|---|---|---|---|---|---|
| Levels up at (lines) | 10 | 100 | 100 | 100 | 130 | 140 |

(Calculated by simulating the rule above.)

### Score
- 1 / 2 / 3 / 4 lines: **40 / 100 / 300 / 1200** × `(level + 1)`, using the **already updated** level.
- Soft drop: if `$4F >= 2`, adds `$4F - 1`. The BCD adjustment of this sum is irregular and can lose the units digit when crossing a hundred (confirmed by running the original routine in the test interpreter, section 7).
- Cap: 999,999.

## 4. Shapes and rotations

Each piece has four orientations, defined by the offsets of its four blocks
from a center block; rotating moves to the next or previous orientation in a
fixed transition table, and a rotation that collides is undone (section 3).
The spawn orientation of each piece is the one used when it enters. The
offset and transition values are encoded in `src/piece.rs`; they are not
reproduced here.

## 5. What was not analyzed
The first analysis left out audio, graphics, menus, B-Type, high scores (covered later, sections 7 to 11), two players and the demo (sections 12 and 13). Nothing has been validated in a NES emulator.

## 6. Reproducing
```powershell
node seeds.mjs
$env:REA_GHIDRA_SEED_FILE = "$PWD\seeds.tsv"
rea decompile-all prg.bin --output decompiled2 --target-format raw-binary --architecture 6502 --entry-point 0x8000 --provider ghidra
node verify.mjs
```

`prg.bin` and `decompiled/` derive from the ROM, which is protected by copyright: keep them out of public repositories.

## 7. Rust port

A crate at the project root (`src/`), without dependencies, covering A-Type and B-Type for one player. `tests/rules.rs` has 27 tests of the rules above.

`tests/rom.rs` runs the original routines in a minimal 6502 interpreter and compares variables and field with the port after every frame: 12,329,830 frames (a third of the games in B-Type), 502 lines in A-Type, 30 level ups, 17,517 game overs and 60 B-Type wins, with no divergence.

Limits of this comparison:
- The order within a frame (drop counter, state, NMI) is assembled by the test itself, following a reading of the main loop. It has not been validated.
- The initial state of a game is copied from the port into RAM, so initialization (`$86DC`) is not validated either. The exception is the B-Type garbage, compared separately.
- Random input does not guarantee that every path was exercised.
- It is not an emulator: no PPU, no audio and no real controller reading.

The playable interface is in `src/bin/play/` (Windows): `cargo run --release`. With the ROM present, it reads at run time the CHR (bank 0 in the menus, 3 during play), the screens and palettes sent by `$AA98` (title `$AD2B` `$B219`; level `$AD2B` `$BADB` `$C95D` `$C7FE`; game `$ACF3` `$BF3C`), the compound sprites (`$8C6C`), the colors of each level (`$984C`) and the factory high scores (`$AD67`). Without the ROM it uses its own graphics. The PPU colors do not come from the ROM: they are a table in the code.

Outside the port: the dormant two-player code (section 13). Piece statistics and the game over curtain exist only in the interface.

## 8. Sound and music

The original driver runs in the interpreter (`src/cpu.rs`): start `$E006`, stop `$E003`, one frame `$E000`. The writes to `$4000-$4017` feed an APU synthesizer (`src/bin/play/apu.rs`), played through `waveOut`.

Requests: effects in `$06F0`/`$06F1`, music in `$06F5`, pause with `$068D = 5`. Songs (`$85D2`): 3, 4, 5; fast versions 6, 7, 8 when there is a block in row 5 (`$9D17`).

The comparison with the ROM (`tests/rom.rs`) also checks the effect requests and the `$BA` flag on every frame. The synthesizer has not been compared with an emulator or console; the tests check the frequency of one wave, that songs and effects produce sound, and that effects and pause silence it.

B-Type also uses song 2 (victory) and 10 (bonus screen). Song 10 also plays during the A-Type rocket (section 11).

## 9. High scores

Three positions (`$A0EE`): a score takes the first one it is greater than or equal to. Names of 6 characters out of 44 (`$A08C`), song 9, screen `$AD2B` `$C39D` `$C7FE`, cursor at `$A33B`/`$A33E`. Saved in `%APPDATA%\RustTetris\highscores.txt` (a feature of the port; the cartridge does not save).

Name entry controls (`$A26D`): A/right moves forward, B/left back, up and down change the character, Start confirms. Deliberate difference: in the port up and down also respond to a tap, besides repeating every 8 frames, and Esc also confirms.

B-Type has its own table (factory values at `$AD7F`, `$ADA3`, `$ADB3`), saved in `highscores-b.txt`.

## 10. B-Type

| Address | Behavior |
|---|---|
| `$86DC` | starts with 25 lines (BCD in `$50`) |
| `$87DC` | garbage: fills rows 8 to 19 at random (tiles from `$887C`), guarantees a hole in each, and empties the field up to the index in `$8876` according to height 0 to 5 |
| `$9B80` | cleared lines are subtracted, stopping at zero; the level does not change |
| `$A3F2` | with the counter at zero: song 2, "SUCCESS!" frame (`$A42E`), wait of 20 + 128 frames |
| `$9A4D` | a game over with 30,000 points or more also leads to the bonus count |
| `$9E49` | bonus of (last digit of the level + height) × 1000, counted 100 at a time |
| `$A463`, `$A527` | character animation; backgrounds `$C9A6` (level 9) and `$CE07`, palette `$AD43` |
| `$84AE` | in the menu, A switches between level and height (cursors at `$85BC`/`$85B2` and `$85CC`/`$85C6`) |

In the port, the animation runs the original code in the interpreter and the drawing reads the sprites it builds; the count was rewritten in Rust (`ending.rs`).

Verification: the garbage was compared with `$87DC` over 600 seeds covering all six heights; the bonus, with `$9E49` for the combinations of levels 0 to 29 and heights 0 to 5; the line countdown and the win are part of the frame-by-frame comparison. The order and duration of the count's stages were read from the code, not compared by execution. The screens were checked in captures of the port, not against an emulator.

Without the ROM, B-Type works with the port's own graphics (Z switches the mode in the menu, X switches between level and height).

## 11. A-Type rocket

A game over with 30,000 points or more (`$9A4D`) shows the launch (`$A926`) before the high score table: background `$D268`, palette `$AD43`, CHR bank 2, song 10 and the score at `$208E`.

| Score | Size (`$C4`) |
|---|---|
| 30,000 to 49,999 | 0 |
| 50,000 to 69,999 | 1 |
| 70,000 to 99,999 | 2 |
| 100,000 to 119,999 | 3 |
| 120,000 or more | 4: the cathedral takes off; `$A8CC` erases it from the background |

`$A96E` sets up and `$A9B1` animates: 240 frames on the pad, then it rises with effect 3 until `$C5` reaches zero. The original only accepts Start after the rocket is gone.

In the port, both original routines run in the interpreter. The tests compare the size with `$A96E` at several scores and check that each rocket waits 240 frames, rises and disappears; the screens were checked in captures of the port, not against an emulator.

Deliberate differences: Start during the curtain brings the ending forward, and Esc skips it, in both modes.

## 12. Opening and demo

| Address | Behavior |
|---|---|
| `$8200` | legal screen (`$AD17`, `$ADB8`): 255 fixed frames plus 255 that Start shortens |
| `$824F` | title; after 5 × 256 idle frames, moves on to the demo |
| `$9DF6` | demo: A-Type, level 0 |
| `$9D51` | on every frame reads pairs of buttons and duration from `$DD00`; Start on the controller returns to the title |
| `$98EB` | the pieces come from `$DF00`, converted through table `$994E` |
| `$9E07` | the music is silenced during the demo |

The demo ends when the last pair is loaded. The port (`src/demo.rs`) reads these tables from the ROM at run time.

`tests/common` runs the **whole cartridge** in the interpreter, from the entry point `$8000`, firing interrupt `$8005` at every wait (the serial controller read is replaced). `tests/demo.rs` compares the port's demo with it frame by frame: 4,754 frames, 14 lines, variables and field with no divergence. PPU, audio, the drop counter and the RNG are left out of the comparison.

## 13. Two players: dormant code

The cartridge **does not offer** this mode. The variable holding the number of players (`$BE`) is only written at `$8130`, always with 1.

Replacing that value with 2 in the interpreter:
- confirmed by running it: the game starts, both fields (`$0400` and `$0500`) are updated, and when a player loses the loop goes to step 9, which does not exist in the table; execution jumps to `$48A5` and crashes;
- read in the code, not executed: sending lines to the opponent (`$9B03`, amounts at `$9B53`); the level menu reads only the first controller; the game screen (`$85F0`) loads the same background as for one player; step 8 calls `$9874`, which is just an `RTS`.

Porting this mode requires creating what is missing: how to choose it, the second player's level, the background with two fields and the end of the match.

## 14. Select and reset

| Address | Behavior |
|---|---|
| `$889C`, `$8BCE` | a press of Select toggles `$DF`, which hides the next piece; the title clears it (`$8258`) |
| `$9E16` | during play, holding exactly A+B+Select+Start (`$F7 = $F0`) silences the sound and returns to the legal screen |

Neither works while paused. In the port, Select is the Shift key. The reset, as in the original, does not go through the high scores. These two behaviors were read from the code and tested in the port, without comparison by execution.

## 15. Gamepads (port)

The port reads gamepads through the XInput API and, for Sony ones (vendor `054C`, such as the DualSense), through the `winmm` joystick API (`src/bin/play/gamepad.rs`); none of this comes from the ROM. On the DualSense: circle or triangle is A, cross or square is B, Options is Start and Create is Select.

| Gamepad | NES |
|---|---|
| D-pad or left stick | D-pad |
| right (B) or top (Y) button | A |
| bottom (A) or left (X) button | B |
| Menu / Start | Start |
| View / Back | Select |
| LB / L1 | none: plays the role of Esc (pause, go back, quit) |

The stick counts one axis at a time, from half of its travel. While the window is unfocused, the gamepad is ignored. The up arrow rotates only on the keyboard.

In menus, B goes back a screen, as in the original (`$8377`, `$847A`).

## 16. Comfort features (port)

None of this comes from the ROM. F11 toggles fullscreen (a borderless window on the current monitor, without the pointer). The picture is only enlarged by whole numbers (4 times on a 1080-line screen, with black borders), because fractional enlargement left the strokes of the letters uneven. The + and − keys change the volume in ten steps, on a quadratic curve, and M mutes; a bar appears for 90 frames. `%APPDATA%\RustTetris\settings.txt` keeps the mode, music, level and height confirmed in the menus, plus volume, mute and fullscreen (`src/bin/play/prefs.rs`).

The demo still leaves the menus in A-Type, level 0, as in the original, but does not change what is saved.

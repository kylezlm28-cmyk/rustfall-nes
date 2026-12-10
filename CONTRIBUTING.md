# Contributing

## Setup

- Windows, Rust 1.100.1 (see `README.md`), no external crates.
- Optional: put a ROM file you legally own, dumped from your own cartridge,
  in the repo root (any single `.nes` file) to run the ROM comparison tests.
  Without it, those tests skip.

## Before opening a PR

```powershell
lefthook install
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
```

All of these must pass locally; CI runs the same checks on `windows-latest`.

## Rules

- No direct push to `main`. Branches: `feat/`, `fix/`, `chore/`.
- Conventional commits (`feat:`, `fix:`, `chore:`), short, in English.
- Small PRs: `Closes #n`, what changed, how you tested (real output), risk.
- Never commit the ROM (`*.nes`), files generated from it (`prg.bin`,
  `decompiled/`), screenshots showing Nintendo's graphics, or secrets.
  `.gitignore` already excludes the generated files.
- Do not hide real problems behind `#[allow]`; explain any exception.
- Tags (`v*`) go only on a green `main` and need explicit approval; the
  release workflow builds a draft release and does not re-run fmt/clippy/test.

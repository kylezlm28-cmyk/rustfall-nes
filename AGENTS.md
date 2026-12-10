# Rustfall

Rust port of NES Tetris (A-Type and B-Type). The library in `src/` is portable;
the interface in `src/bin/play/` is Windows-only (`cfg(windows)`).

## Build and test

- `cargo build --locked` — build.
- `cargo run --release` — play (Windows). Optionally pass the path of a ROM
  file you legally own (dumped from your own cartridge), e.g.
  `cargo run --release -- "C:\path\to\your-rom-file"`.
- `cargo test --locked` — tests. Those that need the ROM skip cleanly when it
  is absent.
- `cargo fmt --check` and `cargo clippy --locked --all-targets -- -D warnings`
  — the same checks CI runs. Fix what they surface; do not hide real problems
  behind `#[allow]`.

## Rules

- A ROM file dumped from your own cartridge is **not in the repo** and must
  never be committed (see `.gitignore`); user-facing docs never name a
  commercial ROM file or hint where to get one. The program looks for a
  path argument first, else any single `.nes` file in the working folder or
  next to the exe; tests do the same in the repo root and skip when there is
  no such file.
- Keep the `%APPDATA%\RustTetris` settings/high-score path on purpose, even
  though the folder name predates the Rustfall rename.
- No direct push to `main` (convention; the private repo has no branch
  protection on the free plan). Branches: `feat/`, `fix/`, `chore/`.
- Conventional commits (`feat:`, `fix:`, `chore:`), short, in English.
- Small PRs with `Closes #n`, what changed, how it was tested (real output)
  and the risk. Squash merge.
- Before pushing: `lefthook install` (gitleaks on commit, `cargo test` on
  push). fmt and clippy block in CI.
- No secrets in the repo. Game behavior changes are out of scope unless the
  issue asks for them.
- The MIT `LICENSE` covers this project's own code only — never Nintendo's
  Tetris, ROM, graphics or music. No screenshots of the original graphics in
  the repo or README.
- Never tag, publish a release or change repo visibility without explicit
  approval. The release workflow only ever creates a draft release. Tags go
  only on a green `main` (the release workflow builds without fmt/clippy/test).

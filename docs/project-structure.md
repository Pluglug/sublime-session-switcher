# Project Structure

Last updated: 2026-02-10

## Policy
- Use Rust + Cargo workspace so CLI and GUI share core logic.
- CLI (P0) first; GUI (P1) later.
- Commit `Cargo.lock` (app distribution).

## Directories
- `crates/sss-core/`
  - Shared logic (snapshot/restore/detect, etc.)
- `crates/sss-cli/`
  - CLI binary (`sss`)
- `apps/sss-gui/`
  - Tauri GUI app (`src-tauri` + static `dist`)
- `docs/`
  - Requirements, design notes, operations

## GUI (planned)
- Add `apps/sss-gui/` (Tauri)
- GUI uses `sss-core`

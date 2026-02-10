# GUI (Tauri)

## Location
- `apps/sss-gui/src-tauri`
- Frontend assets: `apps/sss-gui/dist`

## Run (dev)
```bash
cargo install tauri-cli
cargo tauri dev --manifest-path apps/sss-gui/src-tauri/Cargo.toml
```

## Build
```bash
cargo tauri build --manifest-path apps/sss-gui/src-tauri/Cargo.toml
```

## Notes
- The frontend is static HTML/CSS/JS (no bundler).
- Commands are exposed via Tauri `invoke` APIs in `src-tauri/src/main.rs`.
- Use `sss doctor` for CLI diagnostics; GUI surfaces basic status only.

# Sublime Session Switcher Requirements (CLI + GUI)

Last updated: 2026-02-10

This document defines the requirements for a tool that safely snapshots and switches Sublime Text sessions (CLI + GUI).

## 1. Purpose / Background
- Save and restore Sublime sessions (including unsaved tabs) safely and instantly.
- Allow a workflow that resets memory usage while keeping a "tabs-as-notes" habit.

## 2. Target Environment
- OS: Windows 11 (primary), Windows 10 (compatible)
- Sublime Text: ST4 / ST3 (both supported if possible)
- Privileges: standard user (no admin required)

## 3. Terms
- Session: Sublime session files that store tab state
- Snapshot: archived copy of session files
- Reset: delete or replace session files so Sublime regenerates a fresh session
- Restore: replace current session with a snapshot

## 4. Core Concepts
### 4.1 Session files
Minimal required files:
- Session.sublime_session
- Auto Save Session.sublime_session

### 4.2 Session path detection (auto)
Search these candidates in order and use the first valid path:
- %APPDATA%\Sublime Text\Local\
- %APPDATA%\Sublime Text 3\Local\

If not found, allow manual configuration.

### 4.3 Snapshot storage
Default location:
- %USERPROFILE%\Documents\SublimeSessionArchive

Recommended layout:
- SublimeSessionArchive\
  - snapshots\
    - 2026-02-10_121500__NAME\
      - Session.sublime_session
      - Auto Save Session.sublime_session
      - meta.json
  - meta_index.json (optional)

## 5. Data Requirements
### 5.0 Config file
- Default config path: %APPDATA%\SublimeSessionSwitcher\config.json

### 5.1 meta.json (example)
```json
{
  "id": "20260210_121500_xxxx",
  "name": "before_release_push",
  "note": "PME2 beta prep",
  "created_at": "2026-02-10T12:15:00+09:00",
  "sublime_paths_detected": {
    "session_dir": "%APPDATA%\\Sublime Text\\Local\\"
  },
  "files": {
    "session_size": 123456,
    "autosave_size": 654321
  },
  "pinned": false,
  "created_while_sublime_running": true,
  "app_version": "sss 0.1.0"
}
```

### 5.2 meta_index.json (optional)
- Cache for faster listing.
- Must be rebuildable if missing or corrupt.

## 6. Use Cases (most important)
### U1: Save current state and lighten memory
- One click / one command: snapshot -> reset
- Optional Sublime restart
- Result: nearly empty tabs, lighter memory usage

### U2: Restore previous state
- One click / one command: restore a snapshot
- Optional Sublime start/restart
- Must restore unsaved tabs

### U3: Safe backup only
- Allow backup while Sublime is running (with warning about consistency)
- Safe mode: running Sublime allows backup only, restore/reset are blocked

### U4: Snapshot management
- List, rename, delete, pin, add notes

## 7. Functional Requirements (CLI)
### 7.1 Required commands (MVP)
- `sss snapshot [--name NAME] [--note NOTE] [--restart] [--reset]`
  - Create snapshot of current session
  - `--reset` resets session after snapshot
  - `--restart` restarts Sublime

- `sss list`
  - List snapshots (date, name, size, pin, note, file presence)

- `sss restore <snapshot_id_or_name> [--restart] [--force] [--timeout MS]`
  - Restore a snapshot to current session

- `sss reset [--restart] [--force] [--timeout MS]`
  - Reset current session (optionally with forced backup)

- `sss open <snapshot_id_or_name>`
  - Open GUI or open the snapshot folder in Explorer

- `sss close [--force] [--timeout MS]`
  - Close Sublime only

### 7.2 Optional commands (later)
- `sss diff <A> <B>`
- `sss prune --keep 30`

## 8. Functional Requirements (GUI)
### 8.1 Screen (MVP)
- Left: snapshot list (search, sort by date/name/pin/size)
- Right: details (notes edit, sizes, created time, action buttons)

### 8.2 Action buttons
- "Save now (Snapshot)"
- "Save and Reset (Snapshot + Reset)"
- "Restore"
- "Reset"
- "Open in Explorer"

### 8.3 Safety UI
- If Sublime is running, disable dangerous actions (Restore/Reset)
- Provide "Close Sublime" as an alternative
- Forced close requires confirmation (or long-press)

## 9. Safety Requirements (most important)
- Default: do not restore/reset while Sublime is running
- Allow `--force` / explicit GUI toggle only
- Always create a `pre_restore_...` snapshot before restore/reset
- Keep `pre_restore` snapshots indefinitely (manual cleanup only)
- Fail safely: leave current session untouched on errors

## 10. Sublime Close/Restart Control
### 10.1 Running detection
- Detect by presence of `sublime_text.exe`
- Consider multiple processes; ensure all are closed

### 10.2 Close sequence (staged)
- S0: graceful close
  - `taskkill /IM sublime_text.exe`
- S1: timeout
  - wait ~2 to 5 seconds and re-check
- S2: forced kill
  - `taskkill /F /IM sublime_text.exe`
  - only with explicit user permission

### 10.3 Restart
- Start using configured Sublime exe path
- If `subl` is available, it can be used as fallback

## 11. Reliability / Atomicity
- Copy -> verify -> swap (via temp) for safety
- On failure, guarantee no partial changes to live session
- Always create `pre_restore_...` before restore/reset

## 12. Logs / Diagnostics
- Logs location: %LOCALAPPDATA%\SublimeSessionSwitcher\logs\
- Record close sequence results (S0/S1/S2) and timing
- Track forced-close count

## 13. Edge Cases
- Session files do not exist (first run)
  - reset is no-op
  - snapshot can store an "empty" state
- Session path not found
  - allow manual config
- File access errors (sync tools / permissions)
  - show error and allow retry
- Too many snapshots
  - prune / size display

## 14. Acceptance Criteria
- "Save and Reset" reliably lightens memory even with many unsaved tabs
- "Restore" reproduces session including unsaved tabs
- Rollback is always possible via `pre_restore`
- Dangerous operations are blocked while Sublime is running (by default)

## 15. Priority (MVP roadmap)
- P0: CLI snapshot/list/restore/reset + auto-detect + running guard + pre_restore
- P1: Small GUI (list + 4 buttons) + search + pin + notes
- P2: Global hotkey + auto prune + restore latest

## 16. Tech Stack (decided)
- Language: Rust
- Package management: Cargo workspace
- CLI: clap
- Logging: tracing
- Config/meta: serde / serde_json
- GUI: Tauri (later; CLI first)

## 17. Future Extension (AI classification)
- Use AI API to classify tabs/notes (important / discard / review)
- For now: keep all, restore all
- When adding AI, confirm data scope, privacy, and offline options

## 18. Decisions (locked)
- Manual override precedence: config overrides auto-detection.
- GUI will attempt to detect Sublime exe path (same logic as CLI).
- Snapshot ID collision rule: random UUID v4 (directory name uses timestamp + name; ID uses UUID).

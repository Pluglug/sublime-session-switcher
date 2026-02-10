# JSON Schema

Schema versioning is included in all JSON outputs using a top-level `schema_version` field.

## list --json

```json
{
  "schema_version": "1",
  "items": [
    {
      "id": "string",
      "name": "string | null",
      "note": "string | null",
      "created_at": "RFC3339 string",
      "pinned": true,
      "files": {
        "session_size": 0,
        "autosave_size": 0,
        "session_exists": true,
        "autosave_exists": true
      },
      "dir": "string"
    }
  ]
}
```

## doctor --json

```json
{
  "schema_version": "1",
  "ok": true,
  "config_path": "string",
  "config": {
    "session_dir": "string | null",
    "archive_dir": "string | null",
    "sublime_exe_path": "string | null"
  },
  "session": { "ok": true, "dir": "...", "session_file": "...", "session_exists": true, "autosave_file": "...", "autosave_exists": true }
    | { "ok": false, "error": "string" },
  "archive": { "ok": true, "root": "...", "snapshots_dir": "...", "write_test": true, "ensure_error": null }
    | { "ok": false, "error": "string" },
  "logs": { "ok": true, "dir": "...", "ensure_error": null }
    | { "ok": false, "error": "string" },
  "sublime_running": { "ok": true, "running": true }
    | { "ok": false, "error": "string" },
  "sublime_exe": { "ok": true, "path": "..." }
    | { "ok": false, "error": "string" }
}
```

## config show --json

```json
{
  "schema_version": "1",
  "config_path": "string",
  "config": {
    "session_dir": "string | null",
    "archive_dir": "string | null",
    "sublime_exe_path": "string | null"
  }
}
```

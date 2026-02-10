# Configuration

Default path:
- `%APPDATA%\SublimeSessionSwitcher\config.json`

## Generate template
```bash
sss config init
```

## Show current config
```bash
sss config show
sss config show --json
```

## Update config
```bash
sss config set --session-dir "C:\Path\To\Local"
sss config set --archive-dir "D:\Archive"
sss config set --sublime-exe-path "C:\Program Files\Sublime Text\sublime_text.exe"
sss config set --clear-session-dir
```

## Schema
```json
{
  "session_dir": "C:\\Users\\you\\AppData\\Roaming\\Sublime Text\\Local",
  "archive_dir": "C:\\Users\\you\\Documents\\SublimeSessionArchive",
  "sublime_exe_path": "C:\\Program Files\\Sublime Text\\sublime_text.exe"
}
```

## Notes
- Any field can be omitted; auto-detection is used when possible.
- `session_dir` overrides auto-detection if set (highest precedence).
- `archive_dir` changes where snapshots are stored.
- `sublime_exe_path` is required for `--restart` if the binary cannot be auto-detected.
- `sss config init --force` overwrites an existing config.

# CLI Usage

## Commands (P0)

- `sss snapshot [--name NAME] [--note NOTE] [--restart] [--reset]`
- `sss list [--json] [--pinned] [--name TEXT] [--sort date|name|size] [--order asc|desc]`
- `sss restore <snapshot_id_or_name> [--restart] [--force] [--timeout MS]`
- `sss reset [--restart] [--force] [--timeout MS]`
- `sss open <snapshot_id_or_name>`
- `sss close [--force] [--timeout MS]`
- `sss config init [--force]`
- `sss config show [--json]`
- `sss config set [--session-dir PATH] [--archive-dir PATH] [--sublime-exe-path PATH] [--clear-session-dir] [--clear-archive-dir] [--clear-sublime-exe-path]`
- `sss doctor [--json]`
- `sss pin <snapshot_id_or_name>`
- `sss unpin <snapshot_id_or_name>`
- `sss rename <snapshot_id_or_name> --name NAME`
- `sss note <snapshot_id_or_name> --note NOTE`
- `sss delete <snapshot_id_or_name> [--force]`
- `sss prune [--keep N] [--dry-run] [--include-pinned]`

## Examples
```bash
sss snapshot --name before_cleanup --note "work in progress"
sss snapshot --reset
sss restore 3fa85f64 --restart
sss list
sss list --json
sss list --pinned --sort size
sss close --timeout 4000
sss config init
sss config show
sss config set --session-dir "C:\Path\To\Local"
sss doctor
sss doctor --json
sss pin 3fa85f64
sss rename 3fa85f64 --name before_cleanup
sss note 3fa85f64 --note "work in progress"
sss delete 3fa85f64
sss prune --keep 30 --dry-run
```

## Notes
- `restore` / `reset` create an automatic `pre_restore` snapshot before changes.
- `--force` allows forced close if Sublime does not exit in time.
- `snapshot` while Sublime is running is allowed, but may be inconsistent.
- `doctor` prints environment checks (paths, permissions, Sublime status).
- `config init` writes a template config file; use `--force` to overwrite.
- `list --json` returns a machine-readable snapshot list with schema version.
- `doctor --json` returns a machine-readable environment report with schema version.
- `delete` refuses to remove pinned snapshots unless `--force` is used.
- `prune` deletes oldest snapshots (pinned are kept unless `--include-pinned`).
- `latest` can be used in snapshot_id_or_name to target the newest non-pre_restore snapshot.

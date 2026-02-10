use clap::{Parser, Subcommand, ValueEnum};
use sss_core::config::{config_path, load_config, save_config, Config};
use sss_core::paths::{ensure_dir, logs_dir, resolve_archive_paths, resolve_session_paths};
use sss_core::process::{close_sublime, is_sublime_running, resolve_sublime_exe, start_sublime};
use sss_core::snapshot::{
    create_snapshot, find_snapshot, list_snapshots, reset_session, restore_snapshot, write_meta,
    SnapshotRecord,
};
use sss_core::{Result, SssError};
use serde::Serialize;
use serde_json::json;
use std::fs;
use time::{format_description, OffsetDateTime, UtcOffset};
use tracing::{error, info, warn};
use tracing_subscriber::layer::SubscriberExt;
use tracing_subscriber::util::SubscriberInitExt;

#[derive(Parser)]
#[command(name = "sss", version = sss_core::APP_VERSION)]
#[command(about = "Sublime Session Switcher (CLI)")]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Subcommand, Debug)]
enum Command {
    Snapshot {
        #[arg(long)]
        name: Option<String>,
        #[arg(long)]
        note: Option<String>,
        #[arg(long)]
        reset: bool,
        #[arg(long)]
        restart: bool,
    },
    List {
        #[arg(long)]
        json: bool,
        #[arg(long)]
        pinned: bool,
        #[arg(long)]
        name: Option<String>,
        #[arg(long, value_enum, default_value_t = ListSort::Date)]
        sort: ListSort,
        #[arg(long, value_enum, default_value_t = SortOrder::Desc)]
        order: SortOrder,
    },
    Restore {
        snapshot_id_or_name: String,
        #[arg(long)]
        restart: bool,
        #[arg(long)]
        force: bool,
        #[arg(long)]
        timeout: Option<u64>,
    },
    Reset {
        #[arg(long)]
        restart: bool,
        #[arg(long)]
        force: bool,
        #[arg(long)]
        timeout: Option<u64>,
    },
    Open {
        snapshot_id_or_name: String,
    },
    Close {
        #[arg(long)]
        force: bool,
        #[arg(long)]
        timeout: Option<u64>,
    },
    Config {
        #[command(subcommand)]
        command: ConfigCommand,
    },
    Doctor {
        #[arg(long)]
        json: bool,
    },
    Pin {
        snapshot_id_or_name: String,
    },
    Unpin {
        snapshot_id_or_name: String,
    },
    Rename {
        snapshot_id_or_name: String,
        #[arg(long)]
        name: String,
    },
    Note {
        snapshot_id_or_name: String,
        #[arg(long)]
        note: String,
    },
    Delete {
        snapshot_id_or_name: String,
        #[arg(long)]
        force: bool,
    },
    Prune {
        #[arg(long, default_value_t = 30)]
        keep: usize,
        #[arg(long)]
        dry_run: bool,
        #[arg(long)]
        include_pinned: bool,
    },
}

#[derive(Subcommand, Debug)]
enum ConfigCommand {
    Init {
        #[arg(long)]
        force: bool,
    },
    Show {
        #[arg(long)]
        json: bool,
    },
    Set {
        #[arg(long)]
        session_dir: Option<String>,
        #[arg(long)]
        archive_dir: Option<String>,
        #[arg(long)]
        sublime_exe_path: Option<String>,
        #[arg(long)]
        clear_session_dir: bool,
        #[arg(long)]
        clear_archive_dir: bool,
        #[arg(long)]
        clear_sublime_exe_path: bool,
    },
}

#[derive(Copy, Clone, Debug, ValueEnum)]
enum ListSort {
    Date,
    Name,
    Size,
}

#[derive(Copy, Clone, Debug, ValueEnum)]
enum SortOrder {
    Asc,
    Desc,
}

const DEFAULT_TIMEOUT_MS: u64 = 5000;
const JSON_SCHEMA_VERSION: &str = "1";

fn init_logging() -> Option<tracing_appender::non_blocking::WorkerGuard> {
    let env_filter = tracing_subscriber::EnvFilter::try_from_default_env()
        .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info"));

    if let Ok(log_dir) = logs_dir() {
        if ensure_dir(&log_dir).is_ok() {
            let file_name = format!("sss_{}.log", format_date(&now_local().date().to_string()));
            let file_appender = tracing_appender::rolling::never(log_dir, file_name);
            let (non_blocking, guard) = tracing_appender::non_blocking(file_appender);

            let file_layer = tracing_subscriber::fmt::layer()
                .with_writer(non_blocking)
                .with_ansi(false)
                .with_target(false)
                .compact();

            let stdout_layer = tracing_subscriber::fmt::layer()
                .with_writer(std::io::stdout)
                .with_target(false)
                .compact();

            tracing_subscriber::registry()
                .with(env_filter)
                .with(file_layer)
                .with(stdout_layer)
                .init();

            return Some(guard);
        }
    }

    tracing_subscriber::fmt()
        .with_env_filter(env_filter)
        .with_target(false)
        .compact()
        .init();

    None
}

fn main() {
    let _guard = init_logging();
    let cli = Cli::parse();

    if let Err(err) = run(cli) {
        error!("{err}");
        eprintln!("error: {err}");
        std::process::exit(1);
    }
}

fn run(cli: Cli) -> Result<()> {
    let config = load_config()?;

    match cli.command {
        Command::Snapshot {
            name,
            note,
            reset,
            restart,
        } => {
            let session = resolve_session_paths(&config)?;
            let archive = resolve_archive_paths(&config)?;

            if !reset && !restart && is_sublime_running()? {
                warn!("Sublime is running. Snapshot consistency is not guaranteed.");
            }

            if (reset || restart) && is_sublime_running()? {
                close_sublime(DEFAULT_TIMEOUT_MS, false)?;
            }

            let created_while_running = is_sublime_running()?;
            let record = create_snapshot(&session, &archive, name, note, created_while_running)?;
            info!("snapshot created: {}", record.dir.display());

            if reset {
                if is_sublime_running()? {
                    return Err(SssError::SublimeRunning);
                }
                reset_session(&session)?;
                info!("session reset completed");
            }

            if restart {
                let exe = resolve_sublime_exe(&config)?;
                start_sublime(&exe)?;
            }
        }
        Command::List {
            json,
            pinned,
            name,
            sort,
            order,
        } => {
            let archive = resolve_archive_paths(&config)?;
            let mut records = list_snapshots(&archive)?;
            records = filter_records(records, pinned, name.as_deref());
            sort_records(&mut records, sort, order);
            if records.is_empty() {
                if json {
                    println!(
                        "{}",
                        serde_json::to_string_pretty(&json!({
                            "schema_version": JSON_SCHEMA_VERSION,
                            "items": []
                        }))?
                    );
                } else {
                    println!("No snapshots found.");
                }
                return Ok(());
            }
            if json {
                print_list_json(records)?;
            } else {
                print_list(records);
            }
        }
        Command::Restore {
            snapshot_id_or_name,
            restart,
            force,
            timeout,
        } => {
            let session = resolve_session_paths(&config)?;
            let archive = resolve_archive_paths(&config)?;
            let timeout = timeout.unwrap_or(DEFAULT_TIMEOUT_MS);

            if is_sublime_running()? {
                close_sublime(timeout, force)?;
            }

            let pre_note = format!("auto backup before restore: {}", snapshot_id_or_name);
            let created_running = is_sublime_running()?;
            create_snapshot(
                &session,
                &archive,
                Some("pre_restore".to_string()),
                Some(pre_note),
                created_running,
            )?;

            let record = resolve_snapshot(&archive, &snapshot_id_or_name)?;
            restore_snapshot(&session, &record.dir)?;
            info!("restored snapshot: {}", record.dir.display());

            if restart {
                let exe = resolve_sublime_exe(&config)?;
                start_sublime(&exe)?;
            }
        }
        Command::Reset {
            restart,
            force,
            timeout,
        } => {
            let session = resolve_session_paths(&config)?;
            let archive = resolve_archive_paths(&config)?;
            let timeout = timeout.unwrap_or(DEFAULT_TIMEOUT_MS);

            if is_sublime_running()? {
                close_sublime(timeout, force)?;
            }

            let created_running = is_sublime_running()?;
            create_snapshot(
                &session,
                &archive,
                Some("pre_restore".to_string()),
                Some("auto backup before reset".to_string()),
                created_running,
            )?;

            reset_session(&session)?;
            info!("session reset completed");

            if restart {
                let exe = resolve_sublime_exe(&config)?;
                start_sublime(&exe)?;
            }
        }
        Command::Open { snapshot_id_or_name } => {
            let archive = resolve_archive_paths(&config)?;
            let record = resolve_snapshot(&archive, &snapshot_id_or_name)?;
            std::process::Command::new("explorer")
                .arg(&record.dir)
                .spawn()?;
        }
        Command::Close { force, timeout } => {
            let timeout = timeout.unwrap_or(DEFAULT_TIMEOUT_MS);
            let result = close_sublime(timeout, force)?;
            if result.already_closed {
                info!("Sublime is not running");
            } else if result.forced {
                info!("Sublime closed (forced)");
            } else {
                info!("Sublime closed");
            }
        }
        Command::Config { command } => match command {
            ConfigCommand::Init { force } => {
                init_config(force)?;
            }
            ConfigCommand::Show { json } => {
                show_config(&config, json)?;
            }
            ConfigCommand::Set {
                session_dir,
                archive_dir,
                sublime_exe_path,
                clear_session_dir,
                clear_archive_dir,
                clear_sublime_exe_path,
            } => {
                set_config(
                    session_dir,
                    archive_dir,
                    sublime_exe_path,
                    clear_session_dir,
                    clear_archive_dir,
                    clear_sublime_exe_path,
                )?;
            }
        },
        Command::Doctor { json } => {
            doctor(&config, json)?;
        }
        Command::Pin { snapshot_id_or_name } => {
            update_pin(&config, &snapshot_id_or_name, true)?;
        }
        Command::Unpin { snapshot_id_or_name } => {
            update_pin(&config, &snapshot_id_or_name, false)?;
        }
        Command::Rename {
            snapshot_id_or_name,
            name,
        } => {
            update_name(&config, &snapshot_id_or_name, name)?;
        }
        Command::Note {
            snapshot_id_or_name,
            note,
        } => {
            update_note(&config, &snapshot_id_or_name, note)?;
        }
        Command::Delete {
            snapshot_id_or_name,
            force,
        } => {
            delete_snapshot(&config, &snapshot_id_or_name, force)?;
        }
        Command::Prune {
            keep,
            dry_run,
            include_pinned,
        } => {
            prune_snapshots(&config, keep, dry_run, include_pinned)?;
        }
    }

    Ok(())
}

fn init_config(force: bool) -> Result<()> {
    let path = config_path()?;
    if path.exists() && !force {
        println!("Config already exists: {}", path.display());
        println!("Use --force to overwrite.");
        return Ok(());
    }

    let config = Config::default();
    save_config(&config)?;
    println!("Config written to: {}", path.display());
    Ok(())
}

fn show_config(config: &Config, json_output: bool) -> Result<()> {
    if json_output {
        let payload = json!({
            "schema_version": JSON_SCHEMA_VERSION,
            "config_path": config_path()?.display().to_string(),
            "config": config
        });
        println!("{}", serde_json::to_string_pretty(&payload)?);
    } else {
        println!("Config path: {}", config_path()?.display());
        println!("session_dir: {:?}", config.session_dir);
        println!("archive_dir: {:?}", config.archive_dir);
        println!("sublime_exe_path: {:?}", config.sublime_exe_path);
    }
    Ok(())
}

fn set_config(
    session_dir: Option<String>,
    archive_dir: Option<String>,
    sublime_exe_path: Option<String>,
    clear_session_dir: bool,
    clear_archive_dir: bool,
    clear_sublime_exe_path: bool,
) -> Result<()> {
    if clear_session_dir && session_dir.is_some() {
        return Err(SssError::InvalidConfig(
            "Cannot use --session-dir and --clear-session-dir together".to_string(),
        ));
    }
    if clear_archive_dir && archive_dir.is_some() {
        return Err(SssError::InvalidConfig(
            "Cannot use --archive-dir and --clear-archive-dir together".to_string(),
        ));
    }
    if clear_sublime_exe_path && sublime_exe_path.is_some() {
        return Err(SssError::InvalidConfig(
            "Cannot use --sublime-exe-path and --clear-sublime-exe-path together".to_string(),
        ));
    }

    let mut config = load_config()?;
    if clear_session_dir {
        config.session_dir = None;
    } else if let Some(value) = session_dir {
        config.session_dir = Some(value);
    }

    if clear_archive_dir {
        config.archive_dir = None;
    } else if let Some(value) = archive_dir {
        config.archive_dir = Some(value);
    }

    if clear_sublime_exe_path {
        config.sublime_exe_path = None;
    } else if let Some(value) = sublime_exe_path {
        config.sublime_exe_path = Some(value);
    }

    save_config(&config)?;
    println!("Config updated: {}", config_path()?.display());
    Ok(())
}

fn now_local() -> OffsetDateTime {
    let now = OffsetDateTime::now_utc();
    match UtcOffset::current_local_offset() {
        Ok(offset) => now.to_offset(offset),
        Err(_) => now,
    }
}

fn format_date(date: &str) -> String {
    date.replace('-', "")
}

fn print_list(records: Vec<SnapshotRecord>) {
    let format =
        format_description::parse("[year]-[month]-[day] [hour]:[minute]:[second]").unwrap();

    println!(
        "{:<19}  {:<8}  {:<4}  {:<8}  {:<10}  {}",
        "Created",
        "ID",
        "Pin",
        "Files",
        "Size",
        "Name / Note"
    );
    for record in records {
        let meta = &record.meta;
        let created = meta
            .created_at
            .format(&format)
            .unwrap_or_else(|_| "unknown".to_string());
        let id = meta.id.chars().take(8).collect::<String>();
        let pin = if meta.pinned { "*" } else { "" };
        let files = format!(
            "S:{} A:{}",
            if meta.files.session_exists { "Y" } else { "-" },
            if meta.files.autosave_exists { "Y" } else { "-" }
        );
        let total = meta.files.session_size + meta.files.autosave_size;
        let size = human_size(total);
        let name = meta.name.clone().unwrap_or_else(|| "-".to_string());
        let note = meta.note.clone().unwrap_or_default();
        println!(
            "{:<19}  {:<8}  {:<4}  {:<8}  {:<10}  {} {}",
            created,
            id,
            pin,
            files,
            size,
            name,
            note
        );
    }
}

fn human_size(bytes: u64) -> String {
    const KB: f64 = 1024.0;
    const MB: f64 = KB * 1024.0;
    const GB: f64 = MB * 1024.0;

    let b = bytes as f64;
    if b >= GB {
        format!("{:.1}GB", b / GB)
    } else if b >= MB {
        format!("{:.1}MB", b / MB)
    } else if b >= KB {
        format!("{:.1}KB", b / KB)
    } else {
        format!("{}B", bytes)
    }
}

#[derive(Serialize)]
struct SnapshotListItem {
    id: String,
    name: Option<String>,
    note: Option<String>,
    created_at: OffsetDateTime,
    pinned: bool,
    files: sss_core::snapshot::SnapshotFiles,
    dir: String,
}

fn print_list_json(records: Vec<SnapshotRecord>) -> Result<()> {
    let items: Vec<SnapshotListItem> = records
        .into_iter()
        .map(|record| SnapshotListItem {
            id: record.meta.id.clone(),
            name: record.meta.name.clone(),
            note: record.meta.note.clone(),
            created_at: record.meta.created_at,
            pinned: record.meta.pinned,
            files: record.meta.files.clone(),
            dir: record.dir.display().to_string(),
        })
        .collect();

    let payload = json!({
        "schema_version": JSON_SCHEMA_VERSION,
        "items": items
    });
    println!("{}", serde_json::to_string_pretty(&payload)?);
    Ok(())
}

fn filter_records(
    records: Vec<SnapshotRecord>,
    pinned_only: bool,
    name_filter: Option<&str>,
) -> Vec<SnapshotRecord> {
    let needle = name_filter.map(|s| s.to_ascii_lowercase());
    records
        .into_iter()
        .filter(|record| {
            if pinned_only && !record.meta.pinned {
                return false;
            }
            if let Some(ref needle) = needle {
                let name = record
                    .meta
                    .name
                    .as_deref()
                    .unwrap_or("")
                    .to_ascii_lowercase();
                let dir_name = record
                    .dir
                    .file_name()
                    .and_then(|s| s.to_str())
                    .unwrap_or("")
                    .to_ascii_lowercase();
                return name.contains(needle) || dir_name.contains(needle);
            }
            true
        })
        .collect()
}

fn sort_records(records: &mut [SnapshotRecord], sort: ListSort, order: SortOrder) {
    records.sort_by(|a, b| {
        let ord = match sort {
            ListSort::Date => a.meta.created_at.cmp(&b.meta.created_at),
            ListSort::Name => a
                .meta
                .name
                .as_deref()
                .unwrap_or("")
                .to_ascii_lowercase()
                .cmp(&b.meta.name.as_deref().unwrap_or("").to_ascii_lowercase()),
            ListSort::Size => {
                let a_size = a.meta.files.session_size + a.meta.files.autosave_size;
                let b_size = b.meta.files.session_size + b.meta.files.autosave_size;
                a_size.cmp(&b_size)
            }
        };
        match order {
            SortOrder::Asc => ord,
            SortOrder::Desc => ord.reverse(),
        }
    });
}

fn resolve_snapshot(
    archive: &sss_core::paths::ArchivePaths,
    id_or_name: &str,
) -> Result<SnapshotRecord> {
    if id_or_name.eq_ignore_ascii_case("latest") {
        let records = list_snapshots(archive)?;
        if records.is_empty() {
            return Err(SssError::SnapshotNotFound("latest".to_string()));
        }
        let mut normal = records
            .into_iter()
            .filter(|record| !is_pre_restore(record))
            .collect::<Vec<_>>();
        if normal.is_empty() {
            return Err(SssError::SnapshotNotFound("latest (no non-pre_restore snapshots)".to_string()));
        }
        normal.sort_by(|a, b| b.meta.created_at.cmp(&a.meta.created_at));
        return Ok(normal.remove(0));
    }
    find_snapshot(archive, id_or_name)
}

fn is_pre_restore(record: &SnapshotRecord) -> bool {
    if record
        .meta
        .name
        .as_deref()
        .map(|name| name.eq_ignore_ascii_case("pre_restore"))
        .unwrap_or(false)
    {
        return true;
    }
    record
        .dir
        .file_name()
        .and_then(|s| s.to_str())
        .map(|s| s.to_ascii_lowercase().contains("pre_restore"))
        .unwrap_or(false)
}

fn delete_snapshot(config: &Config, id_or_name: &str, force: bool) -> Result<()> {
    let archive = resolve_archive_paths(config)?;
    let record = resolve_snapshot(&archive, id_or_name)?;
    if record.meta.pinned && !force {
        return Err(SssError::InvalidConfig(
            "Snapshot is pinned. Use --force to delete.".to_string(),
        ));
    }
    fs::remove_dir_all(&record.dir)?;
    println!("Deleted snapshot: {}", record.dir.display());
    Ok(())
}

fn prune_snapshots(
    config: &Config,
    keep: usize,
    dry_run: bool,
    include_pinned: bool,
) -> Result<()> {
    let archive = resolve_archive_paths(config)?;
    let mut records = list_snapshots(&archive)?;

    if !include_pinned {
        records.retain(|r| !r.meta.pinned);
    }

    records.sort_by(|a, b| b.meta.created_at.cmp(&a.meta.created_at));
    if records.len() <= keep {
        println!("Prune: nothing to delete.");
        return Ok(());
    }

    let to_delete = records.split_off(keep);
    if dry_run {
        for record in &to_delete {
            println!("Would delete: {}", record.dir.display());
        }
        println!("Prune: {} snapshot(s) would be deleted.", to_delete.len());
        return Ok(());
    }

    for record in to_delete {
        fs::remove_dir_all(&record.dir)?;
        println!("Deleted: {}", record.dir.display());
    }

    Ok(())
}

fn update_pin(config: &Config, id_or_name: &str, pinned: bool) -> Result<()> {
    let archive = resolve_archive_paths(config)?;
    let mut record = resolve_snapshot(&archive, id_or_name)?;
    record.meta.pinned = pinned;
    write_meta(&record.dir, &record.meta)?;
    Ok(())
}

fn update_name(config: &Config, id_or_name: &str, name: String) -> Result<()> {
    let archive = resolve_archive_paths(config)?;
    let mut record = resolve_snapshot(&archive, id_or_name)?;
    record.meta.name = Some(name);
    write_meta(&record.dir, &record.meta)?;
    Ok(())
}

fn update_note(config: &Config, id_or_name: &str, note: String) -> Result<()> {
    let archive = resolve_archive_paths(config)?;
    let mut record = resolve_snapshot(&archive, id_or_name)?;
    record.meta.note = Some(note);
    write_meta(&record.dir, &record.meta)?;
    Ok(())
}

fn doctor(config: &sss_core::config::Config, json_output: bool) -> Result<()> {
    let mut ok = true;
    let config_path_value = config_path()?;

    let session_info = match resolve_session_paths(config) {
        Ok(session) => json!({
            "ok": true,
            "dir": session.session_dir.display().to_string(),
            "session_file": session.session_file.display().to_string(),
            "session_exists": session.session_file.exists(),
            "autosave_file": session.autosave_file.display().to_string(),
            "autosave_exists": session.autosave_file.exists(),
        }),
        Err(err) => {
            ok = false;
            json!({ "ok": false, "error": err.to_string() })
        }
    };

    let archive_info = match resolve_archive_paths(config) {
        Ok(archive) => {
            let ensure_result = ensure_dir(&archive.snapshots_dir);
            let write_ok = write_test(&archive.archive_root);
            if ensure_result.is_err() || !write_ok {
                ok = false;
            }
            json!({
                "ok": ensure_result.is_ok() && write_ok,
                "root": archive.archive_root.display().to_string(),
                "snapshots_dir": archive.snapshots_dir.display().to_string(),
                "write_test": write_ok,
                "ensure_error": ensure_result.err().map(|e| e.to_string()),
            })
        }
        Err(err) => {
            ok = false;
            json!({ "ok": false, "error": err.to_string() })
        }
    };

    let logs_info = match logs_dir() {
        Ok(path) => {
            let ensure_result = ensure_dir(&path);
            if ensure_result.is_err() {
                ok = false;
            }
            json!({
                "ok": ensure_result.is_ok(),
                "dir": path.display().to_string(),
                "ensure_error": ensure_result.err().map(|e| e.to_string()),
            })
        }
        Err(err) => {
            ok = false;
            json!({ "ok": false, "error": err.to_string() })
        }
    };

    let running_info = match is_sublime_running() {
        Ok(running) => json!({ "ok": true, "running": running }),
        Err(err) => {
            ok = false;
            json!({ "ok": false, "error": err.to_string() })
        }
    };

    let exe_info = match resolve_sublime_exe(config) {
        Ok(path) => json!({ "ok": true, "path": path.display().to_string() }),
        Err(err) => json!({ "ok": false, "error": err.to_string() }),
    };

    if json_output {
        let report = json!({
            "schema_version": JSON_SCHEMA_VERSION,
            "ok": ok,
            "config_path": config_path_value.display().to_string(),
            "config": config,
            "session": session_info,
            "archive": archive_info,
            "logs": logs_info,
            "sublime_running": running_info,
            "sublime_exe": exe_info,
        });
        println!("{}", serde_json::to_string_pretty(&report)?);
    } else {
        println!("SSS Doctor");
        println!("Config path: {}", config_path_value.display());
        println!(
            "Config values: session_dir={:?}, archive_dir={:?}, sublime_exe_path={:?}",
            config.session_dir, config.archive_dir, config.sublime_exe_path
        );

        if session_info["ok"].as_bool().unwrap_or(false) {
            println!("Session dir: {}", session_info["dir"].as_str().unwrap_or("-"));
            println!(
                "Session file: {} ({})",
                session_info["session_file"].as_str().unwrap_or("-"),
                if session_info["session_exists"].as_bool().unwrap_or(false) {
                    "OK"
                } else {
                    "missing"
                }
            );
            println!(
                "Autosave file: {} ({})",
                session_info["autosave_file"].as_str().unwrap_or("-"),
                if session_info["autosave_exists"].as_bool().unwrap_or(false) {
                    "OK"
                } else {
                    "missing"
                }
            );
        } else {
            println!(
                "Session dir: ERROR ({})",
                session_info["error"].as_str().unwrap_or("unknown")
            );
        }

        if archive_info["ok"].as_bool().unwrap_or(false) {
            println!("Archive root: {}", archive_info["root"].as_str().unwrap_or("-"));
            println!(
                "Snapshots dir: {}",
                archive_info["snapshots_dir"].as_str().unwrap_or("-")
            );
            if archive_info["write_test"].as_bool().unwrap_or(false) {
                println!("Archive write test: OK");
            } else {
                println!("Archive write test: ERROR (cannot write)");
            }
        } else {
            println!(
                "Archive paths: ERROR ({})",
                archive_info["error"].as_str().unwrap_or("unknown")
            );
        }

        if logs_info["ok"].as_bool().unwrap_or(false) {
            println!("Logs dir: {}", logs_info["dir"].as_str().unwrap_or("-"));
        } else {
            println!(
                "Logs dir: ERROR ({})",
                logs_info["error"].as_str().unwrap_or("unknown")
            );
        }

        if running_info["ok"].as_bool().unwrap_or(false) {
            println!(
                "Sublime running: {}",
                if running_info["running"].as_bool().unwrap_or(false) {
                    "yes"
                } else {
                    "no"
                }
            );
        } else {
            println!(
                "Sublime running: ERROR ({})",
                running_info["error"].as_str().unwrap_or("unknown")
            );
        }

        if exe_info["ok"].as_bool().unwrap_or(false) {
            println!("Sublime exe: {}", exe_info["path"].as_str().unwrap_or("-"));
        } else {
            println!(
                "Sublime exe: WARNING ({})",
                exe_info["error"].as_str().unwrap_or("unknown")
            );
        }

        println!("Doctor result: {}", if ok { "OK" } else { "ERROR" });
    }

    if ok {
        Ok(())
    } else {
        Err(SssError::InvalidConfig(
            "Doctor found errors. Check output above.".to_string(),
        ))
    }
}

fn write_test(dir: &std::path::Path) -> bool {
    if !dir.exists() {
        if std::fs::create_dir_all(dir).is_err() {
            return false;
        }
    }
    let path = dir.join(".sss_write_test");
    let result = std::fs::OpenOptions::new()
        .create(true)
        .write(true)
        .open(&path)
        .and_then(|_| std::fs::remove_file(&path));
    result.is_ok()
}

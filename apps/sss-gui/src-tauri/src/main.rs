#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use serde::Serialize;
use sss_core::config::load_config;
use sss_core::error::SssError;
use sss_core::paths::{resolve_archive_paths, resolve_session_paths};
use sss_core::process::{close_sublime, is_sublime_running, resolve_sublime_exe, start_sublime};
use sss_core::snapshot;
use std::process::Command;
use time::format_description::well_known::Rfc3339;

#[derive(Serialize)]
struct SnapshotView {
    id: String,
    name: Option<String>,
    note: Option<String>,
    created_at: String,
    pinned: bool,
    session_size: u64,
    autosave_size: u64,
    session_exists: bool,
    autosave_exists: bool,
    dir: String,
    created_while_sublime_running: bool,
}

#[derive(Serialize)]
struct StatusView {
    running: bool,
}

#[tauri::command]
fn list_snapshots() -> Result<Vec<SnapshotView>, String> {
    let config = load_config().map_err(to_err)?;
    let archive = resolve_archive_paths(&config).map_err(to_err)?;
    let records = snapshot::list_snapshots(&archive).map_err(to_err)?;
    Ok(records.into_iter().map(to_view).collect())
}

#[tauri::command]
fn get_status() -> Result<StatusView, String> {
    let running = is_sublime_running().map_err(to_err)?;
    Ok(StatusView { running })
}

#[tauri::command]
fn snapshot_now(
    name: Option<String>,
    note: Option<String>,
    reset: bool,
    restart: bool,
) -> Result<(), String> {
    let config = load_config().map_err(to_err)?;
    let session = resolve_session_paths(&config).map_err(to_err)?;
    let archive = resolve_archive_paths(&config).map_err(to_err)?;

    if (reset || restart) && is_sublime_running().map_err(to_err)? {
        close_sublime(5000, false).map_err(to_err)?;
    }

    let created_while_running = is_sublime_running().map_err(to_err)?;
    snapshot::create_snapshot(
        &session,
        &archive,
        name,
        note,
        created_while_running,
    )
    .map_err(to_err)?;

    if reset {
        if is_sublime_running().map_err(to_err)? {
            return Err(SssError::SublimeRunning.to_string());
        }
        snapshot::reset_session(&session).map_err(to_err)?;
    }

    if restart {
        let exe = resolve_sublime_exe(&config).map_err(to_err)?;
        start_sublime(&exe).map_err(to_err)?;
    }

    Ok(())
}

#[tauri::command]
fn restore_snapshot_cmd(
    snapshot_id_or_name: String,
    restart: bool,
    force: bool,
    timeout_ms: Option<u64>,
) -> Result<(), String> {
    let config = load_config().map_err(to_err)?;
    let session = resolve_session_paths(&config).map_err(to_err)?;
    let archive = resolve_archive_paths(&config).map_err(to_err)?;
    let timeout = timeout_ms.unwrap_or(5000);

    if is_sublime_running().map_err(to_err)? {
        close_sublime(timeout, force).map_err(to_err)?;
    }

    let pre_note = format!("auto backup before restore: {}", snapshot_id_or_name);
    let created_running = is_sublime_running().map_err(to_err)?;
    snapshot::create_snapshot(
        &session,
        &archive,
        Some("pre_restore".to_string()),
        Some(pre_note),
        created_running,
    )
    .map_err(to_err)?;

    let record = resolve_snapshot(&archive, &snapshot_id_or_name).map_err(to_err)?;
    snapshot::restore_snapshot(&session, &record.dir).map_err(to_err)?;

    if restart {
        let exe = resolve_sublime_exe(&config).map_err(to_err)?;
        start_sublime(&exe).map_err(to_err)?;
    }

    Ok(())
}

#[tauri::command]
fn reset_cmd(restart: bool, force: bool, timeout_ms: Option<u64>) -> Result<(), String> {
    let config = load_config().map_err(to_err)?;
    let session = resolve_session_paths(&config).map_err(to_err)?;
    let archive = resolve_archive_paths(&config).map_err(to_err)?;
    let timeout = timeout_ms.unwrap_or(5000);

    if is_sublime_running().map_err(to_err)? {
        close_sublime(timeout, force).map_err(to_err)?;
    }

    let created_running = is_sublime_running().map_err(to_err)?;
    snapshot::create_snapshot(
        &session,
        &archive,
        Some("pre_restore".to_string()),
        Some("auto backup before reset".to_string()),
        created_running,
    )
    .map_err(to_err)?;

    snapshot::reset_session(&session).map_err(to_err)?;

    if restart {
        let exe = resolve_sublime_exe(&config).map_err(to_err)?;
        start_sublime(&exe).map_err(to_err)?;
    }

    Ok(())
}

#[tauri::command]
fn close_cmd(force: bool, timeout_ms: Option<u64>) -> Result<(), String> {
    let timeout = timeout_ms.unwrap_or(5000);
    close_sublime(timeout, force).map_err(to_err)?;
    Ok(())
}

#[tauri::command]
fn open_snapshot_dir(snapshot_id_or_name: String) -> Result<(), String> {
    let config = load_config().map_err(to_err)?;
    let archive = resolve_archive_paths(&config).map_err(to_err)?;
    let record = resolve_snapshot(&archive, &snapshot_id_or_name).map_err(to_err)?;
    Command::new("explorer")
        .arg(&record.dir)
        .spawn()
        .map_err(to_err)?;
    Ok(())
}

#[tauri::command]
fn update_pin(snapshot_id_or_name: String, pinned: bool) -> Result<(), String> {
    let config = load_config().map_err(to_err)?;
    let archive = resolve_archive_paths(&config).map_err(to_err)?;
    let mut record = resolve_snapshot(&archive, &snapshot_id_or_name).map_err(to_err)?;
    record.meta.pinned = pinned;
    snapshot::write_meta(&record.dir, &record.meta).map_err(to_err)?;
    Ok(())
}

#[tauri::command]
fn update_name(snapshot_id_or_name: String, name: String) -> Result<(), String> {
    let config = load_config().map_err(to_err)?;
    let archive = resolve_archive_paths(&config).map_err(to_err)?;
    let mut record = resolve_snapshot(&archive, &snapshot_id_or_name).map_err(to_err)?;
    record.meta.name = Some(name);
    snapshot::write_meta(&record.dir, &record.meta).map_err(to_err)?;
    Ok(())
}

#[tauri::command]
fn update_note(snapshot_id_or_name: String, note: String) -> Result<(), String> {
    let config = load_config().map_err(to_err)?;
    let archive = resolve_archive_paths(&config).map_err(to_err)?;
    let mut record = resolve_snapshot(&archive, &snapshot_id_or_name).map_err(to_err)?;
    record.meta.note = Some(note);
    snapshot::write_meta(&record.dir, &record.meta).map_err(to_err)?;
    Ok(())
}

#[tauri::command]
fn delete_snapshot(snapshot_id_or_name: String, force: bool) -> Result<(), String> {
    let config = load_config().map_err(to_err)?;
    let archive = resolve_archive_paths(&config).map_err(to_err)?;
    let record = resolve_snapshot(&archive, &snapshot_id_or_name).map_err(to_err)?;
    if record.meta.pinned && !force {
        return Err("Snapshot is pinned. Use force to delete.".to_string());
    }
    std::fs::remove_dir_all(&record.dir).map_err(to_err)?;
    Ok(())
}

fn resolve_snapshot(
    archive: &sss_core::paths::ArchivePaths,
    id_or_name: &str,
) -> Result<snapshot::SnapshotRecord, SssError> {
    if id_or_name.eq_ignore_ascii_case("latest") {
        let mut records = snapshot::list_snapshots(archive)?;
        if records.is_empty() {
            return Err(SssError::SnapshotNotFound("latest".to_string()));
        }
        return Ok(records.remove(0));
    }
    snapshot::find_snapshot(archive, id_or_name)
}

fn to_view(record: snapshot::SnapshotRecord) -> SnapshotView {
    let created_at = record
        .meta
        .created_at
        .format(&Rfc3339)
        .unwrap_or_else(|_| record.meta.created_at.to_string());
    SnapshotView {
        id: record.meta.id,
        name: record.meta.name,
        note: record.meta.note,
        created_at,
        pinned: record.meta.pinned,
        session_size: record.meta.files.session_size,
        autosave_size: record.meta.files.autosave_size,
        session_exists: record.meta.files.session_exists,
        autosave_exists: record.meta.files.autosave_exists,
        dir: record.dir.display().to_string(),
        created_while_sublime_running: record.meta.created_while_sublime_running,
    }
}

fn to_err<E: std::fmt::Display>(err: E) -> String {
    err.to_string()
}

fn main() {
    tauri::Builder::default()
        .invoke_handler(tauri::generate_handler![
            list_snapshots,
            get_status,
            snapshot_now,
            restore_snapshot_cmd,
            reset_cmd,
            close_cmd,
            open_snapshot_dir,
            update_pin,
            update_name,
            update_note,
            delete_snapshot,
        ])
        .run(tauri::generate_context!())
        .expect("error while running tauri application");
}

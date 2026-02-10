use crate::error::{Result, SssError};
use crate::paths::{ensure_dir, ArchivePaths, SessionPaths};
use crate::APP_VERSION;
use serde::{Deserialize, Serialize};
use std::fs;
use std::path::{Path, PathBuf};
use time::{format_description, OffsetDateTime, UtcOffset};
use uuid::Uuid;
use tracing::warn;

const META_FILE: &str = "meta.json";

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct SnapshotMeta {
    pub id: String,
    pub name: Option<String>,
    pub note: Option<String>,
    pub created_at: OffsetDateTime,
    pub sublime_paths_detected: SublimePaths,
    pub files: SnapshotFiles,
    pub pinned: bool,
    pub created_while_sublime_running: bool,
    pub app_version: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct SublimePaths {
    pub session_dir: String,
}

#[derive(Debug, Clone, Serialize, Deserialize, Default)]
pub struct SnapshotFiles {
    pub session_size: u64,
    pub autosave_size: u64,
    #[serde(default)]
    pub session_exists: bool,
    #[serde(default)]
    pub autosave_exists: bool,
}

#[derive(Debug, Clone)]
pub struct SnapshotRecord {
    pub dir: PathBuf,
    pub meta: SnapshotMeta,
}

impl SnapshotMeta {
    pub fn new(
        name: Option<String>,
        note: Option<String>,
        created_at: OffsetDateTime,
        sublime_paths_detected: SublimePaths,
        files: SnapshotFiles,
        created_while_sublime_running: bool,
    ) -> Self {
        let id = format!("{}", Uuid::new_v4());
        Self {
            id,
            name,
            note,
            created_at,
            sublime_paths_detected,
            files,
            pinned: false,
            created_while_sublime_running,
            app_version: APP_VERSION.to_string(),
        }
    }
}

pub fn create_snapshot(
    session: &SessionPaths,
    archive: &ArchivePaths,
    name: Option<String>,
    note: Option<String>,
    created_while_sublime_running: bool,
) -> Result<SnapshotRecord> {
    ensure_dir(&archive.snapshots_dir)?;

    let now = now_local();
    let timestamp = format_timestamp(now);
    let safe_name = name.as_deref().map(sanitize_name).unwrap_or_default();
    let mut dir_name = if safe_name.is_empty() {
        timestamp.clone()
    } else {
        format!("{}__{}", timestamp, safe_name)
    };

    let mut final_dir = archive.snapshots_dir.join(&dir_name);
    if final_dir.exists() {
        let short_id = Uuid::new_v4().to_string();
        dir_name = format!("{}__{}", dir_name, &short_id[..8]);
        final_dir = archive.snapshots_dir.join(&dir_name);
    }

    let tmp_dir = archive
        .snapshots_dir
        .join(format!(".tmp_{}_{}", timestamp, Uuid::new_v4()));
    ensure_dir(&tmp_dir)?;

    let (session_exists, session_size) = copy_optional(&session.session_file, &tmp_dir)?;
    let (autosave_exists, autosave_size) = copy_optional(&session.autosave_file, &tmp_dir)?;

    let files = SnapshotFiles {
        session_size,
        autosave_size,
        session_exists,
        autosave_exists,
    };

    let meta = SnapshotMeta::new(
        name,
        note,
        now,
        SublimePaths {
            session_dir: session.session_dir.display().to_string(),
        },
        files,
        created_while_sublime_running,
    );

    let meta_path = tmp_dir.join(META_FILE);
    let meta_json = serde_json::to_string_pretty(&meta)?;
    fs::write(&meta_path, meta_json)?;

    fs::rename(&tmp_dir, &final_dir)?;

    Ok(SnapshotRecord {
        dir: final_dir,
        meta,
    })
}

pub fn list_snapshots(archive: &ArchivePaths) -> Result<Vec<SnapshotRecord>> {
    if !archive.snapshots_dir.exists() {
        return Ok(Vec::new());
    }

    let mut records = Vec::new();
    for entry in fs::read_dir(&archive.snapshots_dir)? {
        let entry = entry?;
        let path = entry.path();
        if !path.is_dir() {
            continue;
        }
        let meta_path = path.join(META_FILE);
        if !meta_path.exists() {
            continue;
        }
        let data = match fs::read_to_string(&meta_path) {
            Ok(data) => data,
            Err(err) => {
                warn!("Failed to read meta.json: {}", err);
                continue;
            }
        };
        let meta: SnapshotMeta = match serde_json::from_str(&data) {
            Ok(meta) => meta,
            Err(err) => {
                warn!("Failed to parse meta.json: {}", err);
                continue;
            }
        };
        records.push(SnapshotRecord { dir: path, meta });
    }

    records.sort_by(|a, b| b.meta.created_at.cmp(&a.meta.created_at));
    Ok(records)
}

pub fn find_snapshot(archive: &ArchivePaths, id_or_name: &str) -> Result<SnapshotRecord> {
    let candidates = list_snapshots(archive)?;
    let mut matched = Vec::new();

    for record in candidates {
        let dir_name = record
            .dir
            .file_name()
            .and_then(|s| s.to_str())
            .unwrap_or("");

        if record.meta.id == id_or_name
            || dir_name.eq_ignore_ascii_case(id_or_name)
            || record
                .meta
                .name
                .as_deref()
                .map(|n| n.eq_ignore_ascii_case(id_or_name))
                .unwrap_or(false)
        {
            matched.push(record);
        }
    }

    if matched.is_empty() {
        return Err(SssError::SnapshotNotFound(id_or_name.to_string()));
    }
    if matched.len() > 1 {
        return Err(SssError::SnapshotAmbiguous(id_or_name.to_string()));
    }

    Ok(matched.remove(0))
}

pub fn restore_snapshot(session: &SessionPaths, snapshot_dir: &Path) -> Result<()> {
    let snapshot_session = snapshot_dir.join("Session.sublime_session");
    let snapshot_autosave = snapshot_dir.join("Auto Save Session.sublime_session");

    replace_or_remove(&snapshot_session, &session.session_file)?;
    replace_or_remove(&snapshot_autosave, &session.autosave_file)?;

    Ok(())
}

pub fn reset_session(session: &SessionPaths) -> Result<()> {
    remove_if_exists(&session.session_file)?;
    remove_if_exists(&session.autosave_file)?;
    Ok(())
}

pub fn write_meta(snapshot_dir: &Path, meta: &SnapshotMeta) -> Result<()> {
    let meta_path = snapshot_dir.join(META_FILE);
    let meta_json = serde_json::to_string_pretty(meta)?;
    fs::write(meta_path, meta_json)?;
    Ok(())
}

fn copy_optional(src: &Path, dest_dir: &Path) -> Result<(bool, u64)> {
    if !src.exists() {
        return Ok((false, 0));
    }
    let filename = src
        .file_name()
        .and_then(|s| s.to_str())
        .ok_or_else(|| SssError::InvalidConfig("Invalid session file name".to_string()))?;
    let dest = dest_dir.join(filename);
    let size = fs::metadata(src)?.len();
    let copied = fs::copy(src, &dest)?;
    if copied != size {
        return Err(SssError::InvalidConfig(format!(
            "Copy size mismatch for {}",
            src.display()
        )));
    }
    Ok((true, size))
}

fn replace_or_remove(src: &Path, dest: &Path) -> Result<()> {
    if src.exists() {
        let tmp = dest.with_extension("tmp");
        if tmp.exists() {
            fs::remove_file(&tmp)?;
        }
        let size = fs::metadata(src)?.len();
        let copied = fs::copy(src, &tmp)?;
        if copied != size {
            return Err(SssError::InvalidConfig(format!(
                "Copy size mismatch for {}",
                src.display()
            )));
        }
        if dest.exists() {
            fs::remove_file(dest)?;
        }
        fs::rename(&tmp, dest)?;
    } else {
        remove_if_exists(dest)?;
    }
    Ok(())
}

fn remove_if_exists(path: &Path) -> Result<()> {
    if path.exists() {
        fs::remove_file(path)?;
    }
    Ok(())
}

fn now_local() -> OffsetDateTime {
    let now = OffsetDateTime::now_utc();
    match UtcOffset::current_local_offset() {
        Ok(offset) => now.to_offset(offset),
        Err(_) => now,
    }
}

fn format_timestamp(time: OffsetDateTime) -> String {
    let format = format_description::parse("[year]-[month]-[day]_[hour][minute][second]")
        .expect("valid time format");
    time.format(&format).unwrap_or_else(|_| "unknown".to_string())
}

fn sanitize_name(name: &str) -> String {
    let mut out = String::new();
    for ch in name.chars() {
        if ch.is_ascii_alphanumeric() || ch == '-' || ch == '_' {
            out.push(ch);
        } else if ch.is_whitespace() {
            out.push('_');
        } else {
            out.push('_');
        }
    }
    out.trim_matches('_').to_string()
}

use crate::config::Config;
use crate::error::{Result, SssError};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone)]
pub struct SessionPaths {
    pub session_dir: PathBuf,
    pub session_file: PathBuf,
    pub autosave_file: PathBuf,
}

#[derive(Debug, Clone)]
pub struct ArchivePaths {
    pub archive_root: PathBuf,
    pub snapshots_dir: PathBuf,
}

pub fn logs_dir() -> Result<PathBuf> {
    let local_appdata = std::env::var("LOCALAPPDATA")
        .map_err(|_| SssError::MissingEnv("LOCALAPPDATA".to_string()))?;
    Ok(PathBuf::from(local_appdata)
        .join("SublimeSessionSwitcher")
        .join("logs"))
}

pub fn resolve_archive_paths(config: &Config) -> Result<ArchivePaths> {
    let archive_root = match &config.archive_dir {
        Some(path) => PathBuf::from(path),
        None => default_archive_root()?,
    };
    Ok(ArchivePaths {
        archive_root: archive_root.clone(),
        snapshots_dir: archive_root.join("snapshots"),
    })
}

pub fn resolve_session_paths(config: &Config) -> Result<SessionPaths> {
    let session_dir = match &config.session_dir {
        Some(path) => PathBuf::from(path),
        None => detect_session_dir()?,
    };
    if !session_dir.exists() {
        return Err(SssError::SessionDirNotFound(format!(
            "{}",
            session_dir.display()
        )));
    }
    Ok(SessionPaths {
        session_dir: session_dir.clone(),
        session_file: session_dir.join("Session.sublime_session"),
        autosave_file: session_dir.join("Auto Save Session.sublime_session"),
    })
}

pub fn detect_session_dir() -> Result<PathBuf> {
    let appdata = std::env::var("APPDATA")
        .map_err(|_| SssError::MissingEnv("APPDATA".to_string()))?;
    let candidates = [
        PathBuf::from(&appdata).join("Sublime Text").join("Local"),
        PathBuf::from(&appdata)
            .join("Sublime Text 3")
            .join("Local"),
    ];

    let mut existing = Vec::new();
    for candidate in candidates {
        if candidate.exists() {
            existing.push(candidate);
        }
    }

    if existing.is_empty() {
        return Err(SssError::SessionDirNotFound(
            "No Sublime session directory found under %APPDATA%".to_string(),
        ));
    }

    for candidate in &existing {
        let session_file = candidate.join("Session.sublime_session");
        let autosave_file = candidate.join("Auto Save Session.sublime_session");
        if session_file.exists() || autosave_file.exists() {
            return Ok(candidate.clone());
        }
    }

    Ok(existing.remove(0))
}

fn default_archive_root() -> Result<PathBuf> {
    let userprofile = std::env::var("USERPROFILE")
        .map_err(|_| SssError::MissingEnv("USERPROFILE".to_string()))?;
    Ok(PathBuf::from(userprofile)
        .join("Documents")
        .join("SublimeSessionArchive"))
}

pub fn ensure_dir(path: &Path) -> Result<()> {
    if !path.exists() {
        std::fs::create_dir_all(path)?;
    }
    Ok(())
}

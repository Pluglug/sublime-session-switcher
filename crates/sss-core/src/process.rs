use crate::config::Config;
use crate::error::{Result, SssError};
use std::path::{Path, PathBuf};
use std::process::Command;
use std::thread;
use std::time::{Duration, Instant};
use tracing::{info, warn};

#[derive(Debug, Clone)]
pub struct CloseResult {
    pub already_closed: bool,
    pub forced: bool,
}

pub fn is_sublime_running() -> Result<bool> {
    let output = Command::new("tasklist")
        .args(["/FI", "IMAGENAME eq sublime_text.exe"])
        .output()?;
    let stdout = String::from_utf8_lossy(&output.stdout);
    Ok(stdout.to_ascii_lowercase().contains("sublime_text.exe"))
}

pub fn close_sublime(timeout_ms: u64, force: bool) -> Result<CloseResult> {
    if !is_sublime_running()? {
        return Ok(CloseResult {
            already_closed: true,
            forced: false,
        });
    }

    info!("Attempting graceful close for Sublime");
    let _ = Command::new("taskkill")
        .args(["/IM", "sublime_text.exe"])
        .output()?;

    let start = Instant::now();
    while start.elapsed() < Duration::from_millis(timeout_ms) {
        if !is_sublime_running()? {
            info!(
                "Graceful close succeeded in {}ms",
                start.elapsed().as_millis()
            );
            return Ok(CloseResult {
                already_closed: false,
                forced: false,
            });
        }
        thread::sleep(Duration::from_millis(200));
    }

    warn!(
        "Graceful close timed out after {}ms",
        start.elapsed().as_millis()
    );
    if !force {
        return Err(SssError::SublimeRunning);
    }

    info!("Forcing Sublime close");
    let force_start = Instant::now();
    let _ = Command::new("taskkill")
        .args(["/F", "/IM", "sublime_text.exe"])
        .output()?;

    thread::sleep(Duration::from_millis(500));
    if is_sublime_running()? {
        warn!(
            "Forced close failed after {}ms",
            force_start.elapsed().as_millis()
        );
        return Err(SssError::SublimeRunning);
    }

    info!(
        "Forced close succeeded in {}ms",
        force_start.elapsed().as_millis()
    );
    Ok(CloseResult {
        already_closed: false,
        forced: true,
    })
}

pub fn resolve_sublime_exe(config: &Config) -> Result<PathBuf> {
    if let Some(path) = &config.sublime_exe_path {
        let candidate = PathBuf::from(path);
        if candidate.exists() {
            return Ok(candidate);
        }
    }

    let mut candidates = Vec::new();
    if let Ok(program_files) = std::env::var("ProgramFiles") {
        candidates.push(PathBuf::from(&program_files)
            .join("Sublime Text")
            .join("sublime_text.exe"));
        candidates.push(PathBuf::from(&program_files)
            .join("Sublime Text 3")
            .join("sublime_text.exe"));
    }
    if let Ok(program_files_x86) = std::env::var("ProgramFiles(x86)") {
        candidates.push(PathBuf::from(&program_files_x86)
            .join("Sublime Text")
            .join("sublime_text.exe"));
        candidates.push(PathBuf::from(&program_files_x86)
            .join("Sublime Text 3")
            .join("sublime_text.exe"));
    }

    for candidate in candidates {
        if candidate.exists() {
            return Ok(candidate);
        }
    }

    if let Ok(output) = Command::new("where").arg("sublime_text.exe").output() {
        if output.status.success() {
            let stdout = String::from_utf8_lossy(&output.stdout);
            if let Some(first) = stdout.lines().next() {
                let candidate = PathBuf::from(first.trim());
                if candidate.exists() {
                    return Ok(candidate);
                }
            }
        }
    }

    Err(SssError::SublimeExeNotFound)
}

pub fn start_sublime(exe_path: &Path) -> Result<()> {
    info!("Starting Sublime: {}", exe_path.display());
    Command::new(exe_path).spawn()?;
    Ok(())
}

//! Automatic backups in `Documents\Chia KPI\Sao luu tu dong`: one when the app connects and one
//! when it closes, the newest 30 kept. They live outside the app's own folders, so updating,
//! reinstalling or uninstalling the app never removes them, and an empty built-in database (new
//! install, or app data deleted by the uninstaller) is filled again from the newest one.

use kpi_db as db;
use std::path::{Path, PathBuf};
use tauri::{AppHandle, Manager};

const KEEP: usize = 30;

pub fn dir(app: &AppHandle) -> Result<PathBuf, String> {
    let p = app.path();
    let docs = p
        .document_dir()
        .or_else(|_| p.home_dir().map(|h| h.join("Documents")))
        .map_err(|e| e.to_string())?;
    Ok(docs.join("Chia KPI").join("Sao luu tu dong"))
}

/// Backup files, oldest first (names sort by time).
fn files(dir: &Path) -> Vec<PathBuf> {
    let mut v: Vec<PathBuf> = std::fs::read_dir(dir)
        .into_iter()
        .flatten()
        .flatten()
        .map(|e| e.path())
        .filter(|p| {
            p.file_name()
                .and_then(|n| n.to_str())
                .is_some_and(|n| n.starts_with("chia-kpi-") && n.ends_with(".json"))
        })
        .collect();
    v.sort();
    v
}

/// The data part of a backup, to skip writing a copy identical to the last one.
fn tables(content: &str) -> &str {
    content.split_once("\"tables\"").map_or(content, |(_, t)| t)
}

/// Writes a backup unless nothing changed since the newest one; returns its path.
pub async fn write(app: &AppHandle, pool: &db::Pool) -> Result<PathBuf, String> {
    let dir = dir(app)?;
    std::fs::create_dir_all(&dir).map_err(|e| e.to_string())?;
    let content = db::backup(pool).await.map_err(|e| e.to_string())?;
    let mut old = files(&dir);
    if let Some(last) = old.last() {
        if std::fs::read_to_string(last).is_ok_and(|c| tables(&c) == tables(&content)) {
            return Ok(last.clone());
        }
    }
    let path = dir.join(format!("chia-kpi-{}.json", chrono::Local::now().format("%Y-%m-%d_%H%M%S")));
    std::fs::write(&path, content).map_err(|e| e.to_string())?;
    old.push(path.clone());
    for p in &old[..old.len().saturating_sub(KEEP)] {
        std::fs::remove_file(p).ok();
    }
    Ok(path)
}

/// At start: refill an empty built-in database from the newest backup, then back up.
pub async fn on_start(app: &AppHandle, pool: &db::Pool, built_in: bool) {
    let empty = sqlx::query_scalar::<_, bool>("select not exists (select 1 from stores)")
        .fetch_one(pool)
        .await
        .unwrap_or(false);
    if built_in && empty {
        if let Some(last) = dir(app).ok().and_then(|d| files(&d).pop()) {
            let res = match std::fs::read_to_string(&last) {
                Ok(c) => db::restore(pool, &c).await.map_err(|e| e.to_string()),
                Err(e) => Err(e.to_string()),
            };
            match res {
                Ok(()) => log::warn!("empty database restored from {}", last.display()),
                Err(e) => log::error!("restoring {}: {e}", last.display()),
            }
        }
    }
    match write(app, pool).await {
        Ok(p) => log::info!("automatic backup: {}", p.display()),
        Err(e) => log::error!("automatic backup failed: {e}"),
    }
}

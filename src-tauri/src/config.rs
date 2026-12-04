//! Local configuration: `config.json` in the app's config folder (%APPDATA%\vn.icool.chiakpi on Windows).

use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};

#[derive(Debug, Clone, Default, Serialize, Deserialize)]
pub struct AppConfig {
    /// postgres://user:password@host:5432/database
    pub database_url: String,
    /// Columns of `Taget ngay` picked by hand (field → header text), reused for later files.
    #[serde(default)]
    pub daily_columns: kpi_excel::ColumnAliases,
}

pub fn path(dir: &Path) -> PathBuf {
    dir.join("config.json")
}

pub fn load(dir: &Path) -> AppConfig {
    std::fs::read_to_string(path(dir))
        .ok()
        .and_then(|s| serde_json::from_str(&s).ok())
        .unwrap_or_default()
}

pub fn save(dir: &Path, c: &AppConfig) -> std::io::Result<()> {
    std::fs::create_dir_all(dir)?;
    std::fs::write(path(dir), serde_json::to_string_pretty(c).expect("config serializes"))
}

#[cfg(test)]
mod tests {
    #[test]
    fn round_trip_and_missing_file() {
        let dir = std::env::temp_dir().join(format!("kpi-app-cfg-{}", std::process::id()));
        assert_eq!(super::load(&dir).database_url, "");
        let c = super::AppConfig {
            database_url: "postgres://a:b@localhost/kpi".into(),
            ..Default::default()
        };
        super::save(&dir, &c).unwrap();
        assert_eq!(super::load(&dir).database_url, c.database_url);
        std::fs::remove_dir_all(dir).ok();
    }
}

//! Built-in PostgreSQL server, used when no external `database_url` is configured.
//!
//! Release builds bundle the PostgreSQL binaries (feature `bundled-postgres`); the first start
//! extracts them to `<app local data>\postgresql` and creates the cluster in `pgdata`. The server
//! listens on localhost only, on a free port picked at each start, with a random password kept in
//! `pgpass`. It is stopped when the app exits.

use postgresql_embedded::{PostgreSQL, SettingsBuilder};
use std::path::Path;
use std::time::Duration;

pub const DATABASE: &str = "kpi";

/// Starts (installing and initialising on first run) and returns the server with the URL of
/// the `kpi` database.
pub async fn start(dir: &Path) -> Result<(PostgreSQL, String), String> {
    let err = |e: postgresql_embedded::Error| format!("Không khởi động được CSDL tích hợp: {e}");
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let pwfile = dir.join("pgpass");
    // a free localhost port; binding 127.0.0.1 (not 0.0.0.0) avoids a Windows firewall prompt
    let port = std::net::TcpListener::bind(("127.0.0.1", 0))
        .and_then(|l| l.local_addr())
        .map_err(|e| e.to_string())?
        .port();
    let mut b = SettingsBuilder::new()
        .installation_dir(dir.join("postgresql"))
        .data_dir(dir.join("pgdata"))
        .password_file(&pwfile)
        .host("localhost")
        .port(port)
        .temporary(false)
        .timeout(Some(Duration::from_secs(60)))
        .config("listen_addresses", "localhost");
    // the cluster keeps the password written at initdb time
    if let Some(p) = std::fs::read_to_string(&pwfile)
        .ok()
        .map(|s| s.trim().to_string())
        .filter(|s| !s.is_empty())
    {
        b = b.password(p);
    }
    let mut pg = PostgreSQL::new(b.build());
    pg.setup().await.map_err(err)?;
    if pg.start().await.is_err() {
        // left running by a crash: stop it and start again
        pg.stop().await.ok();
        pg.start().await.map_err(err)?;
    }
    if !pg.database_exists(DATABASE).await.map_err(err)? {
        pg.create_database(DATABASE).await.map_err(err)?;
    }
    let url = pg.settings().url(DATABASE);
    Ok((pg, url))
}

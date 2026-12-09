//! Chia KPI desktop app: Tauri 2 shell over kpi-engine (calculations), kpi-db (PostgreSQL) and
//! kpi-excel (import/export). The React UI only displays what these commands return.

mod autobackup;
mod commands;
mod config;
mod embedded;
mod views;

use commands::AppState;
use tauri::{Manager, RunEvent};

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(
            // %LOCALAPPDATA%\vn.icool.chiakpi\logs\Chia KPI.log, rotated at 5 MB
            tauri_plugin_log::Builder::new()
                .level(log::LevelFilter::Info)
                .level_for("tracing", log::LevelFilter::Warn)
                .level_for("postgresql_embedded", log::LevelFilter::Warn)
                .level_for("sqlx", log::LevelFilter::Warn)
                .max_file_size(5_000_000)
                .rotation_strategy(tauri_plugin_log::RotationStrategy::KeepSome(5))
                .build(),
        )
        .plugin(tauri_plugin_dialog::init())
        .manage(AppState::default())
        .setup(|app| {
            log::info!("Chia KPI {} started", app.package_info().version);
            std::panic::set_hook(Box::new(|p| log::error!("panic: {p}")));
            // connect with the saved settings (built-in database when none); commands wait for it
            let handle = app.handle().clone();
            let guard = handle
                .state::<AppState>()
                .pool
                .clone()
                .try_write_owned()
                .expect("pool free at start");
            tauri::async_runtime::spawn(async move {
                let mut guard = guard;
                let url = match handle.path().app_config_dir() {
                    Ok(dir) => config::load(&dir).database_url,
                    Err(_) => String::new(),
                };
                let pool = commands::open(&handle, &handle.state::<AppState>(), &url).await.ok();
                if let Some(p) = &pool {
                    autobackup::on_start(&handle, p, url.is_empty()).await;
                }
                *guard = pool;
            });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::get_settings,
            commands::save_settings,
            commands::list_stores,
            commands::create_store,
            commands::update_store,
            commands::list_roles,
            commands::create_role,
            commands::list_employees,
            commands::save_employee,
            commands::set_employee_active,
            commands::swap_code_sale,
            commands::list_periods,
            commands::create_period,
            commands::copy_period_setup,
            commands::list_transfers,
            commands::add_transfer,
            commands::delete_transfer,
            commands::list_moves,
            commands::add_move,
            commands::delete_move,
            commands::delete_store,
            commands::delete_period,
            commands::delete_employee,
            commands::delete_role,
            commands::delete_calculation,
            commands::get_actuals,
            commands::set_actual,
            commands::preview_month_results,
            commands::import_month_results,
            commands::get_period,
            commands::preview_allocation,
            commands::save_period_setup,
            commands::preview_workbook,
            commands::import_workbook,
            commands::preview_daily_targets,
            commands::import_daily_targets,
            commands::set_daily_column,
            commands::generate_kpis,
            commands::approve_calculation,
            commands::load_kpis,
            commands::export_excel,
            commands::backup_db,
            commands::restore_db,
        ])
        .build(tauri::generate_context!())
        .expect("error while building Chia KPI")
        .run(|handle, event| {
            if let RunEvent::Exit = event {
                let st = handle.state::<AppState>();
                tauri::async_runtime::block_on(async {
                    // try_read: never wait at exit for a connection still being made
                    if let Some(pool) = st.pool.try_read().ok().and_then(|g| g.clone()) {
                        match autobackup::write(handle, &pool).await {
                            Ok(p) => log::info!("automatic backup: {}", p.display()),
                            Err(e) => log::error!("automatic backup failed: {e}"),
                        }
                    }
                    if let Some(pg) = st.embedded.lock().await.take() {
                        match pg.stop().await {
                            Ok(()) => log::info!("built-in PostgreSQL stopped"),
                            Err(e) => log::error!("stopping built-in PostgreSQL: {e}"),
                        }
                    }
                });
            }
        });
}

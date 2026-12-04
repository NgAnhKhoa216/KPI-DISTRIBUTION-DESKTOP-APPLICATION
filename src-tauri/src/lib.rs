//! Chia KPI desktop app: Tauri 2 shell over kpi-engine (calculations), kpi-db (PostgreSQL) and
//! kpi-excel (import/export). The React UI only displays what these commands return.

mod commands;
mod config;
mod views;

use commands::AppState;
use tauri::Manager;

#[cfg_attr(mobile, tauri::mobile_entry_point)]
pub fn run() {
    tauri::Builder::default()
        .plugin(tauri_plugin_dialog::init())
        .manage(AppState::default())
        .setup(|app| {
            // connect with the saved settings; if it fails the UI opens Cài đặt
            let handle = app.handle().clone();
            tauri::async_runtime::spawn(async move {
                let Ok(dir) = handle.path().app_config_dir() else { return };
                let url = config::load(&dir).database_url;
                if url.is_empty() {
                    return;
                }
                if let Ok(pool) = commands::connect(&url).await {
                    *handle.state::<AppState>().pool.write().await = Some(pool);
                }
            });
            Ok(())
        })
        .invoke_handler(tauri::generate_handler![
            commands::get_settings,
            commands::save_settings,
            commands::list_stores,
            commands::create_store,
            commands::list_roles,
            commands::create_role,
            commands::list_employees,
            commands::save_employee,
            commands::set_employee_active,
            commands::list_periods,
            commands::create_period,
            commands::get_period,
            commands::preview_allocation,
            commands::save_period_setup,
            commands::preview_workbook,
            commands::import_workbook,
            commands::preview_daily_targets,
            commands::import_daily_targets,
            commands::generate_kpis,
            commands::approve_calculation,
            commands::load_kpis,
            commands::export_excel,
        ])
        .run(tauri::generate_context!())
        .expect("error while running Chia KPI");
}

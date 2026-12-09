//! Tauri commands. Thin: each one loads/saves through kpi-db, reads/writes through kpi-excel and
//! leaves every calculation to kpi-engine. Errors reach the UI as Vietnamese text.

use crate::config::{self, AppConfig};
use crate::views::*;
use chrono::{Datelike, NaiveDate};
use kpi_db as db;
use kpi_engine::*;
use postgresql_embedded::PostgreSQL;
use serde::Serialize;
use sqlx::postgres::PgPoolOptions;
use std::path::{Path, PathBuf};
use std::sync::Arc;
use tauri::{AppHandle, Manager, State};
use tokio::sync::{Mutex, RwLock};

#[derive(Default)]
pub struct AppState {
    /// Held for writing while the app connects at start, so commands wait instead of failing.
    pub pool: Arc<RwLock<Option<db::Pool>>>,
    /// The built-in server, when it is the one in use.
    pub embedded: Mutex<Option<PostgreSQL>>,
    /// Why the last connection attempt failed, shown in Cài đặt.
    pub error: Mutex<Option<String>>,
}

type Res<T> = Result<T, String>;

/// Every error shown to the user also goes to the log file.
fn s<E: std::fmt::Display>(e: E) -> String {
    log::error!("{e}");
    e.to_string()
}

async fn pool(st: &State<'_, AppState>) -> Res<db::Pool> {
    st.pool
        .read()
        .await
        .clone()
        .ok_or_else(|| "Chưa kết nối cơ sở dữ liệu. Vào Cài đặt để nhập chuỗi kết nối PostgreSQL.".into())
}

fn config_dir(app: &AppHandle) -> Res<PathBuf> {
    app.path().app_config_dir().map_err(s)
}

/// Connects and runs pending migrations (automatic on start and on save).
pub async fn connect(url: &str) -> Res<db::Pool> {
    let pool = PgPoolOptions::new()
        .max_connections(5)
        .acquire_timeout(std::time::Duration::from_secs(5))
        .connect(url)
        .await
        .map_err(|e| s(format!("Không kết nối được PostgreSQL: {e}")))?;
    db::migrate(&pool)
        .await
        .map_err(|e| s(format!("Lỗi cập nhật cấu trúc CSDL (migration): {e}")))?;
    log::info!("connected to PostgreSQL, migrations up to date");
    Ok(pool)
}

// ---------- settings ----------

#[derive(Serialize)]
pub struct Settings {
    /// Empty = built-in database.
    pub database_url: String,
    pub connected: bool,
    pub error: Option<String>,
    pub data_dir: String,
    pub config_path: String,
    pub log_dir: String,
    /// Automatic backups (Documents\Chia KPI\Sao luu tu dong).
    pub backup_dir: String,
}

#[tauri::command]
pub async fn get_settings(app: AppHandle, st: State<'_, AppState>) -> Res<Settings> {
    let dir = config_dir(&app)?;
    Ok(Settings {
        database_url: config::load(&dir).database_url,
        connected: st.pool.read().await.is_some(),
        error: st.error.lock().await.clone(),
        data_dir: app.path().app_local_data_dir().map_err(s)?.display().to_string(),
        config_path: config::path(&dir).display().to_string(),
        log_dir: app.path().app_log_dir().map_err(s)?.display().to_string(),
        backup_dir: crate::autobackup::dir(&app)?.display().to_string(),
    })
}

/// Connects to `database_url`, or to the built-in server when it is empty (started if needed).
pub async fn open(app: &AppHandle, st: &AppState, database_url: &str) -> Res<db::Pool> {
    let mut embedded = st.embedded.lock().await;
    let url = if database_url.is_empty() {
        match embedded.as_ref() {
            Some(pg) => pg.settings().url(crate::embedded::DATABASE),
            None => {
                let dir = app.path().app_local_data_dir().map_err(s)?;
                let (pg, url) = crate::embedded::start(&dir).await.map_err(s)?;
                log::info!("built-in PostgreSQL started on port {}", pg.settings().port);
                *embedded = Some(pg);
                url
            }
        }
    } else {
        database_url.to_string()
    };
    let res = connect(&url).await;
    *st.error.lock().await = res.as_ref().err().cloned();
    if res.is_ok() && !database_url.is_empty() {
        // switched to an external server: the built-in one is no longer needed
        if let Some(pg) = embedded.take() {
            pg.stop().await.ok();
        }
    }
    res
}

/// Saves only after a successful connection, so a typo never replaces a working setting.
/// An empty URL selects the built-in database.
#[tauri::command]
pub async fn save_settings(app: AppHandle, st: State<'_, AppState>, database_url: String) -> Res<()> {
    let database_url = database_url.trim().to_string();
    let p = open(&app, &st, &database_url).await?;
    let dir = config_dir(&app)?;
    config::save(
        &dir,
        &AppConfig {
            database_url,
            ..config::load(&dir)
        },
    )
    .map_err(s)?;
    if let Some(old) = st.pool.write().await.replace(p) {
        old.close().await;
    }
    Ok(())
}

// ---------- stores, roles, employees ----------

#[tauri::command]
pub async fn list_stores(st: State<'_, AppState>) -> Res<Vec<db::StoreRow>> {
    db::list_stores(&pool(&st).await?).await.map_err(s)
}

#[tauri::command]
pub async fn update_store(st: State<'_, AppState>, store_id: i64, code: String, name: String) -> Res<()> {
    let (code, name) = (code.trim(), name.trim());
    if code.is_empty() || name.is_empty() {
        return Err("Cần mã và tên chi nhánh".into());
    }
    db::update_store(&pool(&st).await?, store_id, code, name).await.map_err(s)
}

#[tauri::command]
pub async fn create_store(st: State<'_, AppState>, code: String, name: String, rooms: f64) -> Res<i64> {
    let (code, name) = (code.trim(), name.trim());
    if code.is_empty() || name.is_empty() || rooms.is_nan() || rooms <= 0.0 {
        return Err("Cần mã, tên chi nhánh và số phòng > 0".into());
    }
    db::create_store(&pool(&st).await?, code, name, rooms).await.map_err(s)
}

#[tauri::command]
pub async fn list_roles(st: State<'_, AppState>) -> Res<Vec<db::RoleRow>> {
    db::list_roles(&pool(&st).await?).await.map_err(s)
}

#[tauri::command]
pub async fn create_role(st: State<'_, AppState>, name: String) -> Res<i64> {
    let name = name.trim().to_uppercase();
    if name.is_empty() {
        return Err("Tên vai trò không được để trống".into());
    }
    db::create_role(&pool(&st).await?, &name).await.map_err(s)
}

#[tauri::command]
pub async fn list_employees(st: State<'_, AppState>, store_id: i64) -> Res<Vec<db::EmployeeRow>> {
    db::list_employees(&pool(&st).await?, store_id).await.map_err(s)
}

#[derive(serde::Deserialize)]
pub struct EmployeeInput {
    pub code: String,
    pub name: String,
    pub sale: String,
    pub role: String,
}

/// Creates (`id` = null) or edits an employee.
#[tauri::command]
pub async fn save_employee(st: State<'_, AppState>, store_id: i64, id: Option<i64>, emp: EmployeeInput) -> Res<i64> {
    let (code, name) = (emp.code.trim().to_string(), emp.name.trim().to_string());
    if code.is_empty() || name.is_empty() {
        return Err("Mã và tên nhân viên là bắt buộc".into());
    }
    let e = Employee {
        code,
        name,
        sale: emp.sale.trim().into(),
        role: emp.role,
        store_code: String::new(),
        store_name: String::new(),
    };
    let p = pool(&st).await?;
    match id {
        Some(id) => db::update_employee(&p, id, &e).await.map(|_| id),
        None => db::create_employee(&p, store_id, &e).await,
    }
    .map_err(|e| {
        let m = e.to_string();
        if m.contains("employees_store_code_uq") {
            "Mã nhân viên đã tồn tại trong cửa hàng".into()
        } else {
            m
        }
    })
}

#[tauri::command]
pub async fn set_employee_active(st: State<'_, AppState>, id: i64, active: bool) -> Res<()> {
    db::set_employee_active(&pool(&st).await?, id, active).await.map_err(s)
}

// ---------- monthly periods, shifts, tree ----------

#[tauri::command]
pub async fn list_periods(st: State<'_, AppState>, store_id: i64) -> Res<Vec<db::PeriodRow>> {
    db::list_periods(&pool(&st).await?, store_id).await.map_err(s)
}

/// New month: B2:B4 inputs; the shift table and tree are copied from the latest earlier month.
#[tauri::command]
pub async fn create_period(st: State<'_, AppState>, store_id: i64, params: MonthlyParams) -> Res<i64> {
    let p = pool(&st).await?;
    let month = params.month.with_day0(0).ok_or("Tháng không hợp lệ")?;
    let params = MonthlyParams { month, ..params };
    let source = db::nearest_period(&p, store_id, month).await.map_err(s)?;
    let id = db::create_period(&p, store_id, &params).await.map_err(|e| {
        let m = e.to_string();
        if m.contains("monthly_kpi_periods_store_id_month_key") {
            "Tháng này đã có kỳ KPI".into()
        } else {
            m
        }
    })?;
    if let Some(from) = source {
        db::copy_setup(&p, from, id).await.map_err(s)?;
    }
    Ok(id)
}

/// Replaces this month's shift table and tree with those of another month of the same store.
#[tauri::command]
pub async fn copy_period_setup(st: State<'_, AppState>, from_period_id: i64, to_period_id: i64) -> Res<()> {
    let p = pool(&st).await?;
    db::copy_setup(&p, from_period_id, to_period_id).await.map_err(s)
}

#[tauri::command]
pub async fn get_period(st: State<'_, AppState>, store_id: i64, period_id: i64) -> Res<PeriodView> {
    let p = pool(&st).await?;
    let row = db::list_periods(&p, store_id)
        .await
        .map_err(s)?
        .into_iter()
        .find(|x| x.id == period_id)
        .ok_or("Không tìm thấy kỳ KPI")?;
    let inp = db::load_inputs(&p, period_id).await.map_err(s)?;
    let imports = db::list_imports(&p, period_id).await.map_err(s)?;
    let calcs = db::list_calculations(&p, period_id).await.map_err(s)?;
    Ok(period_view(row, inp, imports, calcs))
}

/// Engine run on unsaved inputs: "preview the impact" before saving.
#[tauri::command]
pub fn preview_allocation(params: MonthlyParams, shifts: Vec<ShiftConfig>, tree: Tree) -> AllocationView {
    allocation_view(&params, &shifts, &tree)
}

#[tauri::command]
pub async fn save_period_setup(
    st: State<'_, AppState>,
    period_id: i64,
    params: MonthlyParams,
    shifts: Vec<ShiftConfig>,
    tree: Tree,
) -> Res<()> {
    let p = pool(&st).await?;
    db::update_period_params(&p, period_id, &params).await.map_err(s)?;
    db::set_shift_configs(&p, period_id, &shifts).await.map_err(s)?;
    db::set_tree(&p, period_id, &tree).await.map_err(|e| {
        let m = e.to_string();
        if m.contains("employee_shift_assignments_emp_uq") {
            "Một nhân viên chỉ được xếp vào một vị trí trong sơ đồ cây".into()
        } else {
            m
        }
    })
}

// ---------- Excel import ----------

fn columns(app: &AppHandle) -> Res<kpi_excel::ColumnAliases> {
    Ok(config::load(&config_dir(app)?).daily_columns)
}

/// Remembers which column of the user's file holds `field` (None = back to automatic matching).
#[tauri::command]
pub fn set_daily_column(app: AppHandle, field: String, header: Option<String>) -> Res<()> {
    let dir = config_dir(&app)?;
    let mut c = config::load(&dir);
    match header {
        Some(h) => c.daily_columns.insert(field, h),
        None => c.daily_columns.remove(&field),
    };
    config::save(&dir, &c).map_err(s)
}

fn path_str(p: &Path) -> String {
    p.display().to_string()
}

#[tauri::command]
pub async fn preview_workbook(app: AppHandle, path: PathBuf) -> Res<WorkbookPreview> {
    let cols = columns(&app)?;
    let data = tokio::task::spawn_blocking(move || kpi_excel::read_workbook(&path, &cols))
        .await
        .map_err(s)?
        .map_err(s)?;
    let allocation = allocation_view(&data.params, &data.shifts, &data.tree);
    let daily = daily_preview(data.params.month, data.daily.clone());
    Ok(WorkbookPreview { data, allocation, daily })
}

/// Saves the whole month from the workbook (the file itself is only read, never modified).
#[tauri::command]
pub async fn import_workbook(app: AppHandle, st: State<'_, AppState>, path: PathBuf) -> Res<db::MonthImport> {
    let p = pool(&st).await?;
    let file = path_str(&path);
    let cols = columns(&app)?;
    let d = tokio::task::spawn_blocking(move || kpi_excel::read_workbook(&path, &cols))
        .await
        .map_err(s)?
        .map_err(s)?;
    let code = d
        .store_code
        .clone()
        .filter(|c| !c.is_empty())
        .ok_or("Workbook không có mã cửa hàng (sheet KPI target nhân viên ngày)")?;
    let name = d.store_name.clone().unwrap_or_else(|| code.clone());
    db::import_month(&p, &code, &name, &d.employees, &d.params, &d.shifts, &d.tree, &d.daily.days, &file)
        .await
        .map_err(s)
}

#[tauri::command]
pub async fn preview_daily_targets(app: AppHandle, path: PathBuf, month: NaiveDate) -> Res<DailyPreview> {
    let cols = columns(&app)?;
    let f = tokio::task::spawn_blocking(move || kpi_excel::read_daily_targets(&path, &cols))
        .await
        .map_err(s)?
        .map_err(s)?;
    Ok(daily_preview(month, f))
}

#[tauri::command]
pub async fn import_daily_targets(app: AppHandle, st: State<'_, AppState>, period_id: i64, path: PathBuf) -> Res<db::ImportResult> {
    let p = pool(&st).await?;
    let file = path_str(&path);
    let cols = columns(&app)?;
    let f = tokio::task::spawn_blocking(move || kpi_excel::read_daily_targets(&path, &cols))
        .await
        .map_err(s)?
        .map_err(s)?;
    db::import_daily_targets(&p, period_id, &file, &f.days, None).await.map_err(s)
}

// ---------- generation, approval, review ----------

#[derive(Serialize)]
pub struct GenerateResult {
    pub id: i64,
    pub version: i32,
    pub rows: usize,
    pub warnings: Vec<String>,
}

#[tauri::command]
pub async fn generate_kpis(st: State<'_, AppState>, period_id: i64) -> Res<GenerateResult> {
    let c = db::generate(&pool(&st).await?, period_id, None).await.map_err(s)?;
    Ok(GenerateResult {
        id: c.id,
        version: c.version,
        rows: c.rows.len(),
        warnings: c.warnings.iter().map(ToString::to_string).collect(),
    })
}

#[tauri::command]
pub async fn approve_calculation(st: State<'_, AppState>, calc_id: i64, confirm_replace: bool) -> Res<()> {
    db::approve(&pool(&st).await?, calc_id, None, confirm_replace).await.map_err(s)
}

#[tauri::command]
pub async fn load_kpis(st: State<'_, AppState>, calc_id: i64) -> Res<Vec<DailyEmployeeKpi>> {
    db::load_kpis(&pool(&st).await?, calc_id).await.map_err(s)
}

// ---------- Excel export ----------

#[derive(serde::Deserialize, Clone, Copy)]
#[serde(rename_all = "snake_case")]
pub enum ExportKind {
    /// `KPI target nhân viên ngày` import template, all employees.
    Template,
    /// Same template, one employee.
    Employee,
    /// Month totals per employee.
    Summary,
}

#[tauri::command]
pub async fn export_excel(
    st: State<'_, AppState>,
    calc_id: i64,
    kind: ExportKind,
    employee_code: Option<String>,
    path: PathBuf,
) -> Res<usize> {
    let p = pool(&st).await?;
    let path = if path.extension().is_some_and(|e| e.eq_ignore_ascii_case("xlsx")) {
        path
    } else {
        path.with_extension("xlsx")
    };
    if db::is_imported_file(&p, &path_str(&path)).await.map_err(s)? {
        return Err("Không được ghi đè file Excel gốc đã import. Hãy chọn tên file khác.".into());
    }
    let (_, month, store) = db::calculation_period(&p, calc_id).await.map_err(s)?;
    let mut rows = db::load_kpis(&p, calc_id).await.map_err(s)?;
    if let ExportKind::Employee = kind {
        let code = employee_code.ok_or("Chưa chọn nhân viên")?.to_lowercase();
        rows.retain(|r| r.employee_code.to_lowercase() == code);
    }
    let n = rows.len();
    tokio::task::spawn_blocking(move || match kind {
        ExportKind::Summary => kpi_excel::write_monthly_summary(&path, &store, month, &rows),
        _ => kpi_excel::write_kpi_template(&path, &store, month, &rows),
    })
    .await
    .map_err(s)?
    .map_err(s)?;
    Ok(n)
}

// ---------- backup / restore ----------

/// Writes the whole database to one JSON file.
#[tauri::command]
pub async fn backup_db(st: State<'_, AppState>, path: PathBuf) -> Res<()> {
    let content = db::backup(&pool(&st).await?).await.map_err(s)?;
    std::fs::write(&path, content).map_err(|e| s(format!("Không ghi được file sao lưu: {e}")))?;
    log::info!("backup written to {}", path.display());
    Ok(())
}

/// Replaces ALL data with a backup file (one transaction; the UI asks for confirmation first).
#[tauri::command]
pub async fn restore_db(st: State<'_, AppState>, path: PathBuf) -> Res<()> {
    let content = std::fs::read_to_string(&path).map_err(|e| s(format!("Không đọc được file sao lưu: {e}")))?;
    db::restore(&pool(&st).await?, &content).await.map_err(s)?;
    log::warn!("database restored from {}", path.display());
    Ok(())
}

#[derive(serde::Serialize)]
pub struct Transfers {
    rows: Vec<db::TransferRow>,
    /// Last day the month's transfers can change (day 15).
    deadline: chrono::NaiveDate,
    locked: bool,
}

fn today() -> chrono::NaiveDate {
    chrono::Local::now().date_naive()
}

#[tauri::command]
pub async fn list_transfers(st: State<'_, AppState>, period_id: i64, month: chrono::NaiveDate) -> Res<Transfers> {
    let rows = db::list_transfers(&pool(&st).await?, period_id).await.map_err(s)?;
    let deadline = kpi_engine::transfer_deadline(month);
    Ok(Transfers {
        rows,
        deadline,
        locked: today() > deadline,
    })
}

#[tauri::command]
pub async fn add_transfer(st: State<'_, AppState>, period_id: i64, transfer: kpi_engine::LeaveTransfer) -> Res<i64> {
    db::add_transfer(&pool(&st).await?, period_id, &transfer, today()).await.map_err(s)
}

#[tauri::command]
pub async fn delete_transfer(st: State<'_, AppState>, id: i64) -> Res<()> {
    db::delete_transfer(&pool(&st).await?, id, today()).await.map_err(s)
}

#[tauri::command]
pub async fn delete_store(st: State<'_, AppState>, store_id: i64) -> Res<()> {
    db::delete_store(&pool(&st).await?, store_id).await.map_err(s)
}

#[tauri::command]
pub async fn delete_period(st: State<'_, AppState>, period_id: i64) -> Res<()> {
    db::delete_period(&pool(&st).await?, period_id).await.map_err(s)
}

#[tauri::command]
pub async fn delete_employee(st: State<'_, AppState>, id: i64) -> Res<()> {
    db::delete_employee(&pool(&st).await?, id).await.map_err(s)
}

#[tauri::command]
pub async fn delete_role(st: State<'_, AppState>, id: i64) -> Res<()> {
    db::delete_role(&pool(&st).await?, id).await.map_err(s)
}

#[tauri::command]
pub async fn delete_calculation(st: State<'_, AppState>, id: i64) -> Res<()> {
    db::delete_calculation(&pool(&st).await?, id).await.map_err(s)
}

#[tauri::command]
pub async fn get_actuals(st: State<'_, AppState>, period_id: i64) -> Res<db::Actuals> {
    db::get_actuals(&pool(&st).await?, period_id).await.map_err(s)
}

#[tauri::command]
pub async fn set_actual(st: State<'_, AppState>, period_id: i64, employee_id: i64, metric: String, value: Option<f64>) -> Res<()> {
    db::set_actual(&pool(&st).await?, period_id, employee_id, &metric, value)
        .await
        .map_err(s)
}

#[derive(Serialize)]
pub struct MonthResultsPreview {
    store: String,
    month: Option<NaiveDate>,
    rows: Vec<MatchedResult>,
}

#[derive(Serialize)]
pub struct MatchedResult {
    #[serde(flatten)]
    row: kpi_excel::MonthResultRow,
    /// Employee of the period's store; `None` = not found, skipped on import.
    employee_id: Option<i64>,
}

async fn month_results(p: &db::Pool, period_id: i64, path: PathBuf) -> Res<MonthResultsPreview> {
    let f = tokio::task::spawn_blocking(move || kpi_excel::read_month_results(&path))
        .await
        .map_err(s)?
        .map_err(s)?;
    let people: Vec<_> = f.rows.iter().map(|r| (r.code.clone(), r.sale.clone())).collect();
    let ids = db::match_employees(p, period_id, &people).await.map_err(s)?;
    let rows = f
        .rows
        .into_iter()
        .zip(ids)
        .map(|(row, employee_id)| MatchedResult { row, employee_id })
        .collect();
    Ok(MonthResultsPreview {
        store: f.store,
        month: f.month,
        rows,
    })
}

/// Reads a month-end result report ("KPI nhân viên theo tháng") and matches its people.
#[tauri::command]
pub async fn preview_month_results(st: State<'_, AppState>, period_id: i64, path: PathBuf) -> Res<MonthResultsPreview> {
    month_results(&pool(&st).await?, period_id, path).await
}

/// Saves the report's actual (TT) values as the month's Thực đạt; returns how many people.
#[tauri::command]
pub async fn import_month_results(st: State<'_, AppState>, period_id: i64, path: PathBuf) -> Res<usize> {
    let p = pool(&st).await?;
    let file = path_str(&path);
    let preview = month_results(&p, period_id, path).await?;
    let rows: Vec<_> = preview
        .rows
        .into_iter()
        .filter_map(|r| Some((r.employee_id?, r.row.values)))
        .collect();
    db::save_actuals(&p, period_id, &rows).await.map_err(s)?;
    log::info!("month-end results: {} people from {file}", rows.len());
    Ok(rows.len())
}

#[tauri::command]
pub async fn list_moves(st: State<'_, AppState>, period_id: i64) -> Res<Vec<db::MoveRow>> {
    db::list_moves(&pool(&st).await?, period_id).await.map_err(s)
}

#[tauri::command]
pub async fn add_move(st: State<'_, AppState>, period_id: i64, moved: kpi_engine::LeaderMove) -> Res<i64> {
    db::add_move(&pool(&st).await?, period_id, &moved).await.map_err(s)
}

#[tauri::command]
pub async fn delete_move(st: State<'_, AppState>, id: i64) -> Res<()> {
    db::delete_move(&pool(&st).await?, id).await.map_err(s)
}

#[tauri::command]
pub async fn swap_code_sale(st: State<'_, AppState>, store_id: i64) -> Res<u64> {
    db::swap_code_sale(&pool(&st).await?, store_id).await.map_err(s)
}

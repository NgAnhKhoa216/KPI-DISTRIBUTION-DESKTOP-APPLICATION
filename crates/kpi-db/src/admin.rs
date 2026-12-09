//! Lookups and edits used by the desktop UI (stores, roles, employees, periods, history).

use crate::{audit, Error, Result};
use chrono::{DateTime, NaiveDate, Utc};
use kpi_engine::{compute_targets, transfer_deadline, Employee, LeaderMove, LeaveTransfer, MonthlyParams};
use serde::Serialize;
use serde_json::json;
use sqlx::{FromRow, PgPool};

#[derive(Debug, Clone, Serialize, FromRow)]
pub struct StoreRow {
    pub id: i64,
    pub code: String,
    pub name: String,
    /// Số phòng of the last month saved (24 until set).
    pub rooms: f64,
}

#[derive(Debug, Clone, Serialize, FromRow)]
pub struct RoleRow {
    pub id: i64,
    pub name: String,
}

#[derive(Debug, Clone, Serialize, FromRow)]
pub struct EmployeeRow {
    pub id: i64,
    pub code: String,
    pub name: String,
    pub sale: String,
    pub role: String,
    pub active: bool,
}

#[derive(Debug, Clone, Serialize, FromRow)]
pub struct PeriodRow {
    pub id: i64,
    pub store_id: i64,
    pub month: NaiveDate,
    pub vong_tua: f64,
    pub tbb: f64,
    pub qua: f64,
    pub rooms: f64,
    pub revenue_target: f64,
    pub monthly_bills: f64,
}

#[derive(Debug, Clone, Serialize, FromRow)]
pub struct ImportRow {
    pub id: i64,
    pub file_name: String,
    pub status: String,
    pub row_count: i32,
    pub warnings: serde_json::Value,
    pub imported_at: DateTime<Utc>,
}

#[derive(Debug, Clone, Serialize, FromRow)]
pub struct CalculationRow {
    pub id: i64,
    pub version: i32,
    pub status: String,
    pub engine_version: String,
    pub warnings: serde_json::Value,
    pub created_at: DateTime<Utc>,
    pub approved_at: Option<DateTime<Utc>>,
    pub row_count: i64,
}

pub async fn list_stores(pool: &PgPool) -> Result<Vec<StoreRow>> {
    Ok(
        sqlx::query_as("select id, code, name, coalesce(rooms, 24) as rooms from stores where active order by name")
            .fetch_all(pool)
            .await?,
    )
}

/// Store by code; created when missing (workbook import).
pub async fn ensure_store(pool: &PgPool, code: &str, name: &str) -> Result<i64> {
    Ok(sqlx::query_scalar(
        "insert into stores (code, name) values ($1, $2)
         on conflict (code) do update set name = stores.name returning id",
    )
    .bind(code)
    .bind(name)
    .fetch_one(pool)
    .await?)
}

pub async fn list_roles(pool: &PgPool) -> Result<Vec<RoleRow>> {
    Ok(sqlx::query_as("select id, name from employee_roles order by id")
        .fetch_all(pool)
        .await?)
}

pub async fn list_employees(pool: &PgPool, store_id: i64) -> Result<Vec<EmployeeRow>> {
    Ok(sqlx::query_as(
        "select e.id, e.code, e.name, e.sale_code as sale, r.name as role, e.active
         from employees e join employee_roles r on r.id = e.role_id
         where e.store_id = $1 order by e.active desc, lower(e.code)",
    )
    .bind(store_id)
    .fetch_all(pool)
    .await?)
}

async fn role_id(pool: &PgPool, name: &str) -> Result<i64> {
    sqlx::query_scalar("select id from employee_roles where name = $1")
        .bind(name)
        .fetch_optional(pool)
        .await?
        .ok_or_else(|| Error::NotFound(format!("vai trò {name}")))
}

/// Swaps Mã NV and Sale of every employee of the store that has a Sale (both columns were typed
/// the other way round). Returns how many employees changed.
pub async fn swap_code_sale(pool: &PgPool, store_id: i64) -> Result<u64> {
    let mut tx = pool.begin().await?;
    let n = sqlx::query(
        "update employees set code = sale_code, sale_code = code, updated_at = now()
         where store_id = $1 and trim(coalesce(sale_code, '')) <> ''",
    )
    .bind(store_id)
    .execute(&mut *tx)
    .await
    .map_err(|e| match &e {
        sqlx::Error::Database(d) if d.is_unique_violation() => {
            Error::Invalid("Đổi chỗ làm trùng mã nhân viên: có Sale trùng Mã NV của người khác".into())
        }
        _ => e.into(),
    })?
    .rows_affected();
    audit(&mut tx, None, "SWAP_CODE_SALE", "stores", store_id, json!({ "employees": n })).await?;
    tx.commit().await?;
    Ok(n)
}

pub async fn update_employee(pool: &PgPool, id: i64, emp: &Employee) -> Result<()> {
    let role = role_id(pool, &emp.role).await?;
    let mut tx = pool.begin().await?;
    let n = sqlx::query("update employees set code = $2, name = $3, sale_code = $4, role_id = $5, updated_at = now() where id = $1")
        .bind(id)
        .bind(&emp.code)
        .bind(&emp.name)
        .bind(&emp.sale)
        .bind(role)
        .execute(&mut *tx)
        .await?;
    if n.rows_affected() == 0 {
        return Err(Error::NotFound(format!("nhân viên #{id}")));
    }
    audit(&mut tx, None, "UPDATE_EMPLOYEE", "employees", id, json!(emp)).await?;
    tx.commit().await?;
    Ok(())
}

pub async fn set_employee_active(pool: &PgPool, id: i64, active: bool) -> Result<()> {
    let mut tx = pool.begin().await?;
    sqlx::query("update employees set active = $2, updated_at = now() where id = $1")
        .bind(id)
        .bind(active)
        .execute(&mut *tx)
        .await?;
    audit(
        &mut tx,
        None,
        if active { "ACTIVATE_EMPLOYEE" } else { "DEACTIVATE_EMPLOYEE" },
        "employees",
        id,
        json!({}),
    )
    .await?;
    tx.commit().await?;
    Ok(())
}

/// Insert or update by code (case-insensitive), used by the workbook import. Reactivates.
pub async fn upsert_employee(pool: &PgPool, store_id: i64, emp: &Employee) -> Result<i64> {
    let role = role_id(pool, &emp.role).await?;
    Ok(sqlx::query_scalar(
        "insert into employees (store_id, code, name, sale_code, role_id) values ($1, $2, $3, $4, $5)
         on conflict (store_id, lower(code)) do update
         set name = excluded.name, sale_code = excluded.sale_code, role_id = excluded.role_id, active = true, updated_at = now()
         returning id",
    )
    .bind(store_id)
    .bind(&emp.code)
    .bind(&emp.name)
    .bind(&emp.sale)
    .bind(role)
    .fetch_one(pool)
    .await?)
}

pub async fn list_periods(pool: &PgPool, store_id: i64) -> Result<Vec<PeriodRow>> {
    Ok(sqlx::query_as(
        "select p.id, p.store_id, p.month, t.vong_tua, t.tbb, t.qua, coalesce(t.rooms, 24) as rooms, t.revenue_target, t.monthly_bills
         from monthly_kpi_periods p join monthly_store_targets t on t.period_id = p.id
         where p.store_id = $1 order by p.month desc",
    )
    .bind(store_id)
    .fetch_all(pool)
    .await?)
}

pub async fn find_period(pool: &PgPool, store_id: i64, month: NaiveDate) -> Result<Option<i64>> {
    Ok(
        sqlx::query_scalar("select id from monthly_kpi_periods where store_id = $1 and month = $2")
            .bind(store_id)
            .bind(month)
            .fetch_optional(pool)
            .await?,
    )
}

/// Changes B2:B4 of a period (the month itself is fixed); B1/C2 are recomputed by the engine.
pub async fn update_period_params(pool: &PgPool, period_id: i64, p: &MonthlyParams) -> Result<()> {
    let t = compute_targets(p);
    let mut tx = pool.begin().await?;
    sqlx::query(
        "update monthly_store_targets set vong_tua = $2, tbb = $3, qua = $4, revenue_target = $5, monthly_bills = $6, rooms = $7, updated_at = now()
         where period_id = $1",
    )
    .bind(period_id)
    .bind(p.vong_tua)
    .bind(p.tbb)
    .bind(p.qua)
    .bind(t.revenue)
    .bind(t.bills)
    .bind(p.rooms)
    .execute(&mut *tx)
    .await?;
    crate::remember_rooms(&mut tx, period_id, p.rooms).await?;
    audit(&mut tx, None, "UPDATE_MONTHLY_TARGET", "monthly_kpi_periods", period_id, json!(p)).await?;
    tx.commit().await?;
    Ok(())
}

pub async fn list_imports(pool: &PgPool, period_id: i64) -> Result<Vec<ImportRow>> {
    Ok(sqlx::query_as(
        "select id, file_name, status, row_count, warnings, imported_at from import_history
         where period_id = $1 order by id desc",
    )
    .bind(period_id)
    .fetch_all(pool)
    .await?)
}

/// True if `path` is a file that was imported (exports must never overwrite it).
pub async fn is_imported_file(pool: &PgPool, path: &str) -> Result<bool> {
    Ok(
        sqlx::query_scalar("select exists (select 1 from import_history where file_name = $1)")
            .bind(path)
            .fetch_one(pool)
            .await?,
    )
}

pub async fn list_calculations(pool: &PgPool, period_id: i64) -> Result<Vec<CalculationRow>> {
    Ok(sqlx::query_as(
        "select c.id, c.version, c.status, c.engine_version, c.warnings, c.created_at, c.approved_at,
                (select count(*) from daily_employee_kpis k where k.calculation_id = c.id) as row_count
         from calculation_history c where c.period_id = $1 order by c.version desc",
    )
    .bind(period_id)
    .fetch_all(pool)
    .await?)
}

/// Period of a calculation (for exports).
pub async fn calculation_period(pool: &PgPool, calc_id: i64) -> Result<(i64, NaiveDate, String)> {
    sqlx::query_as(
        "select p.id, p.month, s.name from calculation_history c join monthly_kpi_periods p on p.id = c.period_id
         join stores s on s.id = p.store_id where c.id = $1",
    )
    .bind(calc_id)
    .fetch_optional(pool)
    .await?
    .ok_or_else(|| Error::NotFound(format!("bản tính #{calc_id}")))
}

/// Result of [`import_month`].
#[derive(Debug, Clone, Serialize)]
pub struct MonthImport {
    pub store_id: i64,
    pub period_id: i64,
    pub created_period: bool,
    pub employees: usize,
    pub daily: crate::ImportResult,
}

/// Sets up one month from a workbook: store, employees (upsert), period (created or its B2:B4
/// updated), shift table, tree, then the daily targets as a new import.
/// The tree is checked against the employee list before anything is saved.
#[allow(clippy::too_many_arguments)]
pub async fn import_month(
    pool: &PgPool,
    store_code: &str,
    store_name: &str,
    employees: &[Employee],
    params: &MonthlyParams,
    shifts: &[kpi_engine::ShiftConfig],
    tree: &kpi_engine::Tree,
    days: &[kpi_engine::DailyStoreTarget],
    file_name: &str,
) -> Result<MonthImport> {
    let store_id = ensure_store(pool, store_code, store_name).await?;
    let mut known: std::collections::HashSet<String> = employees.iter().map(|e| e.code.to_lowercase()).collect();
    known.extend(list_employees(pool, store_id).await?.into_iter().map(|e| e.code.to_lowercase()));
    let placed = tree.manager.iter().chain(
        tree.teams
            .iter()
            .flat_map(|t| t.leader.iter().chain(t.members.iter().filter_map(|s| s.employee.as_ref()))),
    );
    if let Some(missing) = placed.into_iter().find(|c| !known.contains(&c.to_lowercase())) {
        return Err(Error::NotFound(format!(
            "nhân viên {missing} (có trong sơ đồ cây nhưng không có trong danh sách nhân viên)"
        )));
    }
    for e in employees {
        upsert_employee(pool, store_id, e).await?;
    }
    let (period_id, created_period) = match find_period(pool, store_id, params.month).await? {
        Some(id) => {
            update_period_params(pool, id, params).await?;
            (id, false)
        }
        None => (crate::create_period(pool, store_id, params).await?, true),
    };
    crate::set_shift_configs(pool, period_id, shifts).await?;
    crate::set_tree(pool, period_id, tree).await?;
    let daily = crate::import_daily_targets(pool, period_id, file_name, days, None).await?;
    Ok(MonthImport {
        store_id,
        period_id,
        created_period,
        employees: employees.len(),
        daily,
    })
}

/// Copies the shift table and the tree of `from` into `to` (replacing what `to` had).
pub async fn copy_setup(pool: &PgPool, from: i64, to: i64) -> Result<()> {
    let inp = crate::load_inputs(pool, from).await?;
    crate::set_shift_configs(pool, to, &inp.shifts).await?;
    crate::set_tree(pool, to, &inp.tree).await
}

/// The store's period closest to `month` to copy a setup from: the latest earlier month, else
/// the earliest later one (a month created before an imported one, e.g. 11/2026 after 12/2026).
pub async fn nearest_period(pool: &PgPool, store_id: i64, month: NaiveDate) -> Result<Option<i64>> {
    let periods = list_periods(pool, store_id).await?;
    let before = periods.iter().filter(|p| p.month < month).max_by_key(|p| p.month);
    let after = periods.iter().filter(|p| p.month > month).min_by_key(|p| p.month);
    Ok(before.or(after).map(|p| p.id))
}

#[derive(Debug, Clone, Serialize)]
pub struct TransferRow {
    pub id: i64,
    #[serde(flatten)]
    pub transfer: LeaveTransfer,
}

pub async fn list_transfers(pool: &PgPool, period_id: i64) -> Result<Vec<TransferRow>> {
    Ok(sqlx::query_as::<_, (i64, String, Vec<String>, NaiveDate, NaiveDate)>(
        "select t.id, f.code, array(select e.code from leave_transfer_recipients r join employees e on e.id = r.employee_id
                                    where r.transfer_id = t.id order by e.code),
                t.start_date, t.end_date
         from leave_transfers t join employees f on f.id = t.from_employee_id
         where t.period_id = $1 order by t.start_date, t.id",
    )
    .bind(period_id)
    .fetch_all(pool)
    .await?
    .into_iter()
    .map(|(id, from, to, start, end)| TransferRow {
        id,
        transfer: LeaveTransfer { from, to, start, end },
    })
    .collect())
}

/// The period's month, if its leave transfers can still change on `today` (up to day 15).
async fn open_month(pool: &PgPool, period_id: i64, today: NaiveDate) -> Result<NaiveDate> {
    let month: NaiveDate = sqlx::query_scalar("select month from monthly_kpi_periods where id = $1")
        .bind(period_id)
        .fetch_optional(pool)
        .await?
        .ok_or_else(|| Error::NotFound(format!("kỳ {period_id}")))?;
    let deadline = transfer_deadline(month);
    if today > deadline {
        return Err(Error::Invalid(format!(
            "Đã chốt ngày {}: không sửa được nhân viên nghỉ của tháng này nữa",
            deadline.format("%d/%m/%Y")
        )));
    }
    Ok(month)
}

pub async fn add_transfer(pool: &PgPool, period_id: i64, t: &LeaveTransfer, today: NaiveDate) -> Result<i64> {
    let month = open_month(pool, period_id, today).await?;
    let last = month + chrono::Months::new(1) - chrono::Days::new(1);
    if t.start > t.end || t.start < month || t.end > last {
        return Err(Error::Invalid("Ngày nghỉ phải nằm trong tháng, từ ngày không sau đến ngày".into()));
    }
    if t.to.is_empty() {
        return Err(Error::Invalid("Chọn ít nhất một người nhận KPI".into()));
    }
    if t.to.iter().any(|c| c.eq_ignore_ascii_case(&t.from)) {
        return Err(Error::Invalid("Người nghỉ không thể là người nhận".into()));
    }
    let emp = |code: String| async move {
        sqlx::query_scalar::<_, i64>(
            "select e.id from employees e join monthly_kpi_periods p on p.store_id = e.store_id
             where p.id = $1 and lower(e.code) = lower($2)",
        )
        .bind(period_id)
        .bind(&code)
        .fetch_optional(pool)
        .await?
        .ok_or(Error::NotFound(format!("nhân viên {code}")))
    };
    let from = emp(t.from.clone()).await?;
    let mut to = Vec::new();
    for c in &t.to {
        to.push(emp(c.clone()).await?);
    }
    let mut tx = pool.begin().await?;
    let id: i64 = sqlx::query_scalar(
        "insert into leave_transfers (period_id, from_employee_id, start_date, end_date) values ($1, $2, $3, $4) returning id",
    )
    .bind(period_id)
    .bind(from)
    .bind(t.start)
    .bind(t.end)
    .fetch_one(&mut *tx)
    .await?;
    sqlx::query("insert into leave_transfer_recipients (transfer_id, employee_id) select $1, unnest($2::bigint[]) on conflict do nothing")
        .bind(id)
        .bind(&to)
        .execute(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok(id)
}

pub async fn delete_transfer(pool: &PgPool, id: i64, today: NaiveDate) -> Result<()> {
    let period_id: i64 = sqlx::query_scalar("select period_id from leave_transfers where id = $1")
        .bind(id)
        .fetch_optional(pool)
        .await?
        .ok_or_else(|| Error::NotFound(format!("chuyển KPI #{id}")))?;
    open_month(pool, period_id, today).await?;
    sqlx::query("delete from leave_transfers where id = $1")
        .bind(id)
        .execute(pool)
        .await?;
    Ok(())
}

#[derive(Debug, Clone, Serialize)]
pub struct MoveRow {
    pub id: i64,
    #[serde(flatten)]
    pub moved: LeaderMove,
}

pub async fn list_moves(pool: &PgPool, period_id: i64) -> Result<Vec<MoveRow>> {
    Ok(sqlx::query_as::<_, (i64, String, NaiveDate, Vec<String>, Vec<String>)>(
        "select m.id, l.code, m.start_date,
                array(select e.code from leader_move_members x join employees e on e.id = x.member_employee_id
                      where x.move_id = m.id order by e.code),
                array(select t.code from leader_move_members x join employees e on e.id = x.member_employee_id
                      join employees t on t.id = x.to_leader_employee_id where x.move_id = m.id order by e.code)
         from leader_moves m join employees l on l.id = m.leader_employee_id
         where m.period_id = $1 order by m.start_date, m.id",
    )
    .bind(period_id)
    .fetch_all(pool)
    .await?
    .into_iter()
    .map(|(id, leader, start, members, to)| MoveRow {
        id,
        moved: LeaderMove {
            leader,
            start,
            members: members.into_iter().zip(to).collect(),
        },
    })
    .collect())
}

/// Trưởng ca luân chuyển: one move per leader and month.
pub async fn add_move(pool: &PgPool, period_id: i64, m: &LeaderMove) -> Result<i64> {
    let month: NaiveDate = sqlx::query_scalar("select month from monthly_kpi_periods where id = $1")
        .bind(period_id)
        .fetch_optional(pool)
        .await?
        .ok_or_else(|| Error::NotFound(format!("kỳ {period_id}")))?;
    let last = month + chrono::Months::new(1) - chrono::Days::new(1);
    if m.start < month || m.start > last {
        return Err(Error::Invalid("Ngày luân chuyển phải nằm trong tháng".into()));
    }
    if m.members.is_empty() {
        return Err(Error::Invalid("Trưởng ca này chưa có nhân viên để chia".into()));
    }
    if m.members.iter().any(|(_, to)| to.eq_ignore_ascii_case(&m.leader)) {
        return Err(Error::Invalid("Chọn trưởng ca nhận khác trưởng ca luân chuyển".into()));
    }
    let emp = |code: String| async move {
        sqlx::query_scalar::<_, i64>(
            "select e.id from employees e join monthly_kpi_periods p on p.store_id = e.store_id
             where p.id = $1 and lower(e.code) = lower($2)",
        )
        .bind(period_id)
        .bind(&code)
        .fetch_optional(pool)
        .await?
        .ok_or(Error::NotFound(format!("nhân viên {code}")))
    };
    let leader = emp(m.leader.clone()).await?;
    let (mut members, mut to) = (Vec::new(), Vec::new());
    for (c, l) in &m.members {
        members.push(emp(c.clone()).await?);
        to.push(emp(l.clone()).await?);
    }
    let mut tx = pool.begin().await?;
    let id: i64 = sqlx::query_scalar(
        "insert into leader_moves (period_id, leader_employee_id, start_date) values ($1, $2, $3)
         on conflict (period_id, leader_employee_id) do nothing returning id",
    )
    .bind(period_id)
    .bind(leader)
    .bind(m.start)
    .fetch_optional(&mut *tx)
    .await?
    .ok_or_else(|| Error::Invalid("Trưởng ca này đã có luân chuyển trong tháng; xoá dòng cũ trước".into()))?;
    sqlx::query(
        "insert into leader_move_members (move_id, member_employee_id, to_leader_employee_id)
         select $1, * from unnest($2::bigint[], $3::bigint[]) on conflict do nothing",
    )
    .bind(id)
    .bind(&members)
    .bind(&to)
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(id)
}

pub async fn delete_move(pool: &PgPool, id: i64) -> Result<()> {
    sqlx::query("delete from leader_moves where id = $1").bind(id).execute(pool).await?;
    Ok(())
}

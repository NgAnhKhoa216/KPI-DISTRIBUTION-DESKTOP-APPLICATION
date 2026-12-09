//! PostgreSQL repository for the KPI engine (SQLx, runtime-checked queries).
//!
//! Generation and approval run in one transaction each. Every calculation is a new version with
//! its own allocation snapshot; approved versions are never overwritten (a DB trigger enforces it).

use chrono::NaiveDate;
use kpi_engine::*;
use serde_json::json;
use sqlx::{PgPool, Postgres, Row, Transaction};
use std::collections::HashMap;

pub use sqlx::PgPool as Pool;

mod admin;
pub use admin::*;
mod backup;
pub use backup::*;
mod delete;
pub use delete::*;
mod actuals;
pub use actuals::*;

pub static MIGRATOR: sqlx::migrate::Migrator = sqlx::migrate!("./migrations");
pub const ENGINE_VERSION: &str = concat!("kpi-engine ", env!("CARGO_PKG_VERSION"));

#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error(transparent)]
    Db(#[from] sqlx::Error),
    #[error(transparent)]
    Migrate(#[from] sqlx::migrate::MigrateError),
    #[error("không tìm thấy {0}")]
    NotFound(String),
    #[error("tháng này đã có bản KPI được duyệt (#{approved}); cần xác nhận để thay thế")]
    ApprovedExists { approved: i64 },
    #[error("bản tính #{0} không ở trạng thái PREVIEW")]
    NotPreview(i64),
    #[error("chưa có target ngày hợp lệ cho kỳ này")]
    NoDailyTargets,
    #[error("không khôi phục được: {0}")]
    Backup(String),
    #[error("{0}")]
    Invalid(String),
}

pub type Result<T> = std::result::Result<T, Error>;

/// Runs pending migrations (called at app start).
pub async fn migrate(pool: &PgPool) -> Result<()> {
    Ok(MIGRATOR.run(pool).await?)
}

async fn audit(
    tx: &mut Transaction<'_, Postgres>,
    user: Option<i64>,
    action: &str,
    entity: &str,
    id: i64,
    details: serde_json::Value,
) -> Result<()> {
    sqlx::query("insert into audit_logs (user_id, action, entity, entity_id, details) values ($1, $2, $3, $4, $5)")
        .bind(user)
        .bind(action)
        .bind(entity)
        .bind(id)
        .bind(details)
        .execute(&mut **tx)
        .await?;
    Ok(())
}

pub async fn create_store(pool: &PgPool, code: &str, name: &str, rooms: f64) -> Result<i64> {
    Ok(
        sqlx::query_scalar("insert into stores (code, name, rooms) values ($1, $2, $3) returning id")
            .bind(code)
            .bind(name)
            .bind(rooms)
            .fetch_one(pool)
            .await?,
    )
}

/// Đổi mã / tên chi nhánh. KPI versions already made keep the old name in their rows: generate a
/// new version to use the new one.
pub async fn update_store(pool: &PgPool, id: i64, code: &str, name: &str) -> Result<()> {
    let n = sqlx::query("update stores set code = $2, name = $3 where id = $1")
        .bind(id)
        .bind(code)
        .bind(name)
        .execute(pool)
        .await
        .map_err(|e| match &e {
            sqlx::Error::Database(d) if d.is_unique_violation() => Error::Invalid(format!("Mã chi nhánh {code} đã có")),
            _ => e.into(),
        })?;
    if n.rows_affected() == 0 {
        return Err(Error::NotFound(format!("chi nhánh #{id}")));
    }
    Ok(())
}

pub async fn create_role(pool: &PgPool, name: &str) -> Result<i64> {
    Ok(sqlx::query_scalar("insert into employee_roles (name) values ($1) returning id")
        .bind(name)
        .fetch_one(pool)
        .await?)
}

/// `emp.store_code`/`store_name` are ignored: the store is `store_id`.
pub async fn create_employee(pool: &PgPool, store_id: i64, emp: &Employee) -> Result<i64> {
    let role: Option<i64> = sqlx::query_scalar("select id from employee_roles where name = $1")
        .bind(&emp.role)
        .fetch_optional(pool)
        .await?;
    let role = role.ok_or_else(|| Error::NotFound(format!("vai trò {}", emp.role)))?;
    Ok(
        sqlx::query_scalar("insert into employees (store_id, code, name, sale_code, role_id) values ($1, $2, $3, $4, $5) returning id")
            .bind(store_id)
            .bind(&emp.code)
            .bind(&emp.name)
            .bind(&emp.sale)
            .bind(role)
            .fetch_one(pool)
            .await?,
    )
}

/// Creates the month (D1) with its B2:B4 inputs; B1/C2 are computed by the engine and stored.
pub async fn create_period(pool: &PgPool, store_id: i64, p: &MonthlyParams) -> Result<i64> {
    let t = compute_targets(p);
    let mut tx = pool.begin().await?;
    let id: i64 = sqlx::query_scalar("insert into monthly_kpi_periods (store_id, month) values ($1, $2) returning id")
        .bind(store_id)
        .bind(p.month)
        .fetch_one(&mut *tx)
        .await?;
    sqlx::query(
        "insert into monthly_store_targets (period_id, vong_tua, tbb, qua, revenue_target, monthly_bills, rooms) values ($1, $2, $3, $4, $5, $6, $7)",
    )
    .bind(id)
    .bind(p.vong_tua)
    .bind(p.tbb)
    .bind(p.qua)
    .bind(t.revenue)
    .bind(t.bills)
    .bind(p.rooms)
    .execute(&mut *tx)
    .await?;
    remember_rooms(&mut tx, id, p.rooms).await?;
    tx.commit().await?;
    Ok(id)
}

/// The store's room count follows the last month saved, so new months start from it.
pub(crate) async fn remember_rooms(tx: &mut sqlx::Transaction<'_, sqlx::Postgres>, period_id: i64, rooms: f64) -> Result<()> {
    sqlx::query("update stores set rooms = $2 where id = (select store_id from monthly_kpi_periods where id = $1)")
        .bind(period_id)
        .bind(rooms)
        .execute(&mut **tx)
        .await?;
    Ok(())
}

/// Replaces the period's shift table (So do!A7:G11).
pub async fn set_shift_configs(pool: &PgPool, period_id: i64, shifts: &[ShiftConfig]) -> Result<()> {
    let mut tx = pool.begin().await?;
    sqlx::query("delete from period_shift_configs where period_id = $1")
        .bind(period_id)
        .execute(&mut *tx)
        .await?;
    for s in shifts {
        // a shift added in the app (e.g. "10-20") joins the catalogue after the built-in ones
        sqlx::query("insert into shifts (code, label, sort_order) values ($1, 'Ca ' || $1, 100) on conflict (code) do nothing")
            .bind(&s.code)
            .execute(&mut *tx)
            .await?;
        let n = sqlx::query(
            "insert into period_shift_configs (period_id, shift_id, headcount, pct, tbb)
             select $1, id, $3, $4, $5 from shifts where code = $2",
        )
        .bind(period_id)
        .bind(&s.code)
        .bind(s.headcount)
        .bind(s.pct)
        .bind(s.tbb)
        .execute(&mut *tx)
        .await?;
        if n.rows_affected() == 0 {
            return Err(Error::NotFound(format!("ca {}", s.code)));
        }
    }
    tx.commit().await?;
    Ok(())
}

/// Replaces the period's tree (So do!A16:C32). Codes match case-insensitively.
/// An employee placed twice violates `employee_shift_assignments_emp_uq`.
pub async fn set_tree(pool: &PgPool, period_id: i64, tree: &Tree) -> Result<()> {
    let mut tx = pool.begin().await?;
    sqlx::query("delete from employee_shift_assignments where period_id = $1")
        .bind(period_id)
        .execute(&mut *tx)
        .await?;
    // (team_kind, team_order, position, slot_order, shift code, employee code)
    type Row<'a> = (&'a str, i32, &'a str, i32, Option<&'a str>, Option<&'a str>, Option<&'a str>);
    let mut rows: Vec<Row> = vec![("MANAGER", 0, "MANAGER", 0, None, tree.manager.as_deref(), None)];
    for (ti, team) in tree.teams.iter().enumerate() {
        let kind = match team.kind {
            TeamKind::Morning => "MORNING",
            TeamKind::Evening => "EVENING",
            TeamKind::Night => "NIGHT",
        };
        let to = ti as i32 + 1;
        let name = Some(team.name.as_str()).filter(|n| !n.trim().is_empty());
        rows.push((kind, to, "LEADER", 0, None, team.leader.as_deref(), name));
        for (si, slot) in team.members.iter().enumerate() {
            rows.push((kind, to, "MEMBER", si as i32 + 1, Some(&slot.shift), slot.employee.as_deref(), None));
        }
    }
    for (kind, team_order, position, slot_order, shift, code, team_name) in rows {
        let employee_id: Option<i64> = match code {
            None => None,
            Some(c) => Some(
                sqlx::query_scalar(
                    "select e.id from employees e join monthly_kpi_periods p on p.store_id = e.store_id
                     where p.id = $1 and lower(e.code) = lower($2)",
                )
                .bind(period_id)
                .bind(c)
                .fetch_optional(&mut *tx)
                .await?
                .ok_or_else(|| Error::NotFound(format!("nhân viên {c}")))?,
            ),
        };
        sqlx::query(
            "insert into employee_shift_assignments (period_id, team_kind, team_order, position, slot_order, shift_id, employee_id, team_name)
             values ($1, $2, $3, $4, $5, (select id from shifts where code = $6), $7, $8)",
        )
        .bind(period_id)
        .bind(kind)
        .bind(team_order)
        .bind(position)
        .bind(slot_order)
        .bind(shift)
        .bind(employee_id)
        .bind(team_name)
        .execute(&mut *tx)
        .await?;
    }
    tx.commit().await?;
    Ok(())
}

#[derive(Debug, Clone, serde::Serialize)]
pub struct ImportResult {
    pub import_id: i64,
    /// OK, WARNING (saved, e.g. missing dates) or FAILED (nothing saved).
    pub status: &'static str,
    pub warnings: Vec<Warning>,
}

/// Saves one `Taget ngay` import. Duplicate/out-of-month dates or invalid numbers fail the whole
/// import; missing dates are saved with a warning. Earlier imports are kept for traceability.
pub async fn import_daily_targets(
    pool: &PgPool,
    period_id: i64,
    file_name: &str,
    days: &[DailyStoreTarget],
    user: Option<i64>,
) -> Result<ImportResult> {
    let (store_id, month): (i64, NaiveDate) = sqlx::query_as("select store_id, month from monthly_kpi_periods where id = $1")
        .bind(period_id)
        .fetch_optional(pool)
        .await?
        .ok_or_else(|| Error::NotFound(format!("kỳ {period_id}")))?;
    let warnings = validate_daily_targets(month, days);
    let fatal = warnings.iter().any(|w| !matches!(w, Warning::MissingDate { .. }));
    let status = match (fatal, warnings.is_empty()) {
        (true, _) => "FAILED",
        (false, true) => "OK",
        (false, false) => "WARNING",
    };
    let mut tx = pool.begin().await?;
    let import_id: i64 = sqlx::query_scalar(
        "insert into import_history (store_id, period_id, kind, file_name, row_count, status, warnings, imported_by)
         values ($1, $2, 'DAILY_TARGETS', $3, $4, $5, $6, $7) returning id",
    )
    .bind(store_id)
    .bind(period_id)
    .bind(file_name)
    .bind(if fatal { 0 } else { days.len() as i32 })
    .bind(status)
    .bind(json!(warnings))
    .bind(user)
    .fetch_one(&mut *tx)
    .await?;
    if !fatal {
        for d in days {
            let mut q = sqlx::query(
                "insert into daily_store_targets (period_id, store_id, target_date, import_id,
                 revenue_total, revenue_category, revenue_combo, points_drink, points_food, points_combo,
                 points_combo_night, points_combo_morning, points_combo_regular, qty_combo_night, qty_combo_morning,
                 qty_combo_regular, qty_food, qty_drink, qty_gift, points_gift, points_category, bill_count,
                 points_ice_cream, points_pizza, points_popcorn)
                 values ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12,$13,$14,$15,$16,$17,$18,$19,$20,$21,$22,$23,$24,$25)",
            )
            .bind(period_id)
            .bind(store_id)
            .bind(d.date)
            .bind(import_id);
            for (_, v) in d.fields() {
                q = q.bind(v);
            }
            q.execute(&mut *tx).await?;
        }
    }
    audit(
        &mut tx,
        user,
        "IMPORT_DAILY_TARGETS",
        "import_history",
        import_id,
        json!({ "status": status, "rows": days.len() }),
    )
    .await?;
    tx.commit().await?;
    Ok(ImportResult {
        import_id,
        status,
        warnings,
    })
}

/// Engine inputs for a period as stored in the database.
pub struct PeriodInputs {
    pub params: MonthlyParams,
    pub shifts: Vec<ShiftConfig>,
    pub tree: Tree,
    /// Active employees: tree order first, then the rest by code. Managers are always included.
    pub employees: Vec<(i64, Employee)>,
    /// From the latest non-FAILED import: (daily_store_targets.id, row).
    pub days: Vec<(i64, DailyStoreTarget)>,
}

pub async fn load_inputs(pool: &PgPool, period_id: i64) -> Result<PeriodInputs> {
    let r = sqlx::query(
        "select p.month, t.vong_tua, t.tbb, t.qua, coalesce(t.rooms, 24) from monthly_kpi_periods p
         join monthly_store_targets t on t.period_id = p.id where p.id = $1",
    )
    .bind(period_id)
    .fetch_optional(pool)
    .await?
    .ok_or_else(|| Error::NotFound(format!("kỳ {period_id}")))?;
    let params = MonthlyParams {
        month: r.get(0),
        vong_tua: r.get(1),
        tbb: r.get(2),
        qua: r.get(3),
        rooms: r.get(4),
    };

    let shifts = sqlx::query(
        "select s.code, c.headcount, c.pct, c.tbb from period_shift_configs c join shifts s on s.id = c.shift_id
         where c.period_id = $1 order by s.sort_order",
    )
    .bind(period_id)
    .fetch_all(pool)
    .await?
    .iter()
    .map(|r| ShiftConfig {
        code: r.get(0),
        headcount: r.get(1),
        pct: r.get(2),
        tbb: r.get(3),
    })
    .collect();

    let mut tree = Tree {
        manager: None,
        teams: vec![],
    };
    for r in sqlx::query(
        "select a.team_kind, a.position, s.code, e.code, coalesce(a.team_name, '') from employee_shift_assignments a
         left join shifts s on s.id = a.shift_id left join employees e on e.id = a.employee_id
         where a.period_id = $1 order by a.team_order, a.slot_order",
    )
    .bind(period_id)
    .fetch_all(pool)
    .await?
    {
        let (kind, position, shift, code): (String, String, Option<String>, Option<String>) = (r.get(0), r.get(1), r.get(2), r.get(3));
        match position.as_str() {
            "MANAGER" => tree.manager = code,
            "LEADER" => tree.teams.push(Team {
                kind: match kind.as_str() {
                    "MORNING" => TeamKind::Morning,
                    "EVENING" => TeamKind::Evening,
                    _ => TeamKind::Night,
                },
                name: r.get(4),
                leader: code,
                members: vec![],
            }),
            _ => tree.teams.last_mut().expect("leader row precedes members").members.push(Slot {
                shift: shift.unwrap_or_default(),
                employee: code,
            }),
        }
    }

    let employees = sqlx::query(
        "select e.id, e.code, e.name, e.sale_code, r.name, s.code, s.name
         from employees e join employee_roles r on r.id = e.role_id join stores s on s.id = e.store_id
         join monthly_kpi_periods p on p.store_id = e.store_id
         left join employee_shift_assignments a on a.period_id = p.id and a.employee_id = e.id
         where p.id = $1 and e.active
         order by a.team_order nulls last, a.slot_order, lower(e.code)",
    )
    .bind(period_id)
    .fetch_all(pool)
    .await?
    .iter()
    .map(|r| {
        (
            r.get(0),
            Employee {
                code: r.get(1),
                name: r.get(2),
                sale: r.get(3),
                role: r.get(4),
                store_code: r.get(5),
                store_name: r.get(6),
            },
        )
    })
    .collect();

    let days = sqlx::query(
        "select id, target_date, revenue_total, revenue_category, revenue_combo, points_drink, points_food, points_combo,
                points_combo_night, points_combo_morning, points_combo_regular, qty_combo_night, qty_combo_morning,
                qty_combo_regular, qty_food, qty_drink, qty_gift, points_gift, points_category, bill_count,
                points_ice_cream, points_pizza, points_popcorn
         from daily_store_targets where import_id = (
             select max(id) from import_history where period_id = $1 and kind = 'DAILY_TARGETS' and status <> 'FAILED')
         order by target_date",
    )
    .bind(period_id)
    .fetch_all(pool)
    .await?
    .iter()
    .map(|r| {
        (
            r.get(0),
            DailyStoreTarget {
                date: r.get(1),
                revenue_total: r.get(2),
                revenue_category: r.get(3),
                revenue_combo: r.get(4),
                points_drink: r.get(5),
                points_food: r.get(6),
                points_combo: r.get(7),
                points_combo_night: r.get(8),
                points_combo_morning: r.get(9),
                points_combo_regular: r.get(10),
                qty_combo_night: r.get(11),
                qty_combo_morning: r.get(12),
                qty_combo_regular: r.get(13),
                qty_food: r.get(14),
                qty_drink: r.get(15),
                qty_gift: r.get(16),
                points_gift: r.get(17),
                points_category: r.get(18),
                bill_count: r.get(19),
                points_ice_cream: r.get(20),
                points_pizza: r.get(21),
                points_popcorn: r.get(22),
            },
        )
    })
    .collect();

    Ok(PeriodInputs {
        params,
        shifts,
        tree,
        employees,
        days,
    })
}

#[derive(Debug, Clone)]
pub struct Calculation {
    pub id: i64,
    pub version: i32,
    pub warnings: Vec<Warning>,
    pub rows: Vec<DailyEmployeeKpi>,
}

/// Runs the engine on the stored inputs and saves a new PREVIEW version in one transaction.
/// Never touches earlier versions.
pub async fn generate(pool: &PgPool, period_id: i64, user: Option<i64>) -> Result<Calculation> {
    let inp = load_inputs(pool, period_id).await?;
    if inp.days.is_empty() {
        return Err(Error::NoDailyTargets);
    }
    let targets = compute_targets(&inp.params);
    let alloc = allocate(&targets, &inp.params, &inp.shifts, &inp.tree);
    let days: Vec<DailyStoreTarget> = inp.days.iter().map(|(_, d)| d.clone()).collect();
    let emps: Vec<Employee> = inp.employees.iter().map(|(_, e)| e.clone()).collect();
    let mut gen = generate_daily_kpis(&emps, &days, &alloc.by_code);
    let transfers: Vec<LeaveTransfer> = crate::list_transfers(pool, period_id)
        .await?
        .into_iter()
        .map(|t| t.transfer)
        .collect();
    let moves: Vec<LeaderMove> = crate::list_moves(pool, period_id).await?.into_iter().map(|m| m.moved).collect();
    gen.warnings
        .extend(apply_leave_and_teams(&mut gen.rows, &transfers, &inp.tree, &moves));
    let mut warnings = alloc.warnings.clone();
    warnings.extend(validate_daily_targets(inp.params.month, &days));
    warnings.extend(check_month_totals(&targets, &days));
    warnings.extend(gen.warnings);

    let mut tx = pool.begin().await?;
    // serialise generations of one period so versions never collide
    sqlx::query("select id from monthly_kpi_periods where id = $1 for update")
        .bind(period_id)
        .execute(&mut *tx)
        .await?;
    let version: i32 = sqlx::query_scalar("select coalesce(max(version), 0) + 1 from calculation_history where period_id = $1")
        .bind(period_id)
        .fetch_one(&mut *tx)
        .await?;
    let inputs = json!({ "params": inp.params, "targets": targets, "shifts": inp.shifts, "tree": inp.tree, "shift_results": alloc.shifts, "leave_transfers": transfers, "leader_moves": moves });
    let calc_id: i64 = sqlx::query_scalar(
        "insert into calculation_history (period_id, version, status, engine_version, inputs, warnings, created_by)
         values ($1, $2, 'PREVIEW', $3, $4, $5, $6) returning id",
    )
    .bind(period_id)
    .bind(version)
    .bind(ENGINE_VERSION)
    .bind(inputs)
    .bind(json!(warnings))
    .bind(user)
    .fetch_one(&mut *tx)
    .await?;

    let emp_id: HashMap<String, i64> = inp.employees.iter().map(|(id, e)| (e.code.to_lowercase(), *id)).collect();
    let mut alloc_id = HashMap::new();
    for (code, a) in &alloc.by_code {
        let Some(&eid) = emp_id.get(code) else { continue };
        let id: i64 = sqlx::query_scalar(
            "insert into employee_allocation_percentages (calculation_id, employee_id, dt_pct, bill_pct) values ($1, $2, $3, $4) returning id",
        )
        .bind(calc_id)
        .bind(eid)
        .bind(a.dt_pct)
        .bind(a.bill_pct)
        .fetch_one(&mut *tx)
        .await?;
        alloc_id.insert(code.clone(), id);
    }
    let day_id: HashMap<NaiveDate, i64> = inp.days.iter().map(|(id, d)| (d.date, *id)).collect();
    for r in &gen.rows {
        let code = r.employee_code.to_lowercase();
        // QUẢN LÝ rows carry no allocation: Rule B uses no factor.
        let allocation = if is_manager(&r.employee_role_name) {
            None
        } else {
            alloc_id.get(&code)
        };
        let k = &r.kpi;
        sqlx::query(
            "insert into daily_employee_kpis (calculation_id, employee_id, daily_store_target_id, allocation_id, target_date,
             store_code, store_name, employee_code, employee_name, employee_sale, employee_role_name,
             bill_count_target, bia_drink, combo, gift, food, bia_drink_qty, combo_qty, gift_qty, food_qty, tree_rule_warning)
             values ($1,$2,$3,$4,$5,$6,$7,$8,$9,$10,$11,$12,$13,$14,$15,$16,$17,$18,$19,$20,$21)",
        )
        .bind(calc_id)
        .bind(emp_id[&code])
        .bind(day_id[&r.target_date])
        .bind(allocation)
        .bind(r.target_date)
        .bind(&r.store_code)
        .bind(&r.store_name)
        .bind(&r.employee_code)
        .bind(&r.employee_name)
        .bind(&r.employee_sale)
        .bind(&r.employee_role_name)
        .bind(k.bill_count)
        .bind(k.points_drink)
        .bind(k.points_combo)
        .bind(k.points_gift)
        .bind(k.points_food)
        .bind(k.qty_drink)
        .bind(k.qty_combo)
        .bind(k.qty_gift)
        .bind(k.qty_food)
        .bind(&r.tree_rule_warning)
        .execute(&mut *tx)
        .await?;
    }
    audit(
        &mut tx,
        user,
        "GENERATE_KPI",
        "calculation_history",
        calc_id,
        json!({ "version": version, "rows": gen.rows.len() }),
    )
    .await?;
    tx.commit().await?;
    Ok(Calculation {
        id: calc_id,
        version,
        warnings,
        rows: gen.rows,
    })
}

/// Approves a PREVIEW. If the period already has an approved version, `confirm_replace` must be
/// true; the old version becomes SUPERSEDED and its rows stay unchanged.
pub async fn approve(pool: &PgPool, calc_id: i64, user: Option<i64>, confirm_replace: bool) -> Result<()> {
    let mut tx = pool.begin().await?;
    let (period_id, status): (i64, String) = sqlx::query_as("select period_id, status from calculation_history where id = $1 for update")
        .bind(calc_id)
        .fetch_optional(&mut *tx)
        .await?
        .ok_or_else(|| Error::NotFound(format!("bản tính {calc_id}")))?;
    if status != "PREVIEW" {
        return Err(Error::NotPreview(calc_id));
    }
    let approved: Option<i64> =
        sqlx::query_scalar("select id from calculation_history where period_id = $1 and status = 'APPROVED' for update")
            .bind(period_id)
            .fetch_optional(&mut *tx)
            .await?;
    if let Some(old) = approved {
        if !confirm_replace {
            return Err(Error::ApprovedExists { approved: old });
        }
        sqlx::query("update calculation_history set status = 'SUPERSEDED' where id = $1")
            .bind(old)
            .execute(&mut *tx)
            .await?;
    }
    sqlx::query("update calculation_history set status = 'APPROVED', approved_by = $2, approved_at = now() where id = $1")
        .bind(calc_id)
        .bind(user)
        .execute(&mut *tx)
        .await?;
    audit(
        &mut tx,
        user,
        "APPROVE_KPI",
        "calculation_history",
        calc_id,
        json!({ "replaced": approved }),
    )
    .await?;
    tx.commit().await?;
    Ok(())
}

/// Stored rows of one calculation, in sheet order.
pub async fn load_kpis(pool: &PgPool, calc_id: i64) -> Result<Vec<DailyEmployeeKpi>> {
    Ok(sqlx::query(
        "select target_date, store_code, store_name, employee_code, employee_name, employee_sale, employee_role_name,
                bill_count_target, bia_drink, combo, gift, food, bia_drink_qty, combo_qty, gift_qty, food_qty, tree_rule_warning
         from daily_employee_kpis where calculation_id = $1 order by id",
    )
    .bind(calc_id)
    .fetch_all(pool)
    .await?
    .iter()
    .map(|r| DailyEmployeeKpi {
        target_date: r.get(0),
        store_code: r.get(1),
        store_name: r.get(2),
        employee_code: r.get(3),
        employee_name: r.get(4),
        employee_sale: r.get(5),
        employee_role_name: r.get(6),
        kpi: KpiValues {
            bill_count: r.get(7),
            points_drink: r.get(8),
            points_combo: r.get(9),
            points_gift: r.get(10),
            points_food: r.get(11),
            qty_drink: r.get(12),
            qty_combo: r.get(13),
            qty_gift: r.get(14),
            qty_food: r.get(15),
        },
        tree_rule_warning: r.get(16),
    })
    .collect())
}

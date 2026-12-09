//! Thực đạt cuối tháng: what each employee actually achieved, against their month KPI.

use crate::{Error, Result};
use kpi_engine::KpiValues;
use serde::Serialize;
use sqlx::{PgPool, Row};
use std::collections::BTreeMap;

/// KpiValues field names, plus `points_total` (Tổng điểm: no KPI field, its target is the sum of
/// the four point targets).
pub const ACTUAL_METRICS: [&str; 10] = [
    "bill_count",
    "points_drink",
    "points_combo",
    "points_gift",
    "points_food",
    "points_total",
    "qty_drink",
    "qty_combo",
    "qty_gift",
    "qty_food",
];

#[derive(Debug, Clone, Serialize)]
pub struct ActualRow {
    pub employee_id: i64,
    pub code: String,
    pub name: String,
    pub role: String,
    /// Month total of the KPI version used (approved, else the latest); `None` without KPI.
    pub target: Option<KpiValues>,
    pub actual: BTreeMap<String, f64>,
    /// Team leader: `actual` is the sum of the team members' actuals, not typed in.
    pub team_sum: bool,
}

#[derive(Debug, Clone, Serialize)]
pub struct Actuals {
    /// Version the targets come from, and its status.
    pub version: Option<(i32, String)>,
    pub rows: Vec<ActualRow>,
}

pub async fn get_actuals(pool: &PgPool, period_id: i64) -> Result<Actuals> {
    let version: Option<(i64, i32, String)> = sqlx::query_as(
        "select id, version, status from calculation_history where period_id = $1 and status <> 'SUPERSEDED'
         order by (status = 'APPROVED') desc, version desc limit 1",
    )
    .bind(period_id)
    .fetch_optional(pool)
    .await?;
    let mut targets = BTreeMap::new();
    if let Some((calc, ..)) = version {
        for r in sqlx::query(
            "select employee_id, sum(bill_count_target), sum(bia_drink), sum(combo), sum(gift), sum(food),
                    sum(bia_drink_qty), sum(combo_qty), sum(gift_qty), sum(food_qty)
             from daily_employee_kpis where calculation_id = $1 group by employee_id",
        )
        .bind(calc)
        .fetch_all(pool)
        .await?
        {
            targets.insert(
                r.get::<i64, _>(0),
                KpiValues {
                    bill_count: r.get(1),
                    points_drink: r.get(2),
                    points_combo: r.get(3),
                    points_gift: r.get(4),
                    points_food: r.get(5),
                    qty_drink: r.get(6),
                    qty_combo: r.get(7),
                    qty_gift: r.get(8),
                    qty_food: r.get(9),
                },
            );
        }
    }
    let mut actual: BTreeMap<i64, BTreeMap<String, f64>> = BTreeMap::new();
    for (eid, m, v) in
        sqlx::query_as::<_, (i64, String, f64)>("select employee_id, metric, value from monthly_actuals where period_id = $1")
            .bind(period_id)
            .fetch_all(pool)
            .await?
    {
        actual.entry(eid).or_default().insert(m, v);
    }
    // employees with KPI, plus anyone who has an actual typed in
    let rows = sqlx::query_as::<_, (i64, String, String, String)>(
        "select e.id, e.code, e.name, r.name from employees e join employee_roles r on r.id = e.role_id
         join monthly_kpi_periods p on p.store_id = e.store_id
         left join employee_shift_assignments a on a.period_id = p.id and a.employee_id = e.id
         where p.id = $1 order by (r.name = 'QUẢN LÝ') desc, a.team_order nulls last, a.slot_order, lower(e.code)",
    )
    .bind(period_id)
    .fetch_all(pool)
    .await?
    .into_iter()
    .filter(|(id, ..)| targets.contains_key(id) || actual.contains_key(id))
    .map(|(id, code, name, role)| ActualRow {
        employee_id: id,
        code,
        name,
        role,
        target: targets.get(&id).copied(),
        actual: actual.get(&id).cloned().unwrap_or_default(),
        team_sum: false,
    })
    .collect::<Vec<_>>();
    // Trưởng nhóm: actual = the sum of their team (leader, members) from the period's tree
    let teams: Vec<(i64, Vec<i64>)> = sqlx::query_as(
        "select l.employee_id, array_remove(array_agg(m.employee_id), null)
         from employee_shift_assignments l
         join employee_shift_assignments m on m.period_id = l.period_id and m.team_order = l.team_order and m.position = 'MEMBER'
         where l.period_id = $1 and l.position = 'LEADER' and l.employee_id is not null
         group by l.employee_id",
    )
    .bind(period_id)
    .fetch_all(pool)
    .await?;
    let mut rows = rows;
    for (leader, members) in teams {
        let mut sum: BTreeMap<String, f64> = BTreeMap::new();
        for m in members.iter().filter(|&&m| m != leader) {
            for (k, v) in actual.get(m).into_iter().flatten() {
                *sum.entry(k.clone()).or_default() += v;
            }
        }
        if let Some(r) = rows.iter_mut().find(|r| r.employee_id == leader) {
            r.actual = sum;
            r.team_sum = true;
        }
    }
    Ok(Actuals {
        version: version.map(|(_, v, s)| (v, s)),
        rows,
    })
}

/// Sets (or clears, with `None`) one actual value.
pub async fn set_actual(pool: &PgPool, period_id: i64, employee_id: i64, metric: &str, value: Option<f64>) -> Result<()> {
    if !ACTUAL_METRICS.contains(&metric) {
        return Err(Error::Invalid(format!("Chỉ số không hợp lệ: {metric}")));
    }
    match value {
        Some(v) if !v.is_finite() || v < 0.0 => return Err(Error::Invalid("Thực đạt phải là số không âm".into())),
        Some(v) => {
            sqlx::query(
                "insert into monthly_actuals (period_id, employee_id, metric, value) values ($1, $2, $3, $4)
                 on conflict (period_id, employee_id, metric) do update set value = excluded.value",
            )
            .bind(period_id)
            .bind(employee_id)
            .bind(metric)
            .bind(v)
            .execute(pool)
            .await?;
        }
        None => {
            sqlx::query("delete from monthly_actuals where period_id = $1 and employee_id = $2 and metric = $3")
                .bind(period_id)
                .bind(employee_id)
                .bind(metric)
                .execute(pool)
                .await?;
        }
    }
    Ok(())
}

/// Employee of the period's store for each (code, sale code) of an imported file. The file's
/// Sale column decides first: it matches the employee's sale code or code exactly (only case
/// and spaces ignored; "0150" is not "150"); the file's Mã NV is the fallback. `None` = not in this store.
pub async fn match_employees(pool: &PgPool, period_id: i64, people: &[(String, String)]) -> Result<Vec<Option<i64>>> {
    let staff: Vec<(i64, String, String)> = sqlx::query_as(
        "select e.id, e.code, e.sale_code from employees e
         join monthly_kpi_periods p on p.store_id = e.store_id where p.id = $1",
    )
    .bind(period_id)
    .fetch_all(pool)
    .await?;
    let norm = |s: &str| s.trim().to_lowercase();
    let matches = |key: &str, field: &str| !key.is_empty() && norm(field) == key;
    Ok(people
        .iter()
        .map(|(code, sale)| {
            let (code, sale) = (norm(code), norm(sale));
            staff
                .iter()
                .find(|(_, c, s)| matches(&sale, s) || matches(&sale, c))
                .or_else(|| staff.iter().find(|(_, c, _)| matches(&code, c)))
                .map(|e| e.0)
        })
        .collect())
}

/// Writes imported actuals in one transaction; metrics not in `rows` keep their values.
pub async fn save_actuals(pool: &PgPool, period_id: i64, rows: &[(i64, Vec<(String, f64)>)]) -> Result<()> {
    let mut tx = pool.begin().await?;
    for (employee_id, values) in rows {
        for (metric, v) in values {
            if !ACTUAL_METRICS.contains(&metric.as_str()) || !v.is_finite() || *v < 0.0 {
                return Err(Error::Invalid(format!("Giá trị {metric} = {v} không hợp lệ")));
            }
            sqlx::query(
                "insert into monthly_actuals (period_id, employee_id, metric, value) values ($1, $2, $3, $4)
                 on conflict (period_id, employee_id, metric) do update set value = excluded.value",
            )
            .bind(period_id)
            .bind(employee_id)
            .bind(metric)
            .bind(v)
            .execute(&mut *tx)
            .await?;
        }
    }
    tx.commit().await?;
    Ok(())
}

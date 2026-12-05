//! Deleting what the user created: stores, months, employees, roles, preview versions.

use crate::{audit, Error, Result};
use serde_json::json;
use sqlx::{PgPool, Postgres, Transaction};

/// Removes a month with everything in it, approved KPI included (the frozen-row trigger is
/// lifted for this transaction only).
async fn delete_period_tx(tx: &mut Transaction<'_, Postgres>, period_id: i64) -> Result<()> {
    sqlx::query("select set_config('app.allow_delete', 'on', true)")
        .execute(&mut **tx)
        .await?;
    for sql in [
        "delete from calculation_history where period_id = $1",
        "delete from daily_store_targets where period_id = $1",
        "delete from import_history where period_id = $1",
        "delete from monthly_kpi_periods where id = $1",
    ] {
        sqlx::query(sql).bind(period_id).execute(&mut **tx).await?;
    }
    Ok(())
}

pub async fn delete_period(pool: &PgPool, period_id: i64) -> Result<()> {
    let mut tx = pool.begin().await?;
    delete_period_tx(&mut tx, period_id).await?;
    audit(&mut tx, None, "DELETE_PERIOD", "monthly_kpi_periods", period_id, json!({})).await?;
    tx.commit().await?;
    Ok(())
}

/// Removes a store with all its months, employees and import history.
pub async fn delete_store(pool: &PgPool, store_id: i64) -> Result<()> {
    let mut tx = pool.begin().await?;
    let periods: Vec<i64> = sqlx::query_scalar("select id from monthly_kpi_periods where store_id = $1")
        .bind(store_id)
        .fetch_all(&mut *tx)
        .await?;
    for p in periods {
        delete_period_tx(&mut tx, p).await?;
    }
    for sql in [
        "delete from import_history where store_id = $1",
        "delete from employees where store_id = $1",
        "delete from stores where id = $1",
    ] {
        sqlx::query(sql).bind(store_id).execute(&mut *tx).await?;
    }
    audit(&mut tx, None, "DELETE_STORE", "stores", store_id, json!({})).await?;
    tx.commit().await?;
    Ok(())
}

fn in_use(e: sqlx::Error, msg: &str) -> Error {
    match &e {
        sqlx::Error::Database(d) if d.code().as_deref() == Some("23503") => Error::Invalid(msg.into()),
        _ => e.into(),
    }
}

/// Only an employee never placed in a tree nor given KPI; otherwise use "Ngừng làm".
pub async fn delete_employee(pool: &PgPool, id: i64) -> Result<()> {
    sqlx::query("delete from employees where id = $1")
        .bind(id)
        .execute(pool)
        .await
        .map_err(|e| {
            in_use(
                e,
                "Nhân viên đã có trong sơ đồ cây hoặc KPI nên không xoá được; hãy bấm Ngừng làm, hoặc xoá tháng có nhân viên này",
            )
        })?;
    Ok(())
}

pub async fn delete_role(pool: &PgPool, id: i64) -> Result<()> {
    let name: Option<String> = sqlx::query_scalar("select name from employee_roles where id = $1")
        .bind(id)
        .fetch_optional(pool)
        .await?;
    if name.as_deref().is_some_and(kpi_engine::is_manager) {
        return Err(Error::Invalid("Không xoá được vai trò QUẢN LÝ".into()));
    }
    sqlx::query("delete from employee_roles where id = $1")
        .bind(id)
        .execute(pool)
        .await
        .map_err(|e| in_use(e, "Vai trò đang được nhân viên dùng nên không xoá được"))?;
    Ok(())
}

/// A preview version; approved versions stay (delete the month to remove them).
pub async fn delete_calculation(pool: &PgPool, id: i64) -> Result<()> {
    let n = sqlx::query("delete from calculation_history where id = $1 and status = 'PREVIEW'")
        .bind(id)
        .execute(pool)
        .await?;
    if n.rows_affected() == 0 {
        return Err(Error::Invalid(
            "Chỉ xoá được bản xem trước; bản đã duyệt chỉ mất khi xoá cả tháng".into(),
        ));
    }
    Ok(())
}

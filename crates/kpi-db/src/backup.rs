//! Backup / restore of the whole database as one JSON file, without pg_dump on the user's PC.
//!
//! The JSON is built and parsed by PostgreSQL itself (`json_agg` / `json_populate_recordset`), so
//! double precision values round-trip exactly. A backup restores into the same or a newer schema
//! version (an update never loses a backup), never into an older one.

use crate::{Error, Result};
use sqlx::PgPool;

pub const BACKUP_FORMAT: &str = "chia-kpi-backup";

/// Every table, parents before children (insert order). A test checks it against the live schema.
pub const TABLES: &[&str] = &[
    "users",
    "stores",
    "employee_roles",
    "employees",
    "shifts",
    "monthly_kpi_periods",
    "monthly_store_targets",
    "period_shift_configs",
    "employee_shift_assignments",
    "leave_transfers",
    "leave_transfer_recipients",
    "leader_moves",
    "leader_move_members",
    "import_history",
    "daily_store_targets",
    "calculation_history",
    "employee_allocation_percentages",
    "daily_employee_kpis",
    "monthly_actuals",
    "audit_logs",
];

async fn schema_version(pool: &PgPool) -> Result<i64> {
    Ok(
        sqlx::query_scalar("select coalesce(max(version), 0) from _sqlx_migrations where success")
            .fetch_one(pool)
            .await?,
    )
}

/// Returns the backup file content (JSON text).
pub async fn backup(pool: &PgPool) -> Result<String> {
    let tables = TABLES
        .iter()
        .map(|t| format!("'{t}', (select coalesce(json_agg(x), '[]'::json) from {t} x)"))
        .collect::<Vec<_>>()
        .join(", ");
    let sql = format!(
        "select json_build_object('format', $1::text, 'schema_version', $2::bigint, \
         'created_at', now(), 'tables', json_build_object({tables}))::text"
    );
    // one snapshot for all tables
    let mut tx = pool.begin().await?;
    sqlx::query("set transaction isolation level repeatable read read only")
        .execute(&mut *tx)
        .await?;
    let out: String = sqlx::query_scalar(&sql)
        .bind(BACKUP_FORMAT)
        .bind(schema_version(pool).await?)
        .fetch_one(&mut *tx)
        .await?;
    tx.commit().await?;
    Ok(out)
}

/// Replaces ALL data with the backup, in one transaction (nothing changes if it fails).
pub async fn restore(pool: &PgPool, content: &str) -> Result<()> {
    let (format, version): (Option<String>, Option<i64>) =
        sqlx::query_as("select $1::json->>'format', ($1::json->>'schema_version')::bigint")
            .bind(content)
            .fetch_one(pool)
            .await
            .map_err(|_| Error::Backup("file không phải JSON hợp lệ".into()))?;
    if format.as_deref() != Some(BACKUP_FORMAT) {
        return Err(Error::Backup("file không phải bản sao lưu Chia KPI".into()));
    }
    let current = schema_version(pool).await?;
    // an older backup (made before an update) restores too: columns and tables added since
    // then are missing from it and take their defaults
    if version.is_none_or(|v| v > current) {
        return Err(Error::Backup(format!(
            "bản sao lưu thuộc phiên bản cấu trúc {}, mới hơn CSDL hiện tại ({current}): hãy cập nhật ứng dụng trước",
            version.unwrap_or(0)
        )));
    }
    let mut tx = pool.begin().await?;
    sqlx::query(&format!("truncate {} restart identity", TABLES.join(", ")))
        .execute(&mut *tx)
        .await?;
    for t in TABLES {
        let cols: Vec<String> = sqlx::query_scalar(
            "select quote_ident(column_name) from information_schema.columns \
             where table_schema = current_schema() and table_name = $1 \
               and ($2::jsonb->'tables'->$1->0) ? column_name order by ordinal_position",
        )
        .bind(t)
        .bind(content)
        .fetch_all(&mut *tx)
        .await?;
        if !cols.is_empty() {
            let cols = cols.join(", ");
            sqlx::query(&format!(
                "insert into {t} ({cols}) overriding system value \
                 select {cols} from json_populate_recordset(null::{t}, $1::json->'tables'->'{t}')"
            ))
            .bind(content)
            .execute(&mut *tx)
            .await?;
        }
        // identity continues after the restored ids
        let has_id: bool = sqlx::query_scalar(
            "select exists (select 1 from information_schema.columns \
             where table_schema = current_schema() and table_name = $1 and column_name = 'id')",
        )
        .bind(t)
        .fetch_one(&mut *tx)
        .await?;
        if has_id {
            sqlx::query(&format!(
                "select setval(pg_get_serial_sequence('{t}', 'id'), coalesce(max(id), 0) + 1, false) from {t}"
            ))
            .execute(&mut *tx)
            .await?;
        }
    }
    // backups made before several recipients (schema < 7) keep the one recipient in leave_transfers
    sqlx::query(
        "insert into leave_transfer_recipients (transfer_id, employee_id) \
         select (x->>'id')::bigint, (x->>'to_employee_id')::bigint \
         from json_array_elements($1::json->'tables'->'leave_transfers') x \
         where x->>'to_employee_id' is not null on conflict do nothing",
    )
    .bind(content)
    .execute(&mut *tx)
    .await?;
    tx.commit().await?;
    Ok(())
}

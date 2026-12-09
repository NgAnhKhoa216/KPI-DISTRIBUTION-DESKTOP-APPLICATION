//! Integration tests against PostgreSQL. Each test gets a fresh database with migrations applied.
//! Run: DATABASE_URL=postgres://kpi:kpi@localhost/kpi cargo test -p kpi-db

#[path = "../../kpi-engine/tests/common/mod.rs"]
mod common;

use common::*;
use kpi_db::*;
use kpi_engine::*;
use sqlx::PgPool;
use std::collections::HashMap;

/// Seeds store, employees, period, shift table, tree and daily targets from the November 2026 fixtures.
async fn seed(pool: &PgPool) -> i64 {
    let (params, shifts, tree) = so_do_input();
    let emps = employees();
    let store = create_store(pool, &emps[0].store_code, &emps[0].store_name, 24.0).await.unwrap();
    for e in &emps {
        create_employee(pool, store, e).await.unwrap();
    }
    let period = create_period(pool, store, &params).await.unwrap();
    set_shift_configs(pool, period, &shifts).await.unwrap();
    set_tree(pool, period, &tree).await.unwrap();
    let imp = import_daily_targets(pool, period, "Chia KPI.xlsx", &daily_targets(), None)
        .await
        .unwrap();
    assert_eq!(imp.status, "OK", "{:?}", imp.warnings);
    period
}

fn by_key(rows: &[DailyEmployeeKpi]) -> HashMap<(String, String), &DailyEmployeeKpi> {
    rows.iter()
        .map(|r| ((r.employee_code.clone(), r.target_date.to_string()), r))
        .collect()
}

/// Regression: stored rows equal the workbook (420 rows x 9 metrics) and survive a DB round trip exactly.
#[sqlx::test(migrator = "kpi_db::MIGRATOR")]
async fn generate_matches_workbook(pool: PgPool) {
    let period = seed(&pool).await;
    let calc = generate(&pool, period, None).await.unwrap();
    assert!(calc.warnings.is_empty(), "{:?}", calc.warnings);
    let stored = load_kpis(&pool, calc.id).await.unwrap();
    assert_eq!(stored, calc.rows, "f64 must round-trip through double precision");
    let got = by_key(&stored);
    let expected = fixture("expected_daily_employee_kpi.json");
    let expected = expected.as_array().unwrap();
    assert_eq!(stored.len(), expected.len());
    for x in expected {
        let r = got[&(
            x["employee_code"].as_str().unwrap().to_string(),
            x["target_date"].as_str().unwrap().to_string(),
        )];
        assert_eq!(r.employee_sale, x["employee_sale"]);
        for m in Metric::ALL {
            assert_close(
                r.kpi.get(m),
                f(&x[m.code()]),
                &format!("{} {} {}", r.employee_code, r.target_date, m.code()),
            );
        }
    }
    // manager rows have no allocation link; everyone else has one with both factors
    let (mgr_alloc, normal_missing): (i64, i64) = sqlx::query_as(
        "select count(*) filter (where employee_role_name = 'QUẢN LÝ' and allocation_id is not null),
                count(*) filter (where employee_role_name <> 'QUẢN LÝ' and allocation_id is null)
         from daily_employee_kpis where calculation_id = $1",
    )
    .bind(calc.id)
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!((mgr_alloc, normal_missing), (0, 0));
}

/// [S1][S2] Manager rows in the DB equal the stored daily store target for every field.
#[sqlx::test(migrator = "kpi_db::MIGRATOR")]
async fn manager_rows_equal_store_target(pool: PgPool) {
    let period = seed(&pool).await;
    let calc = generate(&pool, period, None).await.unwrap();
    let bad: i64 = sqlx::query_scalar(
        "select count(*) from daily_employee_kpis k join daily_store_targets t on t.id = k.daily_store_target_id
         where k.calculation_id = $1 and k.employee_role_name = 'QUẢN LÝ' and not (
           k.bill_count_target = t.bill_count and k.bia_drink = t.points_drink and k.combo = t.points_combo
           and k.gift = t.points_gift and k.food = t.points_food and k.bia_drink_qty = t.qty_drink
           and k.combo_qty = t.qty_combo_night + t.qty_combo_morning + t.qty_combo_regular
           and k.gift_qty = t.qty_gift and k.food_qty = t.qty_food)",
    )
    .bind(calc.id)
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(bad, 0);
}

/// [S7] An employee placed twice in one period's tree is rejected by the database.
#[sqlx::test(migrator = "kpi_db::MIGRATOR")]
async fn duplicate_assignment_rejected(pool: PgPool) {
    let period = seed(&pool).await;
    let (_, _, mut tree) = so_do_input();
    tree.teams[2].members[4].employee = Some("thinhnh".into());
    assert!(set_tree(&pool, period, &tree).await.is_err());
}

/// [S8] Duplicate dates fail the import (nothing saved); missing dates are saved with a warning.
#[sqlx::test(migrator = "kpi_db::MIGRATOR")]
async fn import_validation(pool: PgPool) {
    let period = seed(&pool).await;
    let mut dup = daily_targets();
    dup.push(dup[0].clone());
    let r = import_daily_targets(&pool, period, "dup.xlsx", &dup, None).await.unwrap();
    assert_eq!(r.status, "FAILED");
    let saved: i64 = sqlx::query_scalar("select count(*) from daily_store_targets where import_id = $1")
        .bind(r.import_id)
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(saved, 0);
    // a failed import does not replace the current targets
    assert_eq!(load_inputs(&pool, period).await.unwrap().days.len(), 30);

    let mut short = daily_targets();
    short.pop();
    let r = import_daily_targets(&pool, period, "short.xlsx", &short, None).await.unwrap();
    assert_eq!(r.status, "WARNING");
    let calc = generate(&pool, period, None).await.unwrap();
    assert!(calc.warnings.iter().any(|w| matches!(w, Warning::MissingDate { .. })));
    assert_eq!(calc.rows.len(), 14 * 29);
}

/// [S10][S11][S12] Versions never collide or duplicate; replacing an approved month needs
/// confirmation; approved rows stay frozen even after the tree changes.
#[sqlx::test(migrator = "kpi_db::MIGRATOR")]
async fn approval_and_history(pool: PgPool) {
    let period = seed(&pool).await;
    let v1 = generate(&pool, period, None).await.unwrap();
    approve(&pool, v1.id, None, false).await.unwrap();
    let before = load_kpis(&pool, v1.id).await.unwrap();

    // change next calculation's allocation: move thinhnh (21h-7h) into an 18h-4h slot
    let (_, _, mut tree) = so_do_input();
    tree.teams[1].members[0].employee = None;
    tree.teams[1].members[4].employee = Some("thinhnh".into());
    set_tree(&pool, period, &tree).await.unwrap();

    let v2 = generate(&pool, period, None).await.unwrap();
    assert_eq!((v1.version, v2.version), (1, 2));
    let dupes: i64 = sqlx::query_scalar(
        "select count(*) from (select 1 from daily_employee_kpis where calculation_id = $1
         group by employee_id, target_date having count(*) > 1) d",
    )
    .bind(v2.id)
    .fetch_one(&pool)
    .await
    .unwrap();
    assert_eq!(dupes, 0);

    match approve(&pool, v2.id, None, false).await {
        Err(Error::ApprovedExists { approved }) => assert_eq!(approved, v1.id),
        other => panic!("expected ApprovedExists, got {other:?}"),
    }
    approve(&pool, v2.id, None, true).await.unwrap();
    let status: Vec<String> = sqlx::query_scalar("select status from calculation_history where period_id = $1 order by version")
        .bind(period)
        .fetch_all(&pool)
        .await
        .unwrap();
    assert_eq!(status, ["SUPERSEDED", "APPROVED"]);

    // v1 unchanged; v2 reflects the new slot
    assert_eq!(load_kpis(&pool, v1.id).await.unwrap(), before);
    let thinh = |rows: &[DailyEmployeeKpi]| rows.iter().find(|r| r.employee_code == "thinhnh").unwrap().kpi.points_drink;
    assert_close(thinh(&before), 261.0 * 0.11856249999999999, "v1 21h-7h");
    assert_close(thinh(&v2.rows), 261.0 * 0.10506249999999999, "v2 18h-4h");

    // the database itself refuses to edit or delete approved rows
    for sql in [
        "update daily_employee_kpis set bia_drink = 0 where calculation_id = $1",
        "delete from daily_employee_kpis where calculation_id = $1",
        "update employee_allocation_percentages set dt_pct = 0 where calculation_id = $1",
    ] {
        assert!(sqlx::query(sql).bind(v1.id).execute(&pool).await.is_err(), "{sql}");
    }
    let audits: i64 = sqlx::query_scalar("select count(*) from audit_logs where action in ('GENERATE_KPI', 'APPROVE_KPI')")
        .fetch_one(&pool)
        .await
        .unwrap();
    assert_eq!(audits, 4);
}

/// [S6] An active employee missing from the tree gets no invented rows and a warning.
#[sqlx::test(migrator = "kpi_db::MIGRATOR")]
async fn employee_without_allocation_warns(pool: PgPool) {
    let period = seed(&pool).await;
    let store: i64 = sqlx::query_scalar("select id from stores").fetch_one(&pool).await.unwrap();
    let mut e = employees()[2].clone();
    e.code = "newbie".into();
    create_employee(&pool, store, &e).await.unwrap();
    let calc = generate(&pool, period, None).await.unwrap();
    assert!(calc.warnings.contains(&Warning::MissingAllocation {
        employee_code: "newbie".into()
    }));
    assert_eq!(calc.rows.len(), 420);
}

/// Workbook-style setup in one call, then lookups the UI uses; re-importing the same month updates it.
#[sqlx::test(migrator = "kpi_db::MIGRATOR")]
async fn import_month_and_admin_lookups(pool: PgPool) {
    let (params, shifts, tree) = so_do_input();
    let emps = employees();
    let m = import_month(
        &pool,
        "7",
        "ICOOL Dương Bá Trạc",
        &emps,
        &params,
        &shifts,
        &tree,
        &daily_targets(),
        "/x/Chia KPI.xlsx",
    )
    .await
    .unwrap();
    assert!(m.created_period);
    assert_eq!(m.daily.status, "OK");
    assert!(is_imported_file(&pool, "/x/Chia KPI.xlsx").await.unwrap());
    let again = import_month(
        &pool,
        "7",
        "ICOOL Dương Bá Trạc",
        &emps,
        &params,
        &shifts,
        &tree,
        &daily_targets(),
        "/x/b.xlsx",
    )
    .await
    .unwrap();
    assert_eq!(
        (again.store_id, again.period_id, again.created_period),
        (m.store_id, m.period_id, false)
    );
    assert_eq!(list_employees(&pool, m.store_id).await.unwrap().len(), emps.len());
    assert_eq!(list_imports(&pool, m.period_id).await.unwrap().len(), 2);
    let p = &list_periods(&pool, m.store_id).await.unwrap()[0];
    assert_close(p.revenue_target, 3_633_000_000.0, "B1");

    let calc = generate(&pool, m.period_id, None).await.unwrap();
    let calcs = list_calculations(&pool, m.period_id).await.unwrap();
    assert_eq!((calcs[0].id, calcs[0].row_count), (calc.id, 420));

    // edit + deactivate: a deactivated employee drops out of the next generation
    let thinh = list_employees(&pool, m.store_id)
        .await
        .unwrap()
        .into_iter()
        .find(|e| e.code == "thinhnh")
        .unwrap();
    let mut e = emps.iter().find(|e| e.code == "thinhnh").unwrap().clone();
    e.name = "Thịnh".into();
    update_employee(&pool, thinh.id, &e).await.unwrap();
    set_employee_active(&pool, thinh.id, false).await.unwrap();
    let calc2 = generate(&pool, m.period_id, None).await.unwrap();
    assert_eq!(calc2.rows.len(), 390);

    // tree naming an unknown employee is refused before anything is saved
    let mut bad = tree.clone();
    bad.teams[0].leader = Some("ghost".into());
    let err = import_month(&pool, "8", "Khác", &[], &params, &shifts, &bad, &daily_targets(), "c.xlsx")
        .await
        .unwrap_err();
    assert!(err.to_string().contains("sơ đồ cây"), "{err}");
    assert!(find_period(&pool, ensure_store(&pool, "8", "Khác").await.unwrap(), params.month)
        .await
        .unwrap()
        .is_none());
}

/// Backup then restore gives back exactly the same data (approved KPIs included), new rows get
/// fresh ids afterwards, and files that are not a matching backup are refused without changes.
#[sqlx::test(migrator = "kpi_db::MIGRATOR")]
async fn backup_restore_round_trip(pool: PgPool) {
    let period = seed(&pool).await;
    let calc = generate(&pool, period, None).await.unwrap();
    approve(&pool, calc.id, None, false).await.unwrap();
    let before = load_kpis(&pool, calc.id).await.unwrap();

    let file = backup(&pool).await.unwrap();
    let tables = |f: &str| serde_json::from_str::<serde_json::Value>(f).unwrap()["tables"].clone();

    // changes after the backup are rolled back by restore
    create_store(&pool, "99", "Cửa hàng tạm", 24.0).await.unwrap();
    restore(&pool, &file).await.unwrap();
    assert_eq!(tables(&backup(&pool).await.unwrap()), tables(&file));
    assert_eq!(
        load_kpis(&pool, calc.id).await.unwrap(),
        before,
        "approved KPIs restored bit for bit"
    );
    let manager = before
        .iter()
        .find(|r| r.employee_role_name == "QUẢN LÝ" && r.target_date.to_string() == "2026-11-01")
        .unwrap();
    assert_eq!(manager.kpi.get(Metric::BillCount), 55.0, "QUẢN LÝ = 100% store target");

    let max_store: i64 = sqlx::query_scalar("select max(id) from stores").fetch_one(&pool).await.unwrap();
    assert!(create_store(&pool, "98", "Mới", 24.0).await.unwrap() > max_store);

    for bad in ["not json", r#"{"format":"x"}"#] {
        assert!(restore(&pool, bad).await.is_err());
    }
    let old = file.replacen("\"schema_version\" : ", "\"schema_version\" : 1", 1);
    assert!(restore(&pool, &old).await.unwrap_err().to_string().contains("phiên bản"));

    // a backup from an older app version (no monthly_actuals table, no rooms column) still restores
    let mut v: serde_json::Value = serde_json::from_str(&file).unwrap();
    v["schema_version"] = 1.into();
    v["tables"].as_object_mut().unwrap().remove("monthly_actuals");
    for s in v["tables"]["stores"].as_array_mut().unwrap() {
        s.as_object_mut().unwrap().remove("rooms");
    }
    restore(&pool, &v.to_string()).await.unwrap();
    assert_eq!(load_kpis(&pool, calc.id).await.unwrap(), before, "old backup restored");
}

/// The backup table list covers every table of the schema.
#[sqlx::test(migrator = "kpi_db::MIGRATOR")]
async fn backup_covers_all_tables(pool: PgPool) {
    let mut live: Vec<String> = sqlx::query_scalar(
        "select table_name::text from information_schema.tables \
         where table_schema = current_schema() and table_type = 'BASE TABLE' and table_name <> '_sqlx_migrations'",
    )
    .fetch_all(&pool)
    .await
    .unwrap();
    live.sort();
    let mut ours: Vec<String> = TABLES.iter().map(|t| t.to_string()).collect();
    ours.sort();
    assert_eq!(live, ours);
}

/// "Tạo tháng" for a month before the only existing one (11/2026 created after 12/2026 was
/// imported) copies the shift table and tree from that later month; an empty month can copy later.
#[sqlx::test(migrator = "kpi_db::MIGRATOR")]
async fn new_month_copies_setup_from_nearest(pool: PgPool) {
    let nov = seed(&pool).await;
    let src = load_inputs(&pool, nov).await.unwrap();
    let store: i64 = sqlx::query_scalar("select store_id from monthly_kpi_periods where id = $1")
        .bind(nov)
        .fetch_one(&pool)
        .await
        .unwrap();
    let oct_month = chrono::NaiveDate::from_ymd_opt(2026, 10, 1).unwrap();
    assert_eq!(nearest_period(&pool, store, oct_month).await.unwrap(), Some(nov));
    let oct = create_period(
        &pool,
        store,
        &MonthlyParams {
            month: oct_month,
            ..src.params.clone()
        },
    )
    .await
    .unwrap();
    // an empty month, as created by the old app: fixed by copying
    assert!(load_inputs(&pool, oct).await.unwrap().shifts.is_empty());
    copy_setup(&pool, nov, oct).await.unwrap();
    let got = load_inputs(&pool, oct).await.unwrap();
    assert_eq!(got.shifts, src.shifts);
    assert_eq!(got.tree, src.tree);
    // the allocation of the copy matches the source: no "Ca … không có trong bảng ca"
    let a = allocate(&compute_targets(&got.params), &got.params, &got.shifts, &got.tree);
    assert!(a.warnings.is_empty(), "{:?}", a.warnings);
    // a later month prefers the latest earlier one
    let dec_month = chrono::NaiveDate::from_ymd_opt(2026, 12, 1).unwrap();
    assert_eq!(nearest_period(&pool, store, dec_month).await.unwrap(), Some(nov));
}

/// Số phòng, a team added in the app (custom name, any bill rule) and a new shift code survive a save.
#[sqlx::test(migrator = "kpi_db::MIGRATOR")]
async fn rooms_custom_teams_and_shifts_round_trip(pool: PgPool) {
    let nov = seed(&pool).await;
    let mut inp = load_inputs(&pool, nov).await.unwrap();
    assert_eq!(inp.params.rooms, 24.0);
    let params = MonthlyParams {
        rooms: 20.0,
        ..inp.params.clone()
    };
    update_period_params(&pool, nov, &params).await.unwrap();
    inp.shifts.push(ShiftConfig {
        code: "10-20".into(),
        headcount: 0.0,
        pct: 0.0,
        tbb: Some(900_000.0),
    });
    set_shift_configs(&pool, nov, &inp.shifts).await.unwrap();
    inp.tree.teams.push(Team {
        kind: TeamKind::Evening,
        name: "Ca chiều".into(),
        leader: None,
        members: vec![Slot {
            shift: "10-20".into(),
            employee: None,
        }],
    });
    set_tree(&pool, nov, &inp.tree).await.unwrap();

    let got = load_inputs(&pool, nov).await.unwrap();
    assert_eq!(got.params, params);
    assert_eq!(compute_targets(&got.params).bills, params.vong_tua * 30.0 * 20.0);
    assert_eq!(got.shifts, inp.shifts);
    assert_eq!(got.tree, inp.tree);
    let store = list_stores(&pool).await.unwrap();
    assert_eq!(store[0].rooms, 20.0, "the store remembers its room count");
}

/// Nhân viên nghỉ: a transfer saved before day 15 is applied by the next generation; from day 16
/// the month's transfers can no longer be added or removed.
#[sqlx::test(migrator = "kpi_db::MIGRATOR")]
async fn leave_transfers_apply_and_lock_after_15th(pool: PgPool) {
    let nov = seed(&pool).await;
    let d = |s: &str| chrono::NaiveDate::parse_from_str(s, "%Y-%m-%d").unwrap();
    let t = LeaveTransfer {
        from: "thinhnh".into(),
        to: vec!["linhln2885".into(), "namnh4606".into()],
        start: d("2026-11-10"),
        end: d("2026-11-30"),
    };
    let id = add_transfer(&pool, nov, &t, d("2026-11-15")).await.unwrap();
    assert_eq!(list_transfers(&pool, nov).await.unwrap()[0].transfer, t);
    for to in [vec![], vec!["THINHNH".to_string()]] {
        let bad = LeaveTransfer { to, ..t.clone() };
        assert!(
            add_transfer(&pool, nov, &bad, d("2026-11-15")).await.is_err(),
            "no recipient / leaver as recipient"
        );
    }
    let calc = generate(&pool, nov, None).await.unwrap();
    assert!(calc.warnings.is_empty(), "{:?}", calc.warnings);
    let row = |c: &str, day: &str| {
        calc.rows
            .iter()
            .find(|r| r.employee_code.eq_ignore_ascii_case(c) && r.target_date == d(day))
            .unwrap()
            .kpi
    };
    assert_eq!(row("thinhnh", "2026-11-20").bill_count, 0.0);
    assert!(row("thinhnh", "2026-11-09").bill_count > 0.0);

    assert!(
        add_transfer(&pool, nov, &t, d("2026-11-16")).await.is_err(),
        "locked after the 15th"
    );
    assert!(delete_transfer(&pool, id, d("2026-11-16")).await.is_err());

    // a backup from before several recipients keeps its one recipient
    let linh: i64 = sqlx::query_scalar("select id from employees where code = 'linhln2885'")
        .fetch_one(&pool)
        .await
        .unwrap();
    let mut old: serde_json::Value = serde_json::from_str(&backup(&pool).await.unwrap()).unwrap();
    old["schema_version"] = 6.into();
    old["tables"].as_object_mut().unwrap().remove("leave_transfer_recipients");
    old["tables"]["leave_transfers"][0]["to_employee_id"] = linh.into();
    restore(&pool, &old.to_string()).await.unwrap();
    assert_eq!(
        list_transfers(&pool, nov).await.unwrap()[0].transfer.to,
        vec!["linhln2885".to_string()]
    );
    let bad = LeaveTransfer {
        end: d("2026-12-01"),
        ..t.clone()
    };
    assert!(
        add_transfer(&pool, nov, &bad, d("2026-11-01")).await.is_err(),
        "dates must stay in the month"
    );
    delete_transfer(&pool, id, d("2026-11-15")).await.unwrap();
    assert!(list_transfers(&pool, nov).await.unwrap().is_empty());
}

/// Trưởng ca luân chuyển: from the move date the leader has no rows and the other leader's KPI is
/// still the sum of their own team.
#[sqlx::test(migrator = "kpi_db::MIGRATOR")]
async fn leader_move_keeps_the_other_teams(pool: PgPool) {
    let nov = seed(&pool).await;
    let d = |s: &str| chrono::NaiveDate::parse_from_str(s, "%Y-%m-%d").unwrap();
    let (_, _, tree) = so_do_input();
    let led: Vec<_> = tree.teams.iter().filter(|t| t.leader.is_some()).collect();
    let (gone, stay) = (led[0].leader.clone().unwrap(), led[1].leader.clone().unwrap());
    let m = LeaderMove {
        leader: gone.clone(),
        start: d("2026-11-20"),
        members: led[0]
            .members
            .iter()
            .filter_map(|s| s.employee.clone())
            .map(|c| (c, stay.clone()))
            .collect(),
    };
    let id = add_move(&pool, nov, &m).await.unwrap();
    assert!(add_move(&pool, nov, &m).await.is_err(), "one move per leader and month");
    let bad = LeaderMove {
        start: d("2026-12-01"),
        ..m.clone()
    };
    assert!(add_move(&pool, nov, &bad).await.is_err(), "date in the month");
    let mut got = list_moves(&pool, nov).await.unwrap()[0].moved.clone();
    got.members.sort();
    let mut want = m.clone();
    want.members.sort();
    assert_eq!(got, want);

    let calc = generate(&pool, nov, None).await.unwrap();
    let has = |c: &str, day: &str| {
        calc.rows
            .iter()
            .any(|r| r.employee_code.eq_ignore_ascii_case(c) && r.target_date == d(day))
    };
    assert!(has(&gone, "2026-11-19") && !has(&gone, "2026-11-20"));
    let bills = |day: &str, codes: &[String]| -> f64 {
        calc.rows
            .iter()
            .filter(|r| r.target_date == d(day) && codes.iter().any(|c| c.eq_ignore_ascii_case(&r.employee_code)))
            .map(|r| r.kpi.bill_count)
            .sum()
    };
    let members: Vec<String> = led[1].members.iter().filter_map(|s| s.employee.clone()).collect();
    assert!((bills("2026-11-25", std::slice::from_ref(&stay)) - bills("2026-11-25", &members)).abs() < 1e-9);

    // the backup carries the move
    restore(&pool, &backup(&pool).await.unwrap()).await.unwrap();
    assert_eq!(list_moves(&pool, nov).await.unwrap().len(), 1);
    delete_move(&pool, id).await.unwrap();
    assert!(list_moves(&pool, nov).await.unwrap().is_empty());
}

/// Đổi chỗ Mã NV ↔ Sale: every employee with a Sale swaps both; a second swap restores them.
#[sqlx::test(migrator = "kpi_db::MIGRATOR")]
async fn swap_code_and_sale(pool: PgPool) {
    let period = seed(&pool).await;
    let store: i64 = sqlx::query_scalar("select store_id from monthly_kpi_periods where id = $1")
        .bind(period)
        .fetch_one(&pool)
        .await
        .unwrap();
    let before = list_employees(&pool, store).await.unwrap();
    let n = swap_code_sale(&pool, store).await.unwrap();
    assert_eq!(n as usize, before.iter().filter(|e| !e.sale.trim().is_empty()).count());
    let after = list_employees(&pool, store).await.unwrap();
    let b = before.iter().find(|e| !e.sale.trim().is_empty()).unwrap();
    let a = after.iter().find(|e| e.id == b.id).unwrap();
    assert_eq!((a.code.as_str(), a.sale.as_str()), (b.sale.as_str(), b.code.as_str()));
    swap_code_sale(&pool, store).await.unwrap();
    let back = list_employees(&pool, store).await.unwrap();
    assert_eq!(back.iter().find(|e| e.id == b.id).unwrap().code, b.code);
}

/// Sửa chi nhánh: code and name change; a code taken by another store is refused.
#[sqlx::test(migrator = "kpi_db::MIGRATOR")]
async fn update_store_code_and_name(pool: PgPool) {
    let a = create_store(&pool, "7", "Dương Bá Trạc", 24.0).await.unwrap();
    create_store(&pool, "8", "Khác", 24.0).await.unwrap();
    update_store(&pool, a, "7", "ICOOL Dương Bá Trạc").await.unwrap();
    let s = list_stores(&pool).await.unwrap().into_iter().find(|s| s.id == a).unwrap();
    assert_eq!((s.code.as_str(), s.name.as_str()), ("7", "ICOOL Dương Bá Trạc"));
    assert!(update_store(&pool, a, "8", "x").await.is_err(), "code already used");
}

/// What can be created can be deleted: a preview version, a month (approved KPI included), an
/// unused employee, and a whole store. Approved rows stay frozen outside a month delete.
#[sqlx::test(migrator = "kpi_db::MIGRATOR")]
async fn delete_versions_months_employees_and_stores(pool: PgPool) {
    let nov = seed(&pool).await;
    let store: i64 = sqlx::query_scalar("select store_id from monthly_kpi_periods where id = $1")
        .bind(nov)
        .fetch_one(&pool)
        .await
        .unwrap();
    let preview = generate(&pool, nov, None).await.unwrap();
    delete_calculation(&pool, preview.id).await.unwrap();
    let approved = generate(&pool, nov, None).await.unwrap();
    approve(&pool, approved.id, None, false).await.unwrap();
    assert!(delete_calculation(&pool, approved.id).await.is_err(), "approved version stays");
    assert!(
        sqlx::query("delete from daily_employee_kpis").execute(&pool).await.is_err(),
        "still frozen"
    );

    let placed = list_employees(&pool, store).await.unwrap()[0].id;
    assert!(delete_employee(&pool, placed).await.is_err(), "employee with KPI is kept");
    let spare = create_employee(
        &pool,
        store,
        &Employee {
            code: "tam".into(),
            name: "Tạm".into(),
            sale: String::new(),
            role: "PHỤC VỤ".into(),
            store_code: String::new(),
            store_name: String::new(),
        },
    )
    .await
    .unwrap();
    delete_employee(&pool, spare).await.unwrap();

    delete_period(&pool, nov).await.unwrap();
    assert!(list_periods(&pool, store).await.unwrap().is_empty());
    delete_store(&pool, store).await.unwrap();
    assert!(list_stores(&pool).await.unwrap().is_empty());
}

/// Thực đạt: month targets come from the KPI version, actual values are stored and cleared.
#[sqlx::test(migrator = "kpi_db::MIGRATOR")]
async fn monthly_actuals_against_kpi(pool: PgPool) {
    let nov = seed(&pool).await;
    assert!(get_actuals(&pool, nov).await.unwrap().rows.is_empty());
    let calc = generate(&pool, nov, None).await.unwrap();
    let a = get_actuals(&pool, nov).await.unwrap();
    assert_eq!(a.version, Some((calc.version, "PREVIEW".to_string())));
    let manager = &a.rows[0];
    assert!(is_manager(&manager.role), "manager first");
    let days = load_inputs(&pool, nov).await.unwrap().days;
    let store_bills: f64 = days.iter().map(|(_, d)| d.bill_count).sum();
    assert!(
        (manager.target.unwrap().bill_count - store_bills).abs() < 1e-6,
        "manager target = store total"
    );

    set_actual(&pool, nov, manager.employee_id, "bill_count", Some(1500.0))
        .await
        .unwrap();
    assert!(set_actual(&pool, nov, manager.employee_id, "bogus", Some(1.0)).await.is_err());
    assert!(set_actual(&pool, nov, manager.employee_id, "bill_count", Some(-1.0)).await.is_err());
    assert_eq!(get_actuals(&pool, nov).await.unwrap().rows[0].actual["bill_count"], 1500.0);
    set_actual(&pool, nov, manager.employee_id, "bill_count", None).await.unwrap();
    assert!(get_actuals(&pool, nov).await.unwrap().rows[0].actual.is_empty());

    // month-end result file: the Sale column decides (exact, leading zeros kept), Mã NV is the
    // fallback, unknown people are reported
    let sale: String = sqlx::query_scalar("select sale_code from employees where id = $1")
        .bind(manager.employee_id)
        .fetch_one(&pool)
        .await
        .unwrap();
    let other = &a.rows[1];
    let people = [
        ("wrong-code".into(), sale.clone()),
        (manager.code.to_uppercase(), String::new()),
        ("nobody".into(), format!("0{sale}")),
        (manager.code.clone(), other.code.clone()), // Sale typed as the app's employee code
    ];
    let ids = match_employees(&pool, nov, &people).await.unwrap();
    assert_eq!(
        ids,
        vec![Some(manager.employee_id), Some(manager.employee_id), None, Some(other.employee_id)]
    );
    let vals = vec![
        ("bill_count".to_string(), 1901.0),
        ("points_gift".to_string(), 91.3),
        ("points_total".to_string(), 22581.19),
    ];
    save_actuals(&pool, nov, &[(manager.employee_id, vals)]).await.unwrap();
    let got = &get_actuals(&pool, nov).await.unwrap().rows[0].actual;
    assert_eq!(
        (got["bill_count"], got["points_gift"], got["points_total"]),
        (1901.0, 91.3, 22581.19)
    );
    // Trưởng nhóm: actual = the sum of their team's actuals
    let (leader, members): (i64, Vec<i64>) = sqlx::query_as(
        "select l.employee_id, array_agg(m.employee_id order by m.slot_order) from employee_shift_assignments l
         join employee_shift_assignments m on m.period_id = l.period_id and m.team_order = l.team_order
              and m.position = 'MEMBER' and m.employee_id is not null
         where l.period_id = $1 and l.position = 'LEADER' and l.employee_id is not null
         group by l.employee_id limit 1",
    )
    .bind(nov)
    .fetch_one(&pool)
    .await
    .unwrap();
    for (m, v) in members.iter().take(2).zip([100.0, 23.5]) {
        set_actual(&pool, nov, *m, "points_total", Some(v)).await.unwrap();
    }
    set_actual(&pool, nov, leader, "points_total", Some(9999.0)).await.unwrap();
    let rows = get_actuals(&pool, nov).await.unwrap().rows;
    let l = rows.iter().find(|r| r.employee_id == leader).unwrap();
    assert!(l.team_sum);
    assert_eq!(
        l.actual["points_total"], 123.5,
        "typed value of a leader is replaced by the team sum"
    );
    assert!(!rows[0].team_sum, "the manager stays the store actual");

    let bad = vec![("bill_count".to_string(), -1.0)];
    assert!(save_actuals(&pool, nov, &[(manager.employee_id, bad)]).await.is_err());
}

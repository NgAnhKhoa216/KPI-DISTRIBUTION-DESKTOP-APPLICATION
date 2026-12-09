//! Regression tests against the November 2026 `Chia KPI.xlsx` fixtures (docs/phase1/fixtures).
//! Mandatory scenarios from the requirements are labelled `[Sn]`.

use kpi_engine::*;
use serde_json::Value;
use std::collections::HashMap;

mod common;
use common::*;

fn metric(row: &Value, m: Metric) -> f64 {
    f(&row[m.code()])
}

#[test]
fn monthly_targets_match_b1_c2() {
    let (t, ..) = november();
    let e = fixture("expected_so_do.json");
    assert_close(t.revenue, f(&e["B1_target"]), "B1");
    assert_close(t.bills, f(&e["C2_monthly_bills"]), "C2");
}

#[test]
fn shift_table_matches_so_do() {
    let (_, alloc, ..) = november();
    let e = fixture("expected_so_do.json");
    for s in &alloc.shifts {
        let x = &e["shifts"][&s.code];
        assert_close(s.total_pct, f(&x["D"]), &format!("{} D", s.code));
        assert_close(s.revenue_per_employee, f(&x["E"]), &format!("{} E", s.code));
        assert_close(s.revenue_total, f(&x["F"]), &format!("{} F", s.code));
        assert_close(s.tbb, f(&x["G_tbb"]), &format!("{} G", s.code));
    }
}

#[test]
fn tree_nodes_match_so_do() {
    let (_, alloc, ..) = november();
    let e = fixture("expected_so_do.json");
    let named: Vec<_> = alloc.nodes.iter().filter(|n| n.employee.is_some()).collect();
    let expected = e["tree"].as_array().unwrap();
    assert_eq!(named.len(), expected.len());
    for (n, x) in named.iter().zip(expected) {
        let who = x["name"].as_str().unwrap();
        assert_eq!(n.employee.as_deref(), Some(who));
        assert_close(n.dt_pct, f(&x["D"]), &format!("{who} D"));
        assert_close(n.revenue, f(&x["E"]), &format!("{who} E"));
        assert_close(n.bills, f(&x["F"]), &format!("{who} F"));
        match x["G"].as_f64() {
            Some(g) => assert_close(n.bill_pct.unwrap(), g, &format!("{who} G")),
            None => assert!(n.bill_pct.is_none(), "manager has no G"),
        }
    }
}

/// %dt and %bill are separate factors and must each match columns L and M.
#[test]
fn dt_and_bill_percentages_match_l_m() {
    let (_, alloc, ..) = november();
    let e = fixture("expected_so_do.json");
    for x in e["allocation"].as_array().unwrap() {
        let code = x["code"].as_str().unwrap();
        let a = alloc.get(code).unwrap_or_else(|| panic!("no allocation for {code}"));
        assert_close(a.dt_pct, f(&x["dt_pct"]), &format!("{code} %dt"));
        assert_close(a.bill_pct, f(&x["bill_pct"]), &format!("{code} %bill"));
        assert!(!close(a.dt_pct, a.bill_pct), "{code}: %dt and %bill must differ here");
    }
    assert!(alloc.warnings.is_empty(), "{:?}", alloc.warnings);
}

/// [S5] 420 rows x 9 metrics equal the workbook's `KPI target nhân viên ngày`.
#[test]
fn daily_employee_kpi_matches_workbook() {
    let (_, alloc, days, emps) = november();
    let out = generate_daily_kpis(&emps, &days, &alloc.by_code);
    assert!(out.warnings.is_empty(), "{:?}", out.warnings);
    let expected = fixture("expected_daily_employee_kpi.json");
    let expected = expected.as_array().unwrap();
    assert_eq!(out.rows.len(), expected.len());
    for (r, x) in out.rows.iter().zip(expected) {
        assert_eq!(r.target_date.format("%Y-%m-%d").to_string(), x["target_date"]);
        assert_eq!(r.store_code, x["store_code"]);
        assert_eq!(r.store_name, x["store_name"]);
        assert_eq!(r.employee_code, x["employee_code"]);
        assert_eq!(r.employee_name, x["employee_name"]);
        assert_eq!(r.employee_sale, x["employee_sale"]);
        assert_eq!(r.employee_role_name, x["employee_role_name"]);
        assert_eq!(r.tree_rule_warning, x["tree_rule_warning"]);
        for m in Metric::ALL {
            assert_close(
                r.kpi.get(m),
                metric(x, m),
                &format!("{} {} {}", r.employee_code, r.target_date, m.code()),
            );
        }
    }
}

/// [S1][S2] Manager gets exactly 100% of every daily store KPI field, every day.
#[test]
fn manager_gets_full_store_target_every_field() {
    let (_, alloc, days, emps) = november();
    let out = generate_daily_kpis(&emps, &days, &alloc.by_code);
    let cases = fixture("manager_rule_cases.json");
    let cases = cases.as_array().unwrap();
    assert_eq!(cases.len(), 30);
    for c in cases {
        let row = out
            .rows
            .iter()
            .find(|r| r.employee_code == c["employee_code"] && r.target_date == date(c["date"].as_str().unwrap()))
            .unwrap();
        for m in Metric::ALL {
            // exact equality: no factor may touch the manager's numbers
            assert_eq!(row.kpi.get(m), metric(&c["expected"], m), "{} {}", row.target_date, m.code());
        }
    }
    // the example table from the requirements, 01/11/2026
    let first = &out.rows[0];
    assert_eq!(first.employee_role_name, MANAGER_ROLE);
    let k = &first.kpi;
    assert_eq!(
        (
            k.points_drink,
            k.points_food,
            k.points_combo,
            k.points_gift,
            k.bill_count,
            k.qty_drink
        ),
        (261.0, 168.0, 291.0, 3.0, 55.0, 689.0)
    );
}

/// [S1][S2] Rule B wins even when an allocation exists for the manager, and two managers both get 100%.
#[test]
fn manager_rule_ignores_allocation_and_is_never_split() {
    let day = &daily_targets()[0];
    let fake = EmployeeAllocation {
        dt_pct: 0.1,
        bill_pct: 0.2,
    };
    let mut a = employees()[0].clone();
    a.code = "qla".into();
    let mut b = a.clone();
    b.code = "qlb".into();
    let full = KpiValues::manager(day);
    assert_eq!(employee_daily_kpi(day, &a, Some(&fake)).unwrap(), full);
    assert_eq!(employee_daily_kpi(day, &b, None).unwrap(), full);
    for m in Metric::ALL {
        let expected = match m {
            Metric::BillCount => day.bill_count,
            Metric::PointsDrink => day.points_drink,
            Metric::PointsCombo => day.points_combo,
            Metric::PointsGift => day.points_gift,
            Metric::PointsFood => day.points_food,
            Metric::QtyDrink => day.qty_drink,
            Metric::QtyCombo => day.qty_combo_night + day.qty_combo_morning + day.qty_combo_regular,
            Metric::QtyGift => day.qty_gift,
            Metric::QtyFood => day.qty_food,
        };
        assert_eq!(full.get(m), expected, "{}", m.code());
    }
    // role text from Excel may come decomposed (NFD), lower-case or padded
    let mut c = a.clone();
    c.role = " quản lý ".chars().collect::<String>();
    assert!(is_manager(&c.role));
    assert!(is_manager("QUA\u{309}N LY\u{301}"));
    assert!(!is_manager("GIÁM SÁT"));
}

/// [S3][S4] Normal employee: %dt on points/quantities, %bill on bill count (never %dt).
#[test]
fn normal_employee_uses_dt_and_bill_pct() {
    let (_, alloc, days, emps) = november();
    let thinh = emps.iter().find(|e| e.code == "thinhnh").unwrap();
    let a = alloc.get("thinhnh").unwrap();
    let k = employee_daily_kpi(&days[0], thinh, Some(a)).unwrap();
    assert_close(k.bill_count, 55.0 * 0.10238184159693593, "bill uses %bill");
    assert!(!close(k.bill_count, 55.0 * a.dt_pct), "bill must not use %dt");
    assert_close(k.points_drink, 261.0 * 0.11856249999999999, "drink uses %dt");
}

/// D1 (kept as sheet, confirmed 04/12/2026): normal GIFT_QTY reads Điểm QUÀ (R), manager reads Sản lượng QUÀ (Q).
#[test]
fn d1_gift_qty_source_is_locked() {
    let mut day = daily_targets()[0].clone();
    day.qty_gift = 7.0;
    day.points_gift = 3.0;
    let a = EmployeeAllocation {
        dt_pct: 0.5,
        bill_pct: 0.25,
    };
    assert_eq!(KpiValues::normal(&day, &a).qty_gift, 1.5);
    assert_eq!(KpiValues::manager(&day).qty_gift, 7.0);
}

/// [S6] Missing allocation for a non-manager is a warning and produces no row with invented numbers.
#[test]
fn missing_allocation_warns() {
    let (_, alloc, days, mut emps) = november();
    let mut ghost = emps[2].clone();
    ghost.code = "ghost".into();
    emps.push(ghost);
    let out = generate_daily_kpis(&emps, &days, &alloc.by_code);
    assert_eq!(out.rows.len(), 420);
    assert!(out.warnings.contains(&Warning::MissingAllocation {
        employee_code: "ghost".into()
    }));
}

/// [S7] Same employee twice in the tree is detected; first occurrence wins like VLOOKUP.
#[test]
fn duplicate_tree_assignment_detected() {
    let (params, shifts, mut tree) = so_do_input();
    tree.teams[2].members[4].employee = Some("THINHNH".into());
    let alloc = allocate(&compute_targets(&params), &params, &shifts, &tree);
    assert!(alloc.warnings.contains(&Warning::DuplicateAssignment {
        employee_code: "thinhnh".into()
    }));
    assert_close(alloc.get("thinhnh").unwrap().dt_pct, 0.11856249999999999, "first match");
}

/// [S8] Missing, duplicate and out-of-month daily targets are reported.
#[test]
fn daily_target_problems_detected() {
    let mut days = daily_targets();
    days.remove(4); // 2026-11-05
    days.push(days[0].clone());
    let mut stray = days[1].clone();
    stray.date = date("2026-12-01");
    stray.bill_count = f64::NAN;
    days.push(stray);
    let w = validate_daily_targets(date("2026-11-01"), &days);
    assert!(w.contains(&Warning::MissingDate { date: date("2026-11-05") }));
    assert!(w.contains(&Warning::DuplicateDate { date: date("2026-11-01") }));
    assert!(w.contains(&Warning::DateOutsideMonth { date: date("2026-12-01") }));
    assert!(w.iter().any(|x| matches!(x, Warning::InvalidNumber { field: "bill_count", .. })));
    assert!(validate_daily_targets(date("2026-11-01"), &daily_targets()).is_empty());
}

/// [S9] Month boundaries: B1/C2 use DAY(EOMONTH) for 28/29/30/31-day months.
#[test]
fn month_lengths() {
    for (m, days) in [("2026-02-01", 28), ("2028-02-01", 29), ("2026-11-01", 30), ("2026-12-01", 31)] {
        let p = MonthlyParams {
            month: date(m),
            vong_tua: 2.0,
            tbb: 1000.0,
            qua: 5.0,
            rooms: 24.0,
        };
        assert_eq!(days_in_month(p.month), days);
        let t = compute_targets(&p);
        assert_eq!(t.bills, 2.0 * days as f64 * 24.0);
        assert_eq!(t.revenue, days as f64 * 2.0 * 1000.0 * 24.0 + 5.0);
        // tổng bill = vòng tua × số phòng × số ngày
        let t = compute_targets(&MonthlyParams { rooms: 18.0, ..p.clone() });
        assert_eq!(t.bills, 2.0 * 18.0 * days as f64);
        assert_eq!(t.revenue, t.bills * 1000.0 + 5.0);
    }
    let mut feb = daily_targets();
    feb.truncate(28);
    for (i, d) in feb.iter_mut().enumerate() {
        d.date = date("2026-02-01") + chrono::Days::new(i as u64);
    }
    assert!(validate_daily_targets(date("2026-02-01"), &feb).is_empty());
}

/// [S10] Duplicate employees or dates in the input never create duplicate employee/date rows.
#[test]
fn no_duplicate_rows() {
    let (_, alloc, mut days, mut emps) = november();
    days.push(days[3].clone());
    emps.push(emps[5].clone());
    let out = generate_daily_kpis(&emps, &days, &alloc.by_code);
    assert_eq!(out.rows.len(), 420);
    let mut seen = std::collections::HashSet::new();
    assert!(out
        .rows
        .iter()
        .all(|r| seen.insert((r.employee_code.to_lowercase(), r.target_date))));
    assert!(out.warnings.contains(&Warning::DuplicateEmployee {
        employee_code: emps[5].code.to_lowercase()
    }));
    assert!(out.warnings.contains(&Warning::DuplicateDate { date: days[3].date }));
}

/// Tree checks: shares must total 100%; daily sums must match B1/C2.
#[test]
fn consistency_checks() {
    let (t, alloc, days, _) = november();
    assert!(check_month_totals(&t, &days).is_empty());
    let (params, mut shifts, tree) = so_do_input();
    shifts.iter_mut().find(|s| s.code == "21-7").unwrap().pct = 0.2;
    let bad = allocate(&compute_targets(&params), &params, &shifts, &tree);
    assert!(bad.warnings.iter().any(|w| matches!(w, Warning::TreeTotalNot100 { .. })));
    let mut fewer = days.clone();
    fewer[0].bill_count += 1.0;
    assert!(matches!(check_month_totals(&t, &fewer)[..], [Warning::BillTotalMismatch { .. }]));
    let _: HashMap<_, _> = alloc.by_code; // allocations are keyed by lower-case code
}

/// Nhân viên nghỉ: their KPI on the leave days is split evenly among the recipients; other days
/// and the manager are untouched, and the store total is preserved.
#[test]
fn leave_transfer_moves_kpi_to_replacement() {
    let (_, alloc, days, emps) = november();
    let before = generate_daily_kpis(&emps, &days, &alloc.by_code).rows;
    let mut rows = before.clone();
    let t = LeaveTransfer {
        from: "THINHNH".into(),
        to: vec!["linhln2885".into(), "namnh4606".into(), "thinhnh".into()],
        start: date("2026-11-10"),
        end: date("2026-11-12"),
    };
    assert!(apply_leave_transfers(&mut rows, std::slice::from_ref(&t)).is_empty());
    let get = |rs: &[DailyEmployeeKpi], c: &str, d: &str| {
        rs.iter()
            .find(|r| r.employee_code.eq_ignore_ascii_case(c) && r.target_date == date(d))
            .unwrap()
            .kpi
    };
    let total = |rs: &[DailyEmployeeKpi]| rs.iter().map(|r| r.kpi.get(Metric::BillCount)).sum::<f64>();
    assert!((total(&rows) - total(&before)).abs() < 1e-6, "nothing lost or created");
    for m in Metric::ALL {
        let half = get(&before, "thinhnh", "2026-11-11").get(m) / 2.0;
        assert_eq!(get(&rows, "thinhnh", "2026-11-11").get(m), 0.0);
        for to in ["linhln2885", "namnh4606"] {
            assert_eq!(
                get(&rows, to, "2026-11-11").get(m),
                get(&before, to, "2026-11-11").get(m) + half,
                "split evenly, the leaver is not a recipient"
            );
        }
        assert_eq!(
            get(&rows, "thinhnh", "2026-11-13").get(m),
            get(&before, "thinhnh", "2026-11-13").get(m)
        );
    }
    let manager = before
        .iter()
        .find(|r| is_manager(&r.employee_role_name))
        .unwrap()
        .employee_code
        .clone();
    let bad = LeaveTransfer { from: manager, ..t };
    assert_eq!(
        apply_leave_transfers(&mut rows, &[bad]).len(),
        1,
        "the manager's 100% is never moved"
    );
    assert_eq!(transfer_deadline(date("2026-11-01")), date("2026-11-15"));
}

/// Trưởng nhóm = the sum of their team every day; a member's leave days moved to another team
/// drop out of the leader too, and a leader is never a leave recipient.
#[test]
fn team_leader_is_the_sum_of_the_team_after_leave() {
    let (_, alloc, days, emps) = november();
    let (_, _, tree) = so_do_input();
    let before = generate_daily_kpis(&emps, &days, &alloc.by_code).rows;
    let team = tree
        .teams
        .iter()
        .find(|t| t.leader.is_some() && t.members.iter().any(|s| s.employee.is_some()))
        .unwrap();
    let other = tree.teams.iter().find(|t| t.leader != team.leader && t.leader.is_some()).unwrap();
    let leader = team.leader.clone().unwrap();
    let member = team.members.iter().find_map(|s| s.employee.clone()).unwrap();
    let elsewhere = other.members.iter().find_map(|s| s.employee.clone()).unwrap();
    let kpi = |rs: &[DailyEmployeeKpi], c: &str, d: &str| {
        rs.iter()
            .find(|r| r.employee_code.eq_ignore_ascii_case(c) && r.target_date == date(d))
            .unwrap()
            .kpi
            .get(Metric::PointsDrink)
    };
    let team_sum = |rs: &[DailyEmployeeKpi], d: &str| {
        team.members
            .iter()
            .filter_map(|s| s.employee.as_deref())
            .map(|c| kpi(rs, c, d))
            .sum::<f64>()
    };

    let mut rows = before.clone();
    let t = LeaveTransfer {
        from: member.clone(),
        to: vec![elsewhere.clone(), leader.clone()],
        start: date("2026-11-10"),
        end: date("2026-11-12"),
    };
    assert!(apply_leave_and_teams(&mut rows, &[t], &tree, &[]).is_empty());
    for d in ["2026-11-09", "2026-11-11"] {
        assert!(
            (kpi(&rows, &leader, d) - team_sum(&rows, d)).abs() < 1e-9,
            "leader = team sum on {d}"
        );
    }
    assert!(
        (kpi(&rows, &leader, "2026-11-11") - (kpi(&before, &leader, "2026-11-11") - kpi(&before, &member, "2026-11-11"))).abs() < 1e-6,
        "the member's leave day left the leader"
    );
    assert!(
        (kpi(&rows, &elsewhere, "2026-11-11") - kpi(&before, &elsewhere, "2026-11-11") - kpi(&before, &member, "2026-11-11")).abs() < 1e-9,
        "all of it went to the only non-leader recipient"
    );
}

#[test]
fn moved_leader_team_goes_to_the_other_leaders_from_the_move_date() {
    let (_, alloc, days, emps) = november();
    let (_, _, tree) = so_do_input();
    let before = generate_daily_kpis(&emps, &days, &alloc.by_code).rows;
    let led: Vec<_> = tree.teams.iter().filter(|t| t.leader.is_some()).collect();
    assert!(led.len() >= 2, "fixture has two teams with a leader");
    let (gone, stay) = (led[0].leader.clone().unwrap(), led[1].leader.clone().unwrap());
    let moved: Vec<String> = led[0].members.iter().filter_map(|s| s.employee.clone()).collect();
    let kept: Vec<String> = led[1].members.iter().filter_map(|s| s.employee.clone()).collect();
    let kpi = |rs: &[DailyEmployeeKpi], c: &str, d: &str| {
        rs.iter()
            .find(|r| r.employee_code.eq_ignore_ascii_case(c) && r.target_date == date(d))
            .map(|r| r.kpi.get(Metric::BillCount))
    };
    let sum = |rs: &[DailyEmployeeKpi], cs: &[String], d: &str| cs.iter().filter_map(|c| kpi(rs, c, d)).sum::<f64>();

    let mut rows = before.clone();
    let m = LeaderMove {
        leader: gone.clone(),
        start: date("2026-11-16"),
        members: moved.iter().map(|c| (c.clone(), stay.clone())).collect(),
    };
    assert!(apply_leave_and_teams(&mut rows, &[], &tree, &[m]).is_empty());
    assert!(kpi(&rows, &gone, "2026-11-15").is_some(), "still here the day before");
    assert!(kpi(&rows, &gone, "2026-11-16").is_none(), "no KPI here from the move date");
    let close = |a: f64, b: f64| (a - b).abs() < 1e-9;
    assert!(close(kpi(&rows, &gone, "2026-11-15").unwrap(), sum(&rows, &moved, "2026-11-15")));
    assert!(close(kpi(&rows, &stay, "2026-11-15").unwrap(), sum(&rows, &kept, "2026-11-15")));
    let all: Vec<String> = kept.iter().chain(&moved).cloned().collect();
    assert!(
        close(kpi(&rows, &stay, "2026-11-16").unwrap(), sum(&rows, &all, "2026-11-16")),
        "the other leader sums both teams from the move date"
    );
    assert_eq!(rows.len(), before.len() - 15, "the moved leader loses 15 days (16-30/11)");
}

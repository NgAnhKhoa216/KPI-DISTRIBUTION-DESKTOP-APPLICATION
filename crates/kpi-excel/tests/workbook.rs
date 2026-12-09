//! Regression: reading the November 2026 workbook gives exactly the Phase 1 fixtures, and the
//! exported template reads back cell for cell.

#[path = "../../kpi-engine/tests/common/mod.rs"]
mod common;

use calamine::{open_workbook_auto, Data, Reader};
use common::*;
use kpi_engine::*;
use kpi_excel::*;
use std::path::PathBuf;

fn workbook() -> PathBuf {
    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/data/Chia KPI.xlsx")
}

#[test]
fn reads_so_do_like_fixture() {
    let wb = read_workbook(&workbook(), &Default::default()).unwrap();
    let (params, mut shifts, tree) = so_do_input();
    assert_eq!(wb.params, params);
    shifts.sort_by_key(|s| ["9-19", "12-22", "14-24", "18-4", "21-7"].iter().position(|c| *c == s.code));
    assert_eq!(wb.shifts, shifts, "G10/G11 formulas must read as derived (None)");
    assert_eq!(wb.tree, tree);
}

#[test]
fn reads_daily_targets_and_employees_like_fixture() {
    let wb = read_workbook(&workbook(), &Default::default()).unwrap();
    assert!(wb.daily.issues.is_empty(), "{:?}", wb.daily.issues);
    assert_eq!(wb.daily.days, daily_targets());
    assert_eq!(wb.employees, employees());
    assert_eq!(wb.store_code.as_deref(), Some("7"));
    let alone = read_daily_targets(&workbook(), &Default::default()).unwrap();
    assert_eq!(alone.days, wb.daily.days);
}

#[test]
fn shift_labels() {
    assert_eq!(shift_code("Ca 9h - 19h").as_deref(), Some("9-19"));
    assert_eq!(shift_code("PV (21h-7h)").as_deref(), Some("21-7"));
    assert_eq!(shift_code("PV (09h-19h)").as_deref(), Some("9-19"));
    assert_eq!(shift_code("Ca sáng"), None);
}

#[test]
fn export_round_trip() {
    let wb = read_workbook(&workbook(), &Default::default()).unwrap();
    let targets = compute_targets(&wb.params);
    let alloc = allocate(&targets, &wb.params, &wb.shifts, &wb.tree);
    let gen = generate_daily_kpis(&wb.employees, &wb.daily.days, &alloc.by_code);
    assert_eq!(gen.rows.len(), 420);

    let dir = std::env::temp_dir().join(format!("kpi-excel-test-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let out = dir.join("kpi.xlsx");
    write_kpi_template(&out, "ICOOL Dương Bá Trạc", wb.params.month, &gen.rows).unwrap();
    let mut x = open_workbook_auto(&out).unwrap();
    let r = x.worksheet_range("KPI target nhân viên ngày").unwrap();
    let row = |i: u32| -> Vec<Data> { (0..17).map(|c| r.get_value((i, c)).cloned().unwrap_or(Data::Empty)).collect() };
    assert_eq!(row(5).iter().map(|d| d.to_string()).collect::<Vec<_>>(), OUTPUT_HEADERS);
    assert_eq!(row(6).iter().map(|d| d.to_string()).collect::<Vec<_>>(), OUTPUT_CODES);
    // first data row = manager, day 1: 100% of the store target (Rule B)
    let first = row(7);
    assert_eq!(first[0], Data::String("2026-11-01".into()));
    assert_eq!(first[1], Data::String("7".into()));
    assert_eq!(first[5], Data::String("0150".into()));
    assert_eq!(first[6], Data::String("QUẢN LÝ".into()));
    assert_eq!(first[7], Data::Float(55.0));
    assert_eq!(first[8], Data::Float(261.0));
    for (i, g) in gen.rows.iter().enumerate() {
        let got = row(7 + i as u32);
        for (j, m) in Metric::ALL.iter().enumerate() {
            assert_eq!(got[7 + j], Data::Float((g.kpi.get(*m) * 100.0).round() / 100.0), "row {i} {:?}", m);
        }
    }

    let sum = dir.join("summary.xlsx");
    write_monthly_summary(&sum, "ICOOL Dương Bá Trạc", wb.params.month, &gen.rows).unwrap();
    let mut s = open_workbook_auto(&sum).unwrap();
    let r = s.worksheet_range("Tổng hợp tháng").unwrap();
    assert_eq!(r.get_value((3, 0)), Some(&Data::String("phonght".into())));
    assert_eq!(r.get_value((3, 4)), Some(&Data::Float(30.0)));
    let bills: f64 = wb.daily.days.iter().map(|d| d.bill_count).sum();
    assert_eq!(
        r.get_value((3, 5)),
        Some(&Data::Float(bills)),
        "manager month bills = store month bills"
    );
    std::fs::remove_dir_all(dir).ok();
}

#[test]
fn bad_files_give_clear_errors() {
    let dir = std::env::temp_dir().join(format!("kpi-excel-bad-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let p = dir.join("x.xls");
    std::fs::write(&p, b"not excel").unwrap();
    let e = read_workbook(&p, &Default::default()).unwrap_err().to_string();
    assert!(e.contains(".xlsx"), "{e}");
    std::fs::remove_dir_all(dir).ok();
}

/// Phase 4 final check: the exported template equals the original sheet `KPI target nhân viên ngày`
/// of the November 2026 workbook, cell for cell (A1:Q427). Text cells must match exactly and stay
/// text; numbers must match the workbook's cached formula results.
#[test]
fn export_matches_original_sheet() {
    let wb = read_workbook(&workbook(), &Default::default()).unwrap();
    let targets = compute_targets(&wb.params);
    let alloc = allocate(&targets, &wb.params, &wb.shifts, &wb.tree);
    let gen = generate_daily_kpis(&wb.employees, &wb.daily.days, &alloc.by_code);

    let dir = std::env::temp_dir().join(format!("kpi-excel-orig-{}", std::process::id()));
    std::fs::create_dir_all(&dir).unwrap();
    let out = dir.join("kpi.xlsx");
    write_kpi_template(&out, "ICOOL Dương Bá Trạc", wb.params.month, &gen.rows).unwrap();

    let sheet = "KPI target nhân viên ngày";
    let orig = open_workbook_auto(workbook()).unwrap().worksheet_range(sheet).unwrap();
    let ours = open_workbook_auto(&out).unwrap().worksheet_range(sheet).unwrap();
    // empty and "" are the same cell to the importer
    let norm = |d: Option<&Data>| match d {
        None | Some(Data::Empty) => Data::String(String::new()),
        Some(Data::Int(i)) => Data::Float(*i as f64),
        Some(d) => d.clone(),
    };
    let mut cells = 0;
    for r in 0..427u32 {
        for c in 0..17u32 {
            let (a, b) = (norm(orig.get_value((r, c))), norm(ours.get_value((r, c))));
            match (&a, &b) {
                (Data::Float(x), Data::Float(y)) => {
                    // the app keeps 2 decimals, as the store's import template does
                    assert!((x - y).abs() <= 0.005 + 1e-9, "{r},{c}: excel {x} app {y}")
                }
                _ => assert_eq!(a, b, "cell row {} col {}", r + 1, c + 1),
            }
            cells += 1;
        }
    }
    assert_eq!(cells, 427 * 17);
    assert_eq!(ours.height(), orig.height(), "no extra rows");
    std::fs::remove_dir_all(dir).ok();
}

/// December 2026 workbook from the store: `Taget ngay` headers renamed ("SL combo khuya",
/// "Điểm NH", "Điểm bắp", lower case). Columns are still found, by name or by position.
#[test]
fn renamed_headers_still_import() {
    let p = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/data/Chia KPI 2026-12.xlsx");
    let wb = read_workbook(&p, &Default::default()).unwrap();
    assert!(wb.daily.issues.is_empty(), "{:?}", wb.daily.issues);
    assert_eq!(wb.daily.days.len(), 31);
    let how = |f: &str| wb.daily.columns.iter().find(|m| m.field == f).unwrap().clone();
    assert_eq!(how("Sản lượng COMBO KHUYA").how, "tên");
    assert_eq!(how("Sản lượng COMBO KHUYA").header, "SL combo khuya");
    assert_eq!(how("Điểm NGÀNH HÀNG").how, "tên");
    assert_eq!(how("Điểm BẮP RANG BƠ").how, "vị trí");
    assert_eq!(how("Điểm BẮP RANG BƠ").col, Some(22));
    let d1 = &wb.daily.days[0];
    assert_eq!((d1.points_drink, d1.points_food, d1.points_combo), (135.0, 81.0, 141.0));
    assert_eq!(wb.params.month.to_string(), "2026-12-01");
}

/// Columns moved: name matching wins over position, and a user's choice wins over both.
#[test]
fn column_choice_and_moved_columns() {
    let w = |i: u32, h: &str| (i, h.to_string());
    let headers = vec![w(0, "Ngày"), w(1, "Chi nhánh"), w(2, "Số bill"), w(3, "Cột lạ")];
    let mut aliases = ColumnAliases::new();
    aliases.insert("Doanh thu tổng".into(), "Cột lạ".into());
    let m = match_columns(&headers, 0, &aliases);
    let get = |f: &str| m.iter().find(|x| x.field == f).unwrap();
    assert_eq!((get("Số bill").col, get("Số bill").how.as_str()), (Some(2), "tên"));
    assert_eq!(
        (get("Doanh thu tổng").col, get("Doanh thu tổng").how.as_str()),
        (Some(3), "đã chọn")
    );
    // col 2 (C) is taken by name, col 3 by choice: nothing left for the rest
    assert_eq!(get("Doanh thu ngành hàng").col, None);
    assert_eq!(key("SL  Combo   KHUYA"), key("Sản lượng COMBO KHUYA"));
    assert_eq!(col_letter(0), "A");
    assert_eq!(col_letter(27), "AB");
}

#[test]
fn reads_month_end_results() {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/data/kpi-nhan-vien-theo-thang.xlsx");
    let res = read_month_results(&path).unwrap();
    assert_eq!(res.store, "ICOOL Mẫu");
    assert_eq!(res.month, chrono::NaiveDate::from_ymd_opt(2026, 11, 1));
    // 22 people, 8 with no sales at all (security, cleaning, technicians...) are skipped
    assert_eq!(res.rows.len(), 14);
    let m = &res.rows[0];
    assert_eq!(
        (m.code.as_str(), m.sale.as_str(), m.name.as_str()),
        ("nv01", "0001", "NHÂN VIÊN 01")
    );
    let v: std::collections::HashMap<_, _> = m.values.iter().cloned().collect();
    assert_eq!(v["bill_count"], 1901.0);
    assert_eq!(v["points_drink"], 9046.9);
    assert_eq!(v["points_combo"], 8216.0);
    assert_eq!(v["points_food"], 5128.9);
    assert_eq!(v["points_gift"], 91.3);
    // 9046.9 + 8216 + 5128.9 + 91.3 + bill thêm 79.5 + OUTSIDE 8.59; the report's 22581.19
    // also counts khen (10), which is left out
    assert_eq!(v["points_total"], 22571.19);
    assert!(read_month_results(&workbook()).is_err(), "the KPI workbook is not a result report");
}

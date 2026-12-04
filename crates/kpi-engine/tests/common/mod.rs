//! Loaders for the Phase 1 fixtures (docs/phase1/fixtures), shared by the engine and DB tests.
#![allow(dead_code)]

use chrono::NaiveDate;
use kpi_engine::*;
use serde_json::Value;

pub fn fixture(name: &str) -> Value {
    let path = format!("{}/../../docs/phase1/fixtures/{name}", env!("CARGO_MANIFEST_DIR"));
    serde_json::from_str(&std::fs::read_to_string(path).unwrap()).unwrap()
}

pub fn f(v: &Value) -> f64 {
    v.as_f64().unwrap()
}

pub fn date(s: &str) -> NaiveDate {
    NaiveDate::parse_from_str(s, "%Y-%m-%d").unwrap()
}

/// Relative tolerance 1e-9, as stated in FORMULA_SPEC.md section 7.
pub fn close(a: f64, b: f64) -> bool {
    (a - b).abs() <= 1e-9 * a.abs().max(b.abs()).max(1.0)
}

pub fn assert_close(a: f64, b: f64, what: &str) {
    assert!(close(a, b), "{what}: got {a}, expected {b}");
}

/// Builds the engine inputs from `input_so_do.json` (workbook rows 7-11 and 16-32).
pub fn so_do_input() -> (MonthlyParams, Vec<ShiftConfig>, Tree) {
    let s = fixture("input_so_do.json");
    let params = MonthlyParams {
        month: date(s["month"].as_str().unwrap()),
        vong_tua: f(&s["vong_tua"]),
        tbb: f(&s["tbb"]),
        qua: f(&s["qua"]),
        rooms: DEFAULT_ROOMS,
    };
    let shifts = s["shifts"]
        .as_object()
        .unwrap()
        .iter()
        .map(|(code, v)| ShiftConfig {
            code: code.clone(),
            headcount: f(&v["count"]),
            pct: f(&v["pct"]),
            tbb: v["tbb_input"].as_f64(),
        })
        .collect();
    let mut tree = Tree {
        manager: None,
        teams: vec![],
    };
    for n in s["tree"].as_array().unwrap() {
        let name = n["name"].as_str().map(str::to_string);
        let slot = n["slot"].as_str().unwrap();
        match n["section"].as_str().unwrap() {
            "Tổng" => tree.manager = name,
            section if slot.starts_with("Trưởng ca") => tree.teams.push(Team {
                kind: match section {
                    "Ca sáng" => TeamKind::Morning,
                    "Ca tối" => TeamKind::Evening,
                    _ => TeamKind::Night,
                },
                name: section.to_string(),
                leader: name,
                members: vec![],
            }),
            _ => tree.teams.last_mut().unwrap().members.push(Slot {
                shift: n["shift"].as_str().unwrap().to_string(),
                employee: name,
            }),
        }
    }
    (params, shifts, tree)
}

pub fn daily_targets() -> Vec<DailyStoreTarget> {
    fixture("input_daily_targets.json")
        .as_array()
        .unwrap()
        .iter()
        .map(|d| DailyStoreTarget {
            date: date(d["date"].as_str().unwrap()),
            revenue_total: f(&d["C"]),
            revenue_category: f(&d["D"]),
            revenue_combo: f(&d["E"]),
            points_drink: f(&d["F"]),
            points_food: f(&d["G"]),
            points_combo: f(&d["H"]),
            points_combo_night: f(&d["I"]),
            points_combo_morning: f(&d["J"]),
            points_combo_regular: f(&d["K"]),
            qty_combo_night: f(&d["L"]),
            qty_combo_morning: f(&d["M"]),
            qty_combo_regular: f(&d["N"]),
            qty_food: f(&d["O"]),
            qty_drink: f(&d["P"]),
            qty_gift: f(&d["Q"]),
            points_gift: f(&d["R"]),
            points_category: f(&d["S"]),
            bill_count: f(&d["T"]),
            points_ice_cream: f(&d["U"]),
            points_pizza: f(&d["V"]),
            points_popcorn: f(&d["W"]),
        })
        .collect()
}

pub fn employees() -> Vec<Employee> {
    fixture("input_employees.json")
        .as_array()
        .unwrap()
        .iter()
        .map(|e| Employee {
            code: e["code"].as_str().unwrap().into(),
            name: e["name"].as_str().unwrap().into(),
            sale: e["sale"].as_str().unwrap().into(),
            role: e["role"].as_str().unwrap().into(),
            store_code: e["store_code"].as_str().unwrap().into(),
            store_name: e["store_name"].as_str().unwrap().into(),
        })
        .collect()
}

pub fn november() -> (MonthlyTargets, AllocationResult, Vec<DailyStoreTarget>, Vec<Employee>) {
    let (params, shifts, tree) = so_do_input();
    let targets = compute_targets(&params);
    let alloc = allocate(&targets, &params, &shifts, &tree);
    (targets, alloc, daily_targets(), employees())
}

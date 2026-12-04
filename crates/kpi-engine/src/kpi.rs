use crate::{DailyStoreTarget, Employee, EmployeeAllocation, Warning};
use chrono::NaiveDate;
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use unicode_normalization::UnicodeNormalization;

pub const MANAGER_ROLE: &str = "QUẢN LÝ";

/// Rule B applies to role `QUẢN LÝ`. Excel text may be NFD, padded or lower-case, so compare normalized.
pub fn is_manager(role: &str) -> bool {
    role.nfc().collect::<String>().trim().to_uppercase() == MANAGER_ROLE
}

/// The 9 output metrics of `KPI target nhân viên ngày` (columns H..P), in sheet order.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum Metric {
    BillCount,
    PointsDrink,
    PointsCombo,
    PointsGift,
    PointsFood,
    QtyDrink,
    QtyCombo,
    QtyGift,
    QtyFood,
}

impl Metric {
    pub const ALL: [Metric; 9] = [
        Metric::BillCount,
        Metric::PointsDrink,
        Metric::PointsCombo,
        Metric::PointsGift,
        Metric::PointsFood,
        Metric::QtyDrink,
        Metric::QtyCombo,
        Metric::QtyGift,
        Metric::QtyFood,
    ];

    /// Import column code (row 7 of the output sheet).
    pub fn code(self) -> &'static str {
        match self {
            Metric::BillCount => "bill_count_target",
            Metric::PointsDrink => "BIA_DRINK",
            Metric::PointsCombo => "COMBO",
            Metric::PointsGift => "GIFT",
            Metric::PointsFood => "FOOD",
            Metric::QtyDrink => "BIA_DRINK_QTY",
            Metric::QtyCombo => "COMBO_QTY",
            Metric::QtyGift => "GIFT_QTY",
            Metric::QtyFood => "FOOD_QTY",
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct KpiValues {
    pub bill_count: f64,
    pub points_drink: f64,
    pub points_combo: f64,
    pub points_gift: f64,
    pub points_food: f64,
    pub qty_drink: f64,
    pub qty_combo: f64,
    pub qty_gift: f64,
    pub qty_food: f64,
}

impl KpiValues {
    /// Rule B (rows 8-37): the store target itself, no factor.
    pub fn manager(d: &DailyStoreTarget) -> Self {
        KpiValues {
            bill_count: d.bill_count,     // T
            points_drink: d.points_drink, // F
            points_combo: d.points_combo, // H
            points_gift: d.points_gift,   // R
            points_food: d.points_food,   // G
            qty_drink: d.qty_drink,       // P
            qty_combo: d.qty_combo(),     // SUM(L:N)
            qty_gift: d.qty_gift,         // Q Sản lượng QUÀ
            qty_food: d.qty_food,         // O
        }
    }

    /// Rule A (rows 38-427): `SUMIF(Taget ngay) × VLOOKUP(%dt | %bill)`.
    pub fn normal(d: &DailyStoreTarget, a: &EmployeeAllocation) -> Self {
        KpiValues {
            bill_count: d.bill_count * a.bill_pct, // T × %bill
            points_drink: d.points_drink * a.dt_pct,
            points_combo: d.points_combo * a.dt_pct,
            points_gift: d.points_gift * a.dt_pct,
            points_food: d.points_food * a.dt_pct,
            qty_drink: d.qty_drink * a.dt_pct,
            qty_combo: d.qty_combo() * a.dt_pct, // X
            // D1, kept as the sheet does (confirmed 04/12/2026): R Điểm QUÀ, not Q Sản lượng QUÀ.
            qty_gift: d.points_gift * a.dt_pct,
            qty_food: d.qty_food * a.dt_pct,
        }
    }

    pub fn get(&self, m: Metric) -> f64 {
        match m {
            Metric::BillCount => self.bill_count,
            Metric::PointsDrink => self.points_drink,
            Metric::PointsCombo => self.points_combo,
            Metric::PointsGift => self.points_gift,
            Metric::PointsFood => self.points_food,
            Metric::QtyDrink => self.qty_drink,
            Metric::QtyCombo => self.qty_combo,
            Metric::QtyGift => self.qty_gift,
            Metric::QtyFood => self.qty_food,
        }
    }
}

/// One employee's KPI for one day. `None` = non-manager without allocation.
pub fn employee_daily_kpi(day: &DailyStoreTarget, emp: &Employee, alloc: Option<&EmployeeAllocation>) -> Option<KpiValues> {
    // RULE B first, before anything else: QUẢN LÝ gets 100% of the daily store target.
    if is_manager(&emp.role) {
        return Some(KpiValues::manager(day));
    }
    alloc.map(|a| KpiValues::normal(day, a))
}

/// One row of `KPI target nhân viên ngày`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DailyEmployeeKpi {
    pub target_date: NaiveDate,
    pub store_code: String,
    pub store_name: String,
    pub employee_code: String,
    pub employee_name: String,
    pub employee_sale: String,
    pub employee_role_name: String,
    pub kpi: KpiValues,
    pub tree_rule_warning: String,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct Generation {
    pub rows: Vec<DailyEmployeeKpi>,
    pub warnings: Vec<Warning>,
}

/// All rows for a month: per employee (input order), per day (date order).
/// Duplicate employees/dates are dropped with a warning, so there is at most one row per employee and day.
pub fn generate_daily_kpis(employees: &[Employee], days: &[DailyStoreTarget], by_code: &HashMap<String, EmployeeAllocation>) -> Generation {
    let mut warnings = Vec::new();
    let mut sorted: Vec<&DailyStoreTarget> = days.iter().collect();
    sorted.sort_by_key(|d| d.date);
    let mut seen_days = HashSet::new();
    sorted.retain(|d| {
        seen_days.insert(d.date) || {
            warnings.push(Warning::DuplicateDate { date: d.date });
            false
        }
    });

    let mut rows = Vec::new();
    let mut seen_emps = HashSet::new();
    for e in employees {
        let code = e.code.to_lowercase();
        if !seen_emps.insert(code.clone()) {
            warnings.push(Warning::DuplicateEmployee { employee_code: code });
            continue;
        }
        let alloc = by_code.get(&code);
        if !is_manager(&e.role) && alloc.is_none() {
            warnings.push(Warning::MissingAllocation {
                employee_code: e.code.clone(),
            });
            continue;
        }
        for d in &sorted {
            rows.push(DailyEmployeeKpi {
                target_date: d.date,
                store_code: e.store_code.clone(),
                store_name: e.store_name.clone(),
                employee_code: e.code.clone(),
                employee_name: e.name.clone(),
                employee_sale: e.sale.clone(),
                employee_role_name: e.role.clone(),
                kpi: employee_daily_kpi(d, e, alloc).expect("checked above"),
                tree_rule_warning: String::new(),
            });
        }
    }
    Generation { rows, warnings }
}

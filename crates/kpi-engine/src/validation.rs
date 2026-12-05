use crate::{days_in_month, DailyStoreTarget, MonthlyTargets};
use chrono::{Datelike, NaiveDate};
use serde::Serialize;
use std::collections::HashSet;
use std::fmt;

#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum Warning {
    MissingDate { date: NaiveDate },
    DuplicateDate { date: NaiveDate },
    DateOutsideMonth { date: NaiveDate },
    InvalidNumber { date: NaiveDate, field: &'static str, value: f64 },
    MissingAllocation { employee_code: String },
    DuplicateAssignment { employee_code: String },
    DuplicateEmployee { employee_code: String },
    UnknownShift { shift: String },
    TreeTotalNot100 { total: f64 },
    BillTotalMismatch { expected: f64, actual: f64 },
    RevenueTotalMismatch { expected: f64, actual: f64 },
    TransferNotApplied { from: String, to: String },
}

impl fmt::Display for Warning {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Warning::MissingDate { date } => write!(f, "Thiếu target ngày {date}"),
            Warning::DuplicateDate { date } => write!(f, "Trùng target ngày {date}"),
            Warning::DateOutsideMonth { date } => write!(f, "Ngày {date} không thuộc tháng đang chọn"),
            Warning::InvalidNumber { date, field, value } => write!(f, "Giá trị không hợp lệ {field} = {value} (ngày {date})"),
            Warning::MissingAllocation { employee_code } => write!(f, "Nhân viên {employee_code} chưa có %dt/%bill trong sơ đồ cây"),
            Warning::DuplicateAssignment { employee_code } => write!(f, "Nhân viên {employee_code} xuất hiện nhiều lần trong sơ đồ cây"),
            Warning::DuplicateEmployee { employee_code } => write!(f, "Trùng mã nhân viên {employee_code}"),
            Warning::UnknownShift { shift } => write!(f, "Ca {shift} không có trong bảng ca"),
            Warning::TreeTotalNot100 { total } => write!(f, "Tổng %dt sơ đồ cây = {:.6}%, phải là 100%", total * 100.0),
            Warning::BillTotalMismatch { expected, actual } => write!(f, "Tổng số bill ngày = {actual}, target tháng = {expected}"),
            Warning::RevenueTotalMismatch { expected, actual } => write!(f, "Tổng doanh thu ngày = {actual}, target tháng = {expected}"),
            Warning::TransferNotApplied { from, to } => write!(
                f,
                "Không chuyển được KPI nghỉ từ {from} sang {to} (không có ngày nào có KPI của cả hai, hoặc có Quản lý)"
            ),
        }
    }
}

/// Every calendar day exactly once, nothing outside the month, all numbers finite and ≥ 0.
pub fn validate_daily_targets(month: NaiveDate, days: &[DailyStoreTarget]) -> Vec<Warning> {
    let mut w = Vec::new();
    let mut seen = HashSet::new();
    for d in days {
        if (d.date.year(), d.date.month()) != (month.year(), month.month()) {
            w.push(Warning::DateOutsideMonth { date: d.date });
        } else if !seen.insert(d.date) {
            w.push(Warning::DuplicateDate { date: d.date });
        }
        for (field, value) in d.fields() {
            if !value.is_finite() || value < 0.0 {
                w.push(Warning::InvalidNumber {
                    date: d.date,
                    field,
                    value,
                });
            }
        }
    }
    for day in 1..=days_in_month(month) {
        let date = month.with_day(day).unwrap();
        if !seen.contains(&date) {
            w.push(Warning::MissingDate { date });
        }
    }
    w
}

/// Σ Số bill = C2 and Σ Doanh thu tổng = B1 (relative tolerance 1e-9).
pub fn check_month_totals(t: &MonthlyTargets, days: &[DailyStoreTarget]) -> Vec<Warning> {
    let close = |a: f64, b: f64| (a - b).abs() <= 1e-9 * a.abs().max(b.abs()).max(1.0);
    let bills = days.iter().fold(0.0, |s, d| s + d.bill_count);
    let revenue = days.iter().fold(0.0, |s, d| s + d.revenue_total);
    let mut w = Vec::new();
    if !close(bills, t.bills) {
        w.push(Warning::BillTotalMismatch {
            expected: t.bills,
            actual: bills,
        });
    }
    if !close(revenue, t.revenue) {
        w.push(Warning::RevenueTotalMismatch {
            expected: t.revenue,
            actual: revenue,
        });
    }
    w
}

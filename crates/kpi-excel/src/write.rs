//! Writes the `KPI target nhân viên ngày` import template and the monthly summary.

use crate::{Error, Result};
use chrono::{Datelike, NaiveDate};
use kpi_engine::{DailyEmployeeKpi, Metric};
use rust_xlsxwriter::{Format, Workbook, Worksheet};
use std::path::Path;

/// Row 6 of the output sheet (Vietnamese headers).
pub const OUTPUT_HEADERS: [&str; 17] = [
    "Ngày",
    "Mã cửa hàng",
    "Tên cửa hàng",
    "Mã nhân viên",
    "Tên nhân viên",
    "Sale",
    "Nhóm nhân viên",
    "Số bill",
    "Điểm BIA / THỨC UỐNG",
    "Điểm COMBO",
    "Điểm QUÀ TẶNG",
    "Điểm THỨC ĂN",
    "Sản lượng BIA / THỨC UỐNG",
    "Sản lượng COMBO",
    "Sản lượng QUÀ TẶNG",
    "Sản lượng THỨC ĂN",
    "Cảnh báo cây KPI",
];

/// Row 7 of the output sheet (import codes).
pub const OUTPUT_CODES: [&str; 17] = [
    "target_date",
    "store_code",
    "store_name",
    "employee_code",
    "employee_name",
    "employee_sale",
    "employee_role_name",
    "bill_count_target",
    "BIA_DRINK",
    "COMBO",
    "GIFT",
    "FOOD",
    "BIA_DRINK_QTY",
    "COMBO_QTY",
    "GIFT_QTY",
    "FOOD_QTY",
    "tree_rule_warning",
];

/// The KPI file keeps 2 decimals (14.82), as the store's import template does.
fn round2(v: f64) -> f64 {
    (v * 100.0).round() / 100.0
}

fn xl(e: rust_xlsxwriter::XlsxError) -> Error {
    Error::Write(e.to_string())
}

/// Same layout as the original sheet: title rows 1-5, headers row 6, codes row 7, data from row 8.
/// Dates and codes are text (as in the template, D8); metrics are numbers rounded to 2 decimals.
pub fn write_kpi_template(path: &Path, store_name: &str, month: NaiveDate, rows: &[DailyEmployeeKpi]) -> Result<()> {
    let mut wb = Workbook::new();
    let ws = wb.add_worksheet().set_name("KPI target nhân viên ngày").map_err(xl)?;
    let bold = Format::new().set_bold();
    ws.write_string_with_format(0, 0, "FILE MẪU ĐỂ IMPORT KPI NHÂN VIÊN THEO NGÀY", &bold)
        .map_err(xl)?;
    ws.write_string(2, 0, format!("Cửa hàng : {store_name}")).map_err(xl)?;
    ws.write_string(3, 0, format!("Tháng/Năm : {:02}/{}", month.month(), month.year()))
        .map_err(xl)?;
    for (c, (h, code)) in OUTPUT_HEADERS.iter().zip(OUTPUT_CODES).enumerate() {
        ws.write_string_with_format(5, c as u16, *h, &bold).map_err(xl)?;
        ws.write_string(6, c as u16, code).map_err(xl)?;
    }
    for (i, r) in rows.iter().enumerate() {
        let row = 7 + i as u32;
        let texts = [
            r.target_date.format("%Y-%m-%d").to_string(),
            r.store_code.clone(),
            r.store_name.clone(),
            r.employee_code.clone(),
            r.employee_name.clone(),
            r.employee_sale.clone(),
            r.employee_role_name.clone(),
        ];
        for (c, t) in texts.iter().enumerate() {
            ws.write_string(row, c as u16, t).map_err(xl)?;
        }
        for (j, m) in Metric::ALL.iter().enumerate() {
            ws.write_number(row, 7 + j as u16, round2(r.kpi.get(*m))).map_err(xl)?;
        }
        ws.write_string(row, 16, &r.tree_rule_warning).map_err(xl)?;
    }
    widths(ws)?;
    wb.save(path).map_err(xl)
}

/// One row per employee: the month's totals of the 9 metrics (sum of the daily rows).
pub fn write_monthly_summary(path: &Path, store_name: &str, month: NaiveDate, rows: &[DailyEmployeeKpi]) -> Result<()> {
    let mut wb = Workbook::new();
    let ws = wb.add_worksheet().set_name("Tổng hợp tháng").map_err(xl)?;
    let bold = Format::new().set_bold();
    ws.write_string_with_format(
        0,
        0,
        format!("TỔNG HỢP KPI THÁNG {:02}/{} – {store_name}", month.month(), month.year()),
        &bold,
    )
    .map_err(xl)?;
    let head = ["Mã nhân viên", "Tên nhân viên", "Sale", "Nhóm nhân viên", "Số ngày"];
    for (c, h) in head.iter().chain(&OUTPUT_HEADERS[7..16]).enumerate() {
        ws.write_string_with_format(2, c as u16, *h, &bold).map_err(xl)?;
    }
    let mut order: Vec<String> = vec![];
    let mut sums: std::collections::HashMap<String, (&DailyEmployeeKpi, u32, [f64; 9])> = Default::default();
    for r in rows {
        let e = sums.entry(r.employee_code.clone()).or_insert_with(|| {
            order.push(r.employee_code.clone());
            (r, 0, [0.0; 9])
        });
        e.1 += 1;
        for (j, m) in Metric::ALL.iter().enumerate() {
            e.2[j] += r.kpi.get(*m);
        }
    }
    for (i, code) in order.iter().enumerate() {
        let (r, days, s) = &sums[code];
        let row = 3 + i as u32;
        for (c, t) in [&r.employee_code, &r.employee_name, &r.employee_sale, &r.employee_role_name]
            .iter()
            .enumerate()
        {
            ws.write_string(row, c as u16, *t).map_err(xl)?;
        }
        ws.write_number(row, 4, *days).map_err(xl)?;
        for (j, v) in s.iter().enumerate() {
            ws.write_number(row, 5 + j as u16, round2(*v)).map_err(xl)?;
        }
    }
    widths(ws)?;
    wb.save(path).map_err(xl)
}

fn widths(ws: &mut Worksheet) -> Result<()> {
    for c in 0..17u16 {
        ws.set_column_width(c, if c == 2 || c == 4 { 26 } else { 14 }).map_err(xl)?;
    }
    Ok(())
}

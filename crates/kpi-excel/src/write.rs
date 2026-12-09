//! Writes the `KPI target nhân viên ngày` import template and the monthly summary.

use crate::{Error, Result};
use chrono::{Datelike, NaiveDate};
use kpi_engine::{DailyEmployeeKpi, Metric};
use rust_xlsxwriter::{Format, FormatAlign, Workbook, Worksheet};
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

/// Same layout and look as the store's import template: title rows 1-5, headers row 6, codes row 7,
/// data from row 8, Times New Roman, green headers on the import columns, hidden `_mapping` sheet.
/// Dates and codes are text (as in the template, D8); metrics are numbers rounded to 2 decimals.
pub fn write_kpi_template(path: &Path, store_name: &str, month: NaiveDate, rows: &[DailyEmployeeKpi]) -> Result<()> {
    const FONT: &str = "Times New Roman";
    // columns with the green header fill in the template (A, D, E, H-P)
    const GREEN: [u16; 12] = [0, 3, 4, 7, 8, 9, 10, 11, 12, 13, 14, 15];
    const WIDTHS: [f64; 17] = [
        13.0, 8.43, 21.0, 15.0, 24.0, 15.0, 20.0, 19.0, 22.0, 12.0, 15.0, 14.0, 27.0, 17.0, 20.0, 19.0, 8.43,
    ];
    let mut wb = Workbook::new();
    let ws = wb.add_worksheet().set_name("KPI target nhân viên ngày").map_err(xl)?;
    let title = Format::new()
        .set_font_name(FONT)
        .set_font_size(14)
        .set_bold()
        .set_font_color(0x2F5D50)
        .set_background_color(0xFFFFFF)
        .set_align(FormatAlign::Center)
        .set_align(FormatAlign::VerticalCenter);
    let sub = title.clone().set_text_wrap();
    ws.merge_range(0, 0, 0, 16, "FILE MẪU ĐỂ IMPORT KPI NHÂN VIÊN THEO NGÀY", &title)
        .map_err(xl)?;
    ws.merge_range(2, 0, 2, 4, &format!("Cửa hàng : {store_name}"), &sub).map_err(xl)?;
    ws.merge_range(3, 0, 3, 4, &format!("Tháng/Năm : {:02}/{}", month.month(), month.year()), &sub)
        .map_err(xl)?;
    ws.set_row_height(0, 28).map_err(xl)?;
    ws.set_row_height(2, 22).map_err(xl)?;
    ws.set_row_height(3, 22).map_err(xl)?;
    let head = Format::new().set_font_name(FONT).set_font_size(13).set_bold();
    let code = head.clone().set_font_color(0x6B7280);
    let data = Format::new().set_font_name(FONT).set_font_size(12);
    for (c, (h, k)) in OUTPUT_HEADERS.iter().zip(OUTPUT_CODES).enumerate() {
        let c = c as u16;
        let fill = |f: &Format| {
            if GREEN.contains(&c) {
                f.clone().set_background_color(0xDCFCE7)
            } else {
                f.clone()
            }
        };
        ws.write_string_with_format(5, c, *h, &fill(&head)).map_err(xl)?;
        ws.write_string_with_format(6, c, k, &fill(&code)).map_err(xl)?;
        ws.set_column_width(c, WIDTHS[c as usize]).map_err(xl)?;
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
            ws.write_string_with_format(row, c as u16, t, &data).map_err(xl)?;
        }
        for (j, m) in Metric::ALL.iter().enumerate() {
            ws.write_number_with_format(row, 7 + j as u16, round2(r.kpi.get(*m)), &data)
                .map_err(xl)?;
        }
        ws.write_string_with_format(row, 16, &r.tree_rule_warning, &data).map_err(xl)?;
    }
    let map = wb.add_worksheet().set_name("_mapping").map_err(xl)?;
    for (i, (code, name)) in [
        ("category_code", "category_name"),
        ("BIA_DRINK", "BIA / THỨC UỐNG"),
        ("COMBO", "COMBO"),
        ("GIFT", "QUÀ TẶNG"),
        ("FOOD", "THỨC ĂN"),
    ]
    .iter()
    .enumerate()
    {
        map.write_string(i as u32, 0, *code).map_err(xl)?;
        map.write_string(i as u32, 1, *name).map_err(xl)?;
    }
    map.set_very_hidden(true);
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

//! Reads `Chia KPI.xlsx` (and `.xls`/`.ods`, via calamine) into engine inputs.
//!
//! Layout follows `docs/phase1/FORMULA_SPEC.md`; rows are located by their labels, not fixed
//! row numbers, so the number of shifts, tree slots, employees and days stays dynamic (D6).

use crate::{Error, Result};
use calamine::{open_workbook_auto, Data, DataType, Range, Reader, Sheets};
use chrono::NaiveDate;
use kpi_engine::*;
use serde::Serialize;
use std::collections::HashMap;
use std::io::{Read, Seek};
use std::path::Path;
use unicode_normalization::UnicodeNormalization;

pub const SHEET_SO_DO: &str = "So do";
pub const SHEET_DAILY: &str = "Taget ngay";
/// Other names accepted for the daily sheet.
const SHEET_DAILY_ALIASES: [&str; 2] = ["Target ngay", "Target ngày"];
pub const SHEET_OUTPUT: &str = "KPI target nhân viên ngày";

/// `Taget ngay` headers for columns C..W, in `DailyStoreTarget::fields()` order.
pub const DAILY_HEADERS: [&str; 21] = [
    "Doanh thu tổng",
    "Doanh thu ngành hàng",
    "Doanh thu COMBO",
    "Điểm THỨC UỐNG",
    "Điểm THỨC ĂN",
    "Điểm COMBO",
    "Điểm COMBO KHUYA",
    "Điểm COMBO SÁNG",
    "Điểm COMBO THƯỜNG",
    "Sản lượng COMBO KHUYA",
    "Sản lượng COMBO SÁNG",
    "Sản lượng COMBO THƯỜNG",
    "Sản lượng THỨC ĂN",
    "Sản lượng THỨC UỐNG",
    "Sản lượng QUÀ",
    "Điểm QUÀ",
    "Điểm NGÀNH HÀNG",
    "Số bill",
    "Điểm KEM",
    "Điểm PIZZA",
    "Điểm BẮP RANG BƠ",
];

/// Columns the user picked by hand: `DAILY_HEADERS` entry → header text in their file.
pub type ColumnAliases = HashMap<String, String>;

/// Where one `Taget ngay` field was found.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct ColumnMatch {
    /// `DAILY_HEADERS` entry.
    pub field: String,
    /// 0-based column, None = not found (import refused until the user picks one).
    pub col: Option<u32>,
    /// Header text in the file.
    pub header: String,
    /// "đã chọn" (user's choice), "tên" (same name, ignoring case/accents/abbreviations),
    /// "vị trí" (same column as the original template), "" (not found).
    pub how: String,
}

/// Daily targets of one file. Empty or non-numeric cells become NaN and are listed in `issues`;
/// the engine's validation then rejects the import (`Warning::InvalidNumber`).
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct DailyTargetsFile {
    /// Column B "Chi nhánh" of the first row, if any.
    pub store_name: Option<String>,
    pub days: Vec<DailyStoreTarget>,
    pub issues: Vec<String>,
    /// How each of the 21 fields was matched to a column.
    pub columns: Vec<ColumnMatch>,
    /// Header row of the file (col, text), for picking a column by hand.
    pub headers: Vec<(u32, String)>,
}

/// Everything the app needs from the workbook to set up one month.
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct WorkbookData {
    pub store_code: Option<String>,
    pub store_name: Option<String>,
    pub params: MonthlyParams,
    pub shifts: Vec<ShiftConfig>,
    pub tree: Tree,
    /// Distinct employees of `KPI target nhân viên ngày` (empty if that sheet is missing).
    pub employees: Vec<Employee>,
    pub daily: DailyTargetsFile,
}

fn open(path: &Path) -> Result<Sheets<std::io::BufReader<std::fs::File>>> {
    open_workbook_auto(path).map_err(|e| Error::Open(e.to_string()))
}

fn sheet<RS: Read + Seek>(wb: &mut Sheets<RS>, name: &str) -> Result<Range<Data>> {
    let real = real_name(wb, name).ok_or_else(|| Error::MissingSheet(name.into()))?;
    wb.worksheet_range(&real).map_err(|e| Error::Open(e.to_string()))
}

/// Sheet names compare by `key` (case, accents and spacing ignored), with known alternatives.
fn real_name<RS: Read + Seek>(wb: &Sheets<RS>, name: &str) -> Option<String> {
    let mut wanted = vec![key(name)];
    if name == SHEET_DAILY {
        wanted.extend(SHEET_DAILY_ALIASES.iter().map(|a| key(a)));
    }
    wb.sheet_names().into_iter().find(|n| wanted.contains(&key(n)))
}

fn cell(r: &Range<Data>, row: u32, col: u32) -> &Data {
    r.get_value((row, col)).unwrap_or(&Data::Empty)
}

fn text(d: &Data) -> String {
    match d {
        // codes like '7' or '0150' may come back as numbers: never print "7.0"
        Data::Float(f) if f.fract() == 0.0 => format!("{}", *f as i64),
        Data::Empty => String::new(),
        d => d.to_string().trim().to_string(),
    }
}

fn number(d: &Data) -> Option<f64> {
    match d {
        Data::Int(i) => Some(*i as f64),
        Data::Float(f) => Some(*f),
        Data::String(s) => s.trim().replace(',', ".").parse().ok(),
        _ => None,
    }
}

fn date(d: &Data) -> Option<NaiveDate> {
    if let Some(dt) = d.as_date() {
        return Some(dt);
    }
    let s = d.get_string()?.trim();
    ["%Y-%m-%d", "%d/%m/%Y", "%d-%m-%Y"]
        .iter()
        .find_map(|f| NaiveDate::parse_from_str(s, f).ok())
}

fn find_row(r: &Range<Data>, col: u32, label: &str) -> Option<u32> {
    let (start, end) = (r.start()?, r.end()?);
    (start.0..=end.0).find(|&row| key(&text(cell(r, row, col))) == key(label))
}

/// Excel column letters: 0 → A, 27 → AB.
pub fn col_letter(c: u32) -> String {
    let (mut n, mut out) = (c + 1, String::new());
    while n > 0 {
        out.insert(0, (b'A' + ((n - 1) % 26) as u8) as char);
        n = (n - 1) / 26;
    }
    out
}

/// Comparison key for headers: no accents, lower case, letters/digits only, and the usual
/// abbreviations spelled out ("SL combo khuya" = "Sản lượng COMBO KHUYA").
pub fn key(s: &str) -> String {
    let plain: String = s
        .nfd()
        .filter(|c| !unicode_normalization::char::is_combining_mark(*c))
        .map(|c| match c {
            'đ' | 'Đ' => 'd',
            c if c.is_alphanumeric() => c.to_ascii_lowercase(),
            _ => ' ',
        })
        .collect();
    plain
        .split_whitespace()
        .map(|w| match w {
            "sl" => "san luong",
            "dt" => "doanh thu",
            "nh" => "nganh hang",
            "tu" => "thuc uong",
            "ta" => "thuc an",
            w => w,
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// "Ca 9h - 19h" / "PV (9h-19h)" → "9-19".
pub fn shift_code(label: &str) -> Option<String> {
    let nums: Vec<String> = label
        .split(|c: char| !c.is_ascii_digit())
        .filter(|s| !s.is_empty())
        .map(|s| s.trim_start_matches('0').to_string())
        .map(|s| if s.is_empty() { "0".into() } else { s })
        .collect();
    (nums.len() == 2).then(|| format!("{}-{}", nums[0], nums[1]))
}

/// Reads only `Taget ngay` (or the first sheet if it is missing, for a stand-alone daily file).
pub fn read_daily_targets(path: &Path, aliases: &ColumnAliases) -> Result<DailyTargetsFile> {
    let mut wb = open(path)?;
    let r = match sheet(&mut wb, SHEET_DAILY) {
        Ok(r) => r,
        Err(Error::MissingSheet(_)) => {
            let first = wb.sheet_names().first().cloned().ok_or(Error::MissingSheet(SHEET_DAILY.into()))?;
            wb.worksheet_range(&first).map_err(|e| Error::Open(e.to_string()))?
        }
        Err(e) => return Err(e),
    };
    parse_daily(&r, aliases)
}

/// Finds the column of each field, in this order: the user's choice, then the same name (see
/// `key`), then the column the original template uses (C..W after "Ngày"), if no other field
/// claimed it by name. A field not found is reported, not guessed further.
pub fn match_columns(headers: &[(u32, String)], date_col: u32, aliases: &ColumnAliases) -> Vec<ColumnMatch> {
    let find = |text: &str| headers.iter().find(|(_, h)| !h.is_empty() && key(h) == key(text));
    let mut out: Vec<ColumnMatch> = DAILY_HEADERS
        .iter()
        .map(|f| {
            let (hit, how) = match aliases.get(*f).and_then(|a| find(a)) {
                Some(h) => (Some(h), "đã chọn"),
                None => (find(f), "tên"),
            };
            ColumnMatch {
                field: f.to_string(),
                col: hit.map(|h| h.0),
                header: hit.map(|h| h.1.clone()).unwrap_or_default(),
                how: if hit.is_some() { how.into() } else { String::new() },
            }
        })
        .collect();
    let claimed: Vec<u32> = out.iter().filter_map(|m| m.col).collect();
    for (i, m) in out.iter_mut().enumerate() {
        let c = date_col + 2 + i as u32;
        if m.col.is_none() && !claimed.contains(&c) {
            if let Some((_, h)) = headers.iter().find(|(x, _)| *x == c) {
                m.col = Some(c);
                m.header = h.clone();
                m.how = "vị trí".into();
            }
        }
    }
    out
}

fn parse_daily(r: &Range<Data>, aliases: &ColumnAliases) -> Result<DailyTargetsFile> {
    let header =
        find_row(r, 0, "Ngày").ok_or_else(|| Error::Layout("không tìm thấy dòng tiêu đề 'Ngày' (cột A) ở sheet Taget ngay".into()))?;
    let end = r.end().map(|e| e.1).unwrap_or(0);
    let headers: Vec<(u32, String)> = (0..=end)
        .map(|c| (c, text(cell(r, header, c))))
        .filter(|(_, h)| !h.is_empty())
        .collect();
    let columns = match_columns(&headers, 0, aliases);
    let mut issues: Vec<String> = columns
        .iter()
        .filter(|m| m.col.is_none())
        .map(|m| format!("Chưa xác định cột '{}': chọn cột tương ứng trong bảng ghép cột", m.field))
        .collect();
    let headers_key: Vec<String> = (0..=end).map(|c| key(&text(cell(r, header, c)))).collect();
    let store_col = headers_key.iter().position(|x| *x == key("Chi nhánh")).map(|c| c as u32);
    let mut out = DailyTargetsFile {
        store_name: None,
        days: vec![],
        issues: std::mem::take(&mut issues),
        columns: columns.clone(),
        headers,
    };
    let last = r.end().map(|e| e.0).unwrap_or(header);
    for row in header + 1..=last {
        let first = cell(r, row, 0);
        if first.is_empty() {
            continue;
        }
        let excel_row = row + 1;
        let Some(d) = date(first) else {
            out.issues.push(format!("Dòng {excel_row}: ngày không hợp lệ '{}'", text(first)));
            continue;
        };
        if out.store_name.is_none() {
            out.store_name = store_col.map(|c| text(cell(r, row, c))).filter(|s| !s.is_empty());
        }
        let mut v = [f64::NAN; 21];
        for (i, m) in columns.iter().enumerate() {
            // a missing column is reported once above
            let Some(c) = m.col else { continue };
            let raw = cell(r, row, c);
            match number(raw) {
                Some(x) => v[i] = x,
                None if raw.is_empty() => out.issues.push(format!("Dòng {excel_row}: thiếu '{}'", DAILY_HEADERS[i])),
                None => out
                    .issues
                    .push(format!("Dòng {excel_row}: '{}' không phải số: '{}'", DAILY_HEADERS[i], text(raw))),
            }
        }
        out.days.push(DailyStoreTarget {
            date: d,
            revenue_total: v[0],
            revenue_category: v[1],
            revenue_combo: v[2],
            points_drink: v[3],
            points_food: v[4],
            points_combo: v[5],
            points_combo_night: v[6],
            points_combo_morning: v[7],
            points_combo_regular: v[8],
            qty_combo_night: v[9],
            qty_combo_morning: v[10],
            qty_combo_regular: v[11],
            qty_food: v[12],
            qty_drink: v[13],
            qty_gift: v[14],
            points_gift: v[15],
            points_category: v[16],
            bill_count: v[17],
            points_ice_cream: v[18],
            points_pizza: v[19],
            points_popcorn: v[20],
        });
    }
    Ok(out)
}

/// Reads the whole workbook: `So do` (D1, B2:B4, shift table, tree), `Taget ngay`, and the
/// employee list from `KPI target nhân viên ngày`.
pub fn read_workbook(path: &Path, aliases: &ColumnAliases) -> Result<WorkbookData> {
    let mut wb = open(path)?;
    let so_do = sheet(&mut wb, SHEET_SO_DO)?;
    // G10/G11 are formulas (derived TBB); G7:G9 are typed in. Only the formula tells them apart.
    let formulas = wb
        .worksheet_formula(&real_name(&wb, SHEET_SO_DO).unwrap_or_else(|| SHEET_SO_DO.into()))
        .map_err(|e| Error::Open(e.to_string()))?;
    let (params, shifts, tree) = parse_so_do(&so_do, &formulas)?;
    let daily = parse_daily(&sheet(&mut wb, SHEET_DAILY)?, aliases)?;
    let employees = match sheet(&mut wb, SHEET_OUTPUT) {
        Ok(r) => parse_employees(&r),
        Err(Error::MissingSheet(_)) => vec![],
        Err(e) => return Err(e),
    };
    Ok(WorkbookData {
        store_code: employees.first().map(|e| e.store_code.clone()),
        store_name: employees.first().map(|e| e.store_name.clone()).or_else(|| daily.store_name.clone()),
        params,
        shifts,
        tree,
        employees,
        daily,
    })
}

/// "Trưởng ca sáng" -> "Ca sáng".
fn team_name(label: &str) -> String {
    let rest = label
        .trim()
        .trim_end_matches(':')
        .split_once(char::is_whitespace)
        .map_or("", |(_, r)| r.trim());
    let mut c = rest.chars();
    c.next().map_or(String::new(), |f| f.to_uppercase().chain(c).collect())
}

fn num_at(r: &Range<Data>, row: u32, col: u32, what: &str) -> Result<f64> {
    number(cell(r, row, col)).ok_or_else(|| Error::Layout(format!("So do: ô {what} không phải số")))
}

fn parse_so_do(r: &Range<Data>, formulas: &Range<String>) -> Result<(MonthlyParams, Vec<ShiftConfig>, Tree)> {
    let month = date(cell(r, 0, 3)).ok_or_else(|| Error::Layout("So do: ô D1 (tháng) không phải ngày".into()))?;
    let vong_tua = num_at(r, 1, 1, "B2 (vòng tua)")?;
    // C2 = vòng tua × ngày × số phòng: the room count is read back from C2's cached value.
    let rooms = number(cell(r, 1, 2))
        .map(|c2| (c2 / (vong_tua * days_in_month(month) as f64)).round())
        .filter(|n| n.is_finite() && *n > 0.0)
        .unwrap_or(DEFAULT_ROOMS);
    let params = MonthlyParams {
        month,
        vong_tua,
        tbb: num_at(r, 2, 1, "B3 (Tbb)")?,
        qua: num_at(r, 3, 1, "B4 (quà)")?,
        rooms,
    };

    let head = find_row(r, 0, "Ca làm việc").ok_or_else(|| Error::Layout("So do: không tìm thấy bảng ca 'Ca làm việc'".into()))?;
    let mut shifts = vec![];
    let mut row = head + 1;
    loop {
        let label = text(cell(r, row, 0));
        if label.is_empty() || key(&label).starts_with("tong") {
            break;
        }
        let code = shift_code(&label).ok_or_else(|| Error::Layout(format!("So do: không đọc được ca '{label}'")))?;
        let is_formula = formulas.get_value((row, 6)).is_some_and(|f| !f.is_empty());
        shifts.push(ShiftConfig {
            code,
            headcount: num_at(r, row, 1, &format!("B{}", row + 1))?,
            pct: num_at(r, row, 2, &format!("C{}", row + 1))?,
            tbb: if is_formula { None } else { number(cell(r, row, 6)) },
        });
        row += 1;
    }

    let top = (row..r.end().map(|e| e.0).unwrap_or(row))
        .find(|&x| key(&text(cell(r, x, 1))) == key("Quản lý"))
        .ok_or_else(|| Error::Layout("So do: không tìm thấy dòng 'Quản lý' của sơ đồ cây".into()))?;
    let name = |row: u32| Some(text(cell(r, row, 2))).filter(|s| !s.is_empty());
    let mut tree = Tree {
        manager: name(top),
        teams: vec![],
    };
    for row in top + 1..=r.end().map(|e| e.0).unwrap_or(top) {
        let slot = text(cell(r, row, 1));
        let ns = key(&slot);
        if ns.is_empty() {
            break;
        }
        if ns.starts_with("truong ca") {
            // Only "sáng" teams compute bills from the shift TBB; any other team shares the rest.
            let kind = if ns.contains("sang") {
                TeamKind::Morning
            } else if ns.contains("khuya") {
                TeamKind::Night
            } else {
                TeamKind::Evening
            };
            tree.teams.push(Team {
                kind,
                name: team_name(&slot),
                leader: name(row),
                members: vec![],
            });
        } else {
            let shift = shift_code(&slot).ok_or_else(|| Error::Layout(format!("So do: không đọc được ca '{slot}' (dòng {})", row + 1)))?;
            let team = tree
                .teams
                .last_mut()
                .ok_or_else(|| Error::Layout(format!("So do: '{slot}' nằm trước trưởng ca (dòng {})", row + 1)))?;
            team.members.push(Slot {
                shift,
                employee: name(row),
            });
        }
    }
    Ok((params, shifts, tree))
}

fn parse_employees(r: &Range<Data>) -> Vec<Employee> {
    let Some(head) = find_row(r, 0, "target_date") else { return vec![] };
    let mut seen = std::collections::HashSet::new();
    let mut out = vec![];
    for row in head + 1..=r.end().map(|e| e.0).unwrap_or(head) {
        let t = |c| text(cell(r, row, c));
        let code = t(3);
        if code.is_empty() || !seen.insert(code.to_lowercase()) {
            continue;
        }
        out.push(Employee {
            store_code: t(1),
            store_name: t(2),
            code,
            name: t(4),
            sale: t(5),
            role: t(6),
        });
    }
    out
}

/// One employee of the month-end result report ("BÁO CÁO KPI NHÂN VIÊN THEO THÁNG").
#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct MonthResultRow {
    pub code: String,
    pub sale: String,
    pub name: String,
    /// Actual (TT) value by `kpi_db::ACTUAL_METRICS` name, for the groups found in the file.
    pub values: Vec<(String, f64)>,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct MonthResults {
    pub store: String,
    /// First day of the month the report is for, from its "Tháng" column ("11/2026").
    pub month: Option<NaiveDate>,
    pub rows: Vec<MonthResultRow>,
}

/// Report group header → actual metric. Each group has KH / TT / % sub-columns; TT is the actual.
const RESULT_GROUPS: [(&str, &str); 5] = [
    ("Số Bill", "bill_count"),
    ("Điểm BIA / THỨC UỐNG", "points_drink"),
    ("Điểm COMBO", "points_combo"),
    ("Điểm THỨC ĂN", "points_food"),
    ("Điểm QUÀ TẶNG", "points_gift"),
];
/// Single-column bonus points that count in Tổng điểm. Khen / Chê are left out on purpose.
const RESULT_BONUS: [&str; 2] = ["Điểm bill thêm", "Điểm OUTSIDE"];

/// Reads the first sheet of the month-end result report. Rows where every actual is 0 (staff
/// without sales KPI such as security or cleaning) are left out.
pub fn read_month_results(path: &Path) -> Result<MonthResults> {
    let mut wb = open(path)?;
    let first = wb
        .sheet_names()
        .first()
        .cloned()
        .ok_or(Error::MissingSheet("KPI nhân viên tháng".into()))?;
    let r = wb.worksheet_range(&first).map_err(|e| Error::Open(e.to_string()))?;
    let (start, end) = match (r.start(), r.end()) {
        (Some(s), Some(e)) => (s, e),
        _ => return Err(Error::Layout("File kết quả cuối tháng trống".into())),
    };
    let not_report =
        || Error::Layout("Không thấy dòng tiêu đề có cột \"Mã NV\": đây không phải file kết quả KPI nhân viên theo tháng".into());
    let (head, code_col) = (start.0..=end.0.min(start.0 + 30))
        .find_map(|row| {
            (start.1..=end.1)
                .find(|&c| key(&text(cell(&r, row, c))) == "ma nv")
                .map(|c| (row, c))
        })
        .ok_or_else(not_report)?;
    let col = |label: &str| (start.1..=end.1).find(|&c| key(&text(cell(&r, head, c))) == key(label));
    let mut groups = Vec::new();
    for (label, metric) in RESULT_GROUPS {
        let Some(g) = col(label) else { continue };
        // TT sits in the row below, within the group's merged KH/TT/% cells
        if let Some(tt) = (g..g + 3).find(|&c| key(&text(cell(&r, head + 1, c))) == "tt") {
            groups.push((metric, tt));
        }
    }
    if groups.is_empty() {
        return Err(Error::Layout(
            "Không thấy cột TT (thực tế) của Số Bill / Điểm ... trong file".into(),
        ));
    }
    let bonus: Vec<u32> = RESULT_BONUS.iter().filter_map(|l| col(l)).collect();
    let (name_col, sale_col, store_col, month_col) = (col("Nhân Viên"), col("Sale"), col("Chi nhánh"), col("Tháng"));
    let at = |row, c: Option<u32>| c.map(|c| text(cell(&r, row, c))).unwrap_or_default();
    let mut out = MonthResults {
        store: String::new(),
        month: None,
        rows: Vec::new(),
    };
    for row in head + 2..=end.0 {
        let code = text(cell(&r, row, code_col));
        if code.is_empty() {
            continue;
        }
        if out.store.is_empty() {
            out.store = at(row, store_col);
        }
        if out.month.is_none() {
            out.month = NaiveDate::parse_from_str(&format!("1/{}", at(row, month_col)), "%d/%m/%Y").ok();
        }
        let val = |c| number(cell(&r, row, c)).unwrap_or(0.0);
        let mut values: Vec<(String, f64)> = groups.iter().map(|&(m, c)| (m.to_string(), val(c))).collect();
        if values.iter().all(|(_, v)| *v == 0.0) {
            continue;
        }
        // Tổng điểm = the four point groups + bill thêm + OUTSIDE (no khen / chê)
        let total = values.iter().filter(|(m, _)| m.starts_with("points_")).map(|(_, v)| v).sum::<f64>()
            + bonus.iter().map(|&c| val(c)).sum::<f64>();
        values.push(("points_total".into(), (total * 100.0).round() / 100.0));
        out.rows.push(MonthResultRow {
            code,
            sale: at(row, sale_col),
            name: at(row, name_col),
            values,
        });
    }
    Ok(out)
}

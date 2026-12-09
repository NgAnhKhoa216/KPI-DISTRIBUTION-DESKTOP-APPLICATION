use crate::{DailyStoreTarget, Employee, EmployeeAllocation, Tree, Warning};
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

/// Nhân viên nghỉ: from `start` to `end` (inclusive) the KPI of `from` goes to `to`.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LeaveTransfer {
    pub from: String,
    /// Recipients: each leave day's KPI is split evenly among those who have KPI that day.
    pub to: Vec<String>,
    pub start: NaiveDate,
    pub end: NaiveDate,
}

/// Leave transfers of a month can be changed up to and including day 15; then they are final.
pub fn transfer_deadline(month: NaiveDate) -> NaiveDate {
    use chrono::Datelike;
    month.with_day(15).expect("every month has a 15th")
}

impl KpiValues {
    fn zip(self, o: KpiValues, f: impl Fn(f64, f64) -> f64) -> KpiValues {
        KpiValues {
            bill_count: f(self.bill_count, o.bill_count),
            points_drink: f(self.points_drink, o.points_drink),
            points_combo: f(self.points_combo, o.points_combo),
            points_gift: f(self.points_gift, o.points_gift),
            points_food: f(self.points_food, o.points_food),
            qty_drink: f(self.qty_drink, o.qty_drink),
            qty_combo: f(self.qty_combo, o.qty_combo),
            qty_gift: f(self.qty_gift, o.qty_gift),
            qty_food: f(self.qty_food, o.qty_food),
        }
    }
}

/// Splits each day's KPI of the employee on leave evenly among the recipients who have KPI that
/// day (the leaver's row stays, at 0). Transfers apply in order, so a recipient who later goes on
/// leave passes on what they received. The manager's 100% is never moved.
pub fn apply_leave_transfers(rows: &mut [DailyEmployeeKpi], transfers: &[LeaveTransfer]) -> Vec<Warning> {
    let mut warnings = Vec::new();
    let idx: HashMap<(NaiveDate, String), usize> = rows
        .iter()
        .enumerate()
        .map(|(i, r)| ((r.target_date, r.employee_code.to_lowercase()), i))
        .collect();
    for t in transfers {
        let from = t.from.to_lowercase();
        let mut moved = false;
        let mut date = t.start;
        while date <= t.end {
            if let Some(&i) = idx
                .get(&(date, from.clone()))
                .filter(|&&i| !is_manager(&rows[i].employee_role_name))
            {
                let mut to: Vec<usize> =
                    t.to.iter()
                        .filter_map(|c| idx.get(&(date, c.to_lowercase())).copied())
                        .filter(|&j| j != i && !is_manager(&rows[j].employee_role_name))
                        .collect();
                to.sort_unstable();
                to.dedup();
                if !to.is_empty() {
                    let k = rows[i].kpi;
                    let n = to.len() as f64;
                    for j in to {
                        rows[j].kpi = rows[j].kpi.zip(k, |a, b| a + b / n);
                    }
                    rows[i].kpi = k.zip(k, |_, _| 0.0);
                    moved = true;
                }
            }
            date = date.succ_opt().expect("date in range");
        }
        if !moved {
            warnings.push(Warning::TransferNotApplied {
                from: t.from.clone(),
                to: t.to.join(", "),
            });
        }
    }
    warnings
}

/// Trưởng ca luân chuyển chi nhánh khác: from `start` the leader has no KPI here, and each of
/// their members joins the team of the leader named next to them (`members`: member, new leader).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct LeaderMove {
    pub leader: String,
    pub start: NaiveDate,
    pub members: Vec<(String, String)>,
}

/// Leader moves, leave transfers, then each team leader's day = the sum of the members of their
/// team that day (after the transfers), so a member's leave days drop out of the leader's KPI too.
/// Leaders are never recipients (their KPI is the team sum), and a leader's own leave days stay as
/// transferred. A moved leader's rows from the move date are removed.
pub fn apply_leave_and_teams(
    rows: &mut Vec<DailyEmployeeKpi>,
    transfers: &[LeaveTransfer],
    tree: &Tree,
    moves: &[LeaderMove],
) -> Vec<Warning> {
    rows.retain(|r| {
        !moves
            .iter()
            .any(|m| m.leader.eq_ignore_ascii_case(&r.employee_code) && r.target_date >= m.start)
    });
    let leaders: HashSet<String> = tree
        .teams
        .iter()
        .filter_map(|t| t.leader.as_ref())
        .map(|c| c.to_lowercase())
        .collect();
    let transfers: Vec<LeaveTransfer> = transfers
        .iter()
        .map(|t| LeaveTransfer {
            to: t.to.iter().filter(|c| !leaders.contains(&c.to_lowercase())).cloned().collect(),
            ..t.clone()
        })
        .collect();
    let warnings = apply_leave_transfers(rows, &transfers);

    let on_leave = |code: &str, d: NaiveDate| {
        transfers
            .iter()
            .any(|t| t.from.eq_ignore_ascii_case(code) && t.start <= d && d <= t.end)
    };
    // member -> leader from the tree, then the moves in date order
    let base: HashMap<String, String> = tree
        .teams
        .iter()
        .filter_map(|t| t.leader.as_ref().map(|l| (t, l.to_lowercase())))
        .flat_map(|(t, l)| {
            t.members
                .iter()
                .filter_map(|s| s.employee.as_ref())
                .map(move |m| (m.to_lowercase(), l.clone()))
        })
        .collect();
    let mut moves = moves.to_vec();
    moves.sort_by_key(|m| m.start);
    let leader_of = |member: &str, d: NaiveDate| {
        let mut l = base.get(member).cloned();
        for m in moves.iter().filter(|m| m.start <= d) {
            if let Some((_, to)) = m.members.iter().find(|(c, _)| c.eq_ignore_ascii_case(member)) {
                l = Some(to.to_lowercase());
            }
        }
        l
    };
    let mut sums: HashMap<(String, NaiveDate), KpiValues> = HashMap::new();
    for r in rows.iter() {
        let code = r.employee_code.to_lowercase();
        if let Some(l) = leader_of(&code, r.target_date).filter(|l| *l != code) {
            let e = sums.entry((l, r.target_date)).or_insert(r.kpi.zip(r.kpi, |_, _| 0.0));
            *e = e.zip(r.kpi, |a, b| a + b);
        }
    }
    for r in rows.iter_mut() {
        let code = r.employee_code.to_lowercase();
        if leaders.contains(&code) && !is_manager(&r.employee_role_name) && !on_leave(&code, r.target_date) {
            r.kpi = sums.get(&(code, r.target_date)).copied().unwrap_or(r.kpi.zip(r.kpi, |_, _| 0.0));
        }
    }
    warnings
}

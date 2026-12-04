//! What the UI shows for a period. Every number here comes from kpi-engine; React only displays it.

use chrono::NaiveDate;
use kpi_db::{CalculationRow, ImportRow, PeriodInputs, PeriodRow};
use kpi_engine::*;
use serde::Serialize;
use std::collections::BTreeMap;

#[derive(Debug, Serialize)]
pub struct EmployeeAlloc {
    pub code: String,
    pub dt_pct: f64,
    pub bill_pct: f64,
}

/// Where an employee sits in the tree, for the shift filter.
#[derive(Debug, Serialize)]
pub struct Placement {
    /// "Quản lý", "Ca sáng", "Ca tối", "Ca khuya"
    pub team: String,
    /// Shift code for members ("18-4"), `None` for manager and leaders.
    pub shift: Option<String>,
    pub leader: bool,
}

#[derive(Debug, Serialize)]
pub struct ShiftTotals {
    pub headcount: f64,
    pub pct: f64,
    pub revenue: f64,
}

#[derive(Debug, Serialize)]
pub struct AllocationView {
    pub targets: MonthlyTargets,
    pub shift_results: Vec<ShiftResult>,
    /// Row 12 of the shift table: B12 = ΣB, D12 = ΣD (must be 100%), F12 = ΣF.
    pub shift_totals: ShiftTotals,
    pub nodes: Vec<NodeAllocation>,
    pub allocations: Vec<EmployeeAlloc>,
    /// Σ %dt of the tree = the manager node's D16 (should be 100%).
    pub tree_total_pct: f64,
    pub placements: BTreeMap<String, Placement>,
    pub warnings: Vec<String>,
}

pub fn team_name(t: &Team) -> String {
    if !t.name.trim().is_empty() {
        return t.name.trim().to_string();
    }
    match t.kind {
        TeamKind::Morning => "Ca sáng",
        TeamKind::Evening => "Ca tối",
        TeamKind::Night => "Ca khuya",
    }
    .into()
}

/// Runs the `So do` part of the engine (no DB): used for saved periods and for unsaved previews.
pub fn allocation_view(params: &MonthlyParams, shifts: &[ShiftConfig], tree: &Tree) -> AllocationView {
    let targets = compute_targets(params);
    let a = allocate(&targets, params, shifts, tree);
    let tree_total_pct = a
        .nodes
        .iter()
        .find(|n| n.position == Position::Manager)
        .map(|n| n.dt_pct)
        .unwrap_or(0.0);
    let mut allocations: Vec<EmployeeAlloc> = a
        .by_code
        .iter()
        .map(|(code, x)| EmployeeAlloc {
            code: code.clone(),
            dt_pct: x.dt_pct,
            bill_pct: x.bill_pct,
        })
        .collect();
    allocations.sort_by(|x, y| x.code.cmp(&y.code));
    let mut placements = BTreeMap::new();
    if let Some(m) = &tree.manager {
        placements.insert(
            m.to_lowercase(),
            Placement {
                team: "Quản lý".into(),
                shift: None,
                leader: false,
            },
        );
    }
    for t in &tree.teams {
        if let Some(l) = &t.leader {
            placements.insert(
                l.to_lowercase(),
                Placement {
                    team: team_name(t),
                    shift: None,
                    leader: true,
                },
            );
        }
        for s in &t.members {
            if let Some(e) = &s.employee {
                placements.insert(
                    e.to_lowercase(),
                    Placement {
                        team: team_name(t),
                        shift: Some(s.shift.clone()),
                        leader: false,
                    },
                );
            }
        }
    }
    let shift_totals = ShiftTotals {
        headcount: shifts.iter().map(|s| s.headcount).sum(),
        pct: a.shifts.iter().map(|s| s.total_pct).sum(),
        revenue: a.shifts.iter().map(|s| s.revenue_total).sum(),
    };
    AllocationView {
        targets,
        shift_totals,
        shift_results: a.shifts,
        nodes: a.nodes,
        allocations,
        tree_total_pct,
        placements,
        warnings: a.warnings.iter().map(ToString::to_string).collect(),
    }
}

#[derive(Debug, Serialize)]
pub struct DayTarget {
    pub target: DailyStoreTarget,
    /// The 9 output metrics of the store for this day = what QUẢN LÝ receives (Rule B).
    pub kpi: KpiValues,
}

#[derive(Debug, Serialize)]
pub struct PeriodView {
    pub period: PeriodRow,
    pub days_in_month: u32,
    pub params: MonthlyParams,
    pub shifts: Vec<ShiftConfig>,
    pub tree: Tree,
    pub allocation: AllocationView,
    pub days: Vec<DayTarget>,
    pub employee_count: usize,
    /// Allocation, daily-target and month-total checks, in Vietnamese.
    pub warnings: Vec<String>,
    pub imports: Vec<ImportRow>,
    pub calculations: Vec<CalculationRow>,
}

pub fn period_view(period: PeriodRow, inp: PeriodInputs, imports: Vec<ImportRow>, calculations: Vec<CalculationRow>) -> PeriodView {
    let allocation = allocation_view(&inp.params, &inp.shifts, &inp.tree);
    let days: Vec<DailyStoreTarget> = inp.days.into_iter().map(|(_, d)| d).collect();
    let mut warnings = allocation.warnings.clone();
    if days.is_empty() {
        warnings.push("Chưa import target ngày cho tháng này".into());
    } else {
        warnings.extend(validate_daily_targets(inp.params.month, &days).iter().map(ToString::to_string));
        warnings.extend(check_month_totals(&allocation.targets, &days).iter().map(ToString::to_string));
    }
    // a non-manager outside the tree gets no KPI: say so before generating
    for (_, e) in &inp.employees {
        if !is_manager(&e.role) && !allocation.allocations.iter().any(|a| a.code == e.code.to_lowercase()) {
            warnings.push(
                Warning::MissingAllocation {
                    employee_code: e.code.clone(),
                }
                .to_string(),
            );
        }
    }
    PeriodView {
        days_in_month: days_in_month(inp.params.month),
        period,
        params: inp.params,
        shifts: inp.shifts,
        tree: inp.tree,
        allocation,
        days: days
            .into_iter()
            .map(|d| DayTarget {
                kpi: KpiValues::manager(&d),
                target: d,
            })
            .collect(),
        employee_count: inp.employees.len(),
        warnings,
        imports,
        calculations,
    }
}

#[derive(Debug, Serialize)]
pub struct DailyPreview {
    pub file: kpi_excel::DailyTargetsFile,
    pub warnings: Vec<String>,
    /// False when the import would be refused (duplicate/out-of-month dates, invalid numbers).
    pub importable: bool,
}

pub fn daily_preview(month: NaiveDate, file: kpi_excel::DailyTargetsFile) -> DailyPreview {
    // with a column still unknown every day would warn about it: show the column issue only
    let columns_ok = file.columns.iter().all(|m| m.col.is_some());
    let w = if columns_ok {
        validate_daily_targets(month, &file.days)
    } else {
        vec![]
    };
    let importable = columns_ok && !file.days.is_empty() && !w.iter().any(|w| !matches!(w, Warning::MissingDate { .. }));
    DailyPreview {
        warnings: w.iter().map(ToString::to_string).collect(),
        file,
        importable,
    }
}

#[derive(Debug, Serialize)]
pub struct WorkbookPreview {
    pub data: kpi_excel::WorkbookData,
    pub allocation: AllocationView,
    pub daily: DailyPreview,
}

#[cfg(test)]
mod tests {
    use super::*;

    fn wb() -> kpi_excel::WorkbookData {
        let p = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../crates/kpi-excel/tests/data/Chia KPI.xlsx");
        kpi_excel::read_workbook(&p, &Default::default()).unwrap()
    }

    #[test]
    fn workbook_allocation_view() {
        let d = wb();
        let v = allocation_view(&d.params, &d.shifts, &d.tree);
        assert!((v.tree_total_pct - 1.0).abs() < 1e-12);
        assert!(v.warnings.is_empty(), "{:?}", v.warnings);
        assert_eq!(v.placements["phonght"].team, "Quản lý");
        assert!(v.placements["ducth"].leader);
        assert_eq!(v.placements["linhln2885"].shift.as_deref(), Some("18-4"));
        // 13 tree members incl. the manager (D16 = 100%); Rule B never reads the manager's factor
        assert_eq!(v.allocations.len(), 13);
        let preview = daily_preview(d.params.month, d.daily);
        assert!(preview.importable && preview.warnings.is_empty());
    }

    #[test]
    fn wrong_month_is_not_importable() {
        let d = wb();
        let p = daily_preview(NaiveDate::from_ymd_opt(2026, 12, 1).unwrap(), d.daily);
        assert!(!p.importable);
    }
}

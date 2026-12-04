use crate::{MonthlyParams, MonthlyTargets, ShiftConfig, TeamKind, Tree, Warning};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};

/// `So do` shift table row result (columns D, E, F, G).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ShiftResult {
    pub code: String,
    /// D = B × C
    pub total_pct: f64,
    /// E = C × B1
    pub revenue_per_employee: f64,
    /// F = E × B
    pub revenue_total: f64,
    /// G (input, or derived like G10/G11)
    pub tbb: f64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum Position {
    Manager,
    Leader,
    Member,
}

/// One tree node `So do`!C16:G32. Empty slots have zeros and no %bill.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct NodeAllocation {
    pub position: Position,
    /// Index into `Tree::teams`; `None` for the manager.
    pub team: Option<usize>,
    pub shift: Option<String>,
    pub employee: Option<String>,
    /// D: % doanh thu (%dt)
    pub dt_pct: f64,
    /// E: doanh thu
    pub revenue: f64,
    /// F: số bill
    pub bills: f64,
    /// G: % bill. None for the manager (G16 is empty) and empty slots.
    pub bill_pct: Option<f64>,
}

/// Columns L (%dt) and M (%bill) of `So do`!I2:M14. Two separate factors, never merged.
#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct EmployeeAllocation {
    pub dt_pct: f64,
    pub bill_pct: f64,
}

#[derive(Debug, Clone, PartialEq, Serialize)]
pub struct AllocationResult {
    pub shifts: Vec<ShiftResult>,
    /// Sheet order: manager, then each team's leader followed by its members.
    pub nodes: Vec<NodeAllocation>,
    /// Keyed by lower-case employee code (VLOOKUP is case-insensitive, D5).
    pub by_code: HashMap<String, EmployeeAllocation>,
    pub warnings: Vec<Warning>,
}

impl AllocationResult {
    pub fn get(&self, code: &str) -> Option<&EmployeeAllocation> {
        self.by_code.get(&code.to_lowercase())
    }
}

/// Reproduces `So do`: shift table, tree D/E/F/G and the L/M lookups.
pub fn allocate(t: &MonthlyTargets, p: &MonthlyParams, shifts: &[ShiftConfig], tree: &Tree) -> AllocationResult {
    let mut warnings = Vec::new();
    let shift_results = compute_shifts(t, p, shifts);
    let shift = |code: &str| shift_results.iter().zip(shifts).find(|(r, _)| r.code == code);

    let mut nodes = vec![NodeAllocation {
        position: Position::Manager,
        team: None,
        shift: None,
        employee: tree.manager.clone(),
        dt_pct: 0.0,
        revenue: 0.0,
        bills: 0.0,
        bill_pct: None,
    }];
    // E17/F17: morning leader totals, used by the evening/night bill formula.
    let (mut morning_rev, mut morning_bills) = (0.0, 0.0);
    let mut team_order: Vec<usize> = (0..tree.teams.len()).collect();
    // morning teams first so their totals exist; output order is restored below
    team_order.sort_by_key(|&i| tree.teams[i].kind != TeamKind::Morning);
    let mut per_team: Vec<Vec<NodeAllocation>> = vec![vec![]; tree.teams.len()];

    for ti in team_order {
        let team = &tree.teams[ti];
        let mut members = Vec::new();
        for slot in &team.members {
            let mut n = NodeAllocation {
                position: Position::Member,
                team: Some(ti),
                shift: Some(slot.shift.clone()),
                employee: slot.employee.clone(),
                dt_pct: 0.0,
                revenue: 0.0,
                bills: 0.0,
                bill_pct: None,
            };
            match (&slot.employee, shift(&slot.shift)) {
                (None, _) => {}
                (Some(_), None) => warnings.push(Warning::UnknownShift { shift: slot.shift.clone() }),
                (Some(_), Some((sr, cfg))) => {
                    n.dt_pct = cfg.pct; // D = C_ca × COUNTA(C)
                    n.revenue = n.dt_pct * t.revenue; // E = D × B1
                    n.bills = if team.kind == TeamKind::Morning {
                        n.revenue / sr.tbb // F = E / G_ca
                    } else {
                        (t.bills - morning_bills) * n.revenue / (t.revenue - morning_rev)
                        // F = (C2−F17)×E/(B1−E17)
                    };
                    n.bill_pct = Some(n.bills / t.bills); // G = F / C2
                }
            }
            members.push(n);
        }
        let dt_pct = members.iter().fold(0.0, |s, n| s + n.dt_pct);
        let bills = members.iter().fold(0.0, |s, n| s + n.bills);
        let leader = NodeAllocation {
            position: Position::Leader,
            team: Some(ti),
            shift: None,
            employee: team.leader.clone(),
            dt_pct,
            revenue: dt_pct * t.revenue,
            bills,
            bill_pct: Some(bills / t.bills),
        };
        if team.kind == TeamKind::Morning {
            morning_rev += leader.revenue;
            morning_bills += leader.bills;
        }
        per_team[ti].push(leader);
        per_team[ti].extend(members);
    }
    for team_nodes in per_team {
        let leader = &team_nodes[0];
        // D16 = SUM(D17,D21,D27); E16, F16 likewise
        nodes[0].dt_pct += leader.dt_pct;
        nodes[0].revenue += leader.revenue;
        nodes[0].bills += leader.bills;
        nodes.extend(team_nodes);
    }
    if (nodes[0].dt_pct - 1.0).abs() > 1e-9 {
        warnings.push(Warning::TreeTotalNot100 { total: nodes[0].dt_pct });
    }

    // L = VLOOKUP(J, C16:G32, 2) includes the manager row; M = VLOOKUP(J, C17:G32, 5) does not.
    let mut seen = HashSet::new();
    let mut by_code = HashMap::new();
    for n in &nodes {
        let Some(code) = n.employee.as_ref().map(|c| c.to_lowercase()) else {
            continue;
        };
        if !seen.insert(code.clone()) {
            warnings.push(Warning::DuplicateAssignment { employee_code: code });
            continue;
        }
        let same = |m: &&NodeAllocation| m.employee.as_ref().is_some_and(|c| c.to_lowercase() == code);
        let dt = nodes.iter().find(same).map(|m| m.dt_pct);
        let bill = nodes
            .iter()
            .filter(|m| m.position != Position::Manager)
            .find(same)
            .and_then(|m| m.bill_pct);
        if let (Some(dt_pct), Some(bill_pct)) = (dt, bill) {
            by_code.insert(code, EmployeeAllocation { dt_pct, bill_pct });
        }
    }
    AllocationResult {
        shifts: shift_results,
        nodes,
        by_code,
        warnings,
    }
}

/// Shift table D/E/F/G. Shifts without a TBB get
/// `G10 = G11 = (B3×B12 − Σ(G×B of the others)) / Σ(B of the derived shifts)`.
pub fn compute_shifts(t: &MonthlyTargets, p: &MonthlyParams, shifts: &[ShiftConfig]) -> Vec<ShiftResult> {
    let total_count = shifts.iter().fold(0.0, |s, x| s + x.headcount);
    let known = shifts.iter().filter_map(|x| x.tbb.map(|g| g * x.headcount)).fold(0.0, |s, v| s + v);
    let derived_count = shifts.iter().filter(|x| x.tbb.is_none()).fold(0.0, |s, x| s + x.headcount);
    let derived_tbb = (p.tbb * total_count - known) / derived_count;
    shifts
        .iter()
        .map(|x| {
            let e = x.pct * t.revenue;
            ShiftResult {
                code: x.code.clone(),
                total_pct: x.headcount * x.pct,
                revenue_per_employee: e,
                revenue_total: e * x.headcount,
                tbb: x.tbb.unwrap_or(derived_tbb),
            }
        })
        .collect()
}

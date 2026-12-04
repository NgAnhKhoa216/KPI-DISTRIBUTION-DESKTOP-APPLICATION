use crate::MonthlyParams;
use chrono::{Datelike, NaiveDate};
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize)]
pub struct MonthlyTargets {
    /// `So do`!B1
    pub revenue: f64,
    /// `So do`!C2
    pub bills: f64,
}

/// `DAY(EOMONTH(d, 0))`
pub fn days_in_month(d: NaiveDate) -> u32 {
    let (y, m) = if d.month() == 12 {
        (d.year() + 1, 1)
    } else {
        (d.year(), d.month() + 1)
    };
    NaiveDate::from_ymd_opt(y, m, 1).unwrap().pred_opt().unwrap().day()
}

/// B1 `=DAY(EOMONTH(D1,0))*B2*B3*24+B4`, C2 `=B2*DAY(EOMONTH(D1,0))*24`, where 24 is the room count:
/// tổng bill = vòng tua × số ngày × số phòng, target = tổng bill × Tbb + quà.
/// Operand order follows the sheet so the floats match Excel exactly.
pub fn compute_targets(p: &MonthlyParams) -> MonthlyTargets {
    let days = days_in_month(p.month) as f64;
    MonthlyTargets {
        revenue: days * p.vong_tua * p.tbb * p.rooms + p.qua,
        bills: p.vong_tua * days * p.rooms,
    }
}

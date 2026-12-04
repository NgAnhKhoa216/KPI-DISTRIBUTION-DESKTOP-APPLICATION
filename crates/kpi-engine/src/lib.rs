//! KPI calculation engine for `Chia KPI.xlsx`.
//!
//! Pure functions only: no I/O, no database. Every formula maps to a cell range documented in
//! `docs/phase1/FORMULA_SPEC.md`; the mapping is listed in `docs/phase2/ENGINE.md`.
//! All numbers are `f64` so results match Excel bit for bit.

mod allocation;
mod kpi;
mod model;
mod monthly;
mod validation;

pub use allocation::*;
pub use kpi::*;
pub use model::*;
pub use monthly::*;
pub use validation::*;

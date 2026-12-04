use chrono::NaiveDate;
use serde::{Deserialize, Serialize};

/// Manual inputs of `So do`: D1 (month), B2 (vòng tua), B3 (Tbb), B4 (quà), and the store's
/// room count (the literal `24` in B1/C2 of the template).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct MonthlyParams {
    pub month: NaiveDate,
    /// Lượt khách mỗi phòng mỗi ngày.
    pub vong_tua: f64,
    pub tbb: f64,
    pub qua: f64,
    /// Số phòng của chi nhánh.
    #[serde(default = "default_rooms")]
    pub rooms: f64,
}

/// Room count of the template store (`24` in `So do`!B1/C2).
pub const DEFAULT_ROOMS: f64 = 24.0;
fn default_rooms() -> f64 {
    DEFAULT_ROOMS
}

/// One row of the shift table `So do`!A7:G11.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct ShiftConfig {
    /// e.g. "9-19", "18-4"; tree slots refer to it.
    pub code: String,
    /// B: số lượng.
    pub headcount: f64,
    /// C: % per employee of this shift.
    pub pct: f64,
    /// G: KH TBB. `None` = derived like G10/G11.
    pub tbb: Option<f64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum TeamKind {
    Morning,
    Evening,
    Night,
}

/// One staff slot `PV (<shift>)` in the tree.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Slot {
    pub shift: String,
    /// Employee code; `None` = empty slot.
    pub employee: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Team {
    /// Bill rule: `Morning` = bill from the shift's TBB; others share the bills left after morning teams.
    pub kind: TeamKind,
    /// Display name ("Ca sáng", "Ca chiều"...); empty = default name of `kind`.
    #[serde(default)]
    pub name: String,
    /// Trưởng ca (GIÁM SÁT) employee code.
    pub leader: Option<String>,
    pub members: Vec<Slot>,
}

/// Employee tree `So do`!A16:G32: manager on top, then teams in sheet order.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Tree {
    pub manager: Option<String>,
    pub teams: Vec<Team>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Employee {
    pub code: String,
    pub name: String,
    /// Sale code, text so leading zeros survive ("0150").
    pub sale: String,
    pub role: String,
    pub store_code: String,
    pub store_name: String,
}

/// One row of `Taget ngay` (columns C..W; B is the store, X is derived).
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct DailyStoreTarget {
    pub date: NaiveDate,
    /// C Doanh thu tổng
    pub revenue_total: f64,
    /// D Doanh thu ngành hàng
    pub revenue_category: f64,
    /// E Doanh thu COMBO
    pub revenue_combo: f64,
    /// F Điểm THỨC UỐNG
    pub points_drink: f64,
    /// G Điểm THỨC ĂN
    pub points_food: f64,
    /// H Điểm COMBO
    pub points_combo: f64,
    /// I Điểm COMBO KHUYA
    pub points_combo_night: f64,
    /// J Điểm COMBO SÁNG
    pub points_combo_morning: f64,
    /// K Điểm COMBO THƯỜNG
    pub points_combo_regular: f64,
    /// L Sản lượng COMBO KHUYA
    pub qty_combo_night: f64,
    /// M Sản lượng COMBO SÁNG
    pub qty_combo_morning: f64,
    /// N Sản lượng COMBO THƯỜNG
    pub qty_combo_regular: f64,
    /// O Sản lượng THỨC ĂN
    pub qty_food: f64,
    /// P Sản lượng THỨC UỐNG
    pub qty_drink: f64,
    /// Q Sản lượng QUÀ
    pub qty_gift: f64,
    /// R Điểm QUÀ
    pub points_gift: f64,
    /// S Điểm NGÀNH HÀNG
    pub points_category: f64,
    /// T Số bill
    pub bill_count: f64,
    /// U Điểm KEM
    pub points_ice_cream: f64,
    /// V Điểm PIZZA
    pub points_pizza: f64,
    /// W Điểm BẮP RANG BƠ
    pub points_popcorn: f64,
}

impl DailyStoreTarget {
    /// X Sản lượng COMBO `=SUM(L:N)`.
    pub fn qty_combo(&self) -> f64 {
        self.qty_combo_night + self.qty_combo_morning + self.qty_combo_regular
    }

    /// Every numeric field with its name, for validation and storage.
    pub fn fields(&self) -> [(&'static str, f64); 21] {
        [
            ("revenue_total", self.revenue_total),
            ("revenue_category", self.revenue_category),
            ("revenue_combo", self.revenue_combo),
            ("points_drink", self.points_drink),
            ("points_food", self.points_food),
            ("points_combo", self.points_combo),
            ("points_combo_night", self.points_combo_night),
            ("points_combo_morning", self.points_combo_morning),
            ("points_combo_regular", self.points_combo_regular),
            ("qty_combo_night", self.qty_combo_night),
            ("qty_combo_morning", self.qty_combo_morning),
            ("qty_combo_regular", self.qty_combo_regular),
            ("qty_food", self.qty_food),
            ("qty_drink", self.qty_drink),
            ("qty_gift", self.qty_gift),
            ("points_gift", self.points_gift),
            ("points_category", self.points_category),
            ("bill_count", self.bill_count),
            ("points_ice_cream", self.points_ice_cream),
            ("points_pizza", self.points_pizza),
            ("points_popcorn", self.points_popcorn),
        ]
    }
}

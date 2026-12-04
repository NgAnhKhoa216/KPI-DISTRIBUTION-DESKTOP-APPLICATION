# Đặc tả công thức – Chia KPI.xlsx (Phase 1)

Nguồn: `Chia KPI.xlsx` (tháng 11/2026, cửa hàng ICOOL Dương Bá Trạc).
Workbook gốc là nguồn chuẩn. Tài liệu này mô tả **đúng như công thức đang chạy**, kể cả các điểm bất thường (mục 6). Không có công thức nào bị sửa.

Kiểm chứng: `reference_engine.py` tái hiện toàn bộ logic và khớp **100%** với giá trị Excel đã tính:
- 420 dòng × 9 chỉ số = 3.780 ô ở sheet `KPI target nhân viên ngày`, sai số tương đối tối đa = 0.
- Mọi ô D/E/F/G của `So do` (bảng ca + sơ đồ cây) và L/M (%dt, %bill), sai số < 1e-12.

---

## 1. Vai trò từng sheet

| Sheet | Vai trò | Loại |
|---|---|---|
| `So do` | Target tháng, bảng ca, sơ đồ cây nhân viên, tính %dt và %bill | Cấu hình + tính toán |
| `Taget ngay` | Target ngày của cửa hàng (30 ngày × 24 cột) | Đầu vào (import) |
| `KPI target nhân viên ngày` | Kết quả: 1 dòng / nhân viên / ngày (14 NV × 30 ngày = 420 dòng) | Đầu ra (file import) |
| `Kế Hoạch` | Tổng hợp tháng theo nhân viên + kiểm tra "Đúng số/Lệch số" | Báo cáo tổng hợp |
| `_mapping` | Mã nhóm KPI → tên hiển thị (BIA_DRINK, COMBO, GIFT, FOOD) | Tra cứu |

---

## 2. Sheet `So do` – Target tháng và phân bổ

### 2.1 Tham số tháng (ô nhập tay: D1, B2, B3, B4)

| Ô | Tên | Công thức / giá trị | Giá trị T11/2026 |
|---|---|---|---|
| D1 | Tháng | nhập tay (ngày đầu tháng) | 2026-11-01 |
| B2 | Vòng tua (bill/giờ) | nhập tay | 2,77916666666667 |
| B3 | Tbb (doanh thu TB/bill) | nhập tay | 1.809.237,6311844077 |
| B4 | Quà | nhập tay | 12.715.500 |
| **B1** | **Target doanh thu tháng** | `=DAY(EOMONTH(D1,0)) * B2 * B3 * 24 + B4` | 3.633.000.000 |
| **C2** | **Tổng bill tháng** | `=B2 * DAY(EOMONTH(D1,0)) * 24` | 2.001 |

```
days        = số ngày trong tháng (EOMONTH)
target      = days × vong_tua × tbb × 24 + qua
bills_month = vong_tua × days × 24
```

### 2.2 Bảng ca (dòng 7–11)

| Dòng | Ca | B: Số lượng | C: % mỗi NV | G: KH TBB |
|---|---|---|---|---|
| 7 | 9h–19h | 1 | 5,5% | 700.000 (nhập tay) |
| 8 | 12h–22h | 0 | 5,4% | 1.100.000 (nhập tay) |
| 9 | 14h–24h | 1 | 7,75% | 1.300.000 (nhập tay) |
| 10 | 18h–4h | 6 | `=10.35%+0.15625%` = 10,50625% | công thức G10 |
| 11 | 21h–7h | 2 | `=11.7%+0.15625%` = 11,85625% | công thức G11 |

Công thức mỗi dòng ca r:
- `D_r = B_r × C_r` (tổng % của ca)
- `E_r = C_r × B1` (doanh thu 1 NV của ca)
- `F_r = E_r × B_r` (doanh thu cả ca)
- `G10 = G11 = (B3 × B12 − (G7×B7 + G8×B8 + G9×B9)) / (B10 + B11)` → TBB ca tối/khuya được suy ra để TBB bình quân gia quyền = B3.
- Tổng: `B12 = ΣB`, `D12 = ΣD` (phải = 100%), `F12 = ΣF`, `G12 = Σ(G×B)/B12` (= B3).

### 2.3 Sơ đồ cây nhân viên (dòng 16–32)

| Dòng | Vị trí | Cột C (tên) |
|---|---|---|
| 16 | Tổng – Quản lý | Phonght |
| 17 | Trưởng ca sáng | ducth |
| 18–20 | PV (9h-19h), PV (12h-22h), PV (14h-24h) | dudt4823, (trống), lamnt4424 |
| 21 | Trưởng ca tối | nghiant01 |
| 22–26 | PV (21h-7h), PV (18h-4h) ×4 | thinhnh, linhln2885, themtv3387, nghianv4268, (trống) |
| 27 | Trưởng ca khuya | Phongpt1344 |
| 28–32 | PV (21h-7h), PV (18h-4h) ×4 | namnh4606, ngoantt3614, thiennha3130, tinhnt1741, (trống) |

Cột: D = % doanh thu, E = Doanh thu, F = Số bill, G = % bill.

**Phục vụ ca sáng** (dòng 18–20, mỗi dòng gắn cố định với 1 dòng ca: 18→C7, 19→C8, 20→C9):
```
D = IF(C="", "", C_ca × COUNTA(C))        -- = % của ca nếu có tên
E = D × B1
F = E / G_ca                               -- bill = doanh thu / TBB của ca
G = F / C2
```

**Phục vụ ca tối & khuya** (dòng 22–26, 28–32; slot 21h-7h → $C$11, slot 18h-4h → $C$10):
```
D = IF(C="", "", C_ca × COUNTA(C))
E = D × B1
F = (C2 − F17) × E / (B1 − E17)            -- bill còn lại sau ca sáng, chia theo tỷ lệ doanh thu
G = F / C2
```

**Trưởng ca** (dòng 17, 21, 27): `D = ΣD đội`, `E = D × B1`, `F = ΣF đội`, `G = F / C2`.
→ %dt của Giám sát = tổng %dt của đội (ducth 13,25%, nghiant01 43,375%, phongpt1344 43,375%).

**Quản lý** (dòng 16): `D16 = SUM(D17,D21,D27)` (=100%), `E16`, `F16` tương tự. Không có G16.

### 2.4 Bảng %dt / %bill theo nhân viên (I2:M14)

| Cột | Ý nghĩa | Công thức |
|---|---|---|
| I | Mã nv (= Sale) | nhập tay |
| J | Mã order (= employee_code) | nhập tay |
| K | Ca (nhãn) | nhập tay – **không dùng trong tính toán** |
| **L** | **%dt** | `=VLOOKUP(J, $C$16:$G$32, 2, 0)` → cột D của sơ đồ cây |
| **M** | **%bill** | `=VLOOKUP(J, $C$17:$G$32, 5, 0)` → cột G của sơ đồ cây |

Kết quả T11/2026:

| code | role | %dt | %bill |
|---|---|---|---|
| ducth | GIÁM SÁT | 0,1325 | 0,2508909007 |
| nghiant01 | GIÁM SÁT | 0,43375 | 0,3745545496 |
| phongpt1344 | GIÁM SÁT | 0,43375 | 0,3745545496 |
| thinhnh, namnh4606 | PHỤC VỤ (21h-7h) | 0,1185625 | 0,1023818416 |
| linhln2885, themtv3387, nghianv4268, ngoantt3614, thiennha3130, tinhnt1741 | PHỤC VỤ (18h-4h) | 0,1050625 | 0,0907242360 |
| dudt4823 | PHỤC VỤ (9h-19h) | 0,055 | 0,1426536732 |
| lamnt4424 | PHỤC VỤ (14h-24h) | 0,0775 | 0,1082372275 |
| phonght | QUẢN LÝ | – (không có trong bảng) | – |

%dt và %bill **khác nhau** và phải lưu thành 2 trường riêng.

---

## 3. Sheet `Taget ngay` – Target ngày cửa hàng

Header ở dòng 4, dữ liệu dòng 5–34 (mỗi ngày 1 dòng). Cột A là kiểu Date.

| Cột | Tên | Dùng trong output? |
|---|---|---|
| A | Ngày | khoá ngày |
| B | Chi nhánh | không |
| C | Doanh thu tổng | không (Σ tháng = B1 = 3.633.000.000 → dùng để kiểm tra) |
| D | Doanh thu ngành hàng | không |
| E | Doanh thu COMBO | không |
| F | Điểm THỨC UỐNG | **BIA_DRINK** |
| G | Điểm THỨC ĂN | **FOOD** |
| H | Điểm COMBO | **COMBO** |
| I, J, K | Điểm COMBO KHUYA/SÁNG/THƯỜNG | không |
| L, M, N | Sản lượng COMBO KHUYA/SÁNG/THƯỜNG | qua X |
| O | Sản lượng THỨC ĂN | **FOOD_QTY** |
| P | Sản lượng THỨC UỐNG | **BIA_DRINK_QTY** |
| Q | Sản lượng QUÀ | **GIFT_QTY (chỉ Quản lý)** |
| R | Điểm QUÀ | **GIFT**, và **GIFT_QTY của NV thường** (xem D1) |
| S | Điểm NGÀNH HÀNG | không |
| T | Số bill | **bill_count_target** (Σ tháng = C2 = 2.001) |
| U, V, W | Điểm KEM / PIZZA / BẮP RANG BƠ | không |
| X | Sản lượng COMBO | `=SUM(L:N)` → **COMBO_QTY** |

---

## 4. Sheet `KPI target nhân viên ngày` – Đầu ra

Header 2 dòng: dòng 6 (tiếng Việt), dòng 7 (mã cột import). Dữ liệu từ dòng 8. Sắp xếp: theo nhân viên (thứ tự của `Kế Hoạch`), mỗi NV 30 ngày liên tiếp.

Cột A–G là giá trị nhập tay (text): `target_date` dạng text `'2026-11-01'`, `store_code` = `'7'`, `store_name`, `employee_code`, `employee_name`, `employee_sale` (text, giữ số 0 đầu như `'0150'`), `employee_role_name`. Cột Q `tree_rule_warning` = chuỗi rỗng.

### 4.1 Quy tắc B – QUẢN LÝ (dòng 8–37, phonght) = 100% target ngày

| Cột output | Công thức Excel | Nguồn |
|---|---|---|
| H bill_count_target | `='Taget ngay'!T{n}` | Số bill |
| I BIA_DRINK | `='Taget ngay'!F{n}` | Điểm THỨC UỐNG |
| J COMBO | `='Taget ngay'!H{n}` | Điểm COMBO |
| K GIFT | `='Taget ngay'!R{n}` | Điểm QUÀ |
| L FOOD | `='Taget ngay'!G{n}` | Điểm THỨC ĂN |
| M BIA_DRINK_QTY | `='Taget ngay'!P{n}` | Sản lượng THỨC UỐNG |
| N COMBO_QTY | `=SUM('Taget ngay'!L{n}:N{n})` | = X |
| O GIFT_QTY | `='Taget ngay'!Q{n}` | **Sản lượng QUÀ** |
| P FOOD_QTY | `='Taget ngay'!O{n}` | Sản lượng THỨC ĂN |

Không nhân %dt, không nhân %bill, không chia. Khớp ví dụ của bạn: 01/11 → bill 55, BIA_DRINK 261, FOOD 168, COMBO 291, GIFT 3, BIA_DRINK_QTY 689.

### 4.2 Quy tắc A – NV thường (GIÁM SÁT, PHỤC VỤ; dòng 38–427)

Mẫu chung: `SUMIF('Taget ngay'!$A:$A, A{r}, 'Taget ngay'!<cột>) × VLOOKUP($D{r}, 'So do'!$J$2:$M$14, <k>, 0)`
với k = 3 → %dt (cột L), k = 4 → %bill (cột M).

| Cột output | Nguồn `Taget ngay` | Hệ số |
|---|---|---|
| H bill_count_target | T Số bill | **%bill** (k=4) |
| I BIA_DRINK | F | %dt |
| J COMBO | H | %dt |
| K GIFT | R Điểm QUÀ | %dt |
| L FOOD | G | %dt |
| M BIA_DRINK_QTY | P | %dt |
| N COMBO_QTY | X (=SUM L:N) | %dt |
| O GIFT_QTY | **R Điểm QUÀ** ⚠ D1 | %dt |
| P FOOD_QTY | O | %dt |

Không làm tròn: giá trị giữ nguyên số thập phân (vd 13,3429).

---

## 5. Sheet `Kế Hoạch` – Tổng hợp tháng

Mỗi dòng nhân viên: `=SUMIF('KPI target nhân viên ngày'!$D:$D, $B{r}, <cột KPI>)` (cột F→H, G→I, … N→P).
Dòng Giám sát = SUM các PV trong đội (F9=SUM(F10:F13), F14=SUM(F15:F16), F17=SUM(F18:F21)).
Quản lý: F8 = `SUM(F9,F14,F17)`; G8..N8 = SUMIF của chính Quản lý (= tổng store).
Dòng 22: `=IF(SUM(X9,X14,X17)=X8,"Đúng số","Lệch số")` – kiểm tra tổng 3 đội = tổng cửa hàng.

---

## 6. Điểm bất thường (BÁO CÁO – CHƯA SỬA)

App sẽ **giữ nguyên hành vi gốc** cho đến khi bạn xác nhận.

| # | Vị trí | Mô tả | Ảnh hưởng T11/2026 |
|---|---|---|---|
| **D1** | `KPI…ngày`!O38:O427 | `Sản lượng QUÀ TẶNG` (GIFT_QTY) của NV thường lấy cột **R (Điểm QUÀ)**, trong khi Quản lý (O8:O37) lấy cột **Q (Sản lượng QUÀ)**. Header là "Sản lượng" ⇒ có vẻ phải là Q. | Không thấy lệch vì Q = R ở cả 30 ngày. Sẽ lệch ngay khi tháng sau Q ≠ R. **Đã xác nhận 04/12/2026: GIỮ cột R như Excel.** |
| **D2** | `Kế Hoạch`!I15, I16, I18:I21 | Cột `Điểm QUÀ TẶNG` của 6 PV là **số nhập cứng** (0,17; 0,23; 0,36; 0,32; 0,32; 0,32) thay vì SUMIF. Giá trị đúng theo công thức: 6,985; 9,8425; 15,0574; 13,3429; 13,3429; 13,3429. | I22 hiện **"Lệch số"** (đội: 0,4 + 55,09 + 1,32 ≠ 127). **Đã xác nhận 04/12/2026: giữ như sheet**, sửa sau nếu cần. |
| **D3** | `Kế Hoạch`!F11:F13 | Số bill của 3 PV lấy từ `So do` (bill tháng) còn các PV khác (F10, F18:F21) SUMIF từ sheet KPI ngày. F8 (Quản lý) = SUM đội, không SUMIF. | Bằng nhau (lệch float ~1e-13), nhưng công thức không thống nhất. |
| **D4** | `So do`!K2:K14 | Nhãn ca không khớp sơ đồ cây: ducth `07h-17h`, nghiant01 `17h-03h` (không có trong bảng ca); lamnt4424 ghi `12h-22h` nhưng nằm ở slot **PV (14h-24h)** và nhận % của ca 14h-24h (7,75%); ca 12h-22h có số lượng 0. | Cột K không tham gia tính toán ⇒ không ảnh hưởng số. App sẽ lấy ca theo **vị trí trong sơ đồ cây**. |
| **D5** | `So do`!L2:M14 | %dt tra cứu vùng `C16:G32` (có dòng Quản lý), %bill tra cứu `C17:G32` (bỏ Quản lý). VLOOKUP không phân biệt hoa/thường: `Phongpt1344` (C27) khớp `phongpt1344`. | Không ảnh hưởng. App so khớp mã NV **không phân biệt hoa/thường**. |
| **D6** | `KPI…ngày`, `So do` | Vùng cố định `'So do'!$J$2:$M$14` (13 NV), slot cây cố định (3 sáng / 5 tối / 5 khuya), danh sách NV ở sheet KPI nhập tay. Thêm NV ⇒ công thức không tự mở rộng. | App dùng danh sách động. |
| **D7** | `So do`!C10, C11 | Hằng số `+0.15625%` cộng thêm vào 10,35% và 11,7% không có chú thích (8 NV × 0,15625% = 1,25%, đúng để ΣD = 100%). | Giữ nguyên làm % cấu hình. Cần xác nhận cách tính khi số NV ca tối/khuya thay đổi. |
| **D8** | `KPI…ngày`!A:G | Ngày là **text** `'2026-11-01'` (Taget ngay là Date); `store_code = '7'` nhập tay, không có nguồn trong workbook. | App cần cấu hình `store_code` cho cửa hàng; xuất ngày dạng text `yyyy-mm-dd`. |

Không phải bất thường nhưng cần nhớ: Giám sát nhận KPI = tổng KPI của đội (do %dt = tổng %dt đội); `Taget ngay`!W có số float lẻ (5.600000000000001) – không dùng.

---

## 7. Ánh xạ sang Rust (Phase 2)

| Excel | Rust (đề xuất) |
|---|---|
| B1, C2 | `monthly::compute_targets(period: &MonthlyParams) -> MonthlyTargets { revenue, bills }` |
| Bảng ca D/E/F/G | `allocation::compute_shifts(&params, &[ShiftConfig]) -> Vec<ShiftResult>` (G10/G11 suy ra) |
| Sơ đồ cây D/E/F/G | `allocation::compute_tree(&targets, &shifts, &Tree) -> Vec<NodeAllocation>`; nhánh `Morning` dùng `E / tbb_ca`, nhánh `Evening/Night` dùng `(bills − F_sáng) × E / (revenue − E_sáng)` |
| L / M | `EmployeeAllocation { dt_pct: Decimal, bill_pct: Decimal }` – 2 trường riêng, lưu snapshot |
| Sheet KPI ngày | `kpi::employee_daily_kpi(day: &DailyStoreTarget, emp: &Employee, alloc: Option<&EmployeeAllocation>) -> DailyEmployeeKpi` |
| Quy tắc B | nhánh đầu tiên: `if emp.role == Role::QUAN_LY { return DailyEmployeeKpi::full(day) }` – không đọc alloc |
| Bảng mapping 4.1/4.2 | hằng `METRIC_MAP: [(Metric, NormalSource, Factor, ManagerSource)]` – một chỗ duy nhất, D1 thể hiện rõ ở dòng GIFT_QTY |
| `Kế Hoạch` | `report::monthly_summary()` + kiểm tra "Đúng số/Lệch số" thành validation warning |

Kiểu số: dùng `f64` để khớp Excel từng bit (fixture so sánh sai số ≤ 1e-9 tương đối); hoặc `rust_decimal` nếu muốn – khi đó so fixture với dung sai 1e-9.

Validation nên có: ΣD cây = 100%; Σ Số bill ngày = C2; Σ Doanh thu tổng ngày ≈ B1; mỗi NV không phải QL phải có allocation; trùng/thiếu ngày; trùng NV trong cây.

---

## 8. Test fixtures (`fixtures/`)

| File | Nội dung |
|---|---|
| `input_so_do.json` | Tham số tháng, bảng ca, sơ đồ cây, danh sách NV (I:K) |
| `input_daily_targets.json` | 30 ngày × 24 cột `Taget ngay` (key = chữ cột) |
| `input_employees.json` | 14 NV: code, name, sale, role, store_code, store_name |
| `expected_so_do.json` | B1, C2, D/E/F/G từng ca, từng nút cây, %dt/%bill từng NV |
| `expected_daily_employee_kpi.json` / `.csv` | 420 dòng đầu ra, khớp 100% với Excel |
| `manager_rule_cases.json` | 30 ngày × 9 chỉ số cho QUẢN LÝ (= target store) |
| `expected_ke_hoach_cached.json` | Giá trị `Kế Hoạch` như Excel đang lưu (gồm cả D2) |

Kịch bản test tối thiểu từ fixtures:
1. `compute_targets` = B1, C2.
2. %dt và %bill từng NV khớp `expected_so_do.json` (2 assert riêng).
3. 420 dòng × 9 chỉ số khớp `expected_daily_employee_kpi.json`.
4. QUẢN LÝ: từng chỉ số = target ngày, mọi ngày; thêm test 2 QUẢN LÝ ⇒ cả 2 nhận 100%.
5. Bill NV thường dùng %bill, không dùng %dt (vd thinhnh 01/11: 55 × 0,10238 = 5,631, không phải 55 × 0,11856).
6. GIFT_QTY NV thường dùng cột R (D1, đã xác nhận giữ nguyên) – test khoá hành vi.
7. Tháng 30/31/28/29 ngày cho B1, C2.

Chạy lại kiểm chứng: `python3 -I reference_engine.py "Chia KPI.xlsx"`.

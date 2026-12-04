# Phase 2 – Rust KPI engine và PostgreSQL

## Cấu trúc

| Crate | Vai trò |
|---|---|
| `crates/kpi-engine` | Engine tính toán thuần (không I/O, không DB). Toàn bộ công thức Excel nằm ở đây. |
| `crates/kpi-db` | Repository PostgreSQL (SQLx): migrations, nhập target ngày, sinh KPI trong 1 transaction, duyệt, lịch sử. |

Kiểu số: `f64` ở Rust, `double precision` ở PostgreSQL ⇒ kết quả khớp Excel từng bit và giữ nguyên khi lưu/đọc DB (có test).

## Công thức Excel → Rust

| Excel (xem `docs/phase1/FORMULA_SPEC.md`) | Rust |
|---|---|
| `So do`!B1 `=DAY(EOMONTH(D1,0))*B2*B3*24+B4`, C2 `=B2*DAY(EOMONTH(D1,0))*24` | `monthly::compute_targets`, `days_in_month` |
| Bảng ca D/E/F/G (dòng 7–11), G10/G11 suy ra | `allocation::compute_shifts` (ca có `tbb = None` được suy ra như G10/G11) |
| Sơ đồ cây D/E/F/G (dòng 16–32) | `allocation::allocate` → `nodes`. PV ca sáng: `F = E / G_ca`; PV ca tối/khuya: `F = (C2 − F17) × E / (B1 − E17)`; trưởng ca = tổng đội; quản lý = tổng 3 trưởng ca |
| L `=VLOOKUP(J,C16:G32,2,0)` (%dt), M `=VLOOKUP(J,C17:G32,5,0)` (%bill) | `AllocationResult::by_code` → `EmployeeAllocation { dt_pct, bill_pct }` (2 trường riêng, so khớp mã không phân biệt hoa/thường) |
| KPI ngày, Quy tắc B (QUẢN LÝ, dòng 8–37) | `KpiValues::manager` – nhánh đầu tiên trong `employee_daily_kpi`, không đọc allocation |
| KPI ngày, Quy tắc A (dòng 38–427) | `KpiValues::normal` – Số bill × %bill, các chỉ số khác × %dt |
| Cả sheet `KPI target nhân viên ngày` | `generate_daily_kpis` (1 dòng / NV / ngày, bỏ trùng có cảnh báo) |

`is_manager` chuẩn hoá Unicode (NFC), bỏ khoảng trắng, không phân biệt hoa/thường, để chữ "QUẢN LÝ" từ Excel dạng tổ hợp vẫn được nhận.

## Điểm bất thường D1–D8: giữ như sheet

- **D1**: `GIFT_QTY` NV thường = Điểm QUÀ (R) × %dt; Quản lý = Sản lượng QUÀ (Q). Khoá bằng test `d1_gift_qty_source_is_locked`.
- **D2**: số nhập cứng ở `Kế Hoạch` là báo cáo, không phải công thức; Phase 2 chưa làm báo cáo `Kế Hoạch`.
- **D3, D7**: không ảnh hưởng số; % ca (kể cả `+0,15625%`) là cấu hình `period_shift_configs.pct`.
- **D4**: ca lấy theo vị trí trong sơ đồ cây, không theo nhãn cột K.
- **D5**: so khớp mã không phân biệt hoa/thường; %bill không tra dòng Quản lý.
- **D6**: danh sách NV, ca, slot đều động (không cố định 13 NV / 17 dòng).
- **D8**: `stores.code` cấu hình theo cửa hàng; ngày xuất dạng `yyyy-mm-dd` (Phase 4).

## Cảnh báo kiểm tra (`Warning`)

Thiếu / trùng / ngoài tháng target ngày, số không hợp lệ (NaN, âm), NV thiếu %dt/%bill, NV trùng trong cây, NV trùng, ca không tồn tại, tổng %dt cây ≠ 100%, Σ số bill ngày ≠ C2, Σ doanh thu ngày ≠ B1. Mỗi cảnh báo có thông báo tiếng Việt (`Display`) và lưu dạng JSON.

## Cơ sở dữ liệu (`crates/kpi-db/migrations/0001_init.sql`)

Bảng: `users`, `stores`, `employee_roles` (có sẵn QUẢN LÝ, GIÁM SÁT, PHỤC VỤ), `employees`, `shifts`, `monthly_kpi_periods`, `monthly_store_targets`, `period_shift_configs`, `employee_shift_assignments` (sơ đồ cây theo kỳ), `import_history`, `daily_store_targets`, `calculation_history`, `employee_allocation_percentages`, `daily_employee_kpis`, `audit_logs`.

- Mỗi dòng KPI trỏ tới: bản tính (`calculation_id` → kỳ → cửa hàng, tháng, phiên bản engine), ngày, nhân viên, dòng target ngày nguồn (`daily_store_target_id`), % phân bổ (`allocation_id`, rỗng với QUẢN LÝ). Tên, mã, nhóm NV được lưu snapshot.
- Mỗi lần import giữ riêng; kỳ dùng import hợp lệ mới nhất. Import có ngày trùng/ngoài tháng/số sai ⇒ `FAILED`, không lưu dòng nào; thiếu ngày ⇒ `WARNING`, vẫn lưu.
- Sinh KPI: 1 transaction, tạo phiên bản mới `PREVIEW`, không đụng phiên bản cũ.
- Duyệt: nếu tháng đã có bản `APPROVED` thì phải `confirm_replace = true`; bản cũ chuyển `SUPERSEDED`, dữ liệu giữ nguyên.
- Trigger `forbid_approved_change` chặn sửa/xoá dòng KPI và % phân bổ của bản đã duyệt.
- Ràng buộc duy nhất: 1 dòng / (bản tính, NV, ngày); 1 NV / 1 slot / kỳ; mã NV duy nhất theo cửa hàng (không phân biệt hoa/thường); tối đa 1 bản `APPROVED` / kỳ.

## Test

| Kịch bản yêu cầu | Test |
|---|---|
| 1, 2 Quản lý = 100% mọi chỉ số, mọi ngày | `manager_gets_full_store_target_every_field`, `manager_rule_ignores_allocation_and_is_never_split`, `manager_rows_equal_store_target` (DB) |
| 3, 4 NV thường dùng %dt, bill dùng %bill | `normal_employee_uses_dt_and_bill_pct`, `dt_and_bill_percentages_match_l_m` |
| 5 Các ca nhận đúng phân bổ | `shift_table_matches_so_do`, `tree_nodes_match_so_do`, `daily_employee_kpi_matches_workbook` (420 × 9) |
| 6 Thiếu phân bổ ⇒ cảnh báo | `missing_allocation_warns`, `employee_without_allocation_warns` (DB) |
| 7 Trùng phân công | `duplicate_tree_assignment_detected`, `duplicate_assignment_rejected` (DB) |
| 8 Thiếu target ngày | `daily_target_problems_detected`, `import_validation` (DB) |
| 9 Ranh giới tháng 28/29/30/31 | `month_lengths` |
| 10 Không trùng dòng | `no_duplicate_rows`, `approval_and_history` (DB) |
| 11 Không ghi đè bản đã duyệt khi chưa xác nhận | `approval_and_history` (DB) |
| 12 Snapshot lịch sử không đổi | `approval_and_history` (DB) |
| Hồi quy T11/2026 qua DB | `generate_matches_workbook` (DB) |

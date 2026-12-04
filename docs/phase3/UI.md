# Phase 3 – Giao diện Tauri desktop

## Cấu trúc

| Thư mục | Vai trò |
|---|---|
| `crates/kpi-excel` | Đọc workbook bằng calamine (`.xlsx`, `.xls`, `.ods`), xuất Excel bằng rust_xlsxwriter. Không tính toán. |
| `src-tauri` (crate `kpi-app`) | Ứng dụng Tauri 2: 22 lệnh mỏng gọi `kpi-engine` (tính), `kpi-db` (lưu), `kpi-excel` (đọc/ghi). Cấu hình DB, tự chạy migration khi kết nối. |
| `ui` | React 19 + TypeScript + Tailwind 4 (Vite). Chỉ hiển thị số do Rust trả về; không có công thức nghiệp vụ trong React. |

## Màn hình

| Màn hình | Chức năng | Lệnh Rust |
|---|---|---|
| Tổng quan | Cửa hàng, tháng, target doanh thu (B1), tổng bill (C2), số NV, tổng %dt sơ đồ, NV theo ca, trạng thái KPI, cảnh báo, lịch sử phiên bản | `get_period` |
| Cấu hình tháng | Import workbook (xem trước rồi lưu), tạo tháng mới (chép bảng ca + sơ đồ tháng trước), sửa B2:B4 và bảng ca, xem B1/C2 tính lại ngay | `preview_workbook`, `import_workbook`, `create_period`, `preview_allocation`, `save_period_setup` |
| Nhân viên | Thêm, sửa, ngừng/kích hoạt, mã, tên, sale, vai trò; thêm vai trò mới; xem vị trí, %dt, %bill | `list_employees`, `save_employee`, `set_employee_active`, `list_roles`, `create_role` |
| Ca & sơ đồ cây | Quản lý (100%), trưởng ca, thêm/xoá/đổi vị trí PV, bảng ca; %dt, bill tháng, %bill tính lại bằng engine sau mỗi thay đổi, lưu khi bấm Lưu | `preview_allocation`, `save_period_setup` |
| Tạo KPI ngày | 6 bước: import target ngày (xem trước, kiểm tra) → kiểm tra cấu hình → tạo phiên bản → xem trước → duyệt (hộp xác nhận; thay bản đã duyệt cần xác nhận riêng) → xuất | `preview_daily_targets`, `import_daily_targets`, `generate_kpis`, `load_kpis`, `approve_calculation` |
| Xem KPI | Lọc theo phiên bản, ngày, mã NV, nhóm, ca, nhóm chỉ số; tìm kiếm, phân trang; chọn dòng để so với target cửa hàng của ngày | `load_kpis`, `get_period` |
| Xuất Excel | File import KPI (đúng mẫu sheet gốc), tổng hợp tháng, KPI một nhân viên | `export_excel` |
| Cài đặt | Chuỗi kết nối PostgreSQL; chỉ lưu khi kết nối và migrate thành công | `get_settings`, `save_settings` |

Dòng QUẢN LÝ luôn tô vàng: nhận 100% target ngày (Quy tắc B nằm trong `kpi-engine`).

## Import workbook

`kpi_excel::read_workbook` tìm dòng theo nhãn, không cố định số dòng:
- `So do`: D1, B2:B4; bảng ca từ dòng `Ca làm việc` tới `Tổng`; G là công thức (G10/G11) ⇒ TBB tự suy ra (`tbb = None`), G là số ⇒ nhập tay; sơ đồ cây từ dòng `Quản lý`, nhóm theo `Trưởng ca sáng/tối/khuya`, ca của PV lấy từ nhãn `PV (18h-4h)`.
- `Taget ngay`: cột theo tên tiêu đề; ô trống/không phải số được liệt kê theo dòng và chặn import.
- Nhân viên: các mã khác nhau ở sheet `KPI target nhân viên ngày` (mã cửa hàng, sale giữ dạng chữ).
- File gốc chỉ được đọc. Đường dẫn file import được lưu ở `import_history`; xuất Excel từ chối ghi vào đúng đường dẫn đó.
- `.xls` đọc được qua calamine; nếu file hỏng/không đọc được, thông báo hướng dẫn lưu lại dạng `.xlsx`.

Test `crates/kpi-excel/tests/workbook.rs`: đọc `Chia KPI.xlsx` ra đúng y hệt fixture Phase 1 (tham số, bảng ca, sơ đồ, 30 ngày, 14 NV), xuất template rồi đọc lại khớp từng ô (420 dòng × 9 chỉ số, dòng quản lý = target cửa hàng).

Sửa nhỏ: bật `serde_json/float_roundtrip`. Trước đó fixture JSON đọc `Tbb` lệch 1 ulp (1809237.6311844075 thay vì …077); test cũ dùng sai số nên không lộ.

## Chạy

```bash
cd ui && npm install && cd ..
cd ui && npx tauri dev          # mở ứng dụng (Rust + Vite)
cd ui && npm run build          # cần có ui/dist trước khi cargo build/test crate kpi-app
cargo test --workspace          # kpi-db cần DATABASE_URL, xem README
```

Đóng gói Windows `.exe` (NSIS), sao lưu/khôi phục, log: Phase 4, xem `docs/phase4/BUILD.md`.

![Tổng quan](tong-quan.png)
![Sơ đồ cây](so-do-cay.png)
![Tạo KPI ngày](tao-kpi-ngay.png)
![Xem KPI](xem-kpi.png)

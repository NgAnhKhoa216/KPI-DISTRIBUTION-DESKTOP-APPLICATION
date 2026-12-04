# KPI Distribution Desktop Application

Ứng dụng desktop Windows (Rust + Tauri 2 + React/TypeScript + PostgreSQL) chia KPI tháng của cửa hàng xuống từng nhân viên theo ngày, tái hiện logic của workbook `Chia KPI.xlsx`.

Quy tắc bắt buộc: **QUẢN LÝ = 100% target ngày của cửa hàng.**

## Giai đoạn
1. Reverse engineer Excel, đặc tả công thức, test đối chiếu (`docs/phase1/`)
2. Rust KPI Calculation Engine + PostgreSQL
3. Giao diện Tauri Desktop
4. Kiểm thử, xuất Excel, đóng gói Windows .exe

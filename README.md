# KPI Distribution Desktop Application

Ứng dụng desktop Windows (Rust + Tauri 2 + React/TypeScript + PostgreSQL) chia KPI tháng của cửa hàng xuống từng nhân viên theo ngày, tái hiện logic của workbook `Chia KPI.xlsx`.

Quy tắc bắt buộc: **QUẢN LÝ = 100% target ngày của cửa hàng.**

**Hướng dẫn sử dụng: [docs/HUONG_DAN_SU_DUNG.md](docs/HUONG_DAN_SU_DUNG.md)**

## Giai đoạn
1. Reverse engineer Excel, đặc tả công thức, test đối chiếu (`docs/phase1/`)
2. Rust KPI Calculation Engine + PostgreSQL
3. Giao diện Tauri Desktop
4. Kiểm thử, xuất Excel, đóng gói Windows .exe

## Chạy test (Phase 2)

```bash
cargo test -p kpi-engine                       # engine, không cần DB
DATABASE_URL=postgres://kpi:kpi@localhost/kpi cargo test -p kpi-db   # cần PostgreSQL; mỗi test tạo DB riêng
```

User trong `DATABASE_URL` cần quyền `CREATEDB`. Chi tiết: `docs/phase2/ENGINE.md`.

## Chạy ứng dụng (Phase 3)

```bash
cd ui && npm install && npm run build   # tạo ui/dist (cần cho cargo build crate kpi-app)
npx tauri dev                           # trong thư mục ui: mở ứng dụng desktop
cargo test -p kpi-excel -p kpi-app      # import/export Excel, view của app
```

Lần đầu mở: dùng CSDL tích hợp (bản dev tải PostgreSQL từ GitHub lần đầu), hoặc vào **Cài đặt** nhập chuỗi kết nối PostgreSQL riêng; migration chạy tự động. Sau đó **Cấu hình tháng → Import workbook**. Chi tiết: `docs/phase3/UI.md`.

## Cài đặt và đóng gói Windows (Phase 4)

Người dùng chỉ cần bộ cài `Chia.KPI_<version>_x64-setup.exe` (hoặc `.msi`): PostgreSQL đã nằm sẵn trong ứng dụng (CSDL tích hợp), không cần cài PostgreSQL, Node hay Rust. Vẫn có thể chọn PostgreSQL riêng trong Cài đặt. Bộ cài được GitHub Actions build tự động (`.github/workflows/build.yml`, artifact `chia-kpi-windows-installer`), kèm test cài đặt và mở cửa sổ thật trên Windows.

Cài đặt, file cấu hình, log, sao lưu/khôi phục, migration và cách build: `docs/phase4/BUILD.md`.

# Phase 4 – Kiểm thử, đóng gói Windows, vận hành

## 1. Cài đặt cho người dùng (không cần Node, không cần Rust)

1. Tải `Chia.KPI_<version>_x64-setup.exe` (NSIS) hoặc file `.msi` từ **Releases** (hoặc **Actions → Build → Artifacts**, `chia-kpi-windows-installer`).
2. Chạy file `.exe`. Bộ cài NSIS cài cho người dùng hiện tại (không cần quyền admin) vào `%LOCALAPPDATA%\Chia KPI`, tạo shortcut Start Menu. WebView2 có sẵn trên Windows 10/11; nếu thiếu, bộ cài tự tải về (cần Internet lần đầu).
3. Mở **Chia KPI**. Không cần cài PostgreSQL: ứng dụng có sẵn **CSDL tích hợp** (PostgreSQL 16 nằm trong file .exe). Lần mở đầu tiên mất thêm vài giây để giải nén và tạo CSDL. Sau đó **Cấu hình tháng → Import workbook**.

### CSDL tích hợp

- Khi mở app: PostgreSQL chạy ngầm, chỉ nghe trên `localhost`, cổng trống chọn ngẫu nhiên mỗi lần, mật khẩu ngẫu nhiên tạo lần đầu (`pgpass`). Không có máy khác truy cập được, không hiện cảnh báo tường lửa.
- Khi đóng app: PostgreSQL dừng theo. Nếu app bị tắt đột ngột, lần mở sau tự dừng tiến trình cũ và khởi động lại.
- Migration chạy tự động như CSDL ngoài.
- Sao lưu: dùng **Cài đặt → Sao lưu…** (mục 4). Có thể chép cả thư mục `pgdata` khi app đang đóng.

### Dùng PostgreSQL riêng (tuỳ chọn)

Khi nhiều máy cần dùng chung dữ liệu: cài PostgreSQL (14 trở lên) trên máy chủ, tạo CSDL

```sql
create role kpi login password 'mat-khau-manh';
create database kpi owner kpi;
```

rồi vào **Cài đặt → PostgreSQL riêng**, nhập `postgres://kpi:mat-khau-manh@may-chu:5432/kpi`, bấm **Kết nối và lưu**. Chọn lại **CSDL tích hợp** để quay về. Chuyển dữ liệu giữa hai nơi: **Sao lưu** ở nơi cũ, chuyển, rồi **Khôi phục** ở nơi mới.

Gỡ cài đặt: Settings → Apps → Chia KPI. Dữ liệu (`%LOCALAPPDATA%\vn.icool.chiakpi\pgdata`) được giữ lại, trừ khi chọn xoá dữ liệu ứng dụng khi gỡ.

## 2. File trên máy người dùng

| Nội dung | Vị trí (Windows) |
|---|---|
| Cấu hình (chuỗi kết nối DB; trống = CSDL tích hợp) | `%APPDATA%\vn.icool.chiakpi\config.json` |
| CSDL tích hợp: dữ liệu / PostgreSQL / mật khẩu | `%LOCALAPPDATA%\vn.icool.chiakpi\pgdata`, `postgresql\`, `pgpass` |
| Nhật ký (log) | `%LOCALAPPDATA%\vn.icool.chiakpi\logs\Chia KPI.log` (xoay vòng 5 MB, giữ 5 file) |
| Ứng dụng | `%LOCALAPPDATA%\Chia KPI\` |

Các đường dẫn hiển thị trong màn hình **Cài đặt**. Log ghi: khởi động, kết nối/migration, sao lưu/khôi phục, mọi lỗi hiện ra cho người dùng và panic.

Lưu ý bảo mật: `config.json` (khi dùng PostgreSQL riêng) và `pgpass` chứa mật khẩu dạng chữ thường, chỉ người dùng Windows đó đọc được (thư mục hồ sơ người dùng). Dùng tài khoản DB riêng cho ứng dụng, không dùng `postgres`.

## 3. Migration tự động

Mỗi lần kết nối (khởi động app hoặc bấm **Kết nối và lưu**), `kpi_db::migrate` chạy các file `crates/kpi-db/migrations/*.sql` chưa áp dụng (bảng `_sqlx_migrations`). Thêm thay đổi cấu trúc = thêm file `0002_….sql`; không sửa file đã phát hành.

## 4. Sao lưu và khôi phục

**Cài đặt → Sao lưu và khôi phục.**

- **Sao lưu…**: ghi toàn bộ dữ liệu (15 bảng) ra một file `.json`, trong một snapshot nhất quán. Không cần `pg_dump`. Số thực (double precision) giữ nguyên từng bit vì PostgreSQL tự tạo và đọc JSON.
- **Khôi phục…**: sau hộp xác nhận, thay TOÀN BỘ dữ liệu bằng file đó trong một transaction. File sai định dạng, không phải bản sao lưu Chia KPI hoặc khác phiên bản cấu trúc ⇒ báo lỗi, dữ liệu hiện tại giữ nguyên.
- Bản sao lưu chỉ khôi phục được vào cùng phiên bản cấu trúc CSDL (`schema_version` trong file). Sau khi nâng cấp app có migration mới, hãy sao lưu lại.

Code: `crates/kpi-db/src/backup.rs`. Test: `backup_restore_round_trip` (KPI đã duyệt khôi phục y hệt, id mới tiếp tục sau id cũ, file hỏng bị từ chối), `backup_covers_all_tables` (danh sách bảng khớp schema thật, migration mới không thể quên bảng).

Có thể dùng thêm `pg_dump` của PostgreSQL cho sao lưu định kỳ phía máy chủ.

## 5. Build (cho lập trình viên)

### Tự động – GitHub Actions

`.github/workflows/build.yml` chạy trên mỗi PR, push `main`, tag `v*`, hoặc bấm tay (*Run workflow*):

| Job | Làm gì |
|---|---|
| `test` (ubuntu + PostgreSQL 16) | `npm run build`, `cargo test --workspace` (engine, Excel, DB, app) |
| `windows` (windows-latest) | `tauri build --features bundled-postgres` ⇒ NSIS `.exe` + MSI có sẵn PostgreSQL 16; cài thử im lặng (`/S`) như người dùng mới (không config, không PostgreSQL), mở cửa sổ thật, chờ CSDL tích hợp khởi động và migrate, kiểm tra tiêu đề cửa sổ, chụp màn hình, đóng cửa sổ và kiểm tra `postgres.exe` đã dừng. Upload `chia-kpi-windows-installer` và `windows-smoke-test` (ảnh + log). Tag `v*` ⇒ gắn installer vào GitHub Release. |

Phát hành: đổi version ở `Cargo.toml` (workspace), `src-tauri/tauri.conf.json`, `ui/package.json`, rồi `git tag v0.4.0 && git push --tags`.

### Thủ công trên Windows

Cần: Rust stable (MSVC, cài qua rustup), Visual Studio Build Tools (C++), Node 22.

```powershell
cd ui; npm ci; cd ..
$env:POSTGRESQL_VERSION="=16"; $env:GITHUB_TOKEN="<token GitHub bất kỳ, tránh giới hạn API>"
ui\node_modules\.bin\tauri build --features bundled-postgres   # => target\release\bundle\nsis\*.exe và bundle\msi\*.msi
```

Chưa ký số (code signing): Windows SmartScreen có thể cảnh báo "Unknown publisher" khi chạy bộ cài lần đầu → **More info → Run anyway**. Ký số cần chứng chỉ của công ty, cấu hình ở `bundle.windows.certificateThumbprint`.

## 6. Kiểm tra cuối với workbook tháng 11/2026

| Kiểm tra | Test |
|---|---|
| File xuất "File import KPI nhân viên" = sheet `KPI target nhân viên ngày` gốc, từng ô A1:Q427 (tiêu đề, mã cột, 420 dòng, chữ giữ dạng chữ như mã cửa hàng `7`, sale `0150`; số khớp giá trị Excel) | `kpi-excel/tests/workbook.rs::export_matches_original_sheet` |
| QUẢN LÝ = 100% target ngày cửa hàng (vd. ngày 1/11: bill 55, điểm thức uống 261) | `export_round_trip`, `kpi-db::manager_rows_equal_store_target`, `backup_restore_round_trip` |
| 420 dòng × 9 chỉ số lưu DB khớp workbook | `kpi-db::generate_matches_workbook` |
| Ứng dụng mở cửa sổ thật trên Windows, CSDL tích hợp tự khởi động, migrate, dừng khi đóng app | job `windows` trong CI |

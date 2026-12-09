# Hướng dẫn sử dụng Chia KPI

Ứng dụng chia KPI tháng của cửa hàng cho từng nhân viên theo từng ngày, theo đúng cách tính của file Excel `Chia KPI.xlsx`.

Quy tắc cố định: **QUẢN LÝ luôn nhận 100% target ngày của cửa hàng.** Nhân viên khác nhận target ngày × %dt (số bill × %bill).

## 1. Cài đặt

1. Tải `Chia.KPI_<phiên bản>_x64-setup.exe` ở trang **Releases** của dự án và chạy. Không cần quyền admin.
2. Mở **Chia KPI** từ Start Menu. Không cần cài PostgreSQL hay gì thêm: dữ liệu lưu trong CSDL tích hợp trên máy. Lần mở đầu tiên chậm hơn vài giây.
3. Windows có thể cảnh báo "Unknown publisher": bấm **More info → Run anyway**.

## 2. Việc hằng tháng: 4 bước

Thanh bên trái đánh số theo thứ tự làm việc. Chọn **Cửa hàng** và **Kỳ KPI** (tháng) ở thanh trên cùng. Bấm **Chi nhánh…** cạnh ô cửa hàng để **sửa mã / tên** chi nhánh đang chọn (tên này ghi vào cột store_name của file xuất, VD `ICOOL Dương Bá Trạc`; sửa xong tạo lại phiên bản KPI), thêm chi nhánh mới (mã, tên, số phòng) hoặc xoá chi nhánh đang chọn.

![Tổng quan](huong-dan/tong-quan.png)

### Bước 1. Nhập dữ liệu tháng

![Nhập dữ liệu tháng](huong-dan/nhap-du-lieu.png)

1. Bấm **Chọn file Excel…**, chọn file Chia KPI của tháng (`.xlsx`, `.xls`, `.ods`).
2. Xem trước: cửa hàng, tháng, target doanh thu, số nhân viên, các cảnh báo.
3. Kiểm tra bảng **Ghép cột Taget ngay** (xem mục 3).
4. Bấm **Lưu vào ứng dụng**. File gốc không bị sửa.

Không có file? Dùng **Hoặc tạo tháng mới**: nhập tháng, vòng tua, doanh thu TB/bill, quà (sẵn số của tháng đang chọn). Bảng ca và sơ đồ cây được chép từ tháng gần nhất: tháng trước nếu có, không thì tháng sau (ví dụ đã nhập tháng 12 rồi tạo tháng 11 thì lấy của tháng 12).

Tháng nào đã tạo mà bảng ca trống (Ca & sơ đồ cây báo "Ca … không có trong bảng ca", tổng 0%): ở mục **Phân bổ theo ca**, chọn tháng ở ô **Chép ca & sơ đồ từ tháng…** rồi bấm **Chép**. Target tháng và target ngày giữ nguyên.

Phần **Target tháng** và **Phân bổ theo ca** bên dưới cho sửa số phòng, vòng tua, doanh thu TB/bill, quà, số người và % mỗi ca. Target doanh thu và tổng bill tính lại ngay. Bấm **Lưu cấu hình** để áp dụng.

- **Tổng bill** = vòng tua × số phòng × số ngày trong tháng. **Target doanh thu** = tổng bill × doanh thu TB/bill + quà. (Trong file Excel mẫu, số `24` trong ô B1/C2 chính là số phòng.)
- **Số phòng chi nhánh** được nhớ theo cửa hàng: tháng mới tạo lấy số phòng lần lưu gần nhất. Khi nhập file Excel, số phòng được đọc ngược từ ô C2 của file.
- Bảng ca: **Thêm ca** (gõ giờ ca, ví dụ `10-20`), **Xoá** ca, và chọn KH TBB **Nhập** tay hay **Tự tính** (như ô G10/G11 của file).

### Bước 2. Ca & sơ đồ cây

![Ca và sơ đồ cây](huong-dan/ca-so-do.png)

- Chọn Quản lý, trưởng ca, và nhân viên cho từng vị trí PV.
- **Thêm vị trí** / **Xoá** để đổi số người trong ca; đổi ca của vị trí bằng ô PV.
- **Thêm nhóm ca (trưởng ca)** / **Xoá nhóm**: không cố định 3 ca. Đặt tên nhóm (ví dụ "Ca chiều") và chọn cách tính bill: *Bill theo KH TBB của ca* (như ca sáng) hoặc *Chia bill còn lại* (như ca tối, ca khuya).
- %dt, bill tháng, %bill của từng người tính lại ngay khi đổi. Bấm **Lưu sơ đồ** để áp dụng, **Hoàn tác** để bỏ.

### Bước 3. Tạo & duyệt KPI

![Tạo và duyệt KPI](huong-dan/tao-duyet-kpi.png)

1. **Import target ngày**: nếu đã nhập workbook ở bước 1 thì đã có; muốn thay chỉ target ngày thì **Import file khác…** (cũng có bảng ghép cột).
2. **Kiểm tra cấu hình**: phải không còn cảnh báo đỏ.
   - **Nhân viên nghỉ**: chọn người nghỉ, từ ngày đến ngày, rồi tick những người nhận (mặc định chọn tất cả nhân viên còn lại; **Bỏ chọn tất cả** / **Chọn tất cả** để đổi nhanh). Mỗi ngày nghỉ, KPI của người nghỉ được **chia đều** cho những người nhận có KPI ngày hôm đó (người nghỉ còn 0). **Trưởng nhóm** (trưởng ca trong sơ đồ cây) không nhận KPI chia: KPI ngày của trưởng nhóm luôn bằng **tổng KPI của nhóm mình**, nên khi nhân viên trong nhóm nghỉ và KPI chuyển sang nhóm khác thì KPI trưởng nhóm cũng giảm theo những ngày đó. Quản lý không chuyển được (luôn nhận 100%). Chỉ thêm/xoá được **đến hết ngày 15** của tháng; sau ngày 15 là chốt, không sửa được nữa. Bấm **Tạo KPI** để áp dụng.
   - **Trưởng ca luân chuyển chi nhánh khác**: chọn trưởng ca chuyển đi và ngày bắt đầu, tick các trưởng ca nhận (mặc định tất cả). Nhân viên của nhóm được chia lần lượt cho các trưởng ca đã tick; có thể đổi từng nhân viên sang nhóm khác ở ô **vào nhóm**. Từ ngày đó trưởng ca chuyển đi không còn KPI ở cửa hàng này. KPI của các trưởng ca còn lại **vẫn bằng tổng nhóm gốc** trong sơ đồ cây, để khớp cây trên web công ty (web kiểm tra trưởng ca không vượt tổng nhân viên trực tiếp của mình); người nhận chỉ để theo dõi trên sơ đồ cây. Mỗi trưởng ca một lần mỗi tháng; xoá dòng để làm lại. Bấm **Tạo KPI** rồi **Duyệt** để áp dụng. Trên **Sơ đồ cây** (Tổng quan), trưởng ca chuyển đi có dòng đỏ "Chuyển đi từ …", mỗi nhân viên của nhóm ghi "Từ … sang nhóm …", và mỗi trưởng ca nhận có thêm nhánh phụ khung nét đứt "Nhận từ nhóm …, từ ngày … · không cộng vào KPI" liệt kê người nhận.
3. **Tạo KPI**: mỗi lần tạo là một phiên bản mới, bản cũ giữ nguyên.
4. **Xem trước** rồi **Duyệt**. Bản đã duyệt không sửa được; muốn thay phải tạo bản mới và xác nhận thay thế.

### Bước 4. Xuất Excel

![Xuất Excel](huong-dan/xuat-excel.png)

- **File import KPI nhân viên**: đúng mẫu sheet `KPI target nhân viên ngày` (tiêu đề, mã cột, mỗi nhân viên mỗi ngày một dòng), dùng để import vào hệ thống. Thứ tự dòng theo sơ đồ cây: Quản lý, rồi từng trưởng ca và ngay sau đó là nhân viên trong nhóm của trưởng ca đó. Số làm tròn 2 chữ số thập phân. File giống y file mẫu của công ty (chữ Times New Roman, tiêu đề gộp ô, hàng tiêu đề tô xanh, sheet `_mapping` ẩn). Cột **Mã nhân viên** là mã đăng nhập (vd. `phonght`), cột **Sale** là mã số (vd. `0150`): nếu danh sách nhân viên đang nhập ngược hai cột này, vào **Nhân viên** bấm **Đổi chỗ Mã NV ↔ Sale** (bấm lại để đổi về), rồi tạo lại và duyệt phiên bản KPI trước khi xuất.
- **Tổng hợp tháng**: mỗi nhân viên một dòng, tổng 9 chỉ số.
- **KPI một nhân viên**: như file import, chỉ một người.

File xuất luôn là file mới, không ghi đè file Excel đã nhập.

## 3. File Excel đổi tên cột, thêm cột, đổi thứ tự

Ứng dụng **không** đòi tên cột giống y hệt. Với sheet `Taget ngay` (sheet có thể tên `Target ngày`):

1. **Theo tên**: không phân biệt hoa/thường, có dấu/không dấu, khoảng trắng, và hiểu viết tắt `SL` = Sản lượng, `DT` = Doanh thu, `NH` = Ngành hàng, `TU` = Thức uống, `TA` = Thức ăn. Ví dụ `SL combo khuya` = `Sản lượng COMBO KHUYA`.
2. **Theo vị trí**: không khớp tên thì lấy cột ở đúng vị trí như file mẫu (C…W). Cột này hiện nhãn vàng **theo vị trí**: hãy nhìn lại cho chắc.
3. **Bạn chọn**: ở bảng **Ghép cột Taget ngay**, chọn cột đúng trong danh sách (có chữ cái cột A, B, C… và tiêu đề). Lựa chọn được **nhớ** cho các file sau. Chọn **Tự động** để bỏ.

Chưa xác định được cột nào thì nhãn đỏ **chưa có**, và ứng dụng chặn lưu cho tới khi bạn chọn.

Sheet `So do` đọc theo nhãn dòng (`Ca làm việc`, `Quản lý`, `Trưởng ca sáng/tối/khuya`, `PV (18h-4h)`…), cũng không phân biệt hoa/thường và dấu, nên thêm/bớt ca hay vị trí không cần sửa ứng dụng.

## 4. Thực đạt cuối tháng (Tổng quan)

Màn hình **Tổng quan** có bảng **Thực đạt cuối tháng**: chọn chỉ số (Số bill, Điểm Bia/TU…), gõ thực đạt của từng nhân viên rồi bấm Enter. App so với target tháng (tổng KPI ngày của phiên bản đã duyệt, chưa duyệt thì phiên bản mới nhất) và tô màu % đạt: xanh từ 100%, vàng từ 80%, đỏ dưới 80%. Dòng Quản lý là thực đạt cả cửa hàng, hiện thành 6 ô tóm tắt phía trên. Thực đạt của **trưởng nhóm** = tổng thực đạt của các nhân viên trong nhóm (app tự cộng, không gõ). Nút **Sơ đồ cây** (lăn chuột trên sơ đồ để phóng to / thu nhỏ, hoặc dùng nút − / + ở góc; bấm số % để về 100%) hiện quản lý → trưởng nhóm → nhân viên, mỗi thẻ có thực đạt / target và vòng % đạt của chỉ số đang chọn.

**Tổng điểm** (sau Điểm Thức ăn) tính như cột Tổng điểm của file báo cáo: target = Điểm Bia/TU + Combo + Quà + Thức ăn; thực đạt khi nhập file = 4 nhóm điểm TT + Điểm bill thêm + Điểm OUTSIDE (không tính khen/chê). Chưa nhập file thì thực đạt tạm bằng tổng 4 nhóm điểm đã nhập; gõ số vào ô Tổng điểm để ghi đè.

**Nhập từ file thay cho gõ tay**: ở màn **Xuất Excel**, mục **Nhập file kết quả cuối tháng**, bấm **Chọn file…** và chọn file báo cáo "KPI nhân viên theo tháng" (có các cột KH / TT / %). App lấy cột **TT** của Số Bill, Điểm BIA / THỨC UỐNG, Điểm COMBO, Điểm THỨC ĂN, Điểm QUÀ TẶNG, Tổng điểm, khớp nhân viên theo cột **Sale** của file (so chính xác với mã Sale hoặc mã NV trong app, giữ nguyên số 0 ở đầu: `0150` khác `150`; không khớp thì thử cột Mã NV) và hiện bảng xem trước. Người không có trong chi nhánh bị gạch, sẽ bỏ qua; người toàn số 0 không được nhập. Bấm **Lưu vào Thực đạt**: số vào thẳng bảng Thực đạt của tháng đang chọn và app chuyển về Tổng quan. File khác tháng với kỳ đang chọn thì app hỏi lại trước khi lưu. Nhập lại file khác sẽ ghi đè các số này; các ô SL (sản lượng) gõ tay vẫn giữ nguyên.

## 5. Xoá dữ liệu

Cái gì tạo được thì xoá được, luôn có hỏi xác nhận:

- **Chi nhánh**: nút **Chi nhánh…** ở thanh trên. Xoá luôn nhân viên, các tháng và KPI của chi nhánh.
- **Tháng**: nút **Xoá Tháng …** ở bước 1. Xoá cả KPI đã duyệt của tháng đó.
- **Nhân viên**: nút **Xoá** ở màn hình Nhân viên, chỉ với người chưa có trong sơ đồ cây hay KPI; còn lại dùng **Ngừng**.
- **Vai trò** chưa ai dùng (trừ QUẢN LÝ), **bản xem trước** KPI, **nhân viên nghỉ** (trước ngày 15).

Xoá không hoàn tác được: nên **Sao lưu…** trước.

## 6. Tra cứu

**Xem KPI**: lọc theo phiên bản, ngày, mã NV, nhóm, ca, nhóm chỉ số. Bấm một dòng để so với target cửa hàng của ngày đó. Dòng QUẢN LÝ tô vàng.

![Xem KPI](huong-dan/xem-kpi.png)

**Nhân viên**: thêm, sửa, ngừng làm, đổi vai trò; thêm vai trò mới. Mã nhân viên phải khớp mã trong sơ đồ cây.

![Nhân viên](huong-dan/nhan-vien.png)

## 7. Cài đặt, sao lưu

- **Cơ sở dữ liệu**: mặc định **CSDL tích hợp**. Chọn **PostgreSQL riêng** chỉ khi nhiều máy dùng chung một máy chủ.
- **Tự động sao lưu**: mỗi lần mở và đóng app, toàn bộ dữ liệu được ghi ra `Documents\Chia KPI\Sao luu tu dong` (giữ 30 bản mới nhất; không có gì thay đổi thì không ghi thêm). Thư mục này nằm ngoài thư mục của app nên **cập nhật bản mới, cài lại, kể cả gỡ app đều không mất**. Mở app mà CSDL tích hợp đang trống (máy mới cài lại, hoặc lúc gỡ đã chọn xoá dữ liệu app) thì app tự nạp lại bản sao lưu mới nhất.
- Chuyển sang máy khác: chép thư mục `Documents\Chia KPI` sang máy mới trước khi mở app lần đầu, hoặc dùng **Khôi phục…**.
- **Sao lưu…**: ghi toàn bộ dữ liệu ra một file `.json` ở nơi bạn chọn (ví dụ USB, Google Drive).
- **Khôi phục…**: thay toàn bộ dữ liệu bằng file sao lưu (có hỏi xác nhận; file hỏng thì dữ liệu hiện tại giữ nguyên). File sao lưu từ bản app cũ hơn vẫn khôi phục được.
- Gặp lỗi: gửi file log ở đường dẫn **Nhật ký (log)** trong màn hình Cài đặt.

## 8. Lỗi thường gặp

| Thông báo | Cách xử lý |
|---|---|
| Chưa xác định cột '…' | Chọn cột tương ứng trong bảng **Ghép cột Taget ngay** |
| thiếu sheet 'So do' | File phải có sheet sơ đồ tên `So do` (hoa/thường, dấu không quan trọng) |
| không tìm thấy dòng tiêu đề 'Ngày' | Cột A của sheet Taget ngay cần một ô tiêu đề `Ngày` phía trên các ngày |
| Dòng N: '…' không phải số | Sửa ô đó trong Excel (ô trống hoặc có chữ) rồi nhập lại |
| Không mở được file .xls | Mở bằng Excel, lưu lại dạng `.xlsx` |

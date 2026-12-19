## MODIFIED Requirements

### Requirement: Số dòng của Focus Tab
Thanh Find SHALL luôn ghi một con số: khi ô Find rỗng, số dòng tab đang liệt kê ("1 204 lines", "1 line"); khi có Find và Find Filter tắt, vị trí trên tổng số chỗ tìm thấy ("3 of 41"); khi có Find và Find Filter bật, số dòng còn lại trên số dòng trước khi Find thu hẹp ("41 of 1 204 lines"). Dòng ngữ cảnh (Context Lines) SHALL NOT được tính vào con số nào trong số đó: chỉ dòng khớp (qua Filter và Search) cùng các Continuation Line của nó được đếm.

#### Scenario: Find rỗng
- **WHEN** tab liệt kê 1 204 dòng và ô Find rỗng
- **THEN** thanh Find ghi "1 204 lines"

#### Scenario: Đang Find
- **WHEN** Find `timeout` tìm thấy 41 chỗ, Find Filter tắt, và người dùng đang ở chỗ thứ 3
- **THEN** thanh Find ghi "3 of 41"

#### Scenario: Find Filter bật
- **WHEN** 1 204 dòng qua Filter và Search, và Find Filter chỉ giữ lại 41 dòng
- **THEN** thanh Find ghi "41 of 1 204 lines"

#### Scenario: Ngữ cảnh không làm đổi số
- **WHEN** tab liệt kê 1 204 dòng khớp và người dùng bấm `z` tới ±3, làm tab liệt kê thêm 3 000 dòng ngữ cảnh
- **THEN** thanh Find vẫn ghi "1 204 lines"

### Requirement: Hành động trên cả Focus Tab
Khung của nhóm Focus trong hàng tab SHALL có nút + tạo Focus Tab mới và nút Copy chép mọi dòng Focus Tab đang mở liệt kê, sau tab cuối của nhóm. Menu chuột phải của tab SHALL có "Duplicate tab", "Close tab", "Context ▸", "Bookmark all lines", "Export lines…" và các mục chỗ đặt. Copy và "Export lines…" SHALL lấy mọi dòng tab đang hiện, gồm cả dòng ngữ cảnh, và khi ngữ cảnh khác 0 SHALL ghi một dòng `--` giữa hai khối liền kề. "Bookmark all lines" SHALL chỉ lấy các dòng khớp cùng Continuation Line của chúng, không lấy dòng ngữ cảnh. Focus Tab SHALL NOT có nút ⋯ và SHALL NOT có "Open in new tab".

#### Scenario: Export từ menu của tab
- **WHEN** người dùng chuột phải tên một Focus Tab không có ngữ cảnh và chọn "Export lines…"
- **THEN** hộp lưu file mở ra, và file lưu chứa các dòng tab đang liệt kê, đúng như lưu trữ

#### Scenario: Copy kèm ngữ cảnh
- **WHEN** tab đang ở ±2 và hiện hai khối không liền nhau, người dùng bấm Copy của nhóm Focus
- **THEN** clipboard chứa các dòng của khối thứ nhất, một dòng `--`, rồi các dòng của khối thứ hai, mỗi dòng đúng như lưu trữ

#### Scenario: Bookmark all lines bỏ ngữ cảnh
- **WHEN** tab đang ở ±3 với 5 dòng khớp và người dùng chọn "Bookmark all lines"
- **THEN** Bookmark mới chứa 5 dòng khớp (cùng Continuation Line của chúng), không có dòng ngữ cảnh nào

#### Scenario: Không còn Open in new tab
- **WHEN** người dùng mở mọi menu của một Focus Tab
- **THEN** không menu nào có "Open in new tab", và khung nhóm Focus không có nút ⋯

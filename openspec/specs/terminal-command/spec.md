# terminal-command Specification

## Purpose
Cách chạy Command từ Commands tab: click để sửa, double-click để chạy, hai view, chọn Device, kết nối rồi chạy, và nơi hiện kết quả.
## Requirements
### Requirement: Click sửa, double click chạy
Trong mục Commands của dock trái, bấm một lần lên một Terminal Command SHALL mở Commands tab của nó ở view sửa và SHALL NOT chạy gì; lệnh chưa có tab SHALL mở ở Preview Tab (spec `log-space`). Gõ, chọn gì trong tab hoặc chạy lệnh SHALL giữ tab lại. Double click SHALL mở Commands tab của nó ở view kết quả và chạy nó. Dòng lệnh SHALL NOT có nút sửa riêng, và tooltip của dòng SHALL ghi hai thao tác này. Menu chuột phải của một lệnh SHALL có "Run…", rồi các mục như menu ⋯ của Commands tab: "Rename…", "Move to Set" (các Set dùng ở đây và "New Set…"), "Shortcut…", "Pin to the Terminal", "Ask before running", "Connection Types", Duplicate và Delete; nó SHALL NOT có "Edit". Lệnh có sẵn SHALL chỉ có "Run…", "Shortcut…", "Pin to the Terminal" và Duplicate. Rename, Ask before running, Connection Types, Move to Set, Duplicate và Delete SHALL hoàn tác được bằng một lần ⌘Z. Double click lên một lệnh không chạy được ở đây SHALL NOT chạy và SHALL báo lý do.

#### Scenario: Click
- **WHEN** người dùng bấm một lần lên `/restart-api` trong mục Commands
- **THEN** Commands tab của `/restart-api` mở ở view sửa, và không lệnh nào được gửi tới Device nào

#### Scenario: Xem lướt vài lệnh
- **WHEN** người dùng bấm `/disk` rồi `/logs`, cả hai chưa có tab
- **THEN** chỉ có một tab `/logs`, tên in nghiêng, và không lệnh nào chạy

#### Scenario: Double click
- **WHEN** chỉ có một Device "prod-2" và người dùng double click `/disk`
- **THEN** Commands tab của `/disk` mở ở view kết quả, `/disk` chạy trên "prod-2", và output của nó hiện ở đó

#### Scenario: Menu chuột phải
- **WHEN** người dùng chuột phải một lệnh của Project
- **THEN** menu có "Rename…", "Move to Set", "Pin to the Terminal" và Delete, không có "Edit"

#### Scenario: File đổi từ bên ngoài rồi đổi tên
- **WHEN** tab của `/restart` đã đóng, một chương trình khác đổi script của nó trong file, và người dùng đổi tên nó từ dock
- **THEN** file có tên mới và script mới

#### Scenario: Hai Set có lệnh trùng tên
- **WHEN** người dùng chọn một mục trong menu của lệnh bị che
- **THEN** chỉ lệnh đó thay đổi, lệnh cùng tên ở Set kia giữ nguyên

#### Scenario: Lệnh không chạy được ở đây
- **WHEN** người dùng double click một lệnh bị che bởi lệnh cùng tên của Project
- **THEN** lệnh không chạy, và hệ thống báo lý do

### Requirement: Hai view của Commands tab
Commands tab của một Terminal Command SHALL có hai view: view sửa (script và mô tả) và view kết quả; mỗi lúc tab SHALL hiện một view. Đầu tab, chung cho hai view, SHALL hiện tên lệnh, Command Set của nó và những gì khác thường (hỏi trước khi chạy, chỉ chạy trên một Connection Type), công tắc "Edit | Result", một nút chạy và menu ⋯. Nút chạy SHALL là Run, là Stop khi lệnh đang kết nối hoặc đang chạy (kể cả khi lệnh hay Set của nó không còn), và là "Run again" ở view kết quả sau khi chạy xong. Run ở view sửa SHALL chuyển sang view kết quả rồi chạy lệnh. View kết quả SHALL hiện Device đang chạy, trạng thái (đang chạy, xong, lỗi), rồi từng bước của script theo thứ tự với dòng lệnh đã điền biến và output của nó; text ở đó SHALL bôi và chép được. Mỗi lần chạy SHALL thay kết quả của lần trước. Khi lệnh chưa chạy lần nào, view kết quả SHALL ghi điều đó, và nút ở đầu tab là Run.

#### Scenario: Chuyển view
- **WHEN** Commands tab đang ở view kết quả và người dùng bấm nút chuyển
- **THEN** tab hiện view sửa, và bấm lần nữa thì trở lại view kết quả với kết quả của lần chạy gần nhất

#### Scenario: Run từ view sửa
- **WHEN** người dùng sửa script rồi bấm Run ở view sửa
- **THEN** tab chuyển sang view kết quả và script vừa sửa chạy

#### Scenario: Bước lỗi
- **WHEN** script có hai bước và bước đầu kết thúc với mã lỗi
- **THEN** view kết quả hiện output của bước đầu, ghi trạng thái lỗi, và bước thứ hai không chạy

#### Scenario: Chạy lại
- **WHEN** người dùng bấm "Run again" ở view kết quả
- **THEN** kết quả cũ được thay bằng kết quả của lần chạy mới

#### Scenario: Chưa chạy
- **WHEN** người dùng mở tab bằng click rồi chuyển sang view kết quả
- **THEN** view kết quả ghi lệnh chưa chạy, và đầu tab có nút Run

### Requirement: Commands tab ở cửa sổ riêng
Menu chuột phải của Commands tab SHALL có "Open in New Window", chuyển tab sang một cửa sổ riêng: tab rời thanh tab, và lần chạy đang diễn ra SHALL chạy tiếp với output của nó. Đóng cửa sổ (nút đóng, ⌘W, hoặc Ctrl+W trên Windows và Linux) hoặc "Back to Tab" SHALL đưa tab về chỗ cũ trên thanh tab, không hiện lên trước, và SHALL NOT dừng lệnh. Nút × của tab trong cửa sổ SHALL đóng tab như trên thanh tab. Mở lệnh đó từ bất cứ đâu SHALL đưa cửa sổ của nó lên trước và SHALL NOT đổi cửa sổ chính. Close Other Tabs, Close All Tabs, ⌃Tab và số thứ tự tab SHALL NOT tính tab ở cửa sổ riêng. Hộp thoại hỏi từ cửa sổ nào SHALL hiện ở cửa sổ đó, một lần. Cửa sổ SHALL NOT được giữ qua lần khởi động lại.

#### Scenario: Lệnh đang chạy
- **WHEN** `/follow` đang chạy và người dùng chọn "Open in New Window", rồi đóng cửa sổ đó
- **THEN** `/follow` vẫn chạy trên Device, và tab của nó ở lại chỗ cũ trên thanh tab với đủ output

#### Scenario: Đóng tab trong cửa sổ
- **WHEN** người dùng bấm × của tab trong cửa sổ khi lệnh đang chạy
- **THEN** lệnh dừng trên Device, tab đóng và cửa sổ đóng theo

#### Scenario: Đổi tên trong cửa sổ
- **WHEN** người dùng chọn "Rename…" trong menu ⋯ ở cửa sổ riêng
- **THEN** hộp thoại hiện trong cửa sổ đó, và sau khi lưu cửa sổ mang tên mới

### Requirement: Kết quả tách khỏi tab Device và Terminal
Chạy một Terminal Command từ mục Commands hoặc từ Commands tab SHALL hiện kết quả chỉ trong view kết quả của Commands tab của lệnh đó. Nó SHALL NOT ghi gì vào Shell của tab Device, SHALL NOT ghi gì vào Terminal của Log Space, và SHALL NOT mở tab Device. Nó SHALL NOT cần một Live Log Space đang mở.

#### Scenario: Không có Log Space nào mở
- **WHEN** không có Log Space nào đang mở và người dùng double click `/disk`
- **THEN** `/disk` chạy và kết quả hiện trong Commands tab của nó

#### Scenario: Shell của Device không đổi
- **WHEN** tab "prod-2" đang mở với Shell có nội dung, và người dùng chạy `/disk` trên "prod-2" từ mục Commands
- **THEN** Shell của tab "prod-2" không có thêm dòng nào

#### Scenario: Terminal của Log Space không đổi
- **WHEN** Live Log Space "api-prod" đang mở và người dùng chạy `/disk` từ mục Commands
- **THEN** Terminal của "api-prod" không có thêm dòng nào

### Requirement: Chọn Device khi chạy từ khu quản lý
Các Device chạy được cho một lệnh SHALL là các Device đã lưu có Connection Type được hỗ trợ, giới hạn theo danh sách Device của Command Set chứa lệnh khi Set có danh sách đó. Log Space đang mở SHALL NOT quyết định Device. Khi có đúng một Device chạy được, lệnh SHALL chạy trên nó mà không hỏi. Khi có từ hai, hệ thống SHALL hiện danh sách các Device đó, Device đang kết nối ở trên, và SHALL NOT chạy cho tới khi người dùng chọn một; huỷ danh sách SHALL NOT chạy gì. Khi không có Device nào chạy được, lệnh SHALL NOT chạy và view kết quả SHALL ghi lý do. Double click trong mục Commands SHALL hỏi mỗi lần khi có từ hai Device. Trong Commands tab, Device đã chọn SHALL được ghi ở view kết quả, chạy lại SHALL dùng Device đó mà không hỏi, và người dùng SHALL đổi được Device từ đó. Hệ thống SHALL NOT chạy một lệnh trên nhiều Device trong một lần.

#### Scenario: Một Device
- **WHEN** chỉ có Device "prod-2" và người dùng double click `/disk`
- **THEN** `/disk` chạy trên "prod-2" mà không hỏi

#### Scenario: Nhiều Device
- **WHEN** có "prod-1", "prod-2" và "stg-1", và người dùng double click `/disk`
- **THEN** danh sách ba Device hiện ra, và chưa có gì chạy

#### Scenario: Chọn rồi chạy
- **WHEN** người dùng chọn "stg-1" trong danh sách đó
- **THEN** `/disk` chạy trên "stg-1", và view kết quả ghi "stg-1"

#### Scenario: Huỷ
- **WHEN** người dùng nhấn Esc khi danh sách Device đang hiện
- **THEN** không có gì chạy

#### Scenario: Set giới hạn Device
- **WHEN** Command Set "prod-ops" chỉ chạy trên "prod-1" và "prod-2", và người dùng double click một lệnh của nó
- **THEN** danh sách chỉ có "prod-1" và "prod-2"

#### Scenario: Chạy lại trong tab
- **WHEN** `/disk` vừa chạy trên "stg-1" và người dùng bấm chạy lại ở view kết quả
- **THEN** `/disk` chạy lại trên "stg-1" mà không hỏi

#### Scenario: Double click lần nữa
- **WHEN** người dùng double click `/disk` trong mục Commands lần thứ hai
- **THEN** danh sách Device lại hiện ra

### Requirement: Kết nối rồi chạy
Khi Device được chọn chưa kết nối hoặc đang mất kết nối, hệ thống SHALL kết nối tới nó trước, ghi trạng thái đang kết nối trong view kết quả, hỏi Sign-in Prompt ngay ở đó khi Device cần, rồi chạy lệnh khi đã kết nối. Kết nối thất bại hoặc bị huỷ SHALL NOT chạy lệnh và view kết quả SHALL ghi lỗi.

#### Scenario: Device đang nghỉ
- **WHEN** "stg-1" chưa kết nối và người dùng chọn nó để chạy `/disk`
- **THEN** view kết quả ghi đang kết nối tới "stg-1", rồi hiện kết quả của `/disk` khi đã kết nối

#### Scenario: Kết nối thất bại
- **WHEN** "stg-1" không tới được
- **THEN** view kết quả ghi lỗi kết nối, và `/disk` không chạy

### Requirement: Tham số và bước chỉ dành cho Terminal
Khi một lệnh cần tham số, hệ thống SHALL hỏi giá trị trong view kết quả trước khi chạy, và huỷ ô hỏi SHALL NOT chạy gì. Bước của script là lệnh chỉ có nghĩa trong Terminal của một Log Space SHALL bị bỏ qua khi chạy từ khu quản lý, kèm một dòng ghi chú trong kết quả. Kết quả chạy từ khu quản lý SHALL NOT ghi số dòng log mới.

#### Scenario: Lệnh cần tham số
- **WHEN** người dùng double click `/logs <service>`
- **THEN** view kết quả hỏi `service`, và lệnh chạy sau khi người dùng gõ `api` rồi nhấn Enter

#### Scenario: Bước /bookmark
- **WHEN** script có bước `!systemctl restart api` rồi bước `/bookmark restart`, và người dùng chạy nó từ mục Commands
- **THEN** bước đầu chạy, và kết quả có một dòng ghi chú rằng `/bookmark` bị bỏ qua

### Requirement: Terminal của Log Space chạy lệnh như cũ
Gõ `/tên` trong Terminal của một Live Log Space, hoặc bấm một chip lệnh đã ghim ở đó, SHALL chạy lệnh trên Device của Terminal đó mà không hỏi Device, và SHALL hiện kết quả trong Terminal đó.

#### Scenario: Chip trong Terminal
- **WHEN** Terminal của "api-prod" (theo dõi "prod-2") đang mở, có ba Device đã lưu, và người dùng bấm chip `/disk`
- **THEN** `/disk` chạy trên "prod-2" mà không hỏi, và kết quả hiện trong Terminal đó


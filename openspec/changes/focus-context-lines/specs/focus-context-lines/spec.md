## ADDED Requirements

### Requirement: Cỡ ngữ cảnh của mỗi Focus Tab
Mỗi Focus Tab SHALL có riêng một cỡ ngữ cảnh N thuộc các bậc 0, 1, 2, 3, 5, 10, 20, mặc định 0. Với N = 0 tab SHALL liệt kê đúng như khi không có tính năng này. Tab mới SHALL bắt đầu ở 0; "Duplicate tab" SHALL chép N; N SHALL NOT được nhớ khi mở lại Log Space hay khởi động lại app.

#### Scenario: Hai tab, hai cỡ
- **WHEN** "Focus 1" ở ±3 và người dùng tạo "Focus 2"
- **THEN** "Focus 2" liệt kê các dòng khớp không kèm ngữ cảnh, "Focus 1" vẫn ở ±3

#### Scenario: Duplicate chép cỡ
- **WHEN** người dùng chọn "Duplicate tab" trên một tab ở ±5
- **THEN** tab mới cũng ở ±5

#### Scenario: Không nhớ qua lần mở lại
- **WHEN** một tab ở ±3, người dùng đóng tab của Log Space rồi mở lại
- **THEN** Focus Tab duy nhất của nó ở 0

### Requirement: Đặt cỡ ngữ cảnh
Khi bàn phím đang ở Bottom View và không ở ô nhập, `z` SHALL tăng N lên bậc kế tiếp và `Z` (⇧z) SHALL giảm xuống bậc trước, qua các lệnh Keymap `focus_pane.more_context` ("Focus: More Context") và `focus_pane.less_context` ("Focus: Less Context"), có trong Command Palette và gán lại được. Ở bậc 20, `z` SHALL NOT đổi gì và dòng trạng thái ghi giới hạn; ở 0, `Z` cũng vậy. Menu chuột phải của tab SHALL có "Context ▸" với None, ±1, ±2, ±3, ±5, ±10, ±20, mục đang dùng có dấu tick. Mỗi lần đổi, dòng trạng thái SHALL ghi "Context ±N messages" (hoặc "No context"). Thanh Find SHALL NOT có nút đặt ngữ cảnh.

#### Scenario: Tăng bằng z
- **WHEN** bàn phím ở một hàng của Focus Tab đang ở ±2 và người dùng bấm `z`
- **THEN** tab sang ±3 và dòng trạng thái ghi "Context ±3 messages"

#### Scenario: z trong ô Find
- **WHEN** bàn phím đang ở ô Focus Find và người dùng gõ `z`
- **THEN** chữ `z` vào ô Find và cỡ ngữ cảnh không đổi

#### Scenario: Chọn từ menu
- **WHEN** người dùng chuột phải tên tab và chọn "Context ▸ ±10"
- **THEN** tab sang ±10 và mục ±10 có dấu tick

### Requirement: Tên tab cho biết có ngữ cảnh
Khi N > 0, tên Focus Tab SHALL kèm "±N" sau số của nó (và cạnh dấu phễu khi Find Filter cũng đang thu hẹp). Khi N = 0 tên SHALL NOT có dấu này.

#### Scenario: Tab có ngữ cảnh
- **WHEN** "Focus 2" ở ±3
- **THEN** tên tab hiện "Focus 2 ±3"

### Requirement: Ngữ cảnh đếm theo message
N SHALL đếm theo message: một message là một Parent Line cùng mọi Continuation Line của nó; một dòng trước timestamp đầu tiên là một message riêng. Khi N > 0, tab SHALL liệt kê, quanh mỗi dòng khớp, toàn bộ message chứa nó, N message liền trước và N message liền sau. Một dòng khớp là Continuation Line SHALL kéo theo Parent Line và các Continuation Line khác của message đó như một phần của chính nó, không phải ngữ cảnh.

#### Scenario: Stack trace là một message
- **WHEN** tab ở ±1, dòng khớp là dòng 500, và message ngay trước nó là dòng 490 cùng 9 Continuation Line (491–499)
- **THEN** tab liệt kê các dòng 490–499 làm ngữ cảnh trước dòng 500

#### Scenario: Khớp giữa stack trace
- **WHEN** tab ở ±1 và Search khớp dòng 495, một Continuation Line có Parent Line là dòng 490
- **THEN** các dòng 490–499 được liệt kê như dòng khớp cùng message của nó, và ngữ cảnh là một message trước dòng 490 và một message sau dòng 499

### Requirement: Ngữ cảnh lấy theo Main View, trong Scope
Dòng ngữ cảnh SHALL là các dòng kề dòng khớp theo thứ tự Main View vẽ (Row Order, qua mọi Source File của Log Space), chỉ trong Scope: một dòng Scope ẩn SHALL NOT bao giờ là dòng ngữ cảnh và SHALL được bỏ qua như không có. Filter (kể cả Time Range) SHALL NOT giới hạn dòng ngữ cảnh. Khi Scope bị tạm dừng (Show all lines), mọi dòng đều có thể là ngữ cảnh, như Main View.

#### Scenario: Ngữ cảnh bỏ qua Filter
- **WHEN** Filter chỉ giữ `level` = `ERROR`, tab ở ±2, và hai message trước một dòng ERROR là `INFO`
- **THEN** hai message `INFO` đó được liệt kê làm ngữ cảnh

#### Scenario: Không bao giờ ngoài Scope
- **WHEN** Scope ẩn tag `chatty`, tab ở ±1, và message ngay trước một dòng khớp thuộc `chatty`
- **THEN** message `chatty` không được liệt kê; ngữ cảnh trước là message gần nhất trong Scope

#### Scenario: Nhiều file xen kẽ
- **WHEN** Log Space có `a.log` và `b.log` trên một timeline, tab ở ±1, và Main View vẽ một dòng của `b.log` ngay trước dòng khớp của `a.log`
- **THEN** dòng của `b.log` là ngữ cảnh trước

### Requirement: Dòng ngữ cảnh trông khác dòng khớp
Dòng ngữ cảnh SHALL hiện với chữ mờ (cùng tông mờ với dòng giữ vì Bookmark) và màu nền của Highlight Rule nhạt hơn; Marker, Level Marker và vạch Bookmark ở Gutter SHALL vẫn hiện. Hover Gutter của dòng ngữ cảnh SHALL ghi "Context of line <số dòng khớp>". Dòng khớp SHALL hiện như khi không có ngữ cảnh.

#### Scenario: Dòng ngữ cảnh mờ
- **WHEN** tab ở ±1 quanh dòng khớp 1 482
- **THEN** message trước và sau hiện chữ mờ, và hover Gutter của chúng ghi "Context of line 1 482"

### Requirement: Vạch ngăn giữa các khối
Khi N > 0, các dòng khớp cùng ngữ cảnh của chúng SHALL tạo thành khối; hai khối chồng nhau hoặc liền nhau trong Main View SHALL gộp thành một, và một dòng SHALL NOT được liệt kê hai lần. Một dòng vừa là dòng khớp vừa nằm trong ngữ cảnh của dòng khớp khác SHALL là dòng khớp. Giữa hai khối không liền nhau, mép trên hàng đầu của khối sau SHALL có một vạch mảnh (Context Rule) với nhãn bắt đầu ở Gutter ghi số dòng Main View bị bỏ qua giữa hai khối ("214 lines"). Context Rule SHALL NOT là một hàng: không số dòng, không đổi chiều cao hàng, không chọn được, không bao giờ là Match. Trên khối đầu tiên và khi N = 0 SHALL NOT có vạch.

#### Scenario: Hai khối xa nhau
- **WHEN** tab ở ±2, dòng khớp 100 và 400 cách nhau nhiều message
- **THEN** có hai khối, và hàng đầu của khối thứ hai có vạch ghi số dòng bị bỏ qua giữa chúng

#### Scenario: Khối chồng nhau
- **WHEN** tab ở ±3 và hai dòng khớp cách nhau 2 message
- **THEN** chúng nằm trong một khối, không có vạch giữa, và không dòng nào hiện hai lần

### Requirement: Find và dòng hiện tại với ngữ cảnh
Focus Find SHALL tìm và nhảy ↑↓ chỉ giữa các dòng khớp, bỏ qua dòng ngữ cảnh. Khi Find Filter bật, nó SHALL thu hẹp các dòng khớp trước, rồi ngữ cảnh được dựng quanh các dòng khớp còn lại. Một dòng ngữ cảnh SHALL chọn được làm dòng hiện tại và Main View SHALL theo nó; khi Main View chọn một dòng là dòng ngữ cảnh của tab đang mở, tab SHALL chọn hàng đó. Khi N đổi, dòng hiện tại SHALL giữ nguyên chỗ trên màn hình nếu vẫn được liệt kê, nếu không thì chọn dòng khớp mà nó thuộc về.

#### Scenario: Find bỏ qua ngữ cảnh
- **WHEN** tab ở ±2, Find là `retry`, và `retry` có trong một dòng khớp và một dòng ngữ cảnh
- **THEN** thanh Find ghi "1 of 1" và ↓ không dừng ở dòng ngữ cảnh

#### Scenario: Find Filter rồi mới dựng ngữ cảnh
- **WHEN** tab ở ±3, Find là `payment` với Find Filter bật
- **THEN** tab liệt kê các dòng khớp có `payment`, mỗi dòng kèm 3 message trước và sau

#### Scenario: Bấm dòng ngữ cảnh
- **WHEN** người dùng bấm một dòng ngữ cảnh trong Focus Tab
- **THEN** dòng đó thành dòng hiện tại, Main View cuộn tới nó và Inspector hiện nó

#### Scenario: Giảm N khi đang ở dòng ngữ cảnh
- **WHEN** dòng hiện tại là dòng ngữ cảnh thứ 3 sau dòng khớp 700 và người dùng bấm `Z` từ ±3 xuống ±2
- **THEN** dòng hiện tại thành dòng 700

### Requirement: Ngữ cảnh ở Live Log Space
Trong một Live Log Space, khi có dòng mới: một message mới trong vòng N message sau dòng khớp cuối SHALL vào khối đó làm ngữ cảnh sau; một dòng khớp mới SHALL kéo theo tối đa N message đã có trước nó. Các hàng phía trên SHALL NOT dịch chuyển, và số ở thanh Find SHALL chỉ tăng theo dòng khớp. Một dòng rời Live Window SHALL rời khỏi tab.

#### Scenario: Ngữ cảnh sau đến dần
- **WHEN** tab ở ±2, dòng khớp cuối vừa đến, rồi hai message không khớp đến sau
- **THEN** hai message đó hiện mờ ngay sau dòng khớp, và message thứ ba sau đó không được liệt kê

#### Scenario: Dòng khớp mới kéo ngữ cảnh trước
- **WHEN** tab ở ±2 và một dòng khớp mới đến sau năm message không khớp
- **THEN** hai message ngay trước nó được liệt kê, có vạch ngăn với khối trước

### Requirement: Dòng giữ vì Bookmark và ngữ cảnh
Dòng được giữ trong Focus Tab vì Bookmark (dù Filter hay Search loại nó) SHALL NOT có ngữ cảnh riêng. Khi nó nằm trong khối của một dòng khớp, nó SHALL hiện một lần với dáng dòng giữ vì Bookmark và tooltip "Kept by Bookmark <số>", không phải dòng ngữ cảnh. Khi nó nằm ngoài mọi khối và N > 0, nó SHALL là một khối một dòng, có vạch ngăn như mọi khối.

#### Scenario: Dòng Bookmark nằm trong ngữ cảnh
- **WHEN** tab ở ±2, dòng 120 thuộc Bookmark 2, bị Filter loại, và là message ngay trước dòng khớp 121
- **THEN** dòng 120 hiện một lần với tooltip "Kept by Bookmark 2"

#### Scenario: Dòng Bookmark không kéo ngữ cảnh
- **WHEN** tab ở ±3 và dòng 900 chỉ được giữ vì Bookmark 1
- **THEN** tab không liệt kê message nào quanh dòng 900 vì nó

### Requirement: Dựng ngữ cảnh ngoài UI thread
Việc dựng khối SHALL chạy ngoài UI thread, cùng bước đang tính danh sách của tab, từ tập dòng khớp (`RowSet`) và cờ Continuation Line đã có, SHALL NOT đọc lại văn bản dòng. Đổi N SHALL dùng lại tập dòng khớp đã tính và chỉ dựng lại khối. Trong lúc dựng, tab SHALL giữ danh sách cũ cho tới khi danh sách mới xong.

#### Scenario: Đổi N trên file lớn
- **WHEN** Log Space có 10 triệu dòng, 1 triệu dòng khớp, và người dùng bấm `z`
- **THEN** UI vẫn đáp ứng trong lúc dựng, tab giữ danh sách cũ rồi đổi sang danh sách mới, và Search không chạy lại

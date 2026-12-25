# bottom-view-tab-row Specification

## Purpose
TBD - created by archiving change bottom-view-group-boxes. Update Purpose after archive.
## Requirements
### Requirement: Island chỉ khi có phần tách ra
Khi không phần nào ở Left hay Right, Bottom View SHALL nằm sát Main View như một vùng phẳng, không khe, không góc bo, không nền quanh. Khi một phần ở Left hay Right, mỗi phần (cột hàng tab và phần ở bên) SHALL là một island: một khối bo góc có viền mảnh, trên một nền tối hơn, cách nhau và cách mép Bottom View một khe; thanh kéo đổi kích thước giữa chúng SHALL nằm trong khe. Main View, left dock, right dock và status bar SHALL NOT thành island.

#### Scenario: Chưa tách
- **WHEN** mọi phần đều ở hàng tab và người dùng bấm ⌘J
- **THEN** Bottom View hiện sát Main View, không khe và không góc bo

#### Scenario: Inspector ở bên phải
- **WHEN** Inspector được đưa sang Right
- **THEN** cột hàng tab và Inspector là hai island cách nhau một khe; khi Inspector về lại hàng tab, island biến mất

### Requirement: Mỗi nhóm một khung
Hàng tab SHALL vẽ mỗi nhóm có mặt (Focus, Bookmarks, Terminal, Inspector, OpenTelemetry) trong một khung riêng có viền và góc vuông, các khung cách nhau 8 px, xếp từ trái sang phải theo đúng thứ tự chung (`order`) của Bottom View. Các tab trong một khung SHALL nằm sát nhau, góc vuông, ngăn nhau bằng một vạch dọc cao hết khung cùng màu viền khung. Tab không mở SHALL sẫm nhẹ khi chuột ở trên; tab đang mở SHALL NOT đổi khi chuột ở trên. Nhóm không có tab nào ở hàng tab của một cột (đang ở Window, Terminal ở Log Space không có Device, hoặc OpenTelemetry ở Log Space không có dữ liệu telemetry) SHALL NOT có khung trong hàng tab đó. Khi một nhóm đang ở chế độ nắm kéo, khung của nhóm đó SHALL nổi viền màu accent và hiển thị con trỏ kéo.

#### Scenario: Ba Focus Tab và hai danh sách
- **WHEN** Log Space có ba Focus Tab và hai danh sách Bookmarks, cả hai nhóm ở cùng một cột, và nhóm Focus đang mở
- **THEN** ba Focus Tab nằm chung một khung, khung kia chỉ có một tab "Bookmarks", và giữa hai khung có khe

#### Scenario: Thứ tự khung nhóm theo order
- **WHEN** thứ tự chung `order` của Bottom View là `Inspector, Bookmarks, Focus, Terminal, OpenTelemetry` và các nhóm đều ở một cột trên một file tĩnh không có telemetry
- **THEN** hàng tab vẽ ba khung từ trái sang phải theo thứ tự `Inspector`, `Bookmarks`, `Focus`

#### Scenario: Nhóm OpenTelemetry khi có span
- **WHEN** thứ tự chung `order` là `Focus, Bookmarks, Terminal, Inspector, OpenTelemetry` và Log Space tĩnh có span
- **THEN** hàng tab vẽ bốn khung `Focus`, `Bookmarks`, `Inspector`, `OpenTelemetry`

#### Scenario: Khung sáng viền khi đang nắm kéo
- **WHEN** người dùng nhấn giữ khung Bookmarks đủ ngưỡng vào chế độ kéo
- **THEN** khung Bookmarks đổi viền sang màu accent cho tới khi thả chuột hoặc nhấn `Esc`

### Requirement: Rời nhóm nào thì nhóm đó thu lại còn tên
Trong hàng tab của mỗi cột, chỉ nhóm đang mở SHALL hiện các tab của nó; mỗi nhóm khác SHALL là một tab duy nhất mang tên nhóm, không kèm số, dù nhóm có bao nhiêu tab. Tooltip và tên đọc được của tab đó SHALL nói số tab và tab mở lần cuối ("Bookmarks: 13 lists, Checkout errors open"). Một nhóm SHALL chỉ thu lại khi nhóm khác của cùng cột được mở; bấm vào Main View, dock hay cột khác SHALL NOT thu nhóm nào. Bấm vào tab của nhóm đã thu SHALL mở nhóm trên tab mở lần cuối của nó; chuột phải SHALL cho menu chỗ đặt; tab đó SHALL NOT có ×, không đóng bằng chuột giữa và không đổi tên được. Lần bấm thứ hai của một cú bấm đúp lên nhóm đã thu SHALL NOT tác động lên thứ vừa trượt tới dưới con trỏ.

#### Scenario: Mở lại Bookmarks
- **WHEN** nhóm Focus đang mở, danh sách "Bookmarks 20" mở lần cuối, và người dùng bấm "Bookmarks"
- **THEN** khung Bookmarks hiện các danh sách với "Bookmarks 20" đang mở, và khung Focus chỉ còn tab "Focus Tab"

#### Scenario: Hai cột
- **WHEN** Bookmarks đang mở ở cột đầu và người dùng mở Inspector ở cột thứ hai
- **THEN** khung Bookmarks vẫn hiện mọi danh sách

### Requirement: Nhiều tab hơn chỗ có
Khung của nhóm đang mở SHALL co lại khi hàng tab hẹp và cuộn ngang các tab bên trong; các nút của nó SHALL luôn hiện đủ, và khung SHALL NOT hẹp hơn tab đang mở cùng các nút. Khung của nhóm đã thu SHALL NOT co. Khi vẫn không đủ chỗ, cả hàng tab SHALL cuộn ngang; không khung nào đè lên khung khác. Tab đang mở SHALL được cuộn vào tầm nhìn khi nó được mở bằng bất cứ cách nào, khi tab được tạo, và khi hàng tab đổi độ rộng; ngoài ra vị trí cuộn bằng tay SHALL giữ nguyên, kể cả khi một tab khác được đóng. Sau khi đóng tab, các tab còn lại SHALL lấp chỗ trống: hết tab bên phải thì các tab bên trái trượt sang, không để khoảng trống trong khung, và × SHALL hiện trên tab vừa trượt tới dưới con trỏ. Lăn chuột dọc trên các tab SHALL cuộn chúng theo chiều ngang, không vượt quá tab đầu và tab cuối. Mép còn tab bị cắt SHALL mờ dần. Khi các tab rộng hơn khung, nút "All Focus Tabs" hoặc "All Bookmarks lists" SHALL hiện trước các nút của nhóm, mở menu liệt kê mọi tab theo thứ tự, đánh dấu tab đang mở, kèm số Bookmark trong Log Space này (danh sách) hoặc Focus Find (Focus Tab).

#### Scenario: Mười ba danh sách
- **WHEN** có 13 danh sách, hàng tab không đủ chỗ, và người dùng mở nhóm Bookmarks
- **THEN** danh sách đang mở hiện trọn trong khung, các nút và khung của nhóm khác vẫn hiện đủ, và nút "All Bookmarks lists" có trong khung

#### Scenario: Chọn trong menu
- **WHEN** người dùng chọn trong menu một danh sách đang ngoài tầm nhìn
- **THEN** danh sách đó mở và hiện trọn trong khung

### Requirement: Tab đang mở dính vào nội dung
Mỗi tab SHALL cao hết hàng tab. Tab đang mở của nhóm đang mở SHALL có cùng nền với vùng nội dung bên dưới và SHALL NOT có viền đáy, nên liền với nội dung. Các tab khác SHALL nằm trên nền của hàng tab. Hàng tab SHALL NOT có gạch accent dưới tab và SHALL NOT tô nền riêng cho cả nhóm đang mở. Khi phần người dùng đang làm việc không phải nhóm này, tab đang mở SHALL vẫn dính và tên của nó SHALL chuyển sang màu chữ phụ; khi người dùng làm việc trong nhóm, tên SHALL ở màu chữ chính.

#### Scenario: Mở Focus 2
- **WHEN** người dùng bấm "Focus 2"
- **THEN** "Focus 2" có nền của vùng danh sách dòng, không có viền đáy, và không tab nào có gạch accent

#### Scenario: Làm việc ở Main View
- **WHEN** "Focus 2" đang mở và người dùng bấm vào một dòng ở Main View
- **THEN** "Focus 2" vẫn liền với nội dung và tên nó ở màu chữ phụ

### Requirement: Hành động nằm trong khung của nhóm đang mở
Hành động của một nhóm SHALL nằm trong khung của nhóm, sau tab cuối, cách các tab bằng một vạch dọc cao hết khung, dưới dạng icon không nền. Chỉ khung của nhóm đang mở SHALL có hành động; khung của nhóm khác SHALL NOT hiện hành động, kể cả khi chuột ở trên nó. Hàng tab SHALL NOT có dải hành động riêng ngoài các khung. Hành động của từng nhóm là:
- Focus: + (Focus Tab mới), Copy, icon chỗ đặt.
- Bookmarks: + (danh sách mới), Copy và ⋯ (chỉ khi danh sách đang mở có Bookmark), icon chỗ đặt.
- Terminal: ghi chú ngắn nơi các dòng nó gây ra hiện ra, icon chỗ đặt.
- Inspector: "file · dòng" của dòng đang xem, công tắc Pretty, icon chỗ đặt. Đường dẫn file SHALL là tooltip của "file · dòng", và "file · dòng" SHALL bị cắt ngắn trước các nút khi khung hẹp.

#### Scenario: Nhóm đang mở
- **WHEN** nhóm Focus đang mở
- **THEN** khung Focus có một vạch dọc cao hết khung rồi +, Copy và icon chỗ đặt, và ngoài các khung không có nút nào

#### Scenario: Rê chuột lên nhóm khác
- **WHEN** nhóm Focus đang mở và chuột ở trên khung Bookmarks
- **THEN** khung Bookmarks không có nút nào, và không khung nào đổi chỗ

#### Scenario: Đường dẫn của Inspector
- **WHEN** Inspector đang mở và người dùng rê chuột lên "app.log · 1,204"
- **THEN** tooltip hiện đường dẫn đầy đủ của file, và hàng tab không có đường dẫn đó

### Requirement: Rê chuột và chuyển tab không xô hàng tab
Rê chuột lên một tab hay một khung, hay chuyển giữa các tab đang trong tầm nhìn của cùng một nhóm, SHALL NOT đổi kích thước hay chỗ của bất cứ thứ gì trong hàng tab. Mở nhóm khác thì đổi, vì nhóm vừa rời thu lại còn tên. Thứ chỉ hiện khi rê chuột (×) SHALL giữ chỗ của nó cả khi ẩn. Mọi tab SHALL dùng cùng một độ đậm chữ; tab đang mở chỉ khác bằng nền và màu chữ. Nút × SHALL có nền riêng khi chuột ở trên nó, khác nền của tab chứa nó.

#### Scenario: × hiện ra
- **WHEN** nhóm Bookmarks có hai danh sách và chuột đi lên "Bookmarks 2"
- **THEN** × hiện trên "Bookmarks 2", và "Bookmarks 2" cùng các khung bên phải nó không dịch chuyển

#### Scenario: Chuyển tab
- **WHEN** người dùng bấm từ "Focus Tab 1" sang "Focus Tab 2"
- **THEN** chữ của hai tab cùng độ đậm, và không tab nào đổi độ rộng

### Requirement: × chỉ khi rê chuột lên tab
Một tab của nhóm có từ hai tab trở lên SHALL hiện × chỉ khi chuột ở trên tab đó. Tab của nhóm chỉ có một tab SHALL NOT có ×.

#### Scenario: Hai danh sách Bookmarks
- **WHEN** nhóm Bookmarks có hai danh sách và chuột ở trên "Bookmarks 2"
- **THEN** "Bookmarks 2" có ×, còn "Bookmarks" không có

#### Scenario: Terminal
- **WHEN** chuột ở trên tab Terminal
- **THEN** không có ×


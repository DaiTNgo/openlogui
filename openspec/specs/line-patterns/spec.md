# line-patterns Specification

## Purpose
Group the lines of a Log Space by the message they say: a Patterns group in the Bottom View lists the templates mined from the MESSAGE of every Parent Line (masking, then Drain), with counts, first and last time, and a way to Hide a pattern (Scope), Focus on it (Filter), see the values behind its blanks and what is new since a time. Created by archiving change line-patterns.

## Requirements
### Requirement: Nhóm Patterns trong Bottom View
Bottom View SHALL có nhóm **Patterns** với đúng một tab, trong mọi Log Space (Static và Live). Nhóm SHALL NOT có nút `+` và SHALL NOT đóng được. Nhóm SHALL được đặt, chuyển cột, Split và mở cửa sổ riêng như mọi nhóm khác. Độ rộng tối thiểu của nó SHALL là 360. Command Palette SHALL có lệnh "Patterns: Show" mở Bottom View trên nhóm này.

#### Scenario: Mở từ Command Palette
- **WHEN** Bottom View đang ẩn và người dùng chạy "Patterns: Show"
- **THEN** Bottom View hiện, nhóm Patterns là nhóm đang mở trong cột của nó

#### Scenario: Không đóng được
- **WHEN** người dùng rê chuột lên tab Patterns
- **THEN** tab không hiện ×, và menu chuột phải không có "Close tab"

### Requirement: Một mẫu là gì
Với mỗi Parent Line, MESSAGE SHALL được **che** trước: UUID, hex từ tám ký tự, số kèm đơn vị dính liền, ngày và giờ (đúng hàm chuẩn hoá của Compare, không đổi), cộng giá trị sau `tên=` (tới dấu ngoặc đóng nếu bắt đầu bằng ngoặc; giá trị rỗng giữ nguyên) và URL hoặc path từ hai đoạn trở lên, đều thay bằng `∅`. MESSAGE đã che SHALL được tách thành các từ theo khoảng trắng và đưa vào một cây **Drain**: dòng được dẫn theo số từ rồi theo từ đầu tiên (từ đầu chứa `∅` hoặc chữ số đi chung một nhánh), và SHALL nhập vào mẫu giống nhất trong lá khi tỉ lệ từ cố định trùng vị trí trên tổng số từ đạt ngưỡng 0,5 (chỗ thay đổi của mẫu không tính là trùng); nếu không, nó SHALL thành mẫu mới. Mọi vị trí khác nhau giữa dòng và mẫu SHALL thành chỗ thay đổi `∅`; một mẫu SHALL chỉ trở nên tổng quát hơn, không bao giờ tách ra. Ngưỡng và độ sâu SHALL là hằng số của ứng dụng. Trong Static Log Space, dòng SHALL được đưa vào theo từng file theo thứ tự file của Log Space, mỗi file theo thứ tự dòng, bất kể Row Order; trong Live Log Space theo thứ tự nhận. LEVEL, MODULE và Source File SHALL NOT quyết định mẫu. Continuation Line SHALL NOT là mẫu riêng và SHALL NOT được đếm. MESSAGE SHALL được che và tách trọn vẹn, không cắt ở bất kỳ độ dài nào. MESSAGE rỗng SHALL là một mẫu "(empty message)".

#### Scenario: Khác số và UUID vẫn cùng mẫu
- **WHEN** có hai dòng `retry 3/5 after 214ms for order 7f3a9c2e-1b4d-4e8a-9f00-2c1d3e4f5a6b` và `retry 4/5 after 1.5s for order 0b1c2d3e-4f50-6172-8394-a5b6c7d8e9f0`
- **THEN** cả hai thuộc một mẫu `retry ∅/∅ after ∅ for order ∅` với số lần 2

#### Scenario: Từ thay đổi được gộp
- **WHEN** có hai dòng `user bob logged in` và `user alice logged in`
- **THEN** cả hai thuộc một mẫu `user ∅ logged in` với số lần 2

#### Scenario: Giá trị sau tên= và URL
- **WHEN** ba dòng là `request user=u41 path=/api/v1/orders/52`, `request user=u4 path=/api/v1/orders/7` và `request user=bob path=/api/v1/cart/3`
- **THEN** cả ba thuộc một mẫu `request user=∅ path=∅`

#### Scenario: Câu khác nhau không gộp
- **WHEN** có hai dòng `login ok for bob` và `login failed: quota exceeded`
- **THEN** đó là hai mẫu khác nhau

#### Scenario: Khác số từ không gộp
- **WHEN** có hai dòng `args: a b` và `args: a b c`
- **THEN** đó là hai mẫu khác nhau

#### Scenario: Không phụ thuộc Row Order
- **WHEN** người dùng đổi Row Order của một Static Log Space từ Auto sang Time
- **THEN** danh sách mẫu và văn bản của từng mẫu không đổi

#### Scenario: Khác LEVEL vẫn cùng mẫu
- **WHEN** cùng văn bản `cache miss for key ∅` xuất hiện ở một dòng INFO và một dòng ERROR
- **THEN** đó là một mẫu, số lần 2, cột Level ghi ERROR

#### Scenario: Stack trace không thành mẫu
- **WHEN** một dòng ERROR có 12 Continuation Line
- **THEN** danh sách chỉ đếm 1 lần cho mẫu của dòng ERROR, không có mẫu nào cho các dòng `at …`

### Requirement: Xem giá trị sau chỗ thay đổi
Bấm một hàng hoặc một chip `∅` của nó, hoặc **Show values** trong menu của hàng, SHALL mở **phần chi tiết** của mẫu (chỗ đặt nó ở yêu cầu "Vị trí và độ rộng của phần chi tiết"); danh sách SHALL giữ thứ tự và vị trí cuộn. Chip SHALL đánh dấu chỗ thay đổi của nó và cuộn tới đó. Khi phần chi tiết đang mở, ↑ ↓ (khi danh sách giữ bàn phím) SHALL đổi mẫu được hiện; khi đang đóng, ↑ ↓ và chuột phải SHALL NOT mở nó. Từ trên xuống: toàn bộ văn bản mẫu (xuống dòng, không bao giờ cắt, mỗi `∅` là một chip) và ×; **Focus on pattern** / Stop focusing, **Hide pattern** (tắt với đúng các mẫu menu của hàng tắt, tooltip nói lý do), dòng trước, dòng sau, "k of n"; biểu đồ 32 cột lớn hơn với thời gian đầu và cuối (số dòng khi không có timestamp); các chỗ thay đổi theo ba nhóm. × và Esc (chỉ khi bàn phím ở trong phần chi tiết) SHALL đóng nó và trả bàn phím về danh sách. Sau Hide pattern phần chi tiết SHALL đóng. "Other messages" và "(empty message)" SHALL mở được mà không có chỗ thay đổi; "Other messages" không có Focus hay Hide. Khi mẫu không còn dòng nào được đếm (đếm trên Focus), phần chi tiết SHALL vẫn hiện mẫu và nói không có dòng nào được đếm.

Với mỗi chỗ **Varied**, phần chi tiết SHALL liệt kê 5 giá trị gặp nhiều nhất, mỗi giá trị một thanh theo tỉ lệ trên số dòng đã đọc, số lần và tỉ lệ (không bao giờ ghi `0%`), và khi có hơn 5 giá trị thì một nút **Show all n** (xem "Xem mọi giá trị của một chỗ thay đổi"). Chỗ **Same** là một dòng "always …"; chỗ **Different** là một dòng "different on every line, first …". Giá trị SHALL là văn bản thật ở vị trí đó của dòng (giá trị gốc cho chỗ đã che, từ gốc cho chỗ Drain gộp). Giá trị SHALL được đọc chạy nền 150 ms sau lần đổi mẫu cuối, từ các dòng của mẫu trong các dòng được đếm, tối đa 100 000 dòng (vượt quá thì SHALL ghi số dòng đã đọc trên tổng); việc đọc cho một mẫu không còn được hiện SHALL bị dừng. Giá trị đã hiện SHALL NOT tự đổi; khi mẫu có thêm dòng SHALL hiện **Read again**. Bấm một giá trị SHALL bật hoặc tắt **Focus on this value** (thêm vào Filter điều kiện mẫu Show của chính mẫu đó với chỗ thay đổi ấy cố định bằng giá trị), hàng của giá trị SHALL cho biết đang Focus; menu chuột phải của giá trị SHALL có Focus on this value / Stop focusing on this value và **Copy value**. Focus on this value SHALL có cả khi chỗ thay đổi nằm trong một từ còn chữ khác (`user=∅`, `∅/∅`): chỉ chỗ đó được cố định, các `∅` khác của từ vẫn khớp mọi giá trị; giá trị cố định SHALL bằng đúng giá trị gốc của chỗ đã che, phần còn lại của từ SHALL so bằng từ đã che. Văn bản của điều kiện SHALL ghi giá trị vào chỗ của `∅` (`request user=u41 path=∅`).

Mỗi chỗ thay đổi SHALL còn có: số giá trị khác nhau (kể cả các giá trị không được liệt kê), giá trị của dòng đầu tiên được đọc, một **loại** và một **tên**. Loại SHALL là **Same** khi chỉ có một giá trị (mẫu có một dòng thì mọi chỗ đều là Same), **Different** khi có từ hai dòng trở lên và mỗi dòng một giá trị, còn lại là **Varied**. Khi chỉ đọc 100 000 dòng đầu, loại và các con số SHALL tính trên các dòng đó. Tên SHALL chỉ lấy từ văn bản mẫu, không đọc dòng nào: phần `tên` trong `tên=∅` hoặc `tên=#∅`; nếu không thì `after <từ>` với từ cố định gần nhất đứng trước (bỏ dấu câu bao quanh); nếu không có từ nào thì `start`; tên đã dùng được đánh thứ tự (`after POST, 2nd`). Các nhóm SHALL được xếp theo thứ tự Varied, Same, Different, trong một nhóm theo thứ tự của văn bản, và số `∅ n` SHALL giữ nguyên theo văn bản. `patterns.values` SHALL trả thêm `name`, `kind`, `distinct` và `first` cho mỗi chỗ thay đổi.

#### Scenario: Đổi mẫu khi đang đọc
- **WHEN** người dùng chọn một mẫu rồi chọn mẫu khác trước khi giá trị của mẫu đầu được đọc xong
- **THEN** việc đọc mẫu đầu dừng và phần chi tiết chỉ hiện giá trị của mẫu sau

#### Scenario: Tên của các chỗ thay đổi
- **WHEN** mẫu là `∅ ERROR ∅ POST ∅ ∅ in ∅`
- **THEN** tên lần lượt là `start`, `after ERROR`, `after POST`, `after POST, 2nd`, `after in`

#### Scenario: Thấy hai lỗi bị gộp
- **WHEN** mẫu `connection ∅ by peer` gộp 12 dòng `closed` và 3 dòng `reset`, người dùng bấm chip `∅`
- **THEN** phần chi tiết bên cạnh danh sách ghi `closed`, 12, `80%` và `reset`, 3, `20%`, mỗi giá trị một thanh

#### Scenario: Chỉ xem một giá trị
- **WHEN** người dùng bấm giá trị `reset`
- **THEN** Focus chỉ còn 3 dòng `connection reset by peer`, hàng `reset` cho biết đang Focus; bấm lần nữa thì bỏ Focus

#### Scenario: Giá trị nằm trong một từ
- **WHEN** mẫu `request user=∅ path=∅` và người dùng bấm giá trị `u41`
- **THEN** điều kiện ghi `request user=u41 path=∅`, Focus Tab liệt kê các dòng có `user=u41`, không có dòng `user=u4` hay `user=u410`

### Requirement: Thẻ giá trị khi trỏ vào `∅`
Con trỏ nghỉ trên một chip `∅` của danh sách, hoặc bàn phím đặt focus vào chip, SHALL hiện một thẻ mà không chọn mẫu và không làm danh sách xê dịch: tên của chỗ thay đổi, rồi tối đa 3 giá trị nhiều nhất kèm tỷ lệ và "+n more" (nhóm Varied), "always <giá trị>" (Same) hoặc "different on every line" (Different). Thẻ SHALL giữ nguyên bề rộng và hiện "Reading…" tới khi có giá trị. Dòng SHALL chỉ được đọc khi thẻ sắp hiện (sau thời gian chờ thường lệ của tooltip), và việc đọc SHALL dừng khi thẻ đóng; việc đọc này không dừng việc đọc của phần chi tiết. Giá trị của tối đa 4 mẫu đọc gần nhất SHALL được giữ tới khi các dòng được đếm đổi, và phần chi tiết dùng chung. Trên Log Space Live, thẻ đang mở SHALL không nhấp nháy hay đọc lại. Thẻ của chip SHALL thay cho tooltip dòng đầu của hàng, không bao giờ hiện cả hai. Esc SHALL đóng thẻ mở bằng bàn phím mà không đóng phần chi tiết. Chip trong phần chi tiết không có thẻ.

#### Scenario: Trỏ vào chip
- **WHEN** con trỏ nghỉ trên chip `∅` mà phía sau là `alpha` 3 dòng và `beta` 1 dòng
- **THEN** thẻ hiện "after worker", `alpha` 75% và `beta` 25%, và không hiện tooltip dòng đầu

#### Scenario: Chỉ lướt qua
- **WHEN** con trỏ đi qua các chip nhanh hơn thời gian chờ của tooltip
- **THEN** không thẻ nào hiện và không dòng nào được đọc

#### Scenario: Bàn phím
- **WHEN** người dùng Tab tới một chip rồi nhấn Esc
- **THEN** thẻ hiện rồi đóng, phần chi tiết vẫn mở

### Requirement: Vị trí và độ rộng của phần chi tiết
Khi nhóm Patterns (đo theo chính độ rộng của nhóm, không theo cửa sổ) rộng từ 660 pt, phần chi tiết SHALL nằm bên cạnh danh sách, rộng mặc định 44% của nhóm (nhiều nhất 520 pt), danh sách SHALL giữ ít nhất 360 pt và phần chi tiết ít nhất 300 pt. Hẹp hơn, phần chi tiết SHALL nằm dưới danh sách, rộng bằng nhóm, cao nhiều nhất 58% chiều cao, và tiêu đề cùng ít nhất 3 hàng của danh sách SHALL còn thấy. Ở bên cạnh SHALL có splitter như của tab OpenTelemetry: khi kéo chỉ đường dẫn chạy theo, độ rộng được áp khi thả, Esc bỏ lần kéo, double click trả độ rộng mặc định. Độ rộng người dùng đặt SHALL được nhớ cho cả ứng dụng trong một file cấu hình; khi nó không vừa, phần chi tiết SHALL được thu hẹp chỉ để hiển thị và giá trị đã nhớ SHALL NOT bị ghi đè. Đi qua mức 660 SHALL giữ mẫu đang hiện, `∅` đang đánh dấu, vị trí cuộn và các giá trị; không dòng nào được đọc lại. Độ rộng tối thiểu của nhóm vẫn là 360.

#### Scenario: Nhóm hẹp lại
- **WHEN** phần chi tiết đang mở bên cạnh và nhóm hẹp xuống 659 pt
- **THEN** nó nằm dưới danh sách với cùng mẫu và cùng các giá trị

#### Scenario: Độ rộng đã nhớ không vừa
- **WHEN** người dùng đã đặt phần chi tiết rộng 700 pt và nhóm chỉ rộng 800 pt
- **THEN** phần chi tiết rộng 440 pt, và khi nhóm rộng ra nó lại là 700 pt

### Requirement: Xem mọi giá trị của một chỗ thay đổi
**Show all n** của một chỗ Varied SHALL mở danh sách giá trị của chỗ đó trong phần chi tiết, chiếm cả chiều cao của nó (không lồng hai thanh cuộn dọc), với một nút quay lại; khi quay lại, phần chi tiết SHALL ở đúng vị trí cuộn cũ. Danh sách SHALL có nhiều nhất 1.000 giá trị, gặp nhiều nhất trước; vượt quá thì SHALL ghi "+n more values". Ô **Find in values** SHALL thu hẹp danh sách theo "chứa", không phân biệt hoa thường, trong các giá trị được liệt kê, và khi còn giá trị không được liệt kê SHALL nói rằng Find không tìm trong đó. Hàng giá trị SHALL giống hàng của phần chi tiết (thanh, số lần, tỉ lệ, bấm để Focus, Copy value). Danh sách SHALL được ảo hóa. Giá trị của nó SHALL được đọc riêng khi mở, với tín hiệu dừng riêng, không đụng giá trị của phần chi tiết, và SHALL NOT được giữ sau khi danh sách đóng, phần chi tiết đóng hay đổi sang mẫu khác. **Read again** SHALL đọc lại danh sách; nếu các chỗ thay đổi của mẫu đã đổi thì danh sách SHALL đóng. Esc SHALL quay lại từ danh sách trước, lần sau mới đóng phần chi tiết. `patterns.values` SHALL nhận thêm `limit` (mặc định 10, nhiều nhất 1.000), và `patterns.focus` SHALL nhận mọi giá trị trong 1.000 giá trị gặp nhiều nhất.

#### Scenario: Tìm một giá trị hiếm
- **WHEN** một chỗ thay đổi có 12 giá trị, người dùng bấm **Show all 12** rồi gõ `ZET` vào Find in values
- **THEN** danh sách chỉ còn `zeta`, và bấm nó thì Focus on this value

#### Scenario: Quay lại bằng Esc
- **WHEN** danh sách mọi giá trị đang mở và người dùng bấm Esc hai lần
- **THEN** lần đầu về phần chi tiết, lần sau đóng phần chi tiết

### Requirement: Danh sách mẫu
Mỗi mẫu SHALL là một hàng gồm: số lần (kèm tỉ lệ trên số dòng được đếm), LEVEL cao nhất trong các dòng của nó (màu như Level Marker), văn bản mẫu, thời gian dòng đầu và dòng cuối, và một sparkline 32 cột theo thời gian. Văn bản mẫu SHALL là các từ cố định của mẫu, mỗi chỗ thay đổi hiện thành một chip `∅` mờ; nó SHALL nằm trên một dòng, SHALL NOT bị cắt và SHALL NOT xuống dòng: danh sách cuộn ngang. Sparkline SHALL trải trên khoảng thời gian của các dòng được đếm và SHALL được co theo giá trị lớn nhất của chính mẫu đó. Khi log không có timestamp, sparkline chia theo vị trí dòng (xem "Không có cột trống"). Đầu danh sách SHALL ghi số mẫu và số dòng được đếm. Danh sách SHALL được sắp theo số lần giảm dần mặc định, và người dùng SHALL sắp được theo Level (cao trước), First (mới nhất trước) hoặc Last (mới nhất trước) bằng cách bấm tiêu đề cột. Trường **Find in patterns** SHALL thu hẹp danh sách theo văn bản mẫu (chứa, không phân biệt hoa thường như Search) và SHALL NOT thu hẹp Main View hay Focus.

#### Scenario: Hàng của một mẫu
- **WHEN** mẫu `retry ∅/∅ after ∅` có 3 214 dòng trong 26 800 dòng được đếm, dòng đầu lúc 10:02:11, dòng cuối lúc 10:41:55, có một dòng ERROR
- **THEN** hàng ghi `3 214 · 12%`, `ERROR`, văn bản mẫu với ba chip `∅`, `10:02:11`, `10:41:55` và một sparkline

#### Scenario: MESSAGE dài không bị cắt
- **WHEN** một mẫu dài 6 000 ký tự
- **THEN** hàng hiện đủ 6 000 ký tự trên một dòng và người dùng cuộn ngang để đọc

#### Scenario: Sắp theo First
- **WHEN** người dùng bấm tiêu đề First
- **THEN** mẫu có dòng đầu muộn nhất đứng đầu

#### Scenario: Tìm trong danh sách
- **WHEN** người dùng gõ `timeout` vào Find in patterns
- **THEN** danh sách chỉ còn các mẫu có `timeout`, Main View và Focus Tab không đổi

### Requirement: Đếm trên Main View hoặc Focus
Mặc định Patterns SHALL đếm các Parent Line nằm trong Scope (các dòng Main View hiện). Công tắc **Main View | Focus** SHALL cho đếm trên các dòng trong Scope qua Filter (kể cả Time Range) và Search; Find Filter của Focus Tab SHALL NOT ảnh hưởng. Đổi Scope, Filter, Search hoặc công tắc SHALL đếm lại mà không đọc lại văn bản dòng. Công tắc SHALL được nhớ theo Log Space trong lần chạy ứng dụng và SHALL NOT được nhớ qua lần khởi động lại.

#### Scenario: Đếm trên Focus
- **WHEN** Filter có LEVEL = ERROR và người dùng chọn Focus
- **THEN** danh sách chỉ đếm các dòng ERROR trong Scope, và số lần, First, Last, sparkline đổi theo

#### Scenario: Đổi Filter không quét lại
- **WHEN** đang đếm trên Focus và người dùng thêm một giá trị MODULE vào Filter
- **THEN** danh sách đếm lại mà không có thanh tiến độ quét

### Requirement: Nhảy tới dòng của một mẫu
Chọn một hàng (bấm hoặc ↑↓) SHALL đưa dòng hiện tại của Main View tới dòng đầu tiên của mẫu trong các dòng được đếm; Inspector theo dòng đó. Khi danh sách đang giữ bàn phím, N hoặc ⏎ SHALL tới dòng tiếp theo của mẫu sau dòng hiện tại, ⇧N hoặc ⇧⏎ tới dòng trước; hết thì quay vòng và thanh trạng thái báo đã quay vòng. Bên hàng đang chọn SHALL ghi vị trí "k of n". Menu chuột phải của hàng SHALL có Go to first và Go to last. Mọi bước nhảy SHALL NOT thay đổi Scope, Filter, Search hay dòng nào được hiện.

#### Scenario: Dòng tiếp theo
- **WHEN** đã chọn một mẫu có 3 dòng, dòng hiện tại là dòng thứ nhất của nó, người dùng bấm N
- **THEN** dòng hiện tại là dòng thứ hai của mẫu và bên hàng ghi "2 of 3"

#### Scenario: Quay vòng
- **WHEN** dòng hiện tại là dòng cuối của mẫu và người dùng bấm N
- **THEN** dòng hiện tại về dòng đầu của mẫu và thanh trạng thái báo đã quay vòng

### Requirement: Hide pattern ghi vào Scope
Menu chuột phải của một hàng SHALL có **Hide pattern**: thêm vào Scope một điều kiện mẫu ở trạng thái Hide. Như mọi điều kiện của Scope, các Parent Line của mẫu và Continuation Line của chúng SHALL bị bỏ ngay và SHALL NOT được giữ khi đọc từ đó về sau. Việc này SHALL là một bước Undo và SHALL hiện toast nêu mẫu. Mẫu đã ẩn SHALL được liệt kê trong phần gập "Hidden by the Scope (n)" ở cuối danh sách, không có số lần, với **Show again** gỡ điều kiện. Khi điều kiện được gỡ (Undo hoặc Show again), dòng SHALL trở lại ở nơi đọc lại được (file, Remote File); với luồng một chiều chỉ dòng mới từ đó về sau được giữ. Dòng trước timestamp đầu tiên luôn ở trong Scope, nên mẫu chỉ gồm các dòng đó SHALL NOT có Hide pattern. Hàng "Other messages" SHALL NOT có Hide pattern.

#### Scenario: Ẩn nhiễu khỏi Main View
- **WHEN** người dùng chọn Hide pattern trên `heartbeat ok seq=∅`
- **THEN** mọi dòng của mẫu bị bỏ khỏi Main View, chip Scope tính thêm số dòng bị bỏ, và mẫu chuyển xuống phần "Hidden by the Scope"

#### Scenario: Undo
- **WHEN** vừa Hide pattern trên một Static Log Space và người dùng bấm ⌘Z
- **THEN** điều kiện bị gỡ, các dòng được đọc lại vào Main View và mẫu trở lại danh sách chính

#### Scenario: Luồng một chiều
- **WHEN** người dùng Hide pattern trên một Live Log Space đọc Logcat rồi bấm Show again
- **THEN** các dòng đã bị bỏ không trở lại; dòng mới của mẫu được giữ từ đó về sau

#### Scenario: Show again
- **WHEN** người dùng bấm Show again trên một mẫu trong phần đã ẩn
- **THEN** điều kiện mẫu bị gỡ khỏi Scope và các dòng đọc lại được trở lại Main View

### Requirement: Focus on pattern ghi vào Filter
Menu chuột phải của một hàng SHALL có **Focus on pattern**: thêm vào Filter một điều kiện mẫu ở trạng thái Show, nên Focus chỉ liệt kê các dòng của mẫu đó (cùng các mẫu khác đang Show). Nếu không Focus Tab nào đang hiện, Bottom View SHALL mở một Focus Tab như với điều kiện Filter đầu tiên. Khi điều kiện đã có, mục đó SHALL thành **Stop focusing**. Việc này SHALL là một bước Undo, có toast nêu điều được Focus kèm Undo. Focus **từ phần chi tiết** (nút Focus on pattern hoặc một giá trị) SHALL NOT đưa Focus Tab ra trước khi nó ở cùng cột với Patterns; khi Focus Tab sẽ mở ở cột khác thì như trên. Mục Focus on pattern trong menu của hàng giữ nguyên như trên.

#### Scenario: Chỉ xem một mẫu
- **WHEN** người dùng chọn Focus on pattern trên `payment declined code=∅`
- **THEN** Focus Tab chỉ liệt kê các dòng của mẫu đó, Main View không đổi

#### Scenario: Focus từ phần chi tiết
- **WHEN** Focus Tab cùng cột với Patterns và người dùng bấm một giá trị trong phần chi tiết
- **THEN** Patterns vẫn ở trước, toast nêu `tên = giá trị` kèm Undo

### Requirement: Điều kiện mẫu trong Scope và Filter
Một **điều kiện mẫu** SHALL gồm một mẫu (các từ, có từ là chỗ thay đổi) và trạng thái Show hoặc Hide. Một dòng SHALL **khớp** điều kiện mẫu khi MESSAGE đã che của nó có cùng số từ và mọi từ cố định của điều kiện bằng từ ở cùng vị trí (chỗ thay đổi khớp mọi từ; một từ có chỗ thay đổi đã cố định khớp khi từ đã che bằng nhau và mỗi chỗ cố định có đúng giá trị gốc đó), bất kể dòng đang thuộc mẫu nào trong danh sách. Trong một Scope hoặc Filter, một dòng SHALL qua khi nó khớp một điều kiện đang Show (hoặc không có điều kiện nào Show) và không khớp điều kiện nào đang Hide; các điều kiện mẫu SHALL kết hợp với điều kiện của các cột khác bằng AND. Một Continuation Line SHALL theo Parent Line của nó. Phần Scope và phần Filter SHALL có thẻ **Patterns** liệt kê các điều kiện mẫu, mỗi điều kiện gỡ được; điều kiện mẫu SHALL NOT gõ tay được. Mẫu SHALL NOT là Filterable Column và SHALL NOT bị giới hạn 1000 giá trị. Điều kiện mẫu của Scope SHALL được thử khi dòng được đọc, như mọi điều kiện của Scope; điều kiện mẫu của Filter SHALL được thử trên các dòng đã giữ. Điều kiện mẫu của Scope và của Filter SHALL được nhớ qua lần khởi động lại cùng Scope và Filter, dưới dạng mẫu; Saved Scope SHALL mang theo điều kiện mẫu của Scope. Một điều kiện mà mẫu chưa có dòng nào SHALL được giữ và không khớp dòng nào. Một điều kiện đã lưu mà bản đang chạy không đọc được (do bản mới hơn ghi) SHALL bị bỏ riêng nó, các điều kiện khác của Scope, Filter và Saved Scope SHALL được giữ.

#### Scenario: Scope nhớ mẫu đã ẩn
- **WHEN** người dùng ẩn một mẫu, thoát rồi mở lại ứng dụng và Log Space đó
- **THEN** mẫu vẫn bị ẩn khỏi Main View và thẻ Patterns của Scope vẫn liệt kê nó

#### Scenario: Filter nhớ mẫu
- **WHEN** người dùng Focus on pattern, thoát rồi mở lại ứng dụng và Log Space đó
- **THEN** Filter vẫn có điều kiện mẫu đó và Focus Tab chỉ liệt kê các dòng của mẫu

#### Scenario: Mẫu tổng quát hơn sau khi ẩn
- **WHEN** người dùng ẩn `user bob logged in` khi nó còn là một mẫu riêng, rồi dòng `user alice logged in` đến và mẫu thành `user ∅ logged in`
- **THEN** dòng của bob vẫn bị ẩn, dòng của alice vẫn hiện trong Main View

#### Scenario: Mẫu xuất hiện sau
- **WHEN** Scope có điều kiện Hide cho một mẫu chưa có dòng nào trong Live Log Space, rồi một dòng của mẫu đó đến
- **THEN** dòng đó không hiện trong Main View

### Requirement: Đầu danh sách một hàng
Phần đầu nhóm Patterns SHALL là một hàng, xuống dòng khi hẹp và không cắt control nào: **Find in patterns**, dòng tóm tắt, **Level**, **Sort**, **New since**, **Main View | Focus**. Dòng tóm tắt SHALL ghi "30 patterns in 1,000,000 lines" (số có phân nhóm), và "4 of 30 patterns" khi Find, Level hoặc Only new đang thu hẹp danh sách; "counting… 38%", "stopped" và "paused" giữ nguyên. **Sort** SHALL có Most lines, Worst level, Newest first và Last seen; tiêu đề cột Lines và Level vẫn sắp được, và hai chỗ SHALL luôn nói cùng một thứ tự. **Level** SHALL là All levels hoặc một hay nhiều trong Fatal, Error, Warn, Info, Debug, Verbose, No level; nó lọc theo LEVEL cao nhất của mẫu (như cột Level), chỉ thu hẹp danh sách và SHALL NOT được nhớ qua lần khởi động lại. All levels SHALL hiện mọi mẫu; khi chọn level cụ thể, mẫu không có LEVEL biết được SHALL chỉ hiện nếu chọn No level. Đổi Level SHALL áp dụng ngay, kể cả khi con trỏ đang ở trên danh sách. Danh sách rỗng SHALL nói điều gì làm nó rỗng (chữ đã gõ, Level hay New since). Lệnh `patterns.list` SHALL nhận `level` (tên cách nhau bằng dấu phẩy, `none` là No level).

#### Scenario: Chọn hai level
- **WHEN** người dùng chọn Error rồi Warn trong Level
- **THEN** danh sách chỉ còn các mẫu có LEVEL cao nhất là ERROR hoặc WARN, dòng tóm tắt ghi "2 of 4 patterns", Main View không đổi

#### Scenario: Nhóm hẹp
- **WHEN** nhóm Patterns rộng 360 pt
- **THEN** các control xuống dòng và không control nào bị cắt

### Requirement: Không có cột trống
Khi một Scan đã xong mà không mẫu nào có LEVEL, danh sách SHALL NOT vẽ cột Level, và SHALL NOT có sắp theo Worst level hay control Level. Khi không mẫu nào có thời gian, SHALL NOT vẽ First và Last, SHALL NOT có sắp Newest first và Last seen hay New since; tiêu đề cột biểu đồ SHALL ghi "When, by line" và phần chi tiết SHALL ghi biểu đồ chia theo số dòng. Phần chỗ trống SHALL thuộc về Pattern. Một sắp xếp, lọc Level hay New since đã chọn mà cột của nó không còn SHALL được bỏ (sắp về Most lines, không mẫu nào bị ẩn). Trong lúc Scan, một cột đã hiện SHALL NOT biến mất; chỉ khi Scan xong mới kết luận là thiếu; Live Log Space có thời gian hay LEVEL muộn hơn thì cột hiện ra và ở lại. Khi thiếu, một dòng phía trên danh sách SHALL ghi "These lines have no time or level of their own.", chỉ nêu cái thiếu, có × để đóng cho Log Space đó tới khi khởi động lại. **Choose log format…** SHALL chỉ có bên cạnh khi một Log Format khác của app đọc được cái thiếu từ phần đầu file, và SHALL NOT có với file có tab OpenTelemetry. Khi phần chi tiết ở bên cạnh và danh sách hẹp hơn 660 pt, First và Last SHALL rời danh sách.

#### Scenario: Log không có thời gian và LEVEL
- **WHEN** Scan xong một log mà không dòng nào có thời gian hay LEVEL
- **THEN** danh sách không có cột Level, First, Last, control Level và New since không có, và dòng ghi "These lines have no time or level of their own."

#### Scenario: Log chỉ có LEVEL
- **WHEN** các dòng có LEVEL nhưng không có thời gian
- **THEN** cột Level và control Level còn, First, Last và New since không có, dòng ghi "These lines have no time of their own."

#### Scenario: Danh sách hẹp bên cạnh phần chi tiết
- **WHEN** phần chi tiết đang ở bên cạnh và danh sách hẹp hơn 660 pt
- **THEN** First và Last không được vẽ, các sắp xếp và New since vẫn còn

### Requirement: New since
Đầu danh sách SHALL có một nút **New since** kèm menu: Since this tab was opened (chỉ ở Live Log Space), Since the last Break, Since the current line, **At a time…** (mở ô nhận mọi dạng Go to Time đọc được) và Clear. Khi đã đặt, nút SHALL ghi thời điểm và có × để xoá. Đặt New since SHALL bật **Only new**; **Show all, mark new** trong menu SHALL tắt nó và giữ nhãn **New**. Mẫu có dòng đầu (trong các dòng được đếm) ở hoặc sau thời điểm đó SHALL mang nhãn **New**. Thời điểm không đọc được SHALL được báo cạnh ô và SHALL NOT thay đổi gì. New since SHALL NOT được nhớ qua lần khởi động lại.

#### Scenario: Mẫu mới sau khi deploy
- **WHEN** người dùng chọn At a time… và gõ `10:30`
- **THEN** nút ghi "New since 10:30:00", danh sách chỉ còn các mẫu có dòng đầu lúc 10:30 hoặc muộn hơn, mỗi mẫu mang nhãn New

#### Scenario: Hiện lại tất cả
- **WHEN** New since đang đặt và người dùng chọn Show all, mark new
- **THEN** mọi mẫu trở lại danh sách, các mẫu mới vẫn mang nhãn New

#### Scenario: Thời điểm không đọc được
- **WHEN** người dùng gõ `zzz` vào ô
- **THEN** ô báo không đọc được, thời điểm đã đặt trước đó và danh sách giữ nguyên

#### Scenario: Từ lúc mở tab Live
- **WHEN** trong Live Log Space người dùng chọn Since this tab was opened
- **THEN** các mẫu có dòng đầu đến sau lúc tab bắt đầu đọc mang nhãn New

### Requirement: Đếm chạy nền và có giới hạn
Patterns SHALL NOT tính gì cho tới khi nhóm Patterns được hiện lần đầu trong Log Space, hoặc tới khi một điều kiện mẫu của Filter cần các nhóm của nó (điều kiện mẫu của Scope chỉ cần bước che, lúc đọc). Khi đó hệ thống SHALL đọc lại MESSAGE của các Parent Line bằng một Scan chạy nền, đưa vào cây Drain theo thứ tự file, có tiến độ ("counting… 38%"), cho kết quả dần dần và SHALL NOT chặn việc đọc, cuộn hay gõ. Hệ thống SHALL NOT giữ văn bản của dòng trong bộ nhớ; chỉ các mẫu được giữ. Một Log Space SHALL có tối đa 10 000 mẫu; dòng của mẫu mới sau giới hạn SHALL được đếm vào một hàng "Other messages", và đầu danh sách SHALL báo đã dừng ở 10 000 mẫu. Khi Filter đã lưu có điều kiện mẫu mà các nhóm chưa dựng xong, Focus SHALL thử từng dòng ở nền trong lúc chờ.

#### Scenario: File lớn
- **WHEN** người dùng mở nhóm Patterns trên một file 4 GB lần đầu
- **THEN** danh sách hiện dần với tiến độ, và Main View vẫn cuộn được trong lúc đó

#### Scenario: Quá nhiều mẫu
- **WHEN** log cho ra hơn 10 000 mẫu
- **THEN** danh sách có 10 000 mẫu cộng hàng "Other messages", và đầu danh sách báo đã dừng ở 10 000 mẫu

#### Scenario: Chưa mở thì không tốn gì
- **WHEN** người dùng mở một Log Space và chưa bao giờ hiện nhóm Patterns, Scope và Filter không có điều kiện mẫu
- **THEN** không có Scan nào cho Patterns chạy

### Requirement: Live cập nhật dần
Trong Live Log Space, các dòng mới SHALL được che, tách từ và đưa vào cây Drain ngoài UI thread cùng lúc lô dòng được đọc, và danh sách SHALL cập nhật số lần, Last, sparkline, văn bản mẫu và mẫu mới tối đa bốn lần mỗi giây. Dòng rời Live Window SHALL bị trừ khỏi mẫu của nó; mẫu không còn dòng nào SHALL rời danh sách trừ khi một điều kiện mẫu nêu nó. Khi con trỏ đang ở trên danh sách, thứ tự hàng SHALL giữ nguyên và một chip "Re-sort" SHALL hiện. Khi Log Space bị Pause, danh sách SHALL NOT đổi.

#### Scenario: Dòng mới tăng số lần
- **WHEN** 50 dòng mới của mẫu `GET /api/cart/∅ ∅` đến
- **THEN** trong vòng 250 ms số lần của mẫu tăng 50 và Last là thời gian dòng mới nhất

#### Scenario: Dòng rời Live Window
- **WHEN** mọi dòng của một mẫu rời Live Window và không có điều kiện mẫu nào nêu nó
- **THEN** mẫu rời danh sách

#### Scenario: Giữ thứ tự khi đang trỏ
- **WHEN** con trỏ ở trên danh sách và một mẫu bên dưới vượt số lần của mẫu bên trên
- **THEN** thứ tự không đổi và chip "Re-sort" hiện; bấm chip thì sắp lại

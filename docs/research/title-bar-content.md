# Header (title bar) của cửa sổ nên hiện gì

## Question

Header của log_nsh hiện có: tên Project (hoặc tên app), tên Log Space, chữ `static`/`live`, nút `⇧⌘P` và bánh răng Settings. Nên đưa thêm gì lên đó cho tiện dùng? Ba đề xuất cần kiểm chứng:

1. Tên Log Space mở menu (Rename, Add files, Copy path, Log Format…); bỏ tên app và chữ `static`.
2. Ô tìm ở giữa thay nút `⇧⌘P`, tìm được cả Log Space và file mở gần đây.
3. Tiến độ Transfers, chỉ hiện khi đang tải.

Quy ước:

- Đọc ngày 2026-12-25. Mã nguồn đọc ở nhánh mặc định tại thời điểm đó, không ghim commit.
- **[Suy luận]**: nguồn không nói, tôi suy ra. **[Không tìm thấy]** / **[Không đọc được]**: không dùng để kết luận.
- **[Qua tìm kiếm]**: chỉ đọc qua bản tóm tắt của công cụ tìm kiếm, chưa mở trang gốc.
- Phần về log_nsh là đọc code, chưa chạy app.

## Short answer

| Đề xuất | Bằng chứng | Kết luận |
|---|---|---|
| Bỏ tên app khỏi header | Apple nói thẳng: không đặt tên app làm tiêu đề cửa sổ | **Làm** |
| Tên Log Space mở menu | Apple mô tả đúng mẫu này (document menu cạnh tiêu đề); Zed và JetBrains cũng cho bấm vào tên | **Làm trước** |
| Ô tìm ở giữa | VS Code và Microsoft ủng hộ; Apple đặt ô tìm ở cạnh phải; header 34 pt thấp hơn mức 48 px Microsoft khuyên | **Mở rộng palette trước, ô to để sau** |
| Tiến độ tải chỉ hiện khi có | Chrome làm đúng như vậy; Apple khuyên vị trí cố định và có phần trăm | **Làm, có điều chỉnh** |

Hai điểm khác với đề xuất ban đầu: ô tìm yếu lý do hơn tôi nghĩ, và chỉ báo tải nên nán lại một lúc sau khi tải xong thay vì biến mất ngay.

## 1. Từng bên làm gì

| Bên | Trái | Giữa | Phải |
|---|---|---|---|
| Apple HIG, [Toolbars](https://developer.apple.com/design/human-interface-guidelines/toolbars) | Quay lại, ẩn/hiện sidebar, tiêu đề, document menu | Control hay dùng; tự thu vào menu tràn khi hẹp | Thứ phải luôn thấy: inspector, ô tìm (tùy chọn), More |
| Microsoft, [Title bar design](https://learn.microsoft.com/en-us/windows/apps/design/basics/titlebar-design) | Icon, tiêu đề (cắt bằng "…") | Ô tìm nếu app có tìm toàn cục | Nút cửa sổ, luôn thấy đủ |
| VS Code, [1.69](https://code.visualstudio.com/updates/v1_69), [1.82](https://code.visualstudio.com/updates/v1_82) | Back / Forward | Command Center: file gần đây, tìm file, chạy lệnh | (không xét) |
| JetBrains, [New UI](https://www.jetbrains.com/help/idea/new-ui.html) | Menu, Project widget, VCS widget | | Run widget; Search Everywhere và Settings ở mép phải **[Qua tìm kiếm]** ([blog PyCharm 2023](https://blog.jetbrains.com/pycharm/2023/05/five-things-to-love-about-the-new-ui/)) |
| Zed, [title_bar.rs](https://github.com/zed-industries/zed/blob/main/crates/title_bar/src/title_bar.rs) | Tên project (bấm mở Recent Projects), worktree, branch | | Trạng thái kết nối, tài khoản |
| Chrome, [Download a file](https://support.google.com/chrome/answer/95759?hl=en) | | | Icon tải cạnh thanh địa chỉ |
| lnav, [ui.rst](https://github.com/tstack/lnav/blob/master/docs/source/ui.rst) | Breadcrumb: giờ, log format, file, operation ID của dòng đang chọn | | (thanh trên cùng: giờ hiện tại và thông báo) |

## 2. Tên app và tên Log Space

- Apple: "Don't title windows with your app name", vì tên app không cho biết đang ở đâu. Header của log_nsh hiện tên app mỗi khi file không thuộc Project nào.
- Apple: cạnh tiêu đề có thể đặt một document menu gồm lệnh cho cả tài liệu, như Duplicate, Rename, Move, Export. Menu của Log Space ở sidebar có Rename, Add files, Copy path, Log Format, nên khớp với mẫu này.
- Zed: bấm tên project mở danh sách Recent Projects; khi chưa có project thì chữ là "Open Recent Project". JetBrains: Project widget cho chuyển, tạo, mở project.
- **Hai kiểu menu khác nhau.** Apple dùng tên để *thao tác lên* tài liệu; Zed và JetBrains dùng tên để *chuyển sang* cái khác. log_nsh đã có tab và sidebar để chuyển, nên kiểu của Apple hợp hơn. **[Suy luận]**
- Apple khuyên tiêu đề dưới 15 ký tự. Tên file log thường dài hơn (`phungthi-20261223-203031.log` là 28), nên vẫn cần cắt bằng "…" và hiện đủ khi rê chuột.
- Chữ `static`: không nguồn nào nói về trường hợp này. Lý do bỏ là nó lặp với status bar ("Static · 1 file").

**Thấy thêm khi đọc code:** header hiện tên Log Space theo `w.file`, còn mở Settings hay tab Device chỉ đổi `w.page` ([title.rs](../../crates/log_nsh/src/shell/title.rs), `show_page` trong [ids.rs](../../crates/log_nsh/src/ws/ids.rs)). Vậy khi đang xem Settings, header có vẻ vẫn ghi tên log. Nên kiểm tra trong app; nếu đúng, header phải theo tab đang xem.

## 3. Ô tìm ở giữa

**Ủng hộ**
- VS Code ra mắt Command Center dạng tùy chọn, rồi bật mặc định ở 1.82 (tháng 8/2023) sau một thử nghiệm có "positive feedback". Mục đích họ nêu là giúp người dùng *khám phá* và thao tác. Họ không công bố số liệu.
- Microsoft: app có tìm toàn cục thì đặt ô tìm trên title bar, căn giữa cửa sổ, co giãn theo cửa sổ.

**Cản lại**
- Microsoft khuyên title bar cao **48 px** khi có ô tìm (chuẩn là 32). Header của log_nsh cao 34 pt, và Main View cần chiều cao cho dòng log.
- Apple xếp ô tìm vào cạnh **phải**, không phải giữa. Hai nền tảng không thống nhất.
- Apple yêu cầu nói rõ đang tìm trong phạm vi nào. log_nsh đã có Search trong log ngay bên dưới; hai ô tìm gần nhau dễ nhầm. **[Suy luận]**
- VS Code có người xin ẩn nó ([#166295](https://github.com/microsoft/vscode/issues/166295) **[Qua tìm kiếm]**), và họ cho ẩn bằng chuột phải.

**Kết luận:** giá trị nằm ở việc palette *tìm được gì*, không nằm ở kích thước ô. Command Center hữu ích vì mở ra file gần đây; palette của log_nsh thì chưa tìm được Log Space hay Recent. Nên:

1. Cho palette tìm Log Space và Recent Opens.
2. Đổi nút `⇧⌘P` thành icon tìm kèm phím tắt, đặt bên phải như hiện nay.
3. Chỉ làm ô to ở giữa nếu sau đó người dùng vẫn không tìm ra palette. Khi đó tránh chữ "Search" trơn, dùng "Go to log or command".

## 4. Tiến độ tải file

- Chrome: bắt đầu tải thì icon hiện cạnh thanh địa chỉ; xong thì khay mở ra; icon còn ở đó với file *vừa tải gần đây*, và có lúc không hiện.
- Apple, [Progress indicators](https://developer.apple.com/design/human-interface-guidelines/progress-indicators): để chỉ báo ở vị trí nhất quán, dùng loại có phần trăm khi biết được, và cho người dùng dừng khi có thể.
- Zed dùng cùng nguyên tắc cho kết nối: chỉ hiện icon khi mất kết nối, bình thường không hiện gì.

Áp dụng cho log_nsh:

- Một chỗ cố định bên trái bánh răng, chỉ có khi có Transfer. Header có khoảng trống ở giữa nên nó hiện ra không đẩy tên log hay bánh răng.
- Hiện phần trăm chung. Bấm thì mở Transfers, nơi đã có nút hủy.
- Xong thì nán lại một lúc ngắn; **lỗi thì ở lại** tới khi người dùng xem. **[Suy luận]**

## 5. Những thứ không nên đưa lên

- **Số lỗi, Follow, nút dock, Search, Go to time:** đã có chỗ khác. Apple khuyên chỉ giữ thứ quan trọng nhất trên toolbar và tránh chật.
- **Back / Forward như VS Code:** log_nsh chưa có lịch sử vị trí. Đây là một tính năng riêng, không phải việc của header.
- **Breadcrumb theo dòng như lnav** (giờ, format, file của dòng đang chọn): ý hay cho Log Space nhiều file, nhưng nó thuộc vùng log, và cột cùng Inspector đã cho biết phần lớn. **[Suy luận]**

## Chưa trả lời được

- App xem log làm gì với title bar: chỉ có lnav (chạy trong terminal) là có tài liệu dùng được. Tài liệu klogg không nói **[Không tìm thấy]**; trang Console của Apple **[Không đọc được]**. Kết luận ở đây chủ yếu dựa trên trình soạn code và hướng dẫn nền tảng.
- ⌘-bấm tiêu đề trên macOS để xem đường dẫn: không tìm được trang của Apple xác nhận, nên không dùng làm lý do.
- Người dùng log_nsh có hay rời tab Device khi đang tải file không: cần hỏi hoặc quan sát.

## Thứ tự đề nghị

1. Header theo tab đang xem; bỏ tên app và `static`; tên Log Space mở menu, rê chuột hiện đường dẫn.
2. Palette tìm được Log Space và Recent Opens; nút `⇧⌘P` có thêm icon.
3. Chỉ báo Transfers.
4. Ô to ở giữa: để ngỏ.

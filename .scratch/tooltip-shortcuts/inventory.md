# Phím tắt trong tooltip: rà nút và menu chạy Command

Ngày 2026-12-25. Bảng ghi tình trạng **trước khi sửa**.

## Đã sửa (cùng ngày)

- `Btn::command(keymap, command)` trong kit: tooltip ghi `Tên  phím`, đổi theo Keymap. Widget Book có một mục cho nó.
- `dock_btn` không còn `no_tip()`.
- Nhóm A và B đã vá. Test: `tests/views/tooltip_shortcuts.rs`.
- Nhóm C: chỉ Hide của Log Terminal là lỗi. `mod+alt+1/2/b` của tab Device là phím cố định (`devices/tab.rs:66`), không theo Keymap, nên viết vậy là đúng; chúng giờ đã hiện.
- Run trong dock Commands không cần sửa: phím đã ghi ngay trên dòng.
- Chưa làm: công tắc Search Highlight (nhóm E, chưa có phím mặc định, tooltip là câu giải thích của setting).

Điểm mấu chốt: `dock_btn` (`kit/buttons.rs:332`) và nhiều nút khác đặt `no_tip()`; `.name(…)` và `.label(…)` chỉ dành cho screen reader. Chuỗi có phím tắt truyền vào các nút này **không hiện lên màn hình**.

Phím ghi theo macOS, giá trị mặc định.

## A. Không có tooltip nào

| Nút | Command | Phím | Ở đâu |
|---|---|---|---|
| Log Spaces (chân dock trái) | Dock: Log Spaces | ⇧⌘E | `kit/status_frame.rs:34` |
| Devices, Commands (chân dock trái) | Dock: Devices / Commands | — | `kit/status_frame.rs:34` |
| Bottom View (status bar) | Bottom View: Show / Hide | ⌘J | `shell/status_bar.rs:133` |
| Hiện dock phải (status bar) | Dock: Right Sidebar | ⌥⌘B | `shell/status_bar.rs:138` |
| Ẩn dock phải | Dock: Right Sidebar | ⌥⌘B | `shell/right_dock.rs:71` |
| Scope, Filter, Highlights, Columns (chân dock phải) | Panel: … | ⌥⌘4, ⌥⌘1, ⌥⌘3, ⌥⌘2 | `shell/right_dock.rs:59` |
| Đếm lỗi | Next Error | F8 / E | `shell/status_bar.rs:71` |
| Đếm cảnh báo | Next Warning | W | `shell/status_bar.rs:71` |
| Settings (bánh răng) | Settings | ⌘, | `shell/title.rs:279` |
| Pause / Resume | Live: Pause / Resume | F5 | `live/ui.rs:51` |
| Resume (dải "Paused") | Live: Pause / Resume | F5 | `live/ui.rs:312` |
| "Follow ↓" (dạng chữ) | Live: Follow | ⌥⌘F | `live/ui.rs:484` |
| "+N hidden" (header cột) | Panel: Columns | ⌥⌘2 | `view/grid/header.rs:76` |
| Nút + ở gutter | Bookmark: Add Lines | B | `view/grid/gutter.rs:243` |
| × của tab log | Close Tab | ⌘W | `shell/tab_bar.rs:355` |
| Mũi tên ↑ ↓ của Search | Previous / Next Match | ⇧⌘G, ⌘G | `view/bar.rs:287` |
| `.*` của Search | Search: Regex | ⌥⌘R | `view/bar.rs:398` |
| Tab Inspector (Bottom View) | Inspector: Show / Hide | ⌘I / Q | `shell/bottom_tabs.rs:361` |
| Find Filter | Bottom View: Find Filter | — | `view/focus_lines.rs:91` |
| Đồng hồ lịch sử Search / Find | Show History | — | `search/history.rs:379` |

## B. Có tooltip, thiếu phím

| Chỗ | Command | Phím | Ở đâu |
|---|---|---|---|
| Ô Search | Find in Log | ⌘F | `view/bar.rs:431` |
| Ô Find của Focus Tab | Focus Find | ⇧⌘F | `view/focus_lines.rs:110` |
| Tab Terminal (tooltip bị `terminal_tip` thay) | Terminal: Show / Hide | ⌃` | `shell/bottom_tabs.rs:756` |
| Tab Bookmarks | Bottom View: Bookmarks | ⇧⌘B | `shell/bottom_tabs.rs:329` |
| Close Terminal / Hide Inspector | Show / Hide | ⌃`, ⌘I | `shell/bottom_tabs.rs:747` |
| Follow dạng icon (bar hẹp) | Live: Follow | ⌥⌘F | `live/ui.rs:482` |
| Menu tab: Close Tab, Close Other Tabs | Close Tab / Others | ⌘W, ⌥⌘T | `shell/tab_bar.rs:581` |
| Menu header: Columns… | Panel: Columns | ⌥⌘2 | `view/grid/header.rs:46` |
| Run của Terminal Command (dock Commands) | `/tên` | theo `commands.toml` | `commands/dock.rs:334` |

## C. Phím viết cứng (đổi trong Keymap thì sai)

| Chỗ | Viết | Ở đâu | Có hiện? |
|---|---|---|---|
| Hide của Log Terminal | `⌃\`` | `live/terminal_panel.rs:365` | có |
| Hiện dock phải của tab Device | `mod+alt+b` | `devices/status_bar.rs:339` | không (`dock_btn`) |
| Ẩn dock phải của tab Device | `mod+alt+b` | `devices/files/mod.rs:143` | không (`dock_btn`) |

`⌃C` (Stop) và `⌘R` / `F5` (Refresh file trên Device) là phím cố định, không thuộc Keymap.

## D. Đã đúng

- Menu bar macOS: tự lấy phím từ Keymap (`shell/app_menu.rs`).
- Menu chuột phải trên dòng: Bookmark, Add to Bookmark (mục dùng gần nhất), Mark here, Highlight everywhere, Color….
- Start screen; nút Open Files…; nút Command Palette trên title bar (phím là nhãn).
- Quick Connect… (menu Devices, Open picker).
- Go to Time (ô và icon); Copy lines của Focus Tab (⇧⌘C).

## E. Command chưa có phím mặc định

Người dùng tự gán được, nên nút vẫn phải đọc từ Keymap: Devices, Commands, Keymap, Inspector Pretty, New Focus Tab (đã đọc), Export Lines, Find Filter, Search Highlight, hai Show History.

## F. Command có phím nhưng không có nút

Next / Previous Tab, Previous Error / Warning, Next / Previous Bookmark, Marker, Break, Larger / Smaller / Reset Text. Chỉ học được qua menu bar (chỉ có trên macOS), Command Palette và trang Keymap. Không cần thêm nút chỉ để hiện phím.

## Đề xuất cách làm

1. Trong kit: `Btn::command(Command)` tự ghép `Tên  phím` và bật tooltip, đọc Keymap theo signal (hiện `.tip()` nhận chuỗi tĩnh).
2. Cho `dock_btn` có tooltip. `no_tip()` đã có từ trước lần gom vào kit (`c0c42d2a`), chưa rõ lý do: cần kiểm trong app xem tooltip ở chân cửa sổ có che hay vướng gì không.
3. Menu: dùng một helper chung thay cho ghép chuỗi ở từng nơi.
4. Không đưa ⌘W vào "Close tab" của Focus Tab: ⌘W đóng tab log (`shell/cmds.rs:128`), không đóng Focus Tab.

## Chưa kiểm

- Chưa mở app để xem tooltip thật.
- Nút Run trong trang một Terminal Command (`commands/tab.rs:199`).
- Cách ghi phím trên Windows / Linux.

## Bổ sung 2026-12-26 (Device, Commands, Search Highlight)

- Dòng command: phím ở cuối dòng nhường chỗ cho ▷ và ⋯ khi rê chuột, nên câu "Run trong dock Commands không cần sửa" ở trên là sai. Tooltip của dòng giờ ghi phím; ▷ thì không, vì nó chạy trong tab riêng còn phím chạy trong Terminal.
- Dòng Device: có tooltip (địa chỉ, trạng thái, lỗi, nhấp làm gì).
- Files của Device: Up one folder và Delete ghi phím.
- Search Highlight: tooltip ghi tên và phím người dùng gán.
- ▾ cạnh Add Device: tên cho screen reader là "More ways to add Devices".
- Cố ý không thêm phím: New Command, Add Device, Connect.

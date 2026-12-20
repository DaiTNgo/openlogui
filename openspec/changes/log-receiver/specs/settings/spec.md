## MODIFIED Requirements

### Requirement: Các trang của Settings
Settings SHALL có một cột trái liệt kê các trang theo thứ tự: Appearance, Log view, Live & remote, Receivers, Memory, Agents, Keymap, Log Formats, Terminal commands. Appearance SHALL chứa Theme. Log view SHALL chứa Search Highlight, Syntax Color, Value Colors, Source Column và Density. Live & remote SHALL chứa Live Window, Load More Step, Full Read Limit, số file tối đa một Live Glob đọc cùng lúc và nhịp quét của Live Glob. Receivers SHALL chứa, cho mỗi Receiver, công tắc bật, Listen on all interfaces, các cổng, TLS, giới hạn dung lượng và tuổi, và (OTLP) Allowed browser origins, (syslog) Time zone of senders without one. Memory SHALL chứa Warm Tab Budget. Agents SHALL chứa MCP Server, Allow control và Port. Mỗi cài đặt SHALL hiện tên, nơi nó áp dụng khi cần, một câu giải thích, và một điều khiển: công tắc cho bật/tắt, ô số kèm đơn vị cho số, nhóm nút chọn một cho lựa chọn, danh sách chọn cho Theme. Density SHALL mặc định là Comfortable và SHALL là cùng một cài đặt với lệnh density trong Command Palette. Theme SHALL là cùng một cài đặt với lệnh "Theme: Select" trong Command Palette.

#### Scenario: Đơn vị đi kèm số
- **WHEN** người dùng mở trang Live & remote
- **THEN** Live Window hiện "100,000" kèm "lines", và Warm Tab Budget không có ở trang này mà ở trang Memory với đơn vị "MB"

#### Scenario: Density ở hai nơi
- **WHEN** người dùng chọn Compact bằng Command Palette rồi mở Settings › Log view
- **THEN** Density hiện Compact và có dấu đã đổi

#### Scenario: Theme ở hai nơi
- **WHEN** người dùng chọn "Gruvbox Dark" bằng "Theme: Select" rồi mở Settings › Appearance
- **THEN** Theme hiện "Gruvbox Dark" và có dấu đã đổi; bấm ↺ đưa app về "log_nsh Light"

#### Scenario: Trang Agents
- **WHEN** người dùng mở Settings › Agents lần đầu
- **THEN** MCP Server và Allow control đều tắt, Port hiện 47821, và không cài đặt nào có dấu đã đổi

## ADDED Requirements

### Requirement: Trang Receivers
Trang Receivers SHALL có một phần cho OTLP Receiver và một phần cho Syslog Receiver. Mỗi phần SHALL hiện công tắc bật, "Listen on all interfaces", từng cổng với trạng thái của nó (listening, port in use, needs administrator rights, off) và nút "Try again" khi cổng không mở được, TLS (certificate, key, "Require client certificate", CA), giới hạn dung lượng (mặc định 2 GB) và tuổi (mặc định 7 ngày), dung lượng đang dùng, số bị bỏ theo lý do, "Delete received data", và câu "Receives only while the app is open". Phần OTLP SHALL có thêm Allowed browser origins (mặc định rỗng) và số điểm metrics bị từ chối. Phần syslog SHALL có thêm "Time zone of senders without one" (mặc định múi giờ máy này).

#### Scenario: Mặc định
- **WHEN** người dùng mở Settings › Receivers lần đầu
- **THEN** cả hai Receiver tắt, "Listen on all interfaces" tắt, OTLP ghi 4317 và 4318, syslog ghi UDP 5140, TCP 5140, TLS 6514 (tắt), và không cài đặt nào có dấu đã đổi

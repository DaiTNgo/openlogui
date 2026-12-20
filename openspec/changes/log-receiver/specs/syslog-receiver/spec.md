## ADDED Requirements

### Requirement: Nhận syslog qua UDP, TCP và TLS
Syslog Receiver SHALL có ba cổng, mỗi cổng một công tắc: UDP (mặc định 5140, bật), TCP (mặc định 5140, bật) và TLS (mặc định 6514, tắt, chỉ bật được khi đã chọn certificate và key). Mỗi datagram UDP SHALL là một message. Trên TCP, Receiver SHALL nhận cả octet-counting (`MSG-LEN SP SYSLOG-MSG`) và non-transparent framing (kết thúc bằng LF, CR LF hoặc NUL), nhận theo từng khung: khung bắt đầu bằng chữ số là octet-counting, bắt đầu bằng `<` là non-transparent. Trên TLS, Receiver SHALL nhận octet-counting.

#### Scenario: TCP trộn hai cách khung
- **WHEN** một kết nối TCP gửi `<34>1 … msg1\n` rồi `52 <34>1 … msg2`
- **THEN** cả `msg1` và `msg2` hiện, mỗi cái một hàng

#### Scenario: TLS chưa có certificate
- **WHEN** người dùng bật cổng TLS khi chưa chọn certificate
- **THEN** công tắc không bật và ghi "Choose a certificate and key first"

### Requirement: Đọc RFC 5424 và RFC 3164
Receiver SHALL đọc message theo RFC 5424 (`<PRI>VERSION TIMESTAMP HOSTNAME APP-NAME PROCID MSGID STRUCTURED-DATA [MSG]`, `-` là giá trị rỗng, BOM UTF-8 đầu MSG bị bỏ), không được thì theo RFC 3164 (`<PRI>Mmm dd hh:mm:ss HOSTNAME TAG[pid]: MSG`). Message không có PRI đọc được SHALL được nhận với PRI 13 (user.notice) và toàn bộ nội dung là MSG. Facility SHALL là PRI chia 8, severity là PRI chia 8 lấy dư. Message dài hơn 64 KiB SHALL bị cắt ở 64 KiB và đếm "truncated".

#### Scenario: Message không có PRI
- **WHEN** một datagram UDP chứa `hello from device`
- **THEN** hàng có FACILITY `user.notice`, LEVEL INFO và MESSAGE `hello from device`

### Requirement: Cột qua Log Format dựng sẵn
Mỗi message SHALL là một Parent Line của file Sender, đọc bằng Log Format dựng sẵn "Syslog (received)" với các cột TIMESTAMP, LEVEL, HOST, APP, PID, FACILITY (dạng `<facility>.<severity>`, ví dụ `daemon.crit`), MSGID, SD (structured data) và MESSAGE; giá trị rỗng là `-`. LEVEL SHALL là FATAL cho severity 0–2, ERROR cho 3, WARN cho 4, INFO cho 5–6 và DEBUG cho 7. Văn bản MSG SHALL giữ nguyên; MSG nhiều dòng SHALL thành Continuation Line và SHALL NOT bị cắt (trừ giới hạn 64 KiB).

#### Scenario: RFC 5424 thành cột
- **WHEN** Receiver nhận `<165>1 2026-12-19T03:42:07.180Z router-1 dhcpd 812 ID47 [exampleSDID@32473 iut="3"] lease renewed`
- **THEN** hàng có HOST `router-1`, APP `dhcpd`, PID `812`, FACILITY `local4.notice`, MSGID `ID47`, LEVEL INFO, MESSAGE `lease renewed`, và Filter HOST = router-1 tìm ra nó

### Requirement: Thời gian và múi giờ
Giờ của RFC 5424 SHALL được đổi sang giờ máy này theo offset của nó. Giờ của RFC 3164 SHALL được hiểu theo cài đặt "Time zone of senders without one" (mặc định múi giờ máy này), với năm làm giờ đó gần giờ nhận nhất. Message có TIMESTAMP rỗng hoặc không đọc được SHALL lấy giờ nhận, hiện như Arrival Time.

#### Scenario: Offset được đổi
- **WHEN** máy này ở UTC+7 và nhận message có `2026-12-19T03:42:07.180Z`
- **THEN** TIMESTAMP hiện `2026-12-19 10:42:07.180`

#### Scenario: Qua năm
- **WHEN** lúc 00:05 ngày 1/1/2027 Receiver nhận message RFC 3164 có `Dec 31 23:59:58`
- **THEN** hàng mang giờ 31/12/2026 23:59:58

### Requirement: Sender theo HOSTNAME
Mỗi message SHALL thuộc Sender có tên là HOSTNAME của nó; HOSTNAME rỗng hoặc message không có HOSTNAME thì Sender là địa chỉ IP bên gửi.

#### Scenario: Hai thiết bị
- **WHEN** `router-1` và `switch-2` cùng gửi tới Syslog Receiver
- **THEN** "Syslog · This Mac" có hai file `router-1` và `switch-2` trên một timeline

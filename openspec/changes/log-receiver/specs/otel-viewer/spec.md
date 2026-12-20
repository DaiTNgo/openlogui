## ADDED Requirements

### Requirement: Nhóm OpenTelemetry với dữ liệu nhận
Một Log Space có OTLP Receiver làm nguồn SHALL có nhóm OpenTelemetry như Log Space có file OTLP, kể cả trước khi có span đầu tiên. Khi chưa có span nào, tab Traces SHALL ghi "No traces received yet" kèm địa chỉ OTLP Receiver đang nghe. Trace mới nhận SHALL hiện trong danh sách trace mà người dùng không phải làm gì.

#### Scenario: Trace tới khi đang xem
- **WHEN** tab Traces của "OTLP · This Mac" đang mở và service `cart` gửi một trace mới
- **THEN** trace đó xuất hiện trong danh sách trace

#### Scenario: Chưa có trace
- **WHEN** người dùng mở tab Traces của "OTLP · This Mac" khi mới chỉ nhận Log Record
- **THEN** tab ghi "No traces received yet" và "listening on 127.0.0.1:4317, 127.0.0.1:4318"

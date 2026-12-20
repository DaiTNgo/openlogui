## 1. Spike: dependency và nền tảng trước khi làm tiếp

- [ ] 1.1 Trong `spikes/log-receiver/`: server nhỏ dùng `tonic` + `opentelemetry-proto` (gRPC 4317) và `axum` (HTTP 4318, protobuf và JSON, gzip) nhận logs và traces từ một SDK OTel thật (Rust hoặc Node) và in số bản ghi
- [ ] 1.2 Kiểm tra JSON do `opentelemetry-proto` (feature serde) ghi ra đúng quy tắc OTLP/JSON (id hex, enum là số, int64 là chuỗi) và bộ đọc `telemetry::otlp` đọc được; không được thì tự ghi JSON
- [ ] 1.3 Build và chạy trên Windows 11 Cloud PC; ghi lại tường lửa có hỏi không khi nghe `127.0.0.1` và khi nghe `0.0.0.0`; ghi lại trên macOS (binary không ký)
- [ ] 1.4 Kiểm tra nghe cổng dưới 1024 không cần quyền trên macOS hiện tại, và lỗi trả về trên Linux
- [ ] 1.5 Đo: bản build nặng thêm bao nhiêu; ghi 100 000 bản ghi/giây vào Receiver Cache tốn CPU và đĩa bao nhiêu
- [ ] 1.6 Ghi số đo và câu trả lời vào design.md; bỏ dấu [SL] nào đã kiểm chứng

## 2. Receiver Cache trong `log_core`

- [ ] 2.1 `log_core::receiver::cache`: thư mục `receivers/<kind>/`, khoá `receiver.lock`, `senders.json`, segment `seg-<k>.log` (+ `.otlp.jsonl`, `.arrival`) và `meta.json` theo Sender; segment mới mỗi 64 MB hoặc 1 giờ
- [ ] 2.2 Dọn theo giới hạn dung lượng và tuổi, bỏ cả segment cũ nhất; tính cả sidecar
- [ ] 2.3 Clear cả Receiver, Clear một Sender, Delete received data
- [ ] 2.4 Break "App closed A → B" ghi vào `meta.json` khi mở lại cổng
- [ ] 2.5 Hàng đợi ghi có giới hạn (64 MB); đếm bị bỏ theo Sender và lý do
- [ ] 2.6 Test (`crates/log_core/tests/receiver_cache.rs`): ghi rồi đọc qua Line Index; dọn theo tuổi; khoá chặn instance thứ hai; Break sau restart

## 3. Syslog trong `log_core`

- [ ] 3.1 `receiver::syslog::frame`: tách khung TCP theo từng khung (octet-counting / LF, CR LF, NUL)
- [ ] 3.2 `receiver::syslog::parse`: RFC 5424, RFC 3164, không có PRI → PRI 13; BOM; cắt 64 KiB
- [ ] 3.3 Thời gian: 5424 đổi theo offset sang giờ máy này; 3164 đoán năm gần giờ nhận và dùng múi giờ cài đặt; rỗng hay lỗi → Arrival Time
- [ ] 3.4 Dòng ghi và Log Format dựng sẵn "Syslog (received)"; LEVEL từ severity; MSG nhiều dòng thành Continuation Line thụt hai dấu cách
- [ ] 3.5 Test (`crates/log_core/tests/syslog_receiver.rs`): ví dụ của RFC 5424 §6.5; 3164 với ngày một chữ số; qua năm; khung trộn; không PRI

## 4. OTLP trong `log_core`

- [ ] 4.1 `receiver::otlp::rows`: đổi `ExportLogsServiceRequest` và `ExportTraceServiceRequest` thành dòng đọc được và dòng sidecar (một bản ghi một dòng, kèm resource và scope)
- [ ] 4.2 Giờ, LEVEL, body, attribute `key=value` theo spec `otlp-receiver`; body nhiều dòng
- [ ] 4.3 Kiểm tra bản ghi (id sai độ dài, thiếu trường) → bỏ và đếm cho partial success
- [ ] 4.4 Log Format dựng sẵn "OTLP (received)"
- [ ] 4.5 `telemetry::otlp`: đọc sidecar của Receiver Cache, `Src` là Parent Line tương ứng của file `.log`
- [ ] 4.6 Test (`crates/log_core/tests/otlp_receiver.rs`): logs và traces thành dòng; sidecar đọc ra cùng span; body nhiều dòng có giờ không làm lệch dòng ↔ sidecar

## 5. Listener trong `log_nsh`

- [ ] 5.1 Chạy listener trên runtime tokio có sẵn; mỗi Receiver một task, bật/tắt/đổi cổng áp ngay
- [ ] 5.2 OTLP gRPC (`tonic`): Logs, Trace, Metrics service; gzip; giới hạn 64 MiB; `UNAVAILABLE` + `RetryInfo` khi bận
- [ ] 5.3 OTLP HTTP (`axum`): `/v1/logs`, `/v1/traces`, `/v1/metrics`; protobuf và JSON; gzip; 400/413/415/503; từ chối `Origin` trừ Allowed browser origins, preflight CORS
- [ ] 5.4 Metrics: partial success với `rejected_data_points` và đếm
- [ ] 5.5 Syslog UDP, TCP (tối đa 256 kết nối, ngừng đọc khi bận), TLS (`tokio-rustls`, client certificate tuỳ chọn)
- [ ] 5.6 Bind `127.0.0.1` và `::1`, hoặc mọi interface khi bật; cổng bận và thiếu quyền thành trạng thái từng cổng
- [ ] 5.7 Test tích hợp (`crates/log_nsh/tests/receiver.rs`): gửi HTTP JSON, HTTP protobuf gzip, gRPC; partial success; 403 khi có `Origin`; UDP và TCP syslog; cổng bận

## 6. Log Space và UI

- [ ] 6.1 Log Space của Receiver: tạo khi bật lần đầu, tạo lại khi bật sau khi bị xoá; Sender mới thành Source File; Row Order Received
- [ ] 6.2 Nguồn Receiver trong "Add source…" và Sources (trạng thái nghe, số bị bỏ); đọc bù từ cache khi chọn lại tab
- [ ] 6.3 Clear hỏi một lần; "Clear sender" trong menu Source File
- [ ] 6.4 Trạng thái trống: cách trỏ bên gửi tới, "Receives only while the app is open"; tab Traces "No traces received yet"
- [ ] 6.5 Open picker: "Receive OpenTelemetry…", "Receive syslog…" trong phần This Computer
- [ ] 6.6 Settings › Receivers theo spec `settings`; hộp hỏi khi bật "Listen on all interfaces"
- [ ] 6.7 Status bar: báo cổng không mở được một lần; dấu "Receiving from the network"

## 7. Agent

- [ ] 7.1 `get_state` có `receivers`
- [ ] 7.2 Mọi đường đổi cài đặt qua MCP (Settings, Command có đối số) từ chối cài đặt của Receiver với "only the user can change Receivers"; test

## 8. Tài liệu

- [ ] 8.1 `CONTEXT.md`: thêm Receiver, Sender, Receiver Cache; This Computer và Live Log Space nhắc Receiver; Arrival Time áp cho dòng nhận không có giờ
- [ ] 8.2 ADR-0041 từ bản nháp thành accepted sau khi người dùng trả lời câu hỏi mở trong design.md
- [ ] 8.3 Ghi chú lúc archive: change `reader-plugins` cũng sửa requirement "Các trang của Settings" (thêm Plugins); gộp hai thay đổi

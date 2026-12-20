## ADDED Requirements

### Requirement: Nhận OTLP qua gRPC và HTTP
OTLP Receiver đang bật SHALL nhận OTLP/gRPC ở cổng 4317 (`LogsService`, `TraceService`, `MetricsService`) và OTLP/HTTP ở cổng 4318 (`/v1/logs`, `/v1/traces`, `/v1/metrics`), hai cổng chỉnh được. OTLP/HTTP SHALL nhận cả `application/x-protobuf` và `application/json` trên cùng cổng, và SHALL trả lời bằng cùng Content-Type với request. Content-Type khác SHALL nhận mã 415. Receiver SHALL nhận nội dung không nén và nén gzip.

#### Scenario: HTTP JSON
- **WHEN** một chương trình gửi `POST /v1/logs` tới `localhost:4318` với `Content-Type: application/json` và một Log Record của service `cart`
- **THEN** Receiver trả HTTP 200 với `Content-Type: application/json`, và bản ghi hiện trong file `cart` của "OTLP · This Mac"

#### Scenario: gRPC có gzip
- **WHEN** một SDK gửi trace tới `localhost:4317` qua gRPC có nén gzip
- **THEN** các span hiện trong "OTLP · This Mac" và trong tab Traces

### Requirement: Partial success và lỗi theo spec OTLP
Bản ghi không đọc được trong một request đọc được SHALL bị bỏ và đếm; Receiver SHALL trả thành công với `partial_success` có số bị từ chối (`rejected_log_records` hoặc `rejected_spans`) và `error_message` tiếng Anh. Request không giải mã được SHALL nhận HTTP 400 hoặc gRPC `INVALID_ARGUMENT`. Request lớn hơn 64 MiB sau giải nén SHALL nhận HTTP 413 hoặc gRPC `RESOURCE_EXHAUSTED`. Khi hàng đợi ghi đầy, Receiver SHALL trả HTTP 503 với `Retry-After: 1` hoặc gRPC `UNAVAILABLE` với `RetryInfo` 1 giây.

#### Scenario: Một span có id sai
- **WHEN** một request có 10 span, một span có `spanId` dài 3 byte
- **THEN** Receiver trả 200 với `rejected_spans` = 1, 9 span hiện trong tab Traces, và chẩn đoán đếm 1 span bị bỏ

#### Scenario: Bận
- **WHEN** hàng đợi ghi của OTLP Receiver đầy và một request HTTP tới
- **THEN** Receiver trả 503 với `Retry-After: 1` và không ghi request đó

### Requirement: Metrics bị từ chối có báo
Receiver SHALL nhận request metrics và SHALL trả thành công với `partial_success.rejected_data_points` bằng số điểm dữ liệu và `error_message` "metrics are not shown by this app". Metrics SHALL NOT được ghi vào Receiver Cache. Settings › Receivers SHALL đếm số điểm metrics bị từ chối.

#### Scenario: SDK gửi cả metrics
- **WHEN** một SDK gửi logs, traces và metrics tới 4318
- **THEN** logs và traces hiện, metrics không hiện, và Settings › Receivers ghi số điểm metrics bị từ chối

### Requirement: Sender theo service.name
Mỗi bản ghi SHALL thuộc Sender có tên là resource attribute `service.name` của nó; không có thì là `unknown_service`. Bản ghi của các instance khác nhau của cùng một service SHALL vào cùng một Sender.

#### Scenario: Service chạy lại
- **WHEN** service `cart` chạy lại với `service.instance.id` mới và gửi tiếp
- **THEN** bản ghi mới vào cùng file `cart`, không có file mới

### Requirement: Một bản ghi một hàng có cột
Mỗi Log Record và mỗi Span nhận được SHALL là đúng một Parent Line của file Sender, đọc bằng Log Format dựng sẵn "OTLP (received)" với các cột TIMESTAMP, LEVEL, KIND (`log` hoặc `span`), SCOPE, TRACE (trace id/span id) và MESSAGE. TIMESTAMP của Log Record SHALL là `timeUnixNano`, không có thì `observedTimeUnixNano`, không có nữa thì giờ nhận được dưới dạng Arrival Time; TIMESTAMP của Span SHALL là giờ bắt đầu. Giờ SHALL được ghi theo giờ máy này. LEVEL SHALL lấy từ `severityNumber` (1–4 TRACE, 5–8 DEBUG, 9–12 INFO, 13–16 WARN, 17–20 ERROR, 21–24 FATAL), số 0 thì lấy `severityText`; LEVEL của Span SHALL là ERROR khi status là ERROR và để trống khi khác. MESSAGE của Log Record SHALL là body (kiểu khác chuỗi ghi thành JSON gọn) rồi các attribute dạng `key=value`; MESSAGE của Span SHALL là tên, thời lượng, status rồi các attribute. Body nhiều dòng SHALL thành Continuation Line và SHALL NOT bị cắt.

#### Scenario: Log Record lỗi
- **WHEN** `cart` gửi Log Record `severityNumber` 17, body "payment failed", attribute `order.id`="A12"
- **THEN** hàng có LEVEL ERROR, KIND `log`, MESSAGE "payment failed order.id=A12", và Filter `order.id` = A12 tìm ra nó

#### Scenario: Không có giờ
- **WHEN** một Log Record không có `timeUnixNano` lẫn `observedTimeUnixNano`
- **THEN** TIMESTAMP là giờ nhận, hiện nghiêng và mờ như Arrival Time

### Requirement: Bản ghi nhận được vào Telemetry Model
Span và Log Record nhận được SHALL vào Telemetry Model của Log Space qua bộ đọc OTLP dựng sẵn, với dòng của bản ghi là Parent Line của nó trong file Sender. Chọn span trong tab Traces SHALL đưa Main View tới hàng của span; chọn hàng SHALL chọn span đó. Chi tiết span SHALL hiện attributes, events và resource của nó như span đọc từ file OTLP JSON Lines.

#### Scenario: Waterfall từ dữ liệu nhận
- **WHEN** `cart` và `checkout` gửi các span cùng một trace id
- **THEN** tab Traces có trace đó với span của cả hai service trên một waterfall, và chọn span của `checkout` đưa Main View tới hàng của nó trong file `checkout`

# telemetry-mapping Specification

## Purpose
Đọc dòng log thành bản ghi OpenTelemetry: Telemetry Mapping khai báo gắn với Log Format, bộ đọc OTLP dựng sẵn, và Assembler dựng trace từ các bản ghi.
## Requirements
### Requirement: Field bắt buộc và field thiếu
Span SHALL cần trace id, span id, name, và start hoặc end. Log Record SHALL chỉ cần time: body là tùy chọn, như trong mô hình dữ liệu log của OpenTelemetry. Bản ghi từ bất kỳ bộ đọc nào (OTLP JSON Lines hay Reader Plugin) thiếu field bắt buộc SHALL bị bỏ và đếm vào chẩn đoán. Field không bắt buộc bị thiếu SHALL lấy giá trị mặc định: không có parent (root), kind INTERNAL, status UNSET, service name "unknown", không có attribute.

#### Scenario: Span thiếu span id
- **WHEN** một Reader Plugin trả về một Span có span id rỗng từ dòng 7
- **THEN** không có Span nào từ dòng đó, và chẩn đoán đếm thêm một lỗi "span id: thiếu" kèm dòng 7

#### Scenario: Span không ghi kind
- **WHEN** một Reader Plugin trả về một Span không ghi kind và không ghi service
- **THEN** Span có kind INTERNAL và service name "unknown"

#### Scenario: Log không có body
- **WHEN** một Log Record OTLP có time, `eventName` và attributes nhưng không có `body`
- **THEN** Telemetry Model có Log Record đó với body rỗng và event name đó, và chẩn đoán không đếm gì thêm

#### Scenario: Log không có time
- **WHEN** một Log Record OTLP không có cả `timeUnixNano` lẫn `observedTimeUnixNano`
- **THEN** không có Log Record nào, và chẩn đoán đếm thêm một lỗi "time: thiếu"

### Requirement: Bộ đọc OTLP JSON Lines dựng sẵn
App SHALL đọc được file OTLP JSON Lines (mỗi dòng có một khoá gốc `resourceSpans`, `resourceLogs` hoặc `resourceMetrics`, theo đặc tả OTLP/JSON) mà không cần mapping người dùng viết. Một dòng SHALL sinh ra mọi Span và Log Record bên trong nó, giữ nguyên resource attributes, scope, events và links. Bộ đọc SHALL được dùng khi Log Format của file chỉ định OTLP JSON Lines (kể cả Log Format dựng sẵn "OTLP JSON Lines"), hoặc khi Log Format của file không chỉ định bộ đọc nào và dòng không rỗng đầu tiên của file bắt đầu bằng `{"resourceSpans"`, `{"resourceLogs"` hay `{"resourceMetrics"`. Khi Log Format của file chỉ định một Reader Plugin, plugin đó SHALL đọc file, dù dòng đầu là OTLP. Dòng `resourceMetrics` SHALL được bỏ qua trong change này và SHALL NOT bị đếm là lỗi. Bộ đọc SHALL chấp nhận id base64 (đổi sang hex), `parentSpanId` toàn số 0 (coi là rỗng) và số nguyên 64-bit ghi dạng number thay vì chuỗi; mỗi lần gặp những trường hợp này SHALL được ghi vào chẩn đoán ở dạng cảnh báo.

Bộ đọc SHALL giữ trong bản ghi đầy đủ: `droppedAttributesCount`, `droppedEventsCount`, `droppedLinksCount` của span; `droppedAttributesCount` của event, link và log (số hoặc chuỗi); tên, version và attributes của scope; event name của log (`eventName`, nếu không có thì attribute `event.name` đã bỏ dùng); và `observedTimeUnixNano` của log, riêng với time. `traceState`, `flags` và `schemaUrl` SHALL NOT được đọc.

#### Scenario: Dữ liệu bị SDK bỏ bớt
- **WHEN** một span OTLP có `droppedAttributesCount` là `3` và `droppedEventsCount` là `"2"`
- **THEN** Span ghi 3 attribute và 2 event bị bỏ

#### Scenario: File OTLP không cần chọn format
- **WHEN** người dùng mở `telemetry.jsonl` có dòng đầu `{"resourceSpans":[…]}` chứa ba span
- **THEN** Telemetry Model có ba Span đó, mỗi Span ghi Source File và số dòng là dòng 1

#### Scenario: Id base64
- **WHEN** một span OTLP có `traceId` là `W47/95gDgQPSabYzgT/GDA==`
- **THEN** trace id của Span là `5b8eff…` ở dạng hex, và chẩn đoán có một cảnh báo "trace id dạng base64"

#### Scenario: Plugin của Log Format thắng dòng đầu OTLP
- **WHEN** file `mixed.jsonl` có dòng đầu `{"resourceSpans":[…]}` và Log Format của nó chỉ định Reader Plugin `json-trace`
- **THEN** `json-trace` đọc file đó, không phải bộ đọc OTLP

### Requirement: Mỗi bản ghi của dòng OTLP là một hàng
Khi một dòng OTLP JSON có từ hai bản ghi trở lên (Log Record, span hoặc metric), mỗi bản ghi SHALL là một hàng riêng, theo thứ tự trong dòng. Chữ của hàng SHALL là đúng đoạn JSON của bản ghi như dòng ghi, không có phần đầu của dòng (resource, scope) hay bản ghi khác. Các hàng của một dòng SHALL có chung số dòng trong file. Scope SHALL xét từng bản ghi; dòng chỉ được tính là bị bỏ khi mọi bản ghi của nó bị bỏ. Hàng của bản ghi SHALL NOT là Continuation Line; không có time thì SHALL lấy time mới nhất phía trên.

Điều này SHALL áp dụng cho mọi dòng đọc bằng Auto-detect, kể cả khi file có Log Format mà template không khớp dòng đó (file `*.jsonl` mở bằng "JSON Lines"), và cho Log Format dựng sẵn "OTLP JSON Lines" chưa bị sửa template. Dòng khớp template của Log Format, và file có Reader Plugin, SHALL NOT bị tách. Dòng có một bản ghi, dòng không có bản ghi nào và dòng không phải JSON trọn vẹn SHALL vẫn là một hàng là cả dòng.

#### Scenario: Một dòng nhiều Log Record
- **WHEN** dòng 1 là `resourceLogs` có một bản ghi INFO lúc 10:00:01 và một bản ghi ERROR lúc 10:00:02
- **THEN** có hai hàng cùng số dòng 1: hàng đầu INFO lúc 10:00:01, hàng sau ERROR lúc 10:00:02, mỗi hàng có MESSAGE là `body` của chính nó

#### Scenario: Scope bỏ một bản ghi
- **WHEN** Scope ẩn bản ghi giữa trong ba bản ghi của một dòng
- **THEN** còn hai hàng của dòng đó, và không có dòng nào được tính là bị bỏ

#### Scenario: File đang được ghi tiếp
- **WHEN** một file OTLP đang theo dõi có dòng nhiều bản ghi mà vượt Live Window
- **THEN** các dòng cũ nhất đi trọn cả dòng, không để lại hàng lẻ của một dòng; dòng mới nhất luôn được giữ, dù nó có nhiều bản ghi hơn Live Window

#### Scenario: Scope với file đang được ghi tiếp
- **WHEN** Scope ẩn INFO và một dòng mới có bản ghi INFO lẫn ERROR
- **THEN** chỉ bản ghi ERROR thành hàng, và vẫn vậy sau Load more, sau khi Live Window bỏ dòng cũ và sau Resume

Chữ của hàng không có resource và scope, nhưng Search SHALL đọc cả hai cùng với bản ghi (xem `log-search`).

### Requirement: Hàng OTLP có time, level và nội dung của bản ghi
Hàng của một bản ghi, và hàng của dòng OTLP có một bản ghi, SHALL có time, level và MESSAGE của bản ghi, để Main View, Filter, Time Range và Patterns dùng được. Time SHALL là `timeUnixNano` của Log Record (không có hoặc bằng 0 thì `observedTimeUnixNano`), `startTimeUnixNano` của span, `timeUnixNano` sớm nhất trong các điểm đo của metric; đọc theo UTC. Level SHALL là `severityText` của Log Record, để trống thì tên của `severityNumber` (1–4 TRACE, 5–8 DEBUG, 9–12 INFO, 13–16 WARN, 17–20 ERROR, 21–24 FATAL). Span và metric SHALL NOT có level. Ô TIMESTAMP SHALL hiện ngày giờ theo UTC đến mili giây (`2025-12-16 15:46:40.380Z`) thay cho số nano giây; Go to Time đọc được giờ đó, còn chữ gốc SHALL giữ nguyên số.

MESSAGE (và Pattern của hàng) SHALL là `body` của Log Record, đúng như dòng ghi; `body` trống thì `eventName`; với span và metric là tên. Khi bản ghi không có nội dung, MESSAGE SHALL là cả hàng.

#### Scenario: Chỉ có severityNumber
- **WHEN** một Log Record có `severityNumber` là 13 và không có `severityText`
- **THEN** level của hàng là WARN

### Requirement: Ghép phần bắt đầu và kết thúc của span
Span Start và Span End có cùng trace id và span id SHALL được ghép thành một Span, bất kể dòng nào đứng trước. Các field gán ở cả hai phần SHALL lấy giá trị của Span End; attributes của hai phần SHALL được gộp. Span Start chưa có Span End SHALL hiện là span đang mở, với end tạm bằng thời điểm của dòng mới nhất trong Log Space. Span End không có Span Start SHALL hiện là span có end mà không có start, và SHALL được đếm vào chẩn đoán.

#### Scenario: End đứng trước start
- **WHEN** dòng 10 là Span End của span `eee1…` và dòng 40 là Span Start của span đó
- **THEN** có đúng một Span `eee1…`, start lấy từ dòng 40 và end lấy từ dòng 10

#### Scenario: Span chưa kết thúc trên Live Log Space
- **WHEN** Live Log Space nhận Span Start của span `a1…` mà chưa có Span End
- **THEN** span `a1…` hiện là đang mở; khi dòng Span End tới, span được cập nhật với end thật

### Requirement: Dựng trace và cây span
Mọi Span có cùng trace id SHALL thuộc một Trace. Trong Trace, cây span SHALL dựng theo parent span id. Span không có parent là root. Trace không có root SHALL có một root ảo tên "(thiếu span gốc)" bao từ start sớm nhất tới end muộn nhất của trace. Span có parent không có trong trace SHALL được gom dưới nhóm "Span không tìm thấy cha" ở cuối cây. Span con có start sớm hơn start của span cha SHALL được đánh dấu lệch đồng hồ. Thứ tự dòng trong file SHALL NOT ảnh hưởng tới kết quả.

#### Scenario: Thiếu root
- **WHEN** trace `5b8e…` có hai span, cả hai có parent `ffff…` không có trong file
- **THEN** trace có root ảo "(thiếu span gốc)", và hai span nằm trong nhóm "Span không tìm thấy cha"

#### Scenario: Lệch đồng hồ
- **WHEN** span cha bắt đầu lúc `10:00:00.100` và span con bắt đầu lúc `10:00:00.050`
- **THEN** span con có dấu lệch đồng hồ

### Requirement: Gắn Log Record vào span
Log Record có trace id và span id trùng với một Span SHALL được gắn vào Span đó. Log Record chỉ có trace id SHALL được gắn vào Trace đó. Việc gắn SHALL áp dụng cho Log Record từ mọi Source File trong cùng Log Space, kể cả file có Log Format khác với file sinh ra Span.

#### Scenario: Log từ file khác
- **WHEN** Log Space gồm `spans.log` (Span `eee1…`) và `app.log` (Log Record có span id `eee1…`)
- **THEN** Span `eee1…` có Log Record đó trong danh sách log của nó

### Requirement: Chẩn đoán mapping
Mỗi Log Space SHALL có một bảng chẩn đoán telemetry: số bản ghi bị bỏ và số cảnh báo, gom theo bộ đọc, field và lý do. Chẩn đoán SHALL gồm cả những gì bộ đọc tự báo (Reader Plugin trả về field, lý do và dòng) và những gì Assembler thấy. Mỗi nhóm SHALL ghi số lượng, tên và version của plugin khi bộ đọc là Reader Plugin, và Source File cùng số dòng của lần gặp đầu tiên. Bảng SHALL cập nhật khi có thêm dòng mới.

#### Scenario: Nhiều lỗi cùng lý do
- **WHEN** plugin `logcat-otel 0.1.0` báo 120 lần "trace id: không phải hex/uuid/base64"
- **THEN** chẩn đoán có một nhóm "logcat-otel 0.1.0 · trace id: không phải hex/uuid/base64 · 120 dòng" với dòng đầu tiên gặp lỗi


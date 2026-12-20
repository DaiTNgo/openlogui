## Context

App lấy log theo hai đường (ADR-0018): mở file có sẵn (Static Log Space) hoặc theo dõi một nơi (Live Log Space: Remote File, Remote Command, Logcat, Serial, Telnet, Browser Console, Local Live File). Không đường nào để người khác đẩy log tới. Người dùng quyết (2026-12-19) làm receiver như otel-desktop-viewer: bật là thấy log và trace ngay, không phải chọn file, làm cả OTLP lẫn syslog, không dùng DuckDB.

Hiện trạng liên quan:
- **Bộ đọc OTLP JSON Lines dựng sẵn** (`log_core::telemetry::otlp`): một dòng là một request OTLP JSON (`resourceSpans`/`resourceLogs`); metrics bị bỏ qua. Log Format dựng sẵn "OTLP JSON Lines" (`builtin-otlp-json`) có template `%{GREEDY:message}`, nên mỗi request hiện là một hàng JSON thô.
- **Telemetry Model, Assembler, nhóm OpenTelemetry** (ADR-0035, ADR-0037): đọc bản ghi từ dòng, mỗi bản ghi nhớ dòng của nó (`Src`), chọn span thì đọc lại dòng.
- **Line Index, Index Cache, Remote Cache** (`remote/cache.rs`): dòng nằm trên đĩa theo segment, đọc qua Line Index; bộ nhớ chỉ giữ offset.
- **Thời gian**: `parser/time.rs` đọc giờ "trên đồng hồ của file": hậu tố múi giờ bị bỏ, không đổi; giờ syslog không năm lấy năm giả 1972.
- **Rule 44 / ADR-0026**: tab rời đi không đọc; ngoại lệ là nguồn không có file để đọc bù (Remote Command, Browser Console).
- **ADR-0032**: app không chạy lệnh nào trên máy này. Receiver không chạy lệnh, chỉ mở cổng: không đụng ADR này.
- **MCP Server** (ADR-0023, 0025): nghe `127.0.0.1` bằng `axum`; từ chối request do trang web gửi.
- Runtime: `tokio` đã có trong `log_core` và `log_nsh`; `axum` đã có trong `log_nsh`.
- Người dùng chạy cả trên Windows 11 Cloud PC không GPU: mọi dependency phải build ở đó.

Nguồn đã kiểm chứng (đọc 2026-12-19): OTLP Specification 1.12.0 (`opentelemetry.io/docs/specs/otlp/`); RFC 5424, 5425, 5426, 6587, 3164 trên `rfc-editor.org`. Trong tài liệu này, **[KC]** là đã kiểm chứng trên nguồn đó, **[SL]** là suy luận của người viết, chưa kiểm chứng.

## Goals / Non-Goals

**Goals:**
- Bật một công tắc (hay một mục Open picker) là thấy log và trace người khác gửi, không thấy file nào.
- OTLP logs và traces vào Telemetry Model có sẵn: waterfall, chi tiết span, nhảy span ↔ dòng chạy như với file OTLP.
- Syslog RFC 5424 và RFC 3164 có cột host, app, PID, facility, severity qua Log Format.
- Dữ liệu nhận được dùng lại đường đọc có sẵn (Line Index, Filter, Search, Row Order, Highlight), không thêm kho dữ liệu thứ hai.
- Không mất dòng khi tab rời đi; giữ qua restart trong giới hạn.
- An toàn mặc định: tắt, chỉ localhost; ra mạng phải bật tay.
- Trộn được dữ liệu nhận với file trên Device trên một timeline.

**Non-Goals:**
- OTLP metrics (nhận, báo từ chối), OTLP Profiles, Zipkin, Jaeger Thrift, GELF, Loki push, Datadog.
- Syslog qua Unix domain socket, RFC 5426 qua DTLS, chuyển tiếp sang nơi khác.
- Nhận khi app tắt (dịch vụ nền, launchd/systemd/Windows service).
- Nhiều Receiver cùng giao thức (ví dụ hai OTLP Receiver ở hai cổng).
- Truy vấn kiểu SQL, dashboard, so sánh trace.
- Reader Plugin đọc dữ liệu nhận (hợp đồng nhận byte thay vì dòng vẫn để sau, như ADR-0037).

## Decisions

### 1. Receiver là gì trong domain: không phải Device, là nguồn của Live Log Space

**Receiver**: một bộ nghe app chạy trên This Computer, nhận log người khác đẩy tới. Có đúng hai: **OTLP Receiver** và **Syslog Receiver**, cấu hình ở Settings › Receivers, mỗi cái một công tắc.

- Không phải **Device**: Device là "cách app đi tới một máy" (địa chỉ, cách đăng nhập, Connect, tab, Terminal). Receiver ngược chiều: không có địa chỉ để đi tới, không đăng nhập, không Connect, không Device Shell. Gọi nó là Device sẽ làm mọi quy tắc của Device ("Agents may use this Device", Terminal Command, Clock Offset theo Device) phải có ngoại lệ.
- Không phải **Connection Type** vì cùng lý do.
- Gần với **This Computer** nhất (nó chạy ở đây), nhưng This Computer là "nơi chỉ đọc file"; Receiver là thứ mới, nằm cạnh This Computer trong Open picker.
- **Sender**: một nơi gửi tới Receiver, gom theo `service.name` (OTLP) hoặc HOSTNAME (syslog). Mỗi Sender là một Source File của Log Space. Không dùng "Stream" (đã là stdout/stderr của Remote Command) hay "Source" (đã là Sources).

Thay vì Log Space loại thứ ba "Receiver Log Space": rejected. Log Space đã là "đúng một trong Static hay Live" (CONTEXT.md); dữ liệu nhận lớn dần theo thời gian, đúng nghĩa Live (Follow, Pause, Row Order Received, New Lines Sign). Thêm loại thứ ba nhân đôi mọi quy tắc.

### 2. Một Log Space mỗi Receiver; Receiver cũng là nguồn được thêm vào Live Log Space khác

- Bật Receiver lần đầu tạo một Live Log Space của nó: "OTLP · This Mac", "Syslog · This Mac" (tên theo hệ điều hành như This Computer). Tắt Receiver không xoá Log Space; xoá Log Space không tắt Receiver (bật lại thì Log Space được tạo lại, đọc lại từ Receiver Cache).
- Mỗi Sender mới tự thêm một Source File vào Log Space (như Live Glob thêm file mới khớp). Tên file là tên Sender (`checkout`, `router-1`); Source Column và Log Name Column chạy như với nhiều file.
- **Tách theo service/host**, không một file chung: Sources tick/bỏ tick từng service, File View một service, Filter theo Source Column. Không tách theo service + instance: một service chạy lại có `service.instance.id` mới mỗi lần sẽ đẻ ra file mới mỗi lần chạy. Instance vẫn ở trong attribute của bản ghi.
- **Receiver làm nguồn ở Live Log Space khác**: "Add source…" của một Live Log Space có thêm "Receiver" (OTLP hoặc syslog, mọi Sender hoặc vài Sender đã chọn). Cách này giữ điểm mạnh của app: trace của service chạy local cạnh log SSH của server trên một timeline. Nguồn Receiver hiện trong Sources với trạng thái nghe ("listening on 127.0.0.1:4318", "port in use", "off").
- Thay vì Log Space mới mỗi Sender: rejected, otel-desktop-viewer và Aspire đều cho một danh sách chung lọc theo service; nhiều Log Space làm mất timeline chung.
- Thay vì OTLP và syslog chung một Log Space: rejected làm mặc định (hai Log Format, hai kiểu người dùng); người dùng muốn trộn thì thêm Receiver kia làm nguồn.

### 3. Receiver Cache: dòng văn bản trên đĩa, đọc lại đường sẵn có; không DuckDB

Receiver ghi mọi thứ nhận được vào **Receiver Cache** trong thư mục dữ liệu app:

```text
receivers/<otlp|syslog>/
  receiver.lock              khoá OS: một app ghi mỗi lúc
  senders.json               Sender đã thấy: tên, khoá, lần đầu/cuối, đếm
  <sender-key>/
    meta.json                segment, khoảng thời gian, Break giữa các lần chạy app
    seg-<k>.log              dòng đọc được, đọc qua Line Index với Log Format dựng sẵn
    seg-<k>.otlp.jsonl       (chỉ OTLP) bản ghi OTLP JSON, một Parent Line của .log ↔ một dòng ở đây
    seg-<k>.arrival          (bitmap) Parent Line nào có giờ là Arrival Time
```

- **Đọc qua đường có sẵn**: mỗi Sender là một file nhiều segment, đọc như Remote Cache (`remote/cache.rs`: segment, đọc qua Line Index, Index Cache). Filter, Search, roaring match set, Row Order, Highlight, Copy as one file chạy không cần sửa.
- **Ghi luôn, đọc khi cần**: Receiver ghi vào cache kể cả khi không có tab nào mở. Tab rời đi vẫn theo rule 44 (không đọc); chọn lại thì đọc bù từ cache như Local Live File, New Lines Sign lấy từ kích thước file. Vì thế Receiver không phải ngoại lệ thứ ba của ADR-0026 và không cần Watch để không mất dòng. Watch vẫn dùng được nếu người dùng muốn đếm ERROR khi không nhìn.
- **Giữ qua restart**: cache ở lại khi app tắt; mở lại app thì Log Space hiện ngay dữ liệu cũ, và một Break "App closed 18:02 → 09:15" giữa hai lần chạy (decision 9).
- **Giới hạn**: mặc định 2 GB cho mỗi Receiver và 7 ngày; quá thì bỏ cả segment cũ nhất (không ghi lại file nào), như Live Window bỏ dòng đầu. Segment dài tối đa 64 MB hoặc 1 giờ. Hai số chỉnh ở Settings › Receivers. [SL] Con số chọn theo Index Cache (1 GB) và tuổi 14 ngày của nó; chưa đo.
- **Clear**: Clear của Log Space Receiver hỏi một lần rồi xoá mọi segment của mọi Sender (không Undo được, nói rõ trong hộp hỏi); nghe vẫn tiếp. "Clear sender" trong menu của một Source File chỉ xoá Sender đó. Xoá Log Space không xoá cache; "Delete received data" ở Settings › Receivers mới xoá.
- **Ẩn với người dùng**: không hiện đường dẫn cache, không vào Recent, không mở được như file. Muốn có file thì Copy as one file (có sẵn).

**Vì sao không DuckDB** (ADR-0035, ADR-0041):
- App đã có mọi thứ một kho cột mang lại cho việc xem log: Line Index (offset, timestamp, level, cột lọc theo dòng), Index Cache trên đĩa, roaring match set cho Filter/Search, Telemetry Model giữ trường nhẹ của span trong bộ nhớ (đo ở ADR-0035: 107 MB đỉnh, 0,19 s cho một triệu span).
- DuckDB là dependency C++ lớn phải build trên mọi nền tảng, kể cả Windows Cloud PC; và nó là bản thứ hai của dữ liệu với đường đọc thứ hai: Filter, Search, Highlight, Row Order, agent `read_rows` phải viết lại cho nó hoặc không chạy trên dữ liệu nhận.
- Thứ DuckDB làm tốt hơn (SQL, gom nhóm, metrics) đều nằm ngoài phạm vi (Non-Goals).
- Thay vì giữ trong bộ nhớ như Aspire (bỏ cũ khi đầy): rejected, mất dòng khi tab rời đi hoặc phải giữ mọi thứ trong RAM, và mất hết khi tắt app.
- Thay vì ghi một file `.jsonl` OTLP thô rồi mở bằng Local Live File (cách LogViewPlus): gần đúng, nhưng một request là một hàng JSON thô (bộ đọc hiện tại), không có cột; và người dùng sẽ thấy file, đường dẫn, Recent. Receiver Cache là bản "file ẩn có định dạng của app" của cùng ý đó.

### 4. OTLP: dòng đọc được cộng sidecar OTLP JSON, một bản ghi một dòng

Mỗi **Log Record** và mỗi **Span** nhận được thành đúng một Parent Line trong `seg-<k>.log`, và đúng một dòng OTLP JSON trong `seg-<k>.otlp.jsonl` ở cùng thứ tự (dòng thứ N của sidecar là Parent Line thứ N của `.log`).

- **Dòng đọc được** (Log Format dựng sẵn "OTLP (received)", template cố định):
  - Log Record: `<giờ> <LEVEL> log <scope> <trace>/<span> <body> <attributes k=v>`
  - Span: `<giờ start> <LEVEL> span <scope> <trace>/<span> <name> (<duration> ms, <status>) <attributes k=v>`
  - `<giờ>`: `timeUnixNano`, không có thì `observedTimeUnixNano` (theo khuyến nghị data model, [KC] qua research `opentelemetry-logs-schema-and-viewer-ui.md`), không có nữa thì giờ nhận (Arrival Time). Ghi theo giờ máy này, dạng ISO có mili giây và offset (`2026-12-19T10:42:07.180+07:00`); app bỏ offset khi đọc (`parser/time.rs`), nên dòng nhận được trộn đúng với file local ghi giờ máy này.
  - LEVEL từ `severityNumber`: 1–4 TRACE, 5–8 DEBUG, 9–12 INFO, 13–16 WARN, 17–20 ERROR, 21–24 FATAL; 0 thì lấy `severityText`, không có thì để trống. Span: ERROR khi status ERROR, không thì để trống (không bịa một level).
  - Body: chuỗi giữ nguyên; kiểu khác ghi JSON gọn (như Aspire). Xuống dòng trong body thành Continuation Line thụt hai dấu cách (để dòng sau không bị đọc nhầm là có giờ riêng). Không cắt MESSAGE.
  - Attributes của bản ghi ghi thành `key=value` ở cuối, để Detected Field, Search và Filter dùng được; resource attributes không lặp (Sender đã là resource), xem trong chi tiết span.
- **Sidecar**: mỗi dòng là một `LogsData`/`TracesData` chỉ có một bản ghi kèm resource và scope của nó, đúng dạng OTLP JSON Lines mà bộ đọc dựng sẵn đã đọc ([KC] OTLP/JSON: id hex, enum là số, int64 là chuỗi). Bộ đọc OTLP đọc sidecar thay cho dòng; `Src` trỏ vào Parent Line tương ứng của `.log`, nên chọn span → nhảy tới dòng, chọn dòng → chọn span chạy như cũ, và "đọc lại khi chọn span" đọc một dòng sidecar.
- Thay vì chỉ ghi OTLP JSON (một bản ghi một dòng) và mở bằng "OTLP JSON Lines": hàng là JSON lồng sâu `resourceLogs[0].scopeLogs[0]…`, không cột nào đọc được; Detected Field JSON không với tới.
- Thay vì một dòng chứa cả văn bản và JSON (tách bằng tab): Search trúng hai lần một chữ, và cột JSON ẩn vẫn tốn chỗ trong mọi thao tác dòng.
- Thay vì một định dạng JSON phẳng của riêng app: phải viết bộ đọc telemetry thứ hai; ADR-0037 giữ OTLP JSON Lines là định dạng dựng sẵn duy nhất.
- Span hiện ở giờ start, nhưng span thường được gửi lúc kết thúc: với Row Order Received nó hiện khi nhận, có dấu Late Line; với Time nó vào đúng chỗ. [SL] Chấp nhận được; chưa thử với trace dài.

### 5. OTLP: giao thức theo spec 1.12.0

Tất cả [KC] trên OTLP Specification 1.12.0 trừ chỗ ghi [SL]:
- Cổng mặc định gRPC 4317, HTTP 4318; đường dẫn `/v1/logs`, `/v1/traces`, `/v1/metrics`. Hai cổng riêng (gRPC và HTTP chung một cổng là MAY).
- HTTP nhận `application/x-protobuf` và `application/json` trên cùng cổng (spec: SHOULD); `Content-Type` khác trả 415 [SL: mã cụ thể không có trong spec]. Trả lời cùng Content-Type với request, HTTP 200 với `Export…ServiceResponse`.
- Nén: server MUST hỗ trợ `none` và `gzip`; nhận `Content-Encoding: gzip` (HTTP) và gzip của gRPC.
- Kích thước: spec khuyến nghị server nhận tới 64 MiB (gRPC mặc định thường 4 MiB). App nhận tới 64 MiB sau giải nén; quá thì HTTP 413, gRPC `RESOURCE_EXHAUSTED` (không thử lại).
- **Partial success**: bản ghi không đọc được (id sai độ dài, thiếu trường bắt buộc) vẫn bị bỏ và đếm; trả 200 với `partial_success.rejected_log_records`/`rejected_spans` và `error_message` tiếng Anh; client MUST NOT thử lại.
- **Metrics**: nhận `/v1/metrics` và `MetricsService`, trả partial success với `rejected_data_points` bằng số điểm và `error_message` "metrics are not shown by this app". Chọn thay cho 404/UNIMPLEMENTED vì exporter mặc định của SDK gửi cả metrics, và lỗi sẽ làm SDK ghi lỗi và thử lại mãi [SL: hành vi SDK chưa thử].
- **Bận** (hàng đợi ghi đĩa đầy, decision 8): HTTP 503 kèm `Retry-After: 1`; gRPC `UNAVAILABLE` kèm `RetryInfo` 1 s. Spec: client SHOULD làm theo.
- Request không giải mã được: HTTP 400, gRPC `INVALID_ARGUMENT` (không thử lại).
- Thư viện: `tonic` cho gRPC, `prost` + `opentelemetry-proto` (kiểu sinh sẵn) cho protobuf, `axum` (đã có) cho HTTP. [SL] `opentelemetry-proto` có feature serde cho JSON với id hex; phải kiểm tra nó khớp quy tắc OTLP/JSON (task 1).

### 6. Syslog: khung, định dạng, thời gian

Tất cả [KC] trên RFC trừ chỗ ghi [SL]:
- **Giao vận**: UDP (RFC 5426: một message một datagram), TCP (RFC 6587, Historic, chỉ để tương thích), TLS (RFC 5425, cổng 6514, chỉ octet-counting). RFC 5424 nói mọi bản cài MUST hỗ trợ TLS và SHOULD hỗ trợ UDP.
- **Khung TCP**: tự nhận theo từng khung: bắt đầu bằng chữ số là octet-counting (`MSG-LEN SP SYSLOG-MSG`), bắt đầu bằng `<` là non-transparent (kết thúc bằng LF; chấp nhận cả CR LF và NUL). RFC 6587 nói bản cũ có thể đổi cách khung giữa chừng, nên nhận theo từng khung chứ không theo kết nối.
- **Định dạng**: thử RFC 5424 (`<PRI>1 TIMESTAMP HOSTNAME APP-NAME PROCID MSGID SD [MSG]`, `-` là NILVALUE, BOM UTF-8 ở đầu MSG bị bỏ) rồi RFC 3164 (`<PRI>Mmm dd hh:mm:ss HOSTNAME TAG[pid]: MSG`). Không đọc được PRI: làm như relay của RFC 3164 §4.3.3 (PRI 13 = user.notice, cả gói là MSG). PRI = facility × 8 + severity; facility 0–23, severity 0–7.
- **Kích thước**: nhận tới 64 KiB mỗi message (UDP tối đa ~65 507 byte; RFC yêu cầu tối thiểu 2048, TLS SHOULD 8192). Dài hơn thì cắt ở 64 KiB và đếm "truncated" [SL: con số chọn theo giới hạn UDP].
- **Thời gian**:
  - RFC 5424 có offset bắt buộc (`Z` hoặc `±hh:mm`), tối đa 6 số lẻ: đổi sang giờ máy này, ghi ISO có offset như OTLP.
  - RFC 3164 không có năm và múi giờ ("hh:mm:ss is the local time" của người gửi): năm là năm làm giờ đó gần giờ nhận nhất (31/12 nhận lúc 0:05 ngày 1/1 là năm trước); múi giờ lấy từ cài đặt "Time zone of senders without one" của Syslog Receiver, mặc định múi giờ máy này. Không dùng năm giả 1972 của `parser/time.rs`, vì dòng nhận phải trộn với nguồn khác.
  - TIMESTAMP là NILVALUE hoặc không đọc được: giờ nhận, đánh dấu Arrival Time (nghiêng, mờ) qua bitmap `.arrival`.
- **Dòng ghi** (Log Format dựng sẵn "Syslog (received)"): `<giờ> <LEVEL> <host> <app>[<pid>] <facility>.<severity> <msgid> <structured-data> <msg>`, giá trị rỗng là `-`. LEVEL: 0–2 (emerg, alert, crit) FATAL, 3 ERROR, 4 WARN, 5–6 INFO, 7 DEBUG; tên gốc vẫn ở cột FACILITY (`daemon.crit`, `local4.notice`). Xuống dòng trong MSG thành Continuation Line thụt hai dấu cách. Văn bản MSG giữ nguyên.
- **Sender**: HOSTNAME; NILVALUE hoặc 3164 không có host thì địa chỉ IP người gửi.
- Thay vì ghi nguyên message gốc và để Log Format đọc: không làm được vì Line Index đọc giờ "trên đồng hồ của file", bỏ offset và dùng năm 1972 cho 3164; hai người gửi khác múi giờ sẽ lệch nhau. Chuẩn hoá lúc nhận là chỗ duy nhất có giờ nhận để suy năm.

### 7. Địa chỉ nghe, TLS, bảo mật

- **Tắt theo mặc định**; bật là nghe `127.0.0.1` và `::1`. Công tắc **"Listen on all interfaces"** (mặc định tắt) nghe `0.0.0.0`/`::`; bật thì hộp hỏi nói ai trên mạng cũng gửi được và tường lửa có thể hỏi; status bar có dấu "Receiving from the network" khi đang nghe mọi interface. Giữ qua restart như mọi cài đặt.
- **Cổng mặc định**: OTLP 4317/4318 ([KC]); syslog UDP 5140, TCP 5140, TLS 6514. 514 là cổng chuẩn của UDP ([KC] RFC 5426) nhưng dưới 1024: Linux cần `CAP_NET_BIND_SERVICE` hoặc root [SL theo hiểu biết chung, Splunk/Elastic cũng cảnh báo, research]; macOS từ 10.14 cho tiến trình thường nghe cổng dưới 1024 [SL, chưa kiểm chứng]; Windows không giới hạn [SL]. 5140 là lựa chọn của Fluent Bit/Fluentd (research). Người dùng đổi được thành 514; không mở được thì báo lý do "needs administrator rights on this system" và cách khác (dùng 5140 hoặc chuyển cổng).
- **TLS** (tuỳ chọn, cho OTLP và syslog TLS): người dùng chọn file certificate và key (PEM); tuỳ chọn "Require client certificate" với file CA. RFC 5425 MUST hỗ trợ xác thực bằng certificate cả hai phía và nói bỏ xác thực "generally NOT RECOMMENDED" [KC]; app cho phép không đòi client certificate vì ca dùng chính là máy dev [SL]. Syslog TLS không bật được khi chưa có certificate. Không tự sinh certificate trong change này.
- **Trang web**: request HTTP có header `Origin` bị từ chối 403, trừ origin trong "Allowed browser origins" (mặc định rỗng); với origin được cho phép thì trả lời preflight CORS. Lý do: trang web bất kỳ trong trình duyệt của người dùng gửi được tới `localhost:4318`, và dòng nhận được đọc như dữ liệu, có thể là dữ liệu giả. Web app của chính người dùng (OTel JS trong trình duyệt) thì thêm origin của nó.
- Không có token mặc định: SDK OTLP gửi header tuỳ ý được, nhưng bắt người dùng cấu hình token làm mất "bật là thấy". [SL] Mở cho mạng thì nên có; để câu hỏi mở.
- Dữ liệu nhận được là dữ liệu không tin cậy: hiện như văn bản, không chạy gì, agent đọc nó như dòng log (ADR-0025).

### 8. Giới hạn tốc độ và áp lực ngược

- Một hàng đợi ghi đĩa cho mỗi Receiver (mặc định 64 MB chưa ghi). Đầy thì: OTLP trả bận (decision 5) để SDK tự chậm lại; syslog TCP/TLS ngừng đọc socket (TCP tự đẩy ngược về người gửi); syslog UDP bỏ datagram và đếm.
- Mọi thứ bị bỏ (UDP rơi, quá cỡ, bản ghi lỗi, metrics) được đếm theo Sender và lý do, hiện ở Sources và Settings › Receivers ("1 204 dropped: queue full"), không ẩn.
- Không giới hạn số message mỗi giây cho mỗi người gửi: hàng đợi và đĩa là giới hạn thật trên máy dev. [SL] Xem lại nếu đo thấy UI khựng.
- Số kết nối TCP/TLS cùng lúc tối đa 256; quá thì đóng kết nối mới.

### 9. Vòng đời: app tắt, cổng bận, nhiều instance

- **Receiver chỉ nhận khi app mở.** Tắt app là đóng cổng; OTLP SDK thử lại rồi bỏ, syslog UDP mất, syslog TCP tuỳ bên gửi. Trang Receivers và trạng thái trống của Log Space nói câu "Receives only while the app is open". Mở lại app thì Receiver đang bật mở lại cổng, và mỗi Sender có Break "App closed 18:02 → 09:15" (lấy từ giờ dòng cuối trước khi tắt và giờ mở lại cổng) để khoảng trống không bị đọc nhầm là "không có log".
- **Cổng bận**: Receiver không mở được cổng đó, các cổng khác của nó vẫn chạy; status bar báo một lần, Settings và Sources ghi "Port 4318 is in use by another program", có "Try again". Không tự chọn cổng khác: bên gửi đã cấu hình cổng. Một instance thứ hai của app cũng gặp cổng bận như thế, và không ghi vào Receiver Cache (khoá `receiver.lock`).
- **Đổi cổng, địa chỉ, TLS**: áp ngay; kết nối đang mở bị đóng; dữ liệu cũ giữ nguyên.

### 10. Agent (ADR-0025) đọc gì

- Log Space của Receiver là Live Log Space thường: `read_rows`, `search_rows`, Agent Tab, Filter chạy như cũ; telemetry đọc qua nhóm OpenTelemetry như file OTLP.
- `get_state` thêm `receivers`: mỗi Receiver có bật, địa chỉ, cổng, trạng thái từng cổng, số Sender, số bỏ theo lý do.
- Agent **không** bật, tắt Receiver hay đổi địa chỉ, cổng, TLS, origin, kể cả với Allow control: mở một cổng ra mạng là quyết định của người dùng, như cài Reader Plugin (ADR-0037). Clear dữ liệu nhận thì theo Allow control như Clear của mọi Live Log Space.

### 11. Tường lửa

- Nghe chỉ loopback: [SL] Windows Defender Firewall và tường lửa ứng dụng của macOS không hỏi cho loopback; chưa kiểm chứng trên Windows 11 Cloud PC (task 1).
- Nghe mọi interface: Windows hỏi lần đầu ("Windows Defender Firewall has blocked some features of this app") [SL]; macOS hỏi nếu tường lửa ứng dụng đang bật, và hỏi lại mỗi lần bản build không ký thay đổi [SL: binary nsh không ký, ADR-0018]. Hộp hỏi của "Listen on all interfaces" báo trước điều này. App không tự sửa luật tường lửa.

## Risks / Trade-offs

- [Lần đầu app mở cổng] → tắt mặc định, chỉ loopback, từ chối `Origin`, mọi interface phải bật tay và có dấu thường trực ở status bar; agent không mở được.
- [Dữ liệu nhận chiếm đĩa không ngờ] → giới hạn 2 GB và 7 ngày mỗi Receiver, hiện dung lượng đang dùng ở Settings, "Delete received data".
- [Hai bản của mỗi bản ghi OTLP (dòng đọc được và sidecar)] → đĩa gấp khoảng hai lần; đổi lại không cần bộ đọc mới và Main View có cột. Giới hạn dung lượng tính cả hai.
- [Đổi giờ sang giờ máy này làm mất offset gốc] → offset gốc của RFC 5424 mất khỏi dòng đọc được; với OTLP thì sidecar vẫn có epoch gốc. [SL] Có thể thêm offset gốc vào dòng nếu người dùng cần.
- [Khớp dòng ↔ sidecar theo thứ tự] → hỏng nếu một Parent Line bị đọc nhầm (body có dòng bắt đầu bằng giờ). Continuation Line thụt hai dấu cách để tránh; test với body nhiều dòng có giờ.
- [RFC 3164 đoán năm và múi giờ] → có thể sai khi đồng hồ người gửi lệch nhiều; cài đặt múi giờ và Clock Offset (±1 h) để sửa; giờ không đọc được thì dùng Arrival Time có dấu.
- [Span gửi lúc kết thúc, hiện ở giờ start] → Late Line trong Received; Time đúng thứ tự.
- [Dependency mới (tonic, prost, rustls)] → kiểm build Windows trước khi làm UI (task 1); `tonic` dùng chung `tokio` có sẵn.
- [Cổng dưới 1024] → mặc định 5140; báo rõ khi không có quyền.
- [Bận làm SDK bỏ dữ liệu] → OTLP SDK thử lại theo `Retry-After`/`RetryInfo`; hàng đợi 64 MB đủ cho máy dev [SL].

## Migration Plan

- Tính năng mới, tắt mặc định: người dùng cũ không thấy gì đổi cho tới khi bật.
- Không đổi `log_formats.json`: hai Log Format dựng sẵn mới, không sửa được (như "OTLP JSON Lines").
- Bỏ tính năng: tắt Receiver và "Delete received data"; Log Space còn lại đọc cache cũ cho tới khi bị xoá.

## Open Questions

1. Mở ra mạng có cần token (`Authorization: Bearer …`) ngoài TLS không, hay TLS với client certificate là đủ?
2. Receiver có tự bật lại khi mở app (giữ trạng thái bật) như design viết, hay mỗi lần mở app phải bật lại?
3. Giới hạn mặc định 2 GB / 7 ngày có hợp với người dùng không, hay giữ ngắn hơn (otel-desktop-viewer, Aspire giữ trong phiên)?
4. Có cần trộn OTLP và syslog vào một Log Space mặc định ("Received · This Mac") không?
5. Hiện trace có Log Record nhưng không có span (thường gặp khi chỉ bật logs exporter) vẫn để change riêng như ADR-0037, hay làm cùng change này?
6. Body nhiều dòng thụt hai dấu cách có chấp nhận được không, hay muốn giữ nguyên văn bản và dùng cách khác để không đọc nhầm giờ?
7. Có cần sinh certificate tự ký cho TLS trong app không?

## Why

App hiện chỉ đi lấy log (file, SSH, ADB, Serial, Telnet, Browser), chưa nhận được log người khác đẩy tới. Dev chạy service có OpenTelemetry SDK hay thiết bị mạng gửi syslog phải tự dựng Collector ghi ra file rồi mới mở được. Research (`docs/research/log-viewer-and-receiver-products.md`, `connection-type-coverage-vs-log-nsh.md`) cho thấy otel-desktop-viewer, LogViewPlus, Log4View đều có receiver; người dùng quyết 2026-12-19 làm receiver như otel-desktop-viewer: bật là thấy log và trace ngay, không thấy file nào, cả OTLP lẫn syslog, không dùng DuckDB (ADR-0041).

## What Changes

- **Receiver mới**: một bộ nghe app chạy trên This Computer, nhận log người khác đẩy tới. Có đúng hai Receiver: **OTLP Receiver** (gRPC `4317`, HTTP `4318`: logs và traces) và **Syslog Receiver** (UDP, TCP, TLS; RFC 5424 và RFC 3164). Receiver không phải Device và không phải Connection Type: Device là nơi app đi tới, Receiver là nơi người khác tới app.
- **Mỗi Receiver có một Live Log Space của nó** ("OTLP · This Mac", "Syslog · This Mac"), tạo lúc bật lần đầu. Mỗi **Sender** (một service với OTLP, một host với syslog) là một Source File của Log Space đó, nên Source Column, Log Name Column, Sources, Filter dùng như sẵn có. Receiver cũng thêm được làm nguồn của Live Log Space khác, để trộn với file trên Device trên một timeline.
- **Receiver Cache**: Receiver ghi mọi thứ nhận được vào thư mục ẩn trong thư mục dữ liệu app, dạng dòng văn bản đọc qua Line Index như file local. Giữ qua restart, có giới hạn dung lượng và tuổi, Clear xoá. Receiver ghi kể cả khi không có tab nào mở, nên tab rời đi không mất dòng (ADR-0026 giữ nguyên).
- **OTLP**: nhận logs và traces qua gRPC và HTTP (protobuf và JSON, gzip); trả partial success đúng spec; metrics nhận nhưng báo bị từ chối (ngoài phạm vi). Span và Log Record vào Telemetry Model qua bộ đọc OTLP có sẵn, nhóm OpenTelemetry (waterfall) dùng ngay.
- **Syslog**: UDP, TCP (octet-counting và xuống dòng, tự nhận), TLS (RFC 5425); RFC 5424 và 3164; host, app, PID, facility, severity, MSGID thành cột qua Log Format dựng sẵn; giờ đổi về giờ máy này, RFC 3164 lấy năm và múi giờ theo quy tắc nêu trong design.
- **An toàn mạng**: tắt theo mặc định; bật thì chỉ nghe `127.0.0.1` và `::1`; nghe mọi interface phải bật tay, có cảnh báo, có dấu ở status bar; TLS tuỳ chọn (cả client certificate); từ chối request do trang web gửi (có `Origin`) trừ origin người dùng cho phép; giới hạn kích thước và hàng đợi, quá thì báo bận đúng spec thay vì nuốt.
- **Cổng bận, cổng dưới 1024, app tắt**: cổng bận thì báo, không tự đổi cổng; cổng dưới 1024 cần quyền trên Linux nên mặc định syslog dùng 5140; app tắt thì không nhận gì và Log Space nói rõ khoảng trống bằng một Break.
- **Mở từ Open picker**: mục "Receive OpenTelemetry…" và "Receive syslog…" trong phần This Computer, một bước: bật Receiver, mở Log Space, hiện cách trỏ sender tới (`OTEL_EXPORTER_OTLP_ENDPOINT=http://localhost:4318`).
- **Settings**: trang mới **Receivers**.
- **Agent**: đọc dòng và trace của Receiver như mọi Live Log Space; xem trạng thái Receiver; **không** bật, tắt hay đổi địa chỉ, cổng, TLS của Receiver (chỉ người dùng mở cổng ra mạng).
- Không có trong change này: metrics, OTLP Profiles, Zipkin/Jaeger/GELF, syslog qua Unix socket, chuyển tiếp (forward) sang nơi khác, nhận khi app tắt (dịch vụ nền).

## Capabilities

### New Capabilities
- `log-receiver`: Receiver trong domain, bật/tắt, Log Space của Receiver, Sender, Receiver Cache (định dạng, giới hạn, giữ qua restart, Clear), địa chỉ nghe và an toàn mạng, TLS, giới hạn và báo bận, cổng bận, app tắt, Open picker, agent.
- `otlp-receiver`: nhận OTLP/gRPC và OTLP/HTTP, mã hoá, nén, partial success, lỗi và thử lại, metrics bị từ chối, Sender theo `service.name`, dòng ghi cho Log Record và Span, vào Telemetry Model.
- `syslog-receiver`: nhận syslog UDP/TCP/TLS, tách khung TCP, đọc RFC 5424 và 3164, thời gian và múi giờ, Sender theo host, cột qua Log Format dựng sẵn.

### Modified Capabilities
- `live-log-space`: thêm Receiver làm nguồn của Live Log Space (thêm requirement, không đổi requirement cũ).
- `otel-viewer`: nhóm OpenTelemetry có mặt với Log Space có OTLP Receiver.
- `settings`: thêm trang Receivers vào danh sách trang và requirement cho trang đó.
- `mcp-server`: agent đọc trạng thái Receiver, không đổi được Receiver.

## Impact

- `crates/log_core/src/receiver/` (mới): cấu hình, Receiver Cache (ghi segment, dọn theo giới hạn), syslog (khung, đọc 5424/3164, dòng ghi), OTLP (đổi request thành dòng và dòng OTLP JSON).
- `crates/log_core/src/telemetry/otlp.rs`: đọc sidecar OTLP JSON Lines của Receiver Cache (không đổi cách đọc dòng).
- `crates/log_nsh`: chạy listener trên runtime tokio có sẵn; Log Space của Receiver; Open picker; trang Settings › Receivers; status bar; MCP (`get_state` có Receiver).
- Dependency mới: `tonic` (gRPC server), `prost` và `opentelemetry-proto` (kiểu protobuf OTLP), `rustls`/`tokio-rustls` cho TLS; `axum` đã có (MCP) dùng cho OTLP/HTTP. Phải build và chạy được trên Windows 11 Cloud PC.
- Bảo mật: lần đầu app mở cổng ra ngoài. Windows Defender Firewall và tường lửa macOS có thể hỏi khi nghe mọi interface.
- Tài liệu: ADR-0041 (bản nháp); `CONTEXT.md` thêm Receiver, Sender, Receiver Cache.

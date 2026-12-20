## Why

Docker chạy ngay trên máy dev là đường đọc log phổ biến: 71,1% người trả lời Stack Overflow 2025 dùng Docker (`docs/research/log-access-paths-by-connection-type.md`, F1). Hiện app không đọc được nó. ADR-0032 cấm app chạy lệnh trên máy này, nên `docker logs -f` chỉ đến được app qua `| tee file`. Cách đó mất thời gian thật của từng dòng (Arrival Time), không biết container nào restart, và mỗi container cần một terminal riêng.

Docker Engine có một API HTTP trên socket local, như adb server có giao thức trên `127.0.0.1:5037` (ADR-0033). Đi qua API, app đọc được log của mọi container với timestamp của chính Docker, mà vẫn không chạy chương trình nào. Research cũng chỉ ra điểm khác biệt của app là số loại kết nối thiết bị trên một timeline (`log-viewer-and-receiver-products.md`, "Closest peers"). Docker là một kết nối hợp với hướng đó.

## What Changes

- **Connection Type mới: Docker.** Một Device Docker trỏ tới một Docker Endpoint, tức socket của Docker Engine: mặc định là socket local của hệ điều hành (Docker Desktop trên macOS và Windows, `dockerd` trên Linux). Người dùng tự thêm Device Docker bằng Add Device; tên gợi ý là "Docker on This Mac" và endpoint được điền sẵn. App không tự lưu Device. This Computer vẫn chỉ đọc file. App không chạy `docker`, không khởi động Docker Desktop, và chỉ gọi các endpoint đọc.
- **Mở picker là thấy container.** Phần this-computer của Open picker có thêm mục "Docker containers": container của các Device Docker đã thêm, nhóm theo Compose Project, container đang chạy lên trước. Chưa có Device Docker thì mục chỉ có "Add Docker Device…". Có thể tick nhiều container, hoặc follow cả một Compose Project; container tạo sau cũng được đọc, còn có lấy container đã dừng hay không là do người dùng tick.
- **Container Log là một nguồn của Live Log Space**, đứng cạnh Remote File, Logcat và Local Live File (ADR-0031).
- **Không merge theo thời gian với nguồn khác.** Docker ghi giờ UTC, còn app so thời gian như viết và không chỉnh múi giờ (L8). Live Log Space chỉ có Container Log thì merge theo Time được; trộn với nguồn khác thì chỉ có Received.
- **Thời gian của Docker, không phải Arrival Time.** Mỗi dòng mang timestamp Docker ghi lúc nhận dòng đó (`timestamps=1`), nên dòng `print` không có thời gian vẫn đứng đúng chỗ trên timeline.
- **stdout và stderr tách được** khi container không có TTY. Nguồn có hai ô tick stdout và stderr; Inspector ghi dòng đến từ stream nào.
- **Restart và tạo lại container.** Container restart là một Run mới: vẽ Break "restarted · exit 137" và mở Generation mới, số dòng bắt đầu lại. Dòng của lần chạy trước đọc lại được bằng Load more. Container bị xoá rồi tạo lại cùng tên (`docker compose up --force-recreate`) thì đọc tiếp dưới cùng nguồn, Break ghi "recreated". Container bị xoá hẳn thì nguồn chờ, giữ các dòng đã có.
- **Rời tab rồi quay lại thì đọc bù.** Docker còn giữ log, nên Container Log theo rule 44 như Remote File, không phải ngoại lệ luôn-đọc như Remote Command. Khi quay lại tab hoặc nối lại sau khi Docker khởi động lại, app đọc tiếp từ thời gian của dòng cuối, không lặp dòng. Có Load more như Remote File.
- **Agent.** Agent có quyền đọc thì đọc dòng như mọi nguồn khác. Kết nối và follow cần "Allow devices" và "Agents may use this Device". Không mức quyền nào cho agent start, stop hay exec vào container, vì app không gọi các endpoint đó.

Ngoài phạm vi: Docker trên máy khác qua `ssh://` hay `tcp://` (sẽ có change sau là `docker-over-ssh`; hiện dùng SSH Device với Remote Command `docker logs -f --timestamps`); Kubernetes (kubeconfig của cloud thường gọi một lệnh ngoài để lấy token); start, stop, restart, exec container; Device Shell và Terminal cho Device Docker; Open in full; Podman (API tương thích nhưng không được thử).

## Domain changes

- **Connection Type**: thêm Docker, kết nối tới một Docker Endpoint và đọc Container Log.
- **Device**: với Docker, lưu Docker Endpoint. "Docker on This Mac" là Device trỏ tới socket local, giống "Browser on This Mac".
- **Container Log** (mới): log của một container đọc qua Docker Engine API, là một nguồn của Live Log Space.
- **Compose Project** (mới): các container mang cùng nhãn project của Compose, follow được như một nguồn nhóm (giống URL Pattern của Browser Console).
- **This Computer**: không đổi. App vẫn không chạy lệnh nào trên máy này; Docker Desktop là một chương trình trên máy, app nói chuyện với nó qua socket, giống Browser.
- ADR mới `0038-docker-logs-are-read-through-the-docker-engine-api-on-a-docker-device.md`. ADR này mở rộng ADR-0032 và ADR-0033, không đảo quyết định nào.

## Capabilities

### New Capabilities
- `docker-container-log`: Device Docker và Docker Endpoint, tìm socket local, Docker containers trong Open picker, follow một container, nhiều container hay một Compose Project, dòng và thời gian, stdout/stderr, restart và tạo lại, đọc bù, logging driver không đọc được, các endpoint được phép gọi, quyền của agent.

### Modified Capabilities
- `device-connection`: "Chọn Connection Type trong tab Device" có thêm Docker; "Chọn thứ để đọc ở Device không có Device Files" có phần của Docker.

## Impact

- `crates/log_core/src/docker/` (mới): client HTTP/1.1 trên Unix socket và named pipe, thương lượng version API, danh sách container, inspect, luồng log có header 8 byte, luồng `/events`; client chỉ có các endpoint đọc.
- `crates/log_core/src/live/`: nguồn Container Log với Run, Generation, Resume By Time (dùng lại `resume.rs` của Logcat), Live Window.
- `crates/log_core/src/log_format.rs`, `parser/time.rs`: Log Format có sẵn "Docker" đọc tiền tố RFC 3339 có nano giây và múi giờ `Z`.
- `crates/log_nsh/src/device/`: `Kind::Docker`, `docker.rs` (mới, `DockerRemote`), `remote.rs`, `fake.rs`, `store.rs`.
- `crates/log_nsh/src/live/picker.rs` (Docker containers), `devices/settings.rs`, `devices/tab.rs`, `saved.rs`, MCP (`mcp/`): phân quyền như mọi Device.
- Test: log_core với một fake Docker Engine phát lại byte đã ghi; `crates/log_nsh/tests/docker.rs` với `FakeRemote`; test gắn env trên Docker thật.
- `CONTEXT.md` (**Connection Type**, **Device**, **Container Log**, **Compose Project**), `docs/adr/0038-…`.

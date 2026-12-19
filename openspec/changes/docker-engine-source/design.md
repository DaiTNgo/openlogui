## Context

Hiện trạng:

- `device::Kind` có `Ssh`, `Adb`, `Serial`, `Telnet`, `Browser`. Browser là tiền lệ gần nhất: một Device trỏ tới một chương trình trên máy này (Chrome ở `127.0.0.1:9222`), được lưu sẵn là "Browser on This Mac" từ mục "Follow a browser…" của Open picker. App không chạy lệnh nào để đọc nó, chỉ nói chuyện qua cổng.
- ADB đi qua adb server local bằng giao thức của server, và địa chỉ server là một giá trị đưa cho client (ADR-0033).
- ADR-0032: app không chạy lệnh nào trên máy này. This Computer chỉ đọc file. Output của chương trình đi qua `tee` thành Local Live File, và dòng không có thời gian thì nhận Arrival Time.
- Live Log Space theo nhiều Device trên một timeline, mỗi Device có Clock Offset chỉnh tay (ADR-0031). Row Order mặc định của Live là Received (ADR-0036).
- Rule 44 và ADR-0026: rời tab thì ngừng đọc và đọc bù khi quay lại. Remote Command và Browser Console là ngoại lệ, vì không có gì để đọc bù.
- Logcat có Resume By Time: sau khi mất kết nối, đọc tiếp từ thời gian của dòng cuối, kèm Break, không lặp dòng (`live/resume.rs`).
- Agent (ADR-0025): đọc với quyền MCP; kết nối Device cần "Allow devices" và "Agents may use this Device"; không có shell text của riêng agent.

Ràng buộc: ô chỉ hiện text của dòng đã lưu (ADR-0007); app không tự thêm chữ vào lệnh người dùng gõ (L28); app không tự chỉnh đồng hồ (L8); chạy trên macOS, Linux và Windows 11 Cloud PC; test không cần Docker thật.

### Docker Engine API: đã kiểm chứng và suy luận

Nguồn: OpenAPI v1.47 (`docs.docker.com/reference/api/engine/version/v1.47.yaml`), trang API index, CLI reference, logging, security, contexts, Docker Desktop for Mac. Đọc ngày 2026-12-19.

**Đã kiểm chứng trên tài liệu:**

- `GET /containers/json`: `all` (mặc định false), `filters` dạng JSON `map[string][]string` với các khoá `label`, `name`, `status` (`created|restarting|running|removing|paused|exited|dead`) và khác. Ví dụ trong response có `Id`, `Names`, `Image`, `State`, `Status`, `Labels`, `Created`.
- `GET /containers/{id}/logs`: `follow`, `stdout`, `stderr`, `timestamps` (boolean, mặc định false), `since`, `until` (integer, giây UNIX, mặc định 0), `tail` (chuỗi, số dòng hoặc `all`, mặc định `all`).
- Khi container không có TTY, luồng được ghép kênh: mỗi khung có header 8 byte `{STREAM_TYPE, 0, 0, 0, SIZE1..SIZE4}`; STREAM_TYPE 0 là stdin, 1 là stdout, 2 là stderr; kích thước là `uint32` big-endian. Khi có TTY, luồng là dữ liệu thô, stdout và stderr không tách.
- Logging driver mặc định là `json-file`. Driver `none` không trả gì. Spec API ghi endpoint logs chỉ chạy với `json-file` hoặc `journald`. Trang dual logging lại ghi `docker logs` chạy với mọi driver nhờ cache local, bật tự động khi driver không đọc được (trừ khi `cache-disabled`). Hai trang mâu thuẫn; spike sẽ thử.
- Socket mặc định: `unix:///var/run/docker.sock` trên Linux và macOS, `npipe:////./pipe/docker_engine` trên Windows (CLI reference). Trang `dockerd` lại ghi client Windows mặc định là `tcp://127.0.0.1:2376`. Docker Desktop for Mac dùng `~/.docker/run/docker.sock`; symlink `/var/run/docker.sock` là tuỳ chọn trong Advanced settings.
- `DOCKER_HOST` chọn socket; `DOCKER_CONTEXT` thắng `DOCKER_HOST` và context đang dùng. Context được lưu trong file `meta.json` dưới `~/.docker/contexts/`. `DOCKER_HOST=ssh://…` chuyển request tới `/var/run/docker.sock` trên máy SSH.
- Bảo mật: daemon chạy với quyền root (trừ Rootless mode); có khoá TLS hay socket là có quyền root trên máy chạy daemon. Không có chế độ chỉ đọc sẵn có; chỉ có authorization plugin.
- `GET /events` trả luồng sự kiện có `Type`, `Action`, `Actor` (`ID`, `Attributes`), `time`, `timeNano`; lọc được theo `type=container`. `GET /containers/{id}/json` có `RestartCount` và `State` gồm `StartedAt`, `FinishedAt`, `ExitCode`, `Running`, `Restarting`.
- Version: URL có tiền tố `/v1.xx/`; version không hỗ trợ thì trả HTTP 400. Docker 29.10 hỗ trợ API tối đa 1.57, tối thiểu 1.40. Docker 29.0–29.2 tối thiểu 1.44. Docker 27.x và 28.x tối thiểu 1.24. `/_ping` trả header `Api-Version`.

**Chưa kiểm chứng, là suy luận, cần spike (task 1):**

- Dạng của tiền tố khi `timestamps=1`. Tài liệu chỉ ghi "Add timestamps to every log line". Dự đoán là RFC 3339 có nano giây và `Z`, rồi một dấu cách.
- `since` có nhận phần lẻ của giây không. Spec ghi kiểu integer.
- Luồng `follow=1` có tự đóng khi container dừng không.
- Tên action của sự kiện container (`start`, `die`, `restart`, `destroy`) và attribute `exitCode`.
- Nhãn Compose `com.docker.compose.project` và `com.docker.compose.service`. Không có trên các trang đã đọc.
- Đường dẫn chính xác của metadata context (`~/.docker/contexts/meta/<hash>/meta.json`) và khoá `currentContext` trong `~/.docker/config.json`.
- Một dòng dài có bị Docker cắt thành nhiều khung không (json-file cắt dòng ở 16 KiB theo hiểu biết chung, chưa thấy trên trang đọc).

## Goals / Non-Goals

**Goals:**
- Từ một container đang chạy trên máy dev tới log của nó trong một Live Log Space chỉ bằng một bước, trên macOS, Linux và Windows, mà không chạy `docker`.
- Mỗi dòng có thời gian thật của Docker, nên ghép được với log server và Logcat trên một timeline.
- Restart, tạo lại container, Docker Desktop khởi động lại, rời tab rồi quay lại: không mất dòng Docker còn giữ, không lặp dòng.
- Client chỉ có các endpoint đọc, và test kiểm điều đó.
- Test được bằng `FakeRemote` (UI) và một fake Docker Engine phát lại byte đã ghi (giao thức).

**Non-Goals:**
- Docker trên máy khác qua `ssh://` hay `tcp://` + TLS (change sau `docker-over-ssh`, quyết định 9).
- Kubernetes (quyết định 10).
- Start, stop, restart, exec, xoá container; Device Shell; Terminal; Terminal Commands cho Device Docker.
- Load more và Open in full cho log cũ hơn Live Window.
- Podman và các engine tương thích khác. Có thể chạy được, nhưng không được thử và không được hứa.
- Đọc biến môi trường, mount hay cấu hình của container.

## Decisions

### 1. Docker là một Connection Type của Device, không phải nguồn của This Computer

Device Docker có một **Docker Endpoint** (`unix://…` hoặc `npipe://…`). Mục "Docker containers" trong phần this-computer của Open picker dùng lại hoặc lưu Device "Docker on This Mac" (đổi tên theo hệ điều hành), như "Follow a browser…" làm với "Browser on This Mac".

Lý do:
- This Computer theo ADR-0032 là nơi chỉ đọc file, không có Settings, tab hay Connection Type. Docker cần cả ba: endpoint chỉnh được, trạng thái kết nối, Clock Offset trong Sources, và ô "Agents may use this Device".
- Browser và ADB đã cho thấy một Device có thể là một chương trình trên máy này, được nói chuyện qua socket hay cổng.
- Quyết định 9 sau này chỉ cần thêm một kiểu endpoint (tunnel qua SSH Device), không phải tạo thêm khái niệm.

Đã cân nhắc:
- **Nguồn của This Computer**: gọn hơn trong picker, nhưng phải thêm Settings và trạng thái kết nối cho This Computer, đi ngược ADR-0032.
- **Mẫu Remote Command trên SSH Device tới `localhost`**: buộc người dùng chạy sshd trên máy mình; trên Windows và macOS gần như không ai làm.

### 2. Tìm Docker Endpoint local: nhập một lần, không theo dõi

Khi lưu "Docker on This Mac", app chọn endpoint theo thứ tự sau, rồi lưu thành giá trị cố định của Device (giống L16 với `~/.ssh/config`):

1. Context đang dùng trong `~/.docker/config.json` (`currentContext`), đọc endpoint từ `meta.json` của nó, nếu là `unix://` hay `npipe://`.
2. `DOCKER_HOST` trong môi trường của app, nếu là `unix://` hay `npipe://`. App mở từ Finder thường không có biến này.
3. Mặc định theo hệ điều hành. macOS: `~/.docker/run/docker.sock`, rồi `/var/run/docker.sock`. Linux: `/var/run/docker.sock`, rồi `$XDG_RUNTIME_DIR/docker.sock` (rootless). Windows: `npipe:////./pipe/docker_engine`.

Endpoint `ssh://` hay `tcp://` thì bỏ qua và Settings ghi rõ là chưa hỗ trợ. Settings có nút "Find again" để chạy lại thứ tự trên. Đã cân nhắc đọc context mỗi lần kết nối: bị loại, vì đổi context ở terminal sẽ âm thầm đổi app sang daemon khác.

### 3. Client HTTP tối giản, chỉ có endpoint đọc

`log_core/src/docker/` có client HTTP/1.1 trên Unix socket (macOS, Linux) và named pipe (Windows). Client chỉ có các hàm `ping`, `version`, `list_containers`, `inspect_container`, `logs`, `events`, tất cả là `GET`. Không có hàm nào gửi `POST`, `PUT` hay `DELETE`; một test duyệt mọi request mà client tạo ra (fake engine ghi lại) và fail nếu có method khác `GET`. Phần `Config.Env` và `Mounts` của inspect không được giữ lại: client chỉ giải mã tên, id, nhãn, trạng thái, `RestartCount`, `StartedAt`, `ExitCode`, `Config.Tty` và `HostConfig.LogConfig.Type`.

Version: gọi `/_ping`, đọc `Api-Version`, dùng `min(Api-Version, 1.47)` làm tiền tố đường dẫn. Dưới 1.24 thì báo "Docker Engine is too old (API 1.xx)". Các endpoint dùng ở đây đã có từ trước 1.24 (suy luận; spike xác nhận trên Docker Desktop hiện tại và Docker 27).

Đã cân nhắc crate `bollard`: đầy đủ và async, nhưng kéo theo mọi endpoint ghi, và quyết định "chỉ đọc" khi đó chỉ còn là quy ước. Có thể dùng lại nếu spike thấy client tự viết vượt khoảng 600 dòng. Khi đó bọc nó trong một kiểu chỉ có các hàm trên.

### 4. Picker: Docker containers, Compose Project, nhiều container

Mục "Docker containers" trong phần this-computer của Open picker liệt kê `GET /containers/json?all=1`, cập nhật trực tiếp theo `/events` (không poll):
- Nhóm theo nhãn Compose Project, container không có nhãn đứng riêng ở cuối. Trong mỗi nhóm, container đang chạy lên trước; container đã dừng hiện mờ kèm "exited 2 min ago" nhưng vẫn follow được (đọc log đã có, chờ nó chạy lại).
- Mỗi dòng có tên, image, trạng thái và ô tick. "Follow logs" follow các container đã tick vào một Live Log Space chọn như chọn file.
- Dòng tiêu đề của một Compose Project có "Follow project". Nó tạo một nguồn nhóm: mọi container mang nhãn đó, kể cả container tạo sau, mỗi container là một Source File `shop › api-1`. Đây là cách URL Pattern của Browser Console đang làm.
- Docker không chạy hay không tìm thấy socket: mục ghi một câu "Docker is not running" hoặc "No Docker found · Settings…", không có nút khởi động Docker Desktop (app không chạy chương trình).

### 5. Một Container Log được nhận biết bằng tên, không bằng id

Nguồn lưu tên container (và nhãn project/service nếu có). `docker compose up --force-recreate` tạo container mới cùng tên với id mới, nên nguồn đọc tiếp dưới cùng tên, có Break "recreated". Container bị xoá mà chưa có container cùng tên thì nguồn ở trạng thái chờ ("waiting for api-1"), giữ các dòng đã có (như L11), và tự đọc khi container xuất hiện. Đã cân nhắc theo id: chính xác hơn, nhưng mỗi lần `compose up` lại mất nguồn, mà đó là thao tác hằng ngày của dev.

### 6. Restart là một Run mới; tạo lại cũng vậy

Mỗi lần container start (sự kiện `start`, hoặc `StartedAt` khác trước) là một Run, tương ứng một Generation mới: số dòng bắt đầu lại từ 1, và có Break "restarted · exit 137" (mã thoát lấy từ lần dừng trước). Với container tạo lại thì Break ghi "recreated".

Lý do: Remote Command đã coi mỗi lần chạy là một Run. Compare cắt Run theo Start Keyword, nên ranh giới restart giúp so hai lần chạy. Logcat thì không mở Run mới khi app crash, nhưng ở đó tiến trình không có ranh giới mà app thấy được; với container thì Docker báo rõ.

Cách đọc: luồng `follow=1` (giả định đóng khi container dừng, spike xác nhận) và `/events` chạy song song. Khi có `start`, app mở luồng logs mới với `since` bằng thời gian start.

### 7. Thời gian: timestamp của Docker nằm trong dòng đã lưu

App gọi logs với `timestamps=1`. Dòng được lưu đúng như `docker logs -t` in ra: `2026-12-19T10:42:07.123456789Z <text của app>`. Copy ra giống hệt terminal, và ADR-0007 vẫn đúng: ô TIMESTAMP hiện text có trong dòng.

Log Format có sẵn "Docker" đọc tiền tố đó làm TIMESTAMP và phần còn lại làm MESSAGE. Thời gian có `Z` được so như một thời điểm, giống Logcat đọc `-v zone`. Container Log không bao giờ nhận Arrival Time.

Phần text của app sau tiền tố thường có định dạng riêng (JSON, logfmt, dòng Spring). Change này cho người dùng sửa Log Format "Docker" thành bản của mình (thêm cột sau tiền tố) bằng Log Format editor đang có. Cách lồng một Log Format bên trong (tiền tố Docker + Log Format của app) để ở câu hỏi mở 1.

Đã cân nhắc: bỏ tiền tố và giữ thời gian ở ngoài dòng, như Arrival Time. Bị loại, vì thời gian đó thật chứ không phải ước lượng, và giữ trong dòng thì Search, Copy, Compare dùng được.

### 8. stdout và stderr

Khi container không có TTY (`Config.Tty` false), mỗi khung cho biết stream. Nguồn có hai ô tick "stdout" và "stderr" (cả hai bật mặc định) trong Edit… của Sources. Bỏ một ô thì gọi logs lại chỉ với stream còn lại, có Break ghi đang đọc gì, như Logcat đổi buffer. Mỗi dòng giữ cờ stream: Inspector ghi "stderr", và Gutter có vạch mảnh cho dòng stderr.

Không thêm cột STREAM: ô chỉ hiện text của dòng (ADR-0007), như Logcat không có cột tên process. Container có TTY: một stream duy nhất, Sources ghi "TTY · stdout and stderr together", và hai ô tick mờ đi.

Một dòng Docker cắt thành nhiều khung (dòng dài) được nối lại thành một dòng trước khi lưu, nếu spike xác nhận có chuyện cắt.

### 9. Docker trên máy khác: hôm nay qua SSH Device, sau này qua tunnel

Phạm vi change này: chỉ endpoint local (`unix://`, `npipe://`).
- Hôm nay, Docker trên server đọc bằng SSH Device và Remote Command `docker logs -f --timestamps <name>`. Cách này đã chạy và change này không đổi nó. Một mẫu lệnh "docker logs" có sẵn trên SSH Device là việc riêng (mẫu cho `journalctl`, `docker`, `kubectl`), không nằm trong change này.
- Change sau `docker-over-ssh`: Docker Endpoint dạng "qua SSH Device X", mở kênh tới `/var/run/docker.sock` trên máy đó (kênh streamlocal của OpenSSH; suy luận, chưa thử với client SSH nhúng). Nhờ quyết định 1 và 3, đó chỉ là một kiểu endpoint mới.
- `tcp://` có TLS: chưa làm, vì cần quản lý chứng chỉ client.

### 10. Kubernetes ngoài phạm vi

Kubeconfig của EKS, GKE hay AKS thường dùng exec credential plugin (`aws`, `gke-gcloud-auth-plugin`, `kubelogin`) để lấy token, tức là phải chạy lệnh trên máy này. Đọc `kubectl logs` hiện đi qua SSH tới máy có credentials, hoặc qua `tee`. Có thể xem lại riêng cho cluster local (kind, k3d, Docker Desktop Kubernetes) dùng chứng chỉ trong kubeconfig.

### 11. Đọc, rời tab và đọc bù

- Lần đọc đầu lấy `tail` bằng kích thước Live Window.
- Rời tab (rule 44): đóng luồng logs, giữ kết nối tới Device. Quay lại tab: gọi logs với `since` bằng giây của dòng cuối, bỏ các dòng trùng (cùng timestamp và cùng text) ở giây đó, vì `since` chỉ nhận giây nguyên. Đây là Resume By Time của Logcat, dùng lại `live/resume.rs`. Container Log không phải ngoại lệ luôn-đọc, nên không có dấu Watch; công tắc Watch vẫn bật được như mọi tab Live.
- Mất kết nối tới Docker (Docker Desktop thoát, khởi động lại): Device thành "Connection lost", tự nối lại theo chu kỳ của mọi Device, rồi đọc bù như trên, có Break "disconnected".
- Live Window và Clear như Remote File. Dòng ra khỏi Live Window không đọc lại được trong change này.

### 12. Logging driver không đọc được

Trước khi follow, app đọc `HostConfig.LogConfig.Type` từ inspect. Nếu là `none`, nguồn báo "api-1 logs with the none driver: Docker keeps no log". Với driver khác `json-file`, `local` hay `journald`, app vẫn thử. Nếu Docker trả lỗi, nguồn hiện nguyên câu lỗi của Docker và gợi ý bật dual logging. Spike ghi lại chuyện gì xảy ra với một driver như `syslog`, khi bật và khi tắt cache.

### 13. Bảo mật và agent

- Socket Docker tương đương quyền root trên máy. App chỉ dùng các endpoint ở quyết định 3, và test bảo đảm điều đó. App không đọc biến môi trường hay mount của container, nên agent không lấy được secret qua app.
- Agent có quyền đọc: đọc dòng của Container Log như mọi nguồn.
- Agent có "Allow devices" và Device Docker có "Agents may use this Device": được kết nối, liệt kê container, follow và bỏ follow. Không có lệnh nào khác để gọi.
- "Agents may use this Device" của "Docker on This Mac" mặc định tắt, như mọi Device.

## Risks / Trade-offs

- [Hai trang tài liệu mâu thuẫn về driver đọc được và socket mặc định trên Windows] → Spike trên Docker Desktop macOS, Docker Desktop Windows và `dockerd` Linux. Ghi kết quả vào phần "Spike results".
- [`since` chỉ nhận giây nguyên, nên có thể lặp hoặc mất dòng trong cùng một giây] → Bỏ trùng theo (timestamp, text) trong giây đó. Hai dòng giống hệt nhau trong cùng một nano giây sẽ gộp làm một; chấp nhận được.
- [Windows 11 Cloud PC không có ảo hoá lồng nhau thì thường không chạy được Docker Desktop] → Mục picker ghi "No Docker found". Không có cách khắc phục trong app; chỉ ghi lại.
- [Thời gian có `Z` ghép với log local không có múi giờ] → L8: app không chỉnh múi giờ. Nếu parser coi thời gian không múi giờ là giờ địa phương thì thứ tự đúng; nếu không, chênh cả tiếng. Câu hỏi mở 2.
- [Docker Desktop đổi đường dẫn socket giữa các phiên bản] → "Find again" trong Settings, và câu lỗi ghi rõ đường dẫn đã thử.
- [Client tự viết thiếu sót so với `bollard`] → Fake engine phát lại byte thật ghi từ spike; client chỉ cần sáu endpoint.

## Migration Plan

Không có dữ liệu cũ phải chuyển. Device Docker chỉ có từ change này. Tắt tính năng bằng cách không lưu Device Docker. Gỡ change thì Device Docker đã lưu hiện "not built" như ADB trước `adb-logcat`.

## Open Questions

1. **Log Format lồng nhau.** Nên có Log Format "Docker + <format>" để tiền tố Docker đi trước một Log Format sẵn có (JSON, Spring), hay để người dùng tự viết pattern đầy đủ? Lồng nhau tiện hơn, nhưng là khái niệm mới trong log-format.
2. **Múi giờ.** Thời gian `Z` của Docker ghép với một file local ghi giờ địa phương không có múi: so như hai thời điểm (cần biết múi giờ của file local) hay so "như viết" (lệch cả tiếng)? Cần kiểm tra parser hiện tại làm gì với Logcat có `-v zone`.
3. **Restart có nên là Generation mới không?** Quyết định 6 chọn có, cho giống Remote Command và hợp với Compare. Cái giá là số dòng bắt đầu lại từ 1 sau mỗi lần restart. Người dùng chọn.
4. **"Follow project" có lấy cả container đã dừng không?** Ví dụ container `migrate` chạy một lần rồi thoát. Mặc định đề xuất: có.
5. **Device mặc định có tự lưu không?** "Follow logs" lưu "Docker on This Mac" ngay lần đầu, như Browser. Có cần hỏi trước không?

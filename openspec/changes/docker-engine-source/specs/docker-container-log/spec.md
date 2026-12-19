## ADDED Requirements

### Requirement: Device Docker
Device có Connection Type Docker SHALL có một Docker Endpoint dạng `unix://<đường dẫn>` hoặc `npipe://<tên pipe>`. Khi tạo, ô này SHALL được điền theo thứ tự: endpoint của context đang dùng trong `~/.docker/config.json` và `~/.docker/contexts/`, rồi `DOCKER_HOST`, rồi mặc định của hệ điều hành (macOS: `~/.docker/run/docker.sock`, rồi `/var/run/docker.sock`; Linux: `/var/run/docker.sock`, rồi socket rootless trong `$XDG_RUNTIME_DIR`; Windows: `npipe:////./pipe/docker_engine`). Endpoint SHALL được lưu như một giá trị của Device và SHALL NOT được đọc lại từ context khi kết nối. "Find again" SHALL chạy lại thứ tự trên. Endpoint `ssh://` hay `tcp://` SHALL bị từ chối với câu "Docker over ssh:// or tcp:// is not supported yet: use an SSH Device and `docker logs -f --timestamps`". App SHALL NOT chạy chương trình `docker` và SHALL NOT khởi động Docker Desktop.

#### Scenario: Docker Desktop trên macOS
- **WHEN** Docker Desktop đang chạy với context `desktop-linux`, và người dùng chọn Docker trong tab Device mới
- **THEN** Docker Endpoint là `unix:///Users/<user>/.docker/run/docker.sock`, và Test báo phiên bản Docker Engine

#### Scenario: Docker chưa chạy
- **WHEN** Docker Desktop đã thoát, và người dùng bấm Test trên "Docker on This Mac"
- **THEN** Test báo "Docker is not running at unix:///Users/<user>/.docker/run/docker.sock" và không mở chương trình nào

#### Scenario: Context qua SSH
- **WHEN** context đang dùng có endpoint `ssh://ops@build-1`
- **THEN** app bỏ qua nó, điền socket mặc định của máy, và Settings ghi rằng context `ssh://` chưa được hỗ trợ

### Requirement: Docker containers trong Open picker
Phần this-computer của Open picker SHALL có mục "Docker containers" liệt kê container của Docker Endpoint local, cả container đang chạy lẫn đã dừng. Danh sách SHALL cập nhật theo luồng sự kiện của Docker mà không poll. Container SHALL được nhóm theo Compose Project; container không thuộc project nào đứng cuối. Trong một nhóm, container đang chạy SHALL đứng trước; container đã dừng SHALL hiện mờ với thời điểm dừng và vẫn follow được. Mỗi dòng SHALL có tên, image, trạng thái và ô tick. "Follow logs" SHALL dùng lại Device Docker có cùng Docker Endpoint, hoặc lưu Device "Docker on This Mac" ("This PC", "This Computer" theo hệ điều hành), kết nối nó, rồi follow các container đã tick vào Live Log Space được chọn như khi chọn file. Không tìm thấy Docker thì mục SHALL hiện một câu và một liên kết tới Settings, không có nút khởi động.

#### Scenario: Một bước từ picker
- **WHEN** chưa có Device Docker nào, Compose Project "shop" đang chạy `api-1` và `db-1`, và người dùng tick `api-1` rồi bấm "Follow logs"
- **THEN** Device "Docker on This Mac" được lưu và kết nối, và Live Log Space mới có nguồn `shop › api-1`

#### Scenario: Container đã dừng
- **WHEN** container `migrate-1` đã thoát 2 phút trước, và người dùng follow nó
- **THEN** các dòng nó đã ghi được đọc, và nguồn chờ nó chạy lại

#### Scenario: Không có Docker
- **WHEN** máy không có socket Docker nào
- **THEN** mục "Docker containers" ghi "No Docker found" kèm liên kết "Settings…"

### Requirement: Follow một Compose Project
Dòng tiêu đề của mỗi Compose Project SHALL có "Follow project". Nó SHALL thêm vào Live Log Space mọi container mang nhãn project đó, kể cả container đã dừng và container tạo sau khi follow; mỗi container SHALL là một Source File riêng tên `<project> › <container>`. Container mới mang nhãn đó SHALL thành nguồn mà người dùng không phải làm gì thêm.

#### Scenario: Thêm service sau
- **WHEN** "shop" đang được follow theo project, và người dùng chạy `docker compose up -d worker`
- **THEN** nguồn `shop › worker-1` xuất hiện trong Sources và các dòng của nó vào cùng timeline

### Requirement: Container Log là nguồn của Live Log Space
Container Log SHALL là một nguồn của Live Log Space, cạnh Remote File, Remote Command, Logcat, Browser Console và Local Live File, trên một timeline với Clock Offset của Device Docker (ADR-0031). Sources SHALL liệt kê nó với tên container, Device, image và trạng thái container. Nguồn SHALL được nhận biết bằng tên container, không bằng id.

#### Scenario: Ghép với Logcat
- **WHEN** Live Log Space "checkout" follow `pixel-7:logcat · com.example.shop`, và người dùng thêm `shop › api-1`
- **THEN** cả hai được đọc trên một timeline, và Sources liệt kê cả hai với Device và Clock Offset của từng cái

### Requirement: Thời gian của dòng
App SHALL đọc log với timestamp của Docker. Mỗi dòng SHALL được lưu đúng như `docker logs --timestamps` in ra: thời gian Docker ghi, một dấu cách, rồi text của chương trình. Log Format có sẵn "Docker" SHALL đọc tiền tố đó làm TIMESTAMP, kể cả nano giây và múi giờ, và phần còn lại làm MESSAGE. Container Log SHALL NOT nhận Arrival Time. Người dùng SHALL sửa được Log Format "Docker" trong Log Format editor để tách thêm cột sau tiền tố.

#### Scenario: print không có thời gian
- **WHEN** chương trình trong `api-1` in `starting worker` không kèm thời gian
- **THEN** dòng được lưu là `2026-12-19T10:42:07.123456789Z starting worker`, và TIMESTAMP là thời điểm Docker ghi nhận nó

### Requirement: stdout và stderr
Với container không có TTY, mỗi dòng SHALL giữ stream của nó. Edit… của nguồn trong Sources SHALL có hai ô tick "stdout" và "stderr", mặc định cả hai đều bật, và ít nhất một ô phải bật. Đổi ô tick SHALL đọc lại theo stream đã chọn, kèm Break ghi đang đọc gì. Inspector SHALL ghi "stderr" cho dòng đến từ stderr, và Gutter SHALL có vạch mảnh cho các dòng đó. SHALL NOT có cột nào cho stream. Với container có TTY, Sources SHALL ghi "TTY · stdout and stderr together", và hai ô tick SHALL mờ đi.

#### Scenario: Chỉ stderr
- **WHEN** người dùng bỏ tick stdout trên `shop › api-1`
- **THEN** các dòng đã có vẫn giữ, có Break "now reads stderr", và sau đó chỉ có dòng stderr

### Requirement: Restart và tạo lại container
Mỗi lần container start SHALL mở một Run mới, tức một Generation mới, kèm Break ghi mã thoát của lần dừng trước ("restarted · exit 137"). Container bị xoá rồi tạo lại cùng tên SHALL được đọc tiếp dưới cùng nguồn, kèm Break "recreated". Container bị xoá mà chưa có container cùng tên SHALL làm nguồn chờ ("waiting for api-1"); các dòng đã có SHALL được giữ, và nguồn SHALL tự đọc khi container xuất hiện.

#### Scenario: Container crash và restart
- **WHEN** `api-1` có `restart: always`, bị OOM kill rồi chạy lại
- **THEN** có Break "restarted · exit 137", và các dòng mới bắt đầu một Generation mới

#### Scenario: compose up tạo lại container
- **WHEN** người dùng chạy `docker compose up -d --force-recreate api`
- **THEN** nguồn `shop › api-1` có Break "recreated" và đọc tiếp từ container mới

### Requirement: Rời tab và đọc bù
Container Log SHALL theo rule 44: rời tab thì ngừng đọc và giữ kết nối tới Device; quay lại thì đọc tiếp từ thời gian của dòng cuối, không lặp dòng nào. Mất kết nối tới Docker SHALL vẽ Break "disconnected", tự nối lại như mọi Device, rồi đọc bù theo cùng cách. Lần đọc đầu SHALL lấy tối đa số dòng của Live Window. Container Log SHALL có Live Window và Clear như Remote File, và SHALL NOT có Load more hay Open in full.

#### Scenario: Quay lại tab
- **WHEN** người dùng rời tab "checkout" 10 phút rồi quay lại
- **THEN** các dòng `api-1` ghi trong 10 phút đó hiện ra, không dòng nào bị lặp

#### Scenario: Docker Desktop khởi động lại
- **WHEN** Docker Desktop thoát rồi chạy lại, và `api-1` chạy lại
- **THEN** nguồn có Break "disconnected", rồi Break "restarted", rồi các dòng mới, mà người dùng không phải bấm gì

### Requirement: Logging driver không đọc được
Container dùng logging driver `none` SHALL làm nguồn báo "api-1 logs with the none driver: Docker keeps no log" và không đọc gì. Khi Docker từ chối trả log của một container vì driver của nó, nguồn SHALL hiện nguyên câu lỗi của Docker kèm gợi ý bật dual logging.

#### Scenario: Driver none
- **WHEN** người dùng follow một container chạy với `--log-driver none`
- **THEN** nguồn hiện "api-1 logs with the none driver: Docker keeps no log" và không có dòng nào

### Requirement: App chỉ đọc từ Docker
App SHALL chỉ gửi request `GET` tới Docker Endpoint: ping, version, danh sách container, inspect container, logs và events. App SHALL NOT start, stop, restart, exec, tạo hay xoá container. App SHALL NOT giữ, hiện hay đưa cho agent biến môi trường, mount hay cấu hình nào của container, ngoài tên, id, image, nhãn, trạng thái, số lần restart, thời gian start, mã thoát, TTY và loại logging driver. Device Docker SHALL NOT có Device Shell, Terminal hay Terminal Command.

#### Scenario: Live Log Space chỉ có Docker
- **WHEN** Live Log Space "checkout" chỉ có nguồn Container Log
- **THEN** nó không có Terminal, và ⌃` không mở gì

### Requirement: Quyền của agent với Docker
Agent có quyền đọc SHALL đọc được dòng của Container Log như mọi nguồn khác. Kết nối Device Docker, liệt kê container và follow hay bỏ follow SHALL cần "Allow devices" và "Agents may use this Device" của Device đó, như mọi Device. "Agents may use this Device" của Device Docker mà app tự lưu SHALL mặc định tắt. Không mức quyền nào SHALL cho agent điều khiển container.

#### Scenario: Agent follow container
- **WHEN** "Allow devices" đang bật nhưng "Agents may use this Device" của "Docker on This Mac" đang tắt, và agent gọi lệnh follow `api-1`
- **THEN** lời gọi bị từ chối với lý do Device chưa cho agent dùng

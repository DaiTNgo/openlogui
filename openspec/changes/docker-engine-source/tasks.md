## 1. Spike và ghi lại

- [ ] 1.1 Spike bỏ đi được (`crates/log_core/examples/docker_spike.rs`, xoá sau đó) trên Docker Desktop macOS, `dockerd` Linux và Docker Desktop Windows: `/_ping` (header `Api-Version`), `/version`, `/containers/json?all=1`, `/containers/{id}/json`, `/containers/{id}/logs?follow=1&timestamps=1&stdout=1&stderr=1&tail=200`, `/events?filters={"type":["container"]}`. Lưu byte thô vào `crates/log_core/src/docker/testdata/` cho fake engine. Ghi kết quả vào design.md mục "Spike results"
- [ ] 1.2 Trả lời các điểm "chưa kiểm chứng" của design.md: dạng tiền tố `timestamps=1`; `since` có nhận phần lẻ không; luồng `follow` có đóng khi container dừng không; tên action `start`, `die`, `restart`, `destroy` và attribute `exitCode`; nhãn Compose; đường dẫn metadata context; dòng dài có bị cắt thành nhiều khung không; driver `syslog` khi bật và tắt cache dual logging; socket mặc định thật trên Windows
- [ ] 1.3 Thử `until` cộng `tail` có trả lô cuối của khoảng không; log của lần chạy trước còn sau restart không (json-file, local). Thử container có TTY (`docker run -t`) và không TTY; container OOM kill với `restart: always`; `docker compose up --force-recreate`
- [ ] 1.4 Viết `docs/adr/0038-docker-logs-are-read-through-the-docker-engine-api-on-a-docker-device.md` từ bản nháp (sửa theo spike). Sửa `CONTEXT.md`: **Connection Type** (Docker), **Device** (Docker Endpoint, "Docker on This Mac"), **Container Log** và **Compose Project** (mới), **Live Log Space** (liệt kê Container Log là một nguồn)
- [ ] 1.5 Trả lời câu hỏi mở còn lại của design.md (Log Format lồng nhau) cùng user trước khi làm 3.1. Câu 2 đến 5 đã được user trả lời ngày 2026-12-19

## 2. Client Docker trong log_core

- [ ] 2.1 `crates/log_core/src/docker/mod.rs`, `endpoint.rs`: kiểu `DockerEndpoint` (`unix://`, `npipe://`), từ chối `ssh://` và `tcp://` kèm câu lỗi của spec; tìm endpoint theo thứ tự của quyết định 2. Unit test thứ tự tìm trên cây file giả và biến môi trường giả
- [ ] 2.2 `docker/http.rs`: HTTP/1.1 tối giản trên Unix socket và named pipe (chunked transfer, header, mã lỗi kèm `message` của Docker). `crates/log_core/tests/docker_fake_engine.rs`: fake engine trên một socket tạm phát lại byte của 1.1; test OK, lỗi 404/400 kèm message, không có engine
- [ ] 2.3 `docker/client.rs`: chỉ `ping`, `version`, `list_containers`, `inspect_container`, `logs`, `events`; thương lượng version (`min(Api-Version, 1.47)`, từ chối dưới 1.24); chỉ giải mã các trường của quyết định 3. Test: fake engine ghi lại mọi request và test fail nếu có method khác `GET`; test rằng `Env` và `Mounts` không được giữ
- [ ] 2.4 `docker/stream.rs`: tách khung có header 8 byte thành (stream, byte); nối khung của một dòng bị cắt (nếu 1.2 thấy có); chế độ TTY thô. Unit test trên byte đã ghi, cả khung bị cắt giữa header
- [ ] 2.5 `docker/events.rs`: luồng sự kiện container thành `ContainerEvent { name, id, action, exit_code, project }`; test trên byte đã ghi

## 3. Nguồn Container Log

- [ ] 3.1 Log Format có sẵn "Docker" trong `log_format.rs`/`formats.rs`: tiền tố RFC 3339 có nano giây và múi giờ thành TIMESTAMP, phần còn lại thành MESSAGE; test trong `parser/time.rs` và test của format
- [ ] 3.2 `crates/log_core/src/live/docker.rs`: nguồn Container Log theo tên container; lần đọc đầu với `tail` = Live Window; Run và Generation mới mỗi lần start, kèm Break "restarted · exit N" hoặc "recreated"; trạng thái chờ khi container bị xoá; cờ stream trên mỗi dòng. Test với fake engine
- [ ] 3.3 Đọc bù bằng Resume By Time (`live/resume.rs`): `since` = giây của dòng cuối, bỏ dòng trùng (timestamp, text); dùng khi quay lại tab và khi nối lại. Test: không lặp và không mất dòng khi có nhiều dòng trong cùng một giây
- [ ] 3.4 Đổi stdout/stderr trong Edit…: đọc lại theo stream đã chọn kèm Break; container TTY thì một stream. Test
- [ ] 3.5 Logging driver `none` và lỗi driver của Docker thành trạng thái lỗi của nguồn với câu của spec. Test với fake engine
- [ ] 3.6 Nguồn nhóm Compose Project: theo sự kiện, thêm Source File cho container mới mang nhãn project; "Include stopped containers" quyết định có lấy container đã dừng. Test
- [ ] 3.7 Load more: `until` = giây của dòng đầu, `tail` = một lô, bỏ trùng ở giây biên, đặt trên; giữ Break và Generation của các restart đã thấy; dừng ở "recreated" với Break "older lines left with the previous container". Test với fake engine
- [ ] 3.8 Row Order: Live Log Space có Container Log cùng nguồn khác thì chỉ có Received và File; thêm Container Log vào Log Space đang ở Time thì chuyển sang Received, ⌘Z đưa lại; bỏ hết Container Log thì Time dùng được lại. Test trong `row_order` và test của Live Log Space

## 4. Device Docker trong log_nsh

- [ ] 4.1 `device/mod.rs`: `Kind::Docker` (label, `ALL`, `built()`), lưu Docker Endpoint trong `store.rs`; Add Device với Docker gợi ý tên theo hệ điều hành và điền endpoint. Test lưu và đọc lại
- [ ] 4.2 `device/docker.rs` (mới, `DockerRemote`), định tuyến trong `remote.rs`, và phần Docker của `FakeRemote` trong `fake.rs`: danh sách container, sự kiện, dòng log, lỗi
- [ ] 4.3 `devices/settings.rs`: ô Docker Endpoint, "Find again", Test với các câu lỗi của spec; "Connect with" có Docker
- [ ] 4.4 `devices/tab.rs`: phần chọn thứ để đọc của Docker (container nhóm theo project, vài dòng cuối, "Follow project", Follow); không có Shell, Terminal hay dock
- [ ] 4.5 `live/picker.rs`: mục "Docker containers" trong phần this-computer, container của các Device Docker đã thêm; "Add Docker Device…" khi chưa có Device nào (huỷ thì không lưu gì); "Follow logs" kết nối Device rồi follow; "Docker is not running at …"; "Follow project" với ô "Include stopped containers" nhớ lần chọn cuối
- [ ] 4.6 Sources: tên, Device, image, trạng thái container; Edit… với stdout/stderr và (nguồn nhóm) ô container đã dừng; Clock Offset của Device Docker chỉ khi Log Space chỉ có Container Log; công tắc Row Order với Time mờ kèm lý do
- [ ] 4.7 Inspector ghi "stderr"; Gutter có vạch mảnh cho dòng stderr
- [ ] 4.8 Rule 44 cho Container Log: rời tab thì đóng luồng logs và giữ kết nối; không dấu Watch tự động; công tắc Watch hoạt động như tab Live khác
- [ ] 4.9 `crates/log_nsh/tests/docker.rs` với `FakeRemote`: mỗi Scenario của spec `docker-container-log` và các Scenario Docker của `device-connection`

## 5. MCP và quyền

- [ ] 5.1 Lệnh kết nối, liệt kê container, follow và bỏ follow của Device Docker đi qua kiểm tra "Allow devices" và "Agents may use this Device"; "Agents may use this Device" mặc định tắt trên Device Docker mới. Test trong test của MCP
- [ ] 5.2 Kiểm rằng `list_commands` khai báo đối số của các lệnh Docker (ADR-0025, "Commands take arguments")

## 6. Test với Docker thật (gắn env)

- [ ] 6.1 Test gắn biến môi trường (bỏ qua khi không có Docker) chạy một container `busybox` in dòng ra stdout và stderr, restart nó, tạo lại nó; kiểm Break, Generation, stream và không lặp dòng
- [ ] 6.2 Ghi lại trong design.md kết quả trên Windows 11 Cloud PC (có chạy được Docker Desktop không) và trên Docker Engine Linux rootless

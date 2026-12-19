## MODIFIED Requirements

### Requirement: Chọn Connection Type trong tab Device
Tab Device SHALL có mục "Connect with" với sáu lựa chọn SSH, ADB, Serial, Telnet, Browser, Docker, và SHALL chỉ hiện các mục của kiểu đang chọn. Device mới SHALL mặc định là SSH; Device import từ `~/.ssh/config` SHALL là SSH. Đổi kiểu SHALL NOT tự theo dõi gì (luật L28), và Live Log Space đang đọc Device đó SHALL giữ các dòng đã có.

#### Scenario: Đổi sang ADB
- **WHEN** người dùng mở tab Device của "tv-box" và chọn ADB
- **THEN** các mục Address, Sign in, Route của SSH ẩn đi; mục Device (USB/Wi-Fi) và Logcat hiện ra; chưa có gì được kết nối

#### Scenario: Đổi sang Browser
- **WHEN** người dùng mở tab Device mới và chọn Browser
- **THEN** chỉ còn host, cổng (9222), đường dẫn trình duyệt và nút "Open a browser"

#### Scenario: Đổi sang Docker
- **WHEN** người dùng mở tab Device mới và chọn Docker
- **THEN** chỉ còn ô Docker Endpoint đã điền sẵn socket tìm thấy trên máy, nút "Find again" và Test; chưa có gì được kết nối

### Requirement: Chọn thứ để đọc ở Device không có Device Files
Tab của Device Serial, Telnet, Browser hoặc Docker đã kết nối SHALL hiện, ở chỗ của Shell và Device Files, đúng một phần chọn thứ để đọc theo Connection Type. Thanh dưới SHALL cho chọn Log Space (Live Log Space mới đặt tên theo Device, hoặc một Live Log Space đang mở) và có Follow. Không có "Open a copy".
- Serial: cổng của Device, vài dòng cuối nó in ra, và Follow.
- Telnet: ô lệnh, danh sách gồm Log Command và các lệnh gần đây, vài dòng cuối của lệnh đang chọn, và Follow.
- Browser: danh sách tab và ô URL Pattern (xem spec browser-console).
- Docker: danh sách container nhóm theo Compose Project, có ô tick, vài dòng cuối của container đang chọn, "Follow project" trên mỗi nhóm, và Follow (xem spec docker-container-log).

#### Scenario: Telnet
- **WHEN** "router-old" đã kết nối với Log Command `logread -f`, và người dùng mở tab của nó
- **THEN** tab hiện ô lệnh với `logread -f`, vài dòng cuối của nó và nút Follow, không có Shell hay dock

#### Scenario: Docker
- **WHEN** "Docker on This Mac" đã kết nối, và người dùng mở tab của nó
- **THEN** tab hiện các container nhóm theo Compose Project, vài dòng cuối của container đang chọn và nút Follow, không có Shell, Terminal hay dock

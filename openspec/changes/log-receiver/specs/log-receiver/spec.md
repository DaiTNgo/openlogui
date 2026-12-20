## ADDED Requirements

### Requirement: Hai Receiver, tắt theo mặc định
Hệ thống SHALL có đúng hai Receiver chạy trong app trên This Computer: OTLP Receiver và Syslog Receiver. Mỗi Receiver SHALL tắt theo mặc định và SHALL có một công tắc ở Settings › Receivers. Receiver SHALL NOT là Device: nó không có Connection Type, Connect, tab Device, Device Shell hay Terminal, và không có hàng trong Devices dock. Bật hay tắt SHALL có hiệu lực ngay, không cần khởi động lại app. Receiver đang bật lúc thoát app SHALL được bật lại khi mở app.

#### Scenario: Mặc định không mở cổng
- **WHEN** người dùng mở app lần đầu
- **THEN** không cổng nào của Receiver được mở, và gửi tới `127.0.0.1:4318` bị từ chối kết nối

#### Scenario: Bật lại sau khi mở app
- **WHEN** OTLP Receiver đang bật, người dùng thoát app rồi mở lại
- **THEN** OTLP Receiver nghe lại ở 4317 và 4318 mà người dùng không phải làm gì

### Requirement: Log Space của Receiver và Sender
Bật một Receiver lần đầu SHALL tạo một Live Log Space của nó, tên "OTLP · <This Computer>" hoặc "Syslog · <This Computer>" (ví dụ "OTLP · This Mac"), Row Order Received. Mỗi Sender (một `service.name` với OTLP, một HOSTNAME với syslog) SHALL là một Source File của Log Space đó, tên là tên Sender, được thêm ngay khi Sender gửi lần đầu. Tắt Receiver SHALL NOT xoá Log Space; xoá Log Space SHALL NOT tắt Receiver hay xoá dữ liệu đã nhận. Bật Receiver khi Log Space của nó đã bị xoá SHALL tạo lại Log Space với mọi Sender còn trong Receiver Cache.

#### Scenario: Service mới thành file mới
- **WHEN** OTLP Receiver đang bật và service `checkout` gửi bản ghi đầu tiên, trong khi `cart` đã gửi trước đó
- **THEN** "OTLP · This Mac" có hai file `cart` và `checkout`, và Source Column ghi tên service của mỗi hàng

#### Scenario: Xoá Log Space không mất dữ liệu
- **WHEN** người dùng xoá "OTLP · This Mac" rồi tắt và bật lại OTLP Receiver
- **THEN** "OTLP · This Mac" được tạo lại với các file `cart` và `checkout` và các dòng đã nhận trước đó

### Requirement: Receiver Cache
Receiver SHALL ghi mọi thứ nhận được vào Receiver Cache trong thư mục dữ liệu app, kể cả khi không có tab nào của Log Space đang mở. Dòng của một Sender SHALL được đọc qua Line Index như file local. Receiver Cache SHALL được giữ qua restart. App SHALL NOT hiện đường dẫn của Receiver Cache, SHALL NOT đưa nó vào Recent Opens, và SHALL NOT cho mở nó như file. Tab của Log Space Receiver rời đi SHALL theo quy tắc tab rời đi (không đọc), và chọn lại SHALL đọc bù từ Receiver Cache mọi dòng nhận được trong lúc đó.

#### Scenario: Không mất dòng khi rời tab
- **WHEN** người dùng chuyển sang tab khác trong 10 phút, trong lúc `checkout` gửi 500 bản ghi
- **THEN** tab "OTLP · This Mac" có New Lines Sign, và chọn lại thì có đủ 500 bản ghi đó

#### Scenario: Còn sau restart
- **WHEN** người dùng thoát app rồi mở lại
- **THEN** "OTLP · This Mac" hiện các dòng đã nhận trước khi thoát mà không cần bên gửi gửi lại

### Requirement: Giới hạn của Receiver Cache
Mỗi Receiver SHALL có giới hạn dung lượng (mặc định 2 GB) và tuổi (mặc định 7 ngày), chỉnh ở Settings › Receivers. Quá giới hạn SHALL bỏ những dòng cũ nhất theo từng khối, không ghi lại file nào; Log Space SHALL bỏ các hàng đó từ đầu như khi Live Window cắt. Settings › Receivers SHALL hiện dung lượng đang dùng của mỗi Receiver.

#### Scenario: Quá tuổi
- **WHEN** Syslog Receiver có dòng nhận từ 8 ngày trước với giới hạn 7 ngày
- **THEN** những dòng đó không còn trong Receiver Cache và không còn trong "Syslog · This Mac"

### Requirement: Clear dữ liệu đã nhận
Clear của Log Space Receiver SHALL hỏi một lần, nói rằng không hoàn tác được, rồi xoá mọi dòng của mọi Sender trong Receiver Cache; Receiver SHALL tiếp tục nghe. Menu của một Source File SHALL có "Clear sender" chỉ xoá dòng của Sender đó. Settings › Receivers SHALL có "Delete received data" cho mỗi Receiver.

#### Scenario: Clear vẫn nghe
- **WHEN** người dùng Clear "OTLP · This Mac" rồi `cart` gửi một bản ghi mới
- **THEN** Log Space chỉ có bản ghi mới đó

### Requirement: Chỉ nghe máy này trừ khi người dùng bật
Receiver đang bật SHALL chỉ nghe `127.0.0.1` và `::1`. Cài đặt "Listen on all interfaces" của mỗi Receiver, tắt theo mặc định, SHALL làm nó nghe mọi interface. Bật cài đặt đó SHALL hỏi trước, nói rằng máy khác trên mạng gửi được tới và tường lửa của hệ thống có thể hỏi. Khi một Receiver đang nghe mọi interface, status bar SHALL có dấu "Receiving from the network".

#### Scenario: Máy khác không gửi được theo mặc định
- **WHEN** Syslog Receiver bật với cài đặt mặc định và máy `10.0.0.5` gửi tới cổng 5140 của máy này
- **THEN** message đó không tới app

#### Scenario: Bật mọi interface
- **WHEN** người dùng bật "Listen on all interfaces" của Syslog Receiver và xác nhận
- **THEN** message từ `10.0.0.5` hiện trong "Syslog · This Mac", và status bar có "Receiving from the network"

### Requirement: TLS tuỳ chọn
Mỗi Receiver SHALL cho chọn file certificate và key (PEM) để nhận qua TLS, và tuỳ chọn "Require client certificate" với file CA. Khi bật TLS cho OTLP, cả gRPC và HTTP SHALL dùng TLS. Certificate hay key không đọc được SHALL làm cổng đó không mở và ghi lý do. App SHALL NOT tự sinh certificate.

#### Scenario: Client không có certificate
- **WHEN** "Require client certificate" đang bật và một client TLS không có certificate kết nối
- **THEN** kết nối bị từ chối và không dòng nào được ghi

### Requirement: Từ chối request do trang web gửi
Receiver SHALL từ chối request HTTP có header `Origin` với mã 403, trừ origin nằm trong "Allowed browser origins" của OTLP Receiver (mặc định rỗng). Với origin được cho phép, Receiver SHALL trả lời preflight CORS.

#### Scenario: Trang lạ gửi tới
- **WHEN** một trang ở `https://evil.example` gửi `POST http://localhost:4318/v1/logs`
- **THEN** Receiver trả 403 và không ghi gì

#### Scenario: Web app của người dùng
- **WHEN** `http://localhost:3000` nằm trong Allowed browser origins và OTel JS trên trang đó gửi trace
- **THEN** trace hiện trong "OTLP · This Mac"

### Requirement: Giới hạn và báo bận
Mỗi Receiver SHALL có một hàng đợi ghi đĩa có giới hạn (mặc định 64 MB). Khi đầy, Receiver SHALL báo bận theo cách của giao thức (OTLP trả bận, syslog TCP và TLS ngừng đọc kết nối, syslog UDP bỏ datagram) và SHALL NOT bỏ dữ liệu mà không đếm. Mọi thứ bị bỏ SHALL được đếm theo Sender và lý do, và SHALL hiện ở Sources và Settings › Receivers. Số kết nối TCP hay TLS cùng lúc SHALL tối đa 256 mỗi Receiver.

#### Scenario: UDP rơi được đếm
- **WHEN** hàng đợi của Syslog Receiver đầy và 30 datagram UDP tới
- **THEN** Sources ghi "30 dropped: queue full" cho Sender của chúng

### Requirement: Cổng bận và cổng cần quyền
Khi một cổng của Receiver không mở được, Receiver SHALL NOT nghe cổng đó, các cổng khác của nó SHALL vẫn nghe, status bar SHALL báo một lần, và Settings › Receivers cùng Sources SHALL ghi lý do với nút "Try again". Receiver SHALL NOT tự chọn cổng khác. Cổng bị từ chối vì thiếu quyền SHALL được ghi "needs administrator rights on this system" kèm gợi ý dùng cổng từ 1024 trở lên. Cổng mặc định của Syslog Receiver SHALL là 5140 cho UDP và TCP, 6514 cho TLS.

#### Scenario: Cổng 4318 đang bị chiếm
- **WHEN** một chương trình khác đang nghe 4318 và người dùng bật OTLP Receiver
- **THEN** OTLP Receiver nghe 4317, Settings ghi "Port 4318 is in use by another program", và Log Space đang xem vẫn cuộn bình thường

#### Scenario: Instance thứ hai của app
- **WHEN** hai cửa sổ app chạy hai tiến trình và cả hai bật OTLP Receiver
- **THEN** chỉ tiến trình đầu nhận, tiến trình thứ hai báo cổng bận và không ghi vào Receiver Cache

### Requirement: Chỉ nhận khi app mở
Receiver SHALL chỉ nhận khi app đang chạy. Trang Receivers và trạng thái trống của Log Space Receiver SHALL ghi "Receives only while the app is open". Khi app mở lại và Receiver nghe lại, mỗi Sender SHALL có một Break "App closed <giờ dòng cuối> → <giờ mở lại cổng>".

#### Scenario: Khoảng trống được nói rõ
- **WHEN** app tắt lúc 18:02 và mở lại lúc 09:15 hôm sau với Syslog Receiver bật
- **THEN** mỗi file của "Syslog · This Mac" có Break "App closed 18:02 → 09:15" giữa dòng cũ và dòng mới

### Requirement: Nhận từ Open picker
Phần This Computer của Open picker SHALL có "Receive OpenTelemetry…" và "Receive syslog…". Chọn một mục SHALL bật Receiver đó với cài đặt hiện có, mở Log Space của nó, và khi Log Space chưa có dòng nào SHALL hiện cách trỏ bên gửi tới: với OTLP là `OTEL_EXPORTER_OTLP_ENDPOINT=http://localhost:4318` (và `http://localhost:4317` cho gRPC), với syslog là địa chỉ, cổng, giao thức đang nghe.

#### Scenario: Một bước
- **WHEN** người dùng chọn "Receive OpenTelemetry…" lần đầu
- **THEN** OTLP Receiver bật, tab "OTLP · This Mac" mở, và trạng thái trống ghi `OTEL_EXPORTER_OTLP_ENDPOINT=http://localhost:4318`

### Requirement: Agent không đổi được Receiver
Agent SHALL đọc được dòng và telemetry của Log Space Receiver như mọi Live Log Space. Agent SHALL NOT bật, tắt Receiver, và SHALL NOT đổi địa chỉ, cổng, TLS, "Listen on all interfaces" hay Allowed browser origins của nó, kể cả khi Allow control bật.

#### Scenario: Agent thử bật Receiver
- **WHEN** agent có Allow control gọi đổi cài đặt "Listen on all interfaces" của OTLP Receiver
- **THEN** lời gọi bị từ chối với lý do "only the user can change Receivers", và cài đặt không đổi

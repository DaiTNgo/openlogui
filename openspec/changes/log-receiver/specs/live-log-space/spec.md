## ADDED Requirements

### Requirement: Receiver làm nguồn của Live Log Space
"Add source…" của một Live Log Space SHALL cho thêm một Receiver làm nguồn: mọi Sender của nó (kể cả Sender gửi lần đầu sau khi thêm) hoặc vài Sender đã chọn. Dòng của nguồn Receiver SHALL nằm trên cùng timeline với các nguồn khác của Log Space. Sources SHALL ghi nguồn Receiver với trạng thái nghe ("listening on 127.0.0.1:4318", "port in use", "off") và số dòng bị bỏ theo lý do. Nguồn Receiver SHALL NOT có Device, Clock Offset theo Device hay Terminal. Tab rời đi của Log Space có nguồn Receiver SHALL theo quy tắc tab rời đi và SHALL đọc bù từ Receiver Cache khi được chọn lại.

#### Scenario: Trace local cạnh log server
- **WHEN** "api-prod" theo dõi `prod-2:/var/log/api/app.log` và người dùng thêm OTLP Receiver làm nguồn
- **THEN** bản ghi của service local và dòng của `prod-2` hiện trên một timeline, và Sources ghi "OTLP Receiver · listening on 127.0.0.1:4318"

#### Scenario: Receiver tắt
- **WHEN** người dùng tắt OTLP Receiver trong khi "api-prod" có nó làm nguồn
- **THEN** các dòng đã nhận vẫn hiện, Sources ghi "off", và không có dòng mới từ nguồn đó

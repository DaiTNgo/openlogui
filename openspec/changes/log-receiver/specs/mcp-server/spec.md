## ADDED Requirements

### Requirement: get_state cho biết Receiver
`get_state` SHALL trả `receivers`: với mỗi Receiver, nó có bật không, địa chỉ nghe, từng cổng và trạng thái (listening, port in use, needs rights, off), số Sender, và số bị bỏ theo lý do. Agent SHALL NOT đổi được cài đặt nào của Receiver qua MCP Server; lời gọi thử đổi SHALL bị từ chối với lý do "only the user can change Receivers".

#### Scenario: Agent hỏi vì sao không có log
- **WHEN** agent gọi `get_state` khi cổng 4318 của OTLP Receiver đang bị chiếm
- **THEN** `receivers` có OTLP Receiver bật, cổng 4317 "listening" và cổng 4318 "port in use"

#### Scenario: Agent đọc dòng nhận được
- **WHEN** agent gọi `search_rows` với "payment failed" trên "OTLP · This Mac"
- **THEN** kết quả có các hàng nhận được chứa "payment failed", như với mọi Live Log Space

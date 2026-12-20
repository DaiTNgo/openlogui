## ADDED Requirements

### Requirement: Dòng của Focus Tab là dòng đã giữ
Một Focus Tab SHALL liệt kê các dòng đã giữ (trong Scope) qua cả Filter lẫn Search Expression, rồi Find Filter của tab thu hẹp tiếp khi bật. Dòng ngoài Scope không được giữ nên SHALL NOT bao giờ được liệt kê.

#### Scenario: Search trong Scope
- **WHEN** Scope ẩn tag `chatty` và Search là `timeout`
- **THEN** Focus Tab liệt kê các dòng có `timeout` không thuộc `chatty`

# 0041. A Receiver Takes Pushed OTLP And Syslog Into A Hidden Cache Read Like A File

_Status: draft (2026-12-19), waiting on the open questions of change `log-receiver`. Keeps ADR-0035's "no DuckDB" and ADR-0037's built-in OTLP JSON Lines reader. Does not touch ADR-0032: a Receiver runs no command._

## Context

Logs reach the app only by going to get them: files, or a Device (ADR-0018). A developer whose service uses an OpenTelemetry SDK, or whose router sends syslog, has to run a Collector that writes a file and then open that file. Peers do it in one step: otel-desktop-viewer listens on OTLP 4317/4318 and shows logs and traces at once; LogViewPlus and Log4View listen for syslog and UDP/TCP (`docs/research/log-viewer-and-receiver-products.md`). On 2026-12-19 the user chose to do the same as otel-desktop-viewer, for OTLP and syslog both, with no file for the user to see and without DuckDB.

## Decision

**A Receiver is a listener the app runs on This Computer.** There are exactly two, the OTLP Receiver (gRPC 4317, HTTP 4318: logs and traces) and the Syslog Receiver (UDP, TCP, TLS; RFC 5424 and RFC 3164), each a switch in Settings › Receivers, off by default. It is not a Device and not a Connection Type: a Device is how the app goes to a machine; a Receiver is where others come to the app.

**Each Receiver has its own Live Log Space**, made when it is first turned on ("OTLP · This Mac"). Each **Sender** (a `service.name` for OTLP, a HOSTNAME for syslog) is a Source File of it, added when it first sends. A Receiver can also be added as a source of any Live Log Space, so a local service's traces sit beside a server's log on one timeline.

**What is received is written to a Receiver Cache**, hidden in the app's data folder: text lines in segments, one file per Sender, read through the Line Index like a local file, with built-in Log Formats that give the columns. For OTLP each log record and each span is one line, with a sidecar line of OTLP JSON for the same record that the built-in OTLP reader reads into the Telemetry Model. The Receiver writes whether or not a tab is open, so a tab left reads nothing (rule 44, ADR-0026) and catches up from the cache when chosen. The cache is kept across restarts, within a size and age limit (2 GB and 7 days per Receiver by default), and Clear deletes it.

**Times are made the app's own when received.** RFC 5424 and OTLP times are written in this computer's time; RFC 3164 times take the year nearest the time of arrival and a time zone set for senders without one; a message with no usable time gets an Arrival Time.

**Safe by default.** Listening is on `127.0.0.1` and `::1` only; all interfaces is a switch the user turns on, asked once, and shown in the status bar while on. TLS is optional, with an optional client certificate. A request sent by a web page (`Origin`) is refused unless its origin was allowed. A full write queue is answered as each protocol says (OTLP: 503 with `Retry-After`, gRPC `UNAVAILABLE`; TCP stops reading; UDP drops and counts). Nothing dropped is hidden.

**Only while the app is open.** A Receiver receives nothing while the app is closed; a Break marks the gap. A port in use is reported, never replaced by another port.

**Agents read, the user opens ports.** An agent reads received rows and traces as in any Live Log Space and sees each Receiver's state, but cannot turn a Receiver on or off or change its address, ports, TLS or origins, even with Allow control.

## Considered Options

- **DuckDB, as otel-desktop-viewer does**: rejected, as in ADR-0035. The app already has the Line Index, the Index Cache, roaring match sets and a Telemetry Model of light span fields; DuckDB is a large C++ dependency to build on every platform, including the user's Windows Cloud PC, and a second copy of the data with a second read path that Filter, Search, Highlight, Row Order and the MCP Server would not reach. What it does better (SQL, aggregation, metrics) is out of scope.
- **Keep received data in memory, as the Aspire dashboard does**: lines are lost when a tab is left or when memory runs out, and all is lost when the app quits.
- **Write a plain `.jsonl` and follow it as a Local Live File, as LogViewPlus writes a file**: closest in spirit, but one OTLP request is one raw JSON row with no columns, and the user sees a file, a path and Recent entries.
- **A Receiver as a Device or a Connection Type**: every Device rule (Connect, Shell, Terminal, "Agents may use this Device", Clock Offset per Device) would need an exception.
- **A third kind of Log Space**: a Log Space is Static or Live; received data grows over time and is Live in every way that matters.
- **One Log Space per Sender, or one file for all Senders**: the first loses the shared timeline, the second loses ticking and filtering by service.
- **Keep the original syslog text and let a Log Format read it**: the Line Index reads times on the file's own clock (offset dropped, year 1972 for RFC 3164), so senders in other zones would be shifted.
- **A background service that receives while the app is closed**: a second program per OS to install and update; left for later.

## Consequences

- The app opens a network port for the first time. Firewalls may ask when listening on all interfaces (Windows Defender Firewall; macOS when its application firewall is on, again with each unsigned build).
- New dependencies: `tonic`, `prost`, `opentelemetry-proto`, `rustls`. They must build on the Windows Cloud PC before UI work starts.
- Each OTLP record is on disk twice (readable line and sidecar JSON); the size limit counts both.
- Syslog's default ports are 5140 (UDP, TCP) rather than 514, which needs rights on Linux; 6514 for TLS.
- Metrics are received and answered as rejected with a message, so SDKs that send them do not retry forever; showing them is a later change.
- `CONTEXT.md` gains Receiver, Sender and Receiver Cache; This Computer, Live Log Space and Arrival Time mention them.

# 0038. Docker Logs Are Read Through The Docker Engine API On A Docker Device; The App Runs No `docker`

_Draft (change `docker-engine-source`, 2026-12-19): to be revised after its spike. Extends ADR-0032 and ADR-0033; reverses nothing._

## Context

Containers running on the developer's own computer are a main place logs come from (Docker: 71.1% of Stack Overflow 2025 respondents, `docs/research/log-access-paths-by-connection-type.md`). ADR-0032 says the app runs no command on this computer, so today `docker logs -f` reaches the app only through `| tee file`: each container needs a terminal of its own, lines take an Arrival Time instead of Docker's own time, and a restart is not seen.

The Docker Engine serves an HTTP API on a local socket (`/var/run/docker.sock` on Linux, `~/.docker/run/docker.sock` with Docker Desktop on macOS, the named pipe `//./pipe/docker_engine` on Windows). It lists containers, streams a container's log with Docker's timestamp and its stream (stdout or stderr) on each frame, and streams events such as a container starting. Whoever reaches that socket has root on the machine.

## Decision

**Docker is a Connection Type of a Device.** A Docker Device holds a Docker Endpoint (`unix://` or `npipe://`). The user adds it with Add Device, as any Device; the app never saves one by itself. Add Device suggests "Docker on This Mac" and fills in the local socket it finds. This Computer stays a place that only reads files.

**The app speaks the Engine API and never runs `docker`.** It does not start Docker Desktop either. As with the adb server (ADR-0033), the app talks to a program the user already runs, over its local socket.

**Read only.** The client has only `GET` endpoints: ping, version, list containers, inspect a container, logs, events. A test fails on any other method. It keeps no environment variable, mount or other configuration of a container. A Docker Device has no Device Shell, Terminal or Terminal Command. An agent with "Allow devices" and "Agents may use this Device" may connect, list and follow, and nothing else.

**A Container Log keeps Docker's time in its line.** Lines are read with `timestamps=1` and stored as `docker logs --timestamps` prints them; the built-in Log Format "Docker" reads the prefix as TIMESTAMP. A Container Log never takes an Arrival Time.

**No merge by time with other sources.** Docker writes UTC, while the app compares times as written and corrects no timezone (L8). A Live Log Space of Container Logs only may use every Row Order; one that mixes Container Logs with other sources has Received and File only, and Time is greyed with the reason.

**A Container Log is known by the container's name; each start is a Run.** Recreating a container under the same name goes on in the same source with a Break; each start opens a new Generation, numbered from 1 again, with a Break that gives the previous exit code. Docker keeps the log, so a Container Log follows rule 44, catches up by time when its tab is shown again, and has Load more back to the container's creation.

**Only local endpoints for now.** `ssh://` and `tcp://` endpoints are refused with a pointer to an SSH Device and `docker logs -f --timestamps`. A later change may open the remote socket through an SSH Device. The endpoint is a value handed to the client, so that change adds only a kind of endpoint.

## Considered Options

- **A source of This Computer, with no Device**: shorter in the picker, but This Computer would need Settings, a connection state and an agent switch, against ADR-0032.
- **Let the app run `docker logs -f`**: one process per container, PATH problems when the app starts from Finder, and a command on this computer is what ADR-0032 removed.
- **The `bollard` crate**: complete and async, but brings every write endpoint, so "read only" would be a convention, not a fact of the code. It may be wrapped behind the same six functions if the hand-written client grows past a few hundred lines.
- **Kubernetes in the same change**: cloud kubeconfigs get their token by running a credential program on this computer. Left out.

## Consequences

- A small HTTP/1.1 client over Unix sockets and named pipes in `log_core/src/docker/`, tested against a fake engine that replays recorded bytes, and against a real Docker in env-gated tests.
- Without Docker running, or on a Windows Cloud PC that cannot run Docker Desktop, the app says so in one sentence and offers nothing to start.
- Seeing Docker and a server log merged by time needs a later way to say each source's timezone; until then they are side by side in Received order.
- Podman's compatible socket may work but is not promised.

//! The first hop of a Server reached through a Proxy (ADR-0045): a TCP connection to a SOCKS5,
//! SOCKS4/4a or HTTP CONNECT proxy and the handshake that makes it a connection to the Server.
//! After the handshake the stream is the SSH connection. An error carries the proxy's own reply.

use super::server::{ProxyKind, ProxySpec};
use std::net::{IpAddr, Ipv4Addr};
use tokio::io::{AsyncRead, AsyncReadExt, AsyncWrite, AsyncWriteExt};
use tokio::net::TcpStream;

/// Opens the connection to `host:port` through `spec`.
pub async fn connect(spec: &ProxySpec, password: Option<&str>, host: &str, port: u16) -> Result<TcpStream, String> {
    let mut tcp = TcpStream::connect((spec.host.as_str(), spec.port)).await.map_err(|e| format!("Proxy {}: {}", spec.address(), crate::fail::describe(&e)))?;
    let _ = tcp.set_nodelay(true);
    handshake(&mut tcp, spec, password, host, port).await?;
    Ok(tcp)
}

/// The proxy handshake on an open stream to the proxy.
pub async fn handshake<S>(s: &mut S, spec: &ProxySpec, password: Option<&str>, host: &str, port: u16) -> Result<(), String>
where
    S: AsyncRead + AsyncWrite + Unpin,
{
    let refused = |why: &str| format!("Proxy {} refused: {why}", spec.address());
    let io = |e: std::io::Error| format!("Proxy {}: {}", spec.address(), crate::fail::describe(&e));
    match spec.kind {
        ProxyKind::Socks5 => socks5(s, spec, password, host, port, &refused, &io).await,
        ProxyKind::Socks4 => socks4(s, spec, host, port, &refused, &io).await,
        ProxyKind::Http => http(s, spec, password, host, port, &refused, &io).await,
    }
}

async fn socks5<S>(
    s: &mut S,
    spec: &ProxySpec,
    password: Option<&str>,
    host: &str,
    port: u16,
    refused: &(dyn Fn(&str) -> String + Sync),
    io: &(dyn Fn(std::io::Error) -> String + Sync),
) -> Result<(), String>
where
    S: AsyncRead + AsyncWrite + Unpin,
{
    let with_auth = !spec.user.is_empty();
    let hello: &[u8] = if with_auth { &[5, 2, 0, 2] } else { &[5, 1, 0] };
    s.write_all(hello).await.map_err(io)?;
    let mut reply = [0u8; 2];
    s.read_exact(&mut reply).await.map_err(io)?;
    if reply[0] != 5 {
        return Err(refused("not a SOCKS5 server"));
    }
    match reply[1] {
        0 => {}
        2 if with_auth => {
            let (user, pass) = (spec.user.as_bytes(), password.unwrap_or("").as_bytes());
            if user.len() > 255 || pass.len() > 255 {
                return Err(refused("user or password longer than 255 bytes"));
            }
            let mut msg = vec![1, user.len() as u8];
            msg.extend_from_slice(user);
            msg.push(pass.len() as u8);
            msg.extend_from_slice(pass);
            s.write_all(&msg).await.map_err(io)?;
            let mut status = [0u8; 2];
            s.read_exact(&mut status).await.map_err(io)?;
            if status[1] != 0 {
                return Err(refused("authentication failed"));
            }
        }
        0xFF => return Err(refused("no acceptable authentication method")),
        m => return Err(refused(&format!("unsupported authentication method {m}"))),
    }
    let mut req = vec![5, 1, 0];
    match host.parse::<IpAddr>() {
        Ok(IpAddr::V4(ip)) => {
            req.push(1);
            req.extend_from_slice(&ip.octets());
        }
        Ok(IpAddr::V6(ip)) => {
            req.push(4);
            req.extend_from_slice(&ip.octets());
        }
        Err(_) => {
            if host.len() > 255 {
                return Err(refused("host name longer than 255 bytes"));
            }
            req.push(3);
            req.push(host.len() as u8);
            req.extend_from_slice(host.as_bytes());
        }
    }
    req.extend_from_slice(&port.to_be_bytes());
    s.write_all(&req).await.map_err(io)?;
    let mut head = [0u8; 4];
    s.read_exact(&mut head).await.map_err(io)?;
    if head[1] != 0 {
        let why = match head[1] {
            1 => "general failure",
            2 => "connection not allowed by ruleset",
            3 => "network unreachable",
            4 => "host unreachable",
            5 => "connection refused",
            6 => "TTL expired",
            7 => "command not supported",
            8 => "address type not supported",
            _ => "unknown error",
        };
        return Err(refused(why));
    }
    // The bound address is read and dropped, so the SSH banner is the next byte.
    let rest = match head[3] {
        1 => 4 + 2,
        4 => 16 + 2,
        3 => {
            let mut len = [0u8; 1];
            s.read_exact(&mut len).await.map_err(io)?;
            len[0] as usize + 2
        }
        _ => return Err(refused("unknown address type in its reply")),
    };
    let mut skip = vec![0u8; rest];
    s.read_exact(&mut skip).await.map_err(io)?;
    Ok(())
}

async fn socks4<S>(
    s: &mut S,
    spec: &ProxySpec,
    host: &str,
    port: u16,
    refused: &(dyn Fn(&str) -> String + Sync),
    io: &(dyn Fn(std::io::Error) -> String + Sync),
) -> Result<(), String>
where
    S: AsyncRead + AsyncWrite + Unpin,
{
    let mut req = vec![4, 1];
    req.extend_from_slice(&port.to_be_bytes());
    let literal = host.parse::<Ipv4Addr>().ok();
    match literal {
        Some(ip) => req.extend_from_slice(&ip.octets()),
        // SOCKS4a: 0.0.0.x, and the name after the user.
        None => req.extend_from_slice(&[0, 0, 0, 1]),
    }
    req.extend_from_slice(spec.user.as_bytes());
    req.push(0);
    if literal.is_none() {
        req.extend_from_slice(host.as_bytes());
        req.push(0);
    }
    s.write_all(&req).await.map_err(io)?;
    let mut reply = [0u8; 8];
    s.read_exact(&mut reply).await.map_err(io)?;
    match reply[1] {
        0x5A => Ok(()),
        0x5B => Err(refused("request rejected or failed")),
        0x5C => Err(refused("cannot reach the identd of this computer")),
        0x5D => Err(refused("identd does not match the user")),
        c => Err(refused(&format!("unknown reply {c}"))),
    }
}

async fn http<S>(
    s: &mut S,
    spec: &ProxySpec,
    password: Option<&str>,
    host: &str,
    port: u16,
    refused: &(dyn Fn(&str) -> String + Sync),
    io: &(dyn Fn(std::io::Error) -> String + Sync),
) -> Result<(), String>
where
    S: AsyncRead + AsyncWrite + Unpin,
{
    let target = if host.contains(':') { format!("[{host}]:{port}") } else { format!("{host}:{port}") };
    let mut req = format!("CONNECT {target} HTTP/1.1\r\nHost: {target}\r\n");
    if !spec.user.is_empty() {
        let token = base64(format!("{}:{}", spec.user, password.unwrap_or("")).as_bytes());
        req.push_str(&format!("Proxy-Authorization: Basic {token}\r\n"));
    }
    req.push_str("\r\n");
    s.write_all(req.as_bytes()).await.map_err(io)?;
    // Byte by byte up to the blank line: what follows is the SSH banner, not ours to read.
    let mut head = Vec::new();
    let mut byte = [0u8; 1];
    while !head.ends_with(b"\r\n\r\n") {
        if head.len() > 16 * 1024 {
            return Err(refused("a reply with no end"));
        }
        let n = s.read(&mut byte).await.map_err(io)?;
        if n == 0 {
            return Err(refused("closed the connection"));
        }
        head.push(byte[0]);
    }
    let text = String::from_utf8_lossy(&head);
    let status = text.lines().next().unwrap_or("").trim();
    let mut parts = status.splitn(2, ' ');
    let (version, rest) = (parts.next().unwrap_or(""), parts.next().unwrap_or("").trim());
    if !version.starts_with("HTTP/") {
        return Err(refused("not an HTTP proxy"));
    }
    if rest.starts_with('2') {
        Ok(())
    } else {
        Err(refused(if rest.is_empty() { status } else { rest }))
    }
}

/// Standard base64 with padding (the Basic credentials).
fn base64(bytes: &[u8]) -> String {
    const T: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";
    let mut out = String::new();
    for chunk in bytes.chunks(3) {
        let n = (u32::from(chunk[0]) << 16) | (u32::from(*chunk.get(1).unwrap_or(&0)) << 8) | u32::from(*chunk.get(2).unwrap_or(&0));
        out.push(T[(n >> 18) as usize & 63] as char);
        out.push(T[(n >> 12) as usize & 63] as char);
        out.push(if chunk.len() > 1 { T[(n >> 6) as usize & 63] as char } else { '=' });
        out.push(if chunk.len() > 2 { T[n as usize & 63] as char } else { '=' });
    }
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    fn spec(kind: ProxyKind, user: &str) -> ProxySpec {
        ProxySpec { kind, host: "proxy.corp".into(), port: 1080, user: user.into() }
    }

    #[test]
    fn base64_pads() {
        assert_eq!(base64(b"user:pass"), "dXNlcjpwYXNz");
        assert_eq!(base64(b"a"), "YQ==");
        assert_eq!(base64(b"ab"), "YWI=");
    }

    #[tokio::test]
    async fn socks5_without_auth_asks_for_the_host_by_name() {
        let (mut client, mut server) = tokio::io::duplex(1024);
        let proxy = tokio::spawn(async move {
            let mut hello = [0u8; 3];
            server.read_exact(&mut hello).await.unwrap();
            assert_eq!(hello, [5, 1, 0]);
            server.write_all(&[5, 0]).await.unwrap();
            let mut req = vec![0u8; 4 + 1 + "web1.lan".len() + 2];
            server.read_exact(&mut req).await.unwrap();
            assert_eq!(&req[..5], &[5, 1, 0, 3, 8]);
            assert_eq!(&req[5..13], b"web1.lan");
            assert_eq!(&req[13..], &22u16.to_be_bytes());
            server.write_all(&[5, 0, 0, 1, 127, 0, 0, 1, 0, 0]).await.unwrap();
            server.write_all(b"SSH-2.0-test\r\n").await.unwrap();
        });
        handshake(&mut client, &spec(ProxyKind::Socks5, ""), None, "web1.lan", 22).await.unwrap();
        let mut banner = [0u8; 12];
        client.read_exact(&mut banner).await.unwrap();
        assert_eq!(&banner, b"SSH-2.0-test", "the bound address was consumed, the banner is next");
        proxy.await.unwrap();
    }

    #[tokio::test]
    async fn socks5_with_user_and_password() {
        let (mut client, mut server) = tokio::io::duplex(1024);
        let proxy = tokio::spawn(async move {
            let mut hello = [0u8; 4];
            server.read_exact(&mut hello).await.unwrap();
            assert_eq!(hello, [5, 2, 0, 2]);
            server.write_all(&[5, 2]).await.unwrap();
            let mut auth = vec![0u8; 1 + 1 + 3 + 1 + 4];
            server.read_exact(&mut auth).await.unwrap();
            assert_eq!(auth, [&[1u8, 3][..], b"bob", &[4], b"pass"].concat());
            server.write_all(&[1, 0]).await.unwrap();
            let mut req = vec![0u8; 10];
            server.read_exact(&mut req).await.unwrap();
            assert_eq!(&req[..4], &[5, 1, 0, 1], "an IPv4 literal goes as an address");
            server.write_all(&[5, 0, 0, 1, 0, 0, 0, 0, 0, 0]).await.unwrap();
        });
        handshake(&mut client, &spec(ProxyKind::Socks5, "bob"), Some("pass"), "10.0.1.9", 22).await.unwrap();
        proxy.await.unwrap();
    }

    #[tokio::test]
    async fn socks5_refusals_carry_the_proxys_reason() {
        let (mut client, mut server) = tokio::io::duplex(1024);
        tokio::spawn(async move {
            let mut buf = [0u8; 3];
            server.read_exact(&mut buf).await.unwrap();
            server.write_all(&[5, 0]).await.unwrap();
            let mut req = vec![0u8; 10];
            server.read_exact(&mut req).await.unwrap();
            server.write_all(&[5, 5, 0, 1, 0, 0, 0, 0, 0, 0]).await.unwrap();
        });
        let e = handshake(&mut client, &spec(ProxyKind::Socks5, ""), None, "10.0.1.9", 22).await.unwrap_err();
        assert_eq!(e, "Proxy proxy.corp:1080 refused: connection refused");
    }

    #[tokio::test]
    async fn socks4a_sends_the_name_after_the_user() {
        let (mut client, mut server) = tokio::io::duplex(1024);
        let proxy = tokio::spawn(async move {
            let mut req = vec![0u8; 2 + 2 + 4 + 3 + 1 + 4 + 1];
            server.read_exact(&mut req).await.unwrap();
            assert_eq!(&req[..2], &[4, 1]);
            assert_eq!(&req[4..8], &[0, 0, 0, 1]);
            assert_eq!(&req[8..], b"bob\0host\0");
            server.write_all(&[0, 0x5A, 0, 0, 0, 0, 0, 0]).await.unwrap();
        });
        handshake(&mut client, &spec(ProxyKind::Socks4, "bob"), None, "host", 22).await.unwrap();
        proxy.await.unwrap();
    }

    #[tokio::test]
    async fn http_connect_with_basic_auth_and_a_refusal() {
        let (mut client, mut server) = tokio::io::duplex(4096);
        let proxy = tokio::spawn(async move {
            let mut head = Vec::new();
            let mut b = [0u8; 1];
            while !head.ends_with(b"\r\n\r\n") {
                server.read_exact(&mut b).await.unwrap();
                head.push(b[0]);
            }
            let text = String::from_utf8(head).unwrap();
            assert!(text.starts_with("CONNECT web1.lan:22 HTTP/1.1\r\n"), "{text}");
            assert!(text.contains("Proxy-Authorization: Basic dXNlcjpwYXNz\r\n"), "{text}");
            server.write_all(b"HTTP/1.1 200 Connection established\r\n\r\nSSH-2.0-x\r\n").await.unwrap();
        });
        let mut s = spec(ProxyKind::Http, "user");
        s.port = 8080;
        handshake(&mut client, &s, Some("pass"), "web1.lan", 22).await.unwrap();
        let mut banner = [0u8; 9];
        client.read_exact(&mut banner).await.unwrap();
        assert_eq!(&banner, b"SSH-2.0-x", "nothing past the blank line was read");
        proxy.await.unwrap();

        let (mut client, mut server) = tokio::io::duplex(4096);
        tokio::spawn(async move {
            let mut sink = vec![0u8; 512];
            let _ = server.read(&mut sink).await;
            server.write_all(b"HTTP/1.1 407 Proxy Authentication Required\r\nProxy-Authenticate: Basic\r\n\r\n").await.unwrap();
        });
        let mut s = spec(ProxyKind::Http, "");
        s.host = "proxy.corp".into();
        s.port = 8080;
        let e = handshake(&mut client, &s, None, "web1.lan", 22).await.unwrap_err();
        assert_eq!(e, "Proxy proxy.corp:8080 refused: 407 Proxy Authentication Required");
    }
}

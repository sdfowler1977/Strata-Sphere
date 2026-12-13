use super::*;
use std::io::{Read, Write};
use std::net::{SocketAddr, TcpStream};
const MAX: usize = 1024 * 1024;
pub fn private(a: SocketAddr) -> bool {
    match a {
        SocketAddr::V4(v) => {
            let ip = v.ip();
            v.port() != 0
                && (ip.is_private()
                    || ip.is_loopback()
                    || matches!(ip.octets(), [100, 64..=127, _, _]))
        }
        _ => false,
    }
}
pub fn decode(code: &str) -> Result<(SocketAddr, [u8; 32])> {
    let (addr, key) = code
        .trim()
        .strip_prefix("sphere1://")
        .and_then(|x| x.split_once('/'))
        .ok_or("Paste the complete connection code from Strata-Sphere.")?;
    let addr: SocketAddr = addr.parse().map_err(|_| "Invalid host address.")?;
    if !private(addr) || key.len() != 64 || !key.bytes().all(|b| b.is_ascii_hexdigit()) {
        return Err("Use a connection code for a private LAN or Tailscale computer.".into());
    }
    let mut bytes = [0; 32];
    for (i, b) in bytes.iter_mut().enumerate() {
        *b =
            u8::from_str_radix(&key[2 * i..2 * i + 2], 16).map_err(|_| "Invalid connection key")?;
    }
    Ok((addr, bytes))
}
fn send(sock: &mut TcpStream, key: &[u8; 32], bytes: &[u8]) -> Result<()> {
    if bytes.len() > MAX - 28 {
        return Err("Reply too large".into());
    }
    let packet = crypto::seal(bytes, key)?;
    sock.write_all(&(packet.len() as u32).to_be_bytes())
        .map_err(io)?;
    sock.write_all(&packet).map_err(io)
}
fn read(sock: &mut TcpStream, key: &[u8; 32], limit: usize) -> Result<Vec<u8>> {
    let mut len = [0; 4];
    sock.read_exact(&mut len).map_err(io)?;
    let n = u32::from_be_bytes(len) as usize;
    if !(28..=limit).contains(&n) {
        return Err("Invalid encrypted frame length".into());
    }
    let mut bytes = vec![0; n];
    sock.read_exact(&mut bytes).map_err(io)?;
    crypto::open(&bytes, key)
        .map_err(|_| "Could not verify this computer. Check the saved link code.".into())
}
fn timed(sock: &TcpStream, seconds: u64) -> Result<()> {
    let wait = Some(Duration::from_secs(seconds));
    sock.set_read_timeout(wait).map_err(io)?;
    sock.set_write_timeout(wait).map_err(io)?;
    sock.set_nodelay(true).map_err(io)
}
fn handshake(addr: SocketAddr, key: &[u8; 32], wait: u64) -> Result<(TcpStream, Vec<u8>)> {
    let mut sock = TcpStream::connect_timeout(&addr, Duration::from_secs(wait)).map_err(|e| {
        format!("Computer unreachable. Check Tailscale or LAN and start the companion. {e}")
    })?;
    timed(&sock, wait)?;
    let challenge = read(&mut sock, key, 96)?;
    if challenge.len() != 20 || !challenge.starts_with(b"SS01") {
        return Err("Unexpected companion version".into());
    }
    timed(&sock, 28)?;
    Ok((sock, challenge))
}
#[cfg(any(target_os = "android", test))]
pub(super) fn connect(code: &str, devices: &[Json]) -> Result<(TcpStream, Vec<u8>)> {
    let (saved, key) = decode(code)?;
    let mut routes = devices
        .iter()
        .filter(|v| discovery::matches(code, v))
        .filter_map(|v| t(v, "address").parse::<SocketAddr>().ok())
        .filter(|a| private(*a))
        .collect::<Vec<_>>();
    routes.sort_by_key(|a| {
        (
            matches!(a.ip(),std::net::IpAddr::V4(ip) if ip.octets()[0]==100),
            *a != saved,
        )
    });
    routes.dedup();
    routes.retain(|a| *a != saved);
    routes.truncate(3);
    let lan = matches!(saved.ip(),std::net::IpAddr::V4(ip) if ip.is_private());
    if lan {
        routes.insert(0, saved)
    } else {
        routes.push(saved)
    }
    let mut last = String::new();
    for addr in routes {
        match handshake(addr, &key, if addr == saved { 6 } else { 2 }) {
            Ok(v) => return Ok(v),
            Err(e) => {
                if addr == saved {
                    last = e
                }
            }
        }
    }
    Err(last)
}
pub fn request(code: &str, command: &Json) -> Result<Json> {
    let (_addr, key) = decode(code)?;
    #[cfg(target_os = "android")]
    let (mut sock, challenge) = connect(
        code,
        discovery::nearby()
            .array()
            .map(Vec::as_slice)
            .unwrap_or(&[]),
    )?;
    #[cfg(not(target_os = "android"))]
    let (mut sock, challenge) = handshake(_addr, &key, 6)?;
    match t(command, "op") {
        "pickFolder" => timed(&sock, 310)?,
        "autoTune" | "startTune" | "presetAction" | "useModelsFolder" => timed(&sock, 110)?,
        _ => timed(&sock, 30)?,
    }
    let id = nonce()?;
    let req = obj(vec![
        ("query", command.clone()),
        ("id", s(&id)),
        ("challenge", s(&hex(&challenge))),
    ]);
    let bytes = req.string();
    if bytes.len() > 65000 {
        return Err("Message exceeds 65 KB".into());
    }
    send(&mut sock, &key, bytes.as_bytes())?;
    let bytes = read(&mut sock, &key, MAX)
        .map_err(|e| format!("Reply interrupted. Check status before repeating an action. {e}"))?;
    let reply = parse(std::str::from_utf8(&bytes).map_err(|_| "Invalid reply")?)?;
    if t(&reply, "reply") != id {
        return Err("Mismatched response".into());
    }
    if let Ok(e) = field(&reply, "error") {
        return Err(e.to_string());
    }
    Ok(reply.get("result")?.clone())
}
#[cfg(not(target_os = "android"))]
pub fn answer(
    mut sock: TcpStream,
    key: &[u8; 32],
    handle: impl FnOnce(&Json) -> Result<Json>,
) -> Result<()> {
    timed(&sock, 8)?;
    let mut challenge = b"SS01".to_vec();
    challenge.extend(crypto::random_bytes(16)?);
    send(&mut sock, key, &challenge)?;
    let bytes = read(&mut sock, key, 65536)?;
    let req = parse(std::str::from_utf8(&bytes).map_err(|_| "Invalid query")?)?;
    if t(&req, "challenge") != hex(&challenge) || t(&req, "id").len() != 32 {
        return Err("Stale request".into());
    }
    let id = field(&req, "id")?;
    let mut reply = obj(vec![("reply", s(id))]);
    match handle(req.get("query")?) {
        Ok(data) => put(&mut reply, "result", data),
        Err(e) => put(&mut reply, "error", s(&short(&e, 600))),
    }
    let mut body = reply.string();
    if body.len() > MAX - 28 {
        body = obj(vec![
            ("reply", s(id)),
            ("error", s("The host returned more than 1 MiB.")),
        ])
        .string()
    }
    send(&mut sock, key, body.as_bytes())
}

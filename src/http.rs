use super::*;
use std::io::{BufRead, BufReader, Read, Write};
use std::net::{SocketAddr, TcpStream};
const LIMIT: usize = 8 * 1024 * 1024;
pub struct Body {
    reader: BufReader<TcpStream>,
    left: usize,
    chunked: bool,
    first: bool,
    limit: usize,
}
fn line(r: &mut impl BufRead) -> Result<String> {
    let mut out = String::new();
    r.take(8193).read_line(&mut out).map_err(io)?;
    if out.len() > 8192 || !out.ends_with('\n') {
        return Err("Invalid Strata HTTP header".into());
    }
    Ok(out.trim_end().to_owned())
}
impl Body {
    pub fn next(&mut self) -> Result<Option<Vec<u8>>> {
        if self.chunked && self.left == 0 {
            if !self.first && !line(&mut self.reader)?.is_empty() {
                return Err("Invalid HTTP framing".into());
            }
            self.first = false;
            let size = line(&mut self.reader)?;
            self.left = usize::from_str_radix(size.split(';').next().unwrap_or("").trim(), 16)
                .map_err(|_| "Invalid chunk size")?;
            if self.left > self.limit {
                return Err("Strata chunk too large".into());
            }
        }
        if self.left == 0 {
            return Ok(None);
        }
        let mut block = vec![0; self.left.min(16384)];
        let n = self.reader.read(&mut block).map_err(io)?;
        if n == 0 {
            if self.left != usize::MAX {
                return Err("Strata closed an incomplete response".into());
            }
            return Ok(None);
        }
        if self.left != usize::MAX {
            self.left -= n
        }
        block.truncate(n);
        Ok(Some(block))
    }
    fn all(&mut self) -> Result<Json> {
        let mut raw = Vec::new();
        while let Some(bytes) = self.next()? {
            if raw.len() + bytes.len() > self.limit {
                return Err("Strata reply exceeds the host response size limit".into());
            }
            raw.extend(bytes);
        }
        if raw.is_empty() {
            return Ok(Null);
        }
        parse(std::str::from_utf8(&raw).map_err(|_| "Invalid Strata data")?)
    }
}
pub fn open(port: u16, method: &str, path: &str, data: &Json, stream: bool) -> Result<Body> {
    open_revision(port, method, path, data, stream, None)
}
pub fn save_chat(port: u16, path: &str, data: &Json, rev: u64) -> Result<Json> {
    open_revision(port, "PUT", path, data, false, Some(rev))?.all()
}
fn open_revision(
    port: u16,
    method: &str,
    path: &str,
    data: &Json,
    stream: bool,
    rev: Option<u64>,
) -> Result<Body> {
    let revision = rev
        .map(|v| format!("X-Strata-Base-Rev: {v}\r\n"))
        .unwrap_or_default();
    if !path.starts_with("/api/") || !path.bytes().all(|b| b.is_ascii_graphic()) {
        return Err("Invalid Strata route".into());
    }
    let addr = SocketAddr::from(([127, 0, 0, 1], port));
    let mut sock = TcpStream::connect_timeout(&addr, Duration::from_secs(3)).map_err(|_| {
        format!("Companion online. Open the Strata desktop app and check its host port ({port}).")
    })?;
    sock.set_read_timeout(Some(Duration::from_secs(
        if path == "/api/workspaces/pick" || path == "/api/native/models-folder/plan" {
            300
        } else if stream {
            180
        } else if path.contains("/tune/") {
            45
        } else {
            12
        },
    )))
    .map_err(io)?;
    sock.set_write_timeout(Some(Duration::from_secs(5)))
        .map_err(io)?;
    let content = if method == "GET" {
        String::new()
    } else {
        data.string()
    };
    write!(sock,"{method} {path} HTTP/1.1\r\nHost: {addr}\r\nX-Strata-Client: strata-sphere\r\n{revision}Accept: application/json, application/x-ndjson\r\nConnection: close\r\nContent-Type: application/json\r\nContent-Length: {}\r\n\r\n{content}",content.len()).map_err(io)?;
    let mut reader = BufReader::new(sock);
    let status = line(&mut reader)?
        .split_whitespace()
        .nth(1)
        .and_then(|n| n.parse::<u16>().ok())
        .ok_or("Invalid Strata response")?;
    let mut chunked = false;
    let mut left = usize::MAX;
    for i in 0..=100 {
        let l = line(&mut reader)?;
        if l.is_empty() {
            break;
        }
        if i == 100 {
            return Err("Too many response headers".into());
        }
        if let Some((k, v)) = l.split_once(':') {
            if k.eq_ignore_ascii_case("Transfer-Encoding") {
                chunked = v.trim().eq_ignore_ascii_case("chunked")
            }
            if k.eq_ignore_ascii_case("Content-Length") {
                left = v.trim().parse().map_err(|_| "Invalid length")?
            }
        }
    }
    let mut body = Body {
        reader,
        chunked,
        left: if chunked { 0 } else { left },
        first: true,
        limit: if path.starts_with("/api/chats/") {
            256 * 1024 * 1024
        } else {
            LIMIT
        },
    };
    if !(200..300).contains(&status) {
        let err = body.all().unwrap_or(Null);
        let msg = [
            t(&err, "message"),
            t(&err, "error"),
            t(g(&err, "error"), "message"),
        ]
        .into_iter()
        .find(|x| !x.is_empty())
        .unwrap_or("Request rejected");
        return Err(format!("Strata {status} · {}", short(msg, 400)));
    }
    Ok(body)
}
pub fn call(port: u16, method: &str, path: &str, data: &Json) -> Result<Json> {
    open(port, method, path, data, false)?.all()
}

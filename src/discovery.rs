use super::*;
use std::net::{IpAddr, SocketAddr, UdpSocket};
const PORT: u16 = 38473;
fn tail(ip: IpAddr) -> bool {
    matches!(ip,IpAddr::V4(a) if matches!(a.octets(),[100,64..=127,_,_]))
}
#[cfg(not(target_os = "android"))]
fn mobile_peers() -> Vec<IpAddr> {
    let mut command = std::process::Command::new("tailscale");
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x08000000);
    }
    let Ok(r) = command.args(["status", "--json"]).output() else {
        return vec![];
    };
    let Ok(status) = parse(&String::from_utf8_lossy(&r.stdout)) else {
        return vec![];
    };
    let user = g(g(&status, "Self"), "UserID");
    let Obj(peers) = g(&status, "Peer") else {
        return vec![];
    };
    peers
        .iter()
        .filter(|(_, peer)| {
            user != &Null
                && g(peer, "UserID") == user
                && yes(peer, "Online")
                && t(peer, "OS") == "android"
        })
        .filter_map(|(_, peer)| {
            list(peer, "TailscaleIPs")
                .first()?
                .text()
                .ok()?
                .parse()
                .ok()
        })
        .filter(|ip| tail(*ip))
        .collect()
}
#[cfg(not(target_os = "android"))]
pub fn announce(addr: SocketAddr, identity: String) {
    if addr.ip().is_loopback() {
        return;
    }
    let _ = std::thread::Builder::new().spawn(move || {
        let name = std::env::var("COMPUTERNAME")
            .or_else(|_| std::fs::read_to_string("/etc/hostname"))
            .unwrap_or_else(|_| "Strata".into());
        let name = short(name.trim(), 55);
        let payload = obj(vec![
            ("protocol", s("sphere1")),
            ("identity", s(&identity)),
            ("name", s(&name)),
            ("port", s(&addr.port().to_string())),
        ])
        .string();
        let Ok(socket) = UdpSocket::bind(SocketAddr::new(addr.ip(), 0)) else {
            return;
        };
        let vpn = tail(addr.ip());
        if !vpn && socket.set_broadcast(true).is_err() {
            return;
        }
        let mut routes = vec![];
        for i in 0u64.. {
            if vpn && i % 15 == 0 {
                routes = mobile_peers()
            }
            if !vpn {
                routes = vec![std::net::Ipv4Addr::BROADCAST.into()]
            }
            for dest in &routes {
                let _ = socket.send_to(payload.as_bytes(), SocketAddr::new(*dest, PORT));
            }
            std::thread::sleep(Duration::from_secs(3))
        }
    });
}
#[cfg(target_os = "android")]
pub fn nearby() -> Json {
    use std::{
        collections::BTreeMap,
        sync::{Mutex, OnceLock},
        time::Instant,
    };
    static FOUND: OnceLock<Mutex<BTreeMap<SocketAddr, (Instant, String, String)>>> =
        OnceLock::new();
    static STARTED: OnceLock<()> = OnceLock::new();
    let table = FOUND.get_or_init(Default::default);
    STARTED.get_or_init(|| {
        let _ = std::thread::Builder::new().spawn(|| {
            let Ok(sock) = UdpSocket::bind(("0.0.0.0", PORT)) else {
                return;
            };
            let mut data = [0u8; 512];
            while let Ok((len, from)) = sock.recv_from(&mut data) {
                if !link::private(from) || len == data.len() {
                    continue;
                }
                let Ok(v) = parse(&String::from_utf8_lossy(&data[..len])) else {
                    continue;
                };
                let name = t(&v, "name");
                let identity = t(&v, "identity");
                if !identity.is_empty()
                    && (identity.len() != 24 || !identity.bytes().all(|c| c.is_ascii_hexdigit()))
                {
                    continue;
                }
                if t(&v, "protocol") != "sphere1"
                    || name.is_empty()
                    || name.len() > 80
                    || name.chars().any(char::is_control)
                {
                    continue;
                }
                let Ok(port) = t(&v, "port").parse::<u16>() else {
                    continue;
                };
                if port == 0 {
                    continue;
                }
                if let Ok(mut rows) = FOUND.get().unwrap().lock() {
                    rows.retain(|_, (time, _, _)| time.elapsed().as_secs() < 12);
                    if rows.len() < 128 {
                        rows.insert(
                            SocketAddr::new(from.ip(), port),
                            (Instant::now(), name.into(), identity.into()),
                        );
                    }
                }
            }
        });
    });
    let Ok(rows) = table.lock() else { return Null };
    Arr(rows
        .iter()
        .filter(|(_, v)| v.0.elapsed().as_secs() < 12)
        .map(|(addr, (_, name, identity))| {
            obj(vec![
                ("name", s(name)),
                ("identity", s(identity)),
                (
                    "route",
                    s(if tail(addr.ip()) { "Tailscale" } else { "LAN" }),
                ),
                ("address", s(&addr.to_string())),
            ])
        })
        .collect())
}

#[cfg(any(test, target_os = "android", feature = "jni-test"))]
pub fn matches(code: &str, d: &Json) -> bool {
    link::decode(code).is_ok_and(|(a, k)| {
        let tag = t(d, "identity");
        if tag.is_empty() {
            a.to_string() == t(d, "address")
        } else {
            tag == crypto::identity(&k)
        }
    })
}
#[cfg(any(test, target_os = "android", feature = "jni-test"))]
pub fn routes(peers: &[Json], devices: &[Json]) -> Vec<Json> {
    let mut out: Vec<Json> = Vec::new();
    for d in devices {
        if peers.iter().any(|v| matches(t(v, "code"), d)) {
            continue;
        }
        let tag = t(d, "identity");
        if let Some(row) = out
            .iter_mut()
            .find(|r| !tag.is_empty() && tag == t(r, "identity"))
        {
            if !t(row, "route").contains(t(d, "route")) {
                let label = format!("{} + {}", t(row, "route"), t(d, "route"));
                put(row, "route", s(&label))
            }
        } else {
            out.push(d.clone())
        }
    }
    out
}

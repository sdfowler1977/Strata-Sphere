use super::*;
use std::fs;
use std::io::Write;
use std::net::{SocketAddr, TcpListener};
use std::path::PathBuf;
use std::sync::{
    atomic::{AtomicUsize, Ordering},
    Arc,
};
fn path() -> Result<PathBuf> {
    let dir = if cfg!(windows) {
        "LOCALAPPDATA"
    } else {
        "HOME"
    };
    Ok(
        PathBuf::from(std::env::var_os(dir).ok_or("Missing user home")?)
            .join(".strata-sphere")
            .join("peer.key"),
    )
}
fn key() -> Result<[u8; 32]> {
    load_key(path()?)
}
fn load_key(file: PathBuf) -> Result<[u8; 32]> {
    if !file.exists() {
        let dir = file.parent().unwrap();
        fs::create_dir_all(dir).map_err(io)?;
        let mut opts = fs::OpenOptions::new();
        opts.write(true).create_new(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::{OpenOptionsExt, PermissionsExt};
            fs::set_permissions(dir, fs::Permissions::from_mode(0o700)).map_err(io)?;
            opts.mode(0o600);
        }
        let bytes = crypto::random_bytes(32)?;
        let mut out = opts.open(&file).map_err(io)?;
        out.write_all(&bytes).map_err(io)?;
        out.sync_all().map_err(io)?;
    }
    fs::read(file)
        .map_err(io)?
        .try_into()
        .map_err(|_| "Invalid saved key".into())
}
fn addr(a: &str) -> Result<SocketAddr> {
    let full = if a.contains(':') {
        a.to_owned()
    } else {
        format!("{a}:38472")
    };
    let v = full
        .parse()
        .map_err(|_| "Expected an IPv4 address with optional port")?;
    if !link::private(v) {
        return Err("Choose a private LAN or Tailscale address on this computer.".into());
    }
    Ok(v)
}
fn ask(prompt: &str) -> Result<String> {
    print!("{prompt} ");
    std::io::stdout().flush().map_err(io)?;
    let mut reply = String::new();
    if std::io::stdin().read_line(&mut reply).map_err(io)? == 0 {
        return Err("No console input".into());
    }
    Ok(reply.trim().to_owned())
}
fn routes() -> Vec<String> {
    let mut choices = vec![];
    for dest in ["100.100.100.100:53", "192.168.1.1:53", "10.0.0.1:53"] {
        if let Ok(sock) = std::net::UdpSocket::bind("0.0.0.0:0") {
            if sock.connect(dest).is_err() {
                continue;
            }
            if let Ok(a) = sock.local_addr() {
                let ip = a.ip().to_string();
                if link::private(a) && !a.ip().is_loopback() && !choices.contains(&ip) {
                    choices.push(ip)
                }
            }
        }
    }
    choices
}
fn interactive() -> Result<Vec<String>> {
    println!("Strata-Sphere · Private companion\nOpen Strata and keep this console running while using the phone.");
    let choices = routes();
    for (i, ip) in choices.iter().enumerate() {
        println!("  {}. {ip}", i + 1)
    }
    let bind = loop {
        let input = ask("Select a number or enter this computer's LAN or Tailscale IPv4 address.")?;
        let ip = input
            .parse::<usize>()
            .ok()
            .and_then(|n| n.checked_sub(1))
            .and_then(|i| choices.get(i))
            .unwrap_or(&input);
        if let Ok(a) = addr(ip) {
            break a.to_string();
        }
        println!(
            "Choose an address on this computer. Wildcards and public addresses are unavailable."
        )
    };
    let port = loop {
        let v = ask("Strata host port (press Enter for the desktop default, 47831)")?;
        if v.is_empty() || v.parse::<u16>().is_ok_and(|p| p > 0) {
            break v;
        }
    };
    Ok(vec!["serve".into(), bind, port])
}
pub fn run() -> Result<()> {
    let mut args = std::env::args().skip(1).collect::<Vec<_>>();
    let guided = args.is_empty();
    if guided {
        args = interactive()?;
    }
    let arg = |i: usize| args.get(i).map(String::as_str).unwrap_or("");
    let host_port = |i| {
        if arg(i).is_empty() {
            Ok(
                if http::call(47831, "GET", "/api/health", &Null).is_ok_and(|v| yes(&v, "ok")) {
                    47831
                } else if http::call(8791, "GET", "/api/health", &Null).is_ok_and(|v| yes(&v, "ok"))
                {
                    8791
                } else {
                    47831
                },
            )
        } else {
            arg(i)
                .parse::<u16>()
                .map_err(|_| "Invalid Strata host port".to_string())
        }
    };
    match arg(0){
 "pair"=>{let bind=addr(arg(1))?;println!("sphere1://{bind}/{}",hex(&key()?));}
 "probe"=>{let host=host::Host::new(host_port(1)?);for action in ["models","monitor","chats","tools"]{
     let r=host.handle(&obj(vec![("op",s(action))]))?;
     println!("{action} OK ({} bytes)",r.string().len())
 }}
 "request"=>{let code=std::env::var("SPHERE_LINK").map_err(|_|"Set SPHERE_LINK privately first.")?;
     let mut raw=String::new();std::io::stdin().read_line(&mut raw).map_err(io)?;
     println!("{}",link::request(&code,&parse(&raw)?)?.string())}
 "serve"=>{
    let mut addresses=arg(1).split(',').map(addr).collect::<Result<Vec<_>>>()?;
    addresses.sort_unstable();
    addresses.dedup();
    let port=host_port(2)?;
    let mut listeners=Vec::new();
    for bind in addresses{
        match TcpListener::bind(bind){
            Ok(sock)=>listeners.push((bind,Some(sock))),
            Err(e) if e.kind()==std::io::ErrorKind::AddrNotAvailable=>{
                eprintln!("A private network is not yet available. Retrying in the background.");
                listeners.push((bind,None));
            }
            Err(e)=>return Err(io(e)),
        }
    }
    let bind=listeners[0].0;
    let key=key()?;
    let history=path()?.with_file_name("history");
    let host=host::Host::persistent(port,history,load_key(path()?.with_file_name("history.key"))?)?;
    let count=Arc::new(AtomicUsize::new(0));
    if listeners.iter().all(|(_,sock)|sock.is_none()){return Err("No selected private network address is available.".into())}
    for (address,_) in listeners.iter().filter(|(_,sock)|sock.is_some()){
        println!("Strata-Sphere · listening on private port {} · Strata localhost:{port}",address.port());
    }
    if guided{
       match http::call(port,"GET","/api/health",&Null){
           Ok(v) if yes(&v,"ok")=>println!("Strata host is online."),
           _=>println!("Strata did not answer on port {port}. You can pair now and start Strata later.")
       }
       if ask("Type pair to reveal the private access code or press Enter to continue.")?.eq_ignore_ascii_case("pair"){
           println!("On Android, open the menu, choose Remote, then Pair a computer. Paste the full link into Private connection code and tap Verify & save. Anyone with this link can control this computer.\nsphere1://{bind}/{}",hex(&key));
       }
       println!("Listening. Close the window or press Ctrl+C to disconnect.");
    }else{println!("Run the pair command in a private terminal to show the connection code.");}
    std::thread::scope(|scope|{
      for (address,listener) in listeners{
        let host=host.clone();
        let count=count.clone();
        scope.spawn(move||{
          let sock=if let Some(sock)=listener{sock}else{loop{
              std::thread::sleep(Duration::from_secs(10));
              if let Ok(s)=TcpListener::bind(address){break s}
          }};
          discovery::announce(address,crypto::identity(&key));
          for stream in sock.incoming(){
       let Ok(stream)=stream else{continue};
       if !stream.peer_addr().is_ok_and(link::private){continue}
       if count.fetch_add(1,Ordering::SeqCst)>=32{count.fetch_sub(1,Ordering::SeqCst);continue}
       let (h,c)=(host.clone(),count.clone());
       let res=std::thread::Builder::new().spawn(move||{
           let _=link::answer(stream,&key,|q|h.handle(q));
           c.fetch_sub(1,Ordering::SeqCst);
       });
       if res.is_err(){count.fetch_sub(1,Ordering::SeqCst);}
          }
        });
      }
    });
 }
 _=>println!("Strata-Sphere\n  serve PRIVATE_IP[:38472][,OTHER_IP[:38472]] [STRATA_PORT]\n  pair PRIVATE_IP[:38472]\n  probe [STRATA_PORT]\n  request   (JSON on stdin, SPHERE_LINK in environment)")
 }
    Ok(())
}

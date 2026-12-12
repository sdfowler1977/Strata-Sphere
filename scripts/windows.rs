use std::os::windows::process::CommandExt;
use std::{
    env, io,
    net::UdpSocket,
    path::{Path, PathBuf},
    process::Command,
    thread,
    time::Duration,
};
#[cfg(setup)]
use std::{fs, io::Write};
type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;
const NO_CONSOLE: u32 = 0x08000000;
#[cfg(setup)]
const UPSTREAM: &[u8] = include_bytes!(env!("STRATA_INSTALLER"));
#[cfg(setup)]
const LAUNCHER: &[u8] = include_bytes!(env!("SPHERE_LAUNCHER"));
#[cfg(setup)]
const BRIDGE: &[u8] = include_bytes!(env!("SPHERE_COMPANION"));
fn programs() -> Result<PathBuf> {
    Ok(
        PathBuf::from(env::var_os("LOCALAPPDATA").ok_or("Windows user directory unavailable")?)
            .join("Programs"),
    )
}
fn runtime() -> Result<PathBuf> {
    Ok(programs()?
        .join("Strata-Sphere")
        .join(env!("SPHERE_VERSION")))
}
fn desktop() -> Result<PathBuf> {
    let base = programs()?.join("Strata");
    Ok(["strata-desktop.exe", "Strata.exe"]
        .iter()
        .map(|n| base.join(n))
        .find(|p| p.is_file())
        .ok_or("Strata desktop is missing from this account.")?)
}
#[cfg(setup)]
fn deposit(file: &Path, bytes: &[u8]) -> Result<()> {
    if file.exists() {
        if fs::read(file)? == bytes {
            return Ok(());
        }
        return Err(format!("Existing file differs. Preserved {}", file.display()).into());
    }
    fs::create_dir_all(file.parent().ok_or("Missing folder")?)?;
    let mut output = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(file)?;
    output.write_all(bytes)?;
    output.sync_all()?;
    drop(output);
    if fs::read(file)? != bytes {
        return Err("File verification failed.".into());
    }
    Ok(())
}
#[cfg(setup)]
fn replace_preview(file: &Path, bytes: &[u8]) -> Result<()> {
    if !file.exists() {
        return deposit(file, bytes);
    }
    if fs::read(file)? == bytes {
        return Ok(());
    }
    let staged = file.with_extension(format!("{}.tmp", std::process::id()));
    deposit(&staged, bytes)?;
    if let Err(e) = fs::rename(&staged, file) {
        let _ = fs::remove_file(&staged);
        return Err(format!("Close the previous Strata-Sphere console and try again. {e}").into());
    }
    Ok(())
}
#[cfg(setup)]
fn install() -> Result<()> {
    let root = runtime()?;
    let start = PathBuf::from(env::var_os("APPDATA").ok_or("Start menu unavailable")?)
        .join(r"Microsoft\Windows\Start Menu\Programs");
    if desktop().is_err() {
        if UPSTREAM.is_empty() {
            return Err("Install Strata Desktop for this Windows account first, or run the full Strata-Sphere setup.".into());
        }
        println!("Installing Strata for this Windows account...");
        let setup = root.join("Strata-0.2.29-windows-x64-setup.exe");
        deposit(&setup, UPSTREAM)?;
        let status = Command::new(&setup)
            .arg("/S")
            .creation_flags(NO_CONSOLE)
            .status()?;
        if !status.success() {
            return Err(format!("Strata setup stopped with {status}").into());
        }
        desktop()?;
    } else {
        println!("Keeping your installed copy of Strata.")
    }
    fs::create_dir_all(&start)?;
    let entry = start.join("Strata-Sphere.exe");
    replace_preview(&root.join("Strata-Sphere.exe"), BRIDGE)?;
    replace_preview(&entry, LAUNCHER)?;
    println!("Installed. You can reopen Strata-Sphere from the Windows Start menu.");
    Ok(())
}
fn addresses() -> Vec<String> {
    let mut result = Vec::new();
    for host in ["100.100.100.100:53", "192.168.1.1:53", "10.0.0.1:53"] {
        let Ok(s) = UdpSocket::bind("0.0.0.0:0") else {
            continue;
        };
        if s.connect(host).is_err() {
            continue;
        }
        let Ok(std::net::SocketAddr::V4(a)) = s.local_addr() else {
            continue;
        };
        if !a.ip().is_private() && !matches!(a.ip().octets(), [100, 64..=127, _, _]) {
            continue;
        }
        let ip = a.ip().to_string();
        if !result.contains(&ip) {
            result.push(ip)
        }
    }
    result
}
fn probe(app: &Path) -> bool {
    Command::new(app)
        .arg("probe")
        .creation_flags(NO_CONSOLE)
        .output()
        .is_ok_and(|v| v.status.success())
}
fn run() -> Result<()> {
    #[cfg(setup)]
    install()?;
    let app = runtime()?.join("Strata-Sphere.exe");
    if !app.is_file() {
        return Err("Reinstall the Strata-Sphere companion.".into());
    }
    if !probe(&app) {
        let gui = desktop()?;
        println!("Opening Strata...");
        Command::new(&gui)
            .current_dir(gui.parent().unwrap())
            .spawn()?;
        for _ in 0..25 {
            thread::sleep(Duration::from_secs(1));
            if probe(&app) {
                break;
            }
        }
    }
    if probe(&app) {
        println!("The Strata desktop host answered all four checks.")
    } else {
        println!("Strata is not answering yet. Keep it open and check the desktop host port.")
    }
    let routes = addresses();
    if routes.is_empty() {
        return Err("Connect to Tailscale or your private LAN and reopen Strata-Sphere.".into());
    }
    println!("Starting the companion on your private network. Close this console to stop it.");
    let mut child = Command::new(&app)
        .args(["serve", &routes.join(",")])
        .spawn()?;
    thread::sleep(Duration::from_secs(2));
    if let Some(code) = child.try_wait()? {
        return Err(
            format!("Companion exited with {code}. Check whether another copy is open.").into(),
        );
    }
    println!("On Android, open the menu and choose Remote. Tap Pair beside this computer.");
    println!("Type pair here and press Enter to show your private links. Anyone with a link can control this computer.");
    for line in io::stdin().lines() {
        if line?.trim().eq_ignore_ascii_case("pair") {
            for ip in &routes {
                let address: std::net::Ipv4Addr = ip.parse()?;
                let network = if address.is_private() {
                    "Local network"
                } else {
                    "Tailscale"
                };
                println!("{network}");
                if !Command::new(&app).args(["pair", ip]).status()?.success() {
                    return Err("Could not read the private link. Check the companion window and try again.".into());
                }
            }
            println!(
                "Paste one complete link into Private connection code, then tap Verify & save."
            );
            println!(
                "Choose Tailscale for use away from home if both devices are connected to it."
            );
        }
        if let Some(code) = child.try_wait()? {
            return Err(format!("Companion stopped with {code}").into());
        }
    }
    child.wait()?;
    Ok(())
}
fn main() {
    #[cfg(setup)]
    if let Some(dir) = env::args_os().nth(1).filter(|_| {
        env::args_os().nth(2).as_deref() == Some(std::ffi::OsStr::new("--check-package"))
    }) {
        let d = PathBuf::from(dir);
        for (name, data) in [
            ("strata.exe", UPSTREAM),
            ("launcher.exe", LAUNCHER),
            ("bridge.exe", BRIDGE),
        ] {
            deposit(&d.join(name), data).expect("Package verification failed");
        }
        println!("Package extracted for verification.");
        return;
    }
    if let Err(e) = run() {
        eprintln!("Strata-Sphere: {e}\nPress Enter to close.");
        let _ = io::stdin().read_line(&mut String::new());
        std::process::exit(1)
    }
}

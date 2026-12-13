include!("json.rs");
#[cfg(any(target_os = "android", feature = "jni-test"))]
mod android;
#[cfg(any(test,target_os="android",feature="jni-test"))]
mod updates;
mod crypto;
#[cfg(not(target_os = "android"))]
mod desktop;
mod discovery;
#[cfg(not(target_os = "android"))]
mod host;
#[cfg(not(target_os = "android"))]
mod http;
mod link;
#[cfg(any(test, target_os = "android", feature = "jni-test"))]
mod monitor;
#[cfg(any(test, target_os = "android", feature = "jni-test"))]
mod screen;

use std::time::Duration;
fn io(e: std::io::Error) -> String {
    e.to_string()
}
fn g<'a>(v: &'a Json, k: &str) -> &'a Json {
    v.get(k).unwrap_or(&Null)
}
fn t<'a>(v: &'a Json, k: &str) -> &'a str {
    g(v, k).text().unwrap_or("")
}
fn list<'a>(v: &'a Json, k: &str) -> &'a [Json] {
    g(v, k).array().map(Vec::as_slice).unwrap_or(&[])
}
fn put(v: &mut Json, k: &str, x: Json) {
    if let Obj(o) = v {
        o.insert(k.into(), x);
    }
}
fn yes(v: &Json, k: &str) -> bool {
    g(v, k) == &Bool(true)
}
fn select(v: &Json, keys: &[&str]) -> Json {
    obj(keys
        .iter()
        .filter_map(|&k| v.get(k).ok().map(|x| (k, x.clone())))
        .collect())
}
fn short(v: &str, n: usize) -> String {
    let mut c = v.chars();
    let mut s: String = c.by_ref().take(n).collect();
    if c.next().is_some() {
        s.push('…')
    }
    s
}
fn hex(v: &[u8]) -> String {
    v.iter().map(|b| format!("{b:02x}")).collect()
}
fn nonce() -> Result<String> {
    Ok(hex(&crypto::random_bytes(16)?))
}
#[cfg(not(target_os = "android"))]
fn main() {
    if let Err(e) = desktop::run() {
        eprintln!("Strata-Sphere · {e}");
        if std::env::args_os().len() == 1 {
            eprintln!("Press Enter to close.");
            let _ = std::io::stdin().read_line(&mut String::new());
        }
        std::process::exit(1)
    }
}
#[cfg(test)]
mod tests;

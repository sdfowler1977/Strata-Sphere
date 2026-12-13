use super::*;
const URL: &str = "https://github.com/sdfowler1977/Strata-Sphere/releases/download/";
pub(super) fn asset(feed: &Json) -> Result<Json> {
    if g(feed, "draft") != &Bool(false) || g(feed, "prerelease") != &Bool(false) {
        return Err("Expected a public Strata-Sphere release".into());
    }
    let tag = field(feed, "tag_name")?;
    if tag.is_empty()
        || !tag
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || b"._-".contains(&b))
        || matches!(tag, "." | "..")
    {
        return Err("Unexpected release tag".into());
    }
    let item = list(feed, "assets")
        .iter()
        .find(|v| t(v, "name") == "Strata-Sphere.apk")
        .ok_or("No Strata-Sphere APK in this release")?;
    let url = format!("{URL}{tag}/Strata-Sphere.apk");
    let sha = field(item, "digest")?
        .strip_prefix("sha256:")
        .ok_or("Missing APK digest")?;
    let size = g(item, "size")
        .string()
        .parse::<usize>()
        .unwrap_or_default();
    if t(item, "browser_download_url") != url
        || sha.len() != 64
        || !sha.bytes().all(|c| c.is_ascii_hexdigit())
        || size == 0
        || size > 256 * 1024 * 1024
    {
        return Err("Invalid Strata-Sphere release asset".into());
    }
    Ok(obj(vec![
        ("url", s(&url)),
        ("sha", s(&sha.to_ascii_lowercase())),
        ("size", g(item, "size").clone()),
    ]))
}
pub(super) fn validate(v: &Json) -> Result<Json> {
    if t(v, "package") != "io.stratasphere.mobile"
        || t(v, "installedSigner").len() != 64
        || t(v, "installedSigner") != t(v, "apkSigner")
    {
        return Err("The update must be signed by the installed Strata-Sphere publisher".into());
    }
    let number = |k: &str| {
        g(v, k)
            .string()
            .parse::<u64>()
            .map_err(|_| "Invalid APK version")
    };
    Ok(obj(vec![(
        "newer",
        Bool(number("proposed")? > number("installed")?),
    )]))
}

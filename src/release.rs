pub const CURRENT: &str = env!("CARGO_PKG_VERSION");
#[derive(Debug, PartialEq)]
pub struct Asset {
    pub version: String,
    pub path: String,
    pub digest: String,
    pub size: usize,
}
fn version(s: &str) -> Option<[u32; 3]> {
    let mut v = s.split('.');
    let mut out = [0; 3];
    for n in &mut out {
        let part = v.next()?;
        *n = part.parse().ok()?;
        if n.to_string() != part {
            return None;
        }
    }
    v.next().is_none().then_some(out)
}
pub fn latest(body: &[u8]) -> Result<Option<Asset>, ()> {
    let r: serde_json::Value = serde_json::from_slice(body).map_err(|_| ())?;
    if r["draft"] != false || r["prerelease"] != false {
        return Err(());
    }
    let tag = r["tag_name"].as_str().ok_or(())?;
    let ver = tag.strip_prefix('v').unwrap_or(tag);
    if version(ver).ok_or(())? <= version(CURRENT).ok_or(())? {
        return Ok(None);
    }
    let name = format!("Navaa-{ver}-Setup-x64.exe");
    let path = format!("/yasin1364/Navaa/releases/download/{tag}/{name}");
    let a = r["assets"]
        .as_array()
        .ok_or(())?
        .iter()
        .find(|a| a["name"] == name)
        .ok_or(())?;
    let size = a["size"].as_u64().ok_or(())? as usize;
    let digest = a["digest"]
        .as_str()
        .and_then(|v| v.strip_prefix("sha256:"))
        .ok_or(())?;
    if !(1024..=64 * 1024 * 1024).contains(&size)
        || a["browser_download_url"] != format!("https://github.com{path}")
        || digest.len() != 64
        || !digest.bytes().all(|c| c.is_ascii_hexdigit())
    {
        return Err(());
    }
    Ok(Some(Asset {
        version: ver.to_string(),
        path,
        digest: digest.to_ascii_lowercase(),
        size,
    }))
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn check_fixture_when_available() {
        if let Ok(path) = std::env::var("NAVAA_RELEASE_FIXTURE") {
            let body = std::fs::read(path).unwrap();
            assert_eq!(latest(&body), Ok(None));
        }
    }
    #[test]
    fn stable_only() {
        assert!(version("1.10.0") > version("1.9.9"));
        assert!(version("1.6.0-beta").is_none());
        for v in [CURRENT, "1.3.1"] {
            assert_eq!(
                latest(
                    serde_json::json!({"tag_name":v,"draft":false,"prerelease":false})
                        .to_string()
                        .as_bytes()
                ),
                Ok(None)
            );
        }
    }
    #[test]
    fn validate_asset() {
        let mut r = serde_json::json!({"draft":false,"prerelease":false,"tag_name":"v9.0.0","assets":[{"size":2000,"digest":format!("sha256:{}","a".repeat(64)),"name":"Navaa-9.0.0-Setup-x64.exe","browser_download_url":"https://github.com/yasin1364/Navaa/releases/download/v9.0.0/Navaa-9.0.0-Setup-x64.exe"}]});
        assert_eq!(
            latest(r.to_string().as_bytes()).unwrap().unwrap().version,
            "9.0.0"
        );
        for (k, v) in [
            ("browser_download_url", "https://example.com"),
            ("digest", "sha256:abc"),
        ] {
            let mut bad = r.clone();
            bad["assets"][0][k] = v.into();
            assert!(latest(bad.to_string().as_bytes()).is_err());
        }
        r["prerelease"] = true.into();
        assert!(latest(r.to_string().as_bytes()).is_err());
    }
}

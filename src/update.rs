//! "Is there a newer version?" Fetches one small file and sends nothing about you. It never downloads or installs anything.
use anyhow::{Context, Result, ensure};
use std::time::Duration;

pub const SITE: &str = "https://wanparty.bilbof.com";

/// Only plain "1.2.3", so nothing else from the internet can reach your screen.
fn parse(v: &str) -> Option<[u32; 3]> {
    let n: Vec<u32> = v.split('.').map(|p| p.parse().ok().filter(|_| p.bytes().all(|b| b.is_ascii_digit()))).collect::<Option<_>>()?;
    n.try_into().ok()
}
/// The version in latest.json, and whether it's newer than `mine`.
fn read(json: &[u8], mine: &str) -> Result<(String, bool)> {
    let v: serde_json::Value = serde_json::from_slice(json)?;
    let n = v["version"].as_str().and_then(parse).context("the website's answer makes no sense")?;
    Ok((n.map(|x| x.to_string()).join("."), Some(n) > parse(mine)))
}

#[allow(deprecated)] // ring, because it's what iroh is built with, and one is enough
pub async fn latest() -> Result<(String, bool)> {
    let _ = rustls::crypto::ring::default_provider().install_default();
    let get = async {
        let mut r = reqwest::Client::builder().user_agent("wanparty").https_only(true).timeout(Duration::from_secs(10)).build()?.get(format!("{SITE}/latest.json")).send().await?.error_for_status()?;
        let mut b = Vec::new();
        while let Some(c) = r.chunk().await? { b.extend_from_slice(&c); ensure!(b.len() <= 4096, "the website's answer is too long"); }
        read(&b, env!("CARGO_PKG_VERSION"))
    };
    get.await.context("couldn't check for updates")
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn only_newer_versions_count() {
        let f = |v: &str| read(format!("{{\"version\":\"{v}\"}}").as_bytes(), "0.9.1").ok();
        assert_eq!((f("0.10.0"), f("0.9.1"), f("0.9.0")), (Some(("0.10.0".into(), true)), Some(("0.9.1".into(), false)), Some(("0.9.0".into(), false))));
        for bad in ["", "1.0", "1.0.0.0", "+1.0.0", "1.0.0-x", "<b>", "99999999999.0.0"] { assert_eq!(f(bad), None, "{bad}"); }
        assert!(read(b"<html>", "0.1.0").is_err() && read(b"{}", "0.1.0").is_err());
    }
}

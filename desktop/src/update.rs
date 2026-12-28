//! Looks for a new version on GitHub, checks it, and puts it in place of this one.

use glinka_core::app::Update;
use sha2::{Digest, Sha256};
use std::io::Read;
use std::path::PathBuf;
use std::sync::mpsc::{channel, Receiver, Sender};
use std::time::Duration;

/// Attached to every release. The same file serves the Android version.
const INFO: &str = "https://github.com/TomiRoba/glinka/releases/latest/download/update.json";
const NAME: &str = if cfg!(windows) { "glinka-windows.exe" } else { "glinka-linux" };
const LIMIT: u64 = 60_000_000;

pub struct Updater { sender: Sender<Update>, events: Receiver<Update>, busy: bool }

fn field<'a>(s: &'a str, name: &str) -> Option<&'a str> {
    let s = &s[s.find(&format!("\"{name}\""))? + name.len() + 2..];
    let s = s.trim_start().strip_prefix(':')?.trim_start();
    if let Some(s) = s.strip_prefix('"') { s.split('"').next() } else { s.split([',', '}', '\n']).next().map(str::trim) }
}

fn number(v: &str) -> Vec<u32> {
    v.trim_start_matches('v').split('.').filter_map(|n| n.parse().ok()).collect()
}

/// Version, address, checksum and size of a newer version.
pub fn newer(info: &str, name: &str, mine: &str) -> Option<(String, String, u64)> {
    if number(field(info, "tag_name")?) <= number(mine) { return None }
    let at = info.find(&format!("\"name\": \"{name}\"")).or_else(|| info.find(&format!("\"name\":\"{name}\"")))?;
    let asset = info[at..].split('}').next()?;
    let url = field(asset, "browser_download_url")?;
    let sum = field(asset, "digest")?.strip_prefix("sha256:")?;
    // Only from GitHub, only with a checksum.
    if !url.starts_with("https://github.com/TomiRoba/glinka/releases/download/") || sum.len() != 64 { return None }
    Some((url.into(), sum.to_lowercase(), field(asset, "size")?.parse().ok()?))
}

fn agent() -> Option<ureq::Agent> {
    let tls = native_tls::TlsConnector::new().ok()?;
    Some(ureq::AgentBuilder::new().tls_connector(std::sync::Arc::new(tls)).https_only(true).timeout_connect(Duration::from_secs(10)).timeout_read(Duration::from_secs(30)).user_agent("glinka").build())
}

fn old() -> Option<PathBuf> {
    std::env::current_exe().ok().map(|p| p.with_extension("old"))
}

fn load(out: &Sender<Update>) -> Option<Update> {
    let agent = agent()?;
    let info = match agent.get(INFO).call() {
        Ok(r) => { let mut s = String::new(); r.into_reader().take(100_000).read_to_string(&mut s).ok()?; s }
        // Nothing was released yet.
        Err(ureq::Error::Status(404, _)) => return Some(Update::Latest),
        Err(_) => return None,
    };
    let Some((url, sum, size)) = newer(&info, NAME, env!("CARGO_PKG_VERSION")) else { return Some(Update::Latest) };
    let mut from = agent.get(&url).call().ok()?.into_reader().take(LIMIT);
    let mut data = Vec::new();
    let mut part = vec![0; 65536];
    loop {
        let n = from.read(&mut part).ok()?;
        if n == 0 { break }
        data.extend_from_slice(&part[..n]);
        let _ = out.send(Update::Loading(data.len() as f32 / size.max(1) as f32));
    }
    let is: String = Sha256::digest(&data).iter().map(|b| format!("{b:02x}")).collect();
    if is != sum { return None }
    // A running program may be renamed but not overwritten.
    let me = std::env::current_exe().ok()?;
    let (new, old) = (me.with_extension("new"), old()?);
    std::fs::write(&new, &data).ok()?;
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(&new, std::fs::Permissions::from_mode(0o755)).ok()?;
    }
    let _ = std::fs::remove_file(&old);
    std::fs::rename(&me, &old).ok()?;
    if std::fs::rename(&new, &me).is_err() {
        let _ = std::fs::rename(&old, &me);
        return None;
    }
    Some(Update::Ready)
}

impl Updater {
    pub fn new() -> Updater {
        // Left behind by the last update.
        if let Some(p) = old() { let _ = std::fs::remove_file(p); }
        let (sender, events) = channel();
        Updater { sender, events, busy: false }
    }

    pub fn check(&mut self) {
        if self.busy { return }
        self.busy = true;
        let out = self.sender.clone();
        std::thread::spawn(move || { let r = load(&out).unwrap_or(Update::Failed); let _ = out.send(r); });
    }

    pub fn poll(&mut self) -> Option<Update> {
        let e = self.events.try_iter().last()?;
        if !matches!(e, Update::Loading(_)) { self.busy = false; }
        Some(e)
    }

    /// Starts the new version. This one has to end afterwards.
    pub fn restart() -> bool {
        std::env::current_exe().is_ok_and(|p| std::process::Command::new(p).spawn().is_ok())
    }
}

#[cfg(test)]
mod tests {
    use super::newer;

    fn info(tag: &str, url: &str) -> String {
        format!("{{\n  \"tag_name\": \"{tag}\",\n  \"assets\": [{{\"name\": \"a.apk\", \"size\": 1, \"digest\": \"sha256:00\", \"browser_download_url\": \"x\"}}, {{\n \"name\": \"g.exe\",\n \"size\": 77,\n \"digest\": \"sha256:{}\",\n \"browser_download_url\": \"{url}\"}}]\n}}", "ab".repeat(32))
    }

    #[test]
    fn finds_newer_versions_only() {
        let good = "https://github.com/TomiRoba/glinka/releases/download/v0.10.0/g.exe";
        assert_eq!(newer(&info("v0.10.0", good), "g.exe", "0.9.2").unwrap().2, 77);
        assert!(newer(&info("v0.9.2", good), "g.exe", "0.9.2").is_none());
        assert!(newer(&info("v0.10.0", good), "other", "0.9.2").is_none());
        assert!(newer(&info("v0.10.0", "https://example.com/g.exe"), "g.exe", "0.9.2").is_none());
        assert!(newer("<html>", "g.exe", "0.9.2").is_none());
    }
}

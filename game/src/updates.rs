//! Optional desktop-only release notice. A failed check never blocks play.
use serde::Deserialize;
use std::{
    io::Read,
    process::{Command, Stdio},
    thread,
};

const API: &str = "https://api.github.com/repos/brunoliratm/SproutLess/releases/latest";
pub const RELEASES: &str = "https://github.com/brunoliratm/SproutLess/releases/latest";
const MAX_BODY: u64 = 256 * 1024;

#[derive(Deserialize)]
struct Release {
    tag_name: String,
    draft: bool,
    prerelease: bool,
}

// The desktop packages are tagged vMAJOR.MINOR.PATCH. Never pass a remote
// URL or release description to the browser, shell or game renderer.
fn version(s: &str) -> Option<[u32; 3]> {
    let mut numbers = s.strip_prefix('v').unwrap_or(s).split('.');
    let mut result = [0; 3];
    for value in &mut result {
        let n = numbers.next()?;
        if n.len() > 1 && n.starts_with('0') || !n.bytes().all(|b| b.is_ascii_digit()) {
            return None;
        }
        *value = n.parse().ok()?;
    }
    numbers.next().is_none().then_some(result)
}

fn available(release: Release, current: &str) -> Option<String> {
    if release.draft || release.prerelease {
        return None;
    }
    let next = version(&release.tag_name)?;
    (next > version(current)?).then(|| format!("v{}.{}.{}", next[0], next[1], next[2]))
}

fn latest() -> Option<Release> {
    // Use the OS HTTPS client outside the render thread. No shell, local
    // curl configuration, redirects, player data or authentication.
    #[cfg(windows)]
    let mut curl = {
        use std::os::windows::process::CommandExt;
        let system = std::path::PathBuf::from(std::env::var_os("SystemRoot")?);
        if !system.is_absolute() {
            return None;
        }
        let mut cmd = Command::new(system.join("System32").join("curl.exe"));
        cmd.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
        cmd
    };
    #[cfg(not(windows))]
    let mut curl = Command::new("/usr/bin/curl");
    let mut request = curl
        .args([
            "-q", "--silent", "--fail", "--proto", "=https",
            "--connect-timeout", "3", "--max-time", "6",
            "--user-agent", "Sproutless-updates",
            "--header", "Accept: application/vnd.github+json", API,
        ])
        .stdin(Stdio::null())
        .stderr(Stdio::null())
        .stdout(Stdio::piped())
        .spawn()
        .ok()?;
    let mut body = Vec::new();
    let read = request.stdout.take()?.take(MAX_BODY + 1).read_to_end(&mut body);
    if !request.wait().ok()?.success() || read.ok()? as u64 > MAX_BODY {
        return None;
    }
    serde_json::from_slice(&body).ok()
}

pub fn check() -> Option<thread::JoinHandle<Option<String>>> {
    thread::Builder::new()
        .name("sproutless-updates".into())
        .spawn(|| available(latest()?, env!("CARGO_PKG_VERSION")))
        .ok()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn release(tag: &str) -> Release {
        Release { tag_name: tag.into(), draft: false, prerelease: false }
    }

    #[test]
    fn show_only_newer_stable_desktop_packages() {
        for (old, tag) in [("1.5.8", "v1.5.9"), ("1.9.9", "v1.10.0"), ("1.99.99", "v2.0.0")] {
            assert_eq!(available(release(tag), old).as_deref(), Some(tag));
        }
        for tag in ["v1.5.8", "1.5.7", "v1.4.50", "v1.6.0-rc.1", "1.6", "v1..9",
            "1.06.9", "v+3.1.1", "1.5.9.0", "v2.0.0/redirect", "v4294967296.0.1"] {
            assert_eq!(available(release(tag), "1.5.8"), None, "{tag}");
        }
        let mut r = release("v1.6.0");
        r.prerelease = true;
        assert_eq!(available(r, "1.5.8"), None);
        let mut r = release("v1.6.0");
        r.draft = true;
        assert_eq!(available(r, "1.5.8"), None);
        assert!(serde_json::from_str::<Release>(r#"{"message":"API rate limit exceeded"}"#).is_err());
    }

    #[test]
    #[ignore = "explicit live request to the public GitHub Releases API"]
    fn live_release_metadata() {
        let r = latest().expect("missing HTTPS client or unavailable release metadata");
        assert!(!r.draft && !r.prerelease && version(&r.tag_name).is_some());
        println!("{}", r.tag_name);
    }
}

//! Updates for copies installed with Setup.exe: once a day Flanker asks GitHub for the newest release.
//! When there is one, Settings offers it; "Update" downloads the new Setup.exe, checks its size and SHA-256
//! against the release, runs it quietly and restarts Flanker. Store copies are updated by the Store.
use crate::{app, App};
use serde_json::{json, Value};
use std::{io::Read, path::PathBuf, sync::Mutex, time::Duration};
use windows::Win32::{Foundation::*, UI::WindowsAndMessaging::*};

pub const WM_UPDATE: u32 = WM_APP + 6;
pub const VERSION: &str = env!("CARGO_PKG_VERSION");
const REPO: &str = "VishwakVemuru/flanker";
static INBOX: Mutex<Vec<Value>> = Mutex::new(Vec::new());
/// The newest release as GitHub described it: Flanker's own record, so the interface never names what gets installed.
static FOUND: Mutex<Option<(String, u64, String)>> = Mutex::new(None);

/// Only a plain file of this project's releases: https, github.com, no climbing out with .. or encoded dots.
fn ours(url: &str) -> bool {
    let Some(path) = url.strip_prefix("https://github.com/") else { return false };
    path.starts_with(&format!("{REPO}/releases/download/")) && !path.contains("..") && !path.contains('%') && !path.contains('\\') && !path.contains('?') && !path.contains('#') && path.split('/').count() == 6 && path.ends_with("-setup.exe")
}

fn post(hwnd: isize, v: Value) { INBOX.lock().unwrap().push(v); unsafe { let _ = PostMessageW(Some(HWND(hwnd as _)), WM_UPDATE, WPARAM(0), LPARAM(0)); } }
fn agent() -> ureq::Agent { ureq::Agent::config_builder().http_status_as_error(false).timeout_global(Some(Duration::from_secs(300))).user_agent(format!("FlankerBrowser/{VERSION} (update check)")).build().into() }
/// "1.2.10" > "1.2.9"
fn newer(a: &str, b: &str) -> bool {
    let p = |s: &str| s.trim_start_matches('v').split('.').map(|x| x.parse::<u64>().unwrap_or(0)).collect::<Vec<_>>();
    p(a) > p(b)
}
/// Copies from the Microsoft Store live under WindowsApps; the Store updates those.
pub fn from_store() -> bool { std::env::current_exe().map(|p| p.to_string_lossy().contains("\\WindowsApps\\")).unwrap_or(false) }

impl App {
    /// The daily look; `force` for "Check now".
    pub fn check_update(&self, force: bool) {
        if from_store() { return self.tell(json!({ "update": { "store": true, "version": VERSION } })); }
        let stamp = self.profile.join("update-check.txt");
        let now = crate::archive::now();
        if !force && std::fs::read_to_string(&stamp).ok().and_then(|s| s.trim().parse::<u64>().ok()).is_some_and(|t| now.saturating_sub(t) < 86_400) { return self.tell(json!({ "update": { "version": VERSION } })); }
        let _ = std::fs::write(&stamp, now.to_string());
        let hwnd = self.hwnd.0 as isize;
        std::thread::spawn(move || {
            let r = (|| -> std::result::Result<Value, String> {
                let res = agent().get(&format!("https://api.github.com/repos/{REPO}/releases/latest")).header("Accept", "application/vnd.github+json").call().map_err(|_| "Could not reach GitHub to check".to_string())?;
                // no release published yet: nothing newer than this one
                if res.status().as_u16() == 404 { return Ok(json!({ "version": VERSION, "latest": VERSION, "available": false })); }
                let s = res.into_body().read_to_string().map_err(|e| e.to_string())?;
                let rel: Value = serde_json::from_str(&s).map_err(|e| e.to_string())?;
                let tag = rel["tag_name"].as_str().unwrap_or("").to_string();
                if !newer(&tag, VERSION) { return Ok(json!({ "version": VERSION, "latest": tag, "available": false })); }
                let asset = rel["assets"].as_array().into_iter().flatten().find(|a| a["name"].as_str().is_some_and(|n| n.ends_with("-setup.exe"))).cloned().ok_or("The new release has no Setup.exe")?;
                // the release notes carry the installer's SHA-256 so a damaged or swapped download is refused
                let sha = rel["body"].as_str().unwrap_or("").split(|c: char| !c.is_ascii_hexdigit()).find(|w| w.len() == 64).unwrap_or("").to_lowercase();
                let url = asset["browser_download_url"].as_str().unwrap_or("").to_string();
                if !ours(&url) || sha.len() != 64 { return Err("The new release could not be checked".into()); }
                *FOUND.lock().unwrap() = Some((url, asset["size"].as_u64().unwrap_or(0), sha));
                Ok(json!({ "version": VERSION, "latest": tag, "available": true, "notes": rel["body"] }))
            })();
            post(hwnd, json!({ "update": r.unwrap_or_else(|e| json!({ "version": VERSION, "error": e })) }));
        });
    }

    /// "Update": fetch, check, run the installer quietly, and close so it can replace us.
    pub fn install_update(&self) {
        // what to install comes only from Flanker's own record of GitHub's answer
        let Some((url, size, sha)) = FOUND.lock().unwrap().clone() else { return self.tell(json!({ "update": { "error": "Check for updates first" } })); };
        if !ours(&url) || sha.len() != 64 { return self.tell(json!({ "update": { "error": "That update could not be checked, so it was not installed" } })); }
        self.tell(json!({ "update": { "downloading": true } }));
        let hwnd = self.hwnd.0 as isize;
        std::thread::spawn(move || {
            let r = (|| -> std::result::Result<PathBuf, String> {
                let mut bytes = vec![];
                agent().get(&url).call().map_err(|e| e.to_string())?.into_body().into_with_config().limit(200 << 20).reader().read_to_end(&mut bytes).map_err(|e| e.to_string())?;
                if size > 0 && bytes.len() as u64 != size { return Err("The download was incomplete".into()); }
                let got = sha256(&bytes);
                if got != sha { return Err("The download did not match the release, so it was not installed".into()); }
                let file = std::env::temp_dir().join(format!("Flanker-update-{}.exe", crate::archive::now()));
                std::fs::write(&file, &bytes).map_err(|e| e.to_string())?;
                Ok(file)
            })();
            match r {
                Ok(f) => post(hwnd, json!({ "updateReady": f })),
                Err(e) => post(hwnd, json!({ "update": { "error": e } })),
            }
        });
    }

    pub fn update_inbox(&self) {
        for v in std::mem::take(&mut *INBOX.lock().unwrap()) {
            if let Some(f) = v["updateReady"].as_str() {
                // the installer closes us, replaces the files and opens Flanker again
                self.save();
                if std::process::Command::new(f).args(["/VERYSILENT", "/SUPPRESSMSGBOXES", "/NORESTART", "/CLOSEAPPLICATIONS"]).spawn().is_ok() {
                    unsafe { let _ = PostMessageW(Some(self.hwnd), WM_CLOSE, WPARAM(0), LPARAM(0)); }
                } else { self.tell(json!({ "update": { "error": "The installer could not be started" } })); }
                continue;
            }
            self.tell(v);
        }
    }
}

pub fn inbox() { if let Some(a) = app() { a.update_inbox(); } }

/// SHA-256, written out here to avoid another library for one check.
fn sha256(data: &[u8]) -> String {
    const K: [u32; 64] = [0x428a2f98, 0x71374491, 0xb5c0fbcf, 0xe9b5dba5, 0x3956c25b, 0x59f111f1, 0x923f82a4, 0xab1c5ed5, 0xd807aa98, 0x12835b01, 0x243185be, 0x550c7dc3, 0x72be5d74, 0x80deb1fe, 0x9bdc06a7, 0xc19bf174, 0xe49b69c1, 0xefbe4786, 0x0fc19dc6, 0x240ca1cc, 0x2de92c6f, 0x4a7484aa, 0x5cb0a9dc, 0x76f988da, 0x983e5152, 0xa831c66d, 0xb00327c8, 0xbf597fc7, 0xc6e00bf3, 0xd5a79147, 0x06ca6351, 0x14292967, 0x27b70a85, 0x2e1b2138, 0x4d2c6dfc, 0x53380d13, 0x650a7354, 0x766a0abb, 0x81c2c92e, 0x92722c85, 0xa2bfe8a1, 0xa81a664b, 0xc24b8b70, 0xc76c51a3, 0xd192e819, 0xd6990624, 0xf40e3585, 0x106aa070, 0x19a4c116, 0x1e376c08, 0x2748774c, 0x34b0bcb5, 0x391c0cb3, 0x4ed8aa4a, 0x5b9cca4f, 0x682e6ff3, 0x748f82ee, 0x78a5636f, 0x84c87814, 0x8cc70208, 0x90befffa, 0xa4506ceb, 0xbef9a3f7, 0xc67178f2];
    let mut h: [u32; 8] = [0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab, 0x5be0cd19];
    let mut m = data.to_vec();
    let bits = (data.len() as u64) * 8;
    m.push(0x80);
    while m.len() % 64 != 56 { m.push(0); }
    m.extend_from_slice(&bits.to_be_bytes());
    for c in m.chunks(64) {
        let mut w = [0u32; 64];
        for i in 0..16 { w[i] = u32::from_be_bytes([c[4 * i], c[4 * i + 1], c[4 * i + 2], c[4 * i + 3]]); }
        for i in 16..64 { let s0 = w[i - 15].rotate_right(7) ^ w[i - 15].rotate_right(18) ^ (w[i - 15] >> 3); let s1 = w[i - 2].rotate_right(17) ^ w[i - 2].rotate_right(19) ^ (w[i - 2] >> 10); w[i] = w[i - 16].wrapping_add(s0).wrapping_add(w[i - 7]).wrapping_add(s1); }
        let mut v = h;
        for i in 0..64 {
            let s1 = v[4].rotate_right(6) ^ v[4].rotate_right(11) ^ v[4].rotate_right(25);
            let ch = (v[4] & v[5]) ^ (!v[4] & v[6]);
            let t1 = v[7].wrapping_add(s1).wrapping_add(ch).wrapping_add(K[i]).wrapping_add(w[i]);
            let s0 = v[0].rotate_right(2) ^ v[0].rotate_right(13) ^ v[0].rotate_right(22);
            let maj = (v[0] & v[1]) ^ (v[0] & v[2]) ^ (v[1] & v[2]);
            let t2 = s0.wrapping_add(maj);
            v = [t1.wrapping_add(t2), v[0], v[1], v[2], v[3].wrapping_add(t1), v[4], v[5], v[6]];
        }
        for i in 0..8 { h[i] = h[i].wrapping_add(v[i]); }
    }
    h.iter().map(|x| format!("{x:08x}")).collect()
}

#[cfg(test)]
mod tests {
    #[test] fn sha() { assert_eq!(super::sha256(b"abc"), "ba7816bf8f01cfea414140de5dae2223b00361a396177a9cb410ff61f20015ad"); }
    #[test] fn only_ours() {
        assert!(super::ours("https://github.com/VishwakVemuru/flanker/releases/download/v1.0.1/Flanker-1.0.1-setup.exe"));
        assert!(!super::ours("https://github.com/VishwakVemuru/flanker/releases/download/../../../evil/x/releases/download/v1/x-setup.exe"));
        assert!(!super::ours("https://github.com/VishwakVemuru/flanker/releases/download/v1/%2e%2e/x-setup.exe"));
        assert!(!super::ours("https://github.com.evil.com/VishwakVemuru/flanker/releases/download/v1/x-setup.exe"));
        assert!(!super::ours("http://github.com/VishwakVemuru/flanker/releases/download/v1/x-setup.exe"));
    }
    #[test] fn order() { assert!(super::newer("v1.0.10", "1.0.9")); assert!(!super::newer("1.0.0", "1.0.0")); }
}

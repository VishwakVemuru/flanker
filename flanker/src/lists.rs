//! Filter lists keep themselves fresh: every few days Flanker downloads the same lists again from their
//! publishers, builds a new blocker on a worker thread, and swaps it in. A list that fails to download
//! keeps its previous copy, so blocking never gets worse.
use crate::{app, App};
use adblock::Engine;
use serde_json::{json, Value};
use std::{path::{Path, PathBuf}, sync::Mutex, time::Duration};
use windows::Win32::{Foundation::*, UI::WindowsAndMessaging::*};

pub const WM_LISTS: u32 = WM_APP + 5;
static INBOX: Mutex<Option<std::result::Result<(Vec<u8>, usize, usize), String>>> = Mutex::new(None);
/// How often to look for new lists.
const EVERY: u64 = 4 * 86_400;

pub fn updated_dir(profile: &Path) -> PathBuf { profile.join("lists") }
fn stamp(profile: &Path) -> Option<u64> { std::fs::read_to_string(updated_dir(profile).join("updated.txt")).ok()?.trim().parse().ok() }
fn now() -> u64 { std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0) }

/// The lists to start with: the freshest complete copy, else the ones shipped with Flanker.
pub fn start_dir(profile: &Path, shipped: &Path) -> PathBuf {
    let d = updated_dir(profile);
    if stamp(profile).is_some() && d.join("manifest.json").exists() { d } else { shipped.to_path_buf() }
}

impl App {
    pub fn lists_status(&self) -> Value {
        json!({ "updated": stamp(&self.profile), "updating": self.lists_updating.get(), "error": *self.lists_error.borrow() })
    }

    /// Look for new lists: when asked, or when the last look is older than a few days.
    pub fn update_lists(&self, force: bool) {
        if self.lists_updating.get() { return; }
        if !force && stamp(&self.profile).is_some_and(|t| now().saturating_sub(t) < EVERY) { return; }
        self.lists_updating.set(true);
        *self.lists_error.borrow_mut() = None;
        if force { self.tell_settings(); }
        let (profile, shipped, hwnd) = (self.profile.clone(), self.lists_home.clone(), self.hwnd.0 as isize);
        std::thread::spawn(move || {
            let r = fetch_and_build(&profile, &shipped);
            *INBOX.lock().unwrap() = Some(r);
            unsafe { let _ = PostMessageW(Some(HWND(hwnd as _)), WM_LISTS, WPARAM(0), LPARAM(0)); }
        });
    }

    /// The worker finished: swap the new blocker in.
    pub fn lists_arrived(&self) {
        let Some(r) = INBOX.lock().unwrap().take() else { return };
        self.lists_updating.set(false);
        match r {
            Ok((bytes, got, total)) => {
                let mut e = Engine::default();
                if e.deserialize(&bytes).is_ok() {
                    if let Ok(s) = std::fs::read_to_string(self.lists_home.join("resources-full.json")) {
                        if let Ok(res) = serde_json::from_str::<Vec<adblock::resources::Resource>>(&s) { e.use_resources(res); }
                    }
                    *self.blocker.engine.borrow_mut() = e;
                    if got < total { *self.lists_error.borrow_mut() = Some(format!("{} of {total} lists could not be downloaded; their previous copies are still used", total - got)); }
                } else { *self.lists_error.borrow_mut() = Some("The new lists could not be loaded; the previous ones are still used".into()); }
            }
            Err(e) => *self.lists_error.borrow_mut() = Some(e),
        }
        self.tell_settings();
    }
}

/// Download every list (keeping the old copy of any that fails), build a blocker from them, and hand it back serialized.
fn fetch_and_build(profile: &Path, shipped: &Path) -> std::result::Result<(Vec<u8>, usize, usize), String> {
    let current = start_dir(profile, shipped);
    let man: Value = serde_json::from_str(&std::fs::read_to_string(current.join("manifest.json")).map_err(|e| e.to_string())?).map_err(|e| e.to_string())?;
    let list = man.as_array().ok_or("No list manifest")?.clone();
    let new = profile.join("lists.new");
    let _ = std::fs::remove_dir_all(&new);
    std::fs::create_dir_all(&new).map_err(|e| e.to_string())?;
    let agent: ureq::Agent = ureq::Agent::config_builder().timeout_global(Some(Duration::from_secs(90))).user_agent("FlankerBrowser/0.5 (filter list update)").build().into();
    let mut got = 0;
    for m in &list {
        let (file, url) = (m["file"].as_str().unwrap_or(""), m["url"].as_str().unwrap_or(""));
        if file.is_empty() || file.contains(['/', '\\']) { continue; }
        let fresh = agent.get(url).call().ok().and_then(|r| { let mut b = vec![]; use std::io::Read; r.into_body().into_with_config().limit(40 << 20).reader().read_to_end(&mut b).ok().map(|_| b) });
        // a real list has some size; a tiny answer is an error page
        match fresh.filter(|b| b.len() > 200) {
            Some(b) => { std::fs::write(new.join(file), b).map_err(|e| e.to_string())?; got += 1; }
            None => { std::fs::copy(current.join(file), new.join(file)).map_err(|e| format!("{file}: {e}"))?; }
        }
    }
    if got == 0 { let _ = std::fs::remove_dir_all(&new); return Err("Could not reach the list publishers; the current lists are still used".into()); }
    std::fs::write(new.join("manifest.json"), Value::from(list.clone()).to_string()).map_err(|e| e.to_string())?;
    // built here, on the worker, so browsing never pauses
    let bytes = adspike::load_engine_with(&new, shipped).serialize();
    std::fs::write(new.join("updated.txt"), now().to_string()).map_err(|e| e.to_string())?;
    let dir = updated_dir(profile);
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::rename(&new, &dir).map_err(|e| e.to_string())?;
    Ok((bytes, got, list.len()))
}

pub fn arrived() { if let Some(a) = app() { a.lists_arrived(); } }

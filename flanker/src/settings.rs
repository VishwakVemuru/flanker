//! Settings: what you choose on the Settings page, kept in the profile's settings.json, and the actions
//! behind it (clearing data, site permissions, choosing a download folder).
use crate::{app, take, App};
use serde_json::{json, Value};
use std::{path::PathBuf, sync::Mutex};
use webview2_com::{Microsoft::Web::WebView2::Win32::*, *};
use windows::{core::*, Win32::{System::Com::*, UI::Shell::*}};

pub const SETTINGS: &str = "flanker://settings";
/// The search engine's address, with {q} where the words go. Read by `address()` on any thread.
pub static SEARCH: Mutex<String> = Mutex::new(String::new());
pub const ENGINES: &[(&str, &str, &str)] = &[
    ("google", "Google", "https://www.google.com/search?q={q}"),
    ("bing", "Bing", "https://www.bing.com/search?q={q}"),
    ("duckduckgo", "DuckDuckGo", "https://duckduckgo.com/?q={q}"),
    ("brave", "Brave Search", "https://search.brave.com/search?q={q}"),
    ("ecosia", "Ecosia", "https://www.ecosia.org/search?q={q}"),
];
pub fn search_url(q: &str) -> String {
    let t = SEARCH.lock().unwrap().clone();
    (if t.is_empty() { ENGINES[0].2 } else { t.as_str() }).replace("{q}", q)
}

fn defaults() -> Value { json!({ "search": "google", "theme": "system", "blocking": true, "downloadDir": "", "home": true }) }

impl App {
    fn profile_of(&self) -> Option<ICoreWebView2Profile> { unsafe { self.ui.cast::<ICoreWebView2_13>().ok()?.Profile().ok() } }

    pub fn load_settings(&self) {
        let mut v = defaults();
        if let Ok(s) = std::fs::read_to_string(self.profile.join("settings.json")) { if let Ok(Value::Object(m)) = serde_json::from_str::<Value>(&s) { for (k, x) in m { v[k] = x; } } }
        *self.settings.borrow_mut() = v;
        self.apply_settings();
    }
    fn save_settings(&self) {
        let f = self.profile.join("settings.json");
        let _ = std::fs::write(f.with_extension("tmp"), self.settings.borrow().to_string()).and_then(|_| std::fs::rename(f.with_extension("tmp"), &f));
    }
    /// Put the stored choices into effect.
    pub fn apply_settings(&self) {
        let s = self.settings.borrow().clone();
        let id = s["search"].as_str().unwrap_or("google");
        *SEARCH.lock().unwrap() = ENGINES.iter().find(|e| e.0 == id).map(|e| e.2).unwrap_or(ENGINES[0].2).to_string();
        self.blocker.set_all(s["blocking"].as_bool().unwrap_or(true));
        let dir = s["downloadDir"].as_str().unwrap_or("");
        if !dir.is_empty() && self.downloads.dir.borrow().is_none() { *self.downloads.dir.borrow_mut() = Some(PathBuf::from(dir)); }
        if let Some(p) = self.profile_of() {
            let scheme = match s["theme"].as_str() { Some("light") => COREWEBVIEW2_PREFERRED_COLOR_SCHEME_LIGHT, Some("dark") => COREWEBVIEW2_PREFERRED_COLOR_SCHEME_DARK, _ => COREWEBVIEW2_PREFERRED_COLOR_SCHEME_AUTO };
            unsafe { let _ = p.SetPreferredColorScheme(scheme); }
        }
    }
    pub fn tell_settings(&self) {
        let s = self.settings.borrow().clone();
        let dl = s["downloadDir"].as_str().filter(|d| !d.is_empty()).map(String::from).unwrap_or_else(|| {
            // where WebView2 saves by default: the Downloads folder
            unsafe { SHGetKnownFolderPath(&FOLDERID_Downloads, KF_FLAG_DEFAULT, None).map(|p| { let s = p.to_string().unwrap_or_default(); CoTaskMemFree(Some(p.0 as _)); s }).unwrap_or_default() }
        });
        let off: Vec<String> = self.blocker.off_sites();
        self.tell(json!({ "settings": { "values": s, "engines": ENGINES.iter().map(|e| json!({ "id": e.0, "name": e.1 })).collect::<Vec<_>>(), "downloadDir": dl, "blockingOff": off, "lists": self.lists_status() } }));
    }

    /// `set:{json}`, `pickdir`, `clear:{json}`, `perms`, `resetperm:kind|origin`, `unblockoff:site`.
    pub fn settings_command(&self, value: &str) {
        let (act, arg) = value.split_once(':').unwrap_or((value, ""));
        match act {
            "get" => self.tell_settings(),
            "set" => {
                if let Ok(Value::Object(m)) = serde_json::from_str::<Value>(arg) {
                    let theme_or_dir = m.contains_key("downloadDir");
                    { let mut s = self.settings.borrow_mut(); for (k, x) in m { s[k] = x; } }
                    if theme_or_dir { *self.downloads.dir.borrow_mut() = None; }
                    self.save_settings(); self.apply_settings(); self.tell_settings(); self.changed();
                }
            }
            "pickdir" => if let Some(d) = self.pick_folder() { self.settings_command(&format!("set:{}", json!({ "downloadDir": d }))); },
            "unblockoff" => { self.blocker.set_site(arg, false); self.tell_settings(); self.changed(); }
            "clear" => self.clear_data(arg),
            "perms" => self.tell_permissions(),
            "resetperm" => {
                let (kind, origin) = arg.split_once('|').unwrap_or(("0", ""));
                let Some(p) = self.profile_of().and_then(|p| p.cast::<ICoreWebView2Profile4>().ok()) else { return };
                unsafe { let _ = p.SetPermissionState(COREWEBVIEW2_PERMISSION_KIND(kind.parse().unwrap_or(0)), &HSTRING::from(origin), COREWEBVIEW2_PERMISSION_STATE_DEFAULT, &SetPermissionStateCompletedHandler::create(Box::new(|_| { if let Some(a) = app() { a.tell_permissions(); } Ok(()) }))); }
            }
            "update" => self.update_lists(true),
            _ => {}
        }
    }

    /// Windows' own "choose a folder" window.
    fn pick_folder(&self) -> Option<String> {
        unsafe {
            let d: IFileOpenDialog = CoCreateInstance(&FileOpenDialog, None, CLSCTX_INPROC_SERVER).ok()?;
            let o = d.GetOptions().ok()?;
            d.SetOptions(o | FOS_PICKFOLDERS | FOS_FORCEFILESYSTEM).ok()?;
            let _ = d.SetTitle(w!("Choose where downloads are saved"));
            d.Show(Some(self.hwnd)).ok()?;
            let p = d.GetResult().ok()?.GetDisplayName(SIGDN_FILESYSPATH).ok()?;
            let s = p.to_string().ok();
            CoTaskMemFree(Some(p.0 as _));
            s
        }
    }

    /// `{"what":["history","cookies","cache","passwords","downloads","autofill"],"span":3600}`; span 0 means all time.
    fn clear_data(&self, arg: &str) {
        let v: Value = serde_json::from_str(arg).unwrap_or_default();
        let what: Vec<&str> = v["what"].as_array().map(|a| a.iter().filter_map(|x| x.as_str()).collect()).unwrap_or_default();
        let span = v["span"].as_u64().unwrap_or(0);
        if what.contains(&"history") { self.history_command("clearhist", &span.to_string()); }
        if what.contains(&"downloads") { self.download_command("clear"); }
        let mut kinds = 0i32;
        if what.contains(&"cookies") { kinds |= COREWEBVIEW2_BROWSING_DATA_KINDS_ALL_SITE.0; }
        if what.contains(&"cache") { kinds |= COREWEBVIEW2_BROWSING_DATA_KINDS_DISK_CACHE.0 | COREWEBVIEW2_BROWSING_DATA_KINDS_CACHE_STORAGE.0; }
        if what.contains(&"passwords") { kinds |= COREWEBVIEW2_BROWSING_DATA_KINDS_PASSWORD_AUTOSAVE.0; }
        if what.contains(&"autofill") { kinds |= COREWEBVIEW2_BROWSING_DATA_KINDS_GENERAL_AUTOFILL.0; }
        if kinds == 0 { return self.tell(json!({ "cleared": true })); }
        let Some(p) = self.profile_of().and_then(|p| p.cast::<ICoreWebView2Profile2>().ok()) else { return };
        let end = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs_f64()).unwrap_or(0.0);
        let start = if span == 0 { 0.0 } else { end - span as f64 };
        unsafe { let _ = p.ClearBrowsingDataInTimeRange(COREWEBVIEW2_BROWSING_DATA_KINDS(kinds), start, end + 60.0, &ClearBrowsingDataCompletedHandler::create(Box::new(|_| { if let Some(a) = app() { a.tell(json!({ "cleared": true })); } Ok(()) }))); }
    }

    /// Sites you allowed or blocked: camera, location and so on.
    fn tell_permissions(&self) {
        let Some(p) = self.profile_of().and_then(|p| p.cast::<ICoreWebView2Profile4>().ok()) else { return self.tell(json!({ "perms": [] })) };
        unsafe {
            let _ = p.GetNonDefaultPermissionSettings(&GetNonDefaultPermissionSettingsCompletedHandler::create(Box::new(|_, list| {
                let mut out = vec![];
                if let Some(l) = list {
                    let mut n = 0u32;
                    let _ = l.Count(&mut n);
                    for i in 0..n {
                        let Ok(x) = l.GetValueAtIndex(i) else { continue };
                        let (mut k, mut st) = (COREWEBVIEW2_PERMISSION_KIND::default(), COREWEBVIEW2_PERMISSION_STATE::default());
                        let _ = x.PermissionKind(&mut k);
                        let _ = x.PermissionState(&mut st);
                        let origin = take(|p| x.PermissionOrigin(p));
                        if origin.contains("flanker.example") || origin.contains("flanker-home.example") { continue; } // our own pages
                        out.push(json!({ "kind": k.0, "origin": origin, "allowed": st == COREWEBVIEW2_PERMISSION_STATE_ALLOW }));
                    }
                }
                if let Some(a) = app() { a.tell(json!({ "perms": out })); }
                Ok(())
            })));
        }
    }
}

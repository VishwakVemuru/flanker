//! Extensions. Chrome Web Store pages get an "Add to Flanker" button: we fetch the extension from Google,
//! unpack it into the profile and hand it to WebView2, which runs it. WebView2 draws no toolbar buttons or
//! popups for extensions, so our bar shows their icons and opens their popups itself.
use crate::{app, take, App};
use base64::Engine as _;
use serde_json::{json, Value};
use std::{io::Read, path::{Path, PathBuf}, sync::Mutex};
use webview2_com::{Microsoft::Web::WebView2::Win32::*, *};
use windows::{core::*, Win32::{Foundation::*, UI::WindowsAndMessaging::*}};

type Result<T> = windows::core::Result<T>;

pub const WM_EXT: u32 = WM_APP + 3;
static INBOX: Mutex<Vec<(String, std::result::Result<PathBuf, String>)>> = Mutex::new(Vec::new());

/// The 32-letter extension id in a Chrome Web Store address.
pub fn store_id(url: &str) -> Option<String> {
    if !(url.starts_with("https://chromewebstore.google.com/detail/") || url.starts_with("https://chrome.google.com/webstore/detail/")) { return None; }
    url.split(['/', '?', '#']).find(|s| s.len() == 32 && s.bytes().all(|b| (b'a'..=b'p').contains(&b))).map(String::from)
}

fn profile7(a: &App) -> Result<ICoreWebView2Profile7> { unsafe { a.ui.cast::<ICoreWebView2_13>()?.Profile()?.cast() } }
fn folder(a: &App, id: &str) -> PathBuf { a.profile.join("extensions").join(id) }
/// WebView2 gives each unpacked extension its own id; this maps it to the store id its folder is named after.
fn map(a: &App) -> serde_json::Map<String, Value> { std::fs::read_to_string(a.profile.join("extensions").join("map.json")).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default() }
fn save_map(a: &App, m: &serde_json::Map<String, Value>) { let _ = std::fs::write(a.profile.join("extensions").join("map.json"), Value::Object(m.clone()).to_string()); }
fn store_folder(a: &App, wid: &str) -> Option<PathBuf> { map(a).get(wid).and_then(|v| v.as_str()).map(|s| folder(a, s)) }

impl App {
    /// Fetch from Google and unpack on a worker thread; install back on this thread.
    pub fn extension_install(&self, id: &str) {
        if id.len() != 32 || !id.bytes().all(|b| (b'a'..=b'p').contains(&b)) { return; }
        let (id, dir, hwnd) = (id.to_string(), folder(self, id), self.hwnd.0 as isize);
        // ask for the version WebView2 really is: Google withholds extensions that need a newer Chrome
        let version = unsafe { take(|p| self.env.BrowserVersionString(p)) }.split(' ').next().unwrap_or("").to_string();
        self.tell(json!({ "extnote": { "id": id, "state": "getting" } }));
        std::thread::spawn(move || {
            let r = fetch(&id, &dir, &version);
            INBOX.lock().unwrap().push((id, r.map(|_| dir)));
            unsafe { let _ = PostMessageW(Some(HWND(hwnd as _)), WM_EXT, WPARAM(0), LPARAM(0)); }
        });
    }

    pub fn extensions_inbox(&self) {
        let items = std::mem::take(&mut *INBOX.lock().unwrap());
        for (id, r) in items {
            let dir = match r { Ok(d) => d, Err(e) => { self.tell(json!({ "extnote": { "id": id, "state": "failed", "why": e } })); continue; } };
            let Ok(p) = profile7(self) else { self.tell(json!({ "extnote": { "id": id, "state": "failed", "why": "Extensions are not available in this WebView2 version" } })); continue };
            let name = manifest(&dir).map(|m| text(&dir, &m, "name")).unwrap_or_default();
            unsafe {
                let _ = p.AddBrowserExtension(&HSTRING::from(dir.as_os_str()), &ProfileAddBrowserExtensionCompletedHandler::create(Box::new(move |hr, x| {
                    if let Some(a) = app() {
                        if let (true, Some(x)) = (hr.is_ok(), &x) { let mut m = map(&a); m.insert(take(|p| x.Id(p)), json!(id)); save_map(&a, &m); }
                        if hr.is_ok() { a.tell(json!({ "extnote": { "id": id, "state": "added", "name": name } })); a.tell_extensions(); }
                        else { a.tell(json!({ "extnote": { "id": id, "state": "failed", "why": format!("WebView2 could not run it ({})", hr.err().map(|e| e.message()).unwrap_or_default()) } })); }
                    }
                    Ok(())
                })));
            }
        }
    }

    /// What is installed, with icons and popups from each manifest.
    pub fn tell_extensions(&self) {
        let Ok(p) = profile7(self) else { return self.tell(json!({ "extensions": [] })) };
        let known = map(self);
        let dir = self.profile.join("extensions");
        unsafe {
            let _ = p.GetBrowserExtensions(&ProfileGetBrowserExtensionsCompletedHandler::create(Box::new(move |_, list| {
                let mut out = vec![];
                if let Some(l) = list {
                    let mut n = 0u32;
                    let _ = l.Count(&mut n);
                    for i in 0..n {
                        let Ok(x) = l.GetValueAtIndex(i) else { continue };
                        let id = take(|p| x.Id(p));
                        // only what you added: WebView2's own built-in extensions stay out of the list
                        let Some(store) = known.get(&id).and_then(|v| v.as_str()) else { continue };
                        let mut on = BOOL::default();
                        let _ = x.IsEnabled(&mut on);
                        let d = dir.join(store);
                        let m = manifest(&d);
                        let popup = m.as_ref().and_then(|m| m["action"]["default_popup"].as_str().or(m["browser_action"]["default_popup"].as_str()).map(String::from)).unwrap_or_default();
                        out.push(json!({ "id": id, "name": take(|p| x.Name(p)), "on": on.as_bool(), "icon": m.as_ref().map(|m| icon(&d, m)).unwrap_or_default(), "popup": popup }));
                    }
                }
                if let Some(a) = app() { a.tell(json!({ "extensions": out })); }
                Ok(())
            })));
        }
    }

    /// `install:id`, `remove:id`, `toggle:id`, `list`, `popup:id`.
    pub fn extension_command(&self, value: &str) {
        let (act, id) = value.split_once(':').unwrap_or((value, ""));
        match act {
            "install" => self.extension_install(id),
            "list" => self.tell_extensions(),
            "popup" => {
                // `popup:id:x:y`, where x, y is the bottom right of the extension's button in our layer
                let mut it = id.split(':');
                let (id, x, y) = (it.next().unwrap_or(""), it.next().and_then(|v| v.parse().ok()).unwrap_or(0), it.next().and_then(|v| v.parse().ok()).unwrap_or(0));
                let m = store_folder(self, id).and_then(|d| manifest(&d));
                let popup = m.as_ref().and_then(|m| m["action"]["default_popup"].as_str().or(m["browser_action"]["default_popup"].as_str()).map(String::from));
                if let Some(p) = popup { self.open_popup(&format!("chrome-extension://{id}/{}", p.trim_start_matches('/')), x, y); }
            }
            "remove" | "toggle" => {
                let (act, id) = (act.to_string(), id.to_string());
                let Ok(p) = profile7(self) else { return };
                unsafe {
                    let _ = p.GetBrowserExtensions(&ProfileGetBrowserExtensionsCompletedHandler::create(Box::new(move |_, list| {
                        let Some(l) = list else { return Ok(()) };
                        let mut n = 0u32;
                        let _ = l.Count(&mut n);
                        for i in 0..n {
                            let Ok(x) = l.GetValueAtIndex(i) else { continue };
                            if take(|p| x.Id(p)) != id { continue; }
                            let done = || BrowserExtensionRemoveCompletedHandler::create(Box::new(|_| { if let Some(a) = app() { a.tell_extensions(); } Ok(()) }));
                            if act == "remove" {
                                let _ = x.Remove(&done());
                                if let Some(a) = app() { if let Some(d) = store_folder(&a, &id) { let _ = std::fs::remove_dir_all(d); } let mut m = map(&a); m.remove(&id); save_map(&a, &m); }
                            } else {
                                let mut on = BOOL::default();
                                let _ = x.IsEnabled(&mut on);
                                let _ = x.Enable(!on.as_bool(), &BrowserExtensionEnableCompletedHandler::create(Box::new(|_| { if let Some(a) = app() { a.tell_extensions(); } Ok(()) })));
                            }
                        }
                        Ok(())
                    })));
                }
            }
            _ => {}
        }
    }
}

fn manifest(dir: &Path) -> Option<Value> { serde_json::from_str(&std::fs::read_to_string(dir.join("manifest.json")).ok()?).ok() }

/// A manifest value, translated when it is a `__MSG_name__` placeholder.
fn text(dir: &Path, m: &Value, key: &str) -> String {
    let v = m[key].as_str().unwrap_or("").to_string();
    let Some(k) = v.strip_prefix("__MSG_").and_then(|s| s.strip_suffix("__")) else { return v };
    // a language name is letters, digits, - and _ only: nothing that climbs out of the folder
    let lang = m["default_locale"].as_str().filter(|l| !l.is_empty() && l.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')).unwrap_or("en");
    let msgs: Value = std::fs::read_to_string(dir.join("_locales").join(lang).join("messages.json")).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default();
    msgs.as_object().and_then(|o| o.iter().find(|(n, _)| n.eq_ignore_ascii_case(k))).and_then(|(_, v)| v["message"].as_str()).unwrap_or(&v).to_string()
}

/// The extension's own toolbar picture, as a data address.
fn icon(dir: &Path, m: &Value) -> String {
    let pick = |v: &Value| -> Option<String> {
        if let Some(s) = v.as_str() { return Some(s.into()); }
        let o = v.as_object()?;
        let mut sizes: Vec<(u32, &str)> = o.iter().filter_map(|(k, v)| Some((k.parse().ok()?, v.as_str()?))).collect();
        sizes.sort();
        sizes.iter().find(|(s, _)| *s >= 32).or(sizes.last()).map(|(_, p)| p.to_string())
    };
    let path = pick(&m["action"]["default_icon"]).or_else(|| pick(&m["browser_action"]["default_icon"])).or_else(|| pick(&m["icons"]));
    let Some(p) = path else { return String::new() };
    // only a file inside the extension's own folder
    let Ok(f) = dir.join(p.trim_start_matches('/')).canonicalize() else { return String::new() };
    if !dir.canonicalize().is_ok_and(|d| f.starts_with(d)) { return String::new(); }
    let Ok(b) = std::fs::read(f) else { return String::new() };
    if b.len() > 300_000 { return String::new(); }
    format!("data:image/png;base64,{}", base64::engine::general_purpose::STANDARD.encode(b))
}

/// Download the extension package from Google and unpack it into `dir`.
fn fetch(id: &str, dir: &Path, version: &str) -> std::result::Result<(), String> {
    let version = if version.chars().next().is_some_and(|c| c.is_ascii_digit()) { version } else { "143.0.0.0" };
    let url = format!("https://clients2.google.com/service/update2/crx?response=redirect&prodversion={version}&acceptformat=crx2,crx3&x=id%3D{id}%26uc");
    let agent: ureq::Agent = ureq::Agent::config_builder().timeout_global(Some(std::time::Duration::from_secs(120))).user_agent("Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36").build().into();
    let res = agent.get(&url).call().map_err(|e| format!("Could not reach the Chrome Web Store ({e})"))?;
    if res.status().as_u16() == 204 { return Err("Google does not offer this extension to this browser".into()); }
    if res.status().as_u16() != 200 { return Err(format!("The Chrome Web Store answered {}", res.status())); }
    let mut crx = vec![];
    res.into_body().into_with_config().limit(256 << 20).reader().read_to_end(&mut crx).map_err(|e| format!("Download failed ({e})"))?;
    // CRX: "Cr24", a version, a signed header, then an ordinary zip
    if crx.len() < 16 || &crx[..4] != b"Cr24" { return Err("Google sent something that is not an extension".into()); }
    let u = |i: usize| u32::from_le_bytes(crx[i..i + 4].try_into().unwrap()) as usize;
    let start = match u(4) { 3 => 12 + u(8), 2 => 16 + u(8) + u(12), v => return Err(format!("Unknown package version {v}")) };
    if start >= crx.len() { return Err("The package is damaged".into()); }
    let _ = std::fs::remove_dir_all(dir);
    std::fs::create_dir_all(dir).map_err(|e| e.to_string())?;
    let zip = dir.with_extension("zip");
    std::fs::write(&zip, &crx[start..]).map_err(|e| e.to_string())?;
    // Windows' own tar unpacks zip files and refuses paths that climb out of the folder
    let tar = PathBuf::from(std::env::var("SystemRoot").unwrap_or("C:\\Windows".into())).join("System32").join("tar.exe");
    use std::os::windows::process::CommandExt;
    let out = std::process::Command::new(tar).creation_flags(0x0800_0000).arg("-xf").arg(&zip).arg("-C").arg(dir).output().map_err(|e| e.to_string())?;
    let _ = std::fs::remove_file(&zip);
    if !out.status.success() { return Err("Could not unpack the extension".into()); }
    if manifest(dir).is_none() { return Err("The extension has no manifest".into()); }
    // Chrome's signature check folder means nothing to WebView2 and can stop it loading
    let _ = std::fs::remove_dir_all(dir.join("_metadata"));
    Ok(())
}

// ---------- an extension's popup: a small window under its button, gone when you click elsewhere ----------
thread_local!(static POPUP: std::cell::RefCell<Option<(HWND, ICoreWebView2Controller)>> = const { std::cell::RefCell::new(None) });

pub fn close_popup() {
    if let Some((h, c)) = POPUP.with(|p| p.borrow_mut().take()) { unsafe { let _ = c.Close(); let _ = DestroyWindow(h); } }
}

unsafe extern "system" fn popup_proc(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    match m {
        // clicking anywhere else closes it, as in other browsers
        WM_ACTIVATE if (w.0 & 0xFFFF) as u32 == WA_INACTIVE => {
            let ours = POPUP.with(|p| p.borrow().as_ref().is_some_and(|(x, _)| *x == h));
            if ours { if let Some(a) = app() { a.later(0, close_popup); } }
            LRESULT(0)
        }
        WM_SIZE => {
            POPUP.with(|p| if let Some((x, c)) = &*p.borrow() { if *x == h { let mut r = RECT::default(); let _ = windows::Win32::UI::WindowsAndMessaging::GetClientRect(h, &mut r); let _ = c.SetBounds(r); } });
            LRESULT(0)
        }
        _ => DefWindowProcW(h, m, w, l),
    }
}

impl App {
    fn open_popup(&self, url: &str, x: i32, y: i32) {
        close_popup();
        unsafe {
            static CLASS: std::sync::Once = std::sync::Once::new();
            let inst = windows::Win32::System::LibraryLoader::GetModuleHandleW(None).unwrap_or_default();
            CLASS.call_once(|| { RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(popup_proc), lpszClassName: w!("FlankerPopup"), hInstance: inst.into(), hCursor: LoadCursorW(None, IDC_ARROW).unwrap_or_default(), ..Default::default() }); });
            // the button's corner, from our layer's coordinates to the screen
            let mut ui = RECT::default();
            let _ = self.ui_ctl.Bounds(&mut ui);
            let mut pt = POINT { x: ui.left + self.px(x), y: ui.top + self.px(y) + self.px(6) };
            let _ = windows::Win32::Graphics::Gdi::ClientToScreen(self.hwnd, &mut pt);
            let (w, h) = (self.px(360), self.px(480));
            let Ok(hwnd) = CreateWindowExW(WS_EX_TOOLWINDOW, w!("FlankerPopup"), w!(""), WS_POPUP | WS_CLIPCHILDREN, pt.x - w, pt.y, w, h, Some(self.hwnd), None, Some(inst.into()), None) else { return };
            let round = windows::Win32::Graphics::Dwm::DWMWCP_ROUND;
            let _ = windows::Win32::Graphics::Dwm::DwmSetWindowAttribute(hwnd, windows::Win32::Graphics::Dwm::DWMWA_WINDOW_CORNER_PREFERENCE, &round as *const _ as _, size_of_val(&round) as u32);
            let url = url.to_string();
            let _ = self.env.CreateCoreWebView2Controller(hwnd, &CreateCoreWebView2ControllerCompletedHandler::create(Box::new(move |e, c| {
                e?;
                let Some(c) = c else { return Ok(()) };
                if !IsWindow(Some(hwnd)).as_bool() { return c.Close(); }
                let mut r = RECT::default();
                let _ = windows::Win32::UI::WindowsAndMessaging::GetClientRect(hwnd, &mut r);
                c.SetBounds(r)?;
                let v = c.CoreWebView2()?;
                let mut k = 0;
                // fit the window to the popup's own size once it has drawn
                v.add_NavigationCompleted(&NavigationCompletedEventHandler::create(Box::new(move |v, _| {
                    let Some(v) = v else { return Ok(()) };
                    let fit = move |v: &ICoreWebView2| { let _ = v.ExecuteScript(w!("[document.documentElement.scrollWidth, document.documentElement.scrollHeight, devicePixelRatio]"), &ExecuteScriptCompletedHandler::create(Box::new(move |_, r| {
                        let s: Vec<f64> = serde_json::from_str(&r).unwrap_or_default();
                        if s.len() == 3 && IsWindow(Some(hwnd)).as_bool() {
                            let (cw, ch) = ((s[0] * s[2]) as i32, (s[1] * s[2]) as i32);
                            let mut wr = RECT::default(); let _ = GetWindowRect(hwnd, &mut wr);
                            let (nw, nh) = (cw.clamp((160.0 * s[2]) as i32, (800.0 * s[2]) as i32), ch.clamp((60.0 * s[2]) as i32, (600.0 * s[2]) as i32));
                            let _ = SetWindowPos(hwnd, None, wr.right - nw, wr.top, nw, nh, SWP_NOZORDER | SWP_NOACTIVATE);
                        }
                        Ok(())
                    }))); };
                    fit(&v);
                    let v2 = v.clone();
                    if let Some(a) = app() { a.later(400, move || fit(&v2)); }
                    Ok(())
                })), &mut k)?;
                c.add_AcceleratorKeyPressed(&AcceleratorKeyPressedEventHandler::create(Box::new(|_, e| {
                    if let Some(e) = e { let mut vk = 0; e.VirtualKey(&mut vk)?; if vk == 0x1B { if let Some(a) = app() { a.later(0, close_popup); } } }
                    Ok(())
                })), &mut k)?;
                v.add_WindowCloseRequested(&WindowCloseRequestedEventHandler::create(Box::new(|_, _| { if let Some(a) = app() { a.later(0, close_popup); } Ok(()) })), &mut k)?;
                v.Navigate(&HSTRING::from(url.as_str()))?;
                POPUP.with(|p| *p.borrow_mut() = Some((hwnd, c.clone())));
                let _ = ShowWindow(hwnd, SW_SHOW);
                let _ = SetForegroundWindow(hwnd);
                let _ = c.MoveFocus(COREWEBVIEW2_MOVE_FOCUS_REASON_PROGRAMMATIC);
                Ok(())
            })));
        }
    }
}

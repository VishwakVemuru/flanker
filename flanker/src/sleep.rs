//! Sleeping tabs. A tab is Awake, Frozen (still in memory, stopped, history kept) or Gone (only its
//! address, title, icon and scroll position are kept; it loads again when you open it).
use crate::{app, App, Tab};
use std::rc::Rc;
use webview2_com::{Microsoft::Web::WebView2::Win32::*, *};
use windows::{
    core::Interface,
    Win32::{Foundation::*, System::{Diagnostics::ToolHelp::*, ProcessStatus::*, Threading::*}},
};

#[derive(Clone, Copy, PartialEq, Eq, Debug, Default)]
pub enum State { #[default] Awake, Frozen, Gone }

/// Memory used by Flanker as a whole: this program plus every WebView2 process it started.
/// `.0` = private working set (what Task Manager shows), `.1` = private commit (what is really reserved), in MB.
pub fn memory(browser_pid: u32) -> (f64, f64) {
    unsafe {
        let mut pids = vec![GetCurrentProcessId(), browser_pid];
        if let Ok(snap) = CreateToolhelp32Snapshot(TH32CS_SNAPPROCESS, 0) {
            let mut all = vec![];
            let mut e = PROCESSENTRY32W { dwSize: size_of::<PROCESSENTRY32W>() as u32, ..Default::default() };
            if Process32FirstW(snap, &mut e).is_ok() { loop { all.push((e.th32ProcessID, e.th32ParentProcessID)); if Process32NextW(snap, &mut e).is_err() { break; } } }
            let _ = CloseHandle(snap);
            loop { let n = pids.len(); for &(p, parent) in &all { if pids.contains(&parent) && !pids.contains(&p) { pids.push(p); } } if pids.len() == n { break; } }
        }
        let (mut ws, mut commit) = (0u64, 0u64);
        for p in pids {
            let Ok(h) = OpenProcess(PROCESS_QUERY_LIMITED_INFORMATION, false, p) else { continue };
            let mut m = PROCESS_MEMORY_COUNTERS_EX2 { cb: size_of::<PROCESS_MEMORY_COUNTERS_EX2>() as u32, ..Default::default() };
            if GetProcessMemoryInfo(h, &mut m as *mut _ as *mut PROCESS_MEMORY_COUNTERS, m.cb).is_ok() { ws += m.PrivateWorkingSetSize as u64; commit += m.PrivateUsage as u64; }
            let _ = CloseHandle(h);
        }
        (ws as f64 / 1048576.0, commit as f64 / 1048576.0)
    }
}

impl App {
    pub fn browser_pid(&self) -> u32 { let mut p = 0; unsafe { let _ = self.ui.BrowserProcessId(&mut p); } p }

    /// Ask the page to use less memory. Cheap and harmless for background tabs.
    pub fn lighten(&self, t: &Tab, low: bool) {
        if let Some((v, _)) = &*t.view.borrow() { if let Ok(v) = v.cast::<ICoreWebView2_19>() { unsafe { let _ = v.SetMemoryUsageTargetLevel(if low { COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_LOW } else { COREWEBVIEW2_MEMORY_USAGE_TARGET_LEVEL_NORMAL }); } } }
    }
    /// Stop the page but keep it in memory. Back and forward still work afterwards.
    pub fn freeze(&self, t: &Rc<Tab>, then: impl FnOnce(bool) + 'static) {
        let v = t.view.borrow().as_ref().map(|v| v.0.clone());
        let Some(v) = v.and_then(|v| v.cast::<ICoreWebView2_3>().ok()) else { return then(false) };
        self.lighten(t, true);
        let id = t.id;
        let r = unsafe { v.TrySuspend(&TrySuspendCompletedHandler::create(Box::new(move |e, ok| {
            let ok = e.is_ok() && ok;
            if ok { if let Some(t) = app().and_then(|a| a.tab(id)) { t.state.set(State::Frozen); } }
            then(ok);
            Ok(())
        }))) };
        if r.is_err() { /* `then` was moved into the handler; nothing else to do */ }
    }
    /// Take the page out of memory. Keeps its address, title, icon and where you had scrolled to.
    pub fn discard(&self, t: &Rc<Tab>) {
        if self.active.get() == t.id && self.full.borrow().is_some() { self.set_full(false, false); }
        let Some((_, c)) = t.view.borrow_mut().take() else { return };
        unsafe { let _ = c.Close(); }
        // the Back list lives on without the page
        { let n = std::mem::take(&mut *t.native.borrow_mut()); let mut p = t.past.borrow_mut(); p.extend(n); let k = p.len().saturating_sub(50); p.drain(..k); }
        t.page.forget();
        t.state.set(State::Gone);
        t.loading.set(false);
        t.audio.set(false);
        t.typed.borrow_mut().clear();
        t.waking.set(false);
        self.changed();
    }

    /// Measures one heavy tab hidden, lightened, frozen and gone. Test only: `--sleep-test URL`.
    pub fn sleep_test(self: &Rc<App>, url: String, out: std::path::PathBuf) {
        let heavy = self.open(Some(&url), true);
        let log = Rc::new(std::cell::RefCell::new(format!("{url}\n")));
        let note = { let (a, log) = (self.clone(), log.clone()); move |what: &str| { let (ws, c) = memory(a.browser_pid()); log.borrow_mut().push_str(&format!("{what:<28} {ws:>7.0} MB in use   {c:>7.0} MB reserved\n")); let _ = std::fs::write(&out, &*log.borrow()); } };
        let (a, h) = (self.clone(), heavy.clone());
        let steps: Vec<(u32, Box<dyn FnOnce()>)> = vec![
            (16000, Box::new({ let n = note.clone(); move || n("1 visible, loaded") })),
            (200, Box::new({ let a = a.clone(); move || { a.open(None, true); } })),
            (10000, Box::new({ let n = note.clone(); move || n("2 hidden") })),
            (200, Box::new({ let (a, h) = (a.clone(), h.clone()); move || a.lighten(&h, true) })),
            (10000, Box::new({ let n = note.clone(); move || n("3 + asked to use less") })),
            (200, Box::new({ let (a, h, n) = (a.clone(), h.clone(), note.clone()); move || a.freeze(&h, move |ok| n(&format!("  freeze worked: {ok}"))) })),
            (10000, Box::new({ let n = note.clone(); move || n("4 + frozen") })),
            (200, Box::new({ let (a, h) = (a.clone(), h.clone()); move || a.discard(&h) })),
            (10000, Box::new({ let n = note.clone(); move || n("5 gone (only the record)") })),
            (200, Box::new(|| unsafe { let _ = windows::Win32::UI::WindowsAndMessaging::PostQuitMessage(0); })),
        ];
        fn run(a: Rc<App>, mut steps: Vec<(u32, Box<dyn FnOnce()>)>) {
            if steps.is_empty() { return; }
            let (ms, f) = steps.remove(0);
            let b = a.clone();
            a.later(ms, move || { f(); run(b, steps); });
        }
        run(self.clone(), steps);
    }
}

impl crate::block::Page {
    /// The page is gone: rules it had must be registered again when it comes back.
    pub fn forget(&self) { self.scripts.borrow_mut().clear(); self.keep.borrow_mut().clear(); }
}


// ---------- when tabs sleep ----------

#[derive(Clone, Copy)]
pub struct Rules { pub on: bool, pub limit_mb: u32 }
impl Default for Rules { fn default() -> Self { Self { on: true, limit_mb: 1000 } } }

/// Seconds before a tab you left is frozen, before it fully sleeps, and between checks. `--sleep-fast` shortens them for tests.
fn timing(fast: bool) -> (u64, u64, u32) { if fast { (6, 14, 2000) } else { (300, 1200, 10_000) } }

impl App {
    /// Why this tab must not fully sleep right now, if anything.
    pub fn guard(&self, t: &Tab) -> Option<&'static str> {
        if t.audio.get() { return Some("Playing sound"); }
        if t.call.get() { return Some("Using the camera or microphone"); }
        if t.typed.borrow().values().any(|v| *v) { return Some("Has text you have not sent"); }
        if t.loading.get() { return Some("Still loading"); }
        None
    }
    /// Tabs whose page could not be loaded again the same way: a submitted form, or a pop-up still talking to its opener.
    fn fragile(&self, t: &Tab) -> bool { t.posted.get() || t.linked.get() }

    pub fn tick(self: &Rc<App>) {
        let (freeze_after, sleep_after, every) = timing(self.fast);
        let rules = self.rules.get();
        // a page stuck loading for over a minute stops holding up the tabs waiting their turn
        for t in self.tabs.borrow().iter() { if t.loading.get() && t.id != self.active.get() && t.last.get().elapsed().as_secs() > 60 { t.loading.set(false); } }
        self.pump();
        self.archive_old();
        let tabs: Vec<Rc<Tab>> = self.tabs.borrow().clone();
        for t in tabs.iter().filter(|t| !self.on_screen(t.id) && t.view.borrow().is_some()) {
            let idle = t.last.get().elapsed().as_secs();
            if !rules.on || self.guard(t).is_some() { continue; }
            if idle >= sleep_after && !self.fragile(t) { self.discard(t); }
            else if idle >= freeze_after && t.state.get() == State::Awake { self.freeze(t, |_| {}); }
        }
        // Over the limit: the tabs you have not used for longest sleep first, until 10% under it.
        let (mut used, _) = memory(self.browser_pid());
        if rules.on && used > rules.limit_mb as f64 {
            let mut list: Vec<Rc<Tab>> = tabs.into_iter().filter(|t| !self.on_screen(t.id) && t.view.borrow().is_some() && self.guard(t).is_none() && !self.fragile(t)).collect();
            list.sort_by_key(|t| t.last.get());
            for t in list { if used < rules.limit_mb as f64 * 0.9 { break; } self.discard(&t); std::thread::sleep(std::time::Duration::from_millis(400)); used = memory(self.browser_pid()).0; }
        }
        // refresh the picture of the tab you are looking at now and then
        if let Some(t) = self.current() { if t.shot.get().elapsed().as_secs() >= if self.fast { 3 } else { 30 } { self.snapshot(&t); } }
        self.tell(serde_json::json!({ "mem": { "used": used.round(), "limit": rules.limit_mb, "on": rules.on } }));
        let a = self.clone();
        self.later(every, move || a.tick());
    }

    /// You switched away from `t`: remember when, ask it to use less memory, and keep a picture of it for waking up.
    pub fn leave(&self, t: &Rc<Tab>) {
        t.last.set(std::time::Instant::now());
        let v = t.view.borrow().as_ref().map(|v| v.0.clone());
        let Some(v) = v else { return };
        self.lighten(t, true);
        if !t.url.borrow().starts_with("http") { return; }
        let id = t.id;
        unsafe {
            let _ = v.ExecuteScript(windows::core::w!("scrollY"), &ExecuteScriptCompletedHandler::create(Box::new(move |_, y| { if let Some(t) = app().and_then(|a| a.tab(id)) { t.scroll.set(y.parse().unwrap_or(0.0)); } Ok(()) })));
        }
        self.snapshot(t);
    }
    /// Keep a picture of the tab for when it wakes up. Written to a temporary file first, so a failed picture never replaces a good one.
    pub fn snapshot(&self, t: &Rc<Tab>) {
        let v = t.view.borrow().as_ref().map(|v| v.0.clone());
        let Some(v) = v else { return };
        if !t.url.borrow().starts_with("http") || t.loading.get() || t.waking.get() { return; }
        let (path, id) = (self.preview(t.id), t.id);
        let tmp = path.with_extension("tmp");
        let _ = std::fs::create_dir_all(path.parent().unwrap());
        unsafe {
            use windows::Win32::System::Com::*;
            let Ok(s) = windows::Win32::UI::Shell::SHCreateStreamOnFileEx(&windows::core::HSTRING::from(tmp.as_os_str()), (STGM_CREATE | STGM_WRITE).0, 0x80, true, None) else { return };
            let keep = s.clone();
            let _ = v.CapturePreview(COREWEBVIEW2_CAPTURE_PREVIEW_IMAGE_FORMAT_JPEG, &s, &CapturePreviewCompletedHandler::create(Box::new(move |e| {
                let _ = keep.Commit(STGC_DEFAULT);
                drop(keep);
                if e.is_ok() && std::fs::metadata(&tmp).is_ok_and(|m| m.len() > 4000) { let _ = std::fs::rename(&tmp, &path); if let Some(t) = app().and_then(|a| a.tab(id)) { t.shot.set(std::time::Instant::now()); } } else { let _ = std::fs::remove_file(&tmp); }
                Ok(())
            })));
        }
    }
    pub fn preview(&self, id: u32) -> std::path::PathBuf { self.profile.join("previews").join(format!("{id}.jpg")) }

    /// You opened `t`. Frozen pages start again by themselves once visible; pages that are gone load again.
    pub fn arrive(&self, t: &Rc<Tab>) {
        t.used.set(crate::archive::now());
        t.last.set(std::time::Instant::now());
        match t.state.get() {
            State::Frozen => { t.state.set(State::Awake); self.lighten(t, false); }
            State::Gone => {
                t.state.set(State::Awake);
                let url = t.url.borrow().clone();
                if !url.starts_with("http") && !url.starts_with("file:") { return; } // our own pages need no waking
                t.waking.set(true);
                let data = std::fs::read(self.preview(t.id)).map(|b| { use base64::Engine as _; base64::engine::general_purpose::STANDARD.encode(b) }).unwrap_or_default();
                self.tell(serde_json::json!({ "wake": { "id": t.id, "preview": data } }));
                self.go(t, &url);
            }
            State::Awake => self.lighten(t, false),
        }
    }
    /// The woken page has drawn itself: put it back where you were reading and show it.
    pub fn woke(&self, t: &Rc<Tab>) {
        if !t.waking.replace(false) { return; }
        let y = t.scroll.get();
        if y > 0.0 { if let Some((v, _)) = &*t.view.borrow() { unsafe { let _ = v.ExecuteScript(&windows::core::HSTRING::from(format!("scrollTo(0,{y})")), None); } } }
        self.layout();
        self.tell(serde_json::json!({ "woke": t.id }));
    }

    // ---------- tabs come back after a restart ----------
    pub fn save_soon(self: &Rc<App>) {
        if self.saving.replace(true) { return; }
        let a = self.clone();
        self.later(1000, move || { a.saving.set(false); a.save(); });
    }
    pub fn save(&self) {
        let tabs: Vec<serde_json::Value> = self.tabs.borrow().iter().filter(|t| !t.url.borrow().is_empty()).map(|t| { let past = keep_past(t); serde_json::json!({ "url": *t.url.borrow(), "title": *t.title.borrow(), "icon": *t.icon.borrow(), "scroll": t.scroll.get(), "used": t.used.get(), "space": *t.space.borrow(), "active": t.id == self.active.get(), "past": past }) }).collect();
        let (file, tmp) = (self.profile.join("session.json"), self.profile.join("session.json.tmp"));
        if std::fs::write(&tmp, serde_json::json!({ "v": 1, "tabs": tabs, "space": *self.space.borrow() }).to_string()).is_ok() { let _ = std::fs::rename(&tmp, &file); }
    }
    /// Open the tabs from last time. Only the one you were looking at loads; the rest wait until you open them.
    pub fn restore(self: &Rc<App>) -> bool {
        let Ok(s) = std::fs::read_to_string(self.profile.join("session.json")) else { return false };
        let Ok(v) = serde_json::from_str::<serde_json::Value>(&s) else { return false };
        // pictures from last time belong to tab numbers that no longer exist
        let _ = std::fs::remove_dir_all(self.profile.join("previews"));
        let list = v["tabs"].as_array().cloned().unwrap_or_default();
        if list.is_empty() { return false; }
        let mut active = None;
        for x in &list {
            let t = self.open_at(None, false, true);
            *t.url.borrow_mut() = x["url"].as_str().unwrap_or("").into();
            *t.title.borrow_mut() = x["title"].as_str().unwrap_or("").into();
            *t.icon.borrow_mut() = x["icon"].as_str().unwrap_or("").into();
            t.scroll.set(x["scroll"].as_f64().unwrap_or(0.0));
            t.used.set(x["used"].as_u64().unwrap_or_else(crate::archive::now));
            *t.space.borrow_mut() = x["space"].as_str().unwrap_or("").to_string();
            *t.past.borrow_mut() = x["past"].as_array().map(|a| a.iter().filter_map(|u| u.as_str().map(String::from)).collect()).unwrap_or_default();
            t.state.set(State::Gone);
            if x["active"] == true || active.is_none() { active = Some(t.id); }
        }
        // back in the Space you were in (a Space deleted since then falls back to the main one)
        let sp = v["space"].as_str().unwrap_or("").to_string();
        if self.spaces.borrow().iter().any(|s| s["id"] == sp.as_str()) { *self.space.borrow_mut() = sp; }
        if let Some(id) = active { self.show(id); }
        self.save();
        true
    }
}

/// The last 50 Back entries of a tab, its own and those from before it slept.
fn keep_past(t: &crate::Tab) -> Vec<String> { let mut p: Vec<String> = t.past.borrow().iter().chain(t.native.borrow().iter()).cloned().collect(); let k = p.len().saturating_sub(50); p.drain(..k); p }

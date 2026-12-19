//! Flanker, stage 2: tabs, a sidebar that opens on hover, a start page, and ad blocking with every site's own rules.
//! Flags: --url X, --glass lens|blur|none, --profile DIR; for tests only: --tabs a,b --pin --mute --debug-port N.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

use windows::Win32::System::DataExchange::COPYDATASTRUCT;
mod block;
mod download;
mod history;
mod permit;
mod ext;
mod home;
mod lists;
mod settings;
mod archive;
mod spaces;
mod update;
mod sleep;

use base64::Engine as _;
use serde_json::{json, Value};
use std::{cell::{Cell, RefCell}, path::{Path, PathBuf}, rc::Rc, sync::mpsc};
use webview2_com::{Microsoft::Web::WebView2::Win32::*, *};
use windows::{
    core::{w, Interface, Result, BOOL, HSTRING, PCWSTR, PWSTR},
    Win32::{
        Foundation::*, Graphics::{Dwm::*, Gdi::*}, System::{Com::*, LibraryLoader::GetModuleHandleW},
        UI::{Controls::MARGINS, HiDpi::*, Input::KeyboardAndMouse::*, Shell::{FOLDERID_Pictures, SHCreateStreamOnFileEx, SHGetKnownFolderPath, KF_FLAG_DEFAULT}, WindowsAndMessaging::*},
    },
};

pub const NOTES: &str = "flanker://notes";
pub const ARCHIVE: &str = "flanker://archive";
const BAR: i32 = 54; // top bar height
const RAIL: i32 = 62; // closed sidebar width
const SIDE: i32 = 248; // open sidebar width
const EDGE: i32 = 5; // strip around the window used for resizing
const HOME: &str = "https://flanker.example/app.html"; // our own interface, served from ui/ to our own layer only

pub struct Tab {
    pub id: u32,
    /// Back history that outlived the page's own: from before it slept, or before a restart. Oldest first.
    past: RefCell<Vec<String>>,
    /// The page's own history before the current entry, kept up to date so it survives sleep.
    native: RefCell<Vec<String>>,
    /// Where Forward goes after stepping back into `past`.
    ahead: RefCell<Vec<String>>,
    /// The next navigation replaces the current entry instead of adding one.
    replacing: Cell<bool>,
    view: RefCell<Option<(ICoreWebView2, ICoreWebView2Controller)>>,
    title: RefCell<String>,
    url: RefCell<String>,
    icon: RefCell<String>,
    loading: Cell<bool>,
    pub restarting: Cell<bool>,
    audio: Cell<bool>,
    pub blocked: Cell<u32>,
    pub page: block::Page,
    state: Cell<sleep::State>,
    last: Cell<std::time::Instant>,
    /// When you last opened this tab, in seconds since 1970: kept across restarts for the Archive.
    used: Cell<u64>,
    /// The Space this tab belongs to; empty is the main one.
    space: RefCell<String>,
    scroll: Cell<f64>,
    waking: Cell<bool>,
    /// Per frame: does it hold text you typed and have not sent?
    typed: RefCell<std::collections::HashMap<i64, bool>>,
    call: Cell<bool>,
    pub posted: Cell<bool>,
    linked: Cell<bool>,
    shot: Cell<std::time::Instant>,
}

pub struct App {
    hwnd: HWND,
    /// Window that holds the website. Cutting a strip out of it uncovers our own layer underneath.
    host: HWND,
    env: ICoreWebView2Environment,
    ui: ICoreWebView2,
    ui_ctl: ICoreWebView2Controller,
    tabs: RefCell<Vec<Rc<Tab>>>,
    active: Cell<u32>,
    next: Cell<u32>,
    closed: RefCell<Vec<String>>,
    only_page: Cell<bool>,
    pinned: Cell<bool>,
    cut: Cell<i32>,
    dirty: Cell<bool>,
    sites: RefCell<Vec<Value>>,
    pub blocker: block::Blocker,
    profile: PathBuf,
    mode: RefCell<String>,
    mute: bool,
    test: bool,
    timers: RefCell<std::collections::HashMap<usize, Box<dyn FnOnce()>>>,
    rules: Cell<sleep::Rules>,
    fast: bool,
    saving: Cell<bool>,
    /// Fullscreen: where the window was before, to put it back. `page` is true when a page asked (a video), false for F11.
    full: RefCell<Option<(WINDOWPLACEMENT, isize, bool)>>,
    /// Part of the website window our own layer draws over: x, y, width, height.
    hole: Cell<Option<(i32, i32, i32, i32)>>,
    downloads: download::Downloads,
    history: history::Store,
    asks: permit::Asks,
    settings: RefCell<Value>,
    lists_updating: Cell<bool>,
    lists_error: RefCell<Option<String>>,
    /// The filter lists and scriptlets shipped with Flanker.
    lists_home: PathBuf,
    /// Our interface files: app.html, reader.js and the rest.
    ui_dir: PathBuf,
    /// Two tabs side by side: left, right.
    split: Cell<Option<(u32, u32)>>,
    spaces: RefCell<Vec<Value>>,
    /// The Space you are in.
    space: RefCell<String>,
    /// Background tabs waiting their turn to load.
    queue: RefCell<std::collections::VecDeque<u32>>,
}

thread_local!(static APP: RefCell<Option<Rc<App>>> = const { RefCell::new(None) });
/// Test copies only: a line in the profile's events.log.
pub fn note(s: &str) { if let Some(a) = app() { if a.test { use std::io::Write; if let Ok(mut f) = std::fs::OpenOptions::new().append(true).create(true).open(a.profile.join("events.log")) { let _ = writeln!(f, "{s}"); } } } }
pub fn app() -> Option<Rc<App>> { APP.try_with(|a| a.borrow().clone()).ok().flatten() }

pub fn take(f: impl FnOnce(*mut PWSTR) -> Result<()>) -> String {
    let mut p = PWSTR::null();
    if f(&mut p).is_err() || p.is_null() { return String::new(); }
    CoTaskMemPWSTR::from(p).to_string()
}

const WM_REFRESH: u32 = WM_APP + 1;

impl App {
    pub fn tab(&self, id: u32) -> Option<Rc<Tab>> { self.tabs.borrow().iter().find(|t| t.id == id).cloned() }
    fn current(&self) -> Option<Rc<Tab>> { self.tab(self.active.get()) }
    fn tell(&self, v: Value) { unsafe { let _ = self.ui.PostWebMessageAsJson(&HSTRING::from(v.to_string())); } }

    /// Something visible changed. Several changes in a row reach the interface as one update.
    pub fn changed(&self) {
        if let Some(a) = app() { a.save_soon(); }
        if !self.dirty.replace(true) { unsafe { let _ = PostMessageW(Some(self.hwnd), WM_REFRESH, WPARAM(0), LPARAM(0)); } }
    }
    fn refresh(&self) {
        self.dirty.set(false);
        let Some(t) = self.current() else { return };
        let (mut back, mut fwd) = (BOOL::default(), BOOL::default());
        if let Some((v, _)) = &*t.view.borrow() { unsafe { let _ = (v.CanGoBack(&mut back), v.CanGoForward(&mut fwd)); } }
        let (back, fwd) = (BOOL::from(back.as_bool() || !t.past.borrow().is_empty()), BOOL::from(fwd.as_bool() || !t.ahead.borrow().is_empty()));
        let tabs: Vec<Value> = self.tabs.borrow().iter().map(|t| json!({ "id": t.id, "title": *t.title.borrow(), "url": *t.url.borrow(), "space": *t.space.borrow(), "loading": t.loading.get(), "audio": t.audio.get(), "muted": t.view.borrow().as_ref().and_then(|v| v.0.cast::<ICoreWebView2_8>().ok()).map(|v| { let mut b = BOOL::default(); unsafe { let _ = v.IsMuted(&mut b); } b.as_bool() }).unwrap_or(false), "sleep": match t.state.get() { sleep::State::Awake => "", sleep::State::Frozen => "frozen", sleep::State::Gone => "gone" }, "why": self.guard(t) })).collect();
        let url = t.url.borrow().clone();
        self.tell(json!({ "state": { "tabs": tabs, "active": t.id, "back": back.as_bool(), "fwd": fwd.as_bool(), "blocked": t.blocked.get(), "off": self.blocker.is_off(&url), "pinned": self.pinned.get(), "onlyPage": self.only_page.get(), "starred": self.starred(&url), "store": ext::store_id(&url), "split": self.split.get().map(|(a, b)| vec![a, b]), "space": *self.space.borrow(), "spaces": *self.spaces.borrow() } }));
        let title = t.title.borrow().clone();
        unsafe { let _ = SetWindowTextW(self.hwnd, &HSTRING::from(if title.is_empty() { "Flanker".into() } else { format!("{title} - Flanker") })); }
    }
    fn tell_icon(&self, t: &Tab) { self.tell(json!({ "icon": { "id": t.id, "data": *t.icon.borrow() } })); }
    fn tell_sites(&self) { self.tell(json!({ "sites": self.sites.borrow().iter().take(8).collect::<Vec<_>>() })); }

    /// Run `f` once after `ms`.
    pub fn later(&self, ms: u32, f: impl FnOnce() + 'static) {
        thread_local!(static N: Cell<usize> = const { Cell::new(100) });
        let id = N.replace(N.get() + 1);
        self.timers.borrow_mut().insert(id, Box::new(f));
        unsafe { SetTimer(Some(self.hwnd), id, ms, None); }
    }
    fn px(&self, v: i32) -> i32 { unsafe { v * GetDpiForWindow(self.hwnd) as i32 / 96 } }
    fn layout(&self) {
        unsafe {
            let mut r = RECT::default();
            if GetClientRect(self.hwnd, &mut r).is_err() || r.right == 0 { return; }
            let full = self.full.borrow().is_some();
            let edge = if IsZoomed(self.hwnd).as_bool() || full { 0 } else { self.px(EDGE) };
            let _ = self.ui_ctl.SetBounds(RECT { left: edge, top: edge, right: r.right - edge, bottom: r.bottom - edge });
            let _ = self.ui_ctl.SetIsVisible(!full);
            let (left, top) = if full || self.only_page.get() { (edge, edge) } else { (edge + self.px(if self.pinned.get() { SIDE } else { RAIL }), self.px(BAR)) };
            let (w, h) = ((r.right - edge - left).max(1), (r.bottom - edge - top).max(1));
            let pair = self.split.get().filter(|(a, b)| self.tab(*a).is_some() && self.tab(*b).is_some());
            let has_page = self.current().is_some_and(|t| t.view.borrow().is_some() && !t.waking.get()) || pair.is_some();
            let _ = SetWindowPos(self.host, Some(HWND_TOP), left, top, w, h, SWP_NOACTIVATE | if has_page { SWP_SHOWWINDOW } else { SWP_HIDEWINDOW });
            // side by side: each half of the page area, with a thin gap of our own layer between them
            let gap = self.px(6);
            let half = (w - gap) / 2;
            for t in self.tabs.borrow().iter() {
                let Some((_, c)) = &*t.view.borrow() else { continue };
                let r = match pair { Some((a, _)) if t.id == a => RECT { left: 0, top: 0, right: half, bottom: h }, Some((_, b)) if t.id == b => RECT { left: half + gap, top: 0, right: w, bottom: h }, _ => RECT { left: 0, top: 0, right: w, bottom: h } };
                let _ = c.SetBounds(r);
                if pair.is_some_and(|(a, b)| t.id == a || t.id == b) { let _ = c.SetIsVisible(true); }
            }
            self.cut(self.cut.get());
        }
    }
    /// Fill the whole monitor with the page, with no bar, sidebar or window frame; or put everything back.
    fn set_full(&self, on: bool, page: bool) {
        unsafe {
            let was = self.full.borrow().is_some();
            if on && !was {
                let mut place = WINDOWPLACEMENT { length: size_of::<WINDOWPLACEMENT>() as u32, ..Default::default() };
                let _ = GetWindowPlacement(self.hwnd, &mut place);
                let style = GetWindowLongPtrW(self.hwnd, GWL_STYLE);
                *self.full.borrow_mut() = Some((place, style, page));
                self.cut(0);
                self.tell(json!({ "full": true }));
                let mut i = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
                let _ = GetMonitorInfoW(MonitorFromWindow(self.hwnd, MONITOR_DEFAULTTONEAREST), &mut i);
                let square = DWMWCP_DONOTROUND;
                let _ = DwmSetWindowAttribute(self.hwnd, DWMWA_WINDOW_CORNER_PREFERENCE, &square as *const _ as _, size_of_val(&square) as u32);
                SetWindowLongPtrW(self.hwnd, GWL_STYLE, (style & !(WS_OVERLAPPEDWINDOW.0 as isize)) | WS_POPUP.0 as isize);
                let m = i.rcMonitor;
                let _ = SetWindowPos(self.hwnd, Some(HWND_TOP), m.left, m.top, m.right - m.left, m.bottom - m.top, SWP_FRAMECHANGED | SWP_NOOWNERZORDER);
            } else if !on && was {
                let Some((place, style, _)) = self.full.borrow_mut().take() else { return };
                SetWindowLongPtrW(self.hwnd, GWL_STYLE, style);
                let round = DWMWCP_ROUND;
                let _ = DwmSetWindowAttribute(self.hwnd, DWMWA_WINDOW_CORNER_PREFERENCE, &round as *const _ as _, size_of_val(&round) as u32);
                let _ = SetWindowPlacement(self.hwnd, &place);
                let _ = SetWindowPos(self.hwnd, None, 0, 0, 0, 0, SWP_FRAMECHANGED | SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER | SWP_NOOWNERZORDER);
                self.tell(json!({ "full": false }));
            }
            self.layout();
            self.focus();
        }
    }
    /// Leave fullscreen however it was entered: a page is asked to leave, F11 is simply undone.
    fn leave_full(&self) {
        let page = self.full.borrow().as_ref().map(|f| f.2);
        match page {
            Some(true) => if let Some(t) = self.current() { if let Some((v, _)) = &*t.view.borrow() { unsafe { let _ = v.ExecuteScript(w!("document.fullscreenElement&&document.exitFullscreen()"), None); } } },
            Some(false) => self.set_full(false, false),
            None => {}
        }
        // the page may already be gone; make sure the window comes back regardless
        if let Some(a) = app() { a.later(400, move || if let Some(a) = app() { if a.full.borrow().as_ref().is_some_and(|f| f.2) && !a.page_is_full() { a.set_full(false, true); } }); }
    }
    fn page_is_full(&self) -> bool {
        let mut b = BOOL::default();
        if let Some(t) = self.current() { if let Some((v, _)) = &*t.view.borrow() { unsafe { let _ = v.ContainsFullScreenElement(&mut b); } } }
        b.as_bool()
    }
    /// Uncover `css` pixels of our own layer along the left side of the website. The website itself never moves.
    fn cut(&self, css: i32) {
        let was = self.cut.replace(css);
        if css > 0 && was == 0 { self.later(300, || if let Some(a) = app() { a.watch_cut(); }); }
        unsafe {
            let mut r = RECT::default();
            let _ = GetClientRect(self.host, &mut r);
            let hole = self.hole.get();
            if css <= 0 && hole.is_none() {
                let _ = SetWindowRgn(self.host, None, true);
                // make the website draw its whole area again, or the strip that was cut away can stay blank
                let _ = RedrawWindow(Some(self.host), None, None, RDW_INVALIDATE | RDW_ALLCHILDREN | RDW_UPDATENOW | RDW_FRAME);
                if let Some(t) = self.current() { if let Some((_, c)) = &*t.view.borrow() { let _ = c.NotifyParentWindowPositionChanged(); } }
                return;
            }
            let rgn = CreateRectRgn(self.px(css.max(0)), 0, r.right, r.bottom);
            // a hole where our own layer draws over the website, such as address suggestions; given in our layer's coordinates
            if let Some((x, y, w, h)) = hole {
                let mut at = POINT::default();
                let _ = MapWindowPoints(Some(self.host), Some(self.hwnd), std::slice::from_mut(&mut at));
                let mut ui = RECT::default(); let _ = self.ui_ctl.Bounds(&mut ui);
                let (ox, oy) = (ui.left - at.x, ui.top - at.y);
                let cut = CreateRectRgn(ox + self.px(x), oy + self.px(y), ox + self.px(x + w), oy + self.px(y + h));
                let _ = CombineRgn(Some(rgn), Some(rgn), Some(cut), RGN_DIFF);
                let _ = DeleteObject(cut.into());
            }
            let _ = SetWindowRgn(self.host, Some(rgn), true);
        }
    }
    /// Safety net while the sidebar is open over the website: if the pointer is over the website itself, or has left
    /// the window, the sidebar closes and the website is made whole, even if our layer missed the pointer leaving.
    fn watch_cut(&self) {
        if self.cut.get() <= 0 { return; }
        unsafe {
            let mut p = POINT::default();
            let mut r = RECT::default();
            let _ = GetCursorPos(&mut p);
            // another window on top of ours counts as away too
            let over = GetAncestor(WindowFromPoint(p), GA_ROOT) == self.hwnd;
            let _ = ScreenToClient(self.hwnd, &mut p);
            let _ = GetClientRect(self.hwnd, &mut r);
            let strip = self.px(RAIL + self.cut.get());
            let away = !over || p.x > strip || p.x < 0 || p.y < self.px(BAR) || p.y > r.bottom;
            if away { self.tell(json!({ "unpeek": true })); self.later(600, || if let Some(a) = app() { if a.cut.get() > 0 { a.cut(0); } }); return; }
        }
        self.later(250, || if let Some(a) = app() { a.watch_cut(); });
    }
    /// Picture of the strip of website the sidebar is about to cover.
    fn peek(&self, css: i32) {
        let Some(t) = self.current() else { return };
        let view = t.view.borrow().clone();
        let Some((v, c)) = view else { return self.tell(json!({ "peek": "" })) };
        let mut zoom = 1.0;
        unsafe { let _ = c.ZoomFactor(&mut zoom); }
        // page css pixels that one of our own css pixels covers
        let (id, w) = (t.id, css as f64 / zoom.max(0.1));
        let v2 = v.clone();
        cdp(&v, "Page.getLayoutMetrics", json!({}), move |m| {
            let p = &m["cssVisualViewport"];
            if p["clientHeight"].as_f64().unwrap_or(0.0) <= 0.0 { if let Some(a) = app() { a.tell(json!({ "peek": "" })); } return; }
            let clip = json!({ "x": p["pageX"], "y": p["pageY"], "width": w, "height": p["clientHeight"], "scale": 1 });
            cdp(&v2, "Page.captureScreenshot", json!({ "format": "jpeg", "quality": 90, "optimizeForSpeed": true, "clip": clip }), move |s| {
                if let Some(a) = app() { if a.active.get() == id { a.tell(json!({ "peek": s["data"] })); } }
            });
        });
    }

    // ---- tabs ----
    fn open(&self, url: Option<&str>, show: bool) -> Rc<Tab> { self.open_at(url, show, false) }
    /// Bring the window to the front, out of the taskbar if needed.
    fn raise(&self) { unsafe { if IsIconic(self.hwnd).as_bool() { let _ = ShowWindow(self.hwnd, SW_RESTORE); } let _ = SetForegroundWindow(self.hwnd); } self.focus(); }
    /// `last`: put the tab at the end of the list instead of next to the one you are on.
    fn open_at(&self, url: Option<&str>, show: bool, last: bool) -> Rc<Tab> {
        let id = self.next.replace(self.next.get() + 1);
        let t = Rc::new(Tab { id, past: Default::default(), native: Default::default(), used: Cell::new(archive::now()), space: RefCell::new(String::new()), ahead: Default::default(), replacing: Cell::new(false), view: RefCell::new(None), title: Default::default(), url: Default::default(), icon: Default::default(), loading: Cell::new(false), restarting: Cell::new(false), audio: Cell::new(false), blocked: Cell::new(0), page: Default::default(), state: Default::default(), last: Cell::new(std::time::Instant::now()), scroll: Cell::new(0.0), waking: Cell::new(false), typed: Default::default(), call: Cell::new(false), posted: Cell::new(false), linked: Cell::new(false), shot: Cell::new(std::time::Instant::now() - std::time::Duration::from_secs(3600)) });
        *t.space.borrow_mut() = self.space.borrow().clone();
        let at = self.tabs.borrow().iter().position(|t| t.id == self.active.get()).filter(|_| !last && (!show || url.is_some())).map_or(self.tabs.borrow().len(), |i| i + 1);
        self.tabs.borrow_mut().insert(at, t.clone());
        if show { self.show(id); }
        if let Some(u) = url { self.go(&t, u); }
        self.changed();
        t
    }
    /// On screen: the tab you are on, or either half of a split.
    pub fn on_screen(&self, id: u32) -> bool { id == self.active.get() || self.split.get().is_some_and(|(a, b)| id == a || id == b) }
    fn show(&self, id: u32) {
        let Some(t) = self.tab(id) else { return };
        // within a split, choosing either side just makes it the one you are using
        if let Some((a, b)) = self.split.get() {
            if id == a || id == b { if self.active.get() != id { self.active.set(id); self.arrive(&t); } self.layout(); self.changed(); return; }
            self.split.set(None);
        }
        if self.active.get() != id { if self.full.borrow().is_some() { self.leave_full(); } if let Some(old) = self.current() { self.leave(&old); } }
        self.active.set(id);
        self.arrive(&t);
        for o in self.tabs.borrow().iter().filter(|o| o.id != id) { if let Some((_, c)) = &*o.view.borrow() { unsafe { let _ = c.SetIsVisible(false); } } }
        if let Some((_, c)) = &*t.view.borrow() { unsafe { let _ = c.SetIsVisible(true); } }
        self.layout();
        self.focus();
        self.changed();
    }
    fn focus(&self) {
        unsafe {
            let t = self.current();
            let view = t.as_ref().and_then(|t| t.view.borrow().as_ref().map(|v| v.1.clone()));
            let _ = view.unwrap_or_else(|| self.ui_ctl.clone()).MoveFocus(COREWEBVIEW2_MOVE_FOCUS_REASON_PROGRAMMATIC);
        }
    }
    fn close(&self, id: u32) {
        let Some(i) = self.tabs.borrow().iter().position(|t| t.id == id) else { return };
        if self.active.get() == id && self.full.borrow().is_some() { self.set_full(false, false); }
        if self.split.get().is_some_and(|(a, b)| id == a || id == b) { self.split.set(None); }
        self.permission_drop(id);
        let t = self.tabs.borrow_mut().remove(i);
        let url = t.url.borrow().clone();
        if url.starts_with("http") { let mut c = self.closed.borrow_mut(); c.push(url); if c.len() > 25 { c.remove(0); } }
        if let Some((_, c)) = t.view.borrow_mut().take() { unsafe { let _ = c.Close(); } }
        let _ = std::fs::remove_file(self.preview(id));
        let _ = std::fs::remove_file(self.preview(id).with_extension("tmp"));
        if self.tabs.borrow().is_empty() { self.open(None, true); }
        else if self.active.get() == id { let n = { let l = self.tabs.borrow(); l[i.min(l.len() - 1)].id }; self.show(n); }
        self.changed();
    }
    /// Go to `url` in place of the current entry: stepping back into history the page itself no longer has.
    fn replace_with(&self, t: &Rc<Tab>, url: &str) {
        *t.url.borrow_mut() = url.to_string();
        let view = t.view.borrow().as_ref().map(|v| v.0.clone());
        match view {
            Some(v) => { t.replacing.set(true); unsafe { let _ = v.ExecuteScript(&HSTRING::from(format!("location.replace({})", json!(url))), None); } }
            None => self.go(t, url),
        }
        self.changed();
    }
    fn loading_in_background(&self) -> usize { self.tabs.borrow().iter().filter(|x| x.id != self.active.get() && x.loading.get()).count() }
    /// A background load finished: start the next tab waiting its turn.
    pub fn pump(&self) {
        while self.loading_in_background() < 2 {
            if self.queue.borrow().is_empty() { return; }
            // with the memory limit on, wait while Flanker is near it: the waiting tabs load when you open them, or once memory frees up
            let rules = self.rules.get();
            if rules.on && sleep::memory(self.browser_pid()).0 > rules.limit_mb as f64 * 0.7 { return; }
            let Some(id) = self.queue.borrow_mut().pop_front() else { return };
            let Some(t) = self.tab(id) else { continue };
            if t.view.borrow().is_some() || t.state.get() != sleep::State::Gone { continue; }
            t.state.set(sleep::State::Awake);
            let u = t.url.borrow().clone();
            self.go(&t, &u);
        }
    }
    /// History or Bookmarks: the tab already showing it, or a new one.
    fn open_internal(&self, url: &str) {
        if url != history::HISTORY && url != history::BOOKMARKS && url != settings::SETTINGS && url != NOTES && url != ARCHIVE { return; }
        let have = self.tabs.borrow().iter().find(|t| *t.url.borrow() == url).map(|t| t.id);
        match have { Some(id) => self.show(id), None => { self.open(Some(url), true); } }
    }
    fn go(&self, t: &Rc<Tab>, text: &str) {
        let url = address(text);
        // our own pages are drawn by our layer: no website behind them
        if url.starts_with("flanker://") {
            if t.view.borrow().is_some() { return self.open_internal(&url); }
            *t.url.borrow_mut() = url.clone();
            *t.title.borrow_mut() = if url == history::HISTORY { "History" } else if url == settings::SETTINGS { "Settings" } else if url == NOTES { "Notes" } else if url == ARCHIVE { "Archive" } else { "Bookmarks" }.into();
            t.loading.set(false);
            self.changed();
            return;
        }
        *t.url.borrow_mut() = url.clone();
        // many tabs opened at once load a few at a time, so memory never jumps
        if t.view.borrow().is_none() && self.active.get() != t.id && (self.loading_in_background() >= 2 || !self.queue.borrow().is_empty()) {
            t.state.set(sleep::State::Gone);
            t.loading.set(false);
            self.queue.borrow_mut().push_back(t.id);
            self.changed();
            return;
        }
        let view = t.view.borrow().as_ref().map(|v| v.0.clone());
        match view {
            Some(v) => unsafe { let _ = v.Navigate(&HSTRING::from(url)); },
            None => { t.loading.set(true); make_view(t.id, move |v| unsafe { let _ = v.Navigate(&HSTRING::from(url)); }); }
        }
        self.changed();
    }

    /// Commands from our own interface.
    fn from_ui(&self, msg: &str) {
        let (cmd, value) = msg.split_once('|').unwrap_or((msg, ""));
        let (t, num) = (self.current(), value.parse::<i32>().unwrap_or(0));
        let view = t.as_ref().and_then(|t| t.view.borrow().as_ref().map(|v| v.0.clone()));
        unsafe {
            match cmd {
                "ready" => { self.refresh(); self.tell_sites(); for t in self.tabs.borrow().iter() { self.tell_icon(t); } self.tell_downloads(); self.tell_extensions(); }
                "dl" => self.download_command(value),
                "star" => self.toggle_star(),
                "reveal" => { let p = PathBuf::from(value); if p.starts_with(self.pictures()) && p.exists() { let _ = windows::Win32::UI::Shell::ShellExecuteW(None, w!("open"), w!("explorer.exe"), &HSTRING::from(format!("/select,\"{}\"", p.display())), None, SW_SHOWNORMAL); } }
                "unsplit" => { self.split.set(None); let a = self.active.get(); self.show(a); }
                // the tab's right-click menu: `act:id`
                "tab" => {
                    let (act, id) = value.split_once(':').unwrap_or((value, ""));
                    let id: u32 = id.parse().unwrap_or(0);
                    let Some(x) = self.tab(id) else { return };
                    // close-others and close-below stay within this tab's Space
                    let order: Vec<u32> = self.tabs.borrow().iter().filter(|t| *t.space.borrow() == *x.space.borrow()).map(|t| t.id).collect();
                    let at = order.iter().position(|&i| i == id).unwrap_or(0);
                    match act {
                        "new" => { let n = self.open(None, true); let mut l = self.tabs.borrow_mut(); if let Some(p) = l.iter().position(|t| t.id == n.id) { let t = l.remove(p); let to = (at + 1).min(l.len()); l.insert(to, t); } }
                        "dup" => { let u = x.url.borrow().clone(); if self.active.get() != id { self.show(id); } if !u.is_empty() { self.open(Some(&u), true); } }
                        "reload" => { let v = x.view.borrow().as_ref().map(|v| v.0.clone()); match v { Some(v) => { let _ = v.Reload(); } None => { let u = x.url.borrow().clone(); if !u.is_empty() { self.go(&x, &u); } } } }
                        "mute" => if let Some(v) = x.view.borrow().as_ref().and_then(|v| v.0.cast::<ICoreWebView2_8>().ok()) { let mut b = BOOL::default(); let _ = v.IsMuted(&mut b); let _ = v.SetIsMuted(!b.as_bool()); },
                        "sleep" => if id != self.active.get() && self.guard(&x).is_none() { self.discard(&x); },
                        "close" => self.close(id),
                        "others" => for i in order.iter().filter(|&&i| i != id) { self.close(*i); },
                        "below" => for i in order.iter().skip(at + 1) { self.close(*i); },
                        "split" => if id != self.active.get() { self.split.set(Some((self.active.get(), id))); self.arrive(&x); self.layout(); },
                        "reopen" => { let u = self.closed.borrow_mut().pop(); if let Some(u) = u { self.open(Some(&u), true); } }
                        _ => {}
                    }
                    self.changed();
                }
                "perm" => self.permission_answer(value),
                "settings" => self.settings_command(value),
                "archive" => self.archive_command(value),
                "space" => self.space_command(value),
                "update" => match value.split_once(':') { Some(("install", j)) => { let v: Value = serde_json::from_str(j).unwrap_or_default(); self.install_update(v["url"].as_str().unwrap_or("").into(), v["size"].as_u64().unwrap_or(0), v["sha"].as_str().unwrap_or("").into()); } _ => self.check_update(value == "check") },
                "ext" => self.extension_command(value),
                "home" => self.home_command(value),
                "newtab" => { self.open(Some(value), true); }
                "page" => self.open_internal(value),
                "hole" => { let v: Vec<i32> = value.split(',').filter_map(|x| x.parse().ok()).collect(); self.hole.set((v.len() == 4).then(|| (v[0], v[1], v[2], v[3]))); self.cut(self.cut.get()); }
                "hist" | "marks" | "suggest" | "unhist" | "unmark" | "clearhist" => self.history_command(cmd, value),
                "go" => if let Some(t) = &t { self.go(t, value); self.focus(); },
                "new" => { self.open(None, true); }
                "show" => self.show(num as u32),
                "close" => self.close(num as u32),
                "back" => if let Some(t) = &t {
                    let mut can = BOOL::default();
                    if let Some(v) = &view { let _ = v.CanGoBack(&mut can); }
                    if can.as_bool() { if let Some(v) = &view { let _ = v.GoBack(); } }
                    else if let Some(u) = t.past.borrow_mut().pop() { t.ahead.borrow_mut().push(t.url.borrow().clone()); self.replace_with(t, &u); }
                },
                "fwd" => if let Some(t) = &t {
                    let mut can = BOOL::default();
                    if let Some(v) = &view { let _ = v.CanGoForward(&mut can); }
                    if can.as_bool() { if let Some(v) = &view { let _ = v.GoForward(); } }
                    else if let Some(u) = t.ahead.borrow_mut().pop() { t.past.borrow_mut().push(t.url.borrow().clone()); self.replace_with(t, &u); }
                },
                "reload" => if let Some(v) = view { let _ = v.Reload(); },
                // "This site is broken": blocking off here, the page again, and a note of where it happened
                "broken" => if let (Some(t), Some(v)) = (t.clone(), view.clone()) {
                    let u = t.url.borrow().clone();
                    if !self.blocker.is_off(&u) { self.blocker.toggle(&u); block::drop_rules(&v, &t, &u); let _ = v.Reload(); }
                    use std::io::Write;
                    if let Ok(mut f) = std::fs::OpenOptions::new().append(true).create(true).open(self.profile.join("broken-sites.txt")) { let _ = writeln!(f, "{}\t{}", std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0), u); }
                    self.changed();
                },
                "shield" => if let (Some(t), Some(v)) = (t, view) { let u = t.url.borrow().clone(); self.blocker.toggle(&u); block::drop_rules(&v, &t, &u); let _ = v.Reload(); self.changed(); },
                "peek" => if self.full.borrow().is_none() { self.peek(num) } else { self.tell(json!({ "peek": "" })) },
                "sleep" => if let Ok(v) = serde_json::from_str::<Value>(value) { let r = sleep::Rules { on: v["on"] != false, limit_mb: v["limit"].as_u64().unwrap_or(1000).clamp(300, 16000) as u32 }; self.rules.set(r); let _ = std::fs::write(self.profile.join("sleep.json"), json!({ "on": r.on, "limit": r.limit_mb }).to_string()); },
                "nap" => if let Some(t) = self.tab(num as u32) { if t.id != self.active.get() && self.guard(&t).is_none() { if let Some(a) = app() { a.discard(&t); } } },
                "cut" => if self.full.borrow().is_none() { self.cut(num.clamp(0, 2000)) },
                "pin" => { self.pinned.set(value == "1"); let _ = std::fs::write(self.profile.join("pinned.txt"), value); self.cut.set(0); self.layout(); self.changed(); }
                "min" => { let _ = ShowWindow(self.hwnd, SW_MINIMIZE); }
                "max" => { let _ = ShowWindow(self.hwnd, if IsZoomed(self.hwnd).as_bool() { SW_RESTORE } else { SW_MAXIMIZE }); }
                "quit" => { let _ = PostMessageW(Some(self.hwnd), WM_CLOSE, WPARAM(0), LPARAM(0)); }
                _ => {}
            }
        }
    }
    /// Commands from inside a page. It sits next to untrusted content, so only harmless page tools are accepted.
    /// Reader mode: Readability and our reader view, run in a private world of their own on this page.
    fn reader(&self, view: &ICoreWebView2) {
        let read = |n: &str| std::fs::read_to_string(self.ui_dir.join(n)).unwrap_or_default();
        let src = format!("{}\n{}", read("readability.js"), read("reader.js"));
        let v = view.clone();
        cdp(view, "Page.getFrameTree", json!({}), move |tree| {
            let Some(frame) = tree["frameTree"]["frame"]["id"].as_str().map(String::from) else { return };
            let v2 = v.clone();
            cdp(&v, "Page.createIsolatedWorld", json!({ "frameId": frame, "worldName": "flanker-reader" }), move |w| {
                if let Some(ctx) = w["executionContextId"].as_i64() { cdp(&v2, "Runtime.evaluate", json!({ "contextId": ctx, "expression": src, "returnByValue": true }), |_| {}); }
            });
        });
    }
    fn from_page(&self, id: u32, ctx: i64, msg: &str) {
        let Some(t) = self.tab(id) else { return };
        let Some(view) = t.view.borrow().as_ref().map(|v| v.0.clone()) else { return };
        let (cmd, value) = msg.split_once('|').unwrap_or((msg, ""));
        let hide = |list: Vec<String>, generic: bool| cdp(&view, "Runtime.evaluate", json!({ "contextId": ctx, "expression": format!("__flankerHide({},{generic})", json!(list)) }), |_| {});
        match cmd {
            "reader" => self.reader(&view),
            "full" if id == self.active.get() => { self.only_page.set(!self.only_page.get()); self.cut.set(0); self.layout(); self.changed(); }
            "shot" if id == self.active.get() => { let _ = self.screenshot(&view); }
            "mode" if ["lens", "blur", "none"].contains(&value) => { *self.mode.borrow_mut() = value.into(); let _ = std::fs::write(self.profile.join("glass.txt"), value); }
            "typed" => { t.typed.borrow_mut().insert(ctx, value == "1"); self.changed(); }
            "hide" => {
                if self.blocker.is_off(&t.url.borrow()) { return; }
                let (list, keep, generic) = self.blocker.hide(value);
                if generic { t.page.keep.borrow_mut().insert(ctx, keep); }
                hide(list, generic);
            }
            "ids" => if let (Some(keep), Ok((classes, ids))) = (t.page.keep.borrow().get(&ctx), serde_json::from_str::<(Vec<String>, Vec<String>)>(value)) {
                let list = self.blocker.hide_for(&classes, &ids, keep);
                if !list.is_empty() { hide(list, false); }
            },
            _ => {}
        }
    }
    /// Where screenshots go: Pictures\Flanker.
    fn pictures(&self) -> PathBuf { unsafe { SHGetKnownFolderPath(&FOLDERID_Pictures, KF_FLAG_DEFAULT, None).map(|p| PathBuf::from(CoTaskMemPWSTR::from(p).to_string()).join("Flanker")).unwrap_or_default() } }
    fn screenshot(&self, page: &ICoreWebView2) -> Result<()> {
        unsafe {
            let dir = PathBuf::from(CoTaskMemPWSTR::from(SHGetKnownFolderPath(&FOLDERID_Pictures, KF_FLAG_DEFAULT, None)?).to_string()).join("Flanker");
            let _ = std::fs::create_dir_all(&dir);
            let t = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_millis()).unwrap_or(0);
            let file = dir.join(format!("Flanker {t}.png"));
            let stream = SHCreateStreamOnFileEx(&HSTRING::from(file.as_os_str()), (STGM_CREATE | STGM_WRITE).0, 0x80, true, None)?;
            let keep = stream.clone();
            page.CapturePreview(COREWEBVIEW2_CAPTURE_PREVIEW_IMAGE_FORMAT_PNG, &stream, &CapturePreviewCompletedHandler::create(Box::new(move |e| {
                let _ = keep.Commit(STGC_DEFAULT);
                drop(keep);
                // where it went, with the picture itself for the little card that drops in
                if let (Some(a), Ok(b)) = (app(), std::fs::read(&file)) { a.tell(json!({ "shot": { "path": file, "img": format!("data:image/png;base64,{}", base64::engine::general_purpose::STANDARD.encode(&b)) } })); }
                e
            })))
        }
    }
    /// Keyboard shortcuts that work wherever the focus is. Returns true when handled.
    fn key(&self, vk: u32) -> bool {
        unsafe {
            // resizing the window inside WebView2's key callback stalls it, so act a moment later
            // Esc ends a page's fullscreen (a video); in F11 mode the page keeps Esc, like other browsers
            if vk == VK_ESCAPE.0 as u32 && self.full.borrow().as_ref().is_some_and(|f| f.2) { self.later(0, || if let Some(a) = app() { a.leave_full() }); return true; }
            if vk == 0xBC && GetKeyState(VK_CONTROL.0 as i32) < 0 { self.open_internal(settings::SETTINGS); return true; } // Ctrl+,
            if vk == VK_F11.0 as u32 { self.later(0, || if let Some(a) = app() { if a.full.borrow().is_some() { a.leave_full(); } else { a.set_full(true, false); } }); return true; }
            if GetKeyState(VK_CONTROL.0 as i32) >= 0 || GetKeyState(VK_MENU.0 as i32) < 0 { return false; }
            let shift = GetKeyState(VK_SHIFT.0 as i32) < 0;
            // tab keys stay within the Space you are in
            let mine = || -> Vec<u32> { self.tabs.borrow().iter().filter(|t| *t.space.borrow() == *self.space.borrow()).map(|t| t.id).collect() };
            let step = |d: usize| { let l = mine(); if l.is_empty() { return; } let i = l.iter().position(|&x| x == self.active.get()).unwrap_or(0); self.show(l[(i + d) % l.len()]); };
            match (vk as u8 as char, shift) {
                ('T', false) => { self.open(None, true); }
                ('H', false) => self.open_internal(history::HISTORY),
                ('O', true) => self.open_internal(history::BOOKMARKS),
                ('D', false) => self.toggle_star(),
                ('T', true) => { let u = self.closed.borrow_mut().pop(); if let Some(u) = u { self.open(Some(&u), true); } }
                ('W', false) => self.close(self.active.get()),
                ('L', false) => { let _ = self.ui_ctl.MoveFocus(COREWEBVIEW2_MOVE_FOCUS_REASON_PROGRAMMATIC); self.tell(json!({ "focus": true })); }
                ('\t', false) => step(1),
                ('\t', true) => step(mine().len().saturating_sub(1)),
                (c @ '1'..='9', false) => { let l = mine(); let n = if c == '9' { l.last().copied() } else { l.get(c as usize - '1' as usize).copied() }; if let Some(n) = n { self.show(n); } }
                _ => return false,
            }
            true
        }
    }
    /// Remember how often a site is opened, for the start page. Stays on this PC.
    fn visited(&self, t: &Tab) {
        let url = t.url.borrow().clone();
        self.remember(&url, &t.title.borrow());
        let site = block::site(&url);
        if site.is_empty() { return; }
        let mut l = self.sites.borrow_mut();
        let host = url.split('/').take(3).collect::<Vec<_>>().join("/");
        match l.iter_mut().find(|s| s["site"] == site.as_str()) {
            Some(s) => { s["count"] = json!(s["count"].as_u64().unwrap_or(0) + 1); if !t.icon.borrow().is_empty() { s["icon"] = json!(*t.icon.borrow()); } }
            None => l.push(json!({ "site": site, "url": host, "count": 1, "icon": *t.icon.borrow() })),
        }
        l.sort_by_key(|s| std::cmp::Reverse(s["count"].as_u64().unwrap_or(0)));
        l.truncate(40);
        let _ = std::fs::write(self.profile.join("sites.json"), json!(*l).to_string());
        drop(l);
        self.tell_sites();
    }
}

/// What was typed: a web address, or words to search for.
/// Files a browser shows itself; anything else belongs to another app.
pub const VIEWABLE: &[&str] = &["pdf", "html", "htm", "xhtml", "xht", "shtml", "mhtml", "mht", "svg", "png", "jpg", "jpeg", "jfif", "pjpeg", "gif", "webp", "avif", "bmp", "ico", "txt", "text", "log", "json", "xml"];
pub fn viewable(p: &Path) -> bool { p.extension().and_then(|e| e.to_str()).is_some_and(|e| VIEWABLE.contains(&e.to_ascii_lowercase().as_str())) }
fn is_path(t: &str) -> bool { let b = t.as_bytes(); (b.len() > 2 && b[0].is_ascii_alphabetic() && b[1] == b':' && (b[2] == b'\\' || b[2] == b'/')) || t.starts_with("\\\\") }
/// `C:\My files\a.pdf` → `file:///C:/My%20files/a.pdf`
pub fn file_url(p: &Path) -> String {
    let s = p.to_string_lossy().replace('\\', "/");
    let s = s.trim_start_matches('/');
    let enc: String = s.bytes().map(|b| if b.is_ascii_alphanumeric() || b"/:-_.~!$&'()*+,;=@".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect();
    if p.to_string_lossy().starts_with("\\\\") { format!("file://{enc}") } else { format!("file:///{enc}") }
}
fn address(text: &str) -> String {
    let text = text.trim();
    if text.starts_with("http://") || text.starts_with("https://") || text.starts_with("file:///") || text == "about:blank" || text == history::HISTORY || text == history::BOOKMARKS || text == settings::SETTINGS || text == NOTES || text == ARCHIVE || text.starts_with("chrome-extension://") { return text.into(); }
    let unquoted = text.trim_matches('"');
    if is_path(unquoted) { return file_url(Path::new(unquoted)); }
    let host = text.split(['/', '?', '#']).next().unwrap_or("");
    if host == "localhost" || host.starts_with("localhost:") || host.starts_with("127.0.0.1") { return format!("http://{text}"); }
    if !text.contains(char::is_whitespace) && host.contains('.') && !host.ends_with('.') && !host.contains(':') { return format!("https://{text}"); }
    let q: String = text.bytes().map(|b| if b.is_ascii_alphanumeric() || b"-_.~".contains(&b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect();
    settings::search_url(&q)
}

pub fn cdp(v: &ICoreWebView2, method: &str, params: Value, then: impl FnOnce(Value) + 'static) {
    unsafe {
        let _ = v.CallDevToolsProtocolMethod(&HSTRING::from(method), &HSTRING::from(params.to_string()), &CallDevToolsProtocolMethodCompletedHandler::create(Box::new(move |e, r| { then(if e.is_ok() { serde_json::from_str(&r).unwrap_or_default() } else { Value::Null }); Ok(()) })));
    }
}

/// Create the web view for a tab, set it up completely, then call `then`. Never blocks, so it is safe inside events.
fn make_view(id: u32, then: impl FnOnce(&ICoreWebView2) + 'static) {
    let Some(a) = app() else { return };
    let space = a.tab(id).map(|t| t.space.borrow().clone()).unwrap_or_default();
    let done = CreateCoreWebView2ControllerCompletedHandler::create(Box::new(move |e, c| unsafe {
        e?;
        let (Some(a), Some(c)) = (app(), c) else { return Ok(()) };
        let Some(t) = a.tab(id) else { return c.Close() }; // closed while it was being made
        let v = c.CoreWebView2()?;
        *t.view.borrow_mut() = Some((v.clone(), c.clone()));
        let _ = c.SetIsVisible(a.active.get() == id);
        watch(&v, &c, &t)?;
        block::install(&a.env, &v, &t)?;
        a.layout();
        if a.active.get() == id { a.focus(); }
        prepare(&v, id, then);
        Ok(())
    }));
    // a Space other than the main one has its own profile: its own cookies and sign-ins
    let r = unsafe {
        if space.is_empty() { a.env.CreateCoreWebView2Controller(a.host, &done) }
        else {
            (|| -> windows::core::Result<()> {
                let env = a.env.cast::<ICoreWebView2Environment10>()?;
                let o = env.CreateCoreWebView2ControllerOptions()?;
                o.SetProfileName(&HSTRING::from(App::space_profile(&space)))?;
                env.CreateCoreWebView2ControllerWithOptions(a.host, &o, &done)
            })()
        }
    };
    if let Err(e) = r { eprintln!("tab: {e:?}"); }
}

/// Put our page scripts into their own isolated world, with a private line back to us.
fn prepare(v: &ICoreWebView2, id: u32, then: impl FnOnce(&ICoreWebView2) + 'static) {
    let Some(a) = app() else { return };
    let cfg = format!(r#"{{"mode":"{}","test":{},"icons":{}}}"#, a.mode.borrow(), a.test, include_str!("../ui/icons.json"));
    let script = format!("{}\n{}", include_str!("../ui/hide.js"), include_str!("../ui/dock.js").replace("__CFG__", &cfg));
    unsafe {
        if let Ok(ev) = v.GetDevToolsProtocolEventReceiver(w!("Runtime.bindingCalled")) {
            let mut t = 0;
            let _ = ev.add_DevToolsProtocolEventReceived(&DevToolsProtocolEventReceivedEventHandler::create(Box::new(move |_, args| {
                let Some(args) = args else { return Ok(()) };
                let m: Value = serde_json::from_str(&take(|p| args.ParameterObjectAsJson(p))).unwrap_or_default();
                if m["name"] == "flankerNative" { if let (Some(a), Some(p)) = (app(), m["payload"].as_str()) { a.from_page(id, m["executionContextId"].as_i64().unwrap_or(0), p); } }
                Ok(())
            })), &mut t);
        }
    }
    cdp(v, "Page.enable", json!({}), |_| {});
    cdp(v, "Runtime.enable", json!({}), |_| {});
    cdp(v, "Runtime.addBinding", json!({ "name": "flankerNative", "executionContextName": "flanker" }), |_| {});
    let v2 = v.clone();
    cdp(v, "Page.addScriptToEvaluateOnNewDocument", json!({ "source": script, "worldName": "flanker" }), move |_| then(&v2));
}

/// Keep a tab's title, address, icon and state up to date.
fn watch(v: &ICoreWebView2, c: &ICoreWebView2Controller, t: &Rc<Tab>) -> Result<()> {
    let id = t.id;
    let on = move |f: fn(&App, &Rc<Tab>, &ICoreWebView2)| { if let Some(a) = app() { if let Some(t) = a.tab(id) { let v = t.view.borrow().as_ref().map(|v| v.0.clone()); if let Some(v) = v { f(&a, &t, &v); a.changed(); } } } };
    unsafe {
        let mut k = 0;
        let a = app().expect("running");
        v.cast::<ICoreWebView2_8>()?.SetIsMuted(a.mute)?;
        // passwords: offer to save them, and fill them in next time (kept by WebView2, encrypted, in the profile)
        if let Ok(s) = v.Settings().and_then(|s| s.cast::<ICoreWebView2Settings4>()) { let _ = s.SetIsPasswordAutosaveEnabled(true); let _ = s.SetIsGeneralAutofillEnabled(true); }
        // two-finger swipe left and right goes back and forward, as in Edge and Safari
        if let Ok(s) = v.Settings().and_then(|s| s.cast::<ICoreWebView2Settings6>()) { let _ = s.SetIsSwipeNavigationEnabled(true); }
        // websites see plain Chrome, as Brave does: WebView2 says "Edge", which makes Google push its own browser and some sites act differently
        if let Ok(s) = v.Settings().and_then(|s| s.cast::<ICoreWebView2Settings2>()) {
            let ua = take(|p| s.UserAgent(p));
            if let Some(i) = ua.find(" Edg/") {
                let rest = ua[i + 5..].find(' ').map(|j| &ua[i + 5 + j..]).unwrap_or("");
                let plain = format!("{}{}", &ua[..i], rest);
                let _ = s.SetUserAgent(&HSTRING::from(plain.as_str()));
                // the newer "brands" signal too: Chromium, without Edge
                let major = plain.split("Chrome/").nth(1).and_then(|v| v.split('.').next()).unwrap_or("140").to_string();
                let full = plain.split("Chrome/").nth(1).and_then(|v| v.split(' ').next()).unwrap_or("140.0.0.0").to_string();
                cdp(v, "Emulation.setUserAgentOverride", json!({ "userAgent": plain, "userAgentMetadata": { "brands": [{ "brand": "Chromium", "version": major }, { "brand": "Not.A/Brand", "version": "99" }], "fullVersionList": [{ "brand": "Chromium", "version": full }, { "brand": "Not.A/Brand", "version": "99.0.0.0" }], "platform": "Windows", "platformVersion": "15.0.0", "architecture": "x86", "model": "", "mobile": false, "bitness": "64" } }), |_| {});
            }
        }
        v.add_NavigationStarting(&NavigationStartingEventHandler::create(Box::new(move |v, e| { on(|a, t, _| { a.permission_drop(t.id); t.loading.set(true); t.blocked.set(0); t.page.keep.borrow_mut().clear(); t.typed.borrow_mut().clear(); t.call.set(false); }); if let (Some(v), Some(e), Some(t)) = (v, e, app().and_then(|a| a.tab(id))) { block::before_navigation(&v, &t, &e)?; } Ok(()) })), &mut k)?;
        v.add_NavigationCompleted(&NavigationCompletedEventHandler::create(Box::new(move |_, _| { on(|a, t, _| { if t.restarting.replace(false) { return; } t.replacing.set(false); t.loading.set(false); a.pump(); a.visited(t); a.woke(t); if let (Some(a), id) = (app(), t.id) { a.later(1500, move || if let Some(a) = app() { if let Some(t) = a.tab(id) { if a.active.get() == id { a.snapshot(&t); } } }); } }); Ok(()) })), &mut k)?;
        v.add_SourceChanged(&SourceChangedEventHandler::create(Box::new(move |_, _| { on(|_, t, v| { let u = take(|p| v.Source(p)); if u != "about:blank" { *t.url.borrow_mut() = u; } }); Ok(()) })), &mut k)?;
        // keep a copy of the page's Back list, so it survives the tab sleeping
        v.add_HistoryChanged(&HistoryChangedEventHandler::create(Box::new(move |_, _| { on(|_, t, v| { let id = t.id; cdp(v, "Page.getNavigationHistory", json!({}), move |h| { let Some(t) = app().and_then(|a| a.tab(id)) else { return }; let i = h["currentIndex"].as_u64().unwrap_or(0) as usize; *t.native.borrow_mut() = h["entries"].as_array().map(|e| e.iter().take(i).filter_map(|x| x["url"].as_str()).filter(|u| u.starts_with("http") || u.starts_with("file:")).map(String::from).collect()).unwrap_or_default(); }); }); Ok(()) })), &mut k)?;
        v.add_DocumentTitleChanged(&DocumentTitleChangedEventHandler::create(Box::new(move |_, _| { on(|a, t, v| { let title = take(|p| v.DocumentTitle(p)); a.remember(&t.url.borrow(), &title); *t.title.borrow_mut() = title; }); Ok(()) })), &mut k)?;
        v.cast::<ICoreWebView2_8>()?.add_IsDocumentPlayingAudioChanged(&IsDocumentPlayingAudioChangedEventHandler::create(Box::new(move |_, _| { on(|_, t, v| { let mut b = BOOL::default(); if let Ok(v) = v.cast::<ICoreWebView2_8>() { let _ = v.IsDocumentPlayingAudio(&mut b); } t.audio.set(b.as_bool()); }); Ok(()) })), &mut k)?;
        v.cast::<ICoreWebView2_4>()?.add_DownloadStarting(&DownloadStartingEventHandler::create(Box::new(move |v, e| {
            if let (Some(v), Some(e), Some(a)) = (v, e, app()) { let from = a.tab(id).map(|t| t.url.borrow().clone()).unwrap_or_default(); a.download_starting(&v, from, e)?; }
            Ok(())
        })), &mut k)?;
        v.add_WindowCloseRequested(&WindowCloseRequestedEventHandler::create(Box::new(move |_, _| { if let Some(a) = app() { a.close(id); } Ok(()) })), &mut k)?;
        v.cast::<ICoreWebView2_15>()?.add_FaviconChanged(&FaviconChangedEventHandler::create(Box::new(move |_, _| {
            on(|_, t, v| {
                let id = t.id;
                if let Ok(v) = v.cast::<ICoreWebView2_15>() { let _ = v.GetFavicon(COREWEBVIEW2_FAVICON_IMAGE_FORMAT_PNG, &GetFaviconCompletedHandler::create(Box::new(move |_, s| {
                    if let (Some(a), Some(s)) = (app(), s) { if let Some(t) = a.tab(id) { let b = read_all(&s); *t.icon.borrow_mut() = if b.is_empty() || b.len() > 200_000 { String::new() } else { format!("data:image/png;base64,{}", base64::engine::general_purpose::STANDARD.encode(b)) }; a.tell_icon(&t); a.visited(&t); } }
                    Ok(())
                }))); }
            });
            Ok(())
        })), &mut k)?;
        // Links and scripts that open a new window get a new tab. Pages keep their link to the tab that opened them, which sign-in pop-ups need.
        v.add_NewWindowRequested(&NewWindowRequestedEventHandler::create(Box::new(move |_, e| {
            let (Some(e), Some(a)) = (e, app()) else { return Ok(()) };
            e.SetHandled(true)?;
            let mut by_user = BOOL::default();
            e.IsUserInitiated(&mut by_user)?;
            if !by_user.as_bool() { return Ok(()); } // a pop-up nobody asked for
            let hold = e.GetDeferral()?;
            let t = a.open(None, GetKeyState(VK_CONTROL.0 as i32) >= 0);
            // a pop-up belongs to the Space of the page that opened it: same sign-ins, and WebView2 requires it
            if let Some(o) = a.tab(id) { *t.space.borrow_mut() = o.space.borrow().clone(); }
            t.linked.set(true);
            if let Some(o) = a.tab(id) { o.linked.set(true); }
            *t.url.borrow_mut() = take(|p| e.Uri(p));
            t.loading.set(true);
            make_view(t.id, move |v| { let _ = e.SetNewWindow(v); let _ = hold.Complete(); });
            Ok(())
        })), &mut k)?;
        v.add_ContainsFullScreenElementChanged(&ContainsFullScreenElementChangedEventHandler::create(Box::new(move |v, _| {
            let (Some(v), Some(a)) = (v, app()) else { return Ok(()) };
            if a.active.get() != id { return Ok(()); }
            let mut b = BOOL::default(); v.ContainsFullScreenElement(&mut b)?;
            let on = b.as_bool();
            a.later(0, move || if let Some(a) = app() { if on { a.set_full(true, true); } else if a.full.borrow().as_ref().is_some_and(|f| f.2) { a.set_full(false, true); } });
            Ok(())
        })), &mut k)?;
        // a call: camera or microphone in use keeps the tab awake until it leaves the page
        v.add_PermissionRequested(&PermissionRequestedEventHandler::create(Box::new(move |_, e| {
            if let Some(e) = e { let mut k = COREWEBVIEW2_PERMISSION_KIND::default(); e.PermissionKind(&mut k)?; if k == COREWEBVIEW2_PERMISSION_KIND_CAMERA || k == COREWEBVIEW2_PERMISSION_KIND_MICROPHONE { on(|_, t, _| t.call.set(true)); } permit::requested(id, e)?; }
            Ok(())
        })), &mut k)?;
        // a page that crashed is treated as asleep: it loads again when you open it
        v.add_ProcessFailed(&ProcessFailedEventHandler::create(Box::new(move |_, e| {
            let Some(e) = e else { return Ok(()) };
            let mut kind = COREWEBVIEW2_PROCESS_FAILED_KIND::default(); e.ProcessFailedKind(&mut kind)?;
            if kind == COREWEBVIEW2_PROCESS_FAILED_KIND_RENDER_PROCESS_EXITED || kind == COREWEBVIEW2_PROCESS_FAILED_KIND_RENDER_PROCESS_UNRESPONSIVE {
                if let Some(a) = app() { if let Some(t) = a.tab(id) { let here = a.active.get() == id; a.discard(&t); if here { a.arrive(&t); } } }
            }
            Ok(())
        })), &mut k)?;
        c.add_GotFocus(&FocusChangedEventHandler::create(Box::new(move |_, _| { if let Some(a) = app() { if a.split.get().is_some_and(|(l, r)| id == l || id == r) && a.active.get() != id { a.active.set(id); a.changed(); } } Ok(()) })), &mut k)?;
        keys(c)?;
    }
    Ok(())
}
fn keys(c: &ICoreWebView2Controller) -> Result<()> {
    unsafe {
        let mut k = 0;
        c.add_AcceleratorKeyPressed(&AcceleratorKeyPressedEventHandler::create(Box::new(|_, e| {
            let (Some(e), Some(a)) = (e, app()) else { return Ok(()) };
            let (mut kind, mut vk) = (COREWEBVIEW2_KEY_EVENT_KIND::default(), 0);
            e.KeyEventKind(&mut kind)?;
            e.VirtualKey(&mut vk)?;
            if kind == COREWEBVIEW2_KEY_EVENT_KIND_KEY_DOWN && a.key(vk) { e.SetHandled(true)?; }
            Ok(())
        })), &mut k)
    }
}
fn read_all(s: &IStream) -> Vec<u8> {
    let (mut out, mut buf) = (vec![], [0u8; 8192]);
    loop {
        let mut n = 0u32;
        let r = unsafe { s.Read(buf.as_mut_ptr() as _, buf.len() as u32, Some(&mut n)) };
        if r.is_err() || n == 0 { return out; }
        out.extend_from_slice(&buf[..n as usize]);
    }
}

unsafe extern "system" fn wndproc(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    match m {
        WM_TIMER => { let _ = KillTimer(Some(h), w.0); if let Some(f) = app().and_then(|a| a.timers.borrow_mut().remove(&w.0)) { f(); } return LRESULT(0); }
        WM_REFRESH => { if let Some(a) = app() { a.refresh(); } return LRESULT(0); }
        // a second launch (a file opened from Explorer, a link from another app) hands its pages to this window
        WM_COPYDATA => {
            let c = &*(l.0 as *const COPYDATASTRUCT);
            if c.dwData == 0xF1A4 && !c.lpData.is_null() {
                let text = String::from_utf8_lossy(std::slice::from_raw_parts(c.lpData as *const u8, c.cbData as usize)).into_owned();
                if let Some(a) = app() { for u in text.lines().filter(|u| !u.is_empty()) { a.open(Some(u), true); } a.raise(); }
            }
            return LRESULT(1);
        }
        download::WM_DL => { if let Some(a) = app() { a.downloads_inbox(); } return LRESULT(0); }
        ext::WM_EXT => { if let Some(a) = app() { a.extensions_inbox(); } return LRESULT(0); }
        home::WM_HOME => { home::inbox(); return LRESULT(0); }
        lists::WM_LISTS => { lists::arrived(); return LRESULT(0); }
        update::WM_UPDATE => { update::inbox(); return LRESULT(0); }
        // a lone Alt would start Windows' invisible menu mode, which stalls the window until the next key; Alt+Space still opens the window menu
        WM_SYSCOMMAND if (w.0 & 0xFFF0) == SC_KEYMENU as usize && l.0 != ' ' as isize => return LRESULT(0),
        WM_NCCALCSIZE if w.0 != 0 => { // no system title bar: our bar takes its place
            // maximised windows stop at the taskbar, except in fullscreen
            if IsZoomed(h).as_bool() && !app().is_some_and(|a| a.full.borrow().is_some()) {
                let p = &mut *(l.0 as *mut NCCALCSIZE_PARAMS);
                let mut i = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
                if GetMonitorInfoW(MonitorFromWindow(h, MONITOR_DEFAULTTONEAREST), &mut i).as_bool() { p.rgrc[0] = i.rcWork; }
            }
            return LRESULT(0);
        }
        WM_NCHITTEST => {
            let mut r = RECT::default();
            let _ = GetWindowRect(h, &mut r);
            let (x, y) = ((l.0 & 0xffff) as i16 as i32, ((l.0 >> 16) & 0xffff) as i16 as i32);
            let e = EDGE * GetDpiForWindow(h) as i32 / 96 + 3;
            let (left, right, top, bottom) = (x < r.left + e, x >= r.right - e, y < r.top + e, y >= r.bottom - e);
            let hit = match (left, right, top, bottom) {
                (true, _, true, _) => HTTOPLEFT, (_, true, true, _) => HTTOPRIGHT, (true, _, _, true) => HTBOTTOMLEFT, (_, true, _, true) => HTBOTTOMRIGHT,
                (true, ..) => HTLEFT, (_, true, ..) => HTRIGHT, (_, _, true, _) => HTTOP, (.., true) => HTBOTTOM, _ => HTCLIENT,
            };
            return LRESULT(hit as isize);
        }
        WM_GETMINMAXINFO => { let i = &mut *(l.0 as *mut MINMAXINFO); let s = |v: i32| v * GetDpiForWindow(h).max(96) as i32 / 96; i.ptMinTrackSize = POINT { x: s(520), y: s(380) }; return LRESULT(0); }
        WM_SIZE => { if let Some(a) = app() { a.layout(); } return LRESULT(0); }
        // keys reach the window itself only when no web view has focus: still honour Esc and F11 there
        WM_KEYDOWN if w.0 == VK_ESCAPE.0 as usize || w.0 == VK_F11.0 as usize => { if let Some(a) = app() { if a.key(w.0 as u32) { return LRESULT(0); } } }
        WM_SETFOCUS => { if let Some(a) = app() { a.focus(); } return LRESULT(0); }
        WM_MOVE => { if let Some(a) = app() { let _ = a.ui_ctl.NotifyParentWindowPositionChanged(); if let Some(t) = a.current() { if let Some((_, c)) = &*t.view.borrow() { let _ = c.NotifyParentWindowPositionChanged(); } } } }
        WM_DPICHANGED => { let r = &*(l.0 as *const RECT); let _ = SetWindowPos(h, None, r.left, r.top, r.right - r.left, r.bottom - r.top, SWP_NOZORDER | SWP_NOACTIVATE); return LRESULT(0); }
        WM_DESTROY => {
            if let Some(a) = APP.with(|a| a.borrow_mut().take()) {
                a.save();
                for t in a.tabs.borrow().iter() { if let Some((_, c)) = t.view.borrow_mut().take() { let _ = c.Close(); } }
                let _ = a.ui_ctl.Close();
                PostQuitMessage(0);
            }
            return LRESULT(0);
        }
        _ => {}
    }
    DefWindowProcW(h, m, w, l)
}

unsafe extern "system" fn plain(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT { DefWindowProcW(h, m, w, l) }

/// Work area of the first non-primary monitor, or of the primary one.
fn target_screen() -> RECT {
    unsafe extern "system" fn cb(m: HMONITOR, _: HDC, _: *mut RECT, out: LPARAM) -> BOOL {
        let mut i = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
        if GetMonitorInfoW(m, &mut i).as_bool() {
            let o = &mut *(out.0 as *mut Option<(bool, RECT)>);
            let primary = i.dwFlags & 1 == 1;
            if o.is_none() || (!primary && o.as_ref().is_some_and(|p| p.0)) { *o = Some((primary, i.rcWork)); }
        }
        true.into()
    }
    let mut o: Option<(bool, RECT)> = None;
    unsafe { let _ = EnumDisplayMonitors(None, None, Some(cb), LPARAM(&mut o as *mut _ as isize)); }
    o.map(|x| x.1).unwrap_or(RECT { left: 0, top: 0, right: 1280, bottom: 800 })
}

fn main() -> Result<()> {
    let args: Vec<String> = std::env::args().collect();
    let opt = |k: &str| args.iter().position(|x| x == k).and_then(|i| args.get(i + 1)).cloned();
    let has = |k: &str| args.iter().any(|x| x == k);
    // a shipped copy keeps its interface and filter lists next to the program and your data in AppData;
    // a copy run from the project folder keeps everything in the project, as before
    let exe_dir = std::env::current_exe().ok().and_then(|p| p.parent().map(Path::to_path_buf)).unwrap_or_default();
    let shipped = exe_dir.join("ui").join("app.html").exists();
    let here: PathBuf = if shipped { exe_dir.clone() } else { PathBuf::from(env!("CARGO_MANIFEST_DIR")) };
    let lists = if shipped { here.join("lists") } else { here.join("../spike/lists") };
    let home = if shipped { std::env::var("LOCALAPPDATA").map(|d| PathBuf::from(d).join("Flanker")).unwrap_or_else(|_| here.clone()) } else { here.clone() };
    let profile = home.join(opt("--profile").unwrap_or("profile".into()));
    let _ = std::fs::create_dir_all(&profile);
    // pages and files named on the command line, not as part of a --flag
    let valued = ["--url", "--tabs", "--profile", "--glass", "--debug-port", "--chromium", "--sleep-test", "--download-dir"];
    let opens: Vec<String> = args.iter().enumerate().skip(1).filter(|(i, x)| !x.starts_with("--") && !valued.contains(&args[i - 1].as_str())).map(|(_, x)| address(x)).collect();
    let main_copy = (opt("--profile").is_none() && opt("--debug-port").is_none()) || has("--single-test");
    if main_copy {
        unsafe {
            let mut w = FindWindowExW(None, None, w!("Flanker"), None).ok();
            while let Some(h) = w { if !GetPropW(h, w!("FlankerMain")).is_invalid() { break; } w = FindWindowExW(None, Some(h), w!("Flanker"), None).ok(); }
            if let Some(h) = w {
                let text = opens.join("\n");
                let c = COPYDATASTRUCT { dwData: 0xF1A4, cbData: text.len() as u32, lpData: text.as_ptr() as _ };
                let _ = AllowSetForegroundWindow(ASFW_ANY);
                SendMessageW(h, WM_COPYDATA, None, Some(LPARAM(&c as *const _ as isize)));
                if opens.is_empty() { let _ = ShowWindow(h, SW_RESTORE); let _ = SetForegroundWindow(h); }
                return Ok(());
            }
        }
    }
    let mode = opt("--glass").or_else(|| std::fs::read_to_string(profile.join("glass.txt")).ok()).filter(|m| ["lens", "blur", "none"].contains(&m.as_str())).unwrap_or("lens".into());

    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok()?;
        let inst = GetModuleHandleW(None)?;
        let paint = CreateSolidBrush(COLORREF(if is_dark() { 0x0D0C0C } else { 0xF2EEEC }));
        RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(wndproc), lpszClassName: w!("Flanker"), hInstance: inst.into(), hCursor: LoadCursorW(None, IDC_ARROW)?, hIcon: LoadIconW(Some(inst.into()), PCWSTR(1 as _)).unwrap_or_default(), hbrBackground: paint, ..Default::default() });
        RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(plain), lpszClassName: w!("FlankerPage"), hInstance: inst.into(), hCursor: LoadCursorW(None, IDC_ARROW)?, ..Default::default() });
        // test copies can open out of sight, so they never land on the screen you are using
        let s = if has("--offscreen") { RECT { left: -6000, top: 0, right: -6000 + 1920, bottom: 1080 } } else { target_screen() };
        let (w, h) = if has("--offscreen") { (1920, 1080) } else { (1360.min(s.right - s.left - 60), 860.min(s.bottom - s.top - 60)) };
        let hwnd = CreateWindowExW(Default::default(), w!("Flanker"), w!("Flanker"), WS_OVERLAPPEDWINDOW | WS_CLIPCHILDREN, s.left + (s.right - s.left - w) / 2, s.top + (s.bottom - s.top - h) / 2, w, h, None, None, Some(inst.into()), None)?;
        // keep Windows' own shadow, rounded corners and snap behaviour on the borderless window
        let _ = DwmExtendFrameIntoClientArea(hwnd, &MARGINS { cxLeftWidth: 0, cxRightWidth: 0, cyTopHeight: 1, cyBottomHeight: 0 });
        let round = DWMWCP_ROUND;
        let _ = DwmSetWindowAttribute(hwnd, DWMWA_WINDOW_CORNER_PREFERENCE, &round as *const _ as _, size_of_val(&round) as u32);
        let _ = SetWindowPos(hwnd, None, 0, 0, 0, 0, SWP_FRAMECHANGED | SWP_NOMOVE | SWP_NOSIZE | SWP_NOZORDER);
        if main_copy { let _ = SetPropW(hwnd, w!("FlankerMain"), Some(HANDLE(1 as _))); }
        let _ = ShowWindow(hwnd, SW_SHOW);

        let opts = CoreWebView2EnvironmentOptions::default();
        let extra = [opt("--debug-port").map(|p| format!("--remote-debugging-port={p}")), has("--mute").then(|| "--autoplay-policy=no-user-gesture-required".into()), opt("--chromium")].into_iter().flatten().collect::<Vec<_>>().join(" ");
        if !extra.is_empty() { opts.set_additional_browser_arguments(extra); }
        opts.set_are_browser_extensions_enabled(true);
        let opts: ICoreWebView2EnvironmentOptions = opts.into();
        let (tx, rx) = mpsc::channel();
        let dir = HSTRING::from(profile.as_os_str());
        CreateCoreWebView2EnvironmentCompletedHandler::wait_for_async_operation(
            Box::new(move |h| CreateCoreWebView2EnvironmentWithOptions(PCWSTR::null(), &dir, &opts, &h).map_err(webview2_com::Error::WindowsError)),
            Box::new(move |e, v| { e?; let _ = tx.send(v); Ok(()) }),
        ).expect("WebView2");
        let env = rx.recv().unwrap().unwrap();
        let (tx, rx) = mpsc::channel();
        let e2 = env.clone();
        CreateCoreWebView2ControllerCompletedHandler::wait_for_async_operation(
            Box::new(move |h| e2.CreateCoreWebView2Controller(hwnd, &h).map_err(webview2_com::Error::WindowsError)),
            Box::new(move |e, v| { e?; let _ = tx.send(v); Ok(()) }),
        ).expect("interface");
        let ui_ctl = rx.recv().unwrap().unwrap();
        let ui = ui_ctl.CoreWebView2()?;
        let host = CreateWindowExW(Default::default(), w!("FlankerPage"), w!(""), WS_CHILD | WS_CLIPCHILDREN | WS_CLIPSIBLINGS, 0, 0, 10, 10, Some(hwnd), None, Some(inst.into()), None)?;

        let rules = std::fs::read_to_string(profile.join("sleep.json")).ok().and_then(|s| serde_json::from_str::<Value>(&s).ok()).map(|v| sleep::Rules { on: v["on"] != false, limit_mb: v["limit"].as_u64().unwrap_or(1000).clamp(300, 16000) as u32 }).unwrap_or_default();
        let a = Rc::new(App {
            hwnd, host, env, ui: ui.clone(), ui_ctl: ui_ctl.clone(), tabs: Default::default(), active: Cell::new(0), next: Cell::new(1), closed: Default::default(), only_page: Cell::new(false),
            pinned: Cell::new(has("--pin") || std::fs::read_to_string(profile.join("pinned.txt")).is_ok_and(|s| s == "1")), cut: Cell::new(0), dirty: Cell::new(false),
            sites: RefCell::new(std::fs::read_to_string(profile.join("sites.json")).ok().and_then(|s| serde_json::from_str(&s).ok()).unwrap_or_default()),
            blocker: block::Blocker::new(adspike::load_engine_with(&lists::start_dir(&profile, &lists), &lists), profile.join("blocking-off.txt")), profile, mode: RefCell::new(mode), mute: has("--mute"), test: opt("--debug-port").is_some(), timers: Default::default(), fast: has("--sleep-fast"), saving: Cell::new(false), full: RefCell::new(None), hole: Cell::new(None), downloads: Default::default(), history: Default::default(), asks: Default::default(), settings: Default::default(), lists_updating: Default::default(), lists_error: Default::default(), lists_home: lists.clone(), ui_dir: here.join("ui"), split: Cell::new(None), spaces: Default::default(), space: Default::default(), queue: Default::default(),
            rules: Cell::new(rules),
        });
        APP.with(|x| *x.borrow_mut() = Some(a.clone()));

        // Our own interface. Nothing else may ever load in this layer.
        let set = ui.Settings()?.cast::<ICoreWebView2Settings9>()?;
        set.SetIsNonClientRegionSupportEnabled(true)?;
        set.SetAreDefaultContextMenusEnabled(false)?;
        set.SetAreDevToolsEnabled(a.test)?;
        set.SetIsZoomControlEnabled(false)?;
        set.SetIsStatusBarEnabled(false)?;
        // files dropped on the bar, sidebar or start page arrive as a navigation of our own layer, turned into a new tab below
        if let Ok(c) = ui_ctl.cast::<ICoreWebView2Controller4>() { let _ = c.SetAllowExternalDrop(true); }
        ui.cast::<ICoreWebView2_3>()?.SetVirtualHostNameToFolderMapping(w!("flanker.example"), &HSTRING::from(here.join("ui").as_os_str()), COREWEBVIEW2_HOST_RESOURCE_ACCESS_KIND_DENY_CORS)?;
        // Home's photos, kept in the profile
        let _ = std::fs::create_dir_all(home::folder(&a.profile));
        ui.cast::<ICoreWebView2_3>()?.SetVirtualHostNameToFolderMapping(&HSTRING::from(home::HOST), &HSTRING::from(home::folder(&a.profile).as_os_str()), COREWEBVIEW2_HOST_RESOURCE_ACCESS_KIND_DENY_CORS)?;
        let mut k = 0;
        // our own layer asks for one thing only: your location, for Home's weather; everything else is refused
        ui.add_PermissionRequested(&PermissionRequestedEventHandler::create(Box::new(|_, e| {
            if let Some(e) = e { let mut k = COREWEBVIEW2_PERMISSION_KIND::default(); e.PermissionKind(&mut k)?; e.SetState(if k == COREWEBVIEW2_PERMISSION_KIND_GEOLOCATION { COREWEBVIEW2_PERMISSION_STATE_ALLOW } else { COREWEBVIEW2_PERMISSION_STATE_DENY })?; }
            Ok(())
        })), &mut k)?;
        ui.add_NavigationStarting(&NavigationStartingEventHandler::create(Box::new(|_, e| {
            let Some(e) = e else { return Ok(()) };
            let u = take(|p| e.Uri(p));
            if u == HOME { return Ok(()); }
            e.SetCancel(true)?;
            // only a dropped file of a kind browsers show; our own layer never goes anywhere else
            if let Some(a) = app() { if u.starts_with("file:///") && viewable(Path::new(u.split(['?', '#']).next().unwrap_or(""))) { a.later(0, move || if let Some(a) = app() { a.open(Some(&u), true); }); } }
            Ok(())
        })), &mut k)?;
        ui.add_NewWindowRequested(&NewWindowRequestedEventHandler::create(Box::new(|_, e| { if let Some(e) = e { e.SetHandled(true)?; } Ok(()) })), &mut k)?;
        ui.add_WebMessageReceived(&WebMessageReceivedEventHandler::create(Box::new(|_, e| {
            if let (Some(a), Some(e)) = (app(), e) { if take(|p| e.Source(p)) == HOME { a.from_ui(&take(|p| e.TryGetWebMessageAsString(p))); } }
            Ok(())
        })), &mut k)?;
        keys(&ui_ctl)?;

        // your settings and Spaces first: restoring tabs needs them
        a.load_settings();
        a.load_spaces();
        if let Some(u) = opt("--sleep-test") { a.sleep_test(u, here.join("logs/sleep-test.txt")); } else {
        match (opt("--tabs"), opt("--url")) {
            (Some(l), _) => for (i, u) in l.split(',').enumerate() { let first = a.open_at(Some(u), i == 0, true); if i == 0 { a.active.set(first.id); } },
            (_, Some(u)) => { a.open(Some(&u), true); }
            _ => { if !a.restore() && opens.is_empty() { a.open(None, true); } }
        }
        for u in &opens { a.open(Some(u), true); }
        }
        a.downloads.plain.set(has("--plain-downloads"));
        if let Some(d) = opt("--download-dir") { *a.downloads.dir.borrow_mut() = Some(PathBuf::from(d)); }
        a.load_downloads();
        a.load_history();
        // fresh filter lists a couple of minutes after start, when they are a few days old
        a.later(120_000, || if let Some(a) = app() { a.update_lists(false); });
        // a look for a new Flanker a minute and a half in, then every six hours while it stays open
        fn every(a: &App) { a.check_update(false); a.later(6 * 3_600_000, || if let Some(a) = app() { every(&a); }); }
        a.later(90_000, || if let Some(a) = app() { every(&a); });
        a.tick();
        a.layout();
        ui.Navigate(&HSTRING::from(HOME))?;

        let mut msg = MSG::default();
        while GetMessageW(&mut msg, None, 0, 0).as_bool() { let _ = TranslateMessage(&msg); DispatchMessageW(&msg); }
        if let Some(a) = APP.with(|x| x.borrow_mut().take()) { a.save(); drop(a); }
    }
    Ok(())
}

fn is_dark() -> bool {
    std::process::Command::new("reg").args(["query", r"HKCU\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize", "/v", "AppsUseLightTheme"]).output().is_ok_and(|o| String::from_utf8_lossy(&o.stdout).contains("0x0"))
}

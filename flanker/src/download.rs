//! Downloads. A big file from a server that hands out pieces comes down over several connections at once,
//! each written straight into its place in the file. Anything else is WebView2's own download, the same
//! one Chrome uses. Both appear in one list.
use crate::{app, take, App};
use serde_json::{json, Value};
use std::{
    cell::{Cell, RefCell},
    collections::{HashMap, VecDeque},
    fs::{File, OpenOptions},
    io::Read,
    os::windows::fs::FileExt,
    path::{Path, PathBuf},
    sync::{atomic::{AtomicBool, AtomicU64, AtomicUsize, Ordering::Relaxed}, Arc, Mutex},
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};
use webview2_com::{Microsoft::Web::WebView2::Win32::*, *};
use windows::{
    core::*,
    Win32::{Foundation::*, System::Com::*, UI::{Shell::*, WindowsAndMessaging::*}},
};

type Result<T> = windows::core::Result<T>;

pub const WM_DL: u32 = WM_APP + 2;
/// Below this, opening extra connections costs more than it saves (measured: 10 MB from a fast server was 1 s slower split).
const MIN_SPLIT: i64 = 20 << 20;
/// Connections per file. More than this mostly annoys servers.
const CONNS: usize = 8;

/// A request made the way the tab would make it: same cookies, browser name and referring page.
#[derive(Clone)]
struct Req { url: String, cookie: String, ua: String, referer: String }

/// The part of a split download that worker threads share.
pub struct Job {
    req: Req,
    size: u64,
    /// ETag or Last-Modified: a piece from a changed file is refused instead of being mixed in.
    check: Option<String>,
    file: File,
    todo: Mutex<VecDeque<(u64, u64, u32)>>,
    got: AtomicU64,
    stop: AtomicBool,
    running: AtomicUsize,
    error: Mutex<String>,
    agent: ureq::Agent,
}

enum Kind { Native(ICoreWebView2DownloadOperation), Split(Arc<Job>), Past }

pub struct Dl {
    id: u32,
    url: String,
    referer: String,
    path: PathBuf,
    kind: Kind,
    state: &'static str,
    total: u64,
    got: u64,
    when: u64,
    speed: f64,
    last: (Instant, u64),
    error: String,
}

struct Waiting { e: ICoreWebView2DownloadStartingEventArgs, hold: ICoreWebView2Deferral, op: ICoreWebView2DownloadOperation, req: Req, path: PathBuf, total: u64 }

enum Msg { Probe(u32, std::result::Result<Option<String>, String>), Ended(u32) }
static INBOX: Mutex<Vec<Msg>> = Mutex::new(Vec::new());

#[derive(Default)]
pub struct Downloads {
    list: RefCell<Vec<Dl>>,
    waiting: RefCell<HashMap<u32, Waiting>>,
    next: Cell<u32>,
    ticking: Cell<bool>,
    /// Test switch: every download goes through WebView2, like Chrome.
    pub plain: Cell<bool>,
    /// Test switch: save here instead of the Downloads folder.
    pub dir: RefCell<Option<PathBuf>>,
}

fn post(hwnd: isize, m: Msg) {
    INBOX.lock().unwrap().push(m);
    unsafe { let _ = PostMessageW(Some(HWND(hwnd as _)), WM_DL, WPARAM(0), LPARAM(0)); }
}
fn now() -> u64 { SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0) }
fn name(p: &Path) -> String { p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default() }

impl App {
    /// A page started a download.
    pub fn download_starting(&self, v: &ICoreWebView2, referer: String, e: ICoreWebView2DownloadStartingEventArgs) -> Result<()> {
        unsafe {
            e.SetHandled(true)?; // our list instead of Edge's pop-up
            let op = e.DownloadOperation()?;
            let url = take(|p| op.Uri(p));
            crate::note(&format!("download starting {url}"));
            let mut total = 0i64;
            op.TotalBytesToReceive(&mut total)?;
            let mut path = PathBuf::from(take(|p| e.ResultFilePath(p)));
            let d = &self.downloads;
            if let Some(dir) = &*d.dir.borrow() { path = dir.join(name(&path)); e.SetResultFilePath(&HSTRING::from(path.as_os_str()))?; }
            let id = d.next.replace(d.next.get() + 1);
            let web = url.starts_with("https://") || url.starts_with("http://");
            if d.plain.get() || !web || total < MIN_SPLIT { self.track_native(id, op, path, url, referer); return Ok(()); }
            // Hold WebView2's download while we ask the server whether it hands out pieces. Once cancelled it cannot be taken back.
            let hold = e.GetDeferral()?;
            let ua = v.Settings().and_then(|s| s.cast::<ICoreWebView2Settings2>()).map(|s| take(|p| s.UserAgent(p))).unwrap_or_default();
            let req = Req { url: url.clone(), cookie: String::new(), ua, referer };
            d.waiting.borrow_mut().insert(id, Waiting { e, hold, op, req, path, total: total as u64 });
            self.tell_downloads();
            let hwnd = self.hwnd.0 as isize;
            let cm = v.cast::<ICoreWebView2_2>()?.CookieManager()?;
            cm.GetCookies(&HSTRING::from(&url), &GetCookiesCompletedHandler::create(Box::new(move |_, list| {
                let cookie = list.map(|l| cookies(&l)).unwrap_or_default();
                let Some(a) = app() else { return Ok(()) };
                let mut w = a.downloads.waiting.borrow_mut();
                let Some(w) = w.get_mut(&id) else { return Ok(()) };
                w.req.cookie = cookie;
                let (req, size) = (w.req.clone(), w.total);
                std::thread::spawn(move || post(hwnd, Msg::Probe(id, probe(&req, size))));
                Ok(())
            })))?;
            Ok(())
        }
    }

    fn track_native(&self, id: u32, op: ICoreWebView2DownloadOperation, path: PathBuf, url: String, referer: String) {
        unsafe {
            let mut k = 0;
            let _ = op.add_StateChanged(&StateChangedEventHandler::create(Box::new(move |_, _| { if let Some(a) = app() { a.tell_downloads(); a.save_downloads(); } Ok(()) })), &mut k);
        }
        self.downloads.list.borrow_mut().push(Dl { id, url, referer, path, kind: Kind::Native(op), state: "going", total: 0, got: 0, when: now(), speed: 0.0, last: (Instant::now(), 0), error: String::new() });
        self.tick_downloads();
    }

    /// Something arrived from a worker thread.
    pub fn downloads_inbox(&self) {
        let msgs = std::mem::take(&mut *INBOX.lock().unwrap());
        for m in msgs {
            match m {
                Msg::Probe(id, r) => {
                    let Some(w) = self.downloads.waiting.borrow_mut().remove(&id) else { continue };
                    let split = r.ok().and_then(|check| self.start_split(id, &w, check).ok());
                    unsafe {
                        if split.is_some() { let _ = w.e.SetCancel(true); }
                        let _ = w.hold.Complete();
                    }
                    if split.is_none() { self.track_native(id, w.op, w.path, w.req.url, w.req.referer); }
                }
                Msg::Ended(id) => self.split_ended(id),
            }
        }
        self.tell_downloads();
    }

    fn start_split(&self, id: u32, w: &Waiting, check: Option<String>) -> std::io::Result<()> {
        let part = part_of(&w.path);
        let file = OpenOptions::new().read(true).write(true).create(true).truncate(true).open(&part)?;
        file.set_len(w.total)?;
        let size = w.total;
        // pieces small enough that the last few seconds still use every connection
        let chunk = (size / (CONNS as u64 * 6)).clamp(1 << 20, 16 << 20);
        let todo = (0..size).step_by(chunk as usize).map(|s| (s, (s + chunk).min(size) - 1, 0)).collect();
        let job = Arc::new(Job { req: w.req.clone(), size, check, file, todo: Mutex::new(todo), got: AtomicU64::new(0), stop: AtomicBool::new(false), running: AtomicUsize::new(0), error: Mutex::new(String::new()), agent: agent(&w.req.ua) });
        run(&job, id, self.hwnd.0 as isize);
        self.downloads.list.borrow_mut().push(Dl { id, url: w.req.url.clone(), referer: w.req.referer.clone(), path: w.path.clone(), kind: Kind::Split(job), state: "going", total: size, got: 0, when: now(), speed: 0.0, last: (Instant::now(), 0), error: String::new() });
        self.tick_downloads();
        Ok(())
    }

    /// Every worker of a split download has stopped: finished, paused, cancelled or failed.
    fn split_ended(&self, id: u32) {
        let mut l = self.downloads.list.borrow_mut();
        let Some(d) = l.iter_mut().find(|d| d.id == id) else { return };
        let Kind::Split(job) = &d.kind else { return };
        let job = job.clone();
        d.got = job.got.load(Relaxed);
        let part = part_of(&d.path);
        match d.state {
            "cancelled" => { drop(job); d.kind = Kind::Past; let _ = std::fs::remove_file(&part); }
            "paused" => {}
            _ => {
                let error = job.error.lock().unwrap().clone();
                let complete = job.todo.lock().unwrap().is_empty() && d.got == job.size;
                if !error.is_empty() || !complete { d.state = "failed"; d.error = if error.is_empty() { "Stopped early".into() } else { error }; }
                else {
                    drop(job);
                    d.kind = Kind::Past; // closes the file
                    let ok = std::fs::metadata(&part).map(|m| m.len() == d.total).unwrap_or(false);
                    let target = free_name(&d.path);
                    if ok && std::fs::rename(&part, &target).is_ok() {
                        d.path = target;
                        d.state = "done";
                        mark(&d.path, &d.url, &d.referer);
                    } else { d.state = "failed"; d.error = "Could not save the file".into(); }
                }
            }
        }
        drop(l);
        self.save_downloads();
    }

    /// A button in the downloads list: `act:id`.
    pub fn download_command(&self, value: &str) {
        let (act, id) = value.split_once(':').unwrap_or((value, ""));
        let id: u32 = id.parse().unwrap_or(u32::MAX);
        let hwnd = self.hwnd.0 as isize;
        let mut l = self.downloads.list.borrow_mut();
        if act == "clear" { l.retain(|d| d.state == "going" || d.state == "paused"); drop(l); self.save_downloads(); self.tell_downloads(); return; }
        let Some(i) = l.iter().position(|d| d.id == id) else { return };
        if act == "remove" { if l[i].state != "going" { l.remove(i); } drop(l); self.save_downloads(); self.tell_downloads(); return; }
        let d = &mut l[i];
        unsafe {
            match (act, &d.kind) {
                ("pause", Kind::Split(j)) if d.state == "going" => { d.state = "paused"; j.stop.store(true, Relaxed); }
                ("pause", Kind::Native(op)) => { let _ = op.Pause(); }
                ("resume", Kind::Split(j)) if d.state != "going" && d.state != "done" => { d.state = "going"; d.error.clear(); j.error.lock().unwrap().clear(); j.stop.store(false, Relaxed); if j.running.load(Relaxed) == 0 { run(j, id, hwnd); } }
                ("resume", Kind::Native(op)) => { let _ = op.Resume(); }
                ("cancel", Kind::Split(j)) => { let idle = j.running.load(Relaxed) == 0; d.state = "cancelled"; j.stop.store(true, Relaxed); if idle { d.kind = Kind::Past; let _ = std::fs::remove_file(part_of(&d.path)); } }
                ("cancel", Kind::Native(op)) => { let _ = op.Cancel(); }
                // pages, PDFs and pictures open in a tab, like Chrome; everything else in its own app
                ("open", _) if crate::viewable(&d.path) => { let u = crate::file_url(&d.path); drop(l); self.open(Some(&u), true); return; }
                ("open", _) => { let _ = ShellExecuteW(None, w!("open"), &HSTRING::from(d.path.as_os_str()), None, None, SW_SHOWNORMAL); }
                ("show", _) => { let _ = ShellExecuteW(None, w!("open"), w!("explorer.exe"), &HSTRING::from(format!("/select,\"{}\"", d.path.display())), None, SW_SHOWNORMAL); }
                _ => {}
            }
        }
        drop(l);
        self.save_downloads();
        self.tick_downloads();
    }

    /// While anything is moving, the list updates a few times a second.
    fn tick_downloads(&self) {
        if self.downloads.ticking.replace(true) { return; }
        self.later(0, || if let Some(a) = app() { a.downloads.ticking.set(false); a.tell_downloads(); if a.downloads_moving() { a.downloads.ticking.set(true); a.later(330, || if let Some(a) = app() { a.downloads.ticking.set(false); a.tick_downloads(); }); } });
    }
    fn downloads_moving(&self) -> bool { self.downloads.list.borrow().iter().any(|d| d.state == "going") || !self.downloads.waiting.borrow().is_empty() }

    pub fn tell_downloads(&self) {
        let mut l = self.downloads.list.borrow_mut();
        let mut out = vec![];
        for d in l.iter_mut() {
            unsafe {
                match &d.kind {
                    Kind::Split(j) => { d.got = j.got.load(Relaxed); }
                    Kind::Native(op) => {
                        let (mut got, mut total, mut st, mut why) = (0i64, 0i64, COREWEBVIEW2_DOWNLOAD_STATE::default(), COREWEBVIEW2_DOWNLOAD_INTERRUPT_REASON::default());
                        let _ = op.BytesReceived(&mut got);
                        let _ = op.TotalBytesToReceive(&mut total);
                        let _ = op.State(&mut st);
                        d.got = got.max(0) as u64;
                        d.total = total.max(0) as u64;
                        if st == COREWEBVIEW2_DOWNLOAD_STATE_COMPLETED { d.state = "done"; let p = take(|p| op.ResultFilePath(p)); if !p.is_empty() { d.path = p.into(); } }
                        else if st == COREWEBVIEW2_DOWNLOAD_STATE_INTERRUPTED {
                            let _ = op.InterruptReason(&mut why);
                            d.state = if why == COREWEBVIEW2_DOWNLOAD_INTERRUPT_REASON_USER_PAUSED { "paused" } else if why == COREWEBVIEW2_DOWNLOAD_INTERRUPT_REASON_USER_CANCELED { "cancelled" } else { "failed" };
                            if d.state == "failed" { d.error = format!("Stopped ({})", why.0); }
                        } else { d.state = "going"; }
                    }
                    Kind::Past => {}
                }
            }
            // speed, smoothed so the number is readable
            let (t, g) = d.last;
            let dt = t.elapsed().as_secs_f64();
            if dt >= 0.25 {
                let now = d.got.saturating_sub(g) as f64 / dt;
                d.speed = if d.state == "going" { if d.speed == 0.0 { now } else { d.speed * 0.6 + now * 0.4 } } else { 0.0 };
                d.last = (Instant::now(), d.got);
            }
            if matches!(d.state, "done" | "cancelled") { if let Kind::Native(_) = d.kind { d.kind = Kind::Past; } }
            let conns = if let Kind::Split(j) = &d.kind { j.running.load(Relaxed) } else if d.state == "going" { 1 } else { 0 };
            out.push(json!({ "id": d.id, "name": name(&d.path), "got": d.got, "total": d.total, "speed": d.speed as u64, "state": d.state, "conns": conns, "error": d.error, "when": d.when, "gone": d.state == "done" && !d.path.exists() }));
        }
        drop(l);
        for id in self.downloads.waiting.borrow().keys() { out.push(json!({ "id": id, "name": "", "got": 0, "total": 0, "speed": 0, "state": "starting", "conns": 0 })); }
        self.tell(json!({ "downloads": out }));
    }

    pub fn save_downloads(&self) {
        let l: Vec<Value> = self.downloads.list.borrow().iter().filter(|d| d.state == "done").map(|d| json!({ "path": d.path, "url": d.url, "size": d.total.max(d.got), "when": d.when })).collect();
        let f = self.profile.join("downloads.json");
        let _ = std::fs::write(f.with_extension("tmp"), Value::from(l).to_string()).and_then(|_| std::fs::rename(f.with_extension("tmp"), &f));
    }
    pub fn load_downloads(&self) {
        let Ok(s) = std::fs::read_to_string(self.profile.join("downloads.json")) else { return };
        let v: Value = serde_json::from_str(&s).unwrap_or_default();
        let d = &self.downloads;
        for x in v.as_array().into_iter().flatten().take(200) {
            let id = d.next.replace(d.next.get() + 1);
            let size = x["size"].as_u64().unwrap_or(0);
            d.list.borrow_mut().push(Dl { id, url: x["url"].as_str().unwrap_or("").into(), referer: String::new(), path: x["path"].as_str().unwrap_or("").into(), kind: Kind::Past, state: "done", total: size, got: size, when: x["when"].as_u64().unwrap_or(0), speed: 0.0, last: (Instant::now(), size), error: String::new() });
        }
    }
}

fn part_of(p: &Path) -> PathBuf { let mut s = p.as_os_str().to_owned(); s.push(".flanker"); s.into() }
/// `name.zip`, else `name (1).zip`, `name (2).zip` …
fn free_name(p: &Path) -> PathBuf {
    if !p.exists() { return p.into(); }
    let (stem, ext) = (p.file_stem().unwrap_or_default().to_string_lossy(), p.extension().map(|e| format!(".{}", e.to_string_lossy())).unwrap_or_default());
    (1..).map(|n| p.with_file_name(format!("{stem} ({n}){ext}"))).find(|q| !q.exists()).unwrap()
}

fn cookies(l: &ICoreWebView2CookieList) -> String {
    let mut out = vec![];
    unsafe {
        let mut n = 0u32;
        let _ = l.Count(&mut n);
        for i in 0..n { if let Ok(c) = l.GetValueAtIndex(i) { out.push(format!("{}={}", take(|p| c.Name(p)), take(|p| c.Value(p)))); } }
    }
    out.join("; ")
}

fn agent(ua: &str) -> ureq::Agent {
    ureq::Agent::config_builder()
        .http_status_as_error(false)
        .timeout_connect(Some(Duration::from_secs(10)))
        .timeout_recv_response(Some(Duration::from_secs(15)))
        .timeout_per_read(Some(Duration::from_secs(20)))
        .max_idle_connections_per_host(CONNS * 2)
        .user_agent(if ua.is_empty() { "Mozilla/5.0" } else { ua })
        .build()
        .into()
}

fn get(ag: &ureq::Agent, r: &Req, from: u64, to: u64, check: Option<&str>) -> std::result::Result<ureq::http::Response<ureq::Body>, ureq::Error> {
    let mut q = ag.get(&r.url).header("Range", format!("bytes={from}-{to}")).header("Accept-Encoding", "identity");
    if !r.cookie.is_empty() { q = q.header("Cookie", &r.cookie); }
    if r.referer.starts_with("http") { q = q.header("Referer", &r.referer); }
    if let Some(c) = check { q = q.header("If-Range", c); }
    q.call()
}
fn header<'a>(r: &'a ureq::http::Response<ureq::Body>, k: &str) -> &'a str { r.headers().get(k).and_then(|v| v.to_str().ok()).unwrap_or("") }

/// Does the server hand out pieces of exactly this file? Returns what identifies this version of it.
fn probe(r: &Req, size: u64) -> std::result::Result<Option<String>, String> {
    let ag = agent(&r.ua);
    let res = get(&ag, r, 0, 0, None).map_err(|e| e.to_string())?;
    if res.status().as_u16() != 206 { return Err(format!("no pieces ({})", res.status())); }
    if header(&res, "content-range") != format!("bytes 0-0/{size}") { return Err("different size".into()); }
    if !matches!(header(&res, "content-encoding"), "" | "identity") { return Err("compressed".into()); }
    let etag = header(&res, "etag");
    let check = if !etag.is_empty() && !etag.starts_with("W/") { Some(etag.to_string()) } else { Some(header(&res, "last-modified").to_string()).filter(|s| !s.is_empty()) };
    Ok(check)
}

fn run(job: &Arc<Job>, id: u32, hwnd: isize) {
    let n = CONNS.min(job.todo.lock().unwrap().len()).max(1);
    job.running.store(n, Relaxed);
    for _ in 0..n { let j = job.clone(); std::thread::spawn(move || worker(j, id, hwnd)); }
}

fn worker(job: Arc<Job>, id: u32, hwnd: isize) {
    let mut buf = vec![0u8; 256 << 10];
    loop {
        if job.stop.load(Relaxed) { break; }
        let Some((from, to, tries)) = job.todo.lock().unwrap().pop_front() else { break };
        if let Err((at, why, fatal)) = piece(&job, from, to, &mut buf) {
            let tries = if at > from { 0 } else { tries + 1 }; // any progress resets the count
            if job.stop.load(Relaxed) { job.todo.lock().unwrap().push_front((at, to, tries)); break; }
            if fatal || tries > 6 { *job.error.lock().unwrap() = why; job.todo.lock().unwrap().push_front((at, to, 0)); job.stop.store(true, Relaxed); break; }
            job.todo.lock().unwrap().push_back((at, to, tries));
            // a busy server gets fewer connections from us: this one steps back while at least two others carry on
            if why == "Server busy" {
                let mut r = job.running.load(Relaxed);
                while r > 2 { match job.running.compare_exchange(r, r - 1, Relaxed, Relaxed) { Ok(_) => return, Err(now) => r = now } }
            }
            std::thread::sleep(Duration::from_millis((250u64 << tries.min(5)).min(4000)));
        }
    }
    if job.running.fetch_sub(1, Relaxed) == 1 { post(hwnd, Msg::Ended(id)); }
}

/// Fetch bytes `from..=to` into place. On failure, says how far it got.
fn piece(job: &Job, from: u64, to: u64, buf: &mut [u8]) -> std::result::Result<(), (u64, String, bool)> {
    let res = get(&job.agent, &job.req, from, to, job.check.as_deref()).map_err(|e| (from, e.to_string(), false))?;
    match res.status().as_u16() {
        206 => {}
        429 | 503 => return Err((from, "Server busy".into(), false)),
        200 => return Err((from, "The file changed on the server".into(), true)),
        401 | 403 => return Err((from, "The server stopped allowing this download".into(), true)),
        404 | 410 => return Err((from, "The file is no longer on the server".into(), true)),
        s => return Err((from, format!("Server error {s}"), false)),
    }
    if header(&res, "content-range") != format!("bytes {from}-{to}/{}", job.size) { return Err((from, "The server sent the wrong part".into(), true)); }
    let mut r = res.into_body().into_reader();
    let mut at = from;
    while at <= to {
        if job.stop.load(Relaxed) { return Err((at, "Paused".into(), false)); }
        let n = r.read(buf).map_err(|e| (at, e.to_string(), false))?;
        if n == 0 { return Err((at, "Connection dropped".into(), false)); }
        let mut b = &buf[..n.min((to + 1 - at) as usize)];
        while !b.is_empty() {
            let w = job.file.seek_write(b, at).map_err(|e| (at, format!("Could not write the file: {e}"), true))?;
            at += w as u64;
            job.got.fetch_add(w as u64, Relaxed);
            b = &b[w..];
        }
    }
    Ok(())
}

/// The same "came from the internet" mark other browsers give, so Windows checks the file before it runs.
fn mark(path: &Path, url: &str, referer: &str) {
    unsafe {
        let done = (|| -> Result<()> {
            let ae: IAttachmentExecute = CoCreateInstance(&AttachmentServices, None, CLSCTX_INPROC_SERVER)?;
            ae.SetClientGuid(&GUID::from_u128(0x6f1a2b9c_4d3e_4c8a_9b7f_f1a2c3d4e5f6))?;
            ae.SetLocalPath(&HSTRING::from(path.as_os_str()))?;
            ae.SetSource(&HSTRING::from(url))?;
            if referer.starts_with("http") { ae.SetReferrer(&HSTRING::from(referer))?; }
            ae.Save()
        })();
        if done.is_err() {
            let mut s = path.as_os_str().to_owned();
            s.push(":Zone.Identifier");
            let _ = std::fs::write(PathBuf::from(s), format!("[ZoneTransfer]\r\nZoneId=3\r\nHostUrl={url}\r\n"));
        }
    }
}

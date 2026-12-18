//! Ad and tracker blocking with every site's own rules: Brave's engine, uBlock Origin's scriptlets.
use crate::{app, take, Tab};
use adblock::{request::Request, Engine};
use base64::Engine as _;
use std::{cell::RefCell, collections::{HashMap, HashSet}, path::PathBuf, rc::Rc};
use webview2_com::{Microsoft::Web::WebView2::Win32::*, *};
use windows::{core::{w, Interface, Result, HSTRING}, Win32::UI::Shell::SHCreateMemStream};

pub struct Blocker {
    pub(crate) engine: RefCell<Engine>,
    /// Blocking switched off everywhere in Settings.
    all_off: std::cell::Cell<bool>,
    /// Sites where the user switched blocking off.
    off: RefCell<HashSet<String>>,
    file: PathBuf,
}

/// "https://www.youtube.com/watch" -> "youtube.com"
pub fn site(url: &str) -> String {
    full_host(url).trim_start_matches("www.").to_string()
}
fn full_host(url: &str) -> String {
    let rest = url.strip_prefix("https://").or_else(|| url.strip_prefix("http://")).unwrap_or("");
    rest.split(['/', '?', '#']).next().unwrap_or("").rsplit('@').next().unwrap_or("").split(':').next().unwrap_or("").to_ascii_lowercase()
}

impl Blocker {
    pub fn new(engine: Engine, file: PathBuf) -> Self {
        let off = std::fs::read_to_string(&file).unwrap_or_default().lines().filter(|l| !l.is_empty()).map(String::from).collect();
        Self { engine: RefCell::new(engine), all_off: Default::default(), off: RefCell::new(off), file }
    }
    pub fn is_off(&self, url: &str) -> bool { self.all_off.get() || self.off.borrow().contains(&site(url)) }
    pub fn set_all(&self, on: bool) { self.all_off.set(!on); }
    pub fn off_sites(&self) -> Vec<String> { let mut v: Vec<String> = self.off.borrow().iter().cloned().collect(); v.sort(); v }
    /// Blocking on (`off` false) or off for one site.
    pub fn set_site(&self, s: &str, off: bool) { { let mut o = self.off.borrow_mut(); if off { o.insert(s.to_string()); } else { o.remove(s); } } let _ = std::fs::write(&self.file, self.off.borrow().iter().cloned().collect::<Vec<_>>().join("\n")); }
    pub fn toggle(&self, url: &str) {
        let s = site(url);
        if s.is_empty() { return; }
        let mut off = self.off.borrow_mut();
        if !off.remove(&s) { off.insert(s); }
        let _ = std::fs::write(&self.file, off.iter().cloned().collect::<Vec<_>>().join("\n"));
    }

    /// The site's own scriptlets, wrapped so they only run on exactly that host.
    fn script(&self, url: &str) -> Option<String> {
        let r = self.engine.borrow().url_cosmetic_resources(url);
        if r.injected_script.is_empty() { return None; }
        Some(format!(
            "(function(){{if(location.hostname!=={h})return;\n\
             const scriptletGlobals=(()=>{{const f=['has','get','set'];return new Proxy(new Map(),{{get(t,p){{return f.includes(p)?Map.prototype[p].bind(t):t.get(p)}},set(t,p,v){{if(!f.includes(p))t.set(p,v);return true}}}})}})();\n\
             let deAmpEnabled=false;\n{s}\n}})();",
            h = serde_json::Value::from(full_host(url)), s = r.injected_script
        ))
    }

    /// Elements to hide on `url`, what must never be hidden, and whether generic rules apply.
    pub fn hide(&self, url: &str) -> (Vec<String>, HashSet<String>, bool) {
        let r = self.engine.borrow().url_cosmetic_resources(url);
        (r.hide_selectors.into_iter().collect(), r.exceptions, !r.generichide)
    }
    pub fn hide_for(&self, classes: &[String], ids: &[String], keep: &HashSet<String>) -> Vec<String> {
        self.engine.borrow().hidden_class_id_selectors(classes, ids, keep)
    }
}

/// What a tab must remember while a page is open.
#[derive(Default)]
pub struct Page {
    /// Hosts whose own scriptlets this tab already has, with the id needed to remove them.
    pub(crate) scripts: RefCell<HashMap<String, String>>,
    /// Per frame: selectors that must not be hidden. Absent when generic rules are off for that frame.
    pub keep: RefCell<HashMap<i64, HashSet<String>>>,
}

/// Give the tab a host's own scriptlets, then run `then`. Returns false, without calling `then`, when nothing is missing.
fn load_rules(wv: &ICoreWebView2, tab: &Rc<Tab>, url: &str, then: impl FnOnce() + 'static) -> bool {
    let (Some(a), host, id) = (app(), full_host(url), tab.id) else { return false };
    if a.blocker.is_off(url) || tab.page.scripts.borrow().contains_key(&host) { return false; }
    let Some(script) = a.blocker.script(url) else { return false };
    tab.page.scripts.borrow_mut().insert(host.clone(), String::new());
    unsafe {
        wv.AddScriptToExecuteOnDocumentCreated(&HSTRING::from(script), &AddScriptToExecuteOnDocumentCreatedCompletedHandler::create(Box::new(move |_, s| {
            if let Some(t) = app().and_then(|a| a.tab(id)) { t.page.scripts.borrow_mut().insert(host, s); }
            then();
            Ok(())
        }))).is_ok()
    }
}
/// Forget a host's scriptlets, for when the user switches blocking off there.
pub fn drop_rules(wv: &ICoreWebView2, tab: &Tab, url: &str) {
    if let Some(s) = tab.page.scripts.borrow_mut().remove(&full_host(url)) { if !s.is_empty() { unsafe { let _ = wv.RemoveScriptToExecuteOnDocumentCreated(&HSTRING::from(s)); } } }
}
/// A tab is about to open `e`. Scriptlets must be in place before the site's first script, and Chromium may already have
/// prepared the new page's process, so adding them now would be a race. Stop, add them while nothing is moving, start again.
pub fn before_navigation(wv: &ICoreWebView2, tab: &Rc<Tab>, e: &ICoreWebView2NavigationStartingEventArgs) -> Result<()> {
    let url = take(|p| unsafe { e.Uri(p) });
    if !url.starts_with("http") { return Ok(()); }
    let mut form = windows::core::BOOL::default();
    unsafe { e.RequestHeaders()?.Contains(w!("Content-Type"), &mut form)?; }
    tab.posted.set(form.as_bool());
    if form.as_bool() { load_rules(wv, tab, &url, || {}); return Ok(()); } // a submitted form cannot be sent twice
    let (v, u, id) = (wv.clone(), url.clone(), tab.id);
    crate::note(&format!("navigation starting {url}"));
    // a replacing navigation (Back into history from before a sleep) must replace again after the pause, not add an entry
    let replace = tab.replacing.get();
    if load_rules(wv, tab, &url, move || unsafe { if app().and_then(|a| a.tab(id)).is_some() { if replace { let _ = v.ExecuteScript(&HSTRING::from(format!("location.replace({})", serde_json::json!(u))), None); } else { let _ = v.Navigate(&HSTRING::from(u)); } } }) {
        tab.restarting.set(true);
        crate::note("held until rules load");
        unsafe { e.SetCancel(true)?; }
    }
    Ok(())
}

pub fn install(env: &ICoreWebView2Environment, wv: &ICoreWebView2, tab: &Rc<Tab>) -> Result<()> {
    let (env, id) = (env.clone(), tab.id);
    let handler = WebResourceRequestedEventHandler::create(Box::new(move |sender, args| unsafe {
        let (Some(wv), Some(args), Some(a)) = (sender, args, app()) else { return Ok(()) };
        let Some(tab) = a.tab(id) else { return Ok(()) };
        let req = args.Request()?;
        let url = take(|p| req.Uri(p));
        if !url.starts_with("http") { return Ok(()); }
        let dest = take(|p| req.Headers()?.GetHeader(w!("Sec-Fetch-Dest"), p));
        let mut ctx = COREWEBVIEW2_WEB_RESOURCE_CONTEXT::default();
        args.ResourceContext(&mut ctx)?;
        let is_doc = ctx == COREWEBVIEW2_WEB_RESOURCE_CONTEXT_DOCUMENT;
        let top_level = is_doc && !matches!(dest.as_str(), "iframe" | "frame" | "embed" | "object");
        let top = if top_level { url.clone() } else { take(|p| wv.Source(p)) };
        if a.blocker.is_off(&top) { return Ok(()); }

        if !top_level {
            let kind = match ctx {
                COREWEBVIEW2_WEB_RESOURCE_CONTEXT_DOCUMENT => "subdocument",
                COREWEBVIEW2_WEB_RESOURCE_CONTEXT_SCRIPT => "script",
                COREWEBVIEW2_WEB_RESOURCE_CONTEXT_IMAGE => "image",
                COREWEBVIEW2_WEB_RESOURCE_CONTEXT_STYLESHEET => "stylesheet",
                COREWEBVIEW2_WEB_RESOURCE_CONTEXT_FONT => "font",
                COREWEBVIEW2_WEB_RESOURCE_CONTEXT_MEDIA => "media",
                COREWEBVIEW2_WEB_RESOURCE_CONTEXT_PING => "ping",
                COREWEBVIEW2_WEB_RESOURCE_CONTEXT_XML_HTTP_REQUEST | COREWEBVIEW2_WEB_RESOURCE_CONTEXT_FETCH => "xhr",
                _ => "other",
            };
            if let Ok(r) = Request::new(&url, &top, kind, &take(|p| req.Method(p))) {
                let res = a.blocker.engine.borrow().check_network_request(&r);
                if res.should_block() {
                    tab.blocked.set(tab.blocked.get() + 1);
                    a.changed();
                    // a redirect is a data: URL holding a harmless stand-in
                    let stand_in = res.redirect.as_deref().and_then(|d| d.strip_prefix("data:")).and_then(|d| d.split_once(";base64,"))
                        .and_then(|(m, b)| Some((m.to_string(), base64::engine::general_purpose::STANDARD.decode(b).ok()?)));
                    let resp = match stand_in {
                        Some((mime, body)) => env.CreateWebResourceResponse(SHCreateMemStream(Some(&body)).as_ref(), 200, w!("OK"), &HSTRING::from(format!("Content-Type: {mime}\r\nAccess-Control-Allow-Origin: *")))?,
                        None => env.CreateWebResourceResponse(None, 403, w!("Blocked"), w!(""))?,
                    };
                    return args.SetResponse(&resp);
                }
            }
        }
        // Embedded frames cannot be stopped and restarted like a tab can, so their rules are registered at best effort.
        if is_doc && !top_level { load_rules(&wv, &tab, &url, || {}); }
        Ok(())
    }));
    unsafe {
        wv.cast::<ICoreWebView2_22>()?.AddWebResourceRequestedFilterWithRequestSourceKinds(w!("*"), COREWEBVIEW2_WEB_RESOURCE_CONTEXT_ALL, COREWEBVIEW2_WEB_RESOURCE_REQUEST_SOURCE_KINDS_ALL)?;
        let mut t = 0;
        wv.add_WebResourceRequested(&handler, &mut t)
    }
}

//! Ad-block spike: plays a list of URLs and logs whether ads appear.
//! view --block on|off [--urls videos.txt] [--secs 45] [--log logs/x.jsonl] [--profile profile]
use adblock::{request::Request, Engine};
use base64::Engine as _;
use std::{fs, io::Write, path::PathBuf, rc::Rc, sync::mpsc, time::{Duration, Instant}};
use webview2_com::{Microsoft::Web::WebView2::Win32::*, *};
use windows::{core::{w, Interface, HSTRING, PCWSTR, PWSTR, Result, BOOL}, Win32::{Foundation::*, Graphics::Gdi::*, System::{Com::*, LibraryLoader::GetModuleHandleW}, UI::{HiDpi::*, Shell::SHCreateMemStream, WindowsAndMessaging::*}}};

unsafe extern "system" fn wndproc(h: HWND, m: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    if m == WM_DESTROY { PostQuitMessage(0); return LRESULT(0); }
    DefWindowProcW(h, m, w, l)
}

/// Run the message loop for `d`; returns false if the window was closed.
fn pump(d: Duration) -> bool {
    let end = Instant::now() + d;
    let mut msg = MSG::default();
    while Instant::now() < end {
        unsafe {
            while PeekMessageW(&mut msg, None, 0, 0, PM_REMOVE).as_bool() {
                if msg.message == WM_QUIT { return false; }
                let _ = TranslateMessage(&msg);
                DispatchMessageW(&msg);
            }
        }
        std::thread::sleep(Duration::from_millis(4));
    }
    true
}

fn take(f: impl FnOnce(*mut PWSTR) -> Result<()>) -> String {
    let mut p = PWSTR::null();
    if f(&mut p).is_err() || p.is_null() { return String::new(); }
    CoTaskMemPWSTR::from(p).to_string()
}

fn eval(wv: &ICoreWebView2, js: &str) -> String {
    let (tx, rx) = mpsc::channel();
    let (wv, js) = (wv.clone(), js.to_string());
    let _ = ExecuteScriptCompletedHandler::wait_for_async_operation(
        Box::new(move |h| unsafe { wv.ExecuteScript(&HSTRING::from(js), &h).map_err(webview2_com::Error::WindowsError) }),
        Box::new(move |e, r| { e?; let _ = tx.send(r); Ok(()) }),
    );
    rx.try_recv().unwrap_or_else(|_| "null".into())
}

/// Page script: uBO/Brave scriptlets need `scriptletGlobals` in scope; cosmetic rules become a stylesheet.
fn page_script(engine: &Engine, url: &str, host_suffix: &str) -> String {
    let r = engine.url_cosmetic_resources(url);
    let css: String = r.hide_selectors.iter().map(|s| format!("{s}{{display:none!important}}\n")).collect();
    format!(
        "(function(){{ if(!(location.hostname==='{h}'||location.hostname.endsWith('.{h}')))return;\n\
         const scriptletGlobals=(()=>{{const f=['has','get','set'];return new Proxy(new Map(),{{get(t,p){{return f.includes(p)?Map.prototype[p].bind(t):t.get(p)}},set(t,p,v){{if(!f.includes(p))t.set(p,v);return true}}}})}})();\n\
         let deAmpEnabled=false;\n{s}\n\
         const css={c};const add=()=>{{const e=document.createElement('style');e.textContent=css;(document.head||document.documentElement).appendChild(e)}};\
         document.documentElement?add():new MutationObserver((_,o)=>{{if(document.documentElement){{o.disconnect();add()}}}}).observe(document,{{childList:true}});\n}})();",
        h = host_suffix, s = r.injected_script, c = serde_json::to_string(&css).unwrap()
    )
}

fn install_blocking(env: &ICoreWebView2Environment, wv: &ICoreWebView2, engine: Rc<Engine>, log: Rc<fs::File>) -> Result<()> {
    let script = page_script(&engine, "https://www.youtube.com/watch?v=x", "youtube.com");
    let w2 = wv.clone();
    AddScriptToExecuteOnDocumentCreatedCompletedHandler::wait_for_async_operation(
        Box::new(move |h| unsafe { w2.AddScriptToExecuteOnDocumentCreated(&HSTRING::from(script), &h).map_err(webview2_com::Error::WindowsError) }),
        Box::new(|e, _| e),
    ).expect("inject script");
    let env = env.clone();
    let handler = WebResourceRequestedEventHandler::create(Box::new(move |sender, args| unsafe {
        let (Some(wv), Some(args)) = (sender, args) else { return Ok(()) };
        let req = args.Request()?;
        let url = take(|p| req.Uri(p));
        if !url.starts_with("http") { return Ok(()); }
        let dest = take(|p| req.Headers()?.GetHeader(w!("Sec-Fetch-Dest"), p));
        let mut ctx = COREWEBVIEW2_WEB_RESOURCE_CONTEXT::default();
        args.ResourceContext(&mut ctx)?;
        let kind = match (dest.as_str(), ctx) {
            ("document", _) => return Ok(()),
            ("iframe", _) | (_, COREWEBVIEW2_WEB_RESOURCE_CONTEXT_DOCUMENT) => "subdocument",
            (_, COREWEBVIEW2_WEB_RESOURCE_CONTEXT_SCRIPT) => "script",
            (_, COREWEBVIEW2_WEB_RESOURCE_CONTEXT_IMAGE) => "image",
            (_, COREWEBVIEW2_WEB_RESOURCE_CONTEXT_STYLESHEET) => "stylesheet",
            (_, COREWEBVIEW2_WEB_RESOURCE_CONTEXT_FONT) => "font",
            (_, COREWEBVIEW2_WEB_RESOURCE_CONTEXT_MEDIA) => "media",
            (_, COREWEBVIEW2_WEB_RESOURCE_CONTEXT_PING) => "ping",
            (_, COREWEBVIEW2_WEB_RESOURCE_CONTEXT_XML_HTTP_REQUEST) | (_, COREWEBVIEW2_WEB_RESOURCE_CONTEXT_FETCH) => "xhr",
            _ => "other",
        };
        let top = take(|p| wv.Source(p));
        let method = take(|p| req.Method(p));
        let Ok(r) = Request::new(&url, &top, kind, &method) else { return Ok(()) };
        let res = engine.check_network_request(&r);
        if !res.should_block() { return Ok(()); }
        let _ = writeln!(&*log, "{}", serde_json::json!({"blocked": url.chars().take(160).collect::<String>(), "kind": kind, "redirect": res.redirect.is_some()}));
        // redirect is a data: URL carrying a harmless stand-in body
        let stand_in = res.redirect.as_deref().and_then(|d| d.strip_prefix("data:")).and_then(|d| d.split_once(";base64,"))
            .and_then(|(m, b)| Some((m.to_string(), base64::engine::general_purpose::STANDARD.decode(b).ok()?)));
        let resp = match stand_in {
            Some((mime, body)) => env.CreateWebResourceResponse(SHCreateMemStream(Some(&body)).as_ref(), 200, w!("OK"), &HSTRING::from(format!("Content-Type: {mime}\r\nAccess-Control-Allow-Origin: *")))?,
            None => env.CreateWebResourceResponse(None, 403, w!("Blocked"), w!(""))?,
        };
        args.SetResponse(&resp)
    }));
    unsafe {
        wv.cast::<ICoreWebView2_22>()?.AddWebResourceRequestedFilterWithRequestSourceKinds(w!("*"), COREWEBVIEW2_WEB_RESOURCE_CONTEXT_ALL, COREWEBVIEW2_WEB_RESOURCE_REQUEST_SOURCE_KINDS_ALL)?;
        let mut tok = 0;
        wv.add_WebResourceRequested(&handler, &mut tok)
    }
}

/// Top-left of the first non-primary monitor's work area, or of the primary if there is only one.
fn window_origin() -> (i32, i32) {
    unsafe extern "system" fn cb(m: HMONITOR, _: HDC, _: *mut RECT, out: LPARAM) -> BOOL {
        let mut i = MONITORINFO { cbSize: size_of::<MONITORINFO>() as u32, ..Default::default() };
        if GetMonitorInfoW(m, &mut i).as_bool() && i.dwFlags & 1 == 0 {
            *(out.0 as *mut Option<(i32, i32)>) = Some((i.rcWork.left, i.rcWork.top));
            return false.into();
        }
        true.into()
    }
    let mut found: Option<(i32, i32)> = None;
    unsafe { let _ = EnumDisplayMonitors(None, None, Some(cb), LPARAM(&mut found as *mut _ as isize)); }
    found.unwrap_or((0, 0))
}

fn main() -> Result<()> {
    let a: Vec<String> = std::env::args().collect();
    let opt = |k: &str, d: &str| a.iter().position(|x| x == k).and_then(|i| a.get(i + 1)).cloned().unwrap_or(d.into());
    let block = opt("--block", "on") == "on";
    let secs: u64 = opt("--secs", "45").parse().unwrap();
    let urls = fs::read_to_string(opt("--urls", "videos.txt")).unwrap();
    // --manual: a person drives the window. Nothing is logged and no page is inspected.
    let manual = a.iter().any(|x| x == "--manual");
    let logp = PathBuf::from(if manual { "NUL".into() } else { opt("--log", "logs/run.jsonl") });
    fs::create_dir_all("logs").unwrap();
    let log = Rc::new(fs::File::create(&logp).unwrap());
    let profile = std::env::current_dir().unwrap().join(opt("--profile", "profile"));

    unsafe {
        let _ = SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_PER_MONITOR_AWARE_V2);
        CoInitializeEx(None, COINIT_APARTMENTTHREADED).ok()?;
        let inst = GetModuleHandleW(None)?;
        RegisterClassW(&WNDCLASSW { lpfnWndProc: Some(wndproc), lpszClassName: w!("AdSpike"), hInstance: inst.into(), ..Default::default() });
        let title = HSTRING::from(if block { "Ad-block test: blocking ON" } else { "Ad-block test: blocking OFF" });
        let (ox, oy) = window_origin();
        let hwnd = CreateWindowExW(Default::default(), w!("AdSpike"), &title, WS_OVERLAPPEDWINDOW | WS_VISIBLE, ox + 40, oy + 40, 1280, 800, None, None, Some(inst.into()), None)?;

        let opts = CoreWebView2EnvironmentOptions::default();
        opts.set_additional_browser_arguments("--autoplay-policy=no-user-gesture-required".into());
        let opts: ICoreWebView2EnvironmentOptions = opts.into();
        let (tx, rx) = mpsc::channel();
        CreateCoreWebView2EnvironmentCompletedHandler::wait_for_async_operation(
            Box::new(move |h| CreateCoreWebView2EnvironmentWithOptions(PCWSTR::null(), &HSTRING::from(profile.as_os_str()), &opts, &h).map_err(webview2_com::Error::WindowsError)),
            Box::new(move |e, v| { e?; let _ = tx.send(v); Ok(()) }),
        ).expect("environment");
        let env = rx.recv().unwrap().unwrap();
        let (tx, rx) = mpsc::channel();
        let e2 = env.clone();
        CreateCoreWebView2ControllerCompletedHandler::wait_for_async_operation(
            Box::new(move |h| e2.CreateCoreWebView2Controller(hwnd, &h).map_err(webview2_com::Error::WindowsError)),
            Box::new(move |e, v| { e?; let _ = tx.send(v); Ok(()) }),
        ).expect("controller");
        let ctl = rx.recv().unwrap().unwrap();
        let mut rc = RECT::default();
        GetClientRect(hwnd, &mut rc)?;
        ctl.SetBounds(rc)?;
        let wv = ctl.CoreWebView2()?;
        wv.cast::<ICoreWebView2_8>()?.SetIsMuted(!manual)?;

        let engine = block.then(|| Rc::new(adspike::load_engine("lists".as_ref())));
        if let Some(e) = &engine { install_blocking(&env, &wv, e.clone(), log.clone())?; }

        // --hold a,b: open each URL as a tab (first visible, rest in the background) and idle, for RAM measurement
        let hold = opt("--hold", "");
        if !hold.is_empty() {
            let mut tabs = vec![];
            for (i, u) in hold.split(',').enumerate() {
                let (c, w) = if i == 0 { (ctl.clone(), wv.clone()) } else {
                    let (tx, rx) = mpsc::channel();
                    let e2 = env.clone();
                    CreateCoreWebView2ControllerCompletedHandler::wait_for_async_operation(
                        Box::new(move |h| e2.CreateCoreWebView2Controller(hwnd, &h).map_err(webview2_com::Error::WindowsError)),
                        Box::new(move |e, v| { e?; let _ = tx.send(v); Ok(()) }),
                    ).expect("tab");
                    let c = rx.recv().unwrap().unwrap();
                    c.SetBounds(rc)?;
                    c.SetIsVisible(false)?;
                    let w = c.CoreWebView2()?;
                    w.cast::<ICoreWebView2_8>()?.SetIsMuted(true)?;
                    if let Some(e) = &engine { install_blocking(&env, &w, e.clone(), log.clone())?; }
                    (c, w)
                };
                w.Navigate(&HSTRING::from(u))?;
                tabs.push((c, w));
            }
            while pump(Duration::from_millis(500)) {}
            return Ok(());
        }

        if manual {
            wv.Navigate(w!("https://www.youtube.com/"))?;
            while pump(Duration::from_millis(200)) {
                let mut now = RECT::default();
                if GetClientRect(hwnd, &mut now).is_ok() && now != rc { rc = now; ctl.SetBounds(rc)?; }
            }
            return Ok(());
        }

        for url in urls.lines().map(str::trim).filter(|l| !l.is_empty()) {
            wv.Navigate(&HSTRING::from(url))?;
            let start = Instant::now();
            let (mut ad_secs, mut sought, mut last) = (0, false, serde_json::Value::Null);
            let mut fields = std::collections::BTreeSet::new();
            while start.elapsed().as_secs() < secs {
                if !pump(Duration::from_secs(1)) { return Ok(()); }
                let s: serde_json::Value = serde_json::from_str(&eval(&wv, include_str!("../probe.js"))).unwrap_or_default();
                if s["adShowing"] == true { ad_secs += 1; }
                for k in ["initialAdFields", "liveAdFields"] { for f in s[k].as_array().into_iter().flatten() { fields.insert(f.as_str().unwrap_or("").to_string()); } }
                let _ = writeln!(&*log, "{}", serde_json::json!({"at": start.elapsed().as_secs(), "state": s}));
                // jump to the middle to provoke mid-roll ads
                if !sought && start.elapsed().as_secs() > secs / 2 && s["adShowing"] == false && s["dur"].as_f64().unwrap_or(0.0) > 0.0 {
                    eval(&wv, "(()=>{const v=document.querySelector('video');v.currentTime=v.duration/2;v.play()})()");
                    sought = true;
                }
                last = s;
            }
            let sum = serde_json::json!({"summary": url, "block": block, "adSeconds": ad_secs, "adFields": fields, "pageAds": last["pageAds"], "playability": last["playability"], "reason": last["reason"], "enforcement": last["enforcement"], "t": last["t"], "dur": last["dur"], "paused": last["paused"], "title": last["title"]});
            println!("{sum}");
            let _ = writeln!(&*log, "{sum}");
        }
        ctl.Close()?;
    }
    Ok(())
}

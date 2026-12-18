// Flanker for Mac (test build). The same interface as the Windows version (the shared ui/ folder),
// on Safari's engine. Ad blocking uses Apple's content blockers, built from the same filter lists.
import AppKit
import WebKit
import CoreLocation

// MARK: - small helpers

let support: URL = {
    let u = FileManager.default.urls(for: .applicationSupportDirectory, in: .userDomainMask)[0].appendingPathComponent("Flanker")
    try? FileManager.default.createDirectory(at: u, withIntermediateDirectories: true)
    return u
}()
func now() -> Int { Int(Date().timeIntervalSince1970) }
func readJSON(_ name: String) -> Any? { (try? Data(contentsOf: support.appendingPathComponent(name))).flatMap { try? JSONSerialization.jsonObject(with: $0) } }
func writeJSON(_ name: String, _ v: Any) { if let d = try? JSONSerialization.data(withJSONObject: v) { try? d.write(to: support.appendingPathComponent(name), options: .atomic) } }
func host(_ url: String) -> String { (URL(string: url)?.host ?? "").replacingOccurrences(of: "^www\\.", with: "", options: .regularExpression) }
func site(_ url: String) -> String { let h = host(url).split(separator: "."); return h.count >= 2 ? h.suffix(2).joined(separator: ".") : h.joined(separator: ".") }

/// What you type in the address bar: an address, a file, or a Google search.
func address(_ text: String) -> String {
    let t = text.trimmingCharacters(in: .whitespaces)
    if t.hasPrefix("http://") || t.hasPrefix("https://") || t.hasPrefix("file://") || t.hasPrefix("flanker://") || t == "about:blank" { return t }
    if t.hasPrefix("/") || t.hasPrefix("~/") { return URL(fileURLWithPath: (t as NSString).expandingTildeInPath).absoluteString }
    let h = t.split(whereSeparator: { "/?#".contains($0) }).first.map(String.init) ?? ""
    if h == "localhost" || h.hasPrefix("localhost:") || h.hasPrefix("127.0.0.1") { return "http://" + t }
    if !t.contains(" ") && h.contains(".") && !h.hasSuffix(".") && !h.contains(":") { return "https://" + t }
    return "https://www.google.com/search?q=" + (t.addingPercentEncoding(withAllowedCharacters: .alphanumerics) ?? t)
}

// MARK: - tabs

final class Tab: NSObject {
    let id: Int
    var view: WKWebView?
    var url = "", title = ""
    var loading = false
    var blocking = false
    var observers: [NSKeyValueObservation] = []
    var last = Date()
    init(id: Int) { self.id = id }
}

final class Flanker: NSObject, NSApplicationDelegate, NSWindowDelegate, WKScriptMessageHandler, WKNavigationDelegate, WKUIDelegate, WKDownloadDelegate {
    var window: NSWindow!
    var ui: WKWebView!
    var stage: FlippedView!
    var tabs: [Tab] = []
    var active = 0, next = 1
    var pinned = false, cutW = 0
    var hole: CGRect? = nil
    var rules: [WKContentRuleList] = []
    var youtube: WKUserScript? = nil
    var off: Set<String> = Set((readJSON("blocking-off.json") as? [String]) ?? [])
    var closed: [String] = []
    let BAR: CGFloat = 49, RAIL: CGFloat = 62, SIDE: CGFloat = 248

    // MARK: start
    var lastDown: NSEvent?
    var appURL = URL(fileURLWithPath: "/")
    func applicationDidFinishLaunching(_ n: Notification) {
        menus()
        // the bar is drawn by our page, so a press on its empty parts is handed back to macOS to move the window
        NSEvent.addLocalMonitorForEvents(matching: .leftMouseDown) { [weak self] e in self?.lastDown = e; return e }
        let frame = NSRect(x: 0, y: 0, width: 1360, height: 860)
        window = NSWindow(contentRect: frame, styleMask: [.titled, .closable, .miniaturizable, .resizable, .fullSizeContentView], backing: .buffered, defer: false)
        window.titlebarAppearsTransparent = true
        window.titleVisibility = .hidden
        window.title = "Flanker"
        window.minSize = NSSize(width: 640, height: 420)
        window.delegate = self
        window.center()
        window.backgroundColor = NSColor(red: 0.05, green: 0.05, blue: 0.05, alpha: 1)
        stage = FlippedView(frame: frame)
        stage.autoresizingMask = [.width, .height]
        window.contentView = stage

        let cfg = WKWebViewConfiguration()
        let uc = WKUserContentController()
        uc.add(self, name: "native")
        // the shared interface talks to "chrome.webview" on Windows; here it is WebKit's message handler
        uc.addUserScript(WKUserScript(source: """
            window.chrome = { webview: { postMessage: m => webkit.messageHandlers.native.postMessage(String(m)), addEventListener: (t, f) => { if (t === 'message') (window.__fl ||= []).push(f) } } };
            window.__flankerTell = d => (window.__fl || []).forEach(f => { try { f({ data: d }) } catch (e) { console.error(e) } });
            document.documentElement.classList.add('mac');
            document.addEventListener('mousedown', e => { if (e.button === 0 && (e.target.id === 'bar' || e.target.classList?.contains('group'))) webkit.messageHandlers.native.postMessage(e.detail === 2 ? 'max|' : 'drag|') }, true);
            """, injectionTime: .atDocumentStart, forMainFrameOnly: true))
        // room for the Mac window buttons, which replace the Windows ones
        uc.addUserScript(WKUserScript(source: "const s = document.createElement('style'); s.textContent = '.mac #bar { padding-left: 84px } .mac #bar .cap { display: none } .mac #bar .end { flex: 0 0 auto }'; document.head.append(s);", injectionTime: .atDocumentEnd, forMainFrameOnly: true))
        cfg.userContentController = uc
        ui = WKWebView(frame: stage.bounds, configuration: cfg)
        ui.autoresizingMask = [.width, .height]
        ui.uiDelegate = self
        ui.navigationDelegate = self // only to keep it on its own page: see decidePolicyFor
        ui.setValue(false, forKey: "drawsBackground")
        stage.addSubview(ui)
        let dir = Bundle.main.resourceURL!.appendingPathComponent("ui")
        appURL = dir.appendingPathComponent("app.html")
        ui.loadFileURL(appURL, allowingReadAccessTo: dir)

        loadBlocking {
            let args = CommandLine.arguments.dropFirst().filter { !$0.hasPrefix("-") }
            if !args.isEmpty { for a in args { self.open(address(a)) } }
            else if !self.restore() { self.open(nil) }
            self.layout()
        }
        window.makeKeyAndOrderFront(nil)
        NSApp.activate(ignoringOtherApps: true)
    }
    func applicationShouldTerminateAfterLastWindowClosed(_ s: NSApplication) -> Bool { true }
    func applicationWillTerminate(_ n: Notification) { saveSession() }
    func application(_ app: NSApplication, open urls: [URL]) { for u in urls { open(u.absoluteString) } }
    func windowDidResize(_ n: Notification) { layout() }

    // MARK: ad blocking: Apple content blockers built from our lists, plus YouTube's own scripts
    func loadBlocking(_ done: @escaping () -> Void) {
        let res = Bundle.main.resourceURL!
        if let js = try? String(contentsOf: res.appendingPathComponent("youtube.js"), encoding: .utf8) {
            youtube = WKUserScript(source: "(function(){ if (!/(^|\\.)youtube\\.com$/.test(location.hostname)) return;\n\(js)\n})();", injectionTime: .atDocumentStart, forMainFrameOnly: false)
        }
        let files = ((try? FileManager.default.contentsOfDirectory(atPath: res.appendingPathComponent("rules").path)) ?? []).filter { $0.hasSuffix(".json") }.sorted()
        let version = (Bundle.main.infoDictionary?["CFBundleVersion"] as? String) ?? "1"
        let store = WKContentRuleListStore.default()!
        var left = files.count
        if left == 0 { done(); return }
        for f in files {
            let id = "flanker-\(version)-\(f)"
            store.lookUpContentRuleList(forIdentifier: id) { list, _ in
                let finish: (WKContentRuleList?) -> Void = { l in DispatchQueue.main.async { if let l { self.rules.append(l) }; left -= 1; if left == 0 { done() } } }
                if let list { finish(list); return }
                // first start only: WebKit compiles the rules once and keeps them
                let json = (try? String(contentsOf: res.appendingPathComponent("rules/\(f)"), encoding: .utf8)) ?? "[]"
                store.compileContentRuleList(forIdentifier: id, encodedContentRuleList: json) { l, e in if let e { NSLog("rules \(f): \(e)") }; finish(l) }
            }
        }
    }

    // MARK: talking to the interface
    func tell(_ v: [String: Any]) {
        guard let d = try? JSONSerialization.data(withJSONObject: v), let s = String(data: d, encoding: .utf8) else { return }
        ui.evaluateJavaScript("__flankerTell(\(s))", completionHandler: nil)
    }
    var dirty = false
    func changed() { if dirty { return }; dirty = true; DispatchQueue.main.async { self.dirty = false; self.refresh(); self.saveSessionSoon() } }
    func refresh() {
        guard let t = current() else { return }
        let list: [[String: Any]] = tabs.map { ["id": $0.id, "title": $0.title, "url": $0.url, "loading": $0.loading, "audio": false, "sleep": $0.view == nil && !$0.url.isEmpty && !$0.url.hasPrefix("flanker://") && $0.id != active ? "gone" : "", "why": ""] }
        tell(["state": ["tabs": list, "active": t.id, "back": t.view?.canGoBack ?? false, "fwd": t.view?.canGoForward ?? false, "blocked": 0, "off": off.contains(site(t.url)), "pinned": pinned, "onlyPage": false, "starred": starred(t.url), "store": NSNull()]])
        window.title = t.title.isEmpty ? "Flanker" : t.title
    }
    func current() -> Tab? { tabs.first { $0.id == active } }
    func tab(_ id: Int) -> Tab? { tabs.first { $0.id == id } }

    func userContentController(_ c: WKUserContentController, didReceive m: WKScriptMessage) {
        // commands only from our own page, never from anything else that might end up in that view
        guard m.webView === ui, m.frameInfo.isMainFrame, m.frameInfo.request.url?.standardizedFileURL == appURL.standardizedFileURL, let msg = m.body as? String else { return }
        let parts = msg.split(separator: "|", maxSplits: 1, omittingEmptySubsequences: false)
        let cmd = String(parts[0]), value = parts.count > 1 ? String(parts[1]) : ""
        let num = Int(value) ?? 0
        let t = current()
        switch cmd {
        case "ready": refresh(); tellSites(); tellDownloads(); tell(["extensions": []]); tell(["mem": ["used": 0, "limit": 1000, "on": true]])
        case "go": if let t { go(t, value) }
        case "new": open(nil)
        case "newtab": open(value)
        case "show": show(num)
        case "close": close(num)
        case "back": t?.view?.goBack()
        case "fwd": t?.view?.goForward()
        case "reload": t?.view?.reload()
        case "shield": if let t { let s = site(t.url); if off.contains(s) { off.remove(s) } else { off.insert(s) }; writeJSON("blocking-off.json", Array(off)); applyBlocking(t); t.view?.reload(); changed() }
        case "peek": tell(["peek": ""]) // no picture behind the glass here: the sidebar opens plain
        case "cut": cutW = max(0, min(num, 2000)); layout()
        case "pin": pinned = num == 1; layout(); changed()
        case "drag": if let e = lastDown { window.performDrag(with: e) }
        case "min": window.miniaturize(nil)
        case "max": window.zoom(nil)
        case "quit": NSApp.terminate(nil)
        case "star": toggleStar()
        case "page": openInternal(value)
        case "hole": let v = value.split(separator: ",").compactMap { Double($0) }; hole = v.count == 4 ? CGRect(x: v[0], y: v[1], width: v[2], height: v[3]) : nil; layout()
        case "hist", "marks", "suggest", "unhist", "unmark", "clearhist": historyCommand(cmd, value)
        case "dl": downloadCommand(value)
        case "home": home(value)
        case "sleep", "perm", "ext": break
        default: break
        }
    }

    // MARK: layout: our layer fills the window, the website sits in the page area on top of it
    func pageFrame() -> CGRect {
        let b = stage.bounds
        let left = (pinned ? SIDE : RAIL) + CGFloat(cutW)
        return CGRect(x: left, y: BAR, width: max(1, b.width - left), height: max(1, b.height - BAR))
    }
    func layout() {
        let f = pageFrame()
        for t in tabs { guard let v = t.view else { continue }; v.frame = f; v.isHidden = t.id != active || t.url.hasPrefix("flanker://") }
        // a hole where our own layer draws over the website (address suggestions, prompts)
        if let v = current()?.view {
            v.wantsLayer = true
            if let h = hole {
                let m = CAShapeLayer(), p = CGMutablePath()
                p.addRect(v.bounds)
                p.addRect(v.convert(h, from: stage))
                m.path = p; m.fillRule = .evenOdd
                v.layer?.mask = m
            } else { v.layer?.mask = nil }
        }
    }

    // MARK: opening, showing, closing
    @discardableResult func open(_ url: String?, show s: Bool = true) -> Tab {
        let t = Tab(id: next); next += 1
        let at = (tabs.firstIndex { $0.id == active }.map { $0 + 1 }) ?? tabs.count
        tabs.insert(t, at: url == nil ? tabs.count : min(at, tabs.count))
        if s { show(t.id) }
        if let url { go(t, url) }
        changed()
        return t
    }
    func makeView(_ t: Tab, config: WKWebViewConfiguration? = nil) -> WKWebView {
        let cfg = config ?? WKWebViewConfiguration()
        cfg.preferences.isElementFullscreenEnabled = true
        cfg.mediaTypesRequiringUserActionForPlayback = []
        let v = WKWebView(frame: pageFrame(), configuration: cfg)
        v.navigationDelegate = self
        v.uiDelegate = self
        v.allowsBackForwardNavigationGestures = true // two-finger swipe goes back and forward
        v.customUserAgent = nil
        t.view = v
        applyBlocking(t)
        t.observers = [
            v.observe(\.title) { [weak self, weak t] v, _ in guard let t else { return }; t.title = v.title ?? ""; self?.changed(); self?.remember(t.url, t.title) },
            v.observe(\.url) { [weak self, weak t] v, _ in guard let t, let u = v.url?.absoluteString, u != "about:blank" else { return }; t.url = u; self?.changed() },
            v.observe(\.isLoading) { [weak self, weak t] v, _ in guard let t else { return }; t.loading = v.isLoading; if !v.isLoading { self?.visited(t) }; self?.changed() },
            v.observe(\.canGoBack) { [weak self] _, _ in self?.changed() },
        ]
        stage.addSubview(v)
        layout()
        return v
    }
    func applyBlocking(_ t: Tab) {
        guard let uc = t.view?.configuration.userContentController else { return }
        uc.removeAllContentRuleLists(); uc.removeAllUserScripts()
        t.blocking = !off.contains(site(t.url))
        if !t.blocking { return }
        for r in rules { uc.add(r) }
        if let y = youtube { uc.addUserScript(y) }
    }
    func go(_ t: Tab, _ text: String) {
        let url = address(text)
        if url.hasPrefix("flanker://") {
            if t.view != nil { openInternal(url); return }
            t.url = url; t.title = url.hasSuffix("history") ? "History" : "Bookmarks"; t.loading = false; layout(); changed(); return
        }
        t.url = url
        let v = t.view ?? makeView(t)
        if off.contains(site(url)) == t.blocking { applyBlocking(t) }
        if let u = URL(string: url) {
            if u.isFileURL { v.loadFileURL(u, allowingReadAccessTo: u.deletingLastPathComponent()) } else { v.load(URLRequest(url: u)) }
        }
        changed()
    }
    func openInternal(_ url: String) {
        guard url == "flanker://history" || url == "flanker://bookmarks" else { return }
        if let t = tabs.first(where: { $0.url == url }) { show(t.id) } else { open(url) }
    }
    func show(_ id: Int) {
        guard let t = tab(id) else { return }
        active = id; t.last = Date()
        if t.view == nil && !t.url.isEmpty && !t.url.hasPrefix("flanker://") { go(t, t.url) } // a restored tab loads when you open it
        layout()
        if let v = t.view, !t.url.hasPrefix("flanker://") { window.makeFirstResponder(v) }
        changed()
    }
    func close(_ id: Int) {
        guard let i = tabs.firstIndex(where: { $0.id == id }) else { return }
        let t = tabs.remove(at: i)
        if t.url.hasPrefix("http") { closed.append(t.url) }
        t.observers = []; t.view?.removeFromSuperview(); t.view = nil
        if tabs.isEmpty { open(nil) } else if active == id { show(tabs[min(i, tabs.count - 1)].id) }
        changed()
    }

    // MARK: pages asking for things
    func webView(_ w: WKWebView, createWebViewWith c: WKWebViewConfiguration, for a: WKNavigationAction, windowFeatures f: WKWindowFeatures) -> WKWebView? {
        let t = Tab(id: next); next += 1
        tabs.insert(t, at: (tabs.firstIndex { $0.id == active }.map { $0 + 1 }) ?? tabs.count)
        let v = makeView(t, config: c)
        t.url = a.request.url?.absoluteString ?? ""
        show(t.id)
        return v
    }
    func webViewDidClose(_ w: WKWebView) { if let t = tabs.first(where: { $0.view === w }) { close(t.id) } }
    func webView(_ w: WKWebView, runJavaScriptAlertPanelWithMessage m: String, initiatedByFrame f: WKFrameInfo, completionHandler done: @escaping () -> Void) {
        let a = NSAlert(); a.messageText = host(f.request.url?.absoluteString ?? "") ; a.informativeText = m; a.addButton(withTitle: "OK"); a.beginSheetModal(for: window) { _ in done() }
    }
    func webView(_ w: WKWebView, runJavaScriptConfirmPanelWithMessage m: String, initiatedByFrame f: WKFrameInfo, completionHandler done: @escaping (Bool) -> Void) {
        let a = NSAlert(); a.messageText = host(f.request.url?.absoluteString ?? ""); a.informativeText = m; a.addButton(withTitle: "OK"); a.addButton(withTitle: "Cancel"); a.beginSheetModal(for: window) { r in done(r == .alertFirstButtonReturn) }
    }
    func webView(_ w: WKWebView, runOpenPanelWith p: WKOpenPanelParameters, initiatedByFrame f: WKFrameInfo, completionHandler done: @escaping ([URL]?) -> Void) {
        let o = NSOpenPanel(); o.allowsMultipleSelection = p.allowsMultipleSelection; o.canChooseDirectories = p.allowsDirectories
        o.beginSheetModal(for: window) { r in done(r == .OK ? o.urls : nil) }
    }
    func webView(_ w: WKWebView, requestMediaCapturePermissionFor o: WKSecurityOrigin, initiatedByFrame f: WKFrameInfo, type: WKMediaCaptureType, decisionHandler d: @escaping (WKPermissionDecision) -> Void) { d(.prompt) }

    // MARK: downloads
    func webView(_ w: WKWebView, decidePolicyFor r: WKNavigationResponse, decisionHandler d: @escaping (WKNavigationResponsePolicy) -> Void) {
        if let h = r.response as? HTTPURLResponse, (h.value(forHTTPHeaderField: "Content-Disposition") ?? "").lowercased().hasPrefix("attachment") { d(.download); return }
        d(r.canShowMIMEType ? .allow : .download)
    }
    func webView(_ w: WKWebView, decidePolicyFor a: WKNavigationAction, decisionHandler d: @escaping (WKNavigationActionPolicy) -> Void) {
        // our own layer never leaves its page; a dropped page, PDF or picture opens in a tab instead
        if w === ui {
            guard let u = a.request.url else { d(.cancel); return }
            if u.standardizedFileURL == appURL.standardizedFileURL { d(.allow); return }
            d(.cancel)
            if u.isFileURL, ["pdf", "html", "htm", "svg", "png", "jpg", "jpeg", "gif", "webp", "txt", "json", "xml"].contains(u.pathExtension.lowercased()) { open(u.absoluteString) }
            return
        }
        if a.shouldPerformDownload { d(.download); return }
        // blocking follows the site: switch the tab's rules before it lands somewhere new
        if a.targetFrame?.isMainFrame ?? false, let u = a.request.url?.absoluteString, let t = tabs.first(where: { $0.view === w }) {
            if off.contains(site(u)) == t.blocking { t.url = u; applyBlocking(t) }
        }
        d(.allow)
    }
    func webView(_ w: WKWebView, navigationResponse r: WKNavigationResponse, didBecome dl: WKDownload) { startDownload(dl) }
    func webView(_ w: WKWebView, navigationAction a: WKNavigationAction, didBecome dl: WKDownload) { startDownload(dl) }

    final class Dl { let id: Int; var dl: WKDownload?; var path: URL?; var name = ""; var state = "going"; var total: Int64 = 0; var got: Int64 = 0; var speed = 0.0; var lastGot: Int64 = 0; var lastAt = Date(); var when = now(); var error = ""; var obs: [NSKeyValueObservation] = []; init(id: Int) { self.id = id } }
    var dls: [Dl] = []
    var dlNext = 1
    var dlTimer: Timer?
    func startDownload(_ dl: WKDownload) {
        let d = Dl(id: dlNext); dlNext += 1; d.dl = dl; dls.insert(d, at: 0)
        dl.delegate = self
        d.obs = [dl.progress.observe(\.completedUnitCount) { [weak d] p, _ in d?.got = p.completedUnitCount; d?.total = max(0, p.totalUnitCount) }]
        if dlTimer == nil { dlTimer = Timer.scheduledTimer(withTimeInterval: 0.33, repeats: true) { [weak self] _ in self?.tellDownloads() } }
        tellDownloads()
    }
    func download(_ dl: WKDownload, decideDestinationUsing r: URLResponse, suggestedFilename n: String, completionHandler done: @escaping (URL?) -> Void) {
        let dir = FileManager.default.urls(for: .downloadsDirectory, in: .userDomainMask)[0]
        var u = dir.appendingPathComponent(n), i = 1
        let stem = (n as NSString).deletingPathExtension, ext = (n as NSString).pathExtension
        while FileManager.default.fileExists(atPath: u.path) { u = dir.appendingPathComponent(ext.isEmpty ? "\(stem) (\(i))" : "\(stem) (\(i)).\(ext)"); i += 1 }
        if let d = dls.first(where: { $0.dl === dl }) { d.path = u; d.name = u.lastPathComponent; d.total = r.expectedContentLength > 0 ? r.expectedContentLength : 0 }
        done(u)
    }
    func downloadDidFinish(_ dl: WKDownload) { if let d = dls.first(where: { $0.dl === dl }) { d.state = "done"; d.dl = nil; d.got = max(d.got, d.total); saveDownloads() }; tellDownloads() }
    func download(_ dl: WKDownload, didFailWithError e: Error, resumeData: Data?) { if let d = dls.first(where: { $0.dl === dl }) { d.state = (e as NSError).code == NSURLErrorCancelled ? "cancelled" : "failed"; d.error = e.localizedDescription; d.dl = nil }; tellDownloads() }
    func tellDownloads() {
        for d in dls where d.state == "going" { let dt = Date().timeIntervalSince(d.lastAt); if dt >= 0.25 { let s = Double(d.got - d.lastGot) / dt; d.speed = d.speed == 0 ? s : d.speed * 0.6 + s * 0.4; d.lastGot = d.got; d.lastAt = Date() } }
        if !dls.contains(where: { $0.state == "going" }) { dlTimer?.invalidate(); dlTimer = nil }
        tell(["downloads": dls.map { ["id": $0.id, "name": $0.name, "got": $0.got, "total": $0.total, "speed": Int($0.speed), "state": $0.state, "conns": $0.state == "going" ? 1 : 0, "error": $0.error, "when": $0.when, "gone": $0.state == "done" && !FileManager.default.fileExists(atPath: $0.path?.path ?? "")] as [String: Any] }])
    }
    func downloadCommand(_ v: String) {
        let p = v.split(separator: ":"), act = String(p.first ?? ""), id = p.count > 1 ? Int(p[1]) ?? -1 : -1
        if act == "clear" { dls.removeAll { $0.state != "going" }; saveDownloads(); tellDownloads(); return }
        guard let d = dls.first(where: { $0.id == id }) else { return }
        switch act {
        case "cancel": d.dl?.cancel { _ in }
        case "remove": dls.removeAll { $0 === d }; saveDownloads()
        case "open": if let u = d.path { if ["pdf", "html", "htm", "svg", "png", "jpg", "jpeg", "gif", "webp", "txt", "json", "xml"].contains(u.pathExtension.lowercased()) { open(u.absoluteString) } else { NSWorkspace.shared.open(u) } }
        case "show": if let u = d.path { NSWorkspace.shared.activateFileViewerSelecting([u]) }
        default: break // pausing is not offered by Safari's engine
        }
        tellDownloads()
    }
    func saveDownloads() { writeJSON("downloads.json", dls.filter { $0.state == "done" }.map { ["path": $0.path?.path ?? "", "size": $0.total, "when": $0.when, "name": $0.name] }) }
    func loadDownloads() {
        for x in (readJSON("downloads.json") as? [[String: Any]]) ?? [] { let d = Dl(id: dlNext); dlNext += 1; d.path = URL(fileURLWithPath: x["path"] as? String ?? ""); d.name = x["name"] as? String ?? d.path!.lastPathComponent; d.state = "done"; d.total = (x["size"] as? Int64) ?? Int64(x["size"] as? Int ?? 0); d.got = d.total; d.when = x["when"] as? Int ?? 0; dls.append(d) }
    }

    // MARK: history, bookmarks, suggestions, most-visited sites
    var visits: [[String: Any]] = (readJSON("history.json") as? [[String: Any]]) ?? []
    var marks: [[String: Any]] = (readJSON("bookmarks.json") as? [[String: Any]]) ?? []
    var sites: [[String: Any]] = (readJSON("sites.json") as? [[String: Any]]) ?? []
    func remember(_ url: String, _ title: String) {
        guard url.hasPrefix("http") || url.hasPrefix("file:") else { return }
        if let i = visits.lastIndex(where: { ($0["u"] as? String) == url && now() - ($0["w"] as? Int ?? 0) < 1800 }) { if !title.isEmpty { visits[i]["t"] = title } }
        else { visits.append(["u": url, "t": title, "w": now()]); if visits.count > 50000 { visits.removeFirst(visits.count - 50000) } }
        writeJSON("history.json", visits)
    }
    func visited(_ t: Tab) {
        remember(t.url, t.title)
        let s = site(t.url); guard t.url.hasPrefix("http"), !s.isEmpty else { return }
        if let i = sites.firstIndex(where: { ($0["site"] as? String) == s }) { sites[i]["count"] = (sites[i]["count"] as? Int ?? 0) + 1 }
        else { sites.append(["site": s, "url": "https://" + (URL(string: t.url)?.host ?? s), "count": 1, "icon": ""]) }
        sites.sort { ($0["count"] as? Int ?? 0) > ($1["count"] as? Int ?? 0) }; if sites.count > 40 { sites.removeLast(sites.count - 40) }
        writeJSON("sites.json", sites); tellSites()
    }
    func tellSites() { tell(["sites": Array(sites.prefix(8))]) }
    func starred(_ url: String) -> Bool { marks.contains { ($0["url"] as? String) == url } }
    func toggleStar() {
        guard let t = current(), t.url.hasPrefix("http") || t.url.hasPrefix("file:") else { return }
        if let i = marks.firstIndex(where: { ($0["url"] as? String) == t.url }) { marks.remove(at: i) } else { marks.insert(["url": t.url, "title": t.title, "when": now()], at: 0) }
        writeJSON("bookmarks.json", marks); changed(); tellMarks()
    }
    func tellMarks() { tell(["bookmarks": marks.map { ["url": $0["url"] ?? "", "title": $0["title"] ?? "", "when": $0["when"] ?? 0, "site": host($0["url"] as? String ?? "")] }]) }
    func historyCommand(_ cmd: String, _ value: String) {
        let obj = (value.data(using: .utf8).flatMap { try? JSONSerialization.jsonObject(with: $0) } as? [String: Any]) ?? [:]
        switch cmd {
        case "hist":
            let q = (obj["q"] as? String ?? "").lowercased(), before = obj["before"] as? Int ?? 0, words = q.split(separator: " ").map(String.init)
            let items = visits.reversed().filter { before == 0 || ($0["w"] as? Int ?? 0) < before }.filter { v in let hay = "\(v["t"] ?? "") \(v["u"] ?? "")".lowercased(); return words.allSatisfy { hay.contains($0) } }.prefix(150).map { ["url": $0["u"] ?? "", "title": $0["t"] ?? "", "when": $0["w"] ?? 0, "site": host($0["u"] as? String ?? "")] }
            tell(["history": ["q": q, "before": before, "items": Array(items)]])
        case "marks": tellMarks()
        case "unmark": marks.removeAll { ($0["url"] as? String) == value }; writeJSON("bookmarks.json", marks); tellMarks(); changed()
        case "unhist": visits.removeAll { ($0["u"] as? String) == (obj["url"] as? String) && ($0["w"] as? Int) == (obj["when"] as? Int) }; writeJSON("history.json", visits)
        case "clearhist": let span = Int(value) ?? 0; visits.removeAll { span == 0 || ($0["w"] as? Int ?? 0) >= now() - span }; if span == 0 { sites = []; writeJSON("sites.json", sites); tellSites() }; writeJSON("history.json", visits); historyCommand("hist", "{}")
        case "suggest":
            let q = value.trimmingCharacters(in: .whitespaces).lowercased(); if q.isEmpty { tell(["suggest": ["q": value, "items": []]]); return }
            let words = q.split(separator: " ").map(String.init)
            var score: [String: (Double, String, String)] = [:]
            let fits = { (u: String, t: String) -> Bool in let h = "\(t) \(u)".lowercased(); return words.allSatisfy { h.contains($0) } }
            let starts = { (u: String) -> Bool in host(u).lowercased().hasPrefix(q) }
            for m in marks { let u = m["url"] as? String ?? "", t = m["title"] as? String ?? ""; if fits(u, t) { score[u] = (50 + (starts(u) ? 40 : 0), t, "star") } }
            for v in visits.suffix(20000).reversed() { let u = v["u"] as? String ?? "", t = v["t"] as? String ?? ""; guard fits(u, t) else { continue }; let age = Double(now() - (v["w"] as? Int ?? 0)) / 86400; var e = score[u] ?? ((starts(u) ? 40 : 0), t, "clock"); e.0 += 4 / (1 + age / 7); if e.1.isEmpty { e.1 = t }; score[u] = e }
            let items = score.sorted { $0.value.0 != $1.value.0 ? $0.value.0 > $1.value.0 : $0.key.count < $1.key.count }.prefix(6).map { ["url": $0.key, "title": $0.value.1, "kind": $0.value.2, "site": host($0.key)] }
            tell(["suggest": ["q": value, "items": Array(items)]])
        default: break
        }
    }

    // MARK: Home: daily photo (Wikimedia, or Unsplash with your key) and weather (Open-Meteo)
    func fetch(_ url: String, headers: [String: String] = [:], _ done: @escaping (Data?) -> Void) {
        guard let u = URL(string: url) else { done(nil); return }
        var r = URLRequest(url: u); r.setValue("FlankerBrowser/0.5 (new tab photo)", forHTTPHeaderField: "User-Agent"); for (k, v) in headers { r.setValue(v, forHTTPHeaderField: k) }
        URLSession.shared.dataTask(with: r) { d, resp, _ in let ok = ((resp as? HTTPURLResponse)?.statusCode ?? 0) == 200; DispatchQueue.main.async { done(ok ? d : nil) } }.resume()
    }
    func json(_ d: Data?) -> [String: Any] { (d.flatMap { try? JSONSerialization.jsonObject(with: $0) } as? [String: Any]) ?? [:] }
    func today() -> String { let f = DateFormatter(); f.dateFormat = "yyyy-MM-dd"; return f.string(from: Date()) }
    func home(_ v: String) {
        let p = v.split(separator: ":", maxSplits: 1).map(String.init), act = p.first ?? "", arg = p.count > 1 ? p[1] : ""
        let homeDir = support.appendingPathComponent("home"); try? FileManager.default.createDirectory(at: homeDir, withIntermediateDirectories: true)
        let keyFile = homeDir.appendingPathComponent("unsplash-key.txt")
        let key = ((try? String(contentsOf: keyFile, encoding: .utf8)) ?? "").trimmingCharacters(in: .whitespacesAndNewlines)
        switch act {
        case "hasKey": tell(["hasKey": !key.isEmpty])
        case "key": try? arg.write(to: keyFile, atomically: true, encoding: .utf8); try? FileManager.default.removeItem(at: homeDir.appendingPathComponent("photo.json")); home("photo")
        case "next": try? FileManager.default.removeItem(at: homeDir.appendingPathComponent("photo.json")); home("photo")
        case "photo":
            let meta = homeDir.appendingPathComponent("photo.json")
            if let m = json(try? Data(contentsOf: meta)) as [String: Any]?, (m["day"] as? String) == today(), let file = m["file"] as? String, let img = try? Data(contentsOf: homeDir.appendingPathComponent(file)) {
                var out = m; out["src"] = "data:image/jpeg;base64," + img.base64EncodedString(); tell(["photo": out]); return
            }
            let save = { (img: Data, info: [String: Any]) in
                try? img.write(to: homeDir.appendingPathComponent("photo.jpg")); var m = info; m["day"] = self.today(); m["file"] = "photo.jpg"
                if let d = try? JSONSerialization.data(withJSONObject: m) { try? d.write(to: meta) }
                m["src"] = "data:image/jpeg;base64," + img.base64EncodedString(); self.tell(["photo": m])
            }
            if !key.isEmpty {
                fetch("https://api.unsplash.com/photos/random?orientation=landscape&content_filter=high&topics=bo8jQKTaE0Y,6sMVjTLSkeQ", headers: ["Authorization": "Client-ID \(key)", "Accept-Version": "v1"]) { d in
                    let j = self.json(d); guard let raw = (j["urls"] as? [String: Any])?["raw"] as? String else { self.wikimedia(save); return }
                    self.fetch(raw + (raw.contains("?") ? "&" : "?") + "w=1920&q=85&fm=jpg&fit=max") { img in
                        guard let img else { self.wikimedia(save); return }
                        if let dl = (j["links"] as? [String: Any])?["download_location"] as? String { self.fetch(dl, headers: ["Authorization": "Client-ID \(key)"]) { _ in } }
                        let user = j["user"] as? [String: Any] ?? [:], utm = "utm_source=flanker&utm_medium=referral"
                        save(img, ["title": ((j["location"] as? [String: Any])?["name"] as? String) ?? (j["alt_description"] as? String ?? ""), "author": user["name"] ?? "", "authorLink": "\((user["links"] as? [String: Any])?["html"] ?? "https://unsplash.com")?\(utm)", "page": "\((j["links"] as? [String: Any])?["html"] ?? "https://unsplash.com")?\(utm)", "via": "Unsplash", "viaLink": "https://unsplash.com/?\(utm)"])
                    }
                }
            } else { wikimedia(save) }
        case "here", "weather":
            let q = arg.split(separator: "|").map(String.init), unit = q.count > 1 ? q[1] : "c"
            if act == "here" { let c = (q.first ?? "").split(separator: ",").compactMap { Double($0) }; if c.count == 2 { forecast(c[0], c[1], nil, unit) } }
            else { fetch("https://geocoding-api.open-meteo.com/v1/search?count=1&name=" + ((q.first ?? "").addingPercentEncoding(withAllowedCharacters: .alphanumerics) ?? "")) { d in
                guard let r = (self.json(d)["results"] as? [[String: Any]])?.first, let la = r["latitude"] as? Double, let lo = r["longitude"] as? Double else { self.tell(["weather": ["error": "City not found"]]); return }
                self.forecast(la, lo, r["name"] as? String, unit) } }
        case "own":
            if let img = Data(base64Encoded: arg) { tell(["own": "data:image/jpeg;base64," + img.base64EncodedString()]) }
        default: break
        }
    }
    func wikimedia(_ save: @escaping (Data, [String: Any]) -> Void, back: Int = 0) {
        if back > 9 { return }
        let f = DateFormatter(); f.dateFormat = "yyyy/MM/dd"
        fetch("https://api.wikimedia.org/feed/v1/wikipedia/en/featured/" + f.string(from: Date().addingTimeInterval(Double(-86400 * back)))) { d in
            let i = self.json(d)["image"] as? [String: Any] ?? [:], img = i["image"] as? [String: Any] ?? [:], th = i["thumbnail"] as? [String: Any] ?? [:]
            let w = img["width"] as? Double ?? 0, h = img["height"] as? Double ?? 0
            let orig = (img["source"] as? String ?? "").components(separatedBy: "?")[0], thumb = (th["source"] as? String ?? "").components(separatedBy: "?")[0]
            guard [".jpg", ".jpeg"].contains(where: { orig.lowercased().hasSuffix($0) }), w >= 1600, h <= w * 0.85 else { self.wikimedia(save, back: back + 1); return }
            var url = orig
            if w > 1920, let k = thumb.range(of: "/", options: .backwards), let px = thumb[k.upperBound...].range(of: "px-") { url = String(thumb[..<k.lowerBound]).replacingOccurrences(of: "thumb.wikimedia.org", with: "upload.wikimedia.org") + "/1920px-" + thumb[px.upperBound...] }
            self.fetch(url) { data in
                guard let data, data.count > 50000 else { self.wikimedia(save, back: back + 1); return }
                let title = ((i["title"] as? String ?? "").replacingOccurrences(of: "File:", with: "") as NSString).deletingPathExtension.replacingOccurrences(of: "_", with: " ")
                let author = ((i["artist"] as? [String: Any])?["text"] as? String ?? "").split(separator: "\n").map { $0.trimmingCharacters(in: .whitespaces) }.filter { !$0.isEmpty }.joined(separator: " ")
                save(data, ["title": title, "author": author, "license": (i["license"] as? [String: Any])?["type"] ?? "", "page": i["file_page"] ?? "", "via": "Wikimedia Commons", "viaLink": "https://commons.wikimedia.org/wiki/Commons:Picture_of_the_day"])
            }
        }
    }
    func forecast(_ la: Double, _ lo: Double, _ name: String?, _ unit: String) {
        let u = unit == "f" ? "&temperature_unit=fahrenheit" : ""
        let go = { (place: String) in
            self.fetch("https://api.open-meteo.com/v1/forecast?latitude=\(la)&longitude=\(lo)&current=temperature_2m,weather_code,is_day&daily=temperature_2m_max,temperature_2m_min,weather_code&forecast_days=5&timezone=auto\(u)") { d in
                let j = self.json(d), c = j["current"] as? [String: Any] ?? [:], dy = j["daily"] as? [String: Any] ?? [:]
                guard c["temperature_2m"] != nil else { self.tell(["weather": ["error": "Weather unavailable"]]); return }
                self.tell(["weather": ["city": place, "temp": c["temperature_2m"]!, "code": c["weather_code"] ?? 0, "day": c["is_day"] ?? 1, "hi": (dy["temperature_2m_max"] as? [Any])?.first ?? 0, "lo": (dy["temperature_2m_min"] as? [Any])?.first ?? 0, "days": dy, "unit": unit]])
            }
        }
        if let name { go(name); return }
        fetch(String(format: "https://nominatim.openstreetmap.org/reverse?format=jsonv2&zoom=10&lat=%.3f&lon=%.3f", la, lo)) { d in
            let a = self.json(d)["address"] as? [String: Any] ?? [:]
            go((["city", "town", "village", "municipality", "state_district", "county", "state"].compactMap { a[$0] as? String }.first) ?? "")
        }
    }
    // our own page asks for the location (Home's weather): allowed, nothing else is
    func webView(_ w: WKWebView, requestGeolocationPermissionFor o: WKSecurityOrigin, initiatedBy f: WKFrameInfo, decisionHandler d: @escaping (WKPermissionDecision) -> Void) { d(w === ui ? .grant : .prompt) }

    // MARK: tabs come back after a restart
    var saveScheduled = false
    func saveSessionSoon() { if saveScheduled { return }; saveScheduled = true; DispatchQueue.main.asyncAfter(deadline: .now() + 1) { self.saveScheduled = false; self.saveSession() } }
    func saveSession() { writeJSON("session.json", ["active": tabs.firstIndex { $0.id == active } ?? 0, "tabs": tabs.filter { !$0.url.isEmpty }.map { ["url": $0.url, "title": $0.title] }]) }
    func restore() -> Bool {
        loadDownloads()
        guard let s = readJSON("session.json") as? [String: Any], let l = s["tabs"] as? [[String: Any]], !l.isEmpty else { return false }
        for x in l { let t = Tab(id: next); next += 1; t.url = x["url"] as? String ?? ""; t.title = x["title"] as? String ?? ""; tabs.append(t) }
        show(tabs[min(s["active"] as? Int ?? 0, tabs.count - 1)].id)
        return true
    }

    // MARK: menus: the Mac shortcuts (and Edit, so copy and paste work in text fields)
    @objc func newTab() { open(nil) }
    @objc func closeTab() { close(active) }
    @objc func reopen() { if let u = closed.popLast() { open(u) } }
    @objc func focusBar() { window.makeFirstResponder(ui); tell(["focus": true]) }
    @objc func reloadTab() { current()?.view?.reload() }
    @objc func goBack() { current()?.view?.goBack() }
    @objc func goForward() { current()?.view?.goForward() }
    @objc func showHistory() { openInternal("flanker://history") }
    @objc func showMarks() { openInternal("flanker://bookmarks") }
    @objc func star() { toggleStar() }
    @objc func nextTab() { step(1) }
    @objc func prevTab() { step(tabs.count - 1) }
    func step(_ d: Int) { guard let i = tabs.firstIndex(where: { $0.id == active }) else { return }; show(tabs[(i + d) % tabs.count].id) }
    func menus() {
        let main = NSMenu()
        func item(_ m: NSMenu, _ t: String, _ a: Selector?, _ k: String, _ mods: NSEvent.ModifierFlags = .command) { let i = NSMenuItem(title: t, action: a, keyEquivalent: k); i.keyEquivalentModifierMask = mods; if let a, a != #selector(NSApplication.terminate(_:)) && !String(describing: a).contains(":") { i.target = self }; m.addItem(i) }
        let app = NSMenu(title: "Flanker"); item(app, "Hide Flanker", #selector(NSApplication.hide(_:)), "h"); item(app, "Quit Flanker", #selector(NSApplication.terminate(_:)), "q")
        let file = NSMenu(title: "File"); item(file, "New Tab", #selector(newTab), "t"); item(file, "Reopen Closed Tab", #selector(reopen), "t", [.command, .shift]); item(file, "Close Tab", #selector(closeTab), "w"); item(file, "Open Location", #selector(focusBar), "l")
        let edit = NSMenu(title: "Edit"); item(edit, "Undo", Selector(("undo:")), "z"); item(edit, "Redo", Selector(("redo:")), "z", [.command, .shift]); edit.addItem(.separator()); item(edit, "Cut", #selector(NSText.cut(_:)), "x"); item(edit, "Copy", #selector(NSText.copy(_:)), "c"); item(edit, "Paste", #selector(NSText.paste(_:)), "v"); item(edit, "Select All", #selector(NSText.selectAll(_:)), "a")
        let view = NSMenu(title: "View"); item(view, "Reload", #selector(reloadTab), "r"); item(view, "Back", #selector(goBack), "["); item(view, "Forward", #selector(goForward), "]"); item(view, "Next Tab", #selector(nextTab), "}"); item(view, "Previous Tab", #selector(prevTab), "{"); item(view, "Enter Full Screen", #selector(NSWindow.toggleFullScreen(_:)), "f", [.command, .control])
        let hist = NSMenu(title: "History"); item(hist, "Show History", #selector(showHistory), "y"); item(hist, "Bookmark This Page", #selector(star), "d"); item(hist, "Show Bookmarks", #selector(showMarks), "b", [.command, .option])
        for m in [app, file, edit, view, hist] { let i = NSMenuItem(); i.submenu = m; main.addItem(i) }
        NSApp.mainMenu = main
    }
}

/// Top-left origin, like the web: makes placing the page under our bar simple.
final class FlippedView: NSView { override var isFlipped: Bool { true } }

let app = NSApplication.shared
let delegate = Flanker()
app.delegate = delegate
app.setActivationPolicy(.regular)
app.run()

//! History and bookmarks. Both live only on this computer, in the profile folder.
use crate::App;
use serde_json::{json, Value};
use std::{cell::RefCell, io::Write, time::{SystemTime, UNIX_EPOCH}};

pub const HISTORY: &str = "flanker://history";
pub const BOOKMARKS: &str = "flanker://bookmarks";
/// Kept in memory and on disk; older visits drop off.
const KEEP: usize = 50_000;

#[derive(Clone)]
pub struct Visit { pub url: String, pub title: String, pub when: u64 }
#[derive(Clone)]
pub struct Mark { pub url: String, pub title: String, pub when: u64 }

#[derive(Default)]
pub struct Store { visits: RefCell<Vec<Visit>>, marks: RefCell<Vec<Mark>> }

fn now() -> u64 { SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0) }
fn keepable(url: &str) -> bool { url.starts_with("http://") || url.starts_with("https://") || url.starts_with("file:///") }
fn host(url: &str) -> &str { url.split("://").nth(1).unwrap_or(url).split(['/', '?', '#']).next().unwrap_or("").trim_start_matches("www.") }

impl App {
    pub fn load_history(&self) {
        let h = &self.history;
        if let Ok(s) = std::fs::read_to_string(self.profile.join("history.jsonl")) {
            let mut v: Vec<Visit> = s.lines().filter_map(|l| serde_json::from_str::<Value>(l).ok()).map(|x| Visit { url: x["u"].as_str().unwrap_or("").into(), title: x["t"].as_str().unwrap_or("").into(), when: x["w"].as_u64().unwrap_or(0) }).filter(|v| !v.url.is_empty()).collect();
            let over = v.len() > KEEP + KEEP / 5;
            if v.len() > KEEP { v.drain(..v.len() - KEEP); }
            *h.visits.borrow_mut() = v;
            if over { self.write_history(); }
        }
        if let Ok(s) = std::fs::read_to_string(self.profile.join("bookmarks.json")) {
            let v: Value = serde_json::from_str(&s).unwrap_or_default();
            *h.marks.borrow_mut() = v.as_array().into_iter().flatten().map(|x| Mark { url: x["url"].as_str().unwrap_or("").into(), title: x["title"].as_str().unwrap_or("").into(), when: x["when"].as_u64().unwrap_or(0) }).filter(|m| !m.url.is_empty()).collect();
        }
    }
    fn write_history(&self) {
        let f = self.profile.join("history.jsonl");
        let body: String = self.history.visits.borrow().iter().map(|v| json!({ "u": v.url, "t": v.title, "w": v.when }).to_string() + "\n").collect();
        let _ = std::fs::write(f.with_extension("tmp"), body).and_then(|_| std::fs::rename(f.with_extension("tmp"), &f));
    }
    fn write_marks(&self) {
        let f = self.profile.join("bookmarks.json");
        let l: Vec<Value> = self.history.marks.borrow().iter().map(|m| json!({ "url": m.url, "title": m.title, "when": m.when })).collect();
        let _ = std::fs::write(f.with_extension("tmp"), Value::from(l).to_string()).and_then(|_| std::fs::rename(f.with_extension("tmp"), &f));
    }

    /// A page finished loading, or its title arrived.
    pub fn remember(&self, url: &str, title: &str) {
        if !keepable(url) { return; }
        let mut l = self.history.visits.borrow_mut();
        let t = now();
        // the same page again within half an hour is one visit; a later title replaces an empty one
        if let Some(v) = l.iter_mut().rev().take(30).find(|v| v.url == url && t.saturating_sub(v.when) < 1800) {
            if !title.is_empty() && v.title != title { v.title = title.into(); drop(l); self.write_history(); }
            return;
        }
        l.push(Visit { url: url.into(), title: title.into(), when: t });
        let line = json!({ "u": url, "t": title, "w": t }).to_string() + "\n";
        drop(l);
        if let Ok(mut f) = std::fs::OpenOptions::new().append(true).create(true).open(self.profile.join("history.jsonl")) { let _ = f.write_all(line.as_bytes()); }
        if let Some(m) = self.history.marks.borrow_mut().iter_mut().find(|m| m.url == url && m.title.is_empty()) { m.title = title.into(); }
    }

    pub fn starred(&self, url: &str) -> bool { self.history.marks.borrow().iter().any(|m| m.url == url) }

    /// The star in the address bar, or Ctrl+D.
    pub fn toggle_star(&self) {
        let Some(t) = self.current() else { return };
        let url = t.url.borrow().clone();
        if !keepable(&url) { return; }
        let mut l = self.history.marks.borrow_mut();
        match l.iter().position(|m| m.url == url) { Some(i) => { l.remove(i); } None => l.insert(0, Mark { url, title: t.title.borrow().clone(), when: now() }) }
        drop(l);
        self.write_marks();
        self.changed();
        self.tell_marks();
    }

    pub fn tell_marks(&self) {
        let l: Vec<Value> = self.history.marks.borrow().iter().map(|m| json!({ "url": m.url, "title": m.title, "when": m.when, "site": host(&m.url) })).collect();
        self.tell(json!({ "bookmarks": l }));
    }

    /// Search history: newest first, `before` a time to page further back.
    pub fn tell_history(&self, q: &str, before: u64) {
        let q = q.to_lowercase();
        let words: Vec<&str> = q.split_whitespace().collect();
        let l = self.history.visits.borrow();
        let items: Vec<Value> = l.iter().rev().filter(|v| before == 0 || v.when < before)
            .filter(|v| words.is_empty() || { let hay = format!("{} {}", v.title, v.url).to_lowercase(); words.iter().all(|w| hay.contains(w)) })
            .take(150).map(|v| json!({ "url": v.url, "title": v.title, "when": v.when, "site": host(&v.url) })).collect();
        self.tell(json!({ "history": { "q": q, "before": before, "items": items } }));
    }

    /// Suggestions while typing in the address bar: bookmarks first, then pages visited often and lately.
    pub fn suggest(&self, text: &str) {
        let q = text.trim().to_lowercase();
        if q.is_empty() { return self.tell(json!({ "suggest": { "q": text, "items": [] } })); }
        let words: Vec<&str> = q.split_whitespace().collect();
        let fits = |url: &str, title: &str| { let hay = format!("{} {}", title, url).to_lowercase(); words.iter().all(|w| hay.contains(w)) };
        let starts = |url: &str| { let h = host(url).to_lowercase(); h.starts_with(&q) || url.to_lowercase().split("://").nth(1).is_some_and(|r| r.trim_start_matches("www.").starts_with(&q)) };
        let t = now();
        let mut score: std::collections::HashMap<String, (f64, String, &'static str)> = Default::default();
        for m in self.history.marks.borrow().iter().filter(|m| fits(&m.url, &m.title)) {
            score.insert(m.url.clone(), (50.0 + if starts(&m.url) { 40.0 } else { 0.0 }, m.title.clone(), "star"));
        }
        for v in self.history.visits.borrow().iter().rev().take(20_000).filter(|v| fits(&v.url, &v.title)) {
            let age = t.saturating_sub(v.when) as f64 / 86400.0;
            let e = score.entry(v.url.clone()).or_insert((if starts(&v.url) { 40.0 } else { 0.0 }, v.title.clone(), "clock"));
            e.0 += 4.0 / (1.0 + age / 7.0);
            if e.1.is_empty() { e.1 = v.title.clone(); }
        }
        let mut l: Vec<_> = score.into_iter().collect();
        // shorter addresses win ties: the site itself before its deep pages
        l.sort_by(|a, b| b.1 .0.partial_cmp(&a.1 .0).unwrap().then(a.0.len().cmp(&b.0.len())));
        let items: Vec<Value> = l.into_iter().take(6).map(|(url, (_, title, kind))| json!({ "url": url, "title": title, "kind": kind, "site": host(&url) })).collect();
        self.tell(json!({ "suggest": { "q": text, "items": items } }));
    }

    /// `hist`, `marks`, `unhist`, `unmark`, `clearhist` from our own pages.
    pub fn history_command(&self, cmd: &str, value: &str) {
        match cmd {
            "hist" => { let v: Value = serde_json::from_str(value).unwrap_or_default(); self.tell_history(v["q"].as_str().unwrap_or(""), v["before"].as_u64().unwrap_or(0)); }
            "marks" => self.tell_marks(),
            "suggest" => self.suggest(value),
            "unhist" => {
                let v: Value = serde_json::from_str(value).unwrap_or_default();
                let (u, w) = (v["url"].as_str().unwrap_or(""), v["when"].as_u64().unwrap_or(0));
                self.history.visits.borrow_mut().retain(|x| !(x.url == u && x.when == w));
                self.write_history();
            }
            "unmark" => { self.history.marks.borrow_mut().retain(|m| m.url != value); self.write_marks(); self.tell_marks(); self.changed(); }
            "clearhist" => {
                // seconds back from now; 0 means everything
                let span: u64 = value.parse().unwrap_or(0);
                let from = if span == 0 { 0 } else { now().saturating_sub(span) };
                self.history.visits.borrow_mut().retain(|v| v.when < from);
                self.write_history();
                // everything gone: the start page's most-visited sites go too
                if span == 0 { self.sites.borrow_mut().clear(); let _ = std::fs::remove_file(self.profile.join("sites.json")); self.tell_sites(); }
                self.tell_history("", 0);
            }
            _ => {}
        }
    }
}

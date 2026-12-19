//! The Archive: tabs you have not opened in a few days leave the sidebar and wait here, one click from
//! coming back. Tabs playing sound, on a call or holding unsent text never move.
use crate::App;
use serde_json::{json, Value};
use std::time::{SystemTime, UNIX_EPOCH};

pub fn now() -> u64 { SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0) }

impl App {
    fn archive_list(&self) -> Vec<Value> { std::fs::read_to_string(self.profile.join("archive.json")).ok().and_then(|s| serde_json::from_str::<Value>(&s).ok()).and_then(|v| v.as_array().cloned()).unwrap_or_default() }
    fn archive_write(&self, l: &[Value]) {
        let f = self.profile.join("archive.json");
        let _ = std::fs::write(f.with_extension("tmp"), Value::from(l.to_vec()).to_string()).and_then(|_| std::fs::rename(f.with_extension("tmp"), &f));
    }
    /// Days before an unused tab moves to the Archive; 0 means never.
    fn archive_days(&self) -> u64 { self.settings.borrow()["archiveDays"].as_u64().unwrap_or(3) }

    /// Called now and then: move tabs nobody has opened for a while.
    pub fn archive_old(&self) {
        let days = self.archive_days();
        if days == 0 { return; }
        let cut = now().saturating_sub(days * 86_400);
        let old: Vec<u32> = self.tabs.borrow().iter().filter(|t| !self.on_screen(t.id) && t.used.get() > 0 && t.used.get() < cut && self.guard(t).is_none() && !t.url.borrow().is_empty() && !t.url.borrow().starts_with("flanker://")).map(|t| t.id).collect();
        if old.is_empty() { return; }
        let mut l = self.archive_list();
        for id in old {
            let Some(t) = self.tab(id) else { continue };
            l.insert(0, json!({ "url": *t.url.borrow(), "title": *t.title.borrow(), "icon": *t.icon.borrow(), "when": now(), "used": t.used.get() }));
            self.close(id);
        }
        l.truncate(500);
        self.archive_write(&l);
    }

    /// `list`, `open:index`, `remove:index`, `clear`.
    pub fn archive_command(&self, value: &str) {
        let (act, arg) = value.split_once(':').unwrap_or((value, ""));
        let mut l = self.archive_list();
        let i: usize = arg.parse().unwrap_or(usize::MAX);
        match act {
            "open" if i < l.len() => { let x = l.remove(i); self.archive_write(&l); if let Some(u) = x["url"].as_str() { self.open(Some(u), true); } }
            "remove" if i < l.len() => { l.remove(i); self.archive_write(&l); }
            "clear" => { l.clear(); self.archive_write(&l); }
            _ => {}
        }
        let shown: Vec<Value> = self.archive_list().into_iter().map(|mut x| { if let Some(o) = x.as_object_mut() { o.remove("icon"); } x }).collect();
        self.tell(json!({ "archive": { "items": shown, "days": self.archive_days() } }));
    }
}

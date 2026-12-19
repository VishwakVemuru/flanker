//! Spaces: groups of tabs, each with its own cookies and sign-ins (a separate WebView2 profile), so a work
//! account and a personal account can be signed in at the same time. The first Space uses the main profile.
use crate::{archive, App};
use serde_json::{json, Value};

const COLORS: &[&str] = &["#0A84FF", "#30D158", "#FF9F0A", "#BF5AF2", "#FF375F", "#64D2FF", "#FFD60A"];

impl App {
    pub fn load_spaces(&self) {
        let l: Vec<Value> = std::fs::read_to_string(self.profile.join("spaces.json")).ok().and_then(|s| serde_json::from_str::<Value>(&s).ok()).and_then(|v| v.as_array().cloned()).unwrap_or_default();
        *self.spaces.borrow_mut() = if l.is_empty() { vec![json!({ "id": "", "name": "Personal", "color": COLORS[0] })] } else { l };
    }
    fn save_spaces(&self) {
        let f = self.profile.join("spaces.json");
        let _ = std::fs::write(f.with_extension("tmp"), Value::from(self.spaces.borrow().clone()).to_string()).and_then(|_| std::fs::rename(f.with_extension("tmp"), &f));
    }
    /// The WebView2 profile a Space's tabs use; empty for the main one.
    pub fn space_profile(space: &str) -> String { if space.is_empty() { String::new() } else { format!("space-{space}") } }

    /// `switch:id`, `new:name`, `rename:id:name`, `delete:id`.
    pub fn space_command(&self, value: &str) {
        let (act, arg) = value.split_once(':').unwrap_or((value, ""));
        match act {
            "switch" => self.switch_space(arg),
            "new" => {
                let name = arg.trim();
                if name.is_empty() { return; }
                let id = format!("{:x}", archive::now() ^ (self.spaces.borrow().len() as u64 * 7919));
                let color = COLORS[self.spaces.borrow().len() % COLORS.len()];
                self.spaces.borrow_mut().push(json!({ "id": id, "name": name.chars().take(30).collect::<String>(), "color": color }));
                self.save_spaces();
                self.switch_space(&id);
            }
            "rename" => {
                let (id, name) = arg.split_once(':').unwrap_or((arg, ""));
                if let Some(s) = self.spaces.borrow_mut().iter_mut().find(|s| s["id"] == id) { if !name.trim().is_empty() { s["name"] = json!(name.trim().chars().take(30).collect::<String>()); } }
                self.save_spaces(); self.changed();
            }
            "delete" if !arg.is_empty() => {
                // its tabs close; the main Space can never be deleted
                let gone: Vec<u32> = self.tabs.borrow().iter().filter(|t| *t.space.borrow() == arg).map(|t| t.id).collect();
                if *self.space.borrow() == arg { self.switch_space(""); }
                for id in gone { self.close(id); }
                self.spaces.borrow_mut().retain(|s| s["id"] != arg);
                self.save_spaces(); self.changed();
            }
            _ => {}
        }
    }

    pub fn switch_space(&self, id: &str) {
        if !self.spaces.borrow().iter().any(|s| s["id"] == id) { return; }
        if *self.space.borrow() == id { return; }
        self.split.set(None);
        *self.space.borrow_mut() = id.to_string();
        // back to the tab you used last in that Space, or a new one there
        let last = self.tabs.borrow().iter().filter(|t| *t.space.borrow() == id).max_by_key(|t| t.used.get()).map(|t| t.id);
        match last { Some(t) => self.show(t), None => { self.open(None, true); } }
        self.changed();
    }
}

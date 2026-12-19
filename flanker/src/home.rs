//! The new-tab Home: a daily photo from Wikimedia Commons (freely licensed, credited on screen) and, only
//! when you name a city, the weather from Open-Meteo. Neither needs an account; nothing about you is sent.
use crate::{app, App};
use serde_json::{json, Value};
use std::{path::PathBuf, sync::Mutex, time::Duration};
use windows::Win32::{Foundation::*, UI::WindowsAndMessaging::*};

pub const WM_HOME: u32 = WM_APP + 4;
pub const HOST: &str = "flanker-home.example";
static INBOX: Mutex<Vec<Value>> = Mutex::new(Vec::new());
const UA: &str = "FlankerBrowser/0.4 (new tab photo)";

/// Reading a JSON answer without turning on another library feature.
trait Json { fn read_json(self) -> std::result::Result<Value, String>; }
impl Json for ureq::Body { fn read_json(mut self) -> std::result::Result<Value, String> { let s = self.read_to_string().map_err(|e| e.to_string())?; serde_json::from_str(&s).map_err(|e| e.to_string()) } }
fn agent() -> ureq::Agent { ureq::Agent::config_builder().timeout_global(Some(Duration::from_secs(40))).user_agent(UA).build().into() }
fn post(hwnd: isize, v: Value) { INBOX.lock().unwrap().push(v); unsafe { let _ = PostMessageW(Some(HWND(hwnd as _)), WM_HOME, WPARAM(0), LPARAM(0)); } }
pub fn folder(profile: &std::path::Path) -> PathBuf { profile.join("home") }

impl App {
    /// `photo`, `weather:city|c`, `own:<base64 jpeg or png>`, `ownclear`.
    pub fn home_command(&self, value: &str) {
        let dir = folder(&self.profile);
        let _ = std::fs::create_dir_all(&dir);
        let hwnd = self.hwnd.0 as isize;
        let (act, arg) = value.split_once(':').unwrap_or((value, ""));
        match act {
            "photo" => {
                // one photo a day, kept on disk; asking again the same day costs nothing
                let today = today();
                let meta = dir.join(format!("photo-{today}.json"));
                if let Ok(s) = std::fs::read_to_string(&meta) { if let Ok(v) = serde_json::from_str::<Value>(&s) { return self.tell(json!({ "photo": v })); } }
                let key = std::fs::read_to_string(dir.join("unsplash-key.txt")).unwrap_or_default().trim().to_string();
                std::thread::spawn(move || {
                    let v = (if key.is_empty() { Err(String::new()) } else { unsplash(&dir, &today, &key) }).or_else(|_| daily_photo(&dir, &today)).unwrap_or_else(|e| json!({ "error": e }));
                    if v.get("error").is_none() { let _ = std::fs::write(&meta, v.to_string()); }
                    post(hwnd, json!({ "photo": v }));
                });
            }
            // a new key or "show another photo": forget today's choice
            "key" => { let _ = std::fs::write(dir.join("unsplash-key.txt"), arg.trim()); for e in std::fs::read_dir(&dir).into_iter().flatten().flatten() { if e.file_name().to_string_lossy().starts_with("photo-") { let _ = std::fs::remove_file(e.path()); } } self.home_command("photo"); }
            "next" => { for e in std::fs::read_dir(&dir).into_iter().flatten().flatten() { if e.file_name().to_string_lossy().starts_with("photo-") { let _ = std::fs::remove_file(e.path()); } } self.home_command("photo"); }
            "hasKey" => self.tell(json!({ "hasKey": dir.join("unsplash-key.txt").exists() && !std::fs::read_to_string(dir.join("unsplash-key.txt")).unwrap_or_default().trim().is_empty() })),
            // where you are, from Windows' location service: `here:lat,lon|c`
            "here" => {
                let (pos, unit) = arg.split_once('|').unwrap_or((arg, "c"));
                let v: Vec<f64> = pos.split(',').filter_map(|x| x.parse().ok()).collect();
                if v.len() != 2 { return; }
                let (lat, lon, unit) = (v[0], v[1], unit.to_string());
                std::thread::spawn(move || post(hwnd, json!({ "weather": forecast(lat, lon, None, &unit).unwrap_or_else(|e| json!({ "error": e })) })));
            }
            "weather" => {
                let (city, unit) = arg.split_once('|').unwrap_or((arg, "c"));
                let (city, unit) = (city.trim().to_string(), unit.to_string());
                if city.is_empty() { return; }
                std::thread::spawn(move || post(hwnd, json!({ "weather": weather(&city, &unit).unwrap_or_else(|e| json!({ "error": e, "city": city })) })));
            }
            "own" => {
                use base64::Engine as _;
                if let Ok(b) = base64::engine::general_purpose::STANDARD.decode(arg) {
                    if b.len() < 25 << 20 { let n = format!("own-{}.img", std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0));
                        for e in std::fs::read_dir(&dir).into_iter().flatten().flatten() { if e.file_name().to_string_lossy().starts_with("own-") { let _ = std::fs::remove_file(e.path()); } }
                        if std::fs::write(dir.join(&n), b).is_ok() { self.tell(json!({ "own": format!("https://{HOST}/{n}") })); } }
                }
            }
            "ownclear" => { for e in std::fs::read_dir(&dir).into_iter().flatten().flatten() { if e.file_name().to_string_lossy().starts_with("own-") { let _ = std::fs::remove_file(e.path()); } } }
            _ => {}
        }
    }
    pub fn home_inbox(&self) { for v in std::mem::take(&mut *INBOX.lock().unwrap()) { self.tell(v); } }
}

fn today() -> String {
    // local date without a time-zone library: Windows' own clock
    let t = unsafe { windows::Win32::System::SystemInformation::GetLocalTime() };
    format!("{:04}-{:02}-{:02}", t.wYear, t.wMonth, t.wDay)
}

/// Today's Picture of the Day, or the most recent landscape-shaped photo before it.
fn daily_photo(dir: &std::path::Path, today: &str) -> std::result::Result<Value, String> {
    let ag = agent();
    let (y, m, d): (i32, u32, u32) = { let p: Vec<&str> = today.split('-').collect(); (p[0].parse().unwrap_or(2026), p[1].parse().unwrap_or(1), p[2].parse().unwrap_or(1)) };
    let mut day = days(y, m, d);
    for _ in 0..10 {
        let (y, m, d) = civil(day);
        day -= 1;
        let feed: Value = match ag.get(&format!("https://api.wikimedia.org/feed/v1/wikipedia/en/featured/{y}/{m:02}/{d:02}")).call() { Ok(r) => r.into_body().read_json().map_err(|e| e.to_string())?, Err(e) => return Err(e.to_string()) };
        let i = &feed["image"];
        let (w, h) = (i["image"]["width"].as_f64().unwrap_or(0.0), i["image"]["height"].as_f64().unwrap_or(0.0));
        let orig = i["image"]["source"].as_str().unwrap_or("").split('?').next().unwrap_or("").to_string();
        let thumb = i["thumbnail"]["source"].as_str().unwrap_or("").split('?').next().unwrap_or("").to_string();
        let lower = orig.to_lowercase();
        // photos only, wide enough to fill a screen
        if !(lower.ends_with(".jpg") || lower.ends_with(".jpeg")) || w < 1600.0 || h > w * 0.85 { continue; }
        let url = if w > 1920.0 { match thumb.rfind('/') { Some(k) if thumb[k..].contains("px-") => { let tail = &thumb[k + 1..]; let rest = &tail[tail.find("px-").map(|x| x + 3).unwrap_or(0)..]; format!("{}/1920px-{}", &thumb[..k], rest).replace("thumb.wikimedia.org", "upload.wikimedia.org") } _ => orig.clone() } } else { orig.clone() };
        let mut bytes = vec![];
        let r = ag.get(&url).call().map_err(|e| e.to_string())?;
        use std::io::Read;
        r.into_body().into_with_config().limit(30 << 20).reader().read_to_end(&mut bytes).map_err(|e| e.to_string())?;
        if bytes.len() < 50_000 { continue; }
        let name = format!("photo-{today}.jpg");
        // older photos make room for today's
        for e in std::fs::read_dir(dir).into_iter().flatten().flatten() { let n = e.file_name().to_string_lossy().to_string(); if n.starts_with("photo-") && !n.contains(today) { let _ = std::fs::remove_file(e.path()); } }
        std::fs::write(dir.join(&name), bytes).map_err(|e| e.to_string())?;
        let title = i["title"].as_str().unwrap_or("").trim_start_matches("File:").rsplit_once('.').map(|x| x.0).unwrap_or("").replace('_', " ");
        let author = i["artist"]["text"].as_str().unwrap_or("").lines().map(str::trim).filter(|l| !l.is_empty()).collect::<Vec<_>>().join(" ");
        return Ok(json!({ "src": format!("https://{HOST}/{name}"), "title": title, "author": author, "license": i["license"]["type"], "page": i["file_page"], "via": "Wikimedia Commons", "viaLink": "https://commons.wikimedia.org/wiki/Commons:Picture_of_the_day" }));
    }
    Err("No suitable photo in the last ten days".into())
}

fn weather(city: &str, unit: &str) -> std::result::Result<Value, String> {
    let ag = agent();
    let q: String = city.bytes().map(|b| if b.is_ascii_alphanumeric() { (b as char).to_string() } else { format!("%{b:02X}") }).collect();
    let g: Value = ag.get(&format!("https://geocoding-api.open-meteo.com/v1/search?count=1&name={q}")).call().map_err(|e| e.to_string())?.into_body().read_json().map_err(|e| e.to_string())?;
    let p = &g["results"][0];
    let (Some(lat), Some(lon)) = (p["latitude"].as_f64(), p["longitude"].as_f64()) else { return Err("City not found".into()) };
    forecast(lat, lon, p["name"].as_str(), unit)
}

fn forecast(lat: f64, lon: f64, name: Option<&str>, unit: &str) -> std::result::Result<Value, String> {
    let ag = agent();
    // the place's name, from OpenStreetMap, when we only know the position
    let place = match name { Some(n) => n.to_string(), None => ag.get(&format!("https://nominatim.openstreetmap.org/reverse?format=jsonv2&zoom=10&lat={lat:.2}&lon={lon:.2}")).call().ok().and_then(|r| r.into_body().read_json().ok()).map(|v| { let a = &v["address"]; a["city"].as_str().or(a["town"].as_str()).or(a["village"].as_str()).or(a["municipality"].as_str()).or(a["state_district"].as_str()).or(a["county"].as_str()).or(a["state"].as_str()).unwrap_or("").to_string() }).unwrap_or_default() };
    let u = if unit == "f" { "&temperature_unit=fahrenheit" } else { "" };
    let f: Value = ag.get(&format!("https://api.open-meteo.com/v1/forecast?latitude={lat}&longitude={lon}&current=temperature_2m,weather_code,is_day&daily=temperature_2m_max,temperature_2m_min,weather_code&forecast_days=5&timezone=auto{u}")).call().map_err(|e| e.to_string())?.into_body().read_json().map_err(|e| e.to_string())?;
    Ok(json!({ "city": place, "temp": f["current"]["temperature_2m"], "code": f["current"]["weather_code"], "day": f["current"]["is_day"], "hi": f["daily"]["temperature_2m_max"][0], "lo": f["daily"]["temperature_2m_min"][0], "days": f["daily"], "unit": unit }))
}

// days since 1970-01-01 and back, for stepping through dates
fn days(y: i32, m: u32, d: u32) -> i64 { let y = if m <= 2 { y - 1 } else { y } as i64; let era = y.div_euclid(400); let yoe = y - era * 400; let mp = (m as i64 + 9) % 12; let doy = (153 * mp + 2) / 5 + d as i64 - 1; let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy; era * 146097 + doe - 719468 }
fn civil(z: i64) -> (i32, u32, u32) { let z = z + 719468; let era = z.div_euclid(146097); let doe = z - era * 146097; let yoe = (doe - doe / 1460 + doe / 36524 - doe / 146096) / 365; let y = yoe + era * 400; let doy = doe - (365 * yoe + yoe / 4 - yoe / 100); let mp = (5 * doy + 2) / 153; let d = (doy - (153 * mp + 2) / 5 + 1) as u32; let m = if mp < 10 { mp + 3 } else { mp - 9 } as u32; ((if m <= 2 { y + 1 } else { y }) as i32, m, d) }

/// A landscape photo from Unsplash, with the credit and links Unsplash asks for.
fn unsplash(dir: &std::path::Path, today: &str, key: &str) -> std::result::Result<Value, String> {
    let ag = agent();
    let v: Value = ag.get("https://api.unsplash.com/photos/random?orientation=landscape&content_filter=high&topics=bo8jQKTaE0Y,6sMVjTLSkeQ").header("Authorization", &format!("Client-ID {key}")).header("Accept-Version", "v1").call().map_err(|e| e.to_string())?.into_body().read_json().map_err(|e| e.to_string())?;
    let raw = v["urls"]["raw"].as_str().ok_or("Unsplash sent no photo")?;
    let url = format!("{raw}{}w=1920&q=85&fm=jpg&fit=max", if raw.contains('?') { "&" } else { "?" });
    let mut bytes = vec![];
    use std::io::Read;
    ag.get(&url).call().map_err(|e| e.to_string())?.into_body().into_with_config().limit(30 << 20).reader().read_to_end(&mut bytes).map_err(|e| e.to_string())?;
    // Unsplash counts a use of the photo through this address
    if let Some(d) = v["links"]["download_location"].as_str() { let _ = ag.get(d).header("Authorization", &format!("Client-ID {key}")).call(); }
    let name = format!("photo-{today}.jpg");
    for e in std::fs::read_dir(dir).into_iter().flatten().flatten() { let n = e.file_name().to_string_lossy().to_string(); if n.starts_with("photo-") && n != name { let _ = std::fs::remove_file(e.path()); } }
    std::fs::write(dir.join(&name), bytes).map_err(|e| e.to_string())?;
    let utm = "utm_source=flanker&utm_medium=referral";
    let place = v["location"]["name"].as_str().filter(|s| !s.is_empty()).or(v["alt_description"].as_str()).unwrap_or("").to_string();
    Ok(json!({ "src": format!("https://{HOST}/{name}"), "title": place, "author": v["user"]["name"], "authorLink": format!("{}?{utm}", v["user"]["links"]["html"].as_str().unwrap_or("https://unsplash.com")), "page": format!("{}?{utm}", v["links"]["html"].as_str().unwrap_or("https://unsplash.com")), "via": "Unsplash", "viaLink": format!("https://unsplash.com/?{utm}") }))
}

pub fn inbox() { if let Some(a) = app() { a.home_inbox(); } }

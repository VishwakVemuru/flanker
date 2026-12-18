//! Turns our filter lists into what the Mac version needs: Apple content-blocker rules (Safari's engine
//! blocks with these) and the page scripts that keep YouTube free of ads.
use adblock::{lists::{FilterSet, ParseOptions}, resources::PermissionMask};
use std::{fs, path::Path};

fn main() {
    let lists = Path::new("lists");
    let out = Path::new("../mac/Resources");
    fs::create_dir_all(out.join("rules")).unwrap();
    let man: serde_json::Value = serde_json::from_str(&fs::read_to_string(lists.join("manifest.json")).unwrap()).unwrap();
    let mut set = FilterSet::new(true);
    for m in man.as_array().unwrap() {
        let text = fs::read(lists.join(m["file"].as_str().unwrap())).unwrap();
        let opts = ParseOptions { permissions: PermissionMask::from_bits(m["perm"].as_u64().unwrap_or(0) as u8), ..Default::default() };
        set.add_filter_list(String::from_utf8_lossy(&text).into_owned(), opts);
    }
    let (rules, _skipped) = set.into_content_blocking().expect("conversion");
    // WebKit takes at most 150,000 rules per list
    for e in fs::read_dir(out.join("rules")).unwrap().flatten() { let _ = fs::remove_file(e.path()); }
    let mut n = 0;
    for (i, part) in rules.chunks(140_000).enumerate() { fs::write(out.join("rules").join(format!("rules-{i}.json")), serde_json::to_string(part).unwrap()).unwrap(); n += 1; }
    // scriptlets and hiding for YouTube, worked out once by the same engine the Windows version uses
    let engine = adspike::load_engine(lists);
    let mut js = String::new();
    for u in ["https://www.youtube.com/watch?v=x", "https://m.youtube.com/watch?v=x", "https://music.youtube.com/"] {
        let r = engine.url_cosmetic_resources(u);
        js.push_str(&format!("// {u}\n{}\n", r.injected_script));
    }
    fs::write(out.join("youtube.js"), js).unwrap();
    println!("{} rules in {n} files, youtube.js {} bytes", rules.len(), fs::metadata(out.join("youtube.js")).unwrap().len());
}

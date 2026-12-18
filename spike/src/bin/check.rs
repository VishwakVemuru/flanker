use adblock::request::Request;
fn main() {
    let t = std::time::Instant::now();
    let e = adspike::load_engine(std::path::Path::new("lists"));
    println!("engine built in {:?}; serialized {} KB", t.elapsed(), e.serialize().len() / 1024);
    for u in ["https://www.youtube.com/watch?v=dQw4w9WgXcQ", "https://example.com/"] {
        let r = e.url_cosmetic_resources(u);
        println!("{u}: script {} bytes, {} hide selectors, {} procedural", r.injected_script.len(), r.hide_selectors.len(), r.procedural_actions.len());
        if u.contains("youtube") {
            std::fs::create_dir_all("logs").ok();
            std::fs::write("logs/youtube-injected.js", &r.injected_script).unwrap();
        }
    }
    for (u, k) in [("https://googleads.g.doubleclick.net/pagead/id", "xhr"), ("https://www.youtube.com/pagead/adview?x=1", "xhr"), ("https://www.youtube.com/s/player/base.js", "script")] {
        let r = e.check_network_request(&Request::new(u, "https://www.youtube.com/", k, "GET").unwrap());
        println!("{u}: matched={} redirect={}", r.filter.is_some() && r.exception.is_none(), r.redirect.is_some());
    }
}

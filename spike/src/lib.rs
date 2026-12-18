use adblock::{lists::{FilterSet, ParseOptions}, resources::{PermissionMask, Resource}, Engine};
use std::{fs, path::Path};

/// Build the engine from ./lists using Brave's own per-list permission masks.
pub fn load_engine(dir: &Path) -> Engine { load_engine_with(dir, dir) }

/// Lists from `dir`, scriptlet resources from `res` (updated lists live apart from the shipped resources).
pub fn load_engine_with(dir: &Path, res: &Path) -> Engine {
    let man: serde_json::Value = serde_json::from_str(&fs::read_to_string(dir.join("manifest.json")).expect("run tools/fetch_lists.py first")).unwrap();
    let mut set = FilterSet::new(false);
    for m in man.as_array().unwrap() {
        let text = fs::read(dir.join(m["file"].as_str().unwrap())).unwrap();
        let opts = ParseOptions { permissions: PermissionMask::from_bits(m["perm"].as_u64().unwrap_or(0) as u8), ..Default::default() };
        set.add_filter_list(String::from_utf8_lossy(&text).into_owned(), opts);
    }
    // Flanker's own few rules, on top of the public lists
    set.add_filter_list(EXTRAS.to_string(), ParseOptions::default());
    let mut engine = Engine::new_with_filter_set(set);
    let res: Vec<Resource> = serde_json::from_str(&fs::read_to_string(res.join("resources-full.json")).unwrap()).unwrap();
    engine.use_resources(res);
    engine
}

/// Annoyances the public lists miss. Google shows every non-Chrome browser a "Choose Chrome" panel.
pub const EXTRAS: &str = "google.*##g-bottom-sheet[aria-describedby=\"promo_desc_id\"]\ngoogle.*##g-bottom-sheet[aria-labelledby=\"promo_label_id\"]\n";

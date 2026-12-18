"""Download Brave's default desktop filter lists + scriptlet resources into ./lists."""
import json, pathlib, urllib.request, concurrent.futures as cf
BASE = "https://raw.githubusercontent.com/brave/adblock-resources/master/"
out = pathlib.Path(__file__).resolve().parent.parent / "lists"
out.mkdir(exist_ok=True)
def get(u):
    return urllib.request.urlopen(urllib.request.Request(u, headers={"User-Agent": "Mozilla/5.0"}), timeout=90).read()
(out / "resources.json").write_bytes(get(BASE + "dist/resources.json"))
jobs = []
for c in json.loads(get(BASE + "filter_lists/list_catalog.json")):
    plats = c.get("platforms") or []
    if not c.get("default_enabled") or (plats and "WINDOWS" not in [p.upper() for p in plats]):
        continue
    for s in c["sources"]:
        jobs.append((s["url"], c.get("permission_mask") or 0, s.get("format", "Standard"), c["title"]))
def one(i_j):
    i, (u, perm, fmt, title) = i_j
    name = f"{i:02d}-{u.rsplit('/', 1)[1]}"
    try:
        (out / name).write_bytes(get(u)); return dict(file=name, perm=perm, format=fmt, title=title, url=u)
    except Exception as e:
        print("FAILED", u, e)
with cf.ThreadPoolExecutor(8) as ex:
    man = [m for m in ex.map(one, enumerate(jobs)) if m]
(out / "manifest.json").write_text(json.dumps(man, indent=1))
print(len(man), "of", len(jobs), "lists;", sum((out / m["file"]).stat().st_size for m in man) // 1024, "KB")

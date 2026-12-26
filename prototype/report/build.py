"""PROTOTYPE for issue #34, never merged.

Three layouts of the gdarch report on teklondike's real data, switchable with
?variant=, in one offline file. Run: python3 prototype/report/build.py
Reads teklondike.json (written by gdarch with GDARCH_DUMP) and ./vendor.
"""
import json
import pathlib
import tomllib

here = pathlib.Path(__file__).parent
raw = json.loads((here / "teklondike.json").read_text())
project = pathlib.Path.home() / "workspace/teklondike"
config = tomllib.loads((project / "gdarch.toml").read_text())

files = [f for f in raw["files"] if not f["test"]]
tests = {f["path"] for f in raw["files"] if f["test"]}
index = {f["path"]: i for i, f in enumerate(files)}

# One entry per file pair: [from, to, [[mechanism, count, first line, inferred]]]
pairs = {}
for source, line, target, mechanism, inferred in raw["deps"]:
    if source in index and target in index:
        kinds = pairs.setdefault((index[source], index[target]), {})
        entry = kinds.setdefault(mechanism, [0, line, True])
        entry[0] += 1
        entry[1] = min(entry[1], line)
        entry[2] = entry[2] and inferred
deps = [[a, b, [[m, *v] for m, v in sorted(k.items())]] for (a, b), k in sorted(pairs.items())]

layers = config["rules"].get("layer-dependency", {}).get("layers", [])


def layer(path):
    """The layer whose entry is the deepest prefix of `path`."""
    best = (-1, None)
    for entry in layers:
        for prefix in entry["paths"]:
            if path == prefix or path.startswith(prefix + "/"):
                best = max(best, (len(prefix), entry["name"]), key=lambda b: b[0])
    return best[1]


violations = []
for v in raw["violations"]:
    related = sorted({(r[0], r[2]) for r in v["related"] if r[2]})
    targets = [t for t in index if f"`{t}`" in v["message"]] if v["rule"] == "forbidden-use" else []
    violations.append(
        {
            "rule": v["rule"], "error": v["error"], "path": v["path"], "line": v["line"],
            "message": v["message"], "members": v["members"], "baselined": v["baselined"],
            "builtin": v["builtin"], "test": v["path"] in tests,
            "pairs": [[index[a], index[b]] for a, b in related if a in index and b in index],
            "to": targets[0] if targets else None,
        }
    )

data = {
    "name": "TeKlondike : MagiK Solitaire",
    "godot": raw["godot"],
    "tests": len(tests),
    "files": [[f["path"], f["loc"], layer(f["path"])] for f in files],
    "deps": deps,
    "flows": [f for f in raw["flows"] if f["from"] in index and f["to"] in index],
    "main": raw["main"],
    "autoloads": [[n, p.removeprefix("res://")] for n, p in raw["autoloads"]],
    "buses": raw["buses"],
    "tangles": [[index[f] for f in t if f in index] for t in raw["tangles"]],
    "tanglesNoClassRef": [[index[f] for f in t if f in index] for t in raw["tanglesNoClassRef"]],
    "violations": violations,
    "unresolved": [[u["from"], u["line"], u["mechanism"], u["target"]] for u in raw["unresolved"] if u["from"] in index],
    "unresolvedInTests": sum(u["from"] in tests for u in raw["unresolved"]),
    "ports": config["rules"].get("port-only-use", {}).get("ports", []),
}
text = json.dumps(data, ensure_ascii=False, separators=(",", ":")).replace("<", "\\u003c")
page = (here / "page.html").read_text()
vendor = "\n".join(f"<script>{(here / 'vendor' / n).read_text()}</script>" for n in ("cytoscape.min.js", "cytoscape-dagre.min.js"))
for marker, value in (
    ("/*CSS*/", (here / "page.css").read_text()),
    ("<!--VENDOR-->", vendor),
    ("/*DATA*/", text),
    ("/*JS*/", (here / "page.js").read_text()),
):
    page = page.replace(marker, value, 1)
out = here / "gdarch-report.html"
out.write_text(page)
print(out, f"{out.stat().st_size // 1024} KiB, data {len(text) // 1024} KiB")

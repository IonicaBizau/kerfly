"""Packs the icons of Font Awesome Free into clipart/icons.tsv, which Kerfly reads.

    npm pack @fortawesome/fontawesome-free     (then unpack the file)
    python scripts/make_icons.py path/to/package
"""
import json, pathlib, re, shutil, sys

package = pathlib.Path(sys.argv[1])
out = pathlib.Path(__file__).parent.parent / "clipart"
icons = json.loads((package / "metadata/icon-families.json").read_text(encoding="utf8"))

# categories.yml only holds lists of icons and a label for each category.
groups, key = {}, None
for line in (package / "metadata/categories.yml").read_text(encoding="utf8").splitlines():
    if m := re.match(r"^([\w-]+):$", line):
        key = m[1]
        groups[key] = {"label": key, "icons": []}
    elif m := re.match(r"^ +- (.+)$", line):
        groups[key]["icons"].append(m[1].strip("'\""))
    elif m := re.match(r"^ +label: (.+)$", line):
        groups[key]["label"] = m[1].strip("'\"")

rows = []
for id, q in icons.items():
    for style, d in q["svgs"].get("classic", {}).items():
        path = d["path"] if isinstance(d["path"], str) else " ".join(d["path"])
        cats = ["Logos"] if style == "brands" else [g["label"] for g in groups.values() if id in g["icons"]] or ["Other"]
        words = [str(w) for w in q.get("search", {}).get("terms", [])] + q.get("aliases", {}).get("names", []) + [id.replace("-", " ")]
        name = q["label"] + (" (outline)" if style == "regular" else "")
        row = [f"{style}/{id}", name, "|".join(cats), " ".join(dict.fromkeys(words)).lower(), str(d["width"]), str(d["height"]), path]
        assert not any(c in t for t in row for c in "\t\r\n") and '"' not in path, id
        rows.append(row)
rows.sort(key=lambda r: (r[0].startswith("brands/"), r[1].lower()))
(out / "icons.tsv").write_text("\n".join("\t".join(r) for r in rows), encoding="utf8", newline="\n")
shutil.copyfile(package / "LICENSE.txt", out / "ICONS-LICENSE.txt")
print(len(rows), "icons,", sum(r[2] == "Logos" for r in rows), "of them logos;", (out / "icons.tsv").stat().st_size // 1000, "kB")

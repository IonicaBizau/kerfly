"""Collects the licence texts of all libraries in the program: python scripts/licences.py > assets/LIBRARIES.txt"""
import collections, glob, json, os, re, subprocess, sys

targets = ["x86_64-pc-windows-msvc", "aarch64-apple-darwin", "x86_64-apple-darwin", "x86_64-unknown-linux-gnu"]
used = {}
for t in targets:
    m = json.loads(subprocess.run(["cargo", "metadata", "--format-version", "1", "--locked", "--filter-platform", t], capture_output=True, check=True).stdout)
    nodes = {n["id"]: n for n in m["resolve"]["nodes"]}
    todo, seen = [m["resolve"]["root"]], set()
    while todo:
        i = todo.pop()
        if i in seen:
            continue
        seen.add(i)
        # Tools for testing and building are not part of the program.
        todo += [d["pkg"] for d in nodes[i]["deps"] if any(k["kind"] is None for k in d["dep_kinds"])]
    used |= {p["id"]: p for p in m["packages"] if p["id"] in seen and p["source"]}

texts, bare = collections.defaultdict(list), []
for p in sorted(used.values(), key=lambda p: (p["name"], p["version"])):
    d = os.path.dirname(p["manifest_path"])
    files = sorted(f for f in glob.glob(d + "/*") if re.match(r"(?i)(licen[sc]e|copying|notice|copyright|unlicense)", os.path.basename(f)) and os.path.isfile(f))
    name = f'{p["name"]} {p["version"]} ({p["license"] or "see its text"})'
    # Where there is a choice, one licence is enough. MIT is the shortest.
    mit = [f for f in files if "mit" in os.path.basename(f).lower()]
    if mit and " AND " not in (p["license"] or ""):
        files = mit[:1] + [f for f in files if "notice" in os.path.basename(f).lower()]
    if not files:
        bare.append(f'{name}\n    {", ".join(p["authors"]) or "its authors"}\n    {p["repository"] or ""}')
    for f in files:
        t = "\n".join(l.rstrip() for l in open(f, encoding="utf8", errors="replace").read().strip().splitlines())
        texts[t].append(name)
out = ["Kerfly is built with these libraries. Thank you to everybody who made them."]
for t, names in texts.items():
    out.append("-" * 80 + "\n" + "\n".join(dict.fromkeys(names)) + "\n\n" + t)
if bare:
    out.append("-" * 80 + "\nThese name their licence without a copy of its text:\n\n" + "\n".join(bare))
sys.stdout.buffer.write(("\n\n".join(out) + "\n").encode())
print(len(used), "libraries,", len(texts), "texts,", len(bare), "without a text", file=sys.stderr)

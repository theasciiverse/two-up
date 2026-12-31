#!/usr/bin/env python3
"""Collects the license texts of every crate that is linked into the program
for one target, from the sources cargo has downloaded.

    python3 asciiverse/licenses.py TARGET OUT.txt
"""
import json
import pathlib
import re
import subprocess
import sys

target, out = sys.argv[1:3]
meta = json.loads(subprocess.run(
    ["cargo", "metadata", "--format-version", "1", "--locked", "--filter-platform", target],
    check=True, capture_output=True, encoding="utf-8").stdout)
packages = {p["id"]: p for p in meta["packages"]}
nodes = {n["id"]: n for n in meta["resolve"]["nodes"]}
root = next(p["id"] for p in meta["packages"] if p["name"] == "two-up")

seen, todo = set(), [root]
while todo:
    node = todo.pop()
    if node in seen:
        continue
    seen.add(node)
    todo += [d["pkg"] for d in nodes[node]["deps"]
             if any(kind["kind"] is None for kind in d["dep_kinds"])]

parts, texts, without = [], {}, []
for package in sorted((packages[i] for i in seen), key=lambda p: (p["name"], p["version"])):
    if package["name"] == "two-up":
        continue
    name = f"{package['name']} {package['version']}"
    folder = pathlib.Path(package["manifest_path"]).parent
    files = [f for f in sorted(folder.iterdir()) if f.is_file()
             and re.match(r"(?i)(un)?licen[sc]e|copying|copyright|notice", f.name)]
    parts.append(f"{name}: {package['license'] or 'see its text'}"
                 f"{'  ' + package['repository'] if package['repository'] else ''}")
    if not files:
        without.append(name)
    for file in files:
        text = file.read_text(encoding="utf-8", errors="replace").replace("\r\n", "\n").strip()
        texts.setdefault(text, []).append(f"{name} ({file.name})")

assert len(parts) > 10, len(parts)
with open(out, "w", encoding="utf-8", newline="\n") as f:
    f.write("Crates linked into Two-up, with their licenses.\n\n" + "\n".join(parts) + "\n")
    if without:
        f.write("\nWithout a license file of their own; the license named above applies:\n"
                + "\n".join(without) + "\n")
    for text, names in texts.items():
        f.write("\n" + "=" * 78 + "\n" + "\n".join(names) + "\n\n" + text + "\n")
print(len(parts), "crates,", len(texts), "texts,", len(without), "without a file")

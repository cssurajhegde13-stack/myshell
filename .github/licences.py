"""Collects the licences of everything that is built into the program: licences.py <output file>"""
import json
import pathlib
import subprocess
import sys

meta = json.loads(subprocess.check_output(["cargo", "metadata", "--format-version", "1", "--locked", "--filter-platform", "x86_64-pc-windows-msvc"]))
fonts = pathlib.Path("crates/compose/fonts")
out = ["MyShell and Smooth are under the GNU GPL, version 3: see LICENSE.txt.\nThis file is about the other work that is built into them.\n"]
for f in sorted(fonts.iterdir()):
    if f.suffix.lower() not in (".ttf", ".otf"):
        out.append(f"===== font: {f.name}\n\n{f.read_text(encoding='utf-8', errors='replace')}")
for p in sorted(meta["packages"], key=lambda p: p["name"]):
    if not p["source"]:
        continue
    folder = pathlib.Path(p["manifest_path"]).parent
    texts = [f.read_text(encoding="utf-8", errors="replace") for f in sorted(folder.iterdir()) if f.is_file() and f.name.lower().startswith(("licen", "copying", "notice", "unlicense"))]
    out.append(f"===== {p['name']} {p['version']}: {p['license'] or 'see below'}\n{p['repository'] or ''}\n\n" + "\n\n".join(texts))
pathlib.Path(sys.argv[1]).write_text("\n\n".join(out), encoding="utf-8")
print(len(out) - 1, "licences")

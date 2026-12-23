#!/usr/bin/env python3
"""Writes THIRD_PARTY_CRATES.md: the licence and notices of every crate that
goes into spectrifex.exe, and of the fonts of fexarium-kit.

    python tools/licenses.py            writes the file
    python tools/licenses.py --check    fails if the file is out of date
"""

import json
import pathlib
import subprocess
import sys

ROOT = pathlib.Path(__file__).resolve().parent.parent
OUT = ROOT / "THIRD_PARTY_CRATES.md"
TARGET = "x86_64-pc-windows-msvc"
PREFIXES = ("LICENSE", "LICENCE", "COPYING", "NOTICE", "UNLICENSE")


def metadata():
    command = ["cargo", "metadata", "--format-version=1", "--locked", "--filter-platform", TARGET]
    return json.loads(subprocess.check_output(command, cwd=ROOT))


def shipped(data):
    """The ids reached from the binary through normal dependencies."""
    nodes = {node["id"]: node for node in data["resolve"]["nodes"]}
    packages = {package["id"]: package for package in data["packages"]}
    start = next(i for i, p in packages.items() if p["name"] == "spectrifex" and p["source"] is None)
    seen, waiting = set(), [start]
    while waiting:
        current = waiting.pop()
        if current in seen:
            continue
        seen.add(current)
        for dep in nodes[current]["deps"]:
            if any(kind["kind"] is None for kind in dep["dep_kinds"]):
                waiting.append(dep["pkg"])
    return [packages[i] for i in seen if packages[i]["source"] is not None]


def notices(folder):
    files = sorted(f for f in folder.iterdir() if f.is_file() and f.name.upper().startswith(PREFIXES))
    return [(f.name, f.read_text(encoding="utf-8", errors="replace").strip()) for f in files]


def is_proc_macro(package):
    return any("proc-macro" in target["kind"] for target in package["targets"])


def document(data):
    crates = sorted(shipped(data), key=lambda p: (p["name"], p["version"]))
    crates = [p for p in crates if not is_proc_macro(p)]
    texts = {}
    rows = []
    for package in crates:
        folder = pathlib.Path(package["manifest_path"]).parent
        found = notices(folder) or notices(folder.parent) or notices(folder.parent.parent)
        for name, text in found:
            texts.setdefault(text, (name, []))[1].append(f"{package['name']} {package['version']}")
        licence = package["license"] or "see its files"
        rows.append(f"| {package['name']} | {package['version']} | {licence} | {package.get('repository') or ''} |")
    fonts = next(p for p in data["packages"] if p["name"] == "fx-assets")
    for name, text in notices(pathlib.Path(fonts["manifest_path"]).parent):
        texts.setdefault(text, (name, []))[1].append("fonts of fexarium-kit")
    parts = [
        "# Third party code and fonts inside spectrifex.exe",
        "",
        "Written by `tools/licenses.py`; do not edit by hand. FFmpeg is in `THIRD_PARTY.md`.",
        "",
        "| Crate | Version | Licence | Source |",
        "|---|---|---|---|",
        *rows,
        "",
        "## Notices",
    ]
    for text, (name, users) in sorted(texts.items(), key=lambda item: (item[1][1][0], item[1][0])):
        parts += ["", f"### {name}: {', '.join(users)}", "", "````text", text, "````"]
    return "\n".join(parts) + "\n"


def main():
    written = document(metadata())
    if "--check" in sys.argv:
        current = OUT.read_text(encoding="utf-8") if OUT.exists() else ""
        sys.exit(0 if current == written else "THIRD_PARTY_CRATES.md is out of date: run tools/licenses.py")
    OUT.write_text(written, encoding="utf-8", newline="\n")
    print(f"{OUT.name}: {len(written)} characters")


if __name__ == "__main__":
    main()

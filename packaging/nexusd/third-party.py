#!/usr/bin/env python3
"""Writes the licences of the Rust crates compiled into nexusd and nexusctl.

Usage: packaging/nexusd/third-party.py OUTFILE

Most of the crates' licences (MIT, BSD, ISC, Apache-2.0) ask that their
notice goes with every copy, binaries included. This reads what the build
itself used: `cargo tree` and `cargo metadata` for the crates, and each crate's own licence
files from cargo's registry. So it needs cargo and the fetched sources, but
no network, and there is no list to keep up to date by hand. Which licences
are allowed at all is deny.toml's to say.
"""

import json
import os
import re
import subprocess
import sys
from collections import defaultdict
from pathlib import Path

ROOTS = ("nexusd", "nexusctl")
NOTICE = re.compile(r"^(licen[cs]e|copying|copyright|notice|unlicense)", re.I)


def metadata(repo):
    host = subprocess.run(["rustc", "-vV"], cwd=repo, check=True, text=True,
                          stdout=subprocess.PIPE).stdout
    host = re.search(r"^host: (.+)$", host, re.M).group(1)
    out = subprocess.run(
        ["cargo", "metadata", "--format-version=1", "--locked", "--offline",
         "--filter-platform", host],
        cwd=repo, check=True, stdout=subprocess.PIPE).stdout
    return json.loads(out)


def linked(repo, meta):
    """The crates in the two binaries, as cargo builds them on this
    machine: not those only a build script or a test uses."""
    tree = subprocess.run(
        ["cargo", "tree", "--locked", "--offline", "-e", "normal",
         "--prefix", "none", "-f", "{p}", *(a for r in ROOTS for a in ("-p", r))],
        cwd=repo, check=True, text=True, stdout=subprocess.PIPE).stdout
    # "name v1.2.3", with "(proc-macro)", "(*)" or a path after it.
    seen = {tuple(line.split()[:2]) for line in tree.splitlines() if line.strip()}
    crates = [p for p in meta["packages"]
              if p["source"] and (p["name"], "v" + p["version"]) in seen]
    if not crates:
        sys.exit("third-party.py: cargo tree named no crates")
    return sorted(crates, key=lambda p: (p["name"], p["version"]))


def notices(package):
    """The crate's licence files, as (name, text)."""
    root = Path(package["manifest_path"]).parent
    files = {f for f in root.iterdir() if f.is_file() and NOTICE.match(f.name)}
    for folder in root.iterdir():
        if folder.is_dir() and NOTICE.match(folder.name):
            files |= {f for f in folder.rglob("*") if f.is_file()}
    if package["license_file"]:
        files.add(root / package["license_file"])
    texts = []
    for f in sorted(files):
        text = f.read_text(encoding="utf-8", errors="replace").strip()
        if text and f.suffix not in (".rs", ".html"):
            texts.append((os.path.relpath(f, root), text))
    return texts


def main():
    if len(sys.argv) != 2:
        sys.exit(__doc__)
    repo = Path(__file__).resolve().parents[2]
    crates = linked(repo, metadata(repo))
    users = defaultdict(list)
    bare = []
    for p in crates:
        found = notices(p)
        for _, text in found:
            # The same text with other line breaks is the same licence.
            users[" ".join(text.split())].append((p, text))
        if not found:
            bare.append(p)

    out = ["Nexus Open is built from the Rust crates below, each under its own licence.",
           "The licence texts follow the list, each once, with the crates it is for.",
           "The Rust standard library is also compiled in: Copyright (c) The Rust",
           "Project Contributors, MIT OR Apache-2.0, https://www.rust-lang.org.",
           "Where a crate offers a choice, Nexus Open takes a permissive one; Slint is",
           "used under its Royalty-free licence 2.0, not the GPL.", ""]
    for p in crates:
        out.append(f"{p['name']} {p['version']}: {p['license'] or 'see its licence file'}"
                   + (f", {p['repository']}" if p["repository"] else ""))
    if bare:
        out += ["", "These crates come with no licence file. They are used under the licence",
                "named, whose text is below with the other crates under it:", ""]
        for p in bare:
            by = ", ".join(re.sub(r"\s*<[^>]*>", "", a) for a in p["authors"])
            out.append(f"{p['name']} {p['version']}: {p['license']}" + (f", by {by}" if by else ""))
    for entries in sorted(users.values(), key=lambda e: (-len(e), e[0][0]["name"])):
        names = sorted({f"{p['name']} {p['version']}" for p, _ in entries})
        out += ["", "=" * 72, ", ".join(names), "=" * 72, "", entries[0][1]]
    Path(sys.argv[1]).write_text("\n".join(out) + "\n", encoding="utf-8")
    print(f"third-party.py: {len(crates)} crates, {len(users)} texts, "
          f"{len(bare)} with no licence file", file=sys.stderr)


if __name__ == "__main__":
    main()

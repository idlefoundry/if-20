#!/usr/bin/env python3
"""Writes THIRD-PARTY-NOTICES.txt: the licences of the works built into the IF-20's
binaries, which their licences ask to accompany every copy. Ported from the CA-72's
scripts/notices.py.

The crates are those `if20-plugin` links (normal dependencies, not build scripts, tests or
procedural macros) on any platform it is released for, with its `standalone-production`
feature (the desktop application's audio and MIDI: cpal, midir and what they use, which the
plug-ins do not link but the installers ship), read from `cargo metadata` and
Cargo.lock, with the licence files each crate ships; a crate that ships none gets its
licence's standard text with its authors. Idle Foundry's own crates under the IF-20's licence
(Apache-2.0, from github.com/idlefoundry: plugin-kit's and arp-contour) are left out.
The Rust standard library, built into every Rust binary, and the macOS Audio Unit's wrapper
(third_party/) follow. Run it after any change to the dependencies, to rust-toolchain.toml or
to the staged wrapper:

    python3 scripts/notices.py           # writes THIRD-PARTY-NOTICES.txt
    python3 scripts/notices.py --check   # fails if the file is out of date (CI)

The installers (packaging/) carry the file, with LICENSE and the wrapper licences, in every
copy.
"""

import hashlib
import json
import os
import re
import subprocess
import sys

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
OUT = os.path.join(ROOT, "THIRD-PARTY-NOTICES.txt")
PLATFORMS = [
    "aarch64-apple-darwin",
    "x86_64-apple-darwin",
    "x86_64-pc-windows-msvc",
    "x86_64-unknown-linux-gnu",
]
# The Audio Unit and VST3 wrappers and what they are built with (third_party/): the
# name, where it is from, its licence, and the files whose text is its notice.
WRAPPERS = [
    ("clap-wrapper 0.16.0", "https://github.com/free-audio/clap-wrapper", "MIT",
     "the Audio Unit and VST3 wrappers", ["third_party/kit/clap-wrapper/LICENSE"]),
    ("CLAP 1.2.6", "https://github.com/free-audio/clap", "MIT",
     "the Audio Unit and VST3 wrappers", ["third_party/kit/clap/LICENSE"]),
    ("{fmt}, as clap-wrapper 0.16.0 vendors it", "https://github.com/fmtlib/fmt", "MIT",
     "the Audio Unit and VST3 wrappers", ["third_party/kit/clap-wrapper/libs/fmt/fmt/format.h"]),
    ("AudioUnitSDK 1.1.0, by Apple", "https://github.com/apple/AudioUnitSDK", "Apache-2.0",
     "the Audio Unit", ["third_party/kit/AudioUnitSDK/LICENSE.txt"]),
    ("Steinberg VST3 SDK v3.8.1_build_84", "https://github.com/steinbergmedia/vst3sdk", "MIT",
     "the VST3 wrapper", ["third_party/vst3sdk-LICENSE.txt"]),
]
LICENCE_FILE = re.compile(r"^(licen[cs]e|copying|notice|unlicense|copyright)", re.I)

MIT = """Copyright (c) {authors}

Permission is hereby granted, free of charge, to any person obtaining a copy of this
software and associated documentation files (the "Software"), to deal in the Software
without restriction, including without limitation the rights to use, copy, modify, merge,
publish, distribute, sublicense, and/or sell copies of the Software, and to permit persons
to whom the Software is furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all copies or
substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR IMPLIED,
INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY, FITNESS FOR A PARTICULAR
PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE AUTHORS OR COPYRIGHT HOLDERS BE LIABLE
FOR ANY CLAIM, DAMAGES OR OTHER LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR
OTHERWISE, ARISING FROM, OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER
DEALINGS IN THE SOFTWARE.
"""


def metadata(platform):
    out = subprocess.check_output(
        [
            "cargo", "metadata", "--format-version", "1", "--locked",
            "--features", "if20-plugin/standalone-production", "--filter-platform", platform,
        ],
        cwd=ROOT,
    )
    return json.loads(out)


def own(p):
    """Idle Foundry's own code under the IF-20's licence: the workspace's crates, plugin-kit's
    crates and arp-contour (from github.com/idlefoundry). The third-party
    crates plugin-kit carries (NIH-plug, baseview, softbuffer, cpal, ...) keep their own
    licences and are listed."""
    src = p.get("source") or ""
    manifest = (p.get("manifest_path") or "").replace("\\", "/")
    if "/third_party/" in manifest:
        return False
    lic = p.get("license") or ""
    return p["name"].startswith("plugin-kit-") or (
        "github.com/idlefoundry/" in src
        and (lic == "Apache-2.0" or lic.startswith("GPL-3.0"))
    )


def linked(meta):
    """The packages `if20-plugin` links, the workspace's own and Idle Foundry's left out."""
    packages = {p["id"]: p for p in meta["packages"]}
    nodes = {n["id"]: n for n in meta["resolve"]["nodes"]}
    workspace = set(meta["workspace_members"])
    roots = [i for i in workspace if packages[i]["name"] == "if20-plugin"]
    seen, stack = set(), list(roots)
    while stack:
        i = stack.pop()
        if i in seen:
            continue
        seen.add(i)
        for dep in nodes[i]["deps"]:
            if not any(k["kind"] is None for k in dep["dep_kinds"]):
                continue
            p = packages[dep["pkg"]]
            if any("proc-macro" in t["kind"] for t in p["targets"]):
                continue
            stack.append(dep["pkg"])
    return [packages[i] for i in seen if i not in workspace and not own(packages[i])]


RUST_MIT = """Copyright (c) The Rust Project Contributors

Permission is hereby granted, free of charge, to any person obtaining a copy of this
software and associated documentation files (the "Software"), to deal in the Software
without restriction, including without limitation the rights to use, copy, modify, merge,
publish, distribute, sublicense, and/or sell copies of the Software, and to permit persons
to whom the Software is furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all copies or
substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR IMPLIED,
INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY, FITNESS FOR A PARTICULAR
PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE AUTHORS OR COPYRIGHT HOLDERS BE LIABLE
FOR ANY CLAIM, DAMAGES OR OTHER LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR
OTHERWISE, ARISING FROM, OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER
DEALINGS IN THE SOFTWARE.
"""


def toolchain():
    """The Rust release rust-toolchain.toml names."""
    with open(os.path.join(ROOT, "rust-toolchain.toml"), encoding="utf-8") as f:
        return re.search(r'^channel\s*=\s*"([^"]+)"', f.read(), re.M).group(1)


def where(p):
    """Where the crate's source is: its repository, or for one Cargo.lock takes from git, the
    repository and the commit."""
    src = p.get("source") or ""
    if src.startswith("git+"):
        url, _, rev = src[4:].partition("#")
        return f"{url.split('?')[0]} at {rev[:12]}"
    return p.get("repository") or ""


def header(path):
    """The licence a source file carries in its first comment (`/* ... */`)."""
    with open(path, encoding="utf-8") as f:
        body = f.read().split("/*", 1)[1].split("*/", 1)[0]
    return "\n".join(l.strip() for l in body.strip("\n").split("\n")).strip("\n") + "\n"


def text(path):
    with open(path, encoding="utf-8", errors="replace") as f:
        lines = f.read().replace("\r\n", "\n").split("\n")
    return "\n".join(l.rstrip() for l in lines).strip("\n") + "\n"


def mit_elected(expr):
    """Whether the crate offers MIT as one choice among others (`A OR B`, or the old `A/B`):
    the plug-in takes it under MIT, and only that licence's notice is due."""
    terms = [t.strip("() ") for t in re.split(r"\s+OR\s+|/", expr)]
    return "MIT" in terms and not re.search(r"\bAND\b", expr)


def licences(p):
    """The crate's licence texts: its files, else its licence's standard text."""
    d = os.path.dirname(p["manifest_path"])
    if p["name"] == "nih_plug":
        d = os.path.join(ROOT, "third_party", "kit", "nih-plug")
    names = sorted(f for f in os.listdir(d) if LICENCE_FILE.match(f) and os.path.isfile(os.path.join(d, f)))
    if p.get("license_file"):
        names.append(os.path.relpath(os.path.join(d, p["license_file"]), d))
    names = list(dict.fromkeys(names))
    expr = p.get("license") or ""
    mit = mit_elected(expr)
    if mit:
        names = [n for n in names if "mit" in n.lower()] or [
            n for n in names if "Permission is hereby granted" in text(os.path.join(d, n))
        ]
    texts = [t for t in (text(os.path.join(d, n)) for n in names) if t.strip()]
    if texts:
        return texts
    if mit or expr == "MIT":
        authors = ", ".join(re.sub(r"\s*<[^>]*>", "", a) for a in p.get("authors") or []) or f"the {p['name']} authors"
        return [MIT.format(authors=authors)]
    sys.exit(f"notices.py: {p['name']} {p['version']} ({expr}) ships no licence file and is not MIT")


def render():
    crates = {}
    for platform in PLATFORMS:
        packages = linked(metadata(platform))
        kit_source, = (p["source"] for p in packages if p["name"] == "baseview")
        for p in packages:
            # The path override changes the library location, not its provenance.
            if p["name"] == "nih_plug":
                p = dict(p, source=kit_source)
            # Equal name/version does not imply equal source or attribution.
            source = p.get("source") or "path+" + os.path.relpath(p["manifest_path"], ROOT)
            crates[(p["name"], p["version"], source)] = p
    groups = {}
    for key in sorted(crates):
        p = crates[key]
        body = "\n\n".join(licences(p))
        digest = hashlib.sha256(body.encode()).hexdigest()
        groups.setdefault(digest, (body, []))[1].append(p)

    out = []
    out.append("THIRD-PARTY NOTICES FOR THE IF-20\n")
    out.append(
        "The IF-20, copyright © 2026 Idle Foundry Ltd., is open-source software licensed\n"
        "under Apache-2.0 (LICENSE; see TRADEMARKS.md); its source is\n"
        "at https://github.com/idlefoundry/if-20, and the code it shares with Idle Foundry's other\n"
        "plug-ins at https://github.com/idlefoundry/plugin-kit and\n"
        "https://github.com/idlefoundry/arp-contour. Its plug-ins are built with the works below,\n"
        "each under its own licence, whose notices follow. The crates are those Cargo.lock names,\n"
        "from crates.io or, where a source is given, the git repository and commit. The macOS\n"
        "Audio Unit and VST3 wrappers wrap the CLAP plug-in in clap-wrapper (MIT), built with\n"
        "the CLAP headers (MIT), Apple's AudioUnitSDK (Apache-2.0), and Steinberg's VST3 SDK\n"
        "3.8+ (MIT). The wrapper, CLAP headers, AudioUnitSDK and nih_plug come from the same\n"
        "plugin-kit revision as baseview, with IF-20's changes in third_party/patches.\n"
        "Written by scripts/notices.py from Cargo.lock: do not edit by hand.\n"
    )
    out.append("CRATES\n")
    for key in sorted(crates):
        p = crates[key]
        expr = p.get("license") or "see below"
        out.append(f"  {p['name']} {p['version']}  ({expr}" + (", used under MIT)" if mit_elected(expr) and expr != "MIT" else ")"))
    out.append("")
    out.append(f"  The Rust standard library, Rust {toolchain()}  (MIT OR Apache-2.0, used under MIT)")
    for name, _, expr, scope, _ in WRAPPERS:
        out.append(f"  {name}  ({expr}; {scope})")
    out.append("")
    for body, members in sorted(groups.values(), key=lambda g: (g[1][0]["name"], g[1][0]["version"])):
        out.append("=" * 78)
        for p in members:
            src = where(p)
            out.append(f"{p['name']} {p['version']}" + (f"  {src}" if src else ""))
        out.append("-" * 78)
        out.append(body)
    out.append("=" * 78)
    out.append(f"The Rust standard library (std, core, alloc and the crates it bundles), Rust {toolchain()}")
    out.append("  https://github.com/rust-lang/rust")
    out.append("-" * 78)
    out.append(RUST_MIT)
    for name, url, _, _, files in WRAPPERS:
        out.append("=" * 78)
        out.append(f"{name}  {url}")
        out.append("-" * 78)
        for f in files:
            path = os.path.join(ROOT, f)
            out.append(header(path) if f.endswith(".h") else text(path))
    return "\n".join(out)


def main():
    notices = render()
    if "--check" in sys.argv[1:]:
        try:
            with open(OUT, encoding="utf-8") as f:
                current = f.read()
        except FileNotFoundError:
            current = ""
        if current != notices:
            sys.exit("THIRD-PARTY-NOTICES.txt is out of date: run python3 scripts/notices.py")
        return
    with open(OUT, "w", encoding="utf-8", newline="\n") as f:
        f.write(notices)


if __name__ == "__main__":
    main()

#!/usr/bin/env python3
"""Stage IF-20's patched sources from the plugin-kit checkout selected by Cargo."""
import json
from pathlib import Path
import shutil
import subprocess
import tempfile

ROOT = Path(__file__).resolve().parents[1]
THIRD = ROOT / "third_party"
DEST = THIRD / "kit"


def kit_sources():
    # The explicit [lib] path lets Cargo resolve the graph before staging.
    meta = json.loads(subprocess.check_output(
        ["cargo", "metadata", "--format-version", "1", "--locked",
         "--features", "if20-plugin/standalone-production"], cwd=ROOT,
    ))
    packages = meta["packages"]
    (derive,) = (p for p in packages if p["name"] == "nih_plug_derive")
    source = derive["source"] or ""
    if not source.startswith("git+https://github.com/idlefoundry/plugin-kit?rev="):
        raise SystemExit("Expected nih_plug_derive from the pinned plugin-kit checkout")
    for p in packages:
        if p["name"].startswith("plugin-kit-") or p["name"] in ("baseview", "softbuffer"):
            if p["source"] != source:
                raise SystemExit(f"Keep {p['name']} and nih_plug_derive at the same plugin-kit revision")
    (nih,) = (p for p in packages if p["name"] == "nih_plug")
    if Path(nih["manifest_path"]).resolve() != THIRD / "nih-plug/Cargo.toml":
        raise SystemExit("Expected one patched nih_plug shared by IF-20 and MIDI Learn")
    return Path(derive["manifest_path"]).parents[2]


def files(tree):
    return {p.relative_to(tree) for p in tree.rglob("*") if p.is_file()}


def main():
    sources = kit_sources()
    # Apply the patches away from Cargo's checkout and the last good build.
    with tempfile.TemporaryDirectory(dir=THIRD) as work:
        stage = Path(work) / "kit"
        for path in ("nih-plug/src", "clap-wrapper", "clap", "AudioUnitSDK"):
            shutil.copytree(sources / path, stage / path)
        shutil.copy2(sources / "nih-plug/LICENSE", stage / "nih-plug")
        # Git for Windows may have checked these files out with CRLF.
        for path in ("nih-plug/src/event_loop.rs", "nih-plug/src/wrapper/clap/wrapper.rs",
                     "clap-wrapper/src/wrapasauv2.cpp",
                     "clap-wrapper/src/detail/auv2/auv2_base_classes.h"):
            target = stage / path
            target.write_bytes(target.read_bytes().replace(b"\r\n", b"\n"))
        subprocess.run(
            ["git", "-c", "core.autocrlf=false", "apply",
             "--directory=" + stage.relative_to(ROOT).as_posix(),
             THIRD / "patches/clap-first-event.patch", THIRD / "patches/event-loop.patch",
             THIRD / "patches/auv2-offline-render.patch"],
            cwd=ROOT, check=True,
        )
        # Repeated bundle and standalone builds can reuse Cargo's compiled library.
        paths = files(stage)
        if paths == files(DEST) and all((stage / p).read_bytes() == (DEST / p).read_bytes() for p in paths):
            return
        previous = Path(work) / "previous"
        if DEST.exists():
            DEST.rename(previous)
        try:
            stage.rename(DEST)
        except OSError:
            if previous.exists():
                previous.rename(DEST)
            raise


if __name__ == "__main__":
    main()

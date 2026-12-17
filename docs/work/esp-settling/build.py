#!/usr/bin/env python3
"""Build the diagnostic with this branch's debug lab and the shared spice kit."""
import os
from pathlib import Path
import subprocess

ROOT = Path(__file__).resolve().parents[3]
if os.getpriority(os.PRIO_PROCESS, 0) != 19:
    raise SystemExit("Run at nice 19 under ionice -c3; see the shared-machine rules.")
os.chdir(ROOT)
env = dict(os.environ, CARGO_BUILD_JOBS="4", CARGO_TARGET_DIR=str(ROOT / "target/convergence"))
subprocess.run(["cargo", "build", "--offline", "-p", "ms20-lab", "--lib"], env=env, check=True)
source = ROOT / "docs/work/esp-settling/measure.rs"
subprocess.run(["rustfmt", "--edition", "2024", str(source)], check=True)
deps = ROOT / "target/convergence/debug/deps"
args = ["rustc", "--edition=2024", str(source), "-L", f"dependency={deps}", "-D", "warnings"]
for name in ["ms20_lab", "plugin_kit_spice", "serde_json"]:
    lib = max(deps.glob(f"lib{name}-*.rlib"), key=lambda p: p.stat().st_mtime)
    args += ["--extern", f"{name}={lib}"]
subprocess.run(args + ["-o", str(ROOT / "target/convergence/esp-settling-measure")], check=True)

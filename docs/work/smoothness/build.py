#!/usr/bin/env python3
"""Build and test the standalone diagnostic against this worktree's debug libraries."""
from pathlib import Path
import os
import subprocess

ROOT = Path(__file__).resolve().parents[3]
if os.getpriority(os.PRIO_PROCESS, 0) != 19:
    raise SystemExit("Run at nice 19 under ionice -c3; see the shared-machine rules.")
os.chdir(ROOT)
env = dict(os.environ, CARGO_BUILD_JOBS="4", CARGO_TARGET_DIR=str(ROOT / "target/convergence"))
subprocess.run(["cargo", "build", "--offline", "-p", "ms20-lab", "--lib"], env=env, check=True)
source = ROOT / "docs/work/smoothness/diagnostic.rs"
subprocess.run(["rustfmt", "--edition", "2024", str(source)], check=True)
deps = ROOT / "target/convergence/debug/deps"
args = ["rustc", "--edition=2024", str(source), "-L", f"dependency={deps}", "-D", "warnings"]
for name in ["ms20_lab", "ms20_circuit", "plugin_kit_spice", "serde_json"]:
    lib = max(deps.glob(f"lib{name}-*.rlib"), key=lambda p: p.stat().st_mtime)
    args += ["--extern", f"{name}={lib}"]
subprocess.run(args + ["-o", str(ROOT / "target/convergence/smoothness-runner")], check=True)
tests = ROOT / "target/convergence/smoothness-tests"
subprocess.run(args + ["--test", "-o", str(tests)], check=True)
subprocess.run([str(tests)], check=True)
subprocess.run(["python3", "-m", "unittest", "discover", "-s", "docs/work/smoothness", "-p", "standins.py", "-v"], check=True)

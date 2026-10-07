#!/usr/bin/env python3
"""Run a lab-emitted input with the actual pinned kit on the Windows machine."""
from pathlib import Path
import subprocess
import sys

phase, label = sys.argv[1:]
if phase != "after" or label not in ["L3q", "L3h", "L4"]:
    raise SystemExit("only the authorised after runs")
root = Path(__file__).resolve().parents[3]
folder = f"{label}-plain-{phase}"
local = root / "docs/work/bjt-ohmic" / folder
subprocess.run([str(root / "target/convergence/bjt-ohmic-runner"), phase, label, "--prepare"], check=True, cwd=root)
remote = rf"C:\Users\idlewile\ms20-runs\bjt-ohmic-20261007\{folder}"
base = r"C:\Users\idlewile\ms20-runs\bjt-ohmic-20261007"
ssh = ["ssh", "-o", "BatchMode=yes", "windows"]
subprocess.run(ssh + [f"if (Test-Path '{remote}') {{ throw 'run exists' }}; New-Item -ItemType Directory -Path '{remote}' | Out-Null"], check=True)
destination = "windows:" + remote.replace("\\", "/") + "/"
for source in [local / "input.cir", Path(__file__).with_name("windows.ps1")]:
    subprocess.run(["scp", str(source), destination], check=True)
(local / "accounted.cmd").write_bytes(b"@echo off\r\npowershell -NoProfile -ExecutionPolicy Bypass -File windows.ps1 -Run \"%CD%\" -KitOwnsLocks\r\n")
subprocess.run(["scp", str(local / "accounted.cmd"), destination], check=True)
step = {"L3q": "5e-7", "L3h": "1e-6", "L4": "2e-6"}[label]
subprocess.run(ssh + [f"$env:HOME=$env:USERPROFILE; & '{base}\\native-runner.exe' '{remote}' '{step}'"], check=True)
subprocess.run(["scp", destination + "*", str(local)], check=True)
subprocess.run([str(root / "target/convergence/bjt-ohmic-runner"), phase, label, "--collect"], check=True, cwd=root)

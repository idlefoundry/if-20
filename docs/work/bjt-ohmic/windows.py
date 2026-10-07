#!/usr/bin/env python3
"""Transport for plugin-kit-spice; Windows also takes its native slots and lock."""
from pathlib import Path
import subprocess
import sys

SSH = ["ssh", "-o", "BatchMode=yes", "-o", "ConnectTimeout=8", "windows"]
if sys.argv[1:] == ["-v"]:
    result = subprocess.run(SSH + [r"C:\Spice64\bin\ngspice_con.exe -v"], check=True)
    raise SystemExit(result.returncode)
if len(sys.argv) != 5 or sys.argv[1:3] != ["-b", "-o"]:
    raise SystemExit("expected plugin-kit-spice batch arguments")
work = Path(sys.argv[4]).resolve().parent
if work.parent.name != "bjt-ohmic" or any(c not in "abcdefghijklmnopqrstuvwxyzABCDEFGHIJKLMNOPQRSTUVWXYZ0123456789-" for c in work.name):
    raise SystemExit("unexpected run path")
remote = rf"C:\Users\idlewile\ms20-runs\bjt-ohmic-20261007\{work.name}"
subprocess.run(SSH + [f"if (Test-Path '{remote}') {{ throw 'run exists' }}; New-Item -ItemType Directory -Path '{remote}' | Out-Null"], check=True)
destination = "windows:" + remote.replace("\\", "/") + "/"
for source in [work / "circuit.cir", Path(__file__).with_suffix(".ps1")]:
    subprocess.run(["scp", str(source), destination], check=True)
subprocess.run(SSH + [f"powershell -NoProfile -ExecutionPolicy Bypass -File '{remote}\\windows.ps1' -Run '{remote}'"], check=True)
subprocess.run(["scp", destination + "*", str(work)], check=True)
account = work / "child-status.txt"
if not account.is_file():
    raise SystemExit("missing remote accounting")
raise SystemExit(int(account.read_text().strip()) != 0)

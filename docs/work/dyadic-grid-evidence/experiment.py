"""Run only D51's prescribed cases, through the same wrapper as D50."""
import importlib.util
import json
import math
import os
from pathlib import Path
import re
import resource
import socket
import subprocess
import sys
import time

ROOT = Path(__file__).resolve().parent
REPO = ROOT.parents[2]
spec = importlib.util.spec_from_file_location(
    "prior", ROOT.parent / "filter-time-evidence/experiment.py")
prior = importlib.util.module_from_spec(spec)
spec.loader.exec_module(prior)
digest, save, raw_summary = prior.digest, prior.save, prior.raw_summary


def run(label):
    if label not in ["L3q", "L3e"]:
        raise ValueError("only the prescribed L3q and conditional L3e are allowed")
    if socket.gethostname() != "lab-linux" or os.nice(0) != 19:
        raise ValueError("run must be on the Linux workstation at nice 19")
    fixture = json.loads((ROOT / "fixture.json").read_text())
    work = ROOT / "cache" / label
    record_path = ROOT / f"{label}.json"
    if record_path.exists():
        raise ValueError("this case has already started; do not repeat it")
    if label == "L3e":
        first = json.loads((ROOT / "L3q.json").read_text())
        if first["status"] != "completed":
            raise ValueError("L3e requires a completed L3q")
        baseline = (ROOT / "cache/L3q/circuit.cir").read_bytes()
        if digest(baseline) != fixture["L3q_executable_sha256"]:
            raise ValueError("prepared L3q deck changed")
        work.mkdir(exist_ok=False)
        tran = f"tran 5.000000000000e-7 {fixture['stop_seconds']:.17e} 0 5.000000000000e-7\n"
        if baseline.count(tran.encode()) != 1:
            raise ValueError("unexpected L3q analysis")
        deck = baseline.replace(tran.encode(), tran.replace("5.000000000000e-7", "2.500000000000e-7").encode())
        (work / "circuit.cir").write_bytes(deck)
    else:
        deck = (work / "circuit.cir").read_bytes()
        if digest(deck) != fixture["L3q_executable_sha256"]:
            raise ValueError("prepared L3q deck changed")
    command = [str(REPO / "scripts/ngspice.sh"), "-b", "-o", "ngspice.log", "circuit.cir"]
    record = {"machine": socket.gethostname(), "status": "running", "case": label,
              "command": command, "executable_deck_sha256": digest(deck),
              "nice": os.nice(0), "stop_seconds": fixture["stop_seconds"],
              "start_utc": time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime())}
    save(record_path, record)
    start = time.monotonic()
    cpu_before = resource.getrusage(resource.RUSAGE_CHILDREN)
    with (ROOT / f"{label}-command.log").open("w") as output:
        result = subprocess.run(command, cwd=work, stdout=output, stderr=subprocess.STDOUT, check=False)
    cpu_after = resource.getrusage(resource.RUSAGE_CHILDREN)
    record.update({"returncode": result.returncode, "wall_seconds": time.monotonic() - start,
                   "child_user_cpu_seconds": cpu_after.ru_utime - cpu_before.ru_utime,
                   "child_system_cpu_seconds": cpu_after.ru_stime - cpu_before.ru_stime,
                   "cpu_basis": "wait4 cumulative child CPU, including wrapper and slot admission"})
    log_bytes = (work / "ngspice.log").read_bytes()
    (ROOT / f"{label}-ngspice.log").write_bytes(log_bytes)
    log = log_bytes.decode()
    collapse = re.search(r"doAnalyses: TRAN:  Timestep too small; time = ([\de.+-]+), timestep = ([\de.+-]+): trouble with ([^\n]+)", log)
    analysis = re.search(r"Total analysis time \(seconds\) = ([\d.]+)", log)
    if not analysis or not math.isfinite(float(analysis[1])) or float(analysis[1]) <= 0 or "ngspice-47 done" not in log:
        raise ValueError("missing simulator identity or analysis counter")
    record.update({"ngspice_total_analysis_seconds": float(analysis[1]),
                   "log_sha256": digest(log_bytes), "raw": raw_summary(work / "plot0.raw")})
    if collapse:
        record.update({"status": "collapsed", "collapse_seconds": float(collapse[1]),
                       "attempted_step_seconds": float(collapse[2]), "element": collapse[3]})
    else:
        if result.returncode != 0 or record["raw"]["reached_seconds"] < fixture["stop_seconds"]:
            raise ValueError("short run without a collapse diagnostic")
        record["status"] = "completed"
    save(record_path, record)
    print(json.dumps(record, indent=2))


if __name__ == "__main__":
    if len(sys.argv) == 2 and sys.argv[1] in ["L3q", "L3e"]:
        run(sys.argv[1])
    else:
        raise SystemExit("Use L3q or L3e (only after L3q completes).")

"""Run only D53's prescribed cases, retaining separate CPU and wall counters."""
import array
import hashlib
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
import tempfile
import unittest

ROOT = Path(__file__).resolve().parent
REPO = ROOT.parents[2]
CASES = ["grid-1MHz", "grid-2MHz", "half-240ms", "note-oscillators", "note-filters"]


def digest(data):
    return hashlib.sha256(data).hexdigest()


def save(path, record):
    path.write_text(json.dumps(record, indent=2, allow_nan=False) + "\n")


def raw_summary(path, expected_variables, step, stop=None):
    data = path.read_bytes()
    header, binary = data.split(b"Binary:\n", 1)
    text = header.decode()
    variables = int(re.search(r"No\. Variables:\s*(\d+)", text)[1])
    points = int(re.search(r"No\. Points:\s*(\d+)", text)[1])
    if variables != expected_variables or points < 4 or len(binary) != 8 * variables * points:
        raise ValueError("short or unexpected raw file")
    values = array.array("d")
    values.frombytes(binary)
    if not all(math.isfinite(value) for value in values):
        raise ValueError("nonfinite raw data")
    stamps = values[::variables]
    if stamps[0] != 0 or any(b <= a or b - a > step * (1 + 1e-8)
                             for a, b in zip(stamps, stamps[1:])):
        raise ValueError("invalid raw timeline or excessive step")
    if stop is not None and stamps[-1] < stop - 1e-12:
        raise ValueError("short transient without a collapse diagnostic")
    return {"saved_points": points, "saved_variables": variables,
            "all_values_finite": True, "reached_seconds": stamps[-1]}


def run(label):
    if label not in CASES or socket.gethostname() != "lab-linux" or os.nice(0) != 19:
        raise ValueError("only prescribed cases on the Linux workstation at nice 19")
    previous = CASES[:CASES.index(label)]
    for name in previous:
        prior = json.loads((ROOT / f"{name}.json").read_text())
        if prior["status"] != "completed":
            raise ValueError("a prior case collapsed or is incomplete; stop")
    if label == "note-filters":
        if not json.loads((ROOT / "note-oscillators-validation.json").read_text())["passes"]:
            raise ValueError("oscillator note validation missing")
    work = ROOT / "cache" / label
    path = ROOT / f"{label}.json"
    if path.exists():
        raise ValueError("case already started; do not repeat it")
    fixture = json.loads((ROOT / f"{label}-fixture.json").read_text())
    deck = (work / "circuit.cir").read_bytes()
    if digest(deck) != fixture["executable_deck_sha256"]:
        raise ValueError("prepared deck changed")
    command = [str(REPO / "scripts/ngspice.sh"), "-b", "-o", "ngspice.log", "circuit.cir"]
    record = {"machine": socket.gethostname(), "case": label, "status": "running",
              "command": command, "executable_deck_sha256": digest(deck),
              "start_utc": time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime()), "nice": os.nice(0)}
    save(path, record)
    before = resource.getrusage(resource.RUSAGE_CHILDREN)
    start = time.monotonic()
    with (ROOT / f"{label}-command.log").open("w") as output:
        result = subprocess.run(command, cwd=work, stdout=output, stderr=subprocess.STDOUT, check=False)
    after = resource.getrusage(resource.RUSAGE_CHILDREN)
    record.update({"returncode": result.returncode, "wall_seconds": time.monotonic() - start,
                   "child_user_cpu_seconds": after.ru_utime - before.ru_utime,
                   "child_system_cpu_seconds": after.ru_stime - before.ru_stime,
                   "cpu_basis": "wait4 cumulative child CPU, including wrapper and slot admission"})
    log_bytes = (work / "ngspice.log").read_bytes()
    (ROOT / f"{label}-ngspice.log").write_bytes(log_bytes)
    log = log_bytes.decode()
    record.update({"log_sha256": digest(log_bytes),
                   "raw_sha256": digest((work / "plot0.raw").read_bytes())})
    counter = re.search(r"Total analysis time \(seconds\) = ([\d.]+)", log)
    if not counter or not math.isfinite(float(counter[1])) or float(counter[1]) <= 0 or "ngspice-47 done" not in log:
        record["status"] = "invalid"
        save(path, record)
        raise ValueError("missing simulator identity or analysis counter")
    record["ngspice_total_analysis_seconds"] = float(counter[1])
    collapse = re.search(r"doAnalyses: TRAN:  Timestep too small; time = ([\de.+-]+), timestep = ([\de.+-]+): trouble with ([^\n]+)", log)
    if collapse:
        record.update({"status": "collapsed", "collapse_seconds": float(collapse[1]),
                       "attempted_step_seconds": float(collapse[2]), "element": collapse[3]})
    elif result.returncode == 0:
        record["status"] = "completed"
    else:
        record["status"] = "invalid"
    try:
        record["raw"] = raw_summary(work / "plot0.raw", fixture["saved_variables"],
            fixture["maximum_step_seconds"],
            fixture["duration_seconds"] if record["status"] == "completed" else None)
    except (ValueError, OSError) as error:
        record["status"] = "invalid"
        record["error"] = str(error)
        save(path, record)
        raise
    save(path, record)
    print(json.dumps(record, indent=2))


class RawValidationTests(unittest.TestCase):
    def test_raw_gate_rejects_nan_short_missing_nonmonotone_and_excessive_steps(self):
        with tempfile.TemporaryDirectory() as directory:
            path = Path(directory) / "plot.raw"
            with self.assertRaises(FileNotFoundError):
                raw_summary(path, 2, 1.)
            header = b"No. Variables: 2\nNo. Points: 4\nBinary:\n"
            valid = [0., 1., 1., 2., 2., 3., 3., 4.]
            path.write_bytes(header + array.array("d", valid).tobytes())
            self.assertEqual(raw_summary(path, 2, 1., 3.)["reached_seconds"], 3.)
            for index, value in [(1, math.nan), (4, 1.), (4, 2.5)]:
                bad = valid.copy()
                bad[index] = value
                path.write_bytes(header + array.array("d", bad).tobytes())
                with self.subTest(index=index, value=value), self.assertRaises(ValueError):
                    raw_summary(path, 2, 1., 3.)
            path.write_bytes(header + array.array("d", valid[:-1]).tobytes())
            with self.assertRaises(ValueError):
                raw_summary(path, 2, 1., 3.)
            path.write_bytes(header + array.array("d", valid).tobytes())
            with self.assertRaises(ValueError):
                raw_summary(path, 2, 1., 4.)
            with self.assertRaises(ValueError):
                raw_summary(path, 3, 1., 3.)


if __name__ == "__main__":
    if len(sys.argv) != 2:
        raise SystemExit("usage: run.py CASE")
    if sys.argv[1] == "test":
        unittest.main(argv=[sys.argv[0]])
    else:
        run(sys.argv[1])

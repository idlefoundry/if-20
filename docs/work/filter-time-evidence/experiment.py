"""Reproduce D49's single shifted fixture without changing the lab or its rungs."""

import array
from decimal import Decimal
import hashlib
import json
import math
import os
from pathlib import Path
import re
import socket
import subprocess
import sys
import tempfile
import time
import unittest

ROOT = Path(__file__).resolve().parent
REPO = ROOT.parents[2]
BASE_HASH = "41b6272552460ab292adb3203ff5ecc4c158bdbfd4520faee7f4c100eac33a2e"
TRAN = "tran 5.000000000000e-7 3.000000000000e-1 0 5.000000000000e-7\n"
SHIFTED_TRAN = TRAN.replace("3.000000000000e-1", "3.200000000000e-1")
DELAY = Decimal("0.02")
SOURCES = ["v_replay_mixed", "v_replay_to_vcf", "v_replay_eg2_vcf"]
PWL = re.compile(r"^(v_replay_\w+[^\n]*PWL\(\n)(.*?)(^\+ \)\n)", re.M | re.S)


def digest(data):
    return hashlib.sha256(data).hexdigest()


def save(path, data):
    path.write_text(json.dumps(data, indent=2) + "\n")


def shift_points(body):
    lines = body.splitlines()
    if len(lines) < 2:
        raise ValueError("short replay")
    result = []
    previous = Decimal(-1)
    for i, line in enumerate(lines):
        prefix, stamp, value = line.split()
        stamp_number, value_number = Decimal(stamp), Decimal(value)
        if (prefix != "+" or not stamp_number.is_finite()
                or not value_number.is_finite() or stamp_number <= previous
                or (i == 0 and stamp_number != 0)):
            raise ValueError("invalid replay")
        previous = stamp_number
        if i == 0:
            result.append(line + "\n")
        # Add in decimal before encoding: every common original knot stays common.
        # The voltage tokens are copied byte for byte, without resampling.
        result.append(f"+ {float(stamp_number + DELAY):.17e} {value}\n")
    return "".join(result)


def prepare(source):
    baseline = source.read_bytes()
    if digest(baseline) != BASE_HASH:
        raise ValueError("baseline executable deck hash differs from D48")
    deck = baseline.decode()
    matches = list(PWL.finditer(deck))
    if [m[1].split()[0] for m in matches] != SOURCES or deck.count(TRAN) != 1:
        raise ValueError("unexpected replay sources or analysis")
    sources = []

    def replace(match):
        shifted = shift_points(match[2])
        old = [line.split() for line in match[2].splitlines()]
        new = [line.split() for line in shifted.splitlines()]
        if new[0] != old[0] or len(new) != len(old) + 1:
            raise ValueError("hold or source length changed")
        for original, delayed in zip(old, new[1:], strict=True):
            if (delayed[2] != original[2]
                    or float(delayed[1]) != float(Decimal(original[1]) + DELAY)):
                raise ValueError("replay changed beyond the specified time shift")
        sources.append({"source": match[1].split()[0], "original_points": len(old),
                        "shifted_points": len(new), "initial_value": old[0][2],
                        "original_points_sha256": digest(match[2].encode()),
                        "shifted_points_sha256": digest(shifted.encode())})
        return match[1] + shifted + match[3]

    shifted = PWL.sub(replace, deck).replace(TRAN, SHIFTED_TRAN)
    unchanged_before = PWL.sub("<replayed sources>\n", deck).replace(TRAN, "<analysis>\n")
    unchanged_after = PWL.sub("<replayed sources>\n", shifted).replace(SHIFTED_TRAN, "<analysis>\n")
    if unchanged_before != unchanged_after:
        raise ValueError("non-replay fixture bytes changed")
    work = ROOT / "cache/shifted"
    work.mkdir(parents=True, exist_ok=False)
    (work / "circuit.cir").write_text(shifted)
    save(ROOT / "fixture.json", {
        "machine": socket.gethostname(), "source_deck": str(source),
        "source_executable_sha256": BASE_HASH, "shifted_executable_sha256": digest(shifted.encode()),
        "delay_seconds": 0.02, "duration_seconds": 0.32,
        "all_other_fixture_bytes_identical": True,
        "all_other_fixture_bytes_sha256": digest(unchanged_before.encode()), "sources": sources,
    })


def raw_summary(path):
    header, binary = path.read_bytes().split(b"Binary:\n", 1)
    text = header.decode()
    variables = int(re.search(r"No\. Variables:\s*(\d+)", text)[1])
    points = int(re.search(r"No\. Points:\s*(\d+)", text)[1])
    if variables != 10 or points < 2 or len(binary) != 8 * variables * points:
        raise ValueError("short or unexpected raw file")
    values = array.array("d")
    values.frombytes(binary)
    if not all(math.isfinite(value) for value in values):
        raise ValueError("nonfinite raw data")
    stamps = values[::variables]
    if stamps[0] != 0 or any(a >= b for a, b in zip(stamps, stamps[1:])):
        raise ValueError("invalid raw timeline")
    return {"sha256": digest(header + b"Binary:\n" + binary), "saved_points": points,
            "saved_variables": variables, "all_values_finite": True,
            "reached_seconds": stamps[-1]}


def run():
    if socket.gethostname() != "lab-linux" or os.nice(0) != 19:
        raise ValueError("run must be on the Linux workstation at nice 19")
    work = ROOT / "cache/shifted"
    record_path = ROOT / "shifted.json"
    if record_path.exists():
        raise ValueError("the single shifted experiment has already been started")
    fixture = json.loads((ROOT / "fixture.json").read_text())
    deck_hash = digest((work / "circuit.cir").read_bytes())
    if deck_hash != fixture["shifted_executable_sha256"]:
        raise ValueError("prepared deck changed")
    command = [str(REPO / "scripts/ngspice.sh"), "-b", "-o", "ngspice.log", "circuit.cir"]
    record = {"machine": socket.gethostname(), "status": "running", "command": command,
              "executable_deck_sha256": deck_hash, "nice": os.nice(0),
              "start_utc": time.strftime("%Y-%m-%dT%H:%M:%SZ", time.gmtime())}
    save(record_path, record)
    start = time.monotonic()
    with (ROOT / "command.log").open("w") as output:
        result = subprocess.run(command, cwd=work, stdout=output, stderr=subprocess.STDOUT, check=False)
    log_bytes = (work / "ngspice.log").read_bytes()
    (ROOT / "ngspice.log").write_bytes(log_bytes)
    log = log_bytes.decode()
    collapse = re.search(r"doAnalyses: TRAN:  Timestep too small; time = ([\de.+-]+), timestep = ([\de.+-]+): trouble with ([^\n]+)", log)
    analysis_seconds = float(re.search(r"Total analysis time \(seconds\) = ([\d.]+)", log)[1])
    if not math.isfinite(analysis_seconds) or analysis_seconds <= 0 or "ngspice-47 done" not in log:
        raise ValueError("missing simulator identity or analysis time")
    record.update({"returncode": result.returncode, "wall_seconds": time.monotonic() - start,
                   "ngspice_total_analysis_seconds": analysis_seconds,
                   "timing_basis": "ngspice rusage counter; process CPU was not separately metered",
                   "log_sha256": digest(log_bytes),
                   "raw": raw_summary(work / "plot0.raw")})
    if collapse:
        record.update({"status": "collapsed", "collapse_seconds": float(collapse[1]),
                       "attempted_step_seconds": float(collapse[2]), "element": collapse[3],
                       "prediction": "circuit" if abs(float(collapse[1]) - 0.14503) < 0.0001 else "clock"})
    else:
        if result.returncode != 0 or record["raw"]["reached_seconds"] < 0.32:
            raise ValueError("short run without the expected collapse diagnostic")
        record.update({"status": "completed", "prediction": "completed"})
    save(record_path, record)
    print(json.dumps(record, indent=2))


class ShiftTests(unittest.TestCase):
    def test_shift_holds_initial_value_and_preserves_every_voltage(self):
        shifted = [line.split() for line in shift_points("+ 0 1.23\n+ 0.000001 -4.56\n").splitlines()]
        self.assertEqual([float(line[1]) for line in shifted], [0, 0.02, 0.020001])
        self.assertEqual([line[2] for line in shifted], ["1.23", "1.23", "-4.56"])

    def test_shift_rejects_nan_short_and_nonmonotone_inputs(self):
        for body in ["+ 0 1\n", "+ 0 NaN\n+ 1 2\n", "+ 0 1\n+ NaN 2\n",
                     "+ 0 1\n+ 0 2\n", "+ 1 1\n+ 2 2\n"]:
            with self.subTest(body=body), self.assertRaises(ValueError):
                shift_points(body)

    def test_raw_reader_checks_the_complete_finite_timeline(self):
        with tempfile.TemporaryDirectory() as directory:
            path = Path(directory) / "plot0.raw"
            header = b"No. Variables: 10\nNo. Points: 2\nBinary:\n"
            values = array.array("d", [0.] * 10 + [0.32] + [1.] * 9)
            data = header + values.tobytes()
            path.write_bytes(data)
            result = raw_summary(path)
            self.assertEqual(result["reached_seconds"], 0.32)
            self.assertEqual(result["saved_points"], 2)
            self.assertEqual(result["sha256"], digest(data))

    def test_raw_reader_rejects_nonfinite_short_missing_and_nonmonotone_data(self):
        with tempfile.TemporaryDirectory() as directory:
            path = Path(directory) / "plot0.raw"
            with self.assertRaises(FileNotFoundError):
                raw_summary(path)
            header = b"No. Variables: 10\nNo. Points: 2\nBinary:\n"
            valid = [0.] * 10 + [0.32] + [1.] * 9
            for values in [valid[:-1], valid[:12] + [math.nan] + valid[13:],
                           valid[:10] + [0.] + valid[11:]]:
                path.write_bytes(header + array.array("d", values).tobytes())
                with self.assertRaises(ValueError):
                    raw_summary(path)


if __name__ == "__main__":
    if sys.argv[1:] == ["test"]:
        unittest.main(argv=[sys.argv[0]], verbosity=2)
    elif sys.argv[1:2] == ["prepare"]:
        prepare(Path(sys.argv[2]))
    elif sys.argv[1:] == ["run"]:
        run()
    else:
        raise SystemExit("Use test, prepare BASELINE_DECK, or run.")

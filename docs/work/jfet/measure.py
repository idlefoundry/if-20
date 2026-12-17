"""Read one native binary transient; reject missing, short or nonfinite vectors."""
import array
import csv
import hashlib
import json
import math
from pathlib import Path
import re
import sys


def read(directory):
    data = (directory / "plot0.raw").read_bytes()
    header, binary = data.split(b"Binary:\n", 1)
    header = header.decode()
    assert "Flags: real\n" in header
    count = int(re.search(r"No. Variables: (\d+)", header)[1])
    points = int(re.search(r"No. Points: (\d+)", header)[1])
    names = [line.split()[1] for line in header.split("Variables:\n")[1].splitlines()]
    assert len(names) == count and points >= 2
    values = array.array("d")
    values.frombytes(binary)
    assert len(values) == count * points, "short or extra rawfile data"
    assert all(math.isfinite(v) for v in values), "nonfinite rawfile"
    vectors = {name: values[i::count] for i, name in enumerate(names)}
    time = vectors["time"]
    assert all(b > a for a, b in zip(time, time[1:])), "nonmonotonic time"
    return vectors


def measure(directory):
    vectors = read(directory)
    time = vectors["time"]
    deck = (directory / "circuit.cir").read_text()
    log = (directory / "ngspice.log").read_text()
    requested = float(re.search(r"^tran \S+ (\S+)", deck, re.M)[1])
    devices = {}
    all_series = {}
    for name in ("j_keyboard_j23", "j_vco1_q5", "j_vco2_q8", "j_sh_f1"):
        if f"i(@{name}[ig])" not in vectors:
            continue
        terminals = re.search(rf"^{name} (\S+) (\S+) (\S+) ", deck, re.M).groups()
        series = {p + "_amperes": vectors[f"i(@{name}[{p}])"] for p in ("id", "ig", "is")}
        series.update({p + "_volts": vectors[f"v(@{name}[{p}])"] for p in ("vgs", "vgd")})
        for label, node in zip(("drain", "gate", "source"), terminals):
            series[label + "_volts"] = vectors[f"v({node})"] if node != "0" else [0.] * len(time)
        all_series[name] = series
        # A fixed measurement window does not truncate or chunk the simulation.
        first = next(i for i, t in enumerate(time) if t >= time[-1] - 1e-6)
        first = max(1, first)
        gate = series["gate_volts"]
        slopes = [(abs((gate[i] - gate[i-1]) / (time[i] - time[i-1])), time[i])
                  for i in range(first, len(time))]
        fast = max(slopes)
        devices[name] = {
            "terminals": dict(zip(("drain", "gate", "source"), terminals)),
            "last": {key: data[-1] for key, data in series.items()},
            "last_microsecond_ranges": {key: [min(data[first:]), max(data[first:])]
                                         for key, data in series.items()},
            "last_microsecond_maximum_gate_slope_volts_per_second": fast[0],
            "maximum_gate_slope_at_seconds": fast[1],
        }
        with (directory / (name + "-tail.csv")).open("w") as out:
            writer = csv.writer(out, lineterminator="\n")
            writer.writerow(["time_seconds", "step_seconds", *series])
            for i in range(max(1, len(time) - 24), len(time)):
                writer.writerow([time[i], time[i] - time[i-1], *[v[i] for v in series.values()]])
    failures = [line for line in log.splitlines() if re.search(r"timestep too small|Error:|Warning:", line, re.I)]
    def statistic(label, convert):
        return convert(re.search(r"^" + re.escape(label) + r" = (\S+)", log, re.M)[1])

    result = {
        "machine": "lab-linux", "simulator": "ngspice 47",
        "deck_sha256": hashlib.sha256(deck.encode()).hexdigest(),
        "requested_seconds": requested, "saved_points": len(time),
        "accepted_points": statistic("Accepted timepoints", int),
        "rejected_points": statistic("Rejected timepoints", int),
        "reported_analysis_cpu_seconds": statistic("Total analysis time (seconds)", float),
        "last_time_seconds": time[-1], "last_step_seconds": time[-1] - time[-2],
        "minimum_saved_step_seconds": min(b - a for a, b in zip(time, time[1:])),
        "full_coverage": time[-1] >= requested * (1 - 8 * sys.float_info.epsilon),
        "key_contact_last_volts": vectors["v(key_pressed)"][-1],
        "diagnostics": failures, "devices": devices,
    }
    if directory.name == "l2-after":
        original_failure = 0.231021561296756
        index = next(i for i, t in enumerate(time) if t > original_failure) - 1
        series = all_series["j_keyboard_j23"]
        gate = series["gate_volts"]
        result["j23_at_original_failure"] = {
            "target_seconds": original_failure,
            "preceding_native_seconds": time[index],
            "following_native_seconds": time[index + 1],
            "last": {key: data[index] for key, data in series.items()},
            "preceding_native_step_gate_slope_volts_per_second":
                abs((gate[index] - gate[index-1]) / (time[index] - time[index-1])),
        }
        with (directory / "j_keyboard_j23-original-failure.csv").open("w") as out:
            writer = csv.writer(out, lineterminator="\n")
            writer.writerow(["time_seconds", "step_seconds", *series])
            for i in range(max(1, index - 12), min(len(time), index + 13)):
                writer.writerow([time[i], time[i] - time[i-1], *[v[i] for v in series.values()]])
    (directory / "measures.json").write_text(json.dumps(result, indent=2, allow_nan=False) + "\n")
    print(json.dumps({"directory": str(directory), **{k: v for k, v in result.items() if k != "devices"},
                      "device_last_values": {k: v["last"] for k, v in devices.items()}}, indent=2))


if __name__ == "__main__":
    for argument in sys.argv[1:]:
        measure(Path(argument))

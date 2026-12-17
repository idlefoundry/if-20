#!/usr/bin/env python3
"""Compare adjacent, fixed 100 ms windows at each input-cycle boundary."""
from array import array
from bisect import bisect_right
import importlib.util
import json
import math
from pathlib import Path
import sys

ROOT = Path(__file__).resolve().parents[3]
WINDOW_SECONDS = 0.1
INPUT_HZ = 1150
SETTLING_LIMIT_VOLTS = 0.001
spec = importlib.util.spec_from_file_location("native_raw", ROOT / "docs/work/bjt-ohmic/measure.py")
raw = importlib.util.module_from_spec(spec)
spec.loader.exec_module(raw)


def measure(path):
    plot = raw.read_raw(path)
    time = raw.vector(plot, "time")
    volts = raw.vector(plot, "esp_cv_out")
    if len(time) != len(volts) or time[0] != 0 or time[-1] < 2.0:
        raise ValueError("short settling trace")
    if any(b <= a for a, b in zip(time, time[1:])):
        raise ValueError("nonmonotonic time")
    integral = array("d", [0.0])
    for i in range(len(time) - 1):
        integral.append(integral[-1] + (volts[i] + volts[i + 1]) * 0.5 * (time[i + 1] - time[i]))

    def at(t):
        i = bisect_right(time, t) - 1
        if i == len(time) - 1:
            return integral[i]
        dt = t - time[i]
        slope = (volts[i + 1] - volts[i]) / (time[i + 1] - time[i])
        return integral[i] + volts[i] * dt + slope * dt * dt * 0.5

    def mean(a):
        return (at(a + WINDOW_SECONDS) - at(a)) / WINDOW_SECONDS

    pairs = []
    for cycle in range(math.floor((time[-1] - 2 * WINDOW_SECONDS) * INPUT_HZ) + 1):
        start = cycle / INPUT_HZ
        previous, final = mean(start), mean(start + WINDOW_SECONDS)
        pairs.append(dict(previous_start_seconds=start, final_end_seconds=start + 2 * WINDOW_SECONDS,
                          previous_mean_volts=previous, final_mean_volts=final,
                          difference_volts=final - previous))
    # A crossing which reverses at a later window does not establish settling.
    persistent = len(pairs)
    for i in range(len(pairs) - 1, -1, -1):
        if abs(pairs[i]["difference_volts"]) > SETTLING_LIMIT_VOLTS:
            break
        persistent = i
    late = [p for p in pairs if p["previous_start_seconds"] >= 0.2]
    return dict(machine="lab-linux", input_hz=INPUT_HZ, window_seconds=WINDOW_SECONDS,
                settling_limit_volts=SETTLING_LIMIT_VOLTS,
                first_persistent_pair=pairs[persistent] if persistent < len(pairs) else None,
                preceding_pair=pairs[persistent - 1] if persistent else None,
                verified_through_seconds=pairs[-1]["final_end_seconds"],
                pairs_at_100_ms_intervals=[pairs[i] for i in range(0, len(pairs), 115)],
                worst_pair_after_200_ms=max(late, key=lambda p: abs(p["difference_volts"])),
                late_final_mean_minimum_volts=min(p["final_mean_volts"] for p in late),
                late_final_mean_maximum_volts=max(p["final_mean_volts"] for p in late))


if __name__ == "__main__":
    print(json.dumps(measure(sys.argv[1]), indent=2, allow_nan=False))

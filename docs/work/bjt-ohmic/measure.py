#!/usr/bin/env python3
"""Measure native BJT currents and physical timing-capacitor discharge on saved steps."""
from array import array
from bisect import bisect_left, bisect_right
import csv
import json
import math
from pathlib import Path
from statistics import median
import sys
import tempfile
import unittest
from unittest.mock import patch


def read_raw(path):
    data = Path(path).read_bytes()
    marker = b"Binary:\n"
    if marker not in data:
        marker = b"Binary:\r\n"
    head, body = data.split(marker, 1)
    lines = head.decode("ascii").splitlines()
    if "Flags: real" not in lines:
        raise ValueError("expected real binary transient")
    count = int(next(x.split(":", 1)[1] for x in lines if x.startswith("No. Variables:")))
    points = int(next(x.split(":", 1)[1] for x in lines if x.startswith("No. Points:")))
    names = [x.split()[1] for x in lines[lines.index("Variables:") + 1:] if x.strip()]
    if len(names) != count or points < 2 or len(body) != 8 * points * count:
        raise ValueError("short or extra raw input")
    values = array("d")
    values.frombytes(body)
    if sys.byteorder != "little":
        values.byteswap()
    if any(not math.isfinite(x) for x in values):
        raise ValueError("nonfinite raw input")
    return {name: values[i::count] for i, name in enumerate(names)}


def vector(plot, name):
    for key in [name, f"v({name})", f"i({name})"]:
        if key in plot:
            return plot[key]
    raise ValueError(f"missing vector {name}")


def rising(t, v, first, last, level):
    for i in range(first + 1, last):
        if v[i - 1] < level <= v[i]:
            return t[i - 1] + (t[i] - t[i - 1]) * (level - v[i - 1]) / (v[i] - v[i - 1])
    raise ValueError("unresolved discharge crossing")


def resets(t, terminal, current, vp):
    if len(t) < 3 or any(len(v) != len(t) for v in [terminal, current, vp]):
        raise ValueError("short reset vectors")
    if any(not math.isfinite(x) for v in [t, terminal, current, vp] for x in v):
        raise ValueError("nonfinite reset vector")
    if any(b <= a for a, b in zip(t, t[1:])):
        raise ValueError("nonmonotonic saved steps")
    # Capacitor top is +15 V. Its discharge is the upward reset of its bottom,
    # distinct from the transistor emitter ramp because A15's 10 ohms separate them.
    if any(abs(v - 15.0) > 1e-9 for v in vp):
        raise ValueError("wrong capacitor top rail")
    events = []
    for i in range(1, len(t)):
        if not terminal[i - 1] < 11.0 <= terminal[i]:
            continue
        at = rising(t, terminal, i - 1, i + 1, 11.0)
        if at - t[0] < 2e-6 or t[-1] - at < 2e-6:
            continue
        if events and at - events[-1]["at_seconds"] < 100e-6:
            raise ValueError("duplicate or unexpected reset spacing")
        a = bisect_left(t, at - 2e-6)
        b = bisect_right(t, at + 2e-6)
        low = min(terminal[a:i + 1])
        high = max(terminal[i:b])
        if high - low < 4.0:
            raise ValueError("small or unresolved reset excursion")
        t10 = rising(t, terminal, a, b, low + 0.1 * (high - low))
        t90 = rising(t, terminal, a, b, low + 0.9 * (high - low))
        if t90 <= t10:
            raise ValueError("invalid discharge width")
        peak = max(range(a, b), key=lambda j: current[j])
        if current[peak] <= 0.0:
            raise ValueError("unresolved positive collector current")
        step = min(range(a, b - 1), key=lambda j: t[j + 1] - t[j])
        inner = [j for j in range(a, b - 1) if t10 <= t[j] and t[j + 1] <= t90]
        if len(inner) < 2:
            raise ValueError("discharge has too few accepted steps")
        inner_step = min(inner, key=lambda j: t[j + 1] - t[j])
        events.append({
            "at_seconds": at,
            "peak_collector_amps": current[peak],
            "peak_at_seconds": t[peak],
            "rating_ratio_100_ma": current[peak] / 0.1,
            "peak_rating_ratio_200_ma": current[peak] / 0.2,
            "capacitor_before_volts": 15.0 - low,
            "capacitor_after_volts": 15.0 - high,
            "discharge_90_to_10_seconds": t90 - t10,
            "discharge_start_seconds": t10,
            "discharge_end_seconds": t90,
            "smallest_step_around_reset_seconds": t[step + 1] - t[step],
            "smallest_step_at_seconds": t[step],
            "smallest_step_during_discharge_seconds": t[inner_step + 1] - t[inner_step],
        })
    if len(events) < 2:
        raise ValueError("short input or missing repeated resets")
    return events


def summarise(events):
    peak = max(events, key=lambda e: e["peak_collector_amps"])
    smallest = min(events, key=lambda e: e["smallest_step_around_reset_seconds"])
    return {
        "reset_count": len(events),
        "maximum_peak": peak,
        "smallest_step_reset": smallest,
        "median_peak_collector_amps": median(e["peak_collector_amps"] for e in events),
        "median_discharge_seconds": median(e["discharge_90_to_10_seconds"] for e in events),
        "minimum_discharge_seconds": min(e["discharge_90_to_10_seconds"] for e in events),
        "maximum_discharge_seconds": max(e["discharge_90_to_10_seconds"] for e in events),
        "smallest_step_during_discharge_seconds": min(e["smallest_step_during_discharge_seconds"] for e in events),
    }


def measure(work):
    work = Path(work)
    record = json.loads((work / "record.json").read_text())
    plot = read_raw(work / "plot0.raw")
    t = vector(plot, "time")
    reached = record["time_steps"]["reached_seconds"]
    if record["outcome"] not in ["complete", "collapse"] or abs(t[-1] - reached) > 1e-12:
        raise ValueError("unclassified or inconsistent short full-voice input")
    if record["outcome"] == "complete" and abs(t[-1] - 0.3) > 1e-12:
        raise ValueError("short completed full-voice input")
    if t[-1] < 0.120002:
        raise ValueError("short common held-note window")
    result = {"window_seconds": [0.0, reached], "run_outcome": record["outcome"],
              "full_run_passes": record["outcome"] == "complete",
              "reset_neighbourhood_half_width_seconds": 2e-6}
    for oscillator, transistor in [(1, "q3"), (2, "q10")]:
        current = vector(plot, f"@q_vco{oscillator}_{transistor}[ic]")
        events = resets(t, vector(plot, f"vco{oscillator}_timing_terminal"),
                        current, vector(plot, "vp"))
        result[f"vco{oscillator}"] = summarise(events)
        maximum = max(range(len(current)), key=lambda i: current[i])
        result[f"vco{oscillator}"]["maximum_saved_collector_current"] = {
            "amps": current[maximum], "at_seconds": t[maximum],
            "includes_operating_point_and_incomplete_events": True}
        held = [e for e in events if 0.080 <= e["at_seconds"] <= 0.120]
        if len(held) < 20:
            raise ValueError("short steady held-note window")
        result[f"vco{oscillator}"]["held_note_80_to_120_ms"] = summarise(held)
        with (work / f"vco{oscillator}-resets.csv").open("w") as stream:
            writer = csv.DictWriter(stream, fieldnames=list(events[0]))
            writer.writeheader()
            writer.writerows(events)
    (work / "resets.json").write_text(json.dumps(result, indent=2, allow_nan=False) + "\n")
    return result


class ResetTests(unittest.TestCase):
    @staticmethod
    def fixture():
        t = [i * 1e-9 for i in range(310001)]
        v, current = [], []
        for at in t:
            phase = at % 150e-6
            ramp = max(0.0, min(1.0, (phase - 20e-6) / 100e-9))
            v.append(7.5 + 6.0 * ramp if phase < 25e-6 else 7.5)
            current.append(0.4 if 20e-6 <= phase <= 20.1e-6 else 0.0)
        return t, v, current, [15.0] * len(t)

    def test_physical_capacitor_width_native_current_and_steps(self):
        events = resets(*self.fixture())
        self.assertEqual(len(events), 2)
        for event in events:
            self.assertAlmostEqual(event["discharge_90_to_10_seconds"], 80e-9, delta=1e-15)
            self.assertEqual(event["peak_collector_amps"], 0.4)
            self.assertEqual(event["rating_ratio_100_ma"], 4.0)
            self.assertAlmostEqual(event["smallest_step_during_discharge_seconds"], 1e-9, delta=1e-16)

    def test_reject_nan_and_short(self):
        t, v, i, vp = self.fixture()
        v[100] = math.nan
        with self.assertRaises(ValueError):
            resets(t, v, i, vp)
        with self.assertRaises(ValueError):
            resets([0.0, 1e-9], [7.5, 13.5], [0.0, 0.4], [15.0, 15.0])

    def test_reject_missing_current_and_nonmonotonic_steps(self):
        with self.assertRaises(ValueError):
            vector({}, "@q_vco1_q3[ic]")
        t, v, i, vp = self.fixture()
        t[100] = t[99]
        with self.assertRaises(ValueError):
            resets(t, v, i, vp)

    def test_raw_reader_rejects_nonfinite_and_truncated_payload(self):
        head = b"Flags: real\nNo. Variables: 1\nNo. Points: 2\nVariables:\n0 time time\nBinary:\n"
        with tempfile.TemporaryDirectory() as work:
            raw = Path(work) / "input.raw"
            raw.write_bytes(head + array("d", [0.0, math.nan]).tobytes())
            with self.assertRaises(ValueError):
                read_raw(raw)
            raw.write_bytes(head + array("d", [0.0]).tobytes())
            with self.assertRaises(ValueError):
                read_raw(raw)

    def test_short_claimed_completion_cannot_pass(self):
        with tempfile.TemporaryDirectory() as work:
            (Path(work) / "record.json").write_text(json.dumps({
                "outcome": "complete", "time_steps": {"reached_seconds": 0.12}}))
            with patch(__name__ + ".read_raw", return_value={"time": [0.0, 0.12]}):
                with self.assertRaises(ValueError):
                    measure(work)


if __name__ == "__main__":
    if sys.argv[1:] == ["test"]:
        unittest.main(argv=[sys.argv[0]], verbosity=2)
    else:
        for work in sys.argv[1:]:
            print(json.dumps(measure(work), indent=2, allow_nan=False))

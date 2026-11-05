"""Meter one prepared chain-note deck through the shared ngspice wrapper.

Preparation and native-vector validation belong to the chain_note Rust example.
An existing run, including a failure, is never launched a second time.
"""
import importlib.util
import json
from pathlib import Path
import resource
import sys
import time

REPO = Path(__file__).resolve().parents[1]
spec = importlib.util.spec_from_file_location(
    "meter", REPO / "docs/work/filters-l3-evidence/run.py"
)
meter = importlib.util.module_from_spec(spec)
spec.loader.exec_module(meter)


def run(root, label):
    root = root.resolve()
    state_path = root / "experiments.json"
    state = json.loads(state_path.read_text()) if state_path.exists() else {
        "consecutive_unexplained_failures": 0, "events": []
    }
    if state.get("stop"):
        raise RuntimeError("study stopped: " + state["stop"]["reason"])
    if state["consecutive_unexplained_failures"] >= 3:
        raise RuntimeError("three unexplained failures; no further experiment")
    fixture = json.loads((root / f"{label}-fixture.json").read_text())
    if fixture.get("has_audio_and_control") and (
        fixture["control_offset_seconds"] != 0.25e-6
        or fixture["minimum_written_control_audio_separation_seconds"] <= 1e-12
    ):
        raise ValueError("D54 written-deck separation proof is missing")
    for path in root.glob("*.json"):
        old = json.loads(path.read_text())
        if isinstance(old, dict) and old.get("executable_deck_sha256") == fixture["executable_deck_sha256"] and "status" in old:
            raise ValueError("a completed, failed or running deck is never repeated")
    meter.ROOT = root
    meter.REPO = REPO
    meter.CASES = [label]
    before = resource.getrusage(resource.RUSAGE_CHILDREN)
    start = time.monotonic()
    try:
        meter.run(label)
    except BaseException as error:
        # A batch interrupt can skip both write and rusage. Preserve wait4
        # counters even if the shared validator then raises for a missing file.
        after = resource.getrusage(resource.RUSAGE_CHILDREN)
        path = root / f"{label}.json"
        record = json.loads(path.read_text()) if path.exists() else {
            "case": label, "status": "invalid", "executable_deck_sha256": fixture["executable_deck_sha256"]
        }
        if record["status"] == "running":
            record["status"] = "invalid"
        record.setdefault("child_user_cpu_seconds", after.ru_utime - before.ru_utime)
        record.setdefault("child_system_cpu_seconds", after.ru_stime - before.ru_stime)
        record.setdefault("wall_seconds", time.monotonic() - start)
        record.setdefault("cpu_basis", "wait4 cumulative child CPU, including wrapper and slot admission")
        record["validation_exception"] = repr(error)
        record["artifact_presence"] = {name: (root / 'cache' / label / name).exists()
                                       for name in ['circuit.cir', 'ngspice.log', 'plot0.raw']}
        meter.save(path, record)
        raise
    result = json.loads((root / f"{label}.json").read_text())
    if result["status"] != "completed":
        state["events"].append({"experiment": label, "passes": False})
        state["consecutive_unexplained_failures"] += 1
        meter.save(state_path, state)
        raise RuntimeError("recorded collapse or invalid run; stop at this group")


if __name__ == "__main__":
    if len(sys.argv) != 3:
        raise SystemExit("usage: run-chain-note.py EVIDENCE_DIRECTORY LABEL")
    run(Path(sys.argv[1]), sys.argv[2])

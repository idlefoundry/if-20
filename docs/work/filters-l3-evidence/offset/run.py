"""D54's runs reuse the metered wrapper; A gates the entire continuation."""
import importlib.util
import json
from pathlib import Path
import sys

ROOT = Path(__file__).resolve().parent
spec = importlib.util.spec_from_file_location("meter", ROOT.parent / "run.py")
meter = importlib.util.module_from_spec(spec)
spec.loader.exec_module(meter)


def state():
    path = ROOT / "experiments.json"
    if path.exists():
        return json.loads(path.read_text())
    return {"consecutive_unexplained_failures": 0, "events": [],
            "reset_reason": "D54 identifies the old breakpoint mechanism; the new audit starts with A."}


def event(label, passes):
    record = state()
    if record["consecutive_unexplained_failures"] >= 3:
        raise RuntimeError("three experiments without an identified cause; stop")
    if not any(e["experiment"] == label for e in record["events"]):
        record["events"].append({"experiment": label, "passes": passes})
        record["consecutive_unexplained_failures"] = 0 if passes else record["consecutive_unexplained_failures"] + 1
        meter.save(ROOT / "experiments.json", record)
    if record["consecutive_unexplained_failures"] >= 3:
        raise RuntimeError("three experiments without an identified cause; stop")


def run(label):
    allowed = ["cure-L3q", "L3e", "preliminary-control-200k", "preliminary-audio-2MHz",
               "L1", "L3", "L3h", "L5", "L6", "half-L1", "half-L3", "half-L3h", "half-L3q",
               "chosen-control-200k", "chosen-audio-2MHz"]
    if label not in allowed or state()["consecutive_unexplained_failures"] >= 3:
        raise ValueError("unbriefed case or stopped study")
    if label != "cure-L3q" and json.loads((ROOT / "cure-L3q.json").read_text())["status"] != "completed":
        raise ValueError("A must complete before any ladder or grid run")
    fixture = json.loads((ROOT / f"{label}-fixture.json").read_text())
    if fixture["control_offset_seconds"] != 0.25e-6 or fixture["minimum_written_control_audio_separation_seconds"] <= 1e-12:
        raise ValueError("the lead's common offset or knot-separation check is missing")
    for path in ROOT.glob("*.json"):
        old = json.loads(path.read_text())
        if old.get("executable_deck_sha256") == fixture["executable_deck_sha256"] and old.get("status") in ["collapsed", "running", "invalid"]:
            raise ValueError("an identical failed, invalid or running numerical identity is not repeated")
    meter.ROOT = ROOT
    meter.CASES = [label]
    meter.run(label)
    outcome = json.loads((ROOT / f"{label}.json").read_text())
    if outcome["status"] != "completed":
        event("run:" + outcome["executable_deck_sha256"], False)
        raise RuntimeError("case did not complete; retain it without a retry")
    if label == "cure-L3q":
        event("A:" + outcome["executable_deck_sha256"], True)


if __name__ == "__main__":
    if len(sys.argv) != 2:
        raise SystemExit("usage: run.py CASE")
    run(sys.argv[1])

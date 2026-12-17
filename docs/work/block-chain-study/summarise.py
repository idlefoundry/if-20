"""Regenerate the current convergence tables from compact records, without simulations."""
import json
from pathlib import Path

ROOT = Path(__file__).resolve().parent
DOCUMENT = ROOT.parents[1] / "circuit" / "convergence.md"
HISTORY = "<!-- Whole-voice convergence history. -->"


def read(name):
    return json.loads((ROOT / name).read_text())


def number(value, digits=6):
    return "—" if value is None else f"{value:.{digits}f}"


def table(headers, rows):
    return "\n".join([
        "| " + " | ".join(headers) + " |",
        "| " + " | ".join(["---"] * len(headers)) + " |",
        *("| " + " | ".join(map(str, row)) + " |" for row in rows),
    ]) + "\n\n"


study = read("study.json")
text = """# Convergence of the block chain

The current D45 study stops with an incomplete chain. Control timing is proved at L1,
oscillators have an L3 preview but no reference, and filters collapse. Output has no
complete recorded filter input. No default note WAV or final-output comparison exists.
The first two whole-voice studies remain below as history.

All runs use the Linux workstation, ngspice 47, Gear order 2, unchanged device cards and factory trims,
ideal rails, nice 19 and idle I/O priority through plugin-kit-spice's slots and timing lock.
Each simulation has a 1200 CPU-second bound. Analysis time is ngspice's reported CPU time;
wall time includes parsing and slot waits. Group child CPU was not separately measured.
The exact dense decks and native rawfiles remain in the local ignored cache; compact
hashes, solver records, logs and measurements are in `docs/work/block-chain-study`.
Run `python docs/work/block-chain-study/summarise.py` to regenerate this section.

The groups and passive loading approximations are in [block-chain.md](block-chain.md).
Every replay includes every accepted upstream time point with round-trip precision.
The per-group ladder holds the L1 single-VCO upstream runs fixed, including their native
reset jitter. VCO2's mixer level is zero, while both oscillators and the ring stay connected.
This tests a group's response to those recorded inputs; it does not prove a final chain
using different upstream settings or any modulated patch.

D28 holds the previous key until 20 ms and completes release at 20.010 ms. The study key
press is 70.014 ms, held for 120 ms, with a 300 ms total trace. No IC, UIC or oscillator kick
is added. Start guards are checked after the previous release, with the same native
ten-cycle 0.1 percent oscillator limit and 10 ms envelope settling confirmations.

D40 requires both period errors within 58 ppm, every applicable envelope time within
0.1 percent, each of ten harmonics within 0.1 dB and aligned residual at most -60 dB.
Preview requires periods within one cent, residual at most -40 dB and start guards.
Control comparisons use envelope times only. Oscillators use both native ramp periods
and single-VCO `mixed` audio; filters use `lp_out`; output would use `signal_output`.
Audio uses the existing 768 kHz interpolation, 44 kHz low-pass and 96 kHz samples,
twenty measured periods for harmonics and one constant phase offset for aligned residual.
The measurement window is 130.014 to 185.014 ms. All ten errors are tested individually;
tables give their maximum, with full arrays retained in JSON.

## L1 chain against whole voice

Both whole runs finish, but both chain runs stop at filters. The following native period
and envelope results describe the completed prefix. Both whole and chain L1 oscillator
start guards fail, so period and residual differences cannot isolate loading from jitter.

"""
rows = []
for case, validation in study["validation"].items():
    for period in validation["periods"]:
        rows.append([case, period["node"], number(1e3 * period["whole_period_seconds"], 9),
                     number(1e3 * period["chain_period_seconds"], 9), number(period["error_ppm"]),
                     "Fail" if period["error_ppm"] > 58 else "Pass"])
text += table(["Case", "Node", "Whole period, ms", "Chain period, ms", "Error, ppm", "58 ppm"], rows)
rows = []
for case, validation in study["validation"].items():
    times = validation["comparisons"]["control"]["comparison"]["envelope_time_errors_percent"]
    rows.extend([case, node, *(number(v) for v in values)] for node, values in times.items())
text += table(["Case", "Envelope", "Attack error, %", "Decay error, %", "Release error, %"], rows)
audio = study["validation"]["single-vco"]["comparisons"]["oscillators"]["comparison"]
text += (f"The oscillator-stage `mixed` diagnostic has maximum harmonic error "
         f"{max(audio['harmonic_errors_db']):.6f} dB and residual {audio['residual_db']:.6f} dB. "
         "These are not the requested final-output measures. `signal_output` harmonics and "
         "residual are unavailable; missing comparisons cannot validate the cuts.\n\n")
text += "The default cut voltages at 130.014 ms are:\n\n"
rows = [[node, number(v["whole_volts"], 9), number(v["chain_volts"], 9),
         number(v["difference_volts"], 9)]
        for node, v in study["validation"]["plain"]["cut_voltages"].items()]
text += table(["Cut", "Whole, V", "Chain, V", "Chain minus whole, V"], rows)
text += """The exponential-control cut omits the two matched-pair base currents. Its 5.341 uV
shift across R38 in parallel with R40 (98.08 ohm) implies about 54.5 nA of omitted load.
The default range currents and BF 570 independently estimate about 55.2 nA:
`(4.1921 V / (2 * 100 kohm) + 4.1921 V / (4 * 100 kohm)) / 570`. At 25 C,
5.341 uV across the exponential pair corresponds to about 208 ppm of current change,
already above 58 ppm. This identifies a loading limitation, but the failing L1 guards
prevent attributing every measured period error to it. A derived active-input linear load
is a proposal for the lead; it was not implemented or simulated after the stop.

The free-running modulation-generator phase differs between whole and control runs.
Default modulation depths are zero, so the 3.238 V snapshot difference is unused here;
this study cannot approve modulated references. The envelope time differences fit the
0.1 percent target; that does not prove the remaining active loading approximations.

## Group ladder and decisions

| Rung | reltol | trtol | Maximum step, us | Role |
| --- | --- | --- | --- | --- |
| L1 | 1e-3 | 7 | 2 | Candidate |
| L3 | 1e-4 | 1 | 2 | Candidate |
| L3h | 1e-4 | 1 | 1 | Candidate |
| L3q | 1e-4 | 1 | 0.5 | Candidate |
| L3e | 1e-4 | 1 | 0.25 | Baseline |
| L5 | 1e-5 | 1 | 0.5 | Information |
| L6 | 1e-6 | 1 | 0.5 | Information |

L3e is the time-refinement baseline. Its self-comparison cannot choose a setting.
L5 and L6 are informational. Reference candidates also need a half-step proof.

"""
for group in ["control", "oscillators"]:
    data = read(group + "-study.json")
    text += "### " + group.capitalize() + "\n\n"
    rows = []
    for rung, entry in data["rungs"].items():
        comparison = entry["comparison_to_L3e"]["Ok"]
        if group == "control":
            errors = [v for times in comparison["envelope_time_errors_percent"].values()
                      for v in times if v is not None]
            metrics = [number(max(errors))]
        else:
            metrics = [*(number(v) for v in comparison["period_errors_ppm"]),
                       number(max(comparison["harmonic_errors_db"])), number(comparison["residual_db"])]
        eligible = rung not in ["L3e", "L5", "L6"]
        guard = "Pass" if "Ok" in entry["start_guard"] else "Fail"
        rows.append([rung, *metrics, guard,
                     "Pass" if eligible and guard == "Pass" and comparison["reference_pass"] else "No",
                     "Pass" if eligible and guard == "Pass" and comparison["preview_pass"] else "No"])
    metrics = (["Maximum envelope error, %"] if group == "control" else
               ["VCO1 error, ppm", "VCO2 error, ppm", "Maximum harmonic error, dB", "Residual, dB"])
    text += table(["Rung", *metrics, "Guard", "Reference candidate", "Preview candidate"], rows)
text += """Control chooses L1 for envelope timing and preview. Its own 1 us half-step proof
has maximum time error 0.012401 percent, below 0.1 percent, with start guards passing.
Control has no additional target here for free-running modulation-generator phase or DC bias.
Oscillators choose L3 for preview only. Every independent candidate misses the -60 dB
residual target; no reference is selected and no half-step reference proof is added.
L6 meets the residual target but misses VCO2's 58 ppm target and is informational.

### Filters and output

"""
rows = []
for name in ["L1-plain-filters", "L1-filters", "L3-filters", "L3h-filters", "L3q-filters"]:
    record = read(name + "/run.json")
    collapse = record.get("collapse", {}).get("Ok", {})
    rows.append([name, record["status"], number(collapse.get("time_seconds")),
                 "—" if not collapse else f"{collapse['attempted_step_seconds']:.3e}",
                 collapse.get("element", "—")])
text += table(["Run", "Outcome", "Collapse time, s", "Attempted step, s", "Named device"], rows)
text += """Default L1, single-VCO L1 and single-VCO L3 collapsed without an identified cause.
The task's three-experiment stop rule was enacted. L3q was already in flight and also
collapsed; L3h was cancelled at 2026-10-07 22:11:09 UTC, with no final counters or rawfile.
L3e, L5 and L6 were not started. No filter baseline, setting or preview exists.
The named JFET is a diagnostic location, not an established cause. No tolerance,
part, trim or device model was changed in response. Output's entire ladder is unavailable
because it has no complete native upstream filter trace. No half-step proof is possible.

### Cost and native steps

Rejected fraction is rejected / (accepted + rejected). A dash means unavailable,
not zero. Smallest saved steps below are from successful native plots; collapse rows
above report ngspice's attempted step, which is a different quantity.

"""
records = {f"{rung}-{group}": entry["run"]
           for group in ["control", "oscillators"]
           for rung, entry in read(group + "-study.json")["rungs"].items()}
records["L1-half-control"] = read("L1-half-control/run.json")
for name in ["L1-plain-oscillators", "L1-plain-filters", "L1-filters", "L3-filters", "L3q-filters", "L3h-filters"]:
    records[name] = read(name + "/run.json")
for case in ["plain", "single-vco"]:
    records["whole-L1-" + case] = read("whole-L1-" + case + "/settings.json")
rows = []
for name, record in records.items():
    stats = record.get("statistics", {})
    accepted, rejected = stats.get("Accepted timepoints"), stats.get("Rejected timepoints")
    fraction = None if accepted is None else 100 * rejected / (accepted + rejected)
    steps = record.get("time_steps", {}).get("smallest_steps", [])
    rows.append([name, record["status"], number(stats.get("Total analysis time (seconds)"), 3),
                 number(record.get("wall_seconds"), 3), "—" if accepted is None else int(accepted),
                 "—" if rejected is None else int(rejected), number(fraction),
                 "—" if not steps else number(steps[0]["step_seconds"] * 1e12)])
text += table(["Run", "Outcome", "Analysis CPU s", "Wall s", "Accepted", "Rejected", "Rejected %", "Smallest saved step, ps"], rows)
text += """The complete whole runs used 106.172 and 106.413 child CPU seconds. Filter matrix
loading consumed most reported analysis time; the default L1 filter recorded 3,323,623
accepted points before collapse. This cost and the collapse remain unexplained.

The lab constants retain only control's timing reference and the two available group
previews. `CUTS_VALIDATED` remains false; no whole-chain reference or preview is claimed.
The generic chain runner can accept explicit group settings, but the normal 0.5 s held
note with 1 s release tail was not run and a selected-settings note command remains a gap.
The existing whole-voice reference and preview constants remain unproved.

## Checks

Debug `cargo fmt --all -- --check`, `cargo clippy --offline --workspace --all-targets -- -D warnings`
and `REQUIRE_NGSPICE=1 cargo test --offline --workspace` pass in the worker's own target.
The workspace has 154 passing tests and one pre-existing ignored full factory-calibration
rederivation test. All seven new block-chain tests run, including the 2 ms native chain,
cache corruption, native replay, D40 targets and the translated D28 readiness gate.
The initial recording-provenance failure and its correction are recorded in the study README.

"""
old = DOCUMENT.read_text()
history = old.split(HISTORY + "\n", 1)[1] if HISTORY in old else old.replace(
    "# Convergence of the calibrated voice", "# History: convergence of the calibrated whole voice", 1)
DOCUMENT.write_text(text + HISTORY + "\n" + history)

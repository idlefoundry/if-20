"""Offline reader for the retained D67 logging trace; no simulator is run.

Usage: python3 -I extract_eg2_iterates.py NGSPICE_LOG OUT_TSV
Reads only MS20OBS node-convergence records and writes the EG2 ones with
decoded times and values. Fails on a missing file, no records or a NaN.
"""

import math
import re
import sys

FIELD = re.compile(r"(\w[\w-]*)=(\S+)")


def main(log_path: str, out_path: str) -> None:
    rows = []
    with open(log_path, encoding="utf-8", errors="strict") as log:
        for line in log:
            if "kind=node-convergence" not in line:
                continue
            d = dict(FIELD.findall(line))
            values = [float.fromhex(d[k]) for k in ("time", "new", "old", "tol")]
            if not all(math.isfinite(v) for v in values):
                raise SystemExit(f"non-finite value in {line!r}")
            rows.append((d["node"], *values))
    if not rows:
        raise SystemExit("no node-convergence records")
    eg2 = [r for r in rows if r[0].startswith("eg2")]
    with open(out_path, "w", encoding="utf-8") as out:
        out.write("node\ttime_us\tnew_v\told_v\ttol_v\n")
        for node, t, new, old, tol in eg2:
            out.write(f"{node}\t{t * 1e6:.6f}\t{new:.6g}\t{old:.6g}\t{tol:.3g}\n")
    shared = [r for r in eg2 if r[0] == "eg2_shared" and r[1] > 0]
    print(f"all records {len(rows)}; eg2 {len(eg2)}; eg2_shared transient {len(shared)}")
    print(f"eg2_shared transient iterate range {min(r[2] for r in shared):.4f} "
          f"to {max(r[2] for r in shared):.4f} V; first at {min(r[1] for r in shared) * 1e6:.6f} us")


if __name__ == "__main__":
    if len(sys.argv) != 3:
        raise SystemExit(__doc__)
    main(sys.argv[1], sys.argv[2])

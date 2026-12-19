"""Run from the workspace root with two release builds of poly_render.

Pass the path to the reference executable first. Copy poly_render.rs into
the reference tree before building. Both processes read the same calibration.
"""

import argparse
import math
import statistics
import struct
import subprocess
import tempfile
from pathlib import Path


def differences(a, b):
    if len(a) != len(b):
        raise ValueError("render lengths differ")
    if a == b:
        return 0
    return sum((x ^ y).bit_count() for x, y in zip(a, b))


def verify(paths):
    with tempfile.TemporaryDirectory(dir=paths[1].parent) as tmp:
        outputs = []
        for i, exe in enumerate(paths):
            path = Path(tmp) / f"{i}.bin"
            subprocess.run([exe], input=f"matrix {path}\n", text=True, check=True)
            outputs.append(path.read_bytes())
    a, b = outputs
    if not a or len(a) % 8 or differences(a, b):
        raise ValueError("expected nonempty, bit-identical f64 streams")
    # Flip only the low bit of a normal sample in the candidate stream.
    changed = bytearray(b)
    offset = next(i for i in range(0, len(b), 8)
                  if abs(struct.unpack_from("<d", b, i)[0]) > 1e-6)
    changed[offset] ^= 1
    if differences(a, changed) != 1:
        raise ValueError("missed one-bit change")
    print(f"{len(a) // 8} values, 0 differing bits. Detected 1 LSB at sample {offset // 8}.")


def run(exe, case):
    print(*case, file=exe.stdin, flush=True)
    ns, sample = map(int, exe.stdout.readline().split())
    return ns / 1e6, sample


def p95(values):
    return sorted(values)[math.ceil(0.95 * len(values)) - 1]


def compare(a, b, pairs):
    print("Hz mode A_ms B_ms median_gain_% p95_gain_% A_p95_ms B_p95_ms wins")
    for rate in (48000, 96000):
        for route, name in enumerate(("HI", "patched", "LO", "REV2")):
            case = rate, 8, route, 48
            times = []
            for i in range(-1, pairs + 1):  # two warm-up pairs
                order = (a, b) if i % 2 else (b, a)
                results = [run(exe, case) for exe in order]
                (x, sx), (y, sy) = results if i % 2 else results[::-1]
                if sx != sy:
                    raise ValueError(f"final sample differs for {case}")
                if i > 0:
                    times.append((x, y))
            base, head = zip(*times)
            gains = [100 * (x / y - 1) for x, y in times]
            stats = (statistics.median(base), statistics.median(head),
                     statistics.median(gains), p95(gains), p95(base), p95(head))
            print(rate, name, *(round(n, 3) for n in stats),
                  sum(g > 0 for g in gains), flush=True)


def launch(path):
    return subprocess.Popen([path], stdin=subprocess.PIPE, stdout=subprocess.PIPE, text=True)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("builds", nargs=2, type=Path)
    parser.add_argument("--pairs", type=int, default=24)
    parser.add_argument("--matrix", action="store_true")
    args = parser.parse_args()
    paths = [path.resolve(strict=True) for path in args.builds]
    if args.matrix:
        verify(paths)
    elif args.pairs > 0 and args.pairs % 2 == 0:
        with launch(paths[0]) as base, launch(paths[1]) as head:
            compare(base, head, args.pairs)
    else:
        parser.error("use a positive even number of pairs")

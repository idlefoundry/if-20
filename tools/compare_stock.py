"""Run against a stock_frames executable from the parent and one from this tree.

Copy the unchanged example into the parent before building each executable
with cargo build --release -p if20-plugin --example stock_frames.
"""
from subprocess import PIPE, Popen
import sys


def compare(left, right):
    count = total = 0
    for name in left:
        if name != right.readline():
            raise ValueError(f"frame order or size changed at {name!r}")
        drawer, state, width, height = name.split()
        remaining = int(width) * int(height) * 4
        if remaining <= 0:
            raise ValueError(name)
        total += remaining
        while remaining:
            size = min(remaining, 1024 * 1024)
            a, b = left.read(size), right.read(size)
            if len(a) != size or a != b:
                raise ValueError(f"stock pixels changed at {drawer} {state} {width}")
            remaining -= size
        count += 1
    if count != 192 or right.read(1):
        raise ValueError(f"unexpected stream length after {count} frames")
    print(f"{count} equal frames, {total} equal bytes")


if __name__ == "__main__":
    with Popen([sys.argv[1]], stdout=PIPE) as before, Popen([sys.argv[2]], stdout=PIPE) as after:
        compare(before.stdout, after.stdout)
        if before.wait() or after.wait():
            raise SystemExit("stock renderer failed")

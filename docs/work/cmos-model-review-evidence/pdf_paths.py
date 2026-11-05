"""Extract stroked polylines (page coordinates) from one decompressed PDF page stream.

Input: a qpdf --qdf rendition of a hash-pinned source sheet and a page number.
Only path-construction operators and the CTM are interpreted; text is skipped.
Fails on malformed or nonfinite numbers rather than guessing.
"""
import json
import math
import re
import sys

PATH_END = {"S", "s", "f", "F", "f*", "B", "B*", "b", "b*", "n"}


def page_stream(qdf_bytes, page):
    marker = f"%% Contents for page {page}\n".encode()
    start = qdf_bytes.index(marker)
    s = qdf_bytes.index(b"stream\n", start) + len(b"stream\n")
    e = qdf_bytes.index(b"endstream", s)
    return qdf_bytes[s:e].decode("latin-1")


def num(tok):
    v = float(tok)
    if not math.isfinite(v):
        raise ValueError(f"nonfinite operand {tok!r}")
    return v


def mul(a, b):
    return [a[0] * b[0] + a[1] * b[2], a[0] * b[1] + a[1] * b[3],
            a[2] * b[0] + a[3] * b[2], a[2] * b[1] + a[3] * b[3],
            a[4] * b[0] + a[5] * b[2] + b[4], a[4] * b[1] + a[5] * b[3] + b[5]]


def paths(text):
    # Drop text objects so string operands cannot be mistaken for numbers.
    text = re.sub(r"BT.*?ET", " ", text, flags=re.S)
    toks = re.findall(r"\[[^\]]*\]|[^\s\[\]]+", text)
    ctm, stack, ops, cur, sub, out, width = [1, 0, 0, 1, 0, 0], [], [], [], [], [], 1.0
    numre = re.compile(r"^[+-]?(\d+\.?\d*|\.\d+)$")
    for t in toks:
        if numre.match(t):
            ops.append(num(t))
            continue
        if t.lower() in ("nan", "inf", "-inf", "infinity"):
            raise ValueError("nonfinite operand")
        def pt(x, y):
            return (x * ctm[0] + y * ctm[2] + ctm[4], x * ctm[1] + y * ctm[3] + ctm[5])
        if t == "q":
            stack.append((ctm[:], width))
        elif t == "Q":
            ctm, width = stack.pop()
        elif t == "cm":
            if len(ops) < 6:
                raise ValueError("short cm")
            ctm = mul(ops[-6:], ctm)
        elif t == "w" and ops:
            width = ops[-1]
        elif t == "m":
            if sub:
                cur.append(sub)
            sub = [pt(*ops[-2:])]
        elif t == "l":
            sub.append(pt(*ops[-2:]))
        elif t in ("c", "v", "y"):
            sub.append(pt(*ops[-2:]))
        elif t == "h":
            pass
        elif t == "re":
            x, y, w, h = ops[-4:]
            if sub:
                cur.append(sub)
            sub = []
            cur.append([pt(x, y), pt(x + w, y), pt(x + w, y + h), pt(x, y + h)])
        elif t in PATH_END:
            if sub:
                cur.append(sub)
            for p in cur:
                out.append({"op": t, "width": width * abs(ctm[0]), "pts": p})
            cur, sub = [], []
        ops = []
    if stack:
        raise ValueError("unbalanced q/Q")
    return out


if __name__ == "__main__":
    qdf, page = sys.argv[1], int(sys.argv[2])
    with open(qdf, "rb") as f:
        data = f.read()
    json.dump(paths(page_stream(data, page)), sys.stdout)

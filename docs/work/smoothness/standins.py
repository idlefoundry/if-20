#!/usr/bin/env python3
"""Generate diagnostic decks only. Never edits a production file or solver option."""
import argparse
from pathlib import Path
import re
import unittest

ROOT = Path(__file__).resolve().parent
FAMILIES = ("jfet", "bjt", "diode", "mos", "cmos-gate", "opamp", "contact")
VT = 8.617333262e-5 * 298.15


def positive(z, width=0.02):
    return f"(({z})+sqrt(({z})^2+{width**2:.12e}))/2"


def bounded_exp(z):
    # C-infinity ceiling near 40; no overflow or abs/min/max in the evaluator.
    return f"exp((({z})+40-sqrt((({z})-40)^2+1e-4))/2)"


def junction(v, is_, n=1.0):
    return f"{is_:.12e}*({bounded_exp(f'({v})/{n*VT:.12e}')}-1)"


def parsed_models(deck):
    models = {}
    for line in deck.splitlines():
        m = re.match(r"\.model\s+(\S+)\s+(\S+)\s+\((.*)\)", line, re.I)
        if m:
            params = {k.upper(): spice_number(v) for k, v in re.findall(
                r"(\w+)\s*=\s*([-+]?(?:\d+\.?\d*|\.\d+)(?:[eE][-+]?\d+)?[A-Za-z]*)", m[3])}
            models[m[1]] = (m[2].upper(), params)
    return models


def spice_number(value):
    m = re.fullmatch(r"([-+]?(?:\d+\.?\d*|\.\d+)(?:[eE][-+]?\d+)?)([A-Za-z]*)", value)
    if not m:
        raise ValueError("invalid SPICE number")
    scales = {"":1, "t":1e12, "g":1e9, "meg":1e6, "k":1e3, "m":1e-3,
              "u":1e-6, "n":1e-9, "p":1e-12, "f":1e-15}
    return float(m[1]) * scales[m[2].lower()]


def terminal(lines, pin, resistance):
    if resistance > 0:
        internal = pin + "i"
        lines.append(f"R{pin} {pin} {internal} {resistance:.12e}")
        return internal
    return pin


def bjt(name, kind, p):
    lines = [f".subckt SM_{name} c b e"]
    c, b, e = [terminal(lines, n, p.get(r, 0))
               for n, r in [("c", "RC"), ("b", "RB"), ("e", "RE")]]
    sign = -1 if kind == "PNP" else 1
    vf, vr = f"{sign}*v({b},{e})", f"{sign}*v({b},{c})"
    fi, ri = junction(vf, p["IS"]), junction(vr, p["IS"])
    af, ar = p["BF"]/(p["BF"]+1), p["BR"]/(p["BR"]+1)
    lines += [f"Btransport {c} {e} I={{{sign}*({af:.12e}*({fi})-{ar:.12e}*({ri}))}}",
              f"Bbasef {b} {e} I={{{sign}*{1-af:.12e}*({fi})}}",
              f"Bbaser {b} {c} I={{{sign}*{1-ar:.12e}*({ri})}}"]
    for n, a, z, cap in [("be", b, e, p.get("CJE", 0)), ("bc", b, c, p.get("CJC", 0))]:
        if cap:
            lines.append(f"C{n} {a} {z} {cap:.12e}")
    lines += [f".ends SM_{name}"]
    # Ebers-Moll: retains IS, BF, BR and contacts; fixed zero-bias caps.
    # Intentionally omits Early/high-injection and diffusion storage; no fidelity claim.
    return "\n".join(lines) + "\n"


def diode(name, _, p):
    lines = [f".subckt SM_{name} a k"]
    a = terminal(lines, "a", p.get("RS", 0))
    f = junction(f"v({a},k)", p["IS"], p.get("N", 1))
    if "BV" in p:
        f += f"-{p.get('IBV',1e-3):.12e}*{bounded_exp(f'(-v({a},k)-{p["BV"]:.12e})/{VT:.12e}')}"
    lines.append(f"Bjunction {a} k I={{{f}}}")
    if p.get("CJO", 0):
        lines.append(f"Cjunction {a} k {p['CJO']:.12e}")
    lines += [f".ends SM_{name}"]
    return "\n".join(lines) + "\n"


def jfet(name, _, p):
    lines = [f".subckt SM_{name} d g s"]
    d, s = [terminal(lines, n, p.get(r, 0)) for n, r in [("d", "RD"), ("s", "RS")]]
    source = positive(f"v(g,{s})-({p['VTO']:.12e})")
    drain = positive(f"v(g,{d})-({p['VTO']:.12e})")
    lines += [f"Bchannel {d} {s} I={{{p['BETA']:.12e}*(({source})^2-({drain})^2)*(1+{p.get('LAMBDA',0):.12e}*sqrt(v({d},{s})^2+4e-4))}}",
              f"Bgs g {s} I={{{junction(f'v(g,{s})',p['IS'])}}}",
              f"Bgd g {d} I={{{junction(f'v(g,{d})',p['IS'])}}}"]
    for n, end, cap in [("gs", s, p.get("CGS", 0)), ("gd", d, p.get("CGD", 0))]:
        if cap:
            lines.append(f"C{n} g {end} {cap:.12e}")
    lines += [f".ends SM_{name}"]
    return "\n".join(lines) + "\n"


def mos(name, kind, p):
    sign = -1 if kind == "PMOS" else 1
    vt = abs(p["VTO"])
    a = positive(f"{sign}*v(g,s)-{vt:.12e}")
    b = positive(f"{sign}*v(g,d)-{vt:.12e}")
    # W/L=1 in every production CMOS card. Fixed oxide overlap surrogate only.
    c = 3.453e-11 / p.get("TOX", 1e-7) * 1e-12 / 2
    return (f".subckt SM_{name} d g s bulk\n"
            f"Bchannel d s I={{{sign}*{p['KP']/2:.12e}*(({a})^2-({b})^2)*(1+{p.get('LAMBDA',0):.12e}*sqrt(v(d,s)^2+4e-4))}}\n"
            f"Bbodyd bulk d I={{{sign}*({junction(f'{sign}*v(bulk,d)',1e-14)})}}\n"
            f"Bbodys bulk s I={{{sign}*({junction(f'{sign}*v(bulk,s)',1e-14)})}}\n"
            f"Cgs g s {c:.12e}\nCgd g d {c:.12e}\n.ends SM_{name}\n")


def transform(deck, family):
    if family not in FAMILIES:
        raise ValueError("unknown family")
    models = parsed_models(deck)
    replacements, used, lines = {}, set(), []
    if family in ("jfet", "bjt", "diode", "mos"):
        kinds, lead, nodes, generator = {
            "jfet": ({"NJF"}, "J", 3, jfet),
            "bjt": ({"NPN", "PNP"}, "Q", 3, bjt),
            "diode": ({"D"}, "D", 2, diode),
            "mos": ({"NMOS", "PMOS"}, "M", 4, mos),
        }[family]
        replacements = {n: generator(n, k, p) for n, (k, p) in models.items() if k in kinds}
        for line in deck.splitlines():
            tok = line.split()
            if tok and tok[0][0].upper() == lead and len(tok) > nodes+1 and tok[nodes+1] in replacements:
                name = tok[nodes+1]
                used.add(name)
                line = " ".join(["Xsm_"+tok[0], *tok[1:nodes+1], "SM_"+name])
            lines.append(line)
        if not used:
            raise ValueError(f"no {family} references")
    elif family == "cmos-gate":
        # One final, broader CMOS-family diagnostic after the primitive MOS stand-in
        # hit its CPU bound. Keep the original input R/C, leakage and rail diodes;
        # replace the MOS NAND/buffer chain and its internal storage by one smooth
        # Norton gate. Its output resistance and capacitance use the native card's
        # KP/VTO and Cout. This is not a fitted propagation or transistor model.
        p = models["CD4011_N"][1]
        rdrive = 1 / (p["KP"] * (15 - p["VTO"]))
        replacing, retained = False, []
        cout = None
        for line in deck.splitlines():
            tok = line.split()
            if tok and tok[0].lower() == ".subckt" and tok[1] == "CD4011":
                replacing = True
                retained = [line]
            elif replacing and tok and tok[0].lower() == ".ends":
                if cout is None:
                    raise ValueError("missing NAND output capacitance")
                a = ".5*(1+tanh((v(ga,vn)-v(vp,vn)/2)/.1))"
                b = ".5*(1+tanh((v(gb,vn)-v(vp,vn)/2)/.1))"
                retained += [f"Btarget vn out I={{v(vp,vn)*(1-({a})*({b}))/{rdrive:.12e}}}",
                             f"Rdrive out vn {rdrive:.12e}",f"Cout out vn {cout:.12e}",line]
                lines += retained
                used.add("CD4011")
                replacing = False
            elif replacing:
                if tok and tok[0] == "Cout":
                    cout = spice_number(tok[3])
                if tok and tok[0] in ("Ra","Rb","Da"+"hi","Da"+"lo","Db"+"hi","Db"+"lo","Ca","Cb","Raleak","Rbleak"):
                    retained.append(line)
            else:
                lines.append(line)
        if replacing or not used:
            raise ValueError("missing or unfinished NAND card")
    elif family == "opamp":
        current = None
        for line in deck.splitlines():
            tok = line.split()
            if tok and tok[0].lower() == ".subckt":
                current = tok[1]
            if tok and tok[0].lower() == ".ends":
                current = None
            if tok and tok[0] == "Bclamp":
                m = re.search(r"v\(x\)-v\(vp\)\+([^),]+).*v\(vn\)\+([^)-]+)-v\(x\)", line)
                if not m:
                    raise ValueError("unknown amplifier clamp")
                hi = positive(f"v(x)-v(vp)+{m[1]}")
                lo = positive(f"v(vn)+{m[2]}-v(x)")
                line = f"Bclamp x 0 I={{.01*(({hi})-({lo}))}}"
                used.add(current)
            lines.append(line)
    else:
        contacts = set(re.findall(r"\.model\s+(\S+)\s+SW\(", deck, re.I))
        for line in deck.splitlines():
            tok = line.split()
            if tok and tok[0][0].upper() == "S" and len(tok) >= 6 and tok[5] in contacts:
                line = (f"Bsm_{tok[0]} {tok[1]} {tok[2]} I={{v({tok[1]},{tok[2]})*"
                        f"(1e-15+(10-1e-15)*(1+tanh((v({tok[3]},{tok[4]})-2.5)/.005))/2)}}")
                used.add(tok[5])
            lines.append(line)
        if not used:
            raise ValueError("no key contact")
    lines += ["* Diagnostic replacement: " + family]
    for name in sorted(used):
        if name in replacements:
            lines.append(replacements[name])
    return "\n".join(lines) + "\n", sorted(used)


class StandinTests(unittest.TestCase):
    def test_spice_engineering_suffix(self):
        self.assertAlmostEqual(spice_number("100n"),1e-7)
        self.assertAlmostEqual(spice_number("1e-14"),1e-14)
        self.assertEqual(spice_number("2MEG"),2e6)
    def test_one_family_and_options_unchanged(self):
        deck = (ROOT / "L6-vco1-production/input.cir").read_text()
        for family in ("jfet", "bjt", "diode", "opamp"):
            with self.subTest(family=family):
                result, used = transform(deck, family)
                self.assertTrue(used)
                self.assertEqual([s for s in deck.splitlines() if s.startswith(".options")],
                                 [s for s in result.splitlines() if s.startswith(".options")])
                for line in deck.splitlines():
                    prefix = line[:1].upper()
                    untouched = prefix in {"Q", "J", "D", "M", "S"} - {dict(jfet="J", bjt="Q", diode="D", mos="M", opamp="").get(family, "")}
                    if untouched:
                        self.assertIn(line, result.splitlines())

    def test_standins_have_no_hard_behavioral_branches(self):
        models = parsed_models((ROOT / "production-models.txt").read_text())
        for name, (kind, p) in models.items():
            gen = {"NJF":jfet, "NPN":bjt, "PNP":bjt, "D":diode, "NMOS":mos, "PMOS":mos}.get(kind)
            if gen:
                result = gen(name, kind, p)
                self.assertNotRegex(result, r"\b(min|max|abs|if)\(")

    def test_gate_proxy_retains_protection_loading_and_fixture(self):
        deck = (ROOT / "L6-ring-production/input.cir").read_text()
        result, used = transform(deck,"cmos-gate")
        self.assertEqual(used,["CD4011"])
        for line in deck.splitlines():
            if line.startswith(("D","b_fixture_","v_rail_",".options")):
                self.assertIn(line,result.splitlines())
        block = result.split(".subckt CD4011 a b out vp vn\n")[1].split(".ends CD4011")[0]
        self.assertNotRegex(block,r"(?m)^M")
        self.assertIn("Ra a ga",block)
        self.assertIn("Rb b gb",block)
        self.assertIn("Btarget vn out",block)
        self.assertIn("Rdrive out vn",block)

    def test_missing_family_and_unknown_card_fail(self):
        with self.assertRaises(ValueError):
            transform("test\n.options reltol=1e-6\n", "jfet")
        with self.assertRaises(ValueError):
            transform("test\n", "other")


if __name__ == "__main__":
    parser = argparse.ArgumentParser()
    parser.add_argument("section")
    parser.add_argument("family", choices=FAMILIES)
    args = parser.parse_args()
    original = ROOT / f"L6-{args.section}-production/input.cir"
    output = ROOT / f"L6-{args.section}-{args.family}"
    output.mkdir(exist_ok=True)
    result, used = transform(original.read_text(), args.family)
    (output / "standin.cir").write_text(result)
    print(str(output / "standin.cir"), ",".join(used))

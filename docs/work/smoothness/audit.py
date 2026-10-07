#!/usr/bin/env python3
"""Find instantiated model cards and behavioural expressions, including nested cards."""
import json
from pathlib import Path
import re

ROOT = Path(__file__).resolve().parent


def reachable(deck):
    blocks, models, root, current = {}, {}, [], None
    for line in deck.splitlines()[1:]:
        code = line.split("$", 1)[0].strip()
        tok = code.split()
        if not tok or code.startswith("*"):
            continue
        if tok[0].lower() == ".model":
            models[tok[1]] = code
        elif tok[0].lower() == ".subckt":
            current = tok[1]
            blocks[current] = []
        elif tok[0].lower() == ".ends":
            current = None
        elif current:
            blocks[current].append(code)
        else:
            root.append(code)
    cards, expressions, subcircuits = {}, {}, {}

    def visit(lines, path, ancestry):
        for line in lines:
            tok = line.split()
            if not tok or tok[0].startswith("."):
                continue
            lead = tok[0][0].upper()
            instance = path + tok[0]
            if lead == "X":
                model = tok[-1]
                if model not in blocks or model in ancestry:
                    raise ValueError(f"missing or recursive subcircuit {model}")
                subcircuits.setdefault(model, []).append(instance)
                visit(blocks[model], instance + ".", ancestry + [model])
            elif lead in "QD JMS".replace(" ", ""):
                nodes = dict(Q=3, D=2, J=3, M=4, S=4)[lead]
                model = tok[nodes+1]
                if model not in models:
                    raise ValueError(f"missing model {model}")
                cards.setdefault(model, {"card":models[model], "instances":[]})["instances"].append(instance)
            elif lead == "B":
                expressions.setdefault(line, []).append(instance)
    visit(root, "", [])
    return {"native_cards":cards, "behavioural_expressions":expressions, "subcircuits":subcircuits}


if __name__ == "__main__":
    audits = {}
    for p in sorted(ROOT.glob("L6-*-production/input.cir")):
        section = p.parent.name[len("L6-"):-len("-production")]
        audits[section] = reachable(p.read_text())
    (ROOT / "reachable-cards.json").write_text(json.dumps(audits, indent=2) + "\n")
    for section, a in audits.items():
        print(section, ", ".join(a["native_cards"]), "; ", ", ".join(a["subcircuits"]))

"""Copy the three historical decks, adding probes and optionally the qualified cards."""
from pathlib import Path
import sys

ROOT = Path(__file__).resolve().parent
REPO = ROOT.parents[2]
SOURCES = {
    "l2": "docs/work/convergence-driven-study/L2-lp-driven/circuit.cir",
    "d28": "docs/work/convergence-d28/gate/circuit.cir",
    "d29": "docs/work/convergence-d29/gate/circuit.cir",
}


def prepare(stage, library=None):
    assert stage in ("before", "after")
    assert (library is not None) == (stage == "after")
    cards = {}
    if library:
        for line in Path(library).read_text().splitlines():
            if line.startswith((".model J2SK30AO ", ".model J2SK30AGR ")):
                cards[line.split()[1]] = line
        assert len(cards) == 2, "missing generated cards"
        (ROOT / "revised-cards.cir").write_text("\n".join(cards.values()) + "\n")
    for case, source in SOURCES.items():
        deck = (REPO / source).read_text()
        names = ["j_keyboard_j23", "j_vco1_q5", "j_vco2_q8"]
        if case == "d28":
            names.append("j_sh_f1")
        probes = ["v(key_pressed)"]
        for name in names:
            line = next(line for line in deck.splitlines() if line.startswith(name + " "))
            probes.extend("v(" + node + ")" for node in line.split()[1:4] if node != "0")
            probes.extend("@" + name + "[" + field + "]" for field in ("id", "ig", "is", "vgs", "vgd"))
        if cards:
            lines = deck.splitlines()
            for i, line in enumerate(lines):
                if line.startswith(".model ") and line.split()[1] in cards:
                    lines[i] = cards[line.split()[1]]
            deck = "\n".join(lines) + "\n"
        deck = deck.replace(".control\n", ".save " + " ".join(dict.fromkeys(probes)) + "\n.control\n", 1)
        directory = ROOT / (case + "-" + stage)
        directory.mkdir(exist_ok=True)
        (directory / "circuit.cir").write_text(deck)
        changes = "Only save vectors are added." if stage == "before" else "Only save vectors and the two 2SK30A model cards change."
        (directory / "source.txt").write_text(str(REPO / source) + "\nMachine: lab-linux. Simulator: ngspice 47. " + changes + "\n")


if __name__ == "__main__":
    prepare(sys.argv[1], sys.argv[2] if len(sys.argv) == 3 else None)

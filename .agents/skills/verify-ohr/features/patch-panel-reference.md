# Look up patch-panel wiring

## Sub-features

- List panel jacks, directions, and switched normals.
- Retrieve the manual patch recipes as JSON.

## How to get to it (user POV)

Run `ms20-lab jacks` to find a jack and its unpatched signal. Run `ms20-lab manual-patches` to find the documented cable pairs.

## Driving it with ms20-lab

Use the lab Launch and Doctor. Save the tables and check that TOTAL EXT has an input direction and a switched normal from the modulation generator triangle.

```bash
"$app" jacks | tee "$evidence/jacks.md"
test "$(grep -Ec '^\| J[0-9]+ \|' "$evidence/jacks.md")" -eq 35
grep -F '| J3 | MG TRIANGLE OUT | Output | mg_triangle |' "$evidence/jacks.md"
grep -F '| J4 | TOTAL EXT | Input | total_modulation | mg_triangle |' "$evidence/jacks.md"
"$app" manual-patches | tee "$evidence/manual-patches.json"
```

```bash
python3 - "$evidence/manual-patches.json" "$evidence/jacks.md" <<'PY' | tee "$evidence/patch-check.txt"
import json
import sys
from pathlib import Path

patches = json.loads(Path(sys.argv[1]).read_text())
jacks = Path(sys.argv[2]).read_text().splitlines()
assert len({patch["id"] for patch in patches}) == len(patches)
by_id = {patch["id"]: patch for patch in patches}
assert by_id["normal"]["patch"]["cables"] == []
bass = by_id["synth-bass"]
assert bass["manual_page"] == 30
assert bass["patch"]["cables"] == [{"ends": ["J28", "J26"]}]
for jack in ("J28", "J26"):
    rows = [line for line in jacks if line.startswith(f"| {jack} |")]
    assert len(rows) == 1
    print(rows[0])
print(f"{len(patches)} patch recipes. Normal Setting has no cables. Synthe Bass uses J28 and J26.")
PY
```

## Gotchas

This workflow verifies the reference data exposed by the CLI. It requires Python 3 for the JSON cross-check and does not start a simulator or produce audio. A simulation or a cable gesture in the instrument editor needs its own journey.

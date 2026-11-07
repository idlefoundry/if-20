#!/usr/bin/env python3
"""record.py ROOT CASE: the run record chain_joined's validate reads (status, machine, the three hashes)."""
import hashlib, json, socket, sys
from pathlib import Path
root, case = Path(sys.argv[1]), sys.argv[2]
w = root / 'cache' / case
h = lambda f: hashlib.sha256((w / f).read_bytes()).hexdigest()
log = (w / 'ngspice.log').read_text(errors='replace')
done = 'ngspice-47 done' in log and 'Timestep too small' not in log and 'aborted' not in log
rec = dict(machine=socket.gethostname(), case=case, status='completed' if done else 'collapsed',
           executable_deck_sha256=h('circuit.cir'), log_sha256=h('ngspice.log'), raw_sha256=h('plot0.raw'),
           note='written by the EG2 junction task (D99) after scripts/ngspice.sh -b circuit.cir')
(root / f'{case}.json').write_text(json.dumps(rec, indent=1) + '\n')
print(case, rec['status'])

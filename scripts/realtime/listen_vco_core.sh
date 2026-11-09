#!/usr/bin/env bash
# The VCO 1 core's listening comparison (examples/listen_vco_core.rs) into preview/rt-vco-hi-2,
# with a record of its sources and SHA-256 hashes. Runs ngspice through the lab's runner (its
# cache shared with tests/vco_core.rs).
set -euo pipefail
cd "$(dirname "$0")/../.."
export CARGO_TARGET_DIR="${CARGO_TARGET_DIR:-$HOME/.cache/ms20-target-rt-vco-hi-2}"
export CARGO_BUILD_JOBS=4
step=$((19 - $(nice)))
out=preview/rt-vco-hi-2
nice -n "$step" ionice -c3 cargo build --offline --release -p ms20 --example listen_vco_core
nice -n "$step" ionice -c3 "$CARGO_TARGET_DIR/release/examples/listen_vco_core" "$out"
python3 - "$out" "$(git rev-parse HEAD)" <<'PY'
import hashlib, json, pathlib, socket, sys, wave
out, commit = pathlib.Path(sys.argv[1]), sys.argv[2]
cases = json.loads((out / 'cases.json').read_text())
files = {}
for p in sorted(out.glob('*.wav')):
    with wave.open(str(p)) as w:
        if (w.getnchannels(), w.getsampwidth(), w.getframerate()) != (1, 2, 48000) or w.getnframes() < 48000:
            raise SystemExit(f'wrong or short audio {p.name}')
    files[p.name] = hashlib.sha256(p.read_bytes()).hexdigest()
record = {'kind': "VCO 1's real-time core (HI, the reset as an event) beside ngspice 47's reset subtotal; a listening derivative",
          'machine': socket.gethostname(), 'model_commit': commit, 'ngspice': 'ngspice-47',
          'boundary': 'the ramp node of Q2, Q3, Q4, D4, R16, R17, C2 and the declared ESR, an ideal current drawn from it; not the saw output',
          'processing': "ngspice's last whole period by exact Fourier synthesis below 20 kHz, two seconds; the model's own 48 kHz output after 50 ms; DC removed; one gain a pair for a -3 dBFS peak; 10 ms end fades",
          'sample_rate_hz': 48000, 'bits': 16, 'cases': cases, 'sha256': files}
(out / 'record.json').write_text(json.dumps(record, indent=2) + '\n')
(out / 'cases.json').unlink()
print(f'{len(files)} files in {out}')
PY

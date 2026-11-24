#!/usr/bin/env bash
# Stage only this project's listening page. Tailscale Serve owns the stable URL.
set -euo pipefail
repo=$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/.." && pwd)
output=${MS20_LISTENING_ROOT:-"$HOME/.local/share/ms20-listening"}
command -v ffmpeg >/dev/null
command -v python3 >/dev/null
install -d -m 755 "$output/diagnostic"
install -m 644 "$repo/preview/listening/index.html" "$output/index.html"
install -m 644 "$repo/preview/listening/recording.html" "$output/recording.html"
install -m 644 "$repo/preview/listening/k2-jack-map.png" "$output/k2-jack-map.png"
if [ -f "$repo/preview/rt-filter-hi/record.json" ]; then
  install -d -m 755 "$output/rt-filter-hi"
  install -m 644 "$repo/preview/listening/rt-filter-hi.html" "$output/rt-filter-hi.html"
  for file in candidate.wav ngspice.wav record.json; do
    install -m 644 "$repo/preview/rt-filter-hi/$file" "$output/rt-filter-hi/$file"
  done
fi
if [ -f "$repo/preview/rt-filter-hi-2/record.json" ]; then
  install -d -m 755 "$output/rt-filter-hi-2"
  install -m 644 "$repo/preview/listening/rt-filter-hi-2.html" "$output/rt-filter-hi-2.html"
  for file in lp7-peak7-model.wav lp7-peak7-ngspice.wav eg2-sweep-model.wav eg2-sweep-ngspice.wav record.json; do
    install -m 644 "$repo/preview/rt-filter-hi-2/$file" "$output/rt-filter-hi-2/$file"
  done
fi
if [ -f "$repo/preview/rt-filter-hi-mode/record.json" ]; then
  install -d -m 755 "$output/rt-filter-hi-mode"
  install -m 644 "$repo/preview/listening/rt-filter-hi-mode.html" "$output/rt-filter-hi-mode.html"
  for case in lp7-peak7 eg2-sweep lp6-peak10; do
    for label in ngspice higher hi; do
      install -m 644 "$repo/preview/rt-filter-hi-mode/$case-$label.wav" "$output/rt-filter-hi-mode/$case-$label.wav"
    done
  done
  for case in switch-peak7 switch-peak10; do
    for label in ngspice hi twice four; do
      install -m 644 "$repo/preview/rt-filter-hi-mode/$case-$label.wav" "$output/rt-filter-hi-mode/$case-$label.wav"
    done
  done
  install -m 644 "$repo/preview/rt-filter-hi-mode/record.json" "$output/rt-filter-hi-mode/record.json"
fi
if [ -f "$repo/preview/rt-vco-hi-2/record.json" ]; then
  install -d -m 755 "$output/rt-vco-hi-2"
  install -m 644 "$repo/preview/listening/rt-vco-hi-2.html" "$output/rt-vco-hi-2.html"
  for file in c1-8ft-model.wav c1-8ft-ngspice.wav c4-8ft-model.wav c4-8ft-ngspice.wav c4-4ft-model.wav c4-4ft-ngspice.wav record.json path-vco1-8ft-c1-model.wav path-vco1-8ft-c1-ngspice.wav path-vco1-32ft-c3-model.wav path-vco1-32ft-c3-ngspice.wav path-vco2-4ft-c3-model.wav path-vco2-4ft-c3-ngspice.wav record-path.json legato-device.wav legato-model.wav record-legato.json record-shapers.json shaper-vco1-c3-saw-model.wav shaper-vco1-c3-saw-ngspice.wav shaper-vco1-c3-triangle-model.wav shaper-vco1-c3-triangle-ngspice.wav shaper-vco1-c3-pulse-model.wav shaper-vco1-c3-pulse-ngspice.wav shaper-vco1-c1-triangle-model.wav shaper-vco1-c1-triangle-ngspice.wav shaper-vco2-c3-pulse-model.wav shaper-vco2-c3-pulse-ngspice.wav; do
    install -m 644 "$repo/preview/rt-vco-hi-2/$file" "$output/rt-vco-hi-2/$file"
  done
fi
for pair in 'diagnostic-raw.wav:raw.wav' 'diagnostic-listen.wav:listening-original.wav' 'diagnostic.json:diagnostic.json'; do
  install -m 644 "$repo/preview/diagnostic-single-vco/${pair%%:*}" "$output/diagnostic/${pair#*:}"
done
gain=$(python3 - "$output/diagnostic/diagnostic.json" <<'PY'
import json, math, sys
with open(sys.argv[1]) as stream:
    peak = json.load(stream)['listening_peak']
if not math.isfinite(peak) or peak <= 0:
    raise SystemExit('invalid listening peak')
print(10 ** (-3 / 20) / peak)
PY
)
ffmpeg -v error -nostdin -y -i "$output/diagnostic/listening-original.wav" \
  -af "volume=$gain" -ar 48000 -c:a pcm_s16le "$output/diagnostic/listen.wav"
python3 - "$output/diagnostic" "$gain" <<'PY'
import array, hashlib, json, math, pathlib, socket, sys, wave
root = pathlib.Path(sys.argv[1])
with wave.open(str(root/'listen.wav')) as stream:
    if (stream.getnchannels(), stream.getsampwidth(), stream.getframerate()) != (1, 2, 48000):
        raise SystemExit('wrong browser audio format')
    frames = stream.getnframes()
    values = array.array('h', stream.readframes(frames))
    if sys.byteorder != 'little':
        values.byteswap()
    if frames < 48000 or len(values) != frames or not 0 < max(map(abs, values)) < 32767:
        raise SystemExit('short, silent or clipped browser audio')
record = {'kind':'Browser listening derivative; accuracy unvalidated',
          'sample_rate_hz':48000, 'bits':16, 'channels':1,
          'gain':float(sys.argv[2]), 'gain_db':20*math.log10(float(sys.argv[2])),
          'target_peak_dbfs':-3, 'frames':frames, 'machine':socket.gethostname(),
          'source_sha256':hashlib.sha256((root/'listening-original.wav').read_bytes()).hexdigest(),
          'sha256':hashlib.sha256((root/'listen.wav').read_bytes()).hexdigest()}
(root/'playback.json').write_text(json.dumps(record,indent=2)+'\n')
print(f'Listening page staged at {root.parent}')
PY

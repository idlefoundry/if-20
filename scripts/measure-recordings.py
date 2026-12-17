#!/usr/bin/env python3
"""Hash-check all sources, decode in memory, and measure with ms20-lab's Rust code.

No WAV, extracted archive member, sample array, or absolute level is written.
Run under ionice -c3 at nice 19, with CARGO_BUILD_JOBS=4 and a private CARGO_TARGET_DIR.
"""
import argparse
import csv
import hashlib
import io
import json
import math
from pathlib import Path
import struct
import subprocess
import wave
import zipfile

ROOT = Path(__file__).resolve().parents[1]
MACHINE_LABEL = "lab-linux"


def checked_sources(cache, manifest):
    rows = list(csv.DictReader(io.StringIO(manifest), delimiter="\t"))
    if len(rows) != 6 or len({row["path"] for row in rows}) != 6:
        raise ValueError("The six unique source entries are required.")
    sources = []
    for row in rows:
        data = (cache / row["path"]).read_bytes()
        if len(data) != int(row["bytes"]) or hashlib.sha256(data).hexdigest() != row["sha256"]:
            raise ValueError("Hash or size mismatch: " + row["path"])
        sources.append((row, data))
    return sources


def decode(data):
    with wave.open(io.BytesIO(data)) as wav:
        if wav.getnchannels() != 1 or wav.getsampwidth() != 2 or wav.getcomptype() != "NONE":
            raise ValueError("The approved recordings must be mono PCM 16-bit WAVs.")
        rate, frames = wav.getframerate(), wav.getnframes()
        raw = wav.readframes(frames)
        if len(raw) != 2 * frames or frames < 32:
            raise ValueError("Short WAV input.")
        return rate, [x[0] / 32768 for x in struct.iter_unpack("<h", raw)]


def note_windows(y, rate):
    """20 ms RMS gate at 7 percent of the strongest block, bridging gaps up to 60 ms; inset by 150 ms."""
    step = round(rate * 0.02)
    rms = [math.sqrt(sum(x*x for x in y[a:a+step]) / len(y[a:a+step]))
           for a in range(0, len(y), step)]
    threshold = max(rms) * 0.07
    active = [value > threshold for value in rms]
    # A narrow 32 Hz pulse can leave a 20 ms RMS block below the gate within a held note.
    i = 0
    while i < len(active):
        if active[i]:
            i += 1
            continue
        a = i
        while i < len(active) and not active[i]:
            i += 1
        if a > 0 and i < len(active) and i-a <= 3:
            active[a:i] = [True] * (i-a)
    runs, start = [], None
    for i, value in enumerate(active + [False]):
        if value and start is None:
            start = i
        if not value and start is not None:
            if (i - start) * step / rate > 0.5:
                runs.append((start * step / rate + 0.15, i * step / rate - 0.15))
            start = None
    if any(b-a < 0.4 for a,b in runs):
        raise ValueError("A detected note is too short for a steady window.")
    return runs


def measure(binary, y, rate, mode, **kwargs):
    request = dict(samples=y, rate=rate, mode=mode, **kwargs)
    result = subprocess.run([str(binary)], input=json.dumps(request, allow_nan=False),
                            text=True, capture_output=True)
    if result.returncode:
        raise ValueError("Lab measurement failed: " + result.stderr.strip())
    value = json.loads(result.stdout)
    def finite(v):
        if isinstance(v, float) and not math.isfinite(v):
            raise ValueError("Non-finite measurement output.")
        if isinstance(v, dict):
            for item in v.values():
                finite(item)
        if isinstance(v, list):
            for item in v:
                finite(item)
    finite(value)
    return value


def cut(y, rate, a, b):
    first, last = math.ceil(a*rate), math.floor(b*rate)
    if not (0 <= first < last <= len(y)):
        raise ValueError("Measurement window outside the recording.")
    return y[first:last]


def tone(binary, y, rate, a, b, shape, note=None):
    # Keep an exact 400 ms centre window for raw notes; short edited clips use their declared window.
    if b-a > 0.4:
        center = (a+b)/2
        a,b = center-0.2,center+0.2
    low, high = (50, 90) if note is None else (
        440 * 2**((note-69)/12) * 0.4, 440 * 2**((note-69)/12) * 1.15)
    v = measure(binary, cut(y, rate, a, b), rate, "tone", low=low, high=high,
                shape=shape)
    return dict(window_seconds=[math.ceil(a*rate)/rate, math.floor(b*rate)/rate], readme_note=note,
                cents_from_readme_note=None if note is None else 1200*math.log2(v["frequency_hz"]/(440*2**((note-69)/12))), **v)


def duty_summary(track):
    duty = [row["positive_duty"] for row in track]
    if len(duty) < 20:
        raise ValueError("Short pulse sweep.")
    return dict(positive_duty_min=min(duty), positive_duty_max=max(duty),
                start_ten_cycle_mean=sum(duty[:10])/10,
                end_ten_cycle_mean=sum(duty[-10:])/10,
                measured_window_seconds=[track[0]["time_seconds"], track[-1]["time_seconds"]])


def modulation(binary, track):
    # Both proxies can include recording-chain effects; neither is the MG jack voltage.
    start, end = track[0]["time_seconds"], track[-1]["time_seconds"]
    proxies = {}
    for key in ["frequency_hz", "positive_duty"]:
        rate, j, values = 200, 0, []
        for i in range(math.floor((end-start)*rate)):
            t = start + i/rate
            while j+2 < len(track) and track[j+1]["time_seconds"] < t:
                j += 1
            a,b = track[j:j+2]
            mix = (t-a["time_seconds"])/(b["time_seconds"]-a["time_seconds"])
            values.append(a[key]*(1-mix)+b[key]*mix)
        n = len(values)
        mx, my = (n-1)/2, sum(values)/n
        slope = sum((i-mx)*(x-my) for i,x in enumerate(values))/sum((i-mx)**2 for i in range(n))
        detrended = [x-my-slope*(i-mx) for i,x in enumerate(values)]
        peaks = measure(binary, detrended, rate, "peaks-band", size=512, hop=256, low=1, high=20)
        for row in peaks["frames"]:
            row["time_seconds"] += start
        proxies[key] = dict(mean=my, minimum=min(values), maximum=max(values), peaks=peaks)
    return dict(window_seconds=[start,end], proxies=proxies)


def generate(binary, cache):
    sources = checked_sources(cache, (ROOT/"docs/circuit/sources/recordings.tsv").read_text())
    files = []
    for provenance,data in sources:
        path = provenance["path"]
        if path.endswith(".zip"):
            with zipfile.ZipFile(io.BytesIO(data)) as archive:
                for member in archive.namelist():
                    if not member.lower().endswith(".wav"):
                        continue
                    contents = archive.read(member)
                    rate,y = decode(contents)
                    item = dict(path=path, member=member, member_sha256=hashlib.sha256(contents).hexdigest(),
                                sample_rate=rate, duration_seconds=len(y)/rate, provenance=provenance)
                    if member.endswith("noise.wav"):
                        item["window_seconds"] = [0.2, 2.9]
                        item["noise"] = measure(binary,cut(y,rate,0.2,2.9),rate,"noise")
                    else:
                        shape = "triangle" if "triangle" in member else "saw" if "awtooth" in member else "pulse"
                        windows = note_windows(y,rate)
                        expected = 4 if member.endswith("pulsePW5.wav") else 7
                        if len(windows) != expected:
                            raise ValueError(f"Expected {expected} notes in {member}, found {len(windows)}.")
                        item["tones"] = [tone(binary,y,rate,a,b,shape,36+12*i) for i,(a,b) in enumerate(windows)]
                    files.append(item)
                    print("Measured " + member, flush=True)
        else:
            rate,y = decode(data)
            item = dict(path=path, sample_rate=rate, duration_seconds=len(y)/rate, provenance=provenance)
            if "trims20" in path or "sawms20" in path:
                shape = "triangle" if "trims20" in path else "saw"
                item["tones"] = [tone(binary,y,rate,0.05,0.35,shape)]
            elif "widthms20" in path:
                track = measure(binary,y,rate,"cycles",frequency=65)
                item["cycle_track"] = track
                item["sweep"] = duty_summary(track)
                item["tones"] = [tone(binary,y,rate,a,a+0.16,"pulse") for a in [0.1,0.5,1.0,1.65]]
            elif "lpms20" in path:
                item["spectrogram"] = measure(binary,y,rate,"peaks",size=2048,hop=1024)
                item["resonance_ridge"] = measure(binary,y,rate,"ridge",size=2048,hop=1024,low=1000,high=20000)
            elif "lfoms20" in path:
                track = measure(binary,cut(y,rate,0.2,5.7),rate,"cycles",frequency=65)
                for row in track:
                    row["time_seconds"] += 0.2
                item["cycle_track"] = track
                item["modulation"] = modulation(binary,track)
                item["tones"] = [tone(binary,y,rate,0.05,0.35,"saw")]
            else:
                raise ValueError("Unrecognized approved WAV.")
            files.append(item)
            print("Measured " + path, flush=True)
    revision = subprocess.run(["git", "log", "-1", "--format=%H", "--", "crates/ms20-lab/src/measurements.rs"],
                              cwd=ROOT, text=True, capture_output=True, check=True).stdout.strip()
    return dict(machine=MACHINE_LABEL, measurement_code_commit=revision, measurements="ms20-lab::measurements; plugin-kit-analysis FFT at the workspace pin",
                source_manifest_sha256=hashlib.sha256((ROOT/"docs/circuit/sources/recordings.tsv").read_bytes()).hexdigest(),
                files=files)


BEGIN = "<!-- generated recording measurements -->"
END = "<!-- end generated recording measurements -->"


def table(headers, rows):
    return "\n".join(["| " + " | ".join(headers) + " |", "|" + "---|" * len(headers)] +
                     ["| " + " | ".join(str(x) for x in row) + " |" for row in rows])


def number(x, digits=2):
    return "Unavailable" if x is None else f"{x:.{digits}f}"


def sparse(rows):
    return [row for i,row in enumerate(rows) if i%4 == 0 or i == len(rows)-1]


def spectral_table(rows):
    return table(["Centre (s)", "Peak (Hz)", "Apparent width (Hz)", "Frequency / width", "Window limited", "Five-bin power fraction"],
                 [[number(r["time_seconds"],3),number(r["peak_hz"]),number(r["apparent_width_hz"]),
                   number(r["apparent_peak_over_width"]),"Unavailable" if r["window_limited"] is None else "yes" if r["window_limited"] else "no",
                   number(r["five_bin_power_fraction"],3)] for r in rows])


def tables(result):
    files = result["files"]
    parts = [table(["File or archive member", "Duration (s)", "What is measured"],
                   [["`"+f.get("member",Path(f["path"]).name)+"`",number(f["duration_seconds"],3),
                     str(len(f["tones"]))+" tone windows: pitch, twenty harmonics and shape." if "tones" in f else
                     "Noise spectrum and slope." if "noise" in f else "Resonance ridge and overall spectral peak."] for f in files])]
    for f in files:
        name = f.get("member",Path(f["path"]).name)
        parts.append("### `" + name + "`")
        if "tones" in f:
            rows = []
            for i,t in enumerate(f["tones"],1):
                shape = t["shape"]
                if "positive_duty" in shape:
                    description = f"Positive duty {shape['positive_duty']*100:.2f}%; minority {shape['minority_duty']*100:.2f}%."
                elif "rise_fraction" in shape:
                    description = f"Rise {shape['rise_fraction']*100:.2f}%; symmetry error {shape['symmetry_error']*100:.2f} percentage points."
                else:
                    description = f"Ramp R-squared {shape['ramp_r_squared']:.4f}; fit error {shape['ramp_normalized_rms_error']:.4f}; reset {shape['reset_10_to_90_seconds']*1e6:.1f} us."
                rows.append([i,"Unstated" if t["readme_note"] is None else t["readme_note"],t["midi_note"],
                             " to ".join(number(x,4) for x in t["window_seconds"]),number(t["frequency_hz"],4),
                             number(t["cents_from_equal_temperament"]),description,number(shape["normalized_cycle_residual_rms"],4)])
            parts.append(table(["Row", "Readme note", "Sounding MIDI", "Window (s)", "Pitch (Hz)", "Cents", "Shape", "Cycle residual"], rows))
            for first,last in [(0,10),(10,20)]:
                parts.append(table(["Row"]+[f"H{i+1}" for i in range(first,last)],
                                   [[i]+[number(h["relative_db"],1) for h in t["harmonics"][first:last]]
                                    for i,t in enumerate(f["tones"],1)]))
        if "sweep" in f:
            v=f["sweep"]
            parts.append(table(["Measure", "Positive duty (%)"],
                               [["Minimum",number(v["positive_duty_min"]*100)], ["Maximum",number(v["positive_duty_max"]*100)],
                                ["First ten cycles",number(v["start_ten_cycle_mean"]*100)], ["Last ten cycles",number(v["end_ten_cycle_mean"]*100)]]))
            parts.append("The measured cycle centres span " + " to ".join(number(x,4) for x in v["measured_window_seconds"]) + " s. Every cycle is in the JSON.")
        if "spectrogram" in f:
            parts.append("The resonance candidate ridge is below. The overall strongest peak and every ridge frame are retained in the JSON.")
            parts.append(spectral_table(sparse(f["resonance_ridge"]["frames"])))
            parts.append("Ridge stop: " + f["resonance_ridge"]["stop_reason"] + ".")
            parts.append("The overall peak through the complete clip is below; it often follows the input tone rather than the ridge.")
            parts.append(spectral_table(sparse(f["spectrogram"]["frames"])))
        if "modulation" in f:
            for key,v in f["modulation"]["proxies"].items():
                parts.append("The " + ("carrier pitch" if key=="frequency_hz" else "positive duty") + " proxy's spectral peaks are below.")
                parts.append(spectral_table(v["peaks"]["frames"]))
            parts.append("Carrier pitch range: " + " to ".join(number(f["modulation"]["proxies"]["frequency_hz"][k],4) for k in ["minimum","maximum"]) + " Hz. The direct MG waveform and its symmetry are unavailable from this audio demonstration.")
        if "noise" in f:
            v=f["noise"]
            parts.append(f"The 0.2 to 2.9 s window gives a density slope of {v['density_slope_db_per_octave']:.4f} dB per octave, from {v['welch_frames']} Welch frames.")
            parts.append(table(["Band centre (Hz)", "Density relative to 1 kHz (dB)", "Band power relative to 1 kHz (dB)"],
                               [[number(r["center_hz"]),number(r["relative_density_db"]),number(r["relative_band_power_db"])] for r in v["bands"]]))
    return "\n\n".join(parts)+"\n"


def document_with_tables(document, generated):
    if document.count(BEGIN) != 1 or document.count(END) != 1:
        raise ValueError("Exactly one generated-table marker pair is required.")
    before,tail = document.split(BEGIN)
    _,after = tail.split(END)
    return before+BEGIN+"\n\n"+generated+"\n"+END+after


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--cache", type=Path, default=Path.home()/".cache/ms20-sources")
    parser.add_argument("--binary", type=Path, required=True)
    parser.add_argument("--out", type=Path, default=ROOT/"docs/circuit/recordings-data.json")
    parser.add_argument("--document", type=Path, default=ROOT/"docs/circuit/recordings.md")
    parser.add_argument("--check", action="store_true", help="Require committed data and marked tables to regenerate exactly.")
    args = parser.parse_args()
    result = generate(args.binary, args.cache)
    data = json.dumps(result, indent=2, allow_nan=False)+"\n"
    document = args.document.read_text()
    updated = document_with_tables(document, tables(result))
    if args.check:
        if args.out.read_text() != data or document != updated:
            raise ValueError("Committed recording data or tables differ from regeneration.")
        print("All source hashes, measurement data and tables match.")
    else:
        args.out.write_text(data)
        args.document.write_text(updated)

if __name__ == "__main__":
    main()

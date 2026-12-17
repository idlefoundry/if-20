The joined fixture stopped before readiness; its source and check hashes were reviewed.
No further native diagnostic was launched. D62 retains that failed comparison.
D63 exports the earlier complete whole-L1 single-VCO run for listening only.
The example diagnostic_wav verifies native source hashes, log, columns and duration.
It uses the current audio converter and rejects a silent output.
The raw file retains 150721 frames at 96 kHz, 32-bit IEEE float, 1.0 = 1 V.
The listening copy removes 6241 preparation frames, DC and adds 5 ms fades.
It retains 144480 frames, including the complete one-second release.
There is no normalization; the listening peak is 0.034538064 sample units.
The two WAVs total 1180916 bytes and are committed under preview/diagnostic-single-vco.
Metadata preserves failed readiness, failed whole comparison, settings and source hashes.
No diagnostic is promoted to a qualified preview or reference; the full chain remains blocked.
All files were made on the Linux workstation from the existing ngspice 47 source run.
Nineteen debug example tests and the named WAV artifact test pass.
Formatting and all-target Clippy pass; no library or Cargo source changed.
The worker workspace result remains 168 passed, one ignored and three authorized exclusions.
Exact commands, hashes and logs are in diagnostic-listening-evidence/checks.json.

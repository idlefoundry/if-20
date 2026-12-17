# Sources audit report

Completed on the Linux workstation on 2026-10-06, at nice 19, on branch `w/sources-audit`.
The archive inspected was `2c6745690b1088bcb63b0e00da14bc12d3cd5aa3`.
Twenty-five sources, 43,389,282 bytes, were copied or verified in `~/.cache/ms20-sources`.
Every source and destination SHA-256 matched; no download, build or simulation ran.
The source index lists all twenty-eight omitted manifest or extra cache files and their reasons.
The primary scan confirms OLD KLM-127, KLM-128 and KLM-129, and separately identifies NEW KLM-127 and KLM-307.
The drawing map includes every required block and the supporting PDF and printed page numbers.
The carryover report covers all eighteen blocks, at least three scanned values each, and the device model provenance.
It distinguishes fixed wiring and disclosure findings from unresolved readings and failed coupled results, with archive file and line evidence.
The known wiring can be reused under its listed conditions; this audit accepts no device model, calibration or audio reference.
R169 43 kΩ versus the 0 to 5 V sustain specification, seventeen versus eighteen keyboard shunts, C23 1000 versus 10000 µF, and wheel and output specifications remain unresolved.
The lead should define the ideal +18 V VCO feed and headphone input load, and keep 4.3 kΩ R169 as an unapproved hypothesis.
The supply's `gnd` subcircuit ports need renaming under the new brief; the old mains-powered voice and filesource noise must not be imported.
Scan crops and validation logs were made in `/tmp/ms20-sources-audit-2bir0w17`; scans and crops were not committed.

`MS20_SOURCES_OFFLINE=1 scripts/fetch-sources.sh` printed:
`Verified 25 of 25 sources; exit 0.` Its observed process exit was 0.
With `MS20_SOURCES` naming an altered scratch copy and offline mode enabled, the same script printed:
`MISMATCH KORG35.pdf (cached bytes retained; no download attempted)`
`Verified 24 of 25 sources; exit 1.` Its observed process exit was 1.
Further named scratch cases passed: missing file offline, unavailable fetch with a curl stub, missing curl, empty manifest, malformed hash and unexpected argument.
No network was used by those cases, and the failed fetch installed no file or leftover partial file.
`bash -n scripts/fetch-sources.sh` and `git diff --check` passed; Cargo checks were outside this brief's no-build scope.

The payload commits are `5bab7b2` for the manifest and fetcher, `eb51cd8` for sources and revision, and `594e23d` for carryover and argument rejection.
This report is committed separately as “Record the completed sources audit and validation evidence”.
For the circuit-plugin skill: a compressed ladder and class-specific inventory cannot authenticate an expanded keyboard by pitch fitting; preserve the later review's qualification.

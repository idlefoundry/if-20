# Ohr patch-panel reference proof

The end-to-end run passed on 2026-12-01 UTC on vast-a2000, with runtime hostname `be23ff05c043`. The app source was pinned at base `035709653590ccabeccd6e5945c1c8dcb94a507e`. The proof ran with the skill commit `e809183b267e0ca4e3423a0a30f6d0adea366eaa` checked out and the feature instructions present. The build ran offline at nice 19, idle I/O priority, and one Cargo job. Fleet was unavailable, so this run covered only the focused lab build and read-only CLI workflow.

| Step | Command | Result |
|---|---|---|
| Launch | `nice -n 19 ionice -c3 cargo build --offline --locked -p ms20-lab --bin ms20-lab` | Exit 0 in 54.28 seconds |
| Doctor | `ms20-lab parts power` | Exit 0. The expected C23 row appears in [doctor.txt](doctor.txt). |
| Drive | `ms20-lab jacks` | Exit 0. The [jack table](jacks.md) has 35 jacks and shows J4's switched normal from J3's modulation triangle. |
| Drive | `ms20-lab manual-patches` and the feature's Python cross-check | Exit 0. The [patch check](patch-check.txt) confirms 14 unique recipes, the unpatched Normal Setting and the Synthe Bass cable from J28 to J26. |
| Cleanup | `rm -r -- "$scratch"` and `test ! -e "$scratch"` | Exit 0. The target was removed and the evidence remained readable. |

The full JSON and build log are retained on the proof host at `/home/idlewile/QA/ohr-verification-20261201-740UbbwA/`. [Checksums](sha256.txt) were verified against the retained files after cleanup. The workflow is a reference lookup and produced no audio.

The CLAP build and workspace Clippy both exited 101 during offline dependency resolution because `addr2line v0.27.1` was missing. CLAP runtime, editor interaction and simulator journeys remain unverified. The workspace formatting check exited 1 on existing Rust formatting differences.

---
name: verify-ohr
description: "Verify Ohr through its hosted CLAP instrument or MS-20 lab CLI. Use this skill to exercise host activation, stereo polyphony, parameter and state behavior, or the circuit reference commands and retain evidence."
---

# Verify Ohr

Start at [the feature map](features/README.md). Ohr's primary surface is an instrument inside a plug-in host. The MS-20 lab is a separate CLI for the circuit reference. The repository also exports VST3. This recipe uses the existing offline CLAP host and the lab CLI. The checkout has no standalone instrument target.

## Launch

From the repository root in Bash, create fresh scratch and evidence directories for each run. Run on Linux for the CLAP commands below. The toolchain comes from `rust-toolchain.toml`. Provision the locked dependencies through approved channels before starting an offline build.

```bash
set -euo pipefail
scratch=$(mktemp -d "${TMPDIR:-/tmp}/ohr-verify.XXXXXXXX")
evidence=$(mktemp -d "${OHR_EVIDENCE_ROOT:-/tmp}/ohr-evidence.XXXXXXXX")
export CARGO_TARGET_DIR="$scratch/target" CARGO_BUILD_JOBS=1
export CARGO_PROFILE_DEV_DEBUG=0 CARGO_INCREMENTAL=0
step=$((19 - $(nice)))
df -h "$scratch"
git rev-parse HEAD | tee "$evidence/revision.txt"
hostname | tee "$evidence/host.txt"
```

Keep 30 GB free on the target filesystem. Obtain a Fleet slot before heavy work on a shared host. Run the build in that slot with the priority wrapper shown below. Stop when a required dependency or tool is absent and record the error.

For the lab patch-panel workflow:

```bash
nice -n "$step" ionice -c3 cargo build --offline --locked -p ms20-lab --bin ms20-lab 2>&1 | tee "$evidence/build.log"
app="$CARGO_TARGET_DIR/debug/ms20-lab"
```

For offline CLAP workflows, use the release profile because the host harness checks real-time budgets. The Cargo package and library names in the command are checkout identifiers.

```bash
nice -n "$step" ionice -c3 cargo build --offline --locked --release -p if20-plugin --lib --bin smoke_clap 2>&1 | tee "$evidence/build.log"
plugin="$CARGO_TARGET_DIR/release/libif20_plugin.so"
host="$CARGO_TARGET_DIR/release/smoke_clap"
```

The binaries are foreground programs. The first successful Doctor probe establishes lab readiness. For CLAP, the Doctor checks artifact eligibility and the Drive's creation and activation assertions establish runtime readiness. There are no ports, credentials, migrations, or seed files. Each run has a private target directory. Leave the installed plug-in and the user's host session alone.

## Doctor

For the lab, run a read-only command against the binary produced in the fresh target and confirm the resulting table is usable:

```bash
test -x "$app"
"$app" parts power | tee "$evidence/doctor.txt"
grep -Eq '^\| [^|]+ \| [^|]+ \|' "$evidence/doctor.txt"
grep -F 'C23' "$evidence/doctor.txt"
```

For CLAP, verify the harness and exported entry point before loading:

```bash
test -x "$host" && test -s "$plugin"
nm -D --defined-only "$plugin" > "$evidence/exports.txt"
grep -E '[[:space:]]clap_entry$' "$evidence/exports.txt"
sha256sum "$plugin" "$host" > "$evidence/binaries.sha256"
```

For a selected lab command that actually simulates, use `scripts/ngspice.sh --version` to confirm ngspice 47 through the slot wrapper, and export `NGSPICE` with the approved binary path. The repository wrapper defaults to `$HOME/.local/opt/ngspice-47/bin/ngspice`. Keep the machine's shared simulator slots and timing lock. Use new output directories under scratch for simulation runs.

## Drive

Run the command in the selected [feature entry](features/README.md). For any CLAP entry, the repository's `smoke_clap` harness drives the production CLAP interface in a disposable process:

```bash
nice -n "$step" ionice -c3 "$host" "$plugin" 2>&1 | tee "$evidence/clap.log"
grep -Fx 'SMOKE TEST PASSED CLEANLY!' "$evidence/clap.log"
```

Keep Bash pipefail enabled so a failed command stays failed when logged. A harness timing failure on a busy machine stays a failure. Record machine load and repeat on an idle approved host for a timing conclusion.

## Evidence

Keep the revision, machine, actual commands, exit status, and output that demonstrates both the action and resulting state. Preserve side effects that are part of the feature. The CLAP harness keeps its state stream in memory and reports the round-trip result. The lab workflow checks stdout. Capture screenshots only when verifying a visible editor journey in a disposable host. Publish any listening previews according to the repository's private listening-page instructions and verify them from another tailnet machine.

The evidence directory must sit outside scratch. Small proof transcripts may be checked in under [evidence/](evidence/). For larger artifacts, report the absolute evidence path and keep the files there.

## Cleanup

The foreground commands exit on their own. Wait for them to finish before removing scratch. For an interrupted run, inspect the process command line before stopping the exact PID you started. Never stop a user's host or shared simulator.

```bash
test -d "$scratch" && test -d "$evidence"
rm -r -- "$scratch"
test ! -e "$scratch"
test -s "$evidence/revision.txt"
find "$evidence" -maxdepth 1 -type f -size +0c -print
unset CARGO_TARGET_DIR CARGO_BUILD_JOBS CARGO_PROFILE_DEV_DEBUG CARGO_INCREMENTAL
```

Check the feature's evidence again after cleanup. When retaining a transcript through `tee`, use a path outside scratch for the entire session.

## Helpers

The repository supplies the `smoke_clap` host harness, the `ms20-lab` executable, and `scripts/ngspice.sh`. Their invocations appear above and in the feature map.

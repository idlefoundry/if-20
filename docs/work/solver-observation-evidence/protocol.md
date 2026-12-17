# Research baseline gate at parent 2c795b4

Only two research transients are allowed, on the Linux workstation through scripts/ngspice.sh.
Each run directory is exclusively created before invocation, permanently consuming
that allowance even if interrupted. There are no retries or configuration searches.
First compile the unchanged approved source in a separate cache copy. Stop on a
missing prerequisite, build failure or mismatch with the retained stock run.

The fixed configuration is GCC, CFLAGS="-m64 -O2", LDFLAGS="-m64", --with-x
and --enable-cider, with the source defaults for XSPICE, KLU, OSDI, FFTW,
readline and OpenMP. These are source defaults and the distributed Linux build's
ordinary flags, not recovered installed compiler flags. The stock version banner
reports ngspice 47 and KLU; prior source-run metadata establishes XSPICE and
the retained log reports SPARSE 1.3. Exact native identity is the deciding gate.
No installed executable or library is inspected. Nothing is installed.

All source files and the approved archive are hashed before copying. Copies must
retain every source byte. Configure/build logs and generated configuration,
compiler, executable and research model-library hashes are retained. A local
SPICE_SCRIPTS directory uses the source's generated spinit with only code-model
paths redirected to the research build's own libraries. This environment is
local to each wrapper invocation. The deck uses native devices, without external
model includes. The wrapper and the approved source cache remain untouched.

The original circuit.cir must retain SHA-256
cce198e735f4b42dc91ea654972b7c3e5979f3484a512aeb9677403239f6626a.
Use it byte for byte, including saves and requested 0.3 s duration. Require all
680 times and all 29 voltage vectors to match bit for bit, with identical
initialization path, abort text, accepted/rejected-point, equation and iteration
counters. Validate every raw value as finite and the complete native inventory
and row count. A process exit of zero still records an incomplete collapse.
Retain the full native log, console, rawfile, command, hashes and CPU/wall times.

Only after that gate passes may an observation-only logging patch and its
detailed protocol be committed and a twin built. Its sole run must preserve the
same identity. The trace must distinguish the first Newton/truncation rejection
and all subsequent contractions from the tiny-step cancellation tail. A mismatch
ends native work without a second patch/run. No correction is authorised.

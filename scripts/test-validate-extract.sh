#!/usr/bin/env bash
# Tests validate.sh's extract_zip with stub extractors: one that is installed but fails must
# hand over to the next, the first that works must be the last one tried, and when every one
# fails the function must fail. Needs bash and a working python3 (to make the zip).
set -euo pipefail
here="$(cd "$(dirname "$0")" && pwd)"
real_python="$(command -v python3)"
eval "$(sed -n '/^extract_zip() {/,/^}/p' "$here/validate.sh")"

work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT
printf 'payload\n' > "$work/payload.txt"
(cd "$work" && "$real_python" -m zipfile -c archive.zip payload.txt && rm payload.txt)

# stub NAME fail|work: a fake extractor on PATH that logs its use, then fails or really unpacks.
stub() {
    local bin="$work/bin/$1"
    mkdir -p "$work/bin"
    if [ "$2" = fail ]; then
        printf '#!/bin/sh\necho %s >> "%s/used"\necho "stub %s: unavailable" >&2\nexit 9\n' \
            "$1" "$work" "$1" > "$bin"
    else
        # The zip is the argument ending in .zip (or ZIP_NAME, as PowerShell is given it).
        printf '#!/bin/sh\necho %s >> "%s/used"\nz="$ZIP_NAME"\nfor a; do case "$a" in *.zip) z="$a" ;; esac; done\nexec "%s" -m zipfile -e "$z" .\n' \
            "$1" "$work" "$real_python" > "$bin"
    fi
    chmod +x "$bin"
}

# run: extract_zip under set -e with only the stubs on PATH (plus sh for the stubs).
run() {
    rm -rf "$work/out" "$work/used"
    mkdir "$work/out"
    (cd "$work/out" && PATH="$work/bin:/nonexistent" extract_zip ../archive.zip) 2> "$work/err"
}

fails=0
check() {
    if [ "$1" = "$2" ]; then echo "ok   $3"; else echo "FAIL $3: got '$1', expected '$2'" >&2; fails=1; fi
}

# 1. unzip, 7z and python3 are installed but fail (python3 as Windows' Store stub does);
#    python works.
rm -rf "$work/bin"
stub unzip fail; stub 7z fail; stub python3 fail; stub python work; stub powershell fail
if run; then status=0; else status=$?; fi
check "$status" 0 "falls through three failing extractors"
check "$(tr '\n' ' ' < "$work/used")" "unzip 7z python3 python " "tries them in order"
check "$(cat "$work/out/payload.txt" 2>/dev/null)" payload "unpacks with the first that works"
check "$(grep -c 'trying the next extractor' "$work/err")" 3 "reports each failure"

# 2. Only a working extractor late in the order is installed.
rm -rf "$work/bin"
stub powershell work
if run; then status=0; else status=$?; fi
check "$status" 0 "skips extractors that are not installed"
check "$(tr '\n' ' ' < "$work/used")" "powershell " "uses the only one there"

# 3. The first one works: nothing else runs.
rm -rf "$work/bin"
stub unzip work; stub python3 fail
if run; then status=0; else status=$?; fi
check "$status" 0 "the first extractor works"
check "$(tr '\n' ' ' < "$work/used")" "unzip " "and is the only one tried"

# 4. Every one fails: extract_zip fails (and so does validate.sh's fetch under set -e).
rm -rf "$work/bin"
stub unzip fail; stub 7z fail; stub python3 fail; stub python fail; stub powershell fail
if run; then status=0; else status=$?; fi
check "$status" 1 "fails when every extractor fails"
check "$(grep -c 'no extractor could unpack' "$work/err")" 1 "says so"

exit "$fails"

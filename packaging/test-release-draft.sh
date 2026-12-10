#!/usr/bin/env bash
# Tests packaging/release-draft.sh and packaging/ci-gate.sh against a stand-in for gh (no
# network, no GitHub): run anywhere with bash and sha256sum, as release.yml's Linux job does.
#
#   packaging/test-release-draft.sh
#
# release-draft.sh: a new tag gets a draft with every installer; an existing draft keeps its
# earlier SHA256SUMS.txt line for a file this run does not bring (a notarised macOS installer
# added by hand) while this run's lines win; an unsigned macOS installer is left out; a
# published release is refused before anything is uploaded; so is a release gh cannot read, or
# reports as neither a draft nor published, before the upload; a draft whose SHA256SUMS.txt
# cannot be downloaded is left as it is.
# ci-gate.sh: passes on a successful three-system run, fails on a Linux-only or failed one.
set -euo pipefail

here="$(cd "$(dirname "$0")" && pwd)"
tmp="$(mktemp -d)"
trap 'rm -rf "$tmp"' EXIT
fail() { echo "test-release-draft.sh: FAIL: $*" >&2; exit 1; }

# The stand-in: its state in $STUB (state: none, draft or published; earlier-sums: the
# draft's SHA256SUMS.txt; uploaded/: what was uploaded; calls: every call). Faults:
# download-fails (the draft lists SHA256SUMS.txt but downloading it fails); garbled-after N
# (every isDraft view after the Nth prints nothing); view-error (every view fails as the network
# would).
mkdir -p "$tmp/bin"
cat > "$tmp/bin/gh" <<'EOF'
#!/usr/bin/env bash
set -euo pipefail
echo "gh $*" >> "$STUB/calls"
state="$(cat "$STUB/state")"
case "$1 $2" in
"release view")
    [ ! -e "$STUB/view-error" ] || { echo "HTTP 502: Bad Gateway" >&2; exit 1; }
    [ "$state" != none ] || { echo "release not found" >&2; exit 1; }
    case "$*" in
    *assets*)
        [ ! -f "$STUB/earlier-sums" ] || echo SHA256SUMS.txt
        echo LICENSE-MIT
        echo LICENSE-APACHE
        echo TRADEMARKS.md ;;
    *)
        echo x >> "$STUB/draft-views"
        if [ -f "$STUB/garbled-after" ] && [ "$(wc -l < "$STUB/draft-views")" -gt "$(cat "$STUB/garbled-after")" ]; then
            echo
        elif [ "$state" = published ]; then echo false; else echo true; fi ;;
    esac ;;
"release download")
    [ ! -e "$STUB/download-fails" ] || { echo "HTTP 500" >&2; exit 1; }
    [ "$state" != none ] && [ -f "$STUB/earlier-sums" ] || exit 1
    while [ "$#" -gt 0 ]; do [ "$1" = -D ] && cp "$STUB/earlier-sums" "$2/SHA256SUMS.txt"; shift; done ;;
"release create")
    echo draft > "$STUB/state" ;;
"release upload")
    [ "$state" = draft ] || { echo "stub: upload to a $state release" >&2; exit 1; }
    shift 3
    mkdir -p "$STUB/uploaded"
    for f in "$@"; do [ "$f" = --clobber ] || cp "$f" "$STUB/uploaded/"; done ;;
"api repos/"*)
    case "$2" in
    */workflows/ci.yml/runs*) cat "$STUB/runs" ;;
    */jobs*) cat "$STUB/jobs-ok" ;;
    esac ;;
*) echo "stub: unexpected gh $*" >&2; exit 2 ;;
esac
EOF
chmod +x "$tmp/bin/gh"
export PATH="$tmp/bin:$PATH" GITHUB_REF_NAME=v9.9.9 GITHUB_REPOSITORY=owner/if-20

# A checksums-job artifact: three installers, their .sha256, the status and the licences.
artifact() {
    rm -rf "$tmp/art" && mkdir -p "$tmp/art"
    (cd "$tmp/art" &&
        for f in IF-20-9.9.9-macOS.pkg IF-20-9.9.9-Windows-setup.exe IF-20-9.9.9-Linux-x86_64.tar.gz; do
            echo "$f built by this run" > "$f"
            sha256sum "$f" > "$f.sha256"
        done
        echo "$1" > macos-signing-status.txt
        echo mit > LICENSE-MIT
        echo apache > LICENSE-APACHE
        echo trademarks > TRADEMARKS.md
        echo notices > THIRD-PARTY-NOTICES.txt)
}
stub() {
    export STUB="$tmp/stub-$1"
    rm -rf "$STUB" && mkdir -p "$STUB"
    echo "$1" > "$STUB/state"
}

echo "== a new tag: a draft with the unsigned macOS installer left out"
stub none
artifact unsigned
"$here/release-draft.sh" "$tmp/art" > "$tmp/out" 2>&1 || { cat "$tmp/out"; fail "release-draft.sh failed"; }
[ "$(cat "$STUB/state")" = draft ] || fail "no draft created"
for f in IF-20-9.9.9-Windows-setup.exe IF-20-9.9.9-Linux-x86_64.tar.gz SHA256SUMS.txt LICENSE-MIT LICENSE-APACHE TRADEMARKS.md THIRD-PARTY-NOTICES.txt; do
    [ -f "$STUB/uploaded/$f" ] || fail "$f not uploaded"
done
[ ! -e "$STUB/uploaded/IF-20-9.9.9-macOS.pkg" ] || fail "the unsigned macOS installer was uploaded"
[ ! -e "$STUB/uploaded/macos-signing-status.txt" ] || fail "the status file was uploaded"
[ "$(wc -l < "$STUB/uploaded/SHA256SUMS.txt")" = 2 ] || fail "SHA256SUMS.txt should list two installers"

echo "== an existing draft: the hand-added macOS line kept, this run's lines win"
stub draft
artifact unsigned
{
    echo "aaaa  IF-20-9.9.9-macOS.pkg"
    echo "bbbb  IF-20-9.9.9-Linux-x86_64.tar.gz"
} > "$STUB/earlier-sums"
"$here/release-draft.sh" "$tmp/art" > "$tmp/out" 2>&1 || { cat "$tmp/out"; fail "release-draft.sh failed"; }
sums="$STUB/uploaded/SHA256SUMS.txt"
grep -qx "aaaa  IF-20-9.9.9-macOS.pkg" "$sums" || fail "the draft's macOS line was dropped"
grep -q "bbbb" "$sums" && fail "the draft's stale Linux line replaced this run's"
grep -q "  IF-20-9.9.9-Linux-x86_64.tar.gz$" "$sums" || fail "this run's Linux line is missing"
[ "$(wc -l < "$sums")" = 3 ] || fail "SHA256SUMS.txt should have three lines: $(cat "$sums")"

echo "== an existing draft and a notarised macOS installer: uploaded, its line replaced"
stub draft
artifact notarized
echo "aaaa  IF-20-9.9.9-macOS.pkg" > "$STUB/earlier-sums"
"$here/release-draft.sh" "$tmp/art" > "$tmp/out" 2>&1 || { cat "$tmp/out"; fail "release-draft.sh failed"; }
[ -f "$STUB/uploaded/IF-20-9.9.9-macOS.pkg" ] || fail "the notarised macOS installer was not uploaded"
grep -q "aaaa" "$STUB/uploaded/SHA256SUMS.txt" && fail "the earlier macOS line outlived the new installer"

echo "== a published release: refused, nothing uploaded"
stub published
artifact notarized
if "$here/release-draft.sh" "$tmp/art" > "$tmp/out" 2>&1; then fail "a published release was changed"; fi
grep -q "already published" "$tmp/out" || fail "no refusal message: $(cat "$tmp/out")"
[ ! -e "$STUB/uploaded" ] || fail "files were uploaded to a published release"
grep -q "release upload" "$STUB/calls" && fail "gh release upload was called"

echo "== a draft whose SHA256SUMS.txt cannot be downloaded: stopped, nothing uploaded"
stub draft
artifact notarized
echo "aaaa  IF-20-9.9.9-macOS.pkg" > "$STUB/earlier-sums"
touch "$STUB/download-fails"
if "$here/release-draft.sh" "$tmp/art" > "$tmp/out" 2>&1; then fail "a draft's unreadable SHA256SUMS.txt was overwritten"; fi
grep -q "could not be downloaded" "$tmp/out" || fail "no message: $(cat "$tmp/out")"
[ ! -e "$STUB/uploaded" ] || fail "files were uploaded over an unread SHA256SUMS.txt"

echo "== a draft gh reports as neither draft nor published just before the upload: refused"
stub draft
artifact notarized
echo 1 > "$STUB/garbled-after"
if "$here/release-draft.sh" "$tmp/art" > "$tmp/out" 2>&1; then fail "uploaded without a positive draft state"; fi
grep -q "isDraft ''" "$tmp/out" || fail "no refusal message: $(cat "$tmp/out")"
[ ! -e "$STUB/uploaded" ] || fail "files were uploaded without a positive draft state"

echo "== a release gh cannot read: stopped, nothing created or uploaded"
stub draft
artifact notarized
touch "$STUB/view-error"
if "$here/release-draft.sh" "$tmp/art" > "$tmp/out" 2>&1; then fail "went on after gh failed to read the release"; fi
grep -q "cannot read the release" "$tmp/out" || fail "no message: $(cat "$tmp/out")"
grep -Eq "release (create|upload)" "$STUB/calls" && fail "created or uploaded after gh failed"

echo "== ci-gate.sh: a three-system run passes"
stub none
echo "101 completed success" > "$STUB/runs"
echo 3 > "$STUB/jobs-ok"
"$here/ci-gate.sh" deadbeef > /dev/null || fail "a successful three-system run did not pass"

echo "== ci-gate.sh: a Linux-only run, or a failed one, does not"
echo 1 > "$STUB/jobs-ok"
if "$here/ci-gate.sh" deadbeef > /dev/null 2>&1; then fail "a Linux-only run passed the gate"; fi
printf '101 completed failure\n' > "$STUB/runs"
if "$here/ci-gate.sh" deadbeef > /dev/null 2>&1; then fail "a failed run passed the gate"; fi
: > "$STUB/runs"
if "$here/ci-gate.sh" deadbeef > /dev/null 2>&1; then fail "no run at all passed the gate"; fi

echo "== test-release-draft.sh: all passed"

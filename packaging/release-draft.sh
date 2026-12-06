#!/usr/bin/env bash
# Puts the installers in <dir> into the DRAFT GitHub release of the tag $GITHUB_REF_NAME, as
# the CA-72's CI does (release.yml's publish job; packaging/test-release-draft.sh tests it):
#
#   packaging/release-draft.sh <dir>
#
# <dir> holds the release.yml checksums job's artifact: the installers, each with its .sha256,
# macos-signing-status.txt, LICENSE and THIRD-PARTY-NOTICES.txt.
#
# - A release that is already published is never changed: the script stops before uploading,
#   and uploads only when gh reports the release as a draft just before (an error or an
#   unexpected answer stops it too).
# - When the draft has a SHA256SUMS.txt that cannot be downloaded, the script stops rather than
#   replace it.
# - A macOS installer that is not notarised is left out (the signed one is added from a Mac,
#   packaging/README.md).
# - SHA256SUMS.txt lists this run's installers and keeps the draft's earlier lines for files
#   this run does not replace (a notarised macOS installer added by hand, say): this run's line
#   wins for a file both name.
#
# Needs gh with a token that can write the repository's releases.
set -euo pipefail

dir="${1:?usage: release-draft.sh <dir>}"
tag="${GITHUB_REF_NAME:?set GITHUB_REF_NAME (the v* tag)}"
version="${tag#v}"
cd "$dir"

# The tag's release: "draft", "published" or "none". Anything else gh says (an error other than
# "release not found", or an isDraft that is neither true nor false) stops the script.
errors="$(mktemp)"
earlier="$(mktemp -d)"
trap 'rm -rf "$earlier" "$errors"' EXIT
release_state() {
    local is_draft
    if is_draft="$(gh release view "$tag" --json isDraft --jq .isDraft 2> "$errors")"; then
        case "$is_draft" in
        true) echo draft ;;
        false) echo published ;;
        *) echo "release-draft.sh: gh says the release $tag has isDraft '$is_draft'; nothing is changed" >&2; return 1 ;;
        esac
    elif grep -qi 'release not found' "$errors"; then
        echo none
    else
        echo "release-draft.sh: cannot read the release $tag; nothing is changed: $(cat "$errors")" >&2
        return 1
    fi
}

state="$(release_state)"
if [ "$state" = published ]; then
    echo "release-draft.sh: the release $tag is already published; nothing is changed" >&2
    exit 1
fi

status="$(cat macos-signing-status.txt 2> /dev/null || echo missing)"
rm -f macos-signing-status.txt
if [ "$status" != notarized ]; then
    echo "release-draft.sh: the macOS installer is $status, not notarized: left out of the draft"
    rm -f IF-20-*-macOS.pkg IF-20-*-macOS.pkg.sha256
fi

ls IF-20-* > /dev/null 2>&1 || { echo "release-draft.sh: no installers in $dir" >&2; exit 1; }
if [ "$state" = draft ]; then
    # The draft's own SHA256SUMS.txt, when it has one, must be read: writing this run's over it
    # unread would drop the lines of files added by hand (the notarised macOS installer).
    assets="$(gh release view "$tag" --json assets --jq '.assets[].name')"
    if printf '%s\n' "$assets" | grep -qx SHA256SUMS.txt; then
        gh release download "$tag" -p SHA256SUMS.txt -D "$earlier" && [ -f "$earlier/SHA256SUMS.txt" ] || {
            echo "release-draft.sh: the draft $tag has a SHA256SUMS.txt that could not be downloaded; nothing is changed" >&2
            exit 1
        }
    fi
else
    gh release create "$tag" --draft --verify-tag --title "IF-20 $version" \
        --notes "Installers for macOS (11 or later, Apple silicon and Intel; when notarised), Windows (10 or 11, 64-bit) and Linux (x86-64). Check them against SHA256SUMS.txt. How to install: README.txt in the Linux archive, or the installers' own screens."
fi

# This run's lines first: sort -u keeps the first line for each file name.
# shellcheck disable=SC2046
sha256sum $(ls IF-20-* | grep -v '\.sha256$') > "$earlier/this-run.txt"
touch "$earlier/SHA256SUMS.txt"
cat "$earlier/this-run.txt" "$earlier/SHA256SUMS.txt" | sort -s -u -k2 > SHA256SUMS.txt
sha256sum -c "$earlier/this-run.txt"
cat SHA256SUMS.txt

# Again just before uploading: only a release gh positively reports as a draft is changed.
state="$(release_state)"
if [ "$state" != draft ]; then
    echo "release-draft.sh: the release $tag is $state, not a draft, just before the upload; nothing is uploaded" >&2
    exit 1
fi
gh release upload "$tag" ./* --clobber
echo "release-draft.sh: uploaded to the draft release $tag: $(ls | tr '\n' ' ')"

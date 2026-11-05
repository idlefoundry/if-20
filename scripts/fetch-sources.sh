#!/usr/bin/env bash
# Check the private source cache and fetch only missing files from the pinned URLs.
# Set MS20_SOURCES to select a cache and MS20_SOURCES_OFFLINE=1 to forbid downloads.
# Each new download requires the owner's approval through the lead.
set -uo pipefail
if (( $# != 0 )); then
    echo "FAILED unexpected arguments; select the cache with MS20_SOURCES" >&2
    exit 1
fi
here="$(cd "$(dirname "$0")/.." && pwd)" || exit 1
cache="${MS20_SOURCES:-$HOME/.cache/ms20-sources}"
manifest="$here/docs/circuit/sources/manifest.tsv"
offline="${MS20_SOURCES_OFFLINE:-0}"
for tool in sha256sum curl mktemp; do
    command -v "$tool" >/dev/null || { echo "FAILED missing tool: $tool" >&2; exit 1; }
done
[[ "$offline" == 0 || "$offline" == 1 ]] || { echo "FAILED MS20_SOURCES_OFFLINE must be 0 or 1" >&2; exit 1; }
[[ -r "$manifest" ]] || { echo "FAILED unreadable manifest: $manifest" >&2; exit 1; }
mkdir -p "$cache" || exit 1
temporary=""
trap '[[ -z "$temporary" ]] || rm -f -- "$temporary"' EXIT
status=0
count=0
verified=0
while IFS=$'\t' read -r path url sha tag notes || [[ -n "$path" ]]; do
    if [[ "$path" == path ]]; then
        [[ "$url" == url && "$sha" == sha256 && "$tag" == tag && "$notes" == notes ]] || exit 1
        continue
    fi
    count=$((count + 1))
    if [[ -z "$path" || "$path" == /* || "$path" == *..* || ! "$url" =~ ^https?:// || ! "$sha" =~ ^[0-9a-f]{64}$ || ! "$tag" =~ ^[PDTW]$ || -z "$notes" ]]; then
        echo "FAILED malformed manifest row $count" >&2
        status=1
        continue
    fi
    dest="$cache/$path"
    if [[ ! -e "$dest" ]]; then
        if [[ "$offline" == 1 ]]; then
            echo "MISSING $path (offline; no download attempted)" >&2
            status=1
            continue
        fi
        mkdir -p "$(dirname "$dest")" || exit 1
        temporary="$(mktemp "$dest.partial.XXXXXX")" || exit 1
        if ! curl --fail --location --silent --show-error --user-agent 'Mozilla/5.0' --max-filesize 500000000 -o "$temporary" "$url"; then
            echo "FAILED fetch: $path" >&2
            rm -f -- "$temporary"
            temporary=""
            status=1
            continue
        fi
        got="$(sha256sum "$temporary")" || exit 1
        if [[ "${got%% *}" != "$sha" ]]; then
            echo "MISMATCH $path (downloaded bytes rejected)" >&2
            rm -f -- "$temporary"
            temporary=""
            status=1
            continue
        fi
        mv -- "$temporary" "$dest" || exit 1
        temporary=""
    fi
    if [[ ! -f "$dest" ]] || ! got="$(sha256sum "$dest")"; then
        echo "FAILED unreadable file: $path" >&2
        status=1
    elif [[ "${got%% *}" != "$sha" ]]; then
        echo "MISMATCH $path (cached bytes retained; no download attempted)" >&2
        status=1
    else
        verified=$((verified + 1))
    fi
done < "$manifest"
if [[ "$count" == 0 ]]; then
    echo "FAILED empty manifest" >&2
    status=1
fi
echo "Verified $verified of $count sources; exit $status."
exit "$status"

# Sourced by packaging/<os>/package.sh: the paths, the version and the licence files every
# installer carries. Not run on its own.
#
#   root      the repository
#   version   [workspace.package] version in Cargo.toml (the release tag is v<version>)
#   bundles   <target>/bundled, where scripts/bundle.sh leaves IF-20.clap and IF-20.vst3
#   out       <target>/packages, where the installers go
#   work      <target>/packaging/<os>, emptied first
# shellcheck shell=bash

root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd)"
version="$(sed -n 's/^version = "\(.*\)"/\1/p' "$root/Cargo.toml" | head -n 1)"
if [ -z "$version" ]; then
    echo "packaging: no version in $root/Cargo.toml" >&2
    exit 1
fi
# One version for the installers and the plug-in's own (CARGO_PKG_VERSION, which hosts show).
if ! grep -qx 'version.workspace = true' "$root/crates/if20-plugin/Cargo.toml"; then
    echo "packaging: crates/if20-plugin/Cargo.toml must inherit the workspace version (version.workspace = true)" >&2
    exit 1
fi
target_dir="${CARGO_TARGET_DIR:-$root/target}"
mkdir -p "$target_dir"
target_dir="$(cd "$target_dir" && pwd)"
bundles="$target_dir/bundled"
out="$target_dir/packages"

# The licence files every installer carries: the plug-in's own (MIT OR Apache-2.0 plus
# TRADEMARKS.md) combined as LICENSE.txt (and individually in licenses/), the notices of
# everything built into it (scripts/notices.py) as THIRD-PARTY-NOTICES.txt, and, in licenses/,
# the vendored sources' own licence files (third_party/: the CLAP headers and the macOS Audio
# Unit's wrapper and SDK), whose texts the notices quote as well.
vendored_licences=(
    "third_party/clap/LICENSE:clap-LICENSE.txt"
    "third_party/clap-wrapper/LICENSE:clap-wrapper-LICENSE.txt"
    "third_party/AudioUnitSDK/LICENSE.txt:AudioUnitSDK-LICENSE.txt"
)

# write_combined_license <dest>: writes MIT + Apache-2.0 + TRADEMARKS.md into one plain-text
# LICENSE.txt for installer licence screens and bundle Resources.
write_combined_license() {
    {
        cat "$root/LICENSE-MIT"
        printf '\n==============================================================================\n\n'
        cat "$root/LICENSE-APACHE"
        printf '\n==============================================================================\n\n'
        cat "$root/TRADEMARKS.md"
    } > "$1"
}

# packaging_start <os>: checks the bundles and licence files are there and empties the work dir.
packaging_start() {
    work="$target_dir/packaging/$1"
    rm -rf "$work"
    mkdir -p "$work" "$out"
    local b f
    for b in IF-20.clap IF-20.vst3; do
        if [ ! -e "$bundles/$b" ]; then
            echo "packaging: $bundles/$b is missing: build the bundles first (scripts/bundle.sh)" >&2
            exit 1
        fi
    done
    for f in LICENSE-MIT LICENSE-APACHE TRADEMARKS.md THIRD-PARTY-NOTICES.txt "${vendored_licences[@]%%:*}"; do
        [ -f "$root/$f" ] || { echo "packaging: $root/$f is missing" >&2; exit 1; }
    done
}

# docs <dir>: LICENSE.txt and THIRD-PARTY-NOTICES.txt in <dir>, the individual and vendored
# licences in <dir>/licenses.
docs() {
    local f
    mkdir -p "$1/licenses"
    write_combined_license "$1/LICENSE.txt"
    cp "$root/LICENSE-MIT" "$1/licenses/LICENSE-MIT.txt"
    cp "$root/LICENSE-APACHE" "$1/licenses/LICENSE-APACHE.txt"
    cp "$root/TRADEMARKS.md" "$1/licenses/TRADEMARKS.md"
    cp "$root/THIRD-PARTY-NOTICES.txt" "$1/THIRD-PARTY-NOTICES.txt"
    for f in "${vendored_licences[@]}"; do
        cp "$root/${f%%:*}" "$1/licenses/${f#*:}"
    done
}

# A SHA-256 line for <file>, as sha256sum writes it.
sha256_line() {
    (cd "$(dirname "$1")" && if command -v sha256sum > /dev/null; then
        sha256sum "$(basename "$1")"
    else
        shasum -a 256 "$(basename "$1")"
    fi)
}

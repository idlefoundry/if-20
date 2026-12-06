#!/usr/bin/env bash
# Installs the Linux release archive into a throwaway home and prefix, validates the installed
# copies, and uninstalls them again, as a user would:
#
#   packaging/linux/test-install.sh [<target>/packages/IF-20-<version>-Linux-x86_64.tar.gz]
#
# 1. unpacks the archive into a fresh temporary folder;
# 2. HOME=<temp home> ./install.sh: IF-20.clap in ~/.clap and IF-20.vst3 in ~/.vst3, both
#    binaries -rwxr-xr-x, the licences in ~/.local/share/doc/IF-20;
# 3. scripts/validate.sh on the installed copies (clap-validator, pluginval, Steinberg's VST3
#    validator; IF20_NO_FETCH, CLAP_VALIDATOR, PLUGINVAL, VST3_VALIDATOR and IF20_VALIDATORS
#    pass through, see that script);
# 4. installs again over the first copy (an upgrade), then HOME=<temp home> ./uninstall.sh,
#    which must leave nothing, and again, which must change nothing;
# 5. the same install and uninstall with --prefix <temp prefix>.
#
# Nothing outside the temporary folder is touched; it is removed at the end.
set -euo pipefail

root="$(cd "$(dirname "$0")/../.." && pwd)"
archive="${1:-}"
if [ -z "$archive" ]; then
    archive="$(ls -t "${CARGO_TARGET_DIR:-$root/target}"/packages/IF-20-*-Linux-*.tar.gz 2> /dev/null | head -n 1 || true)"
fi
[ -f "$archive" ] || { echo "test-install.sh: no archive (run packaging/linux/package.sh first)" >&2; exit 1; }
archive="$(cd "$(dirname "$archive")" && pwd)/$(basename "$archive")"

tmp="$(mktemp -d "${TMPDIR:-/tmp}/if20-install-test.XXXXXX")"
tmp="$(cd "$tmp" && pwd -P)"
trap 'rm -rf "$tmp"' EXIT
mkdir -p "$tmp/unpacked" "$tmp/home" "$tmp/prefix"
tar -C "$tmp/unpacked" -xzf "$archive"
pkg="$(find "$tmp/unpacked" -mindepth 1 -maxdepth 1 -type d | head -n 1)"
fail() { echo "test-install.sh: FAIL: $*" >&2; exit 1; }

expect_mode() {
    local got
    got="$(stat -c %A "$1")"
    [ "$got" = "$2" ] || fail "$1 is $got, not $2"
    echo "  $got  $1"
}

echo "== archive $(basename "$archive")"
for f in IF-20.clap IF-20.vst3 install.sh uninstall.sh README.txt LICENSE.txt THIRD-PARTY-NOTICES.txt \
    licenses/clap-LICENSE.txt licenses/clap-wrapper-LICENSE.txt \
    licenses/AudioUnitSDK-LICENSE.txt IF-20.vst3/Contents/Resources/LICENSE.txt; do
    [ -e "$pkg/$f" ] || fail "the archive has no $f"
done
expect_mode "$pkg/install.sh" -rwxr-xr-x
expect_mode "$pkg/uninstall.sh" -rwxr-xr-x
expect_mode "$pkg/IF-20.clap" -rwxr-xr-x

home="$tmp/home"
echo "== HOME=$home ./install.sh"
HOME="$home" XDG_DATA_HOME= "$pkg/install.sh"
clap="$home/.clap/IF-20.clap"
vst3="$home/.vst3/IF-20.vst3"
expect_mode "$clap" -rwxr-xr-x
expect_mode "$vst3/Contents/x86_64-linux/IF-20.so" -rwxr-xr-x
for f in LICENSE.txt THIRD-PARTY-NOTICES.txt licenses/clap-wrapper-LICENSE.txt; do
    [ -f "$home/.local/share/doc/IF-20/$f" ] || fail "no $f in ~/.local/share/doc/IF-20"
done
cmp -s "$clap" "$pkg/IF-20.clap" || fail "the installed IF-20.clap differs from the archive's"

echo "== validators on the installed copies"
IF20_CLAP_BUNDLE="$clap" IF20_VST3_BUNDLE="$vst3" "$root/scripts/validate.sh"

echo "== ./install.sh again (an upgrade over the installed copy)"
HOME="$home" XDG_DATA_HOME= "$pkg/install.sh" > /dev/null
[ ! -e "$home/.vst3/IF-20.vst3.new" ] || fail "install.sh left IF-20.vst3.new"
expect_mode "$clap" -rwxr-xr-x

echo "== HOME=$home ./uninstall.sh"
HOME="$home" XDG_DATA_HOME= "$pkg/uninstall.sh"
left="$(cd "$home" && find . -mindepth 1 | grep -v '^\./\.local$' | grep -v '^\./\.local/share$' | grep -v '^\./\.local/share/doc$' || true)"
[ -z "$left" ] || fail "uninstall.sh left: $left"
echo "== ./uninstall.sh again (nothing to remove)"
HOME="$home" XDG_DATA_HOME= "$pkg/uninstall.sh"

prefix="$tmp/prefix"
echo "== ./install.sh --prefix $prefix, under umask 077"
(umask 077 && HOME="$home" "$pkg/install.sh" --prefix "$prefix")
for d in "$prefix/lib" "$prefix/lib/clap" "$prefix/lib/vst3" "$prefix/lib/vst3/IF-20.vst3" \
    "$prefix/lib/vst3/IF-20.vst3/Contents" "$prefix/share/doc/IF-20" "$prefix/share/doc/IF-20/licenses"; do
    expect_mode "$d" drwxr-xr-x
done
expect_mode "$prefix/share/doc/IF-20/LICENSE.txt" -rw-r--r--
expect_mode "$prefix/lib/clap/IF-20.clap" -rwxr-xr-x
expect_mode "$prefix/lib/vst3/IF-20.vst3/Contents/x86_64-linux/IF-20.so" -rwxr-xr-x
[ -f "$prefix/share/doc/IF-20/LICENSE.txt" ] || fail "no licence in $prefix/share/doc/IF-20"
echo "== ./install.sh --uninstall --prefix $prefix"
HOME="$home" "$pkg/install.sh" --uninstall --prefix "$prefix"
[ ! -e "$prefix/lib/clap/IF-20.clap" ] && [ ! -e "$prefix/lib/vst3/IF-20.vst3" ] &&
    [ ! -e "$prefix/share/doc/IF-20" ] || fail "uninstall --prefix left files in $prefix"

echo "== test-install.sh: install, validators, upgrade and uninstall all passed"

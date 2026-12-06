#!/usr/bin/env bash
# Installs the macOS installer for every user, validates the installed copies and removes them
# again (CI's macOS runners, where sudo needs no password):
#
#   packaging/macos/test-install.sh [<target>/packages/IF-20-<version>-macOS.pkg]
#
# Checks IF-20.vst3, IF-20.clap and IF-20.component in /Library/Audio/Plug-Ins/{VST3,CLAP,
# Components}, each universal with its licences, runs scripts/validate.sh on the installed
# copies (the Audio Unit with auval -strict and pluginval, where Installer put it), then removes
# the three bundles and forgets their package receipts. It changes the machine's plug-in
# folders: do not run it on a Mac with an IF-20 installed that you want to keep.
set -euo pipefail

root="$(cd "$(dirname "$0")/../.." && pwd)"
pkg="${1:-}"
if [ -z "$pkg" ]; then
    pkg="$(ls -t "${CARGO_TARGET_DIR:-$root/target}"/packages/IF-20-*-macOS.pkg 2> /dev/null | head -n 1 || true)"
fi
[ -f "$pkg" ] || { echo "test-install.sh: no installer (run packaging/macos/package.sh first)" >&2; exit 1; }
fail() { echo "test-install.sh: FAIL: $*" >&2; exit 1; }

plugins=/Library/Audio/Plug-Ins
echo "== sudo installer -pkg $(basename "$pkg") -target /"
sudo installer -pkg "$pkg" -target / -verboseR
for b in VST3/IF-20.vst3 CLAP/IF-20.clap Components/IF-20.component; do
    bin="$plugins/$b/Contents/MacOS/IF-20"
    [ -f "$bin" ] || fail "not installed: $plugins/$b"
    for arch in arm64 x86_64; do lipo "$bin" -verify_arch "$arch" || fail "$bin has no $arch slice"; done
    [ -f "$plugins/$b/Contents/Resources/LICENSE.txt" ] || fail "$plugins/$b has no LICENSE.txt"
    codesign --verify --strict "$plugins/$b" || fail "$plugins/$b's signature does not verify"
    echo "  $plugins/$b ($(lipo -archs "$bin"))"
done
for id in vst3 clap component; do
    pkgutil --pkg-info "com.idlefoundry.if-20.$id.pkg" > /dev/null || fail "no receipt for com.idlefoundry.if-20.$id.pkg"
done

echo "== validators on the installed copies"
IF20_CLAP_BUNDLE="$plugins/CLAP/IF-20.clap" IF20_VST3_BUNDLE="$plugins/VST3/IF-20.vst3" \
    IF20_COMPONENT_BUNDLE="$plugins/Components/IF-20.component" "$root/scripts/validate.sh"

echo "== remove"
sudo rm -rf "$plugins/VST3/IF-20.vst3" "$plugins/CLAP/IF-20.clap" "$plugins/Components/IF-20.component"
for id in vst3 clap component; do sudo pkgutil --forget "com.idlefoundry.if-20.$id.pkg" > /dev/null; done
echo "== test-install.sh: install, validators and removal all passed"

#!/usr/bin/env bash
# Installs the Windows installer silently, validates the installed copies and uninstalls them
# again (CI's Windows runners, which run as an administrator; from Git Bash):
#
#   packaging/windows/test-install.sh [<target>/packages/IF-20-<version>-Windows-setup.exe]
#
# Checks IF-20.vst3 in Common Files\VST3, IF-20.clap in Common Files\CLAP, the desktop
# application IF-20.exe and the licences in Program Files\Idle Foundry\IF-20 and the
# application's Start menu shortcut, runs the installed application's --help (exit 0; no window,
# no device) and scripts/validate.sh on the installed plug-ins, then the uninstaller, which must
# remove all of them. It changes the machine's plug-in folders: do not
# run it on a machine with an IF-20 installed that you want to keep.
set -euo pipefail

root="$(cd "$(dirname "$0")/../.." && pwd)"
setup="${1:-}"
if [ -z "$setup" ]; then
    setup="$(ls -t "${CARGO_TARGET_DIR:-$root/target}"/packages/IF-20-*-Windows-setup.exe 2> /dev/null | head -n 1 || true)"
fi
[ -f "$setup" ] || { echo "test-install.sh: no installer (run packaging/windows/package.sh first)" >&2; exit 1; }
fail() { echo "test-install.sh: FAIL: $*" >&2; exit 1; }

cf="$(cygpath -u "${COMMONPROGRAMFILES:-C:\\Program Files\\Common Files}")"
pf="$(cygpath -u "${PROGRAMFILES:-C:\\Program Files}")"
clap="$cf/CLAP/IF-20.clap"
vst3="$cf/VST3/IF-20.vst3"
app="$pf/Idle Foundry/IF-20"
programdata="$(cygpath -u "${PROGRAMDATA:-C:\\ProgramData}")"
shortcut="$programdata/Microsoft/Windows/Start Menu/Programs/IF-20.lnk"
log="$(mktemp -d)"

echo "== $(basename "$setup") /VERYSILENT"
rc=0
MSYS2_ARG_CONV_EXCL='*' "$setup" /VERYSILENT /SUPPRESSMSGBOXES /NORESTART "/LOG=$(cygpath -w "$log/install.log")" || rc=$?
if [ "$rc" != 0 ]; then
    cat "$log/install.log" || true
    fail "the installer exited $rc"
fi
for f in "$clap" "$vst3/Contents/x86_64-win/IF-20.vst3" "$vst3/Contents/Resources/LICENSE.txt" \
    "$app/LICENSE.txt" "$app/THIRD-PARTY-NOTICES.txt" "$app/licenses/clap-LICENSE.txt" "$app/unins000.exe" \
    "$app/IF-20.exe" "$app/if20-mcp.exe" "$app/IF-20.ico" "$shortcut"; do
    [ -f "$f" ] || fail "not installed: $f"
    echo "  $f"
done

echo "== the installed application's --help"
help="$("$app/IF-20.exe" --help)" || fail "IF-20.exe --help exited $?"
case "$help" in "IF-20 standalone"*) ;; *) fail "IF-20.exe --help printed: $help" ;; esac
echo "  $app/IF-20.exe --help: exit 0"

echo "== the installed agents' bridge's --version"
mcp="$("$app/if20-mcp.exe" --version)" || fail "if20-mcp.exe --version exited $?"
case "$mcp" in "if20-mcp "[0-9]*) ;; *) fail "if20-mcp.exe --version printed: $mcp" ;; esac
echo "  $app/if20-mcp.exe --version: $mcp"

echo "== validators on the installed copies"
IF20_CLAP_BUNDLE="$clap" IF20_VST3_BUNDLE="$vst3" "$root/scripts/validate.sh"

echo "== uninstall"
MSYS2_ARG_CONV_EXCL='*' "$app/unins000.exe" /VERYSILENT /SUPPRESSMSGBOXES /NORESTART
# The uninstaller hands over to a copy of itself and returns at once: wait for it.
for _ in $(seq 1 120); do
    [ ! -e "$clap" ] && [ ! -e "$vst3" ] && [ ! -e "$app" ] && [ ! -e "$shortcut" ] && break
    sleep 1
done
for f in "$clap" "$vst3" "$app" "$shortcut"; do
    [ ! -e "$f" ] || fail "the uninstaller left $f"
done
echo "== test-install.sh: install, application, validators and uninstall all passed"

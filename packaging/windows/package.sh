#!/usr/bin/env bash
# Makes the Windows installer from the bundles in <target>/bundled (scripts/bundle.sh), with
# Inno Setup 6, from Git Bash, as the CA-72's scripts/package.sh does:
#
#   <target>/packages/IF-20-<version>-Windows-setup.exe (and its .sha256)
#
# It stages IF-20.vst3 (with LICENSE.txt and the notices in Contents/Resources), IF-20.clap,
# the desktop application IF-20.exe and its IF-20.ico (scripts/standalone.sh), LICENSE.txt,
# THIRD-PARTY-NOTICES.txt and licenses/, and compiles IF-20.iss with the version from
# Cargo.toml. $IF20_ISCC names ISCC.exe when it is not in its usual place.
#
# Authenticode signing is optional, so that pull requests and local builds work without a
# certificate:
#
#   IF20_WINDOWS_SIGN_PFX       a code-signing certificate (.pfx): signs the plug-in binaries
#                               and the application before they are packed, then the installer
#                               and uninstaller
#   IF20_WINDOWS_SIGN_PASSWORD  its password
#   IF20_WINDOWS_TIMESTAMP_URL  an RFC 3161 timestamp server (default DigiCert's)
#   IF20_SIGNTOOL               signtool.exe, when not found in the Windows SDK
set -euo pipefail

case "$(uname -s)" in
MINGW* | MSYS* | CYGWIN*) ;;
*) echo "windows/package.sh: Windows (Git Bash) only" >&2; exit 1 ;;
esac
# shellcheck source=../common.sh
. "$(dirname "$0")/../common.sh"
packaging_start windows

for f in IF-20.exe if20-mcp.exe IF-20.ico; do
    if [ ! -e "$bundles/$f" ]; then
        echo "windows/package.sh: $bundles/$f is missing: build the application first (scripts/standalone.sh)" >&2
        exit 1
    fi
done
stage="$work/stage"
mkdir -p "$stage"
cp -R "$bundles/IF-20.vst3" "$stage/"
cp "$bundles/IF-20.clap" "$bundles/IF-20.exe" "$bundles/if20-mcp.exe" "$bundles/IF-20.ico" "$stage/"
mkdir -p "$stage/IF-20.vst3/Contents/Resources"
docs "$stage/IF-20.vst3/Contents/Resources"
docs "$stage"

# Inno Setup's version resource takes numbers only: 0.2.0-beta.1 is 0.2.0 there.
numeric="$(echo "$version" | sed 's/[^0-9.].*$//')"

iscc="${IF20_ISCC:-}"
if [ -z "$iscc" ]; then
    for c in "/c/Program Files (x86)/Inno Setup 6/ISCC.exe" "/c/Program Files/Inno Setup 6/ISCC.exe" \
        "$(cygpath -u "${LOCALAPPDATA:-C:\\}")/Programs/Inno Setup 6/ISCC.exe"; do
        [ -f "$c" ] && { iscc="$c"; break; }
    done
fi
[ -n "$iscc" ] || { echo "windows/package.sh: Inno Setup 6 (ISCC.exe) not found; set IF20_ISCC" >&2; exit 1; }

signing=()
if [ -n "${IF20_WINDOWS_SIGN_PFX:-}" ]; then
    : "${IF20_WINDOWS_SIGN_PASSWORD:?Set the password of the certificate (IF20_WINDOWS_SIGN_PASSWORD)}"
    signtool="${IF20_SIGNTOOL:-}"
    if [ -z "$signtool" ]; then
        signtool="$(ls -d "/c/Program Files (x86)/Windows Kits/10/bin/"*/x64/signtool.exe 2> /dev/null | sort -V | tail -n 1 || true)"
    fi
    [ -x "$signtool" ] || { echo "windows/package.sh: signtool.exe not found; set IF20_SIGNTOOL" >&2; exit 1; }
    ts="${IF20_WINDOWS_TIMESTAMP_URL:-http://timestamp.digicert.com}"
    pfx="$(cygpath -w "$IF20_WINDOWS_SIGN_PFX")"
    sign_args=(sign /fd sha256 /f "$pfx" /p "$IF20_WINDOWS_SIGN_PASSWORD" /tr "$ts" /td sha256)
    # The binaries the hosts load and the application, before Inno Setup packs them.
    for f in "$stage/IF-20.clap" "$stage/IF-20.vst3/Contents/x86_64-win/IF-20.vst3" \
        "$stage/IF-20.vst3/Contents/Resources/IF-20.clap" "$stage/IF-20.exe" \
        "$stage/if20-mcp.exe"; do
        MSYS2_ARG_CONV_EXCL='*' "$signtool" "${sign_args[@]}" "$(cygpath -w "$f")"
        MSYS2_ARG_CONV_EXCL='*' "$signtool" verify /pa "$(cygpath -w "$f")"
    done
    # Inno Setup's own signing command ($f is the file, already quoted by Inno Setup; $q a quote;
    # $$ a dollar sign): the installer and the uninstaller it carries. Each of our values quoted,
    # so that a password or path with spaces stays one argument; a double quote cannot be passed
    # through it.
    case "$IF20_WINDOWS_SIGN_PASSWORD$pfx$ts" in
    *'"'*) echo 'windows/package.sh: the password, certificate path or timestamp URL holds a double quote' >&2; exit 1 ;;
    esac
    inno() { printf '%s' "${1//\$/\$\$}"; }
    signing=("/Sif20=\$q$(inno "$(cygpath -w "$signtool")")\$q sign /fd sha256 /f \$q$(inno "$pfx")\$q /p \$q$(inno "$IF20_WINDOWS_SIGN_PASSWORD")\$q /tr \$q$(inno "$ts")\$q /td sha256 \$f" /DSign)
fi

# Git Bash would take ISCC's /switches for paths and rewrite them.
MSYS2_ARG_CONV_EXCL='*' "$iscc" /Q "/DVersion=$version" "/DNumericVersion=$numeric" \
    "/DStage=$(cygpath -w "$stage")" "/DOutput=$(cygpath -w "$out")" ${signing[@]+"${signing[@]}"} \
    "$(cygpath -w "$root/packaging/windows/IF-20.iss")"
setup="$out/IF-20-$version-Windows-setup.exe"
[ -f "$setup" ] || { echo "windows/package.sh: ISCC made no $setup" >&2; exit 1; }
if [ -n "${IF20_WINDOWS_SIGN_PFX:-}" ]; then
    MSYS2_ARG_CONV_EXCL='*' "$signtool" verify /pa "$(cygpath -w "$setup")"
fi
sha256_line "$setup" > "$setup.sha256"
echo "$setup"

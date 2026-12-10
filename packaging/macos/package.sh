#!/usr/bin/env bash
# Makes the macOS installer from the bundles in <target>/bundled, as the CA-72's
# scripts/package.sh does:
#
#   <target>/packages/IF-20-<version>-macOS.pkg (and its .sha256)
#
# Build the bundles first, universal: IF20_UNIVERSAL=1 scripts/bundle.sh (IF-20.clap,
# IF-20.vst3 and the Audio Unit IF-20.component, Apple silicon and Intel, macOS 11.0), and the
# desktop application, scripts/standalone.sh (IF-20.app, universal too). This script stages a
# copy of each, sets its identifier, version, minimum system and copyright, puts LICENSE.txt,
# THIRD-PARTY-NOTICES.txt and licenses/ in its Contents/Resources, signs it (the application
# with scripts/standalone/entitlements.plist, for the audio input it may use), makes one
# component package per format (pkgbuild; the application's installs in /Applications) and the
# product installer (productbuild, distribution.xml.in, with the welcome, licence and conclusion
# screens in resources/), then checks the installer's payload: every binary universal and for
# macOS 11.0.
#
# Signing is optional, so that pull requests and local builds work without Apple credentials:
#
#   IF20_MACOS_SIGN_APP        a "Developer ID Application" identity: signs the bundles with
#                              the hardened runtime and a secure timestamp (else ad hoc)
#   IF20_MACOS_SIGN_INSTALLER  a "Developer ID Installer" identity: signs the .pkg (else
#                              unsigned)
#   IF20_NOTARY_PROFILE        a notarytool keychain profile (xcrun notarytool
#                              store-credentials): notarises and staples the .pkg
#   IF20_NOTARY_KEYCHAIN       the keychain that holds that profile, when not the default
#   IF20_REQUIRE_NOTARIZATION  1 for a public release: missing credentials, or Apple or
#                              Gatekeeper refusing the installer, then stop packaging
#
# Either both identities are set or neither; a notarised installer needs both. Without them
# the installer still builds and installs (right-click, Open, on another Mac), which is what CI
# checks on every change.
set -euo pipefail

if [ "$(uname -s)" != Darwin ]; then
    echo "macos/package.sh: macOS only" >&2
    exit 1
fi
# shellcheck source=../common.sh
. "$(dirname "$0")/../common.sh"
packaging_start macos
here="$root/packaging/macos"
min_macos=11.0

if [ ! -e "$bundles/IF-20.component" ]; then
    echo "macos/package.sh: $bundles/IF-20.component is missing: build it with IF20_UNIVERSAL=1 scripts/bundle.sh" >&2
    exit 1
fi
if [ ! -e "$bundles/IF-20.app" ]; then
    echo "macos/package.sh: $bundles/IF-20.app is missing: build it with scripts/standalone.sh" >&2
    exit 1
fi
# Never notarise an unsigned payload, or sign only the outer package.
if [ -n "${IF20_MACOS_SIGN_APP:-}${IF20_MACOS_SIGN_INSTALLER:-}${IF20_NOTARY_PROFILE:-}" ] ||
    [ "${IF20_REQUIRE_NOTARIZATION:-0}" = 1 ]; then
    : "${IF20_MACOS_SIGN_APP:?Set the Developer ID Application identity (IF20_MACOS_SIGN_APP)}"
    : "${IF20_MACOS_SIGN_INSTALLER:?Set the Developer ID Installer identity (IF20_MACOS_SIGN_INSTALLER)}"
fi
if [ "${IF20_REQUIRE_NOTARIZATION:-0}" = 1 ]; then
    : "${IF20_NOTARY_PROFILE:?Set the notarytool keychain profile for a public release (IF20_NOTARY_PROFILE)}"
fi

# The lowest macOS a Mach-O slice claims (as package-macos.sh's check).
minos() {
    otool -arch "$2" -l "$1" | awk '
        /LC_BUILD_VERSION/ { b = 1 } b && $1 == "minos" { print $2; exit }
        /LC_VERSION_MIN_MACOSX/ { v = 1 } v && $1 == "version" { print $2; exit }'
}
# universal <binary>: Apple silicon and Intel, each for macOS 11.0.
universal() {
    local arch got
    for arch in arm64 x86_64; do
        lipo "$1" -verify_arch "$arch" ||
            { echo "macos/package.sh: $1 has no $arch slice: build with IF20_UNIVERSAL=1" >&2; exit 1; }
        got="$(minos "$1" "$arch")"
        [ "$got" = "$min_macos" ] ||
            { echo "macos/package.sh: $1 ($arch) targets macOS $got, not $min_macos" >&2; exit 1; }
    done
}

# sign <bundle> [codesign options]: the Developer ID identity with the hardened runtime, else
# ad hoc.
sign() {
    local b="$1"
    shift
    if [ -n "${IF20_MACOS_SIGN_APP:-}" ]; then
        codesign --force --timestamp --options runtime "$@" --sign "$IF20_MACOS_SIGN_APP" "$b"
    else
        codesign --force "$@" --sign - "$b"
    fi
    codesign --verify --strict --verbose=2 "$b"
}

stage="$work/stage"
pkgs="$work/pkgs"
mkdir -p "$stage/VST3" "$stage/CLAP" "$stage/Components" "$stage/Applications" "$pkgs"
ditto "$bundles/IF-20.vst3" "$stage/VST3/IF-20.vst3"
ditto "$bundles/IF-20.clap" "$stage/CLAP/IF-20.clap"
ditto "$bundles/IF-20.component" "$stage/Components/IF-20.component"

# The CLAP before VST3 and AUv2, which each carry that same CLAP, signed.
for kind in clap vst3 component; do
    case "$kind" in
    component) dir=Components ;;
    *) dir="$(echo "$kind" | tr '[:lower:]' '[:upper:]')" ;;
    esac
    b="$stage/$dir/IF-20.$kind"
    plist="$b/Contents/Info.plist"
    universal "$b/Contents/MacOS/IF-20"
    if [ "$kind" = vst3 ] || [ "$kind" = component ]; then
        if [ ! -d "$b/Contents/PlugIns/IF-20.clap" ]; then
            echo "macos/package.sh: $b has no embedded IF-20.clap (clap-wrapper's MACOS_EMBEDDED_CLAP_LOCATION)" >&2
            exit 1
        fi
        rm -rf "$b/Contents/PlugIns/IF-20.clap"
        ditto "$stage/CLAP/IF-20.clap" "$b/Contents/PlugIns/IF-20.clap"
    fi
    if [ "$kind" != component ]; then
        # package-macos.sh writes these; set again so that the installer's are certain.
        plutil -replace CFBundleIdentifier -string "com.idlefoundry.if-20.$kind" "$plist"
    fi
    plutil -replace CFBundleShortVersionString -string "$version" "$plist"
    plutil -replace CFBundleVersion -string "$version" "$plist"
    plutil -replace LSMinimumSystemVersion -string "$min_macos" "$plist"
    plutil -replace NSHumanReadableCopyright -string "© 2026 Idle Foundry Ltd. Apache-2.0." "$plist"
    mkdir -p "$b/Contents/Resources"
    docs "$b/Contents/Resources"
    sign "$b"
    # Not relocatable: Installer would otherwise put it wherever it finds a bundle of the same
    # identifier (a build folder, say) rather than in the plug-ins' folder. And not
    # version-checked, so that any version installs over any other.
    pkgbuild --analyze --root "$stage/$dir" "$work/$kind.plist" > /dev/null
    plutil -replace 0.BundleIsRelocatable -bool NO "$work/$kind.plist"
    plutil -replace 0.BundleIsVersionChecked -bool NO "$work/$kind.plist"
    # (On macOS 15 and later pkgbuild prints "write: Permission denied" for each file that
    # carries the protected com.apple.provenance attribute; the payload is whole.)
    pkgbuild --quiet --root "$stage/$dir" --component-plist "$work/$kind.plist" \
        --install-location "/Library/Audio/Plug-Ins/$dir" \
        --identifier "com.idlefoundry.if-20.$kind.pkg" --version "$version" \
        "$pkgs/$kind.pkg"
done

# The desktop application, in /Applications: its own identifier, the plug-ins' version.
ditto "$bundles/IF-20.app" "$stage/Applications/IF-20.app"
app="$stage/Applications/IF-20.app"
plist="$app/Contents/Info.plist"
universal "$app/Contents/MacOS/if20-standalone"
universal "$app/Contents/MacOS/if20-mcp"
[ "$(plutil -extract CFBundleIdentifier raw -o - "$plist")" = com.idlefoundry.if20.standalone ] ||
    { echo "macos/package.sh: IF-20.app is not com.idlefoundry.if20.standalone" >&2; exit 1; }
plutil -replace CFBundleShortVersionString -string "$version" "$plist"
plutil -replace CFBundleVersion -string "$version" "$plist"
plutil -replace LSMinimumSystemVersion -string "$min_macos" "$plist"
plutil -replace NSHumanReadableCopyright -string "© 2026 Idle Foundry Ltd. Apache-2.0." "$plist"
docs "$app/Contents/Resources"
# The MCP bridge beside the application is nested code: signed before the bundle around it.
sign "$app/Contents/MacOS/if20-mcp"
sign "$app" --entitlements "$root/scripts/standalone/entitlements.plist"
pkgbuild --analyze --root "$stage/Applications" "$work/standalone.plist" > /dev/null
plutil -replace 0.BundleIsRelocatable -bool NO "$work/standalone.plist"
plutil -replace 0.BundleIsVersionChecked -bool NO "$work/standalone.plist"
pkgbuild --quiet --root "$stage/Applications" --component-plist "$work/standalone.plist" \
    --install-location /Applications \
    --identifier com.idlefoundry.if-20.standalone.pkg --version "$version" \
    "$pkgs/standalone.pkg"

resources="$work/resources"
mkdir -p "$resources"
write_combined_license "$resources/LICENSE.txt"
for f in welcome.html conclusion.html; do
    sed "s/@VERSION@/$version/g" "$here/resources/$f" > "$resources/$f"
done
sed "s/@VERSION@/$version/g" "$here/distribution.xml.in" > "$work/distribution.xml"
grep -q "<os-version min=\"$min_macos\"/>" "$work/distribution.xml" ||
    { echo "macos/package.sh: distribution.xml.in does not require macOS $min_macos" >&2; exit 1; }

pkg="$work/IF-20-$version-macOS.pkg"
final="$out/IF-20-$version-macOS.pkg"
signing=()
[ -n "${IF20_MACOS_SIGN_INSTALLER:-}" ] && signing=(--sign "$IF20_MACOS_SIGN_INSTALLER" --timestamp)
productbuild --quiet --distribution "$work/distribution.xml" --resources "$resources" \
    --package-path "$pkgs" ${signing[@]+"${signing[@]}"} "$pkg"

# The payload as Installer will lay it out: the three bundles, each universal and for 11.0,
# each with its licences, each still validly signed.
expanded="$work/expanded"
pkgutil --expand-full "$pkg" "$expanded"
for kind in vst3 clap component; do
    case "$kind" in
    component) dir=Components ;;
    *) dir="$(echo "$kind" | tr '[:lower:]' '[:upper:]')" ;;
    esac
    b="$expanded/$kind.pkg/Payload/IF-20.$kind"
    [ -d "$b" ] || { echo "macos/package.sh: the installer has no IF-20.$kind" >&2; exit 1; }
    universal "$b/Contents/MacOS/IF-20"
    for f in LICENSE.txt THIRD-PARTY-NOTICES.txt licenses/clap-LICENSE.txt \
        licenses/clap-wrapper-LICENSE.txt licenses/AudioUnitSDK-LICENSE.txt \
        licenses/vst3sdk-LICENSE.txt; do
        [ -f "$b/Contents/Resources/$f" ] || { echo "macos/package.sh: IF-20.$kind lacks $f" >&2; exit 1; }
    done
    codesign --verify --strict "$b"
    echo "  IF-20.$kind -> /Library/Audio/Plug-Ins/$dir ($(lipo -archs "$b/Contents/MacOS/IF-20"), macOS $min_macos)"
done
universal "$expanded/vst3.pkg/Payload/IF-20.vst3/Contents/PlugIns/IF-20.clap/Contents/MacOS/IF-20"
universal "$expanded/component.pkg/Payload/IF-20.component/Contents/PlugIns/IF-20.clap/Contents/MacOS/IF-20"
b="$expanded/standalone.pkg/Payload/IF-20.app"
[ -d "$b" ] || { echo "macos/package.sh: the installer has no IF-20.app" >&2; exit 1; }
universal "$b/Contents/MacOS/if20-standalone"
universal "$b/Contents/MacOS/if20-mcp"
for f in LICENSE.txt THIRD-PARTY-NOTICES.txt IF-20.icns licenses/clap-LICENSE.txt; do
    [ -f "$b/Contents/Resources/$f" ] || { echo "macos/package.sh: IF-20.app lacks $f" >&2; exit 1; }
done
codesign --verify --strict "$b"
codesign -d --entitlements - "$b" 2> /dev/null | grep -q com.apple.security.device.audio-input ||
    { echo "macos/package.sh: IF-20.app is signed without the audio input entitlement" >&2; exit 1; }
"$b/Contents/MacOS/if20-standalone" --help > /dev/null
"$b/Contents/MacOS/if20-mcp" --version > /dev/null
echo "  IF-20.app -> /Applications ($(lipo -archs "$b/Contents/MacOS/if20-standalone"), macOS $min_macos)"
grep -q 'os-version min="11.0"' "$expanded/Distribution"

if [ -n "${IF20_NOTARY_PROFILE:-}" ]; then
    # notarytool's exit status alone does not prove Apple accepted the submission.
    result="$work/notarization.json"
    keychain=()
    [ -n "${IF20_NOTARY_KEYCHAIN:-}" ] && keychain=(--keychain "$IF20_NOTARY_KEYCHAIN")
    xcrun notarytool submit "$pkg" --keychain-profile "$IF20_NOTARY_PROFILE" \
        ${keychain[@]+"${keychain[@]}"} --wait --output-format json > "$result"
    if [ "$(plutil -extract status raw -o - "$result")" != Accepted ]; then
        echo "macos/package.sh: Apple did not accept the installer; see $result" >&2
        cat "$result" >&2
        exit 1
    fi
    xcrun stapler staple "$pkg"
    xcrun stapler validate "$pkg"
    pkgutil --check-signature "$pkg"
    spctl --assess --type install --verbose=4 "$pkg"
    status=notarized
elif [ -n "${IF20_MACOS_SIGN_INSTALLER:-}" ]; then
    pkgutil --check-signature "$pkg"
    status=signed
else
    status=unsigned
fi

# Only replace the distributable after every requested check passes.
mv -f "$pkg" "$final"
sha256_line "$final" > "$final.sha256"
echo "$status" > "$out/macos-signing-status.txt"
echo "$final ($status)"

#!/usr/bin/env bash
# Builds the IF-20's desktop application (if20-standalone, the if20-plugin feature
# standalone-production) and lays it out in <target>/bundled beside the plug-in bundles
# (scripts/bundle.sh), as the CA-72's scripts/standalone.sh does, for the installers
# (scripts/package.sh) to ship:
#
#   macOS    IF-20.app, universal (Apple silicon and Intel, macOS 11.0), signed ad hoc
#   Linux    if20-standalone, IF-20.desktop and com.idlefoundry.if20.png
#   Windows  IF-20.exe and IF-20.ico
#
# Beside the application on every system goes if20-mcp (if20-mcp.exe on Windows), the MCP
# bridge an AI client starts to operate it (src/agent.rs), in IF-20.app's Contents/MacOS.
#
# IF20_STANDALONE_PROFILE chooses the Cargo profile (default release). Nothing is installed.
# The build honours CARGO_TARGET_DIR and CARGO_BUILD_JOBS. It ends by running the built
# application's --help, which opens no window and touches no device.
set -euo pipefail

root="$(cd "$(dirname "$0")/.." && pwd)"
# A relative CARGO_TARGET_DIR is taken from the caller's directory, made absolute before the cd.
if [ -n "${CARGO_TARGET_DIR:-}" ]; then
    mkdir -p "$CARGO_TARGET_DIR"
    CARGO_TARGET_DIR="$(cd "$CARGO_TARGET_DIR" && pwd)"
    export CARGO_TARGET_DIR
fi
cd "$root"
profile="${IF20_STANDALONE_PROFILE:-release}"
profile_dir="$profile"
if [ "$profile" = dev ]; then profile_dir=debug; fi
target_dir="${CARGO_TARGET_DIR:-$root/target}"
bundles="$target_dir/bundled"
resources="$root/scripts/standalone"
mkdir -p "$bundles"
version="$(sed -n 's/^version = "\(.*\)"/\1/p' Cargo.toml | head -n 1)"

build() {
    cargo build -p if20-plugin --bin if20-standalone --bin if20-mcp \
        --features standalone-production --profile "$profile" "$@"
}

case "$(uname -s)" in
Darwin)
    export MACOSX_DEPLOYMENT_TARGET="${MACOSX_DEPLOYMENT_TARGET:-11.0}"
    build --target aarch64-apple-darwin
    build --target x86_64-apple-darwin
    app="$bundles/IF-20.app"
    rm -rf "$app"
    mkdir -p "$app/Contents/MacOS" "$app/Contents/Resources"
    lipo -create "$target_dir/aarch64-apple-darwin/$profile_dir/if20-standalone" \
        "$target_dir/x86_64-apple-darwin/$profile_dir/if20-standalone" \
        -output "$app/Contents/MacOS/if20-standalone"
    lipo -create "$target_dir/aarch64-apple-darwin/$profile_dir/if20-mcp" \
        "$target_dir/x86_64-apple-darwin/$profile_dir/if20-mcp" \
        -output "$app/Contents/MacOS/if20-mcp"
    cp "$resources/IF-20.icns" "$app/Contents/Resources/"
    {
        cat LICENSE-MIT
        printf '\n==============================================================================\n\n'
        cat LICENSE-APACHE
        printf '\n==============================================================================\n\n'
        cat TRADEMARKS.md
    } > "$app/Contents/Resources/LICENSE.txt"
    cp LICENSE-MIT LICENSE-APACHE TRADEMARKS.md THIRD-PARTY-NOTICES.txt "$app/Contents/Resources/"
    # The microphone's reason: the External Signal Processor's input is an audio input the
    # player may choose in the editor (disabled until then, when macOS never asks).
    python3 - "$app/Contents/Info.plist" "$version" <<'PY'
import plistlib
import sys

path, version = sys.argv[1:]
with open(path, "wb") as stream:
    plistlib.dump({
        "CFBundlePackageType": "APPL",
        "CFBundleIdentifier": "com.idlefoundry.if20.standalone",
        "CFBundleName": "IF-20",
        "CFBundleDisplayName": "IF-20",
        "CFBundleExecutable": "if20-standalone",
        "CFBundleIconFile": "IF-20.icns",
        "CFBundleShortVersionString": version,
        "CFBundleVersion": version,
        "LSMinimumSystemVersion": "11.0",
        "NSHighResolutionCapable": True,
        "NSMicrophoneUsageDescription": "IF-20 plays the audio input you choose through its External Signal Processor.",
        "NSHumanReadableCopyright": "© 2026 Idle Foundry Ltd. MIT OR Apache-2.0.",
    }, stream)
PY
    # Apple's lipo versions differ in parsing architecture lists: each slice checked alone.
    for arch in arm64 x86_64; do
        lipo "$app/Contents/MacOS/if20-standalone" -verify_arch "$arch"
        lipo "$app/Contents/MacOS/if20-mcp" -verify_arch "$arch"
    done
    # The bridge signed first, as nested code is, then the application around it.
    codesign --force --sign - "$app/Contents/MacOS/if20-mcp"
    # Ad hoc here, as scripts/bundle.sh signs the plug-ins; packaging/macos/package.sh signs it
    # again with the Developer ID identity when it has one.
    codesign --force --entitlements "$resources/entitlements.plist" --sign - "$app"
    codesign --verify --strict "$app"
    "$app/Contents/MacOS/if20-standalone" --help > /dev/null
    "$app/Contents/MacOS/if20-mcp" --version > /dev/null
    echo "Created $app ($(lipo -archs "$app/Contents/MacOS/if20-standalone"))"
    ;;
Linux)
    build
    install -m 755 "$target_dir/$profile_dir/if20-standalone" "$bundles/if20-standalone"
    install -m 755 "$target_dir/$profile_dir/if20-mcp" "$bundles/if20-mcp"
    install -m 644 "$resources/IF-20.desktop" "$resources/com.idlefoundry.if20.png" "$bundles/"
    "$bundles/if20-standalone" --help > /dev/null
    "$bundles/if20-mcp" --version > /dev/null
    echo "Created $bundles/if20-standalone, if20-mcp, IF-20.desktop and com.idlefoundry.if20.png"
    ;;
MINGW* | MSYS* | CYGWIN*)
    build
    cp "$target_dir/$profile_dir/if20-standalone.exe" "$bundles/IF-20.exe"
    cp "$resources/IF-20.ico" "$bundles/"
    cp "$target_dir/$profile_dir/if20-mcp.exe" "$bundles/if20-mcp.exe"
    "$bundles/if20-mcp.exe" --version > /dev/null
    # A release build is a windows-subsystem program: --help writes to no console, but exits 0.
    "$bundles/IF-20.exe" --help > /dev/null
    echo "Created $bundles/IF-20.exe, if20-mcp.exe and IF-20.ico"
    ;;
*) echo "standalone.sh: $(uname -s) is not a platform the application is built for" >&2; exit 1 ;;
esac

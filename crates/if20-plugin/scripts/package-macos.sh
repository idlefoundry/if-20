#!/usr/bin/env bash
# Builds and ad-hoc signs macOS CLAP, VST3, and AUv2 (.component) bundles for IF-20,
# then installs them into ~/Library/Audio/Plug-Ins/{CLAP,VST3,Components} (INSTALL=0 skips that,
# as CI does). The AUv2 wrapper builds from the vendored third_party/; nothing outside the
# repository is needed beyond Rust, CMake 3.27+ (clap-wrapper sets policy CMP0149) and the Xcode
# command line tools.
#
# UNIVERSAL=1 builds the plug-in for Apple silicon and Intel (aarch64-apple-darwin and
# x86_64-apple-darwin, added with rustup when missing) and joins them with lipo, so that every
# bundle, the Audio Unit's wrapper as well, is universal, as the installer
# (packaging/macos/package.sh) needs. Otherwise the bundles are for this Mac only. Either way
# each slice targets macOS 11.0 (MACOSX_DEPLOYMENT_TARGET, .cargo/config.toml), which is
# checked below.
set -euo pipefail

if [ "$(uname -s)" != Darwin ]; then
    echo "package-macos.sh: macOS only" >&2
    exit 1
fi

crate_root="$(cd "$(dirname "$0")/.." && pwd)"
root="$(cd "$crate_root/../.." && pwd)"
name="IF-20"
# [workspace.package] version, which the plug-in inherits (version.workspace = true), as the
# installers (packaging/common.sh) read it.
version="$(sed -n 's/^version = "\(.*\)"/\1/p' "$root/Cargo.toml" | head -n 1)"
target_dir="${CARGO_TARGET_DIR:-$root/target}"
# Absolute, as cargo (run from the repository root) and the AU build (run from CMake's build
# directory) must agree on it: a relative CARGO_TARGET_DIR is taken from the caller's directory.
mkdir -p "$target_dir"
target_dir="$(cd "$target_dir" && pwd)"
bundles="$target_dir/bundled"
# clap-wrapper, the CLAP headers and Apple's AudioUnitSDK, vendored (third_party/README.md).
third="$root/third_party"

for d in clap-wrapper clap AudioUnitSDK; do
    if [ ! -d "$third/$d" ]; then
        echo "package-macos.sh: missing $third/$d (vendored in the repository)" >&2
        exit 1
    fi
done
command -v cmake > /dev/null || { echo "package-macos.sh: CMake 3.27 or later is not installed" >&2; exit 1; }

# The Big Sur minimum (.cargo/config.toml sets it for cargo; CMake and lipo's checks read it here).
export MACOSX_DEPLOYMENT_TARGET="${MACOSX_DEPLOYMENT_TARGET:-11.0}"

# The lowest macOS a Mach-O slice claims (LC_BUILD_VERSION's minos, or the older
# LC_VERSION_MIN_MACOSX's version).
minos() {
    otool -arch "$2" -l "$1" | awk '
        /LC_BUILD_VERSION/ { b = 1 } b && $1 == "minos" { print $2; exit }
        /LC_VERSION_MIN_MACOSX/ { v = 1 } v && $1 == "version" { print $2; exit }'
}
check_minos() {
    local bin="$1" arch got
    for arch in $(lipo -archs "$bin"); do
        got="$(minos "$bin" "$arch")"
        if [ "$got" != "$MACOSX_DEPLOYMENT_TARGET" ]; then
            echo "package-macos.sh: $bin ($arch) targets macOS $got, not $MACOSX_DEPLOYMENT_TARGET" >&2
            exit 1
        fi
    done
}

echo "=== 1. Building release dylib + smoke_clap ==="
if [ "${UNIVERSAL:-0}" = 1 ]; then
    installed="$(rustup target list --installed)"
    for t in aarch64-apple-darwin x86_64-apple-darwin; do
        grep -qx "$t" <<< "$installed" || rustup target add "$t"
        (cd "$root" && CARGO_TARGET_DIR="$target_dir" cargo build --release -p if20-plugin --lib --target "$t")
    done
    mkdir -p "$target_dir/universal-apple-darwin/release"
    dylib="$target_dir/universal-apple-darwin/release/libif20_plugin.dylib"
    lipo -create -output "$dylib" \
        "$target_dir/aarch64-apple-darwin/release/libif20_plugin.dylib" \
        "$target_dir/x86_64-apple-darwin/release/libif20_plugin.dylib"
    for arch in arm64 x86_64; do lipo "$dylib" -verify_arch "$arch"; done
    (cd "$root" && CARGO_TARGET_DIR="$target_dir" cargo build --release -p if20-plugin --bin smoke_clap)
else
    (cd "$root" && CARGO_TARGET_DIR="$target_dir" cargo build --release -p if20-plugin --lib --bin smoke_clap)
    dylib="$target_dir/release/libif20_plugin.dylib"
fi
if [ ! -f "$dylib" ]; then
    echo "package-macos.sh: missing $dylib" >&2
    exit 1
fi
check_minos "$dylib"

write_bundle() {
    local ext="$1"
    local bundle_id="$2"
    local pkg_type="$3"
    local out="$bundles/$name.$ext"
    rm -rf "$out"
    mkdir -p "$out/Contents/MacOS"
    cp "$dylib" "$out/Contents/MacOS/$name"
    printf '%s????' "$pkg_type" > "$out/Contents/PkgInfo"
    cat > "$out/Contents/Info.plist" <<PLIST
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
  <dict>
    <key>CFBundleExecutable</key>
    <string>$name</string>
    <key>CFBundleIdentifier</key>
    <string>$bundle_id</string>
    <key>CFBundleName</key>
    <string>$name</string>
    <key>CFBundleDisplayName</key>
    <string>$name</string>
    <key>CFBundlePackageType</key>
    <string>$pkg_type</string>
    <key>CFBundleSignature</key>
    <string>????</string>
    <key>CFBundleShortVersionString</key>
    <string>$version</string>
    <key>CFBundleVersion</key>
    <string>$version</string>
    <key>NSHighResolutionCapable</key>
    <true/>
  </dict>
</plist>
PLIST
    codesign --force --sign - "$out"
    codesign --verify --strict "$out"
    echo "Created $out ($(lipo -archs "$out/Contents/MacOS/$name"))"
}

echo "=== 2. Packaging CLAP & VST3 bundles ==="
mkdir -p "$bundles"
write_bundle "clap" "com.idlefoundry.if-20.clap" "BNDL"
write_bundle "vst3" "com.idlefoundry.if-20.vst3" "BNDL"

# The bundle's own CLAP entry, factory, state and audio callbacks, without an editor, as
# scripts/bundle.sh runs it on Linux and Windows (this Mac's slice of a universal binary).
"$target_dir/release/smoke_clap" "$bundles/$name.clap/Contents/MacOS/$name"

echo "=== 3. Wrapping AUv2 (.component) via clap-wrapper ==="
au_build="$target_dir/auv2"
archs="$(lipo -archs "$bundles/$name.clap/Contents/MacOS/$name" | tr ' ' ';')"
rm -rf "$au_build"
mkdir -p "$au_build"
cmake -S "$crate_root/scripts/auv2" -B "$au_build" -DCMAKE_BUILD_TYPE=Release \
    -DCMAKE_OSX_ARCHITECTURES="$archs" -DCMAKE_OSX_DEPLOYMENT_TARGET="$MACOSX_DEPLOYMENT_TARGET" \
    -DIF20_CLAP="$bundles/$name.clap" -DIF20_VERSION="$version" \
    -DCLAP_WRAPPER_ROOT="$third/clap-wrapper" -DCLAP_SDK_ROOT="$third/clap" \
    -DAUDIOUNIT_SDK_ROOT="$third/AudioUnitSDK"
cmake --build "$au_build" --config Release --parallel
rm -rf "$bundles/$name.component"
ditto "$au_build/$name.component" "$bundles/$name.component"
codesign --force --sign - "$bundles/$name.component"
codesign --verify --strict "$bundles/$name.component"
check_minos "$bundles/$name.component/Contents/MacOS/$name"
echo "Created $bundles/$name.component ($(lipo -archs "$bundles/$name.component/Contents/MacOS/$name"))"

if [ "${INSTALL:-1}" = "1" ]; then
    echo "=== 4. Installing to ~/Library/Audio/Plug-Ins ==="
    mkdir -p "$HOME/Library/Audio/Plug-Ins/CLAP" \
             "$HOME/Library/Audio/Plug-Ins/VST3" \
             "$HOME/Library/Audio/Plug-Ins/Components"
    rm -rf "$HOME/Library/Audio/Plug-Ins/CLAP/$name.clap" \
           "$HOME/Library/Audio/Plug-Ins/VST3/$name.vst3" \
           "$HOME/Library/Audio/Plug-Ins/Components/$name.component"
    ditto "$bundles/$name.clap" "$HOME/Library/Audio/Plug-Ins/CLAP/$name.clap"
    ditto "$bundles/$name.vst3" "$HOME/Library/Audio/Plug-Ins/VST3/$name.vst3"
    ditto "$bundles/$name.component" "$HOME/Library/Audio/Plug-Ins/Components/$name.component"
    echo "Installed CLAP, VST3, and AUv2 into ~/Library/Audio/Plug-Ins!"
fi

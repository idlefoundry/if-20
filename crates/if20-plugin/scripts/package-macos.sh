#!/usr/bin/env bash
# Builds and ad-hoc signs macOS CLAP, VST3, and AUv2 (.component) bundles for IF-20,
# then installs them into ~/Library/Audio/Plug-Ins/{CLAP,VST3,Components} (INSTALL=0 skips that,
# as CI does). Both the VST3 and AUv2 wrappers build with clap-wrapper around the CLAP bundle,
# embedding IF-20.clap inside Contents/PlugIns so each bundle is 100% self-contained.
# The VST3 wrapper links Steinberg's MIT-licensed VST3 SDK v3.8.1_build_84 (honouring
# VST3_SDK_DIR / VST3_SDK_ROOT to reuse a local checkout without cloning; also honours
# CLAP_WRAPPER_DIR / CLAP_SDK_DIR).
#
# UNIVERSAL=1 builds the plug-in for Apple silicon and Intel (aarch64-apple-darwin and
# x86_64-apple-darwin, added with rustup when missing) and joins them with lipo, so that every
# bundle, the VST3 and Audio Unit wrappers as well, is universal, as the installer
# (packaging/macos/package.sh) needs. Otherwise the bundles are for this Mac only. Either way
# each slice targets macOS 11.0 (MACOSX_DEPLOYMENT_TARGET, .cargo/config.toml), which is
# checked below.
set -euo pipefail

VST3_SDK_TAG="v3.8.1_build_84"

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
# Absolute, as cargo (run from the repository root) and the CMake builds (run from CMake's build
# directory) must agree on it: a relative CARGO_TARGET_DIR is taken from the caller's directory.
mkdir -p "$target_dir"
target_dir="$(cd "$target_dir" && pwd)"
bundles="$target_dir/bundled"
# clap-wrapper, the CLAP headers and Apple's AudioUnitSDK, from plugin-kit.
python3 "$root/scripts/prepare-deps.py"
third="$root/third_party/kit"
clap_wrapper="${CLAP_WRAPPER_DIR:-${CLAP_WRAPPER_ROOT:-$third/clap-wrapper}}"
clap_sdk="${CLAP_SDK_DIR:-${CLAP_SDK_ROOT:-$third/clap}}"
au_sdk="$third/AudioUnitSDK"

for d in "$clap_wrapper" "$clap_sdk" "$au_sdk"; do
    if [ ! -d "$d" ]; then
        echo "package-macos.sh: missing $d" >&2
        exit 1
    fi
done
command -v cmake > /dev/null || { echo "package-macos.sh: CMake 3.27 or later is not installed" >&2; exit 1; }

vst3_sdk="${VST3_SDK_DIR:-${VST3_SDK_ROOT:-}}"
if [ -z "$vst3_sdk" ]; then
    vst3_sdk="$target_dir/vst3sdk-$VST3_SDK_TAG"
    if [ ! -f "$vst3_sdk/public.sdk/source/main/pluginfactory.cpp" ]; then
        rm -rf "$vst3_sdk"
        echo "Cloning Steinberg VST3 SDK $VST3_SDK_TAG (MIT) into $vst3_sdk ..."
        git clone -q --depth 1 --branch "$VST3_SDK_TAG" https://github.com/steinbergmedia/vst3sdk.git "$vst3_sdk"
        git -C "$vst3_sdk" submodule update -q --init --depth 1 base cmake pluginterfaces public.sdk
    fi
fi
if [ ! -f "$vst3_sdk/public.sdk/source/main/pluginfactory.cpp" ]; then
    echo "package-macos.sh: VST3 SDK not found at $vst3_sdk (set VST3_SDK_DIR to a $VST3_SDK_TAG checkout)" >&2
    exit 1
fi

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

echo "=== 2. Packaging CLAP bundle ==="
mkdir -p "$bundles"
write_bundle "clap" "com.idlefoundry.if-20.clap" "BNDL"

# The bundle's own CLAP entry, factory, state and audio callbacks, without an editor, as
# scripts/bundle.sh runs it on Linux and Windows (this Mac's slice of a universal binary).
"$target_dir/release/smoke_clap" "$bundles/$name.clap/Contents/MacOS/$name"

archs="$(lipo -archs "$bundles/$name.clap/Contents/MacOS/$name" | tr ' ' ';')"

echo "=== 3. Wrapping VST3 (.vst3) via clap-wrapper + Steinberg VST3 SDK ($VST3_SDK_TAG, MIT) ==="
vst3_build="$target_dir/vst3"
rm -rf "$vst3_build"
mkdir -p "$vst3_build"
cmake -S "$crate_root/scripts/vst3" -B "$vst3_build" -DCMAKE_BUILD_TYPE=Release \
    -DCMAKE_OSX_ARCHITECTURES="$archs" -DCMAKE_OSX_DEPLOYMENT_TARGET="$MACOSX_DEPLOYMENT_TARGET" \
    -DIF20_CLAP="$bundles/$name.clap" -DIF20_VERSION="$version" \
    -DCLAP_WRAPPER_ROOT="$clap_wrapper" -DCLAP_SDK_ROOT="$clap_sdk" \
    -DVST3_SDK_ROOT="$vst3_sdk"
cmake --build "$vst3_build" --config Release --parallel
rm -rf "$bundles/$name.vst3"
if [ -d "$vst3_build/$name.vst3" ]; then
    ditto "$vst3_build/$name.vst3" "$bundles/$name.vst3"
elif [ -d "$vst3_build/Release/$name.vst3" ]; then
    ditto "$vst3_build/Release/$name.vst3" "$bundles/$name.vst3"
else
    echo "package-macos.sh: CMake did not emit $name.vst3 under $vst3_build" >&2
    exit 1
fi
if [ ! -d "$bundles/$name.vst3/Contents/PlugIns/$name.clap" ]; then
    echo "package-macos.sh: $bundles/$name.vst3 lacks embedded Contents/PlugIns/$name.clap" >&2
    exit 1
fi
plutil -replace CFBundleDisplayName -string "$name" "$bundles/$name.vst3/Contents/Info.plist"
plutil -replace NSHighResolutionCapable -bool YES "$bundles/$name.vst3/Contents/Info.plist"
plutil -replace LSMinimumSystemVersion -string "$MACOSX_DEPLOYMENT_TARGET" "$bundles/$name.vst3/Contents/Info.plist"
codesign --force --sign - "$bundles/$name.vst3"
codesign --verify --strict "$bundles/$name.vst3"
check_minos "$bundles/$name.vst3/Contents/MacOS/$name"
echo "Created $bundles/$name.vst3 ($(lipo -archs "$bundles/$name.vst3/Contents/MacOS/$name"))"

echo "=== 4. Wrapping AUv2 (.component) via clap-wrapper ==="
au_build="$target_dir/auv2"
rm -rf "$au_build"
mkdir -p "$au_build"
cmake -S "$crate_root/scripts/auv2" -B "$au_build" -DCMAKE_BUILD_TYPE=Release \
    -DCMAKE_OSX_ARCHITECTURES="$archs" -DCMAKE_OSX_DEPLOYMENT_TARGET="$MACOSX_DEPLOYMENT_TARGET" \
    -DIF20_CLAP="$bundles/$name.clap" -DIF20_VERSION="$version" \
    -DCLAP_WRAPPER_ROOT="$clap_wrapper" -DCLAP_SDK_ROOT="$clap_sdk" \
    -DAUDIOUNIT_SDK_ROOT="$au_sdk"
cmake --build "$au_build" --config Release --parallel
rm -rf "$bundles/$name.component"
ditto "$au_build/$name.component" "$bundles/$name.component"
codesign --force --sign - "$bundles/$name.component"
codesign --verify --strict "$bundles/$name.component"
check_minos "$bundles/$name.component/Contents/MacOS/$name"
echo "Created $bundles/$name.component ($(lipo -archs "$bundles/$name.component/Contents/MacOS/$name"))"

if [ "${INSTALL:-1}" = "1" ]; then
    echo "=== 5. Installing to ~/Library/Audio/Plug-Ins ==="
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

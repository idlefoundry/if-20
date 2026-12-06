#!/usr/bin/env bash
# Builds and ad-hoc signs macOS CLAP, VST3, and AUv2 (.component) bundles for IF-20,
# then installs them into ~/Library/Audio/Plug-Ins/{CLAP,VST3,Components} (INSTALL=0 skips that,
# as CI does). The AUv2 wrapper builds from the vendored third_party/; nothing outside the
# repository is needed beyond Rust, CMake 3.27+ (clap-wrapper sets policy CMP0149) and the Xcode
# command line tools.
set -euo pipefail

if [ "$(uname -s)" != Darwin ]; then
    echo "package-macos.sh: macOS only" >&2
    exit 1
fi

crate_root="$(cd "$(dirname "$0")/.." && pwd)"
root="$(cd "$crate_root/../.." && pwd)"
name="IF-20"
version="$(sed -n 's/^version = "\(.*\)"/\1/p' "$crate_root/Cargo.toml" | head -n 1)"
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

echo "=== 1. Building release dylib + smoke_clap ==="
(cd "$root" && CARGO_TARGET_DIR="$target_dir" cargo build --release -p if20-plugin --lib --bin smoke_clap)
dylib="$target_dir/release/libif20_plugin.dylib"
if [ ! -f "$dylib" ]; then
    echo "package-macos.sh: missing $dylib" >&2
    exit 1
fi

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

echo "=== 3. Wrapping AUv2 (.component) via clap-wrapper ==="
au_build="$target_dir/auv2"
archs="$(lipo -archs "$bundles/$name.clap/Contents/MacOS/$name" | tr ' ' ';')"
rm -rf "$au_build"
mkdir -p "$au_build"
cmake -S "$crate_root/scripts/auv2" -B "$au_build" -DCMAKE_BUILD_TYPE=Release \
    -DCMAKE_OSX_ARCHITECTURES="$archs" \
    -DIF20_CLAP="$bundles/$name.clap" -DIF20_VERSION="$version" \
    -DCLAP_WRAPPER_ROOT="$third/clap-wrapper" -DCLAP_SDK_ROOT="$third/clap" \
    -DAUDIOUNIT_SDK_ROOT="$third/AudioUnitSDK"
cmake --build "$au_build" --config Release --parallel
rm -rf "$bundles/$name.component"
ditto "$au_build/$name.component" "$bundles/$name.component"
codesign --force --sign - "$bundles/$name.component"
codesign --verify --strict "$bundles/$name.component"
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

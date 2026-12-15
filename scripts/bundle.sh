#!/usr/bin/env bash
# Builds the release plug-in and lays out <target>/bundled/IF-20.clap and IF-20.vst3 for the
# platform it runs on, as hosts and scripts/validate.sh expect them:
#
#   Linux    IF-20.clap (the shared library itself),
#            IF-20.vst3/Contents/x86_64-linux/IF-20.so (clap-wrapper + Steinberg MIT VST3 SDK,
#            with IF-20.clap embedded in Contents/Resources/IF-20.clap)
#   Windows  IF-20.clap (the DLL itself),
#            IF-20.vst3/Contents/x86_64-win/IF-20.vst3 (clap-wrapper + Steinberg MIT VST3 SDK,
#            with IF-20.clap embedded in Contents/Resources/IF-20.clap)
#   macOS    crates/if20-plugin/scripts/package-macos.sh with INSTALL=0: signed ad hoc CLAP,
#            self-contained VST3 (clap-wrapper + Steinberg MIT VST3 SDK) and AUv2 IF-20.component;
#            with IF20_UNIVERSAL=1, universal (Apple silicon and Intel), as the installer needs
#
# Honours VST3_SDK_DIR (or VST3_SDK_ROOT), CLAP_WRAPPER_DIR, CLAP_SDK_DIR, CARGO_TARGET_DIR,
# and CARGO_BUILD_JOBS. Nothing is installed.
set -euo pipefail

VST3_SDK_TAG="v3.8.1_build_84"

root="$(cd "$(dirname "$0")/.." && pwd)"
# A relative CARGO_TARGET_DIR is taken from the caller's directory, made absolute before the cd.
if [ -n "${CARGO_TARGET_DIR:-}" ]; then
    mkdir -p "$CARGO_TARGET_DIR"
    CARGO_TARGET_DIR="$(cd "$CARGO_TARGET_DIR" && pwd)"
    export CARGO_TARGET_DIR
fi
cd "$root"

case "$(uname -s)" in
Darwin)
    INSTALL="${INSTALL:-0}" UNIVERSAL="${IF20_UNIVERSAL:-0}" \
        exec "$root/crates/if20-plugin/scripts/package-macos.sh"
    ;;
Linux) os=linux; python_cmd=python3 ;;
MINGW* | MSYS* | CYGWIN*) os=windows; python_cmd=python ;;
*) echo "bundle.sh: $(uname -s) is not a platform the plug-in is built for" >&2; exit 1 ;;
esac

command -v cmake > /dev/null || { echo "bundle.sh: CMake 3.27 or later is not installed" >&2; exit 1; }

version="$(sed -n 's/^version = "\(.*\)"/\1/p' "$root/Cargo.toml" | head -n 1)"
if [ -z "$version" ]; then
    echo "bundle.sh: no version in $root/Cargo.toml" >&2
    exit 1
fi

cmake_path() {
    if [ "$os" = windows ] && command -v cygpath > /dev/null 2>&1; then
        cygpath -m "$1"
    else
        printf '%s' "$1"
    fi
}

"$python_cmd" scripts/prepare-deps.py
cargo build --release -p if20-plugin --lib --bin smoke_clap
target_dir="${CARGO_TARGET_DIR:-$root/target}"
bundles="$target_dir/bundled"
mkdir -p "$bundles"
rm -rf "$bundles/IF-20.clap" "$bundles/IF-20.vst3"

if [ "$os" = linux ]; then
    lib="$target_dir/release/libif20_plugin.so"
    cp "$lib" "$bundles/IF-20.clap"
    smoke="$target_dir/release/smoke_clap"
    expected_vst3_bin="$bundles/IF-20.vst3/Contents/x86_64-linux/IF-20.so"
else
    lib="$target_dir/release/if20_plugin.dll"
    cp "$lib" "$bundles/IF-20.clap"
    smoke="$target_dir/release/smoke_clap.exe"
    expected_vst3_bin="$bundles/IF-20.vst3/Contents/x86_64-win/IF-20.vst3"
fi

# The bundle's own CLAP entry, factory, state and audio callbacks, without an editor.
"$smoke" "$bundles/IF-20.clap"

# Resolve clap-wrapper, CLAP headers, and Steinberg's MIT VST3 SDK v3.8.1_build_84.
clap_wrapper="${CLAP_WRAPPER_DIR:-${CLAP_WRAPPER_ROOT:-$root/third_party/kit/clap-wrapper}}"
clap_sdk="${CLAP_SDK_DIR:-${CLAP_SDK_ROOT:-$root/third_party/kit/clap}}"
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
    echo "bundle.sh: VST3 SDK not found at $vst3_sdk (set VST3_SDK_DIR to a $VST3_SDK_TAG checkout)" >&2
    exit 1
fi

echo "=== Wrapping IF-20.vst3 via clap-wrapper + Steinberg VST3 SDK ($VST3_SDK_TAG, MIT) ==="
vst3_build="$target_dir/vst3"
rm -rf "$vst3_build"
mkdir -p "$vst3_build"
cmake -S "$(cmake_path "$root/crates/if20-plugin/scripts/vst3")" \
    -B "$(cmake_path "$vst3_build")" \
    -DCMAKE_BUILD_TYPE=Release \
    -DIF20_VERSION="$version" \
    -DIF20_CLAP="$(cmake_path "$bundles/IF-20.clap")" \
    -DCLAP_WRAPPER_ROOT="$(cmake_path "$clap_wrapper")" \
    -DCLAP_SDK_ROOT="$(cmake_path "$clap_sdk")" \
    -DVST3_SDK_ROOT="$(cmake_path "$vst3_sdk")"
cmake --build "$(cmake_path "$vst3_build")" --config Release --parallel

if [ -d "$vst3_build/Release/IF-20.vst3" ]; then
    built_vst3="$vst3_build/Release/IF-20.vst3"
elif [ -d "$vst3_build/IF-20.vst3" ]; then
    built_vst3="$vst3_build/IF-20.vst3"
else
    echo "bundle.sh: CMake did not emit IF-20.vst3 under $vst3_build" >&2
    exit 1
fi
cp -R "$built_vst3" "$bundles/IF-20.vst3"
if [ ! -f "$expected_vst3_bin" ]; then
    echo "bundle.sh: expected VST3 binary missing at $expected_vst3_bin" >&2
    exit 1
fi
if [ ! -f "$bundles/IF-20.vst3/Contents/Resources/IF-20.clap" ]; then
    echo "bundle.sh: embedded CLAP missing at $bundles/IF-20.vst3/Contents/Resources/IF-20.clap" >&2
    exit 1
fi
echo "Created $bundles/IF-20.clap and $bundles/IF-20.vst3"

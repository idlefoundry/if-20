#!/usr/bin/env bash
# Builds the release plug-in and lays out <target>/bundled/IF-20.clap and IF-20.vst3 for the
# platform it runs on, as hosts and scripts/validate.sh expect them:
#
#   Linux    IF-20.clap (the shared library itself), IF-20.vst3/Contents/x86_64-linux/IF-20.so
#   Windows  IF-20.clap (the DLL itself), IF-20.vst3/Contents/x86_64-win/IF-20.vst3
#   macOS    crates/if20-plugin/scripts/package-macos.sh with INSTALL=0: signed ad hoc CLAP,
#            VST3 and the AUv2 IF-20.component (built from the vendored third_party/); with
#            IF20_UNIVERSAL=1, universal (Apple silicon and Intel), as the installer needs
#
# Nothing is installed. The build honours CARGO_TARGET_DIR and CARGO_BUILD_JOBS.
set -euo pipefail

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
Linux) os=linux ;;
MINGW* | MSYS* | CYGWIN*) os=windows ;;
*) echo "bundle.sh: $(uname -s) is not a platform the plug-in is built for" >&2; exit 1 ;;
esac

cargo build --release -p if20-plugin --lib --bin smoke_clap
target_dir="${CARGO_TARGET_DIR:-$root/target}"
bundles="$target_dir/bundled"
mkdir -p "$bundles"
rm -rf "$bundles/IF-20.clap" "$bundles/IF-20.vst3"

if [ "$os" = linux ]; then
    lib="$target_dir/release/libif20_plugin.so"
    cp "$lib" "$bundles/IF-20.clap"
    mkdir -p "$bundles/IF-20.vst3/Contents/x86_64-linux"
    cp "$lib" "$bundles/IF-20.vst3/Contents/x86_64-linux/IF-20.so"
    smoke="$target_dir/release/smoke_clap"
else
    lib="$target_dir/release/if20_plugin.dll"
    cp "$lib" "$bundles/IF-20.clap"
    mkdir -p "$bundles/IF-20.vst3/Contents/x86_64-win"
    cp "$lib" "$bundles/IF-20.vst3/Contents/x86_64-win/IF-20.vst3"
    smoke="$target_dir/release/smoke_clap.exe"
fi

# The bundle's own CLAP entry, factory, state and audio callbacks, without an editor.
"$smoke" "$bundles/IF-20.clap"
echo "Created $bundles/IF-20.clap and $bundles/IF-20.vst3"

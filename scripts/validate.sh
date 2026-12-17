#!/usr/bin/env bash
# Validates the bundles in <target>/bundled (scripts/bundle.sh) with clap-validator, pluginval
# at strictness 10 and Steinberg's VST3 validator; on macOS the Audio Unit as well
# (IF-20.component, built by bundle.sh through package-macos.sh) with Apple's auval -strict and
# pluginval. Ported from the CA-72's scripts/validate.sh, at the same validator versions.
#
# An Audio Unit is validated where hosts find it, so it is first copied into
# ~/Library/Audio/Plug-Ins/Components, over any IF-20.component there, and left there.
#
# Each validator is taken, in order, from:
#   1. CLAP_VALIDATOR, PLUGINVAL, VST3_VALIDATOR (paths to binaries already installed);
#   2. $IF20_VALIDATORS (default <target>/validators), from an earlier run;
#   3. its GitHub release (checked against its SHA-256), or for Steinberg's, built from the
#      VST3 SDK (needs git, cmake and a C++ compiler; on Windows, Visual Studio's).
# IF20_NO_FETCH=1 skips step 3 and reports a validator it cannot find as SKIPPED instead
# (for machines where downloads need the owner's approval); CI always fetches.
#
# On Linux without a display, pluginval's editor tests run under xvfb-run; IF20_SKIP_GUI_TESTS=1
# leaves them out (as on any machine whose screen is in use).
#
# IF20_CLAP_BUNDLE, IF20_VST3_BUNDLE and (macOS) IF20_COMPONENT_BUNDLE validate other copies
# than <target>/bundled's: the release workflow points them at the copies an installer put in
# the system's plug-in folders (packaging/README.md).
set -euo pipefail

CLAP_VALIDATOR_VERSION=0.4.1
CLAP_BUILD=0.4.1-127-g152b982
PLUGINVAL_VERSION=v1.0.4
VST3_SDK=v3.8.1_build_84

root="$(cd "$(dirname "$0")/.." && pwd)"
target_dir="${CARGO_TARGET_DIR:-$root/target}"
bundles="$target_dir/bundled"
dir="${IF20_VALIDATORS:-$target_dir/validators}"
no_fetch="${IF20_NO_FETCH:-0}"
mkdir -p "$dir"

case "$(uname -s)" in
Darwin)
    os=macos
    clap_asset=clap-validator-$CLAP_BUILD-macos-universal.zip
    clap_sha=bbec8cd7d18274e549d5d8c12ece3cec54be966129388dd2e742b9957f2ba9f1
    pluginval_asset=pluginval_macOS.zip
    pluginval_sha=3c4c533bda0c5059eea3ddaea752d757ee2025041f0f47e6bcb0e87f6082b29f
    ;;
Linux)
    os=linux
    clap_asset=clap-validator-$CLAP_BUILD-ubuntu-22.04.zip
    clap_sha=49edadcfb407ea0dd946ce418300e853fbd2660fa4b0d00e4f19ff8eef24ad90
    pluginval_asset=pluginval_Linux.zip
    pluginval_sha=c01c49d8063965c4c2dea8324468336768f5c9139e0b1caebde14c2400b55352
    if [ "$(uname -m)" != x86_64 ]; then
        echo "validate.sh: the validators' Linux builds are for x86-64 only" >&2
        exit 1
    fi
    ;;
MINGW* | MSYS* | CYGWIN*)
    os=windows
    clap_asset=clap-validator-$CLAP_BUILD-windows.zip
    clap_sha=d935c3af0a45c3911ea2e900f4aa5d6709dac82bb485f0c4ce28648ab2cd0c10
    pluginval_asset=pluginval_Windows.zip
    pluginval_sha=c08e61ce3b96db41636f8ec7e76f4c7e2c13ebdac7fa1b5a1f52b4f32ec715ab
    ;;
*) echo "validate.sh: $(uname -s) is not a platform the plug-in is built for" >&2; exit 1 ;;
esac
exe=""
[ "$os" = windows ] && exe=.exe

clap_bundle="${IF20_CLAP_BUNDLE:-$bundles/IF-20.clap}"
vst3_bundle="${IF20_VST3_BUNDLE:-$bundles/IF-20.vst3}"
component_bundle="${IF20_COMPONENT_BUNDLE:-$bundles/IF-20.component}"
for b in "$clap_bundle" "$vst3_bundle"; do
    if [ ! -e "$b" ]; then
        echo "validate.sh: $b is missing: build it with scripts/bundle.sh" >&2
        exit 1
    fi
done

sha() {
    if command -v sha256sum > /dev/null; then sha256sum "$1"; else shasum -a 256 "$1"; fi | cut -d' ' -f1
}

# Unpacks the zip $1 into the current folder with the first extractor that works, in the order
# unzip, 7z, python3, python, PowerShell's Expand-Archive. One that is installed but fails (a
# Windows Store python3 stub, a broken 7z) moves on to the next instead of ending the run under
# set -e; only when every one fails does this return 1. scripts/test-validate-extract.sh tests it.
extract_zip() {
    local zip="$1" tool
    for tool in unzip 7z python3 python powershell; do
        command -v "$tool" >/dev/null || continue
        if case "$tool" in
            unzip) unzip -o -q "$zip" ;;
            7z) 7z x -y "$zip" >/dev/null ;;
            python3 | python) "$tool" -m zipfile -e "$zip" . ;;
            powershell)
                ZIP_NAME="$zip" powershell -NoProfile -NonInteractive -Command \
                    'Expand-Archive -LiteralPath $env:ZIP_NAME -DestinationPath . -Force -ErrorAction Stop'
                ;;
        esac; then
            return 0
        fi
        echo "validate.sh: $tool could not unpack $zip; trying the next extractor" >&2
    done
    echo "validate.sh: no extractor could unpack $zip (unzip, 7z, python3, python, PowerShell)" >&2
    return 1
}

# A release asset into a folder, checked against its SHA-256 and unpacked.
fetch() {
    local repo="$1" tag="$2" asset="$3" sum="$4" into="$5"
    mkdir -p "$into"
    curl -fsSL -o "$into/$asset" "https://github.com/$repo/releases/download/$tag/$asset"
    local got
    got="$(sha "$into/$asset")"
    if [ "$got" != "$sum" ]; then
        echo "validate.sh: $asset has SHA-256 $got, not $sum" >&2
        rm -f "$into/$asset"
        exit 1
    fi
    (cd "$into" && extract_zip "$asset")
}

skipped=()

# clap-validator's macOS and Linux archives hold a tarball, keeping the binary executable
# (on macOS, in a folder of its own).
clap="${CLAP_VALIDATOR:-}"
work="$dir/clap-validator-$CLAP_VALIDATOR_VERSION"
if [ -z "$clap" ] && [ -d "$work" ]; then
    clap="$(find "$work" -type f -name "clap-validator$exe" | head -n 1)"
fi
if [ -z "$clap" ] && [ "$no_fetch" != 1 ]; then
    fetch free-audio/clap-validator "$CLAP_VALIDATOR_VERSION" "$clap_asset" "$clap_sha" "$work"
    (cd "$work" && for t in ./*.tar.gz; do [ -e "$t" ] && tar xzf "$t"; done; true)
    clap="$(find "$work" -type f -name "clap-validator$exe" | head -n 1)"
fi

pluginval="${PLUGINVAL:-}"
pluginval_dir="$dir/pluginval-$PLUGINVAL_VERSION"
if [ -z "$pluginval" ]; then
    case "$os" in
    macos) pluginval="$pluginval_dir/pluginval.app/Contents/MacOS/pluginval" ;;
    *) pluginval="$pluginval_dir/pluginval$exe" ;;
    esac
    if [ ! -x "$pluginval" ]; then
        if [ "$no_fetch" != 1 ]; then
            fetch Tracktion/pluginval "$PLUGINVAL_VERSION" "$pluginval_asset" "$pluginval_sha" "$pluginval_dir"
            if [ -e "$pluginval" ]; then chmod +x "$pluginval"; else pluginval=""; fi
        else
            pluginval=""
        fi
    fi
fi

# Only the validator's own submodules, and none of the SDK's examples or VSTGUI.
vst3="${VST3_VALIDATOR:-}"
sdk="$dir/vst3sdk-$VST3_SDK"
if [ -z "$vst3" ] && [ -d "$sdk/build/bin" ]; then
    vst3="$(find "$sdk/build/bin" -type f -name "validator$exe" | head -n 1)"
fi
if [ -z "$vst3" ] && [ "$no_fetch" != 1 ]; then
    rm -rf "$sdk"
    git clone -q --depth 1 --branch "$VST3_SDK" https://github.com/steinbergmedia/vst3sdk "$sdk"
    git -C "$sdk" submodule update -q --init --depth 1 base cmake pluginterfaces public.sdk
    cmake -S "$sdk" -B "$sdk/build" -DCMAKE_BUILD_TYPE=Release \
        -DSMTG_ENABLE_VST3_PLUGIN_EXAMPLES=OFF -DSMTG_ENABLE_VST3_HOSTING_EXAMPLES=OFF \
        -DSMTG_ENABLE_VSTGUI_SUPPORT=OFF
    cmake --build "$sdk/build" --config Release --target validator --parallel
    vst3="$(find "$sdk/build/bin" -type f -name "validator$exe" | head -n 1)"
fi

# Each validator must now be an executable file. Only IF20_NO_FETCH=1 may leave one out (it is
# then reported as SKIPPED); otherwise a release that unpacked, or an SDK that built, without the
# expected binary, or a CLAP_VALIDATOR, PLUGINVAL or VST3_VALIDATOR path that is not an
# executable file, fails the run.
check_tool() {
    local name="$1" path="$2" where="$3"
    if [ -n "$path" ] && [ ! -x "$path" ]; then
        echo "validate.sh: $name: $path is not an executable file" >&2
        exit 1
    fi
    if [ -z "$path" ] && [ "$no_fetch" != 1 ]; then
        echo "validate.sh: $name: fetched or built, but no executable was found under $where" >&2
        exit 1
    fi
}
check_tool clap-validator "$clap" "$work"
check_tool pluginval "$pluginval" "$pluginval_dir"
check_tool "Steinberg's VST3 validator" "$vst3" "$sdk/build/bin"

gui=()
display=()
if [ "${IF20_SKIP_GUI_TESTS:-0}" = 1 ]; then
    gui=(--skip-gui-tests)
elif [ "$os" = linux ] && [ -z "${DISPLAY:-}" ]; then
    if ! command -v xvfb-run > /dev/null; then
        echo "validate.sh: no display and no xvfb-run: install xvfb, or set IF20_SKIP_GUI_TESTS=1" >&2
        exit 1
    fi
    display=(xvfb-run -a)
fi

if [ -n "$clap" ]; then
    echo "== clap-validator ($("$clap" --version))"
    "$clap" validate "$clap_bundle"
else
    skipped+=("clap-validator")
fi

if [ -n "$pluginval" ]; then
    echo "== pluginval $PLUGINVAL_VERSION, strictness 10${gui[*]:+, editor tests skipped}"
    ${display[@]+"${display[@]}"} "$pluginval" --strictness-level 10 --validate-in-process \
        ${gui[@]+"${gui[@]}"} --validate "$vst3_bundle"
else
    skipped+=("pluginval")
fi

if [ -n "$vst3" ]; then
    echo "== Steinberg's VST3 validator, SDK $VST3_SDK"
    "$vst3" "$vst3_bundle"
else
    skipped+=("Steinberg VST3 validator")
fi

if [ "$os" = macos ]; then
    if [ ! -e "$component_bundle" ]; then
        echo "validate.sh: $component_bundle is missing: build it with scripts/bundle.sh" >&2
        exit 1
    fi
    components="$HOME/Library/Audio/Plug-Ins/Components"
    mkdir -p "$components"
    rm -rf "$components/IF-20.component"
    if [ "$component_bundle" = /Library/Audio/Plug-Ins/Components/IF-20.component ]; then
        # Installed for every user already (the installer's copy): validated there, with no
        # copy of the user's own in front of it.
        components=/Library/Audio/Plug-Ins/Components
    else
        ditto "$component_bundle" "$components/IF-20.component"
    fi
    # The system's registry of Audio Units, restarted so that it reads the new copy now.
    killall -9 AudioComponentRegistrar 2> /dev/null || true
    # The component's codes (crates/if20-plugin/scripts/auv2/CMakeLists.txt): never to change.
    echo "== auval, strict"
    auval -strict -v aumu IF20 IdlF
    if [ -n "$pluginval" ]; then
        # As the CA-72's: a three-minute inactivity budget for the AU, whose stress test can
        # run long without output; every conformance, stress and editor test is kept.
        echo "== pluginval $PLUGINVAL_VERSION, strictness 10, the Audio Unit, 180000 ms timeout${gui[*]:+ (editor tests skipped)}"
        "$pluginval" --strictness-level 10 --validate-in-process --timeout-ms 180000 \
            ${gui[@]+"${gui[@]}"} --validate "$components/IF-20.component"
    fi
fi

if [ ${#skipped[@]} -gt 0 ]; then
    echo "== SKIPPED (not installed; IF20_NO_FETCH=1 allows this): ${skipped[*]}"
fi
echo "== validate.sh: every validator that ran passed"

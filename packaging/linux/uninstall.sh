#!/bin/sh
# Removes the IF-20's CLAP and VST3 plug-ins, desktop application and licences that install.sh
# put in place.
#   ./uninstall.sh               from ~/.clap, ~/.vst3, ~/.local/bin and ~/.local/share
#   ./uninstall.sh --system      from /usr/lib/clap, /usr/lib/vst3, /usr/bin and /usr/share (sudo)
#   ./uninstall.sh --prefix DIR  from DIR/lib/clap, DIR/lib/vst3, DIR/bin and DIR/share
# Running it again, or where nothing is installed, changes nothing. Presets, the application's
# session and the settings the plug-in saved are kept; hosts' projects keep their own copies of
# the IF-20's state.
set -eu
mode=user
prefix=""
while [ "$#" -gt 0 ]; do
    case "$1" in
    --system) mode=system ;;
    --prefix)
        shift
        [ "$#" -gt 0 ] || { echo 'uninstall.sh: --prefix needs a folder' >&2; exit 2; }
        case "$1" in /*) prefix="$1" ;; *) echo 'uninstall.sh: --prefix must be an absolute path' >&2; exit 2 ;; esac
        mode=prefix
        ;;
    -h | --help) sed -n '2,9s/^# \{0,1\}//p' "$0"; exit 0 ;;
    *) echo "uninstall.sh: unknown option $1 (try --help)" >&2; exit 2 ;;
    esac
    shift
done

case "$mode" in
user)
    clap="$HOME/.clap"
    vst3="$HOME/.vst3"
    bin="$HOME/.local/bin"
    share="${XDG_DATA_HOME:-$HOME/.local/share}"
    ;;
system)
    clap=/usr/lib/clap
    vst3=/usr/lib/vst3
    bin=/usr/bin
    share=/usr/share
    ;;
prefix)
    clap="$prefix/lib/clap"
    vst3="$prefix/lib/vst3"
    bin="$prefix/bin"
    share="$prefix/share"
    ;;
esac
doc="$share/doc/IF-20"
desktop="$share/applications/com.idlefoundry.if20.desktop"
icon="$share/icons/hicolor/256x256/apps/com.idlefoundry.if20.png"

use_sudo=""
if [ "$mode" != user ] && [ "$(id -u)" -ne 0 ]; then
    for folder in "$clap" "$vst3" "$doc" "$bin" "$(dirname "$desktop")" "$(dirname "$icon")"; do
        if [ -e "$folder" ] && [ ! -w "$folder" ]; then use_sudo=sudo; fi
    done
fi

removed=0
for path in "$clap/IF-20.clap" "$vst3/IF-20.vst3" "$vst3/IF-20.vst3.new" "$doc" \
    "$bin/if20-standalone" "$bin/if20-mcp" "$desktop" "$icon"; do
    if [ -e "$path" ] || [ -L "$path" ]; then
        $use_sudo rm -rf "$path"
        removed=1
    fi
done
# The plug-in folders themselves only when the IF-20 was all they held.
for folder in "$clap" "$vst3"; do
    [ -d "$folder" ] && $use_sudo rmdir "$folder" 2> /dev/null || true
done
if [ "$removed" = 1 ]; then
    echo "Removed the IF-20 from $clap, $vst3, $bin and $share."
else
    echo "The IF-20 is not installed in $clap, $vst3 or $bin; nothing to remove."
fi

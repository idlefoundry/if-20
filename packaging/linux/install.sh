#!/bin/sh
# Installs the IF-20's CLAP and VST3 plug-ins from this archive.
#   ./install.sh               for the current user: ~/.clap and ~/.vst3
#   ./install.sh --system      for everyone: /usr/lib/clap and /usr/lib/vst3 (uses sudo)
#   ./install.sh --prefix DIR  DIR/lib/clap and DIR/lib/vst3 (sudo if DIR is not writable);
#                              hosts find CLAP plug-ins there only through CLAP_PATH
#   ./install.sh --uninstall   the same as ./uninstall.sh, with the same options
# The licences go in ~/.local/share/doc/IF-20 (system: /usr/share/doc/IF-20, prefix:
# DIR/share/doc/IF-20). Installing again replaces an earlier version.
set -eu
# Folders this creates (and, through sudo, which keeps the stricter of the two) readable by
# everyone, whatever the user's own umask: a 077 one would leave /usr/lib/clap unreadable by
# the other users a --system install is for.
umask 022
here="$(cd "$(dirname "$0")" && pwd)"
mode=user
prefix=""
uninstall=0
while [ "$#" -gt 0 ]; do
    case "$1" in
    --system) mode=system ;;
    --prefix)
        shift
        [ "$#" -gt 0 ] || { echo 'install.sh: --prefix needs a folder' >&2; exit 2; }
        case "$1" in /*) prefix="$1" ;; *) echo 'install.sh: --prefix must be an absolute path' >&2; exit 2 ;; esac
        mode=prefix
        ;;
    --uninstall) uninstall=1 ;;
    -h | --help) sed -n '2,9s/^# \{0,1\}//p' "$0"; exit 0 ;;
    *) echo "install.sh: unknown option $1 (try --help)" >&2; exit 2 ;;
    esac
    shift
done

case "$mode" in
user)
    clap="$HOME/.clap"
    vst3="$HOME/.vst3"
    doc="${XDG_DATA_HOME:-$HOME/.local/share}/doc/IF-20"
    ;;
system)
    clap=/usr/lib/clap
    vst3=/usr/lib/vst3
    doc=/usr/share/doc/IF-20
    ;;
prefix)
    clap="$prefix/lib/clap"
    vst3="$prefix/lib/vst3"
    doc="$prefix/share/doc/IF-20"
    ;;
esac

# sudo only where the nearest existing folder is not ours to write.
use_sudo=""
if [ "$mode" != user ] && [ "$(id -u)" -ne 0 ]; then
    for folder in "$clap" "$vst3" "$doc"; do
        while [ ! -d "$folder" ]; do folder="$(dirname "$folder")"; done
        [ -w "$folder" ] || use_sudo=sudo
    done
fi

if [ "$uninstall" = 1 ]; then
    set -- "--$mode"
    [ "$mode" = prefix ] && set -- --prefix "$prefix"
    [ "$mode" = user ] && set --
    exec "$here/uninstall.sh" "$@"
fi

# The whole payload first, so that nothing installed is replaced by half a copy.
for f in IF-20.clap IF-20.vst3 LICENSE.txt THIRD-PARTY-NOTICES.txt licenses; do
    [ -e "$here/$f" ] || { echo "install.sh: $here/$f is missing; unpack the whole archive" >&2; exit 1; }
done

$use_sudo mkdir -p "$clap" "$vst3" "$doc"
$use_sudo rm -rf "$vst3/IF-20.vst3.new"
$use_sudo cp -R "$here/IF-20.vst3" "$vst3/IF-20.vst3.new"
$use_sudo chmod -R u=rwX,go=rX "$vst3/IF-20.vst3.new"
$use_sudo chmod 755 "$vst3"/IF-20.vst3.new/Contents/*/IF-20.so
$use_sudo rm -rf "$vst3/IF-20.vst3"
$use_sudo mv "$vst3/IF-20.vst3.new" "$vst3/IF-20.vst3"
$use_sudo install -m 755 "$here/IF-20.clap" "$clap/IF-20.clap"
$use_sudo rm -rf "$doc/licenses"
$use_sudo mkdir -p "$doc/licenses"
$use_sudo install -m 644 "$here/LICENSE.txt" "$here/THIRD-PARTY-NOTICES.txt" "$doc/"
$use_sudo install -m 644 "$here"/licenses/* "$doc/licenses/"
[ -f "$here/README.txt" ] && $use_sudo install -m 644 "$here/README.txt" "$doc/README.txt"

echo "Installed IF-20.clap in $clap and IF-20.vst3 in $vst3 (licences in $doc)."
if [ "$mode" = prefix ]; then
    echo "CLAP hosts search ~/.clap and /usr/lib/clap; add $clap to CLAP_PATH for them to find it."
fi
echo 'Rescan plug-ins in your host to find the IF-20.'

# The libraries the plug-in links, which a minimal system may lack.
if command -v ldd > /dev/null 2>&1; then
    missing="$(ldd "$clap/IF-20.clap" 2> /dev/null | sed -n 's/^[[:space:]]*\([^ ]*\) => not found.*/\1/p')"
    if [ -n "$missing" ]; then
        echo "Warning: the IF-20 needs libraries this system lacks:" $missing >&2
        echo '  Debian/Ubuntu: libx11-6 libxcb1 libx11-xcb1 libgl1; Fedora/Arch: the corresponding X11 and OpenGL libraries.' >&2
    fi
fi

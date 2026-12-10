#!/bin/sh
# Installs the IF-20's CLAP and VST3 plug-ins and its desktop application from this archive.
#   ./install.sh               for the current user: ~/.clap, ~/.vst3, ~/.local/bin, ~/.local/share
#   ./install.sh --system      for everyone: /usr/lib/clap, /usr/lib/vst3, /usr/bin, /usr/share
#                              (uses sudo)
#   ./install.sh --prefix DIR  DIR/lib/clap, DIR/lib/vst3, DIR/bin, DIR/share (sudo if DIR is
#                              not writable); hosts find CLAP plug-ins there only through
#                              CLAP_PATH, and menus show the application only when DIR/share is
#                              in XDG_DATA_DIRS
#   ./install.sh --uninstall   the same as ./uninstall.sh, with the same options
# The application's menu entry goes in share/applications and its icon in
# share/icons/hicolor/256x256/apps; the licences in ~/.local/share/doc/IF-20 (system:
# /usr/share/doc/IF-20, prefix: DIR/share/doc/IF-20). Installing again replaces an earlier version.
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
    -h | --help) sed -n '2,14s/^# \{0,1\}//p' "$0"; exit 0 ;;
    *) echo "install.sh: unknown option $1 (try --help)" >&2; exit 2 ;;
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
applications="$share/applications"
icons="$share/icons/hicolor/256x256/apps"

# sudo only where the nearest existing folder is not ours to write.
use_sudo=""
if [ "$mode" != user ] && [ "$(id -u)" -ne 0 ]; then
    for folder in "$clap" "$vst3" "$doc" "$bin" "$applications" "$icons"; do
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
for f in IF-20.clap IF-20.vst3 if20-standalone if20-mcp IF-20.desktop com.idlefoundry.if20.png \
    LICENSE.txt THIRD-PARTY-NOTICES.txt licenses; do
    [ -e "$here/$f" ] || { echo "install.sh: $here/$f is missing; unpack the whole archive" >&2; exit 1; }
done

$use_sudo mkdir -p "$clap" "$vst3" "$doc" "$bin" "$applications" "$icons"
$use_sudo rm -rf "$vst3/IF-20.vst3.new"
$use_sudo cp -R "$here/IF-20.vst3" "$vst3/IF-20.vst3.new"
$use_sudo chmod -R u=rwX,go=rX "$vst3/IF-20.vst3.new"
$use_sudo chmod 755 "$vst3"/IF-20.vst3.new/Contents/*/IF-20.so
if [ -f "$vst3/IF-20.vst3.new/Contents/Resources/IF-20.clap" ]; then
    $use_sudo chmod 755 "$vst3/IF-20.vst3.new/Contents/Resources/IF-20.clap"
fi
$use_sudo rm -rf "$vst3/IF-20.vst3"
$use_sudo mv "$vst3/IF-20.vst3.new" "$vst3/IF-20.vst3"
$use_sudo install -m 755 "$here/IF-20.clap" "$clap/IF-20.clap"
$use_sudo install -m 755 "$here/if20-standalone" "$bin/if20-standalone"
$use_sudo install -m 755 "$here/if20-mcp" "$bin/if20-mcp"
$use_sudo install -m 644 "$here/com.idlefoundry.if20.png" "$icons/com.idlefoundry.if20.png"

# The menu entry runs the installed binary by its absolute path, whatever PATH holds. The
# desktop entry format decodes its own escapes and then Exec's quoting, so the path is escaped
# for both and passed to a fixed shell program as an argument, never as part of the program
# (GLib also rejects a literal percent sign in the executable's name), as the CA-72 does.
desktop_arg() {
    printf '%s' "$1" | sed 's/\\/\\\\/g; s/"/\\"/g; s/`/\\`/g; s/\$/\\$/g; s/%/%%/g; s/\\/\\\\/g'
}
exe="$(desktop_arg "$bin/if20-standalone")"
launcher="$(desktop_arg 'exec "$1"')"
icon=com.idlefoundry.if20
# A prefix is outside the icon themes' search path: there the entry names the icon's file.
[ "$mode" = prefix ] && icon="$icons/com.idlefoundry.if20.png"
{
    sed -e '/^Exec=/d' -e '/^Icon=/d' "$here/IF-20.desktop"
    printf 'Exec=/bin/sh -c "%s" sh "%s"\n' "$launcher" "$exe"
    printf 'Icon=%s\n' "$icon"
} | $use_sudo tee "$applications/com.idlefoundry.if20.desktop" > /dev/null
$use_sudo chmod 644 "$applications/com.idlefoundry.if20.desktop"

$use_sudo rm -rf "$doc/licenses"
$use_sudo mkdir -p "$doc/licenses"
$use_sudo install -m 644 "$here/LICENSE.txt" "$here/THIRD-PARTY-NOTICES.txt" "$doc/"
$use_sudo install -m 644 "$here"/licenses/* "$doc/licenses/"
[ -f "$here/README.txt" ] && $use_sudo install -m 644 "$here/README.txt" "$doc/README.txt"

echo "Installed IF-20.clap in $clap and IF-20.vst3 in $vst3 (licences in $doc)."
echo "Installed the IF-20 application as $bin/if20-standalone; open IF-20 from your applications menu."
if [ "$mode" = prefix ]; then
    echo "CLAP hosts search ~/.clap and /usr/lib/clap; add $clap to CLAP_PATH for them to find it."
    echo "Menus show the application when $share is in XDG_DATA_DIRS."
fi
echo 'Rescan plug-ins in your host to find the IF-20.'

# The libraries the plug-in and the application link, which a minimal system may lack.
if command -v ldd > /dev/null 2>&1; then
    missing="$(ldd "$clap/IF-20.clap" "$bin/if20-standalone" 2> /dev/null |
        sed -n 's/^[[:space:]]*\([^ ]*\) => not found.*/\1/p' | sort -u)"
    if [ -n "$missing" ]; then
        echo "Warning: the IF-20 needs libraries this system lacks:" $missing >&2
        echo '  Debian/Ubuntu: libx11-6 libxcb1 libx11-xcb1 libgl1 libasound2; Fedora/Arch: the corresponding X11, OpenGL and ALSA libraries.' >&2
    fi
fi

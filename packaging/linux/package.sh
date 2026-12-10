#!/usr/bin/env bash
# Makes the Linux release archive from the bundles in <target>/bundled (scripts/bundle.sh):
#
#   <target>/packages/IF-20-<version>-Linux-<arch>.tar.gz (and its .sha256)
#
# holding, in IF-20-<version>-Linux-<arch>/:
#
#   IF-20.clap             the CLAP plug-in (the shared library itself)
#   IF-20.vst3/            the VST3 bundle, LICENSE.txt and the notices in Contents/Resources
#   if20-standalone        the desktop application (scripts/standalone.sh), with
#   IF-20.desktop          its menu entry and
#   com.idlefoundry.if20.png  its icon
#   install.sh             puts the plug-ins in ~/.clap and ~/.vst3 and the application in
#                          ~/.local/bin, its entry and icon in ~/.local/share (or, --system,
#                          /usr/lib/clap, /usr/lib/vst3, /usr/bin and /usr/share; --prefix DIR,
#                          DIR/lib/clap, DIR/lib/vst3, DIR/bin and DIR/share)
#   uninstall.sh           takes them out again
#   README.txt             how to install
#   LICENSE.txt, THIRD-PARTY-NOTICES.txt, licenses/
#
# As the CA-72's Linux installer (its scripts/package.sh and scripts/installer/install.sh).
# The archive keeps the binaries' and scripts' executable bits (0755).
set -euo pipefail

# shellcheck source=../common.sh
. "$(dirname "$0")/../common.sh"
packaging_start linux

here="$root/packaging/linux"
standalone=(if20-standalone if20-mcp IF-20.desktop com.idlefoundry.if20.png)
for f in "${standalone[@]}"; do
    if [ ! -e "$bundles/$f" ]; then
        echo "linux/package.sh: $bundles/$f is missing: build the application first (scripts/standalone.sh)" >&2
        exit 1
    fi
done
name="IF-20-$version-Linux-$(uname -m)"
stage="$work/$name"
mkdir -p "$stage"
cp -R "$bundles/IF-20.vst3" "$stage/"
cp "$bundles/IF-20.clap" "$stage/"
for f in "${standalone[@]}"; do cp "$bundles/$f" "$stage/"; done
chmod 755 "$stage/IF-20.clap" "$stage"/IF-20.vst3/Contents/*/IF-20.so "$stage/if20-standalone" \
    "$stage/if20-mcp"
if [ -f "$stage/IF-20.vst3/Contents/Resources/IF-20.clap" ]; then
    chmod 755 "$stage/IF-20.vst3/Contents/Resources/IF-20.clap"
fi
chmod 644 "$stage/IF-20.desktop" "$stage/com.idlefoundry.if20.png"
mkdir -p "$stage/IF-20.vst3/Contents/Resources"
docs "$stage/IF-20.vst3/Contents/Resources"
docs "$stage"
cp "$here/install.sh" "$here/uninstall.sh" "$stage/"
chmod 755 "$stage/install.sh" "$stage/uninstall.sh"
sed "s/@VERSION@/$version/g" "$here/README.txt" > "$stage/README.txt"
find "$stage" -type d -exec chmod 755 {} +

archive="$out/$name.tar.gz"
rm -f "$archive" "$archive.sha256"
# Owned by nobody in particular, so that unpacking as root does not keep the builder's IDs.
tar -C "$work" --owner=0 --group=0 --numeric-owner -czf "$archive" "$name"
sha256_line "$archive" > "$archive.sha256"
tar -tzvf "$archive"
echo "$archive"

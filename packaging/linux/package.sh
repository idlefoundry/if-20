#!/usr/bin/env bash
# Makes the Linux release archive from the bundles in <target>/bundled (scripts/bundle.sh):
#
#   <target>/packages/IF-20-<version>-Linux-<arch>.tar.gz (and its .sha256)
#
# holding, in IF-20-<version>-Linux-<arch>/:
#
#   IF-20.clap             the CLAP plug-in (the shared library itself)
#   IF-20.vst3/            the VST3 bundle, LICENSE.txt and the notices in Contents/Resources
#   install.sh             puts both in ~/.clap and ~/.vst3 (or, --system, /usr/lib/clap and
#                          /usr/lib/vst3; --prefix DIR, DIR/lib/clap and DIR/lib/vst3)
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
name="IF-20-$version-Linux-$(uname -m)"
stage="$work/$name"
mkdir -p "$stage"
cp -R "$bundles/IF-20.vst3" "$stage/"
cp "$bundles/IF-20.clap" "$stage/"
chmod 755 "$stage/IF-20.clap" "$stage"/IF-20.vst3/Contents/*/IF-20.so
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

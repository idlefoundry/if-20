#!/usr/bin/env bash
# Makes the installer for the platform it runs on from the bundles in <target>/bundled
# (scripts/bundle.sh; on macOS IF20_UNIVERSAL=1 scripts/bundle.sh, for Apple silicon and
# Intel) and the desktop application beside them (scripts/standalone.sh), into
# <target>/packages, as the CA-72's scripts/package.sh:
#
#   macOS    IF-20-<version>-macOS.pkg            packaging/macos/package.sh
#   Windows  IF-20-<version>-Windows-setup.exe    packaging/windows/package.sh (Inno Setup 6)
#   Linux    IF-20-<version>-Linux-x86_64.tar.gz  packaging/linux/package.sh (install.sh,
#                                                 uninstall.sh)
#
# Each with its .sha256 beside it. Signing is optional and described in packaging/README.md.
set -euo pipefail

root="$(cd "$(dirname "$0")/.." && pwd)"
case "$(uname -s)" in
Darwin) exec "$root/packaging/macos/package.sh" ;;
Linux) exec "$root/packaging/linux/package.sh" ;;
MINGW* | MSYS* | CYGWIN*) exec "$root/packaging/windows/package.sh" ;;
*) echo "package.sh: $(uname -s) is not a platform the plug-in is built for" >&2; exit 1 ;;
esac

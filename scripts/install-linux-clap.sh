#!/usr/bin/env bash
set -euo pipefail
root="$(cd "$(dirname "$0")/.." && pwd)"
cd "$root"
cargo build --release -p if20-plugin --lib
mkdir -p "$HOME/.clap"
cp -f target/release/libif20_plugin.so "$HOME/.clap/if-20.clap.tmp"
mv -f "$HOME/.clap/if-20.clap.tmp" "$HOME/.clap/if-20.clap"
ls -lh "$HOME/.clap/if-20.clap"

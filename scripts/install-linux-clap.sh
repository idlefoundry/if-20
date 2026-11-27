#!/usr/bin/env bash
set -euo pipefail
root="$(cd "$(dirname "$0")/.." && pwd)"
target_dir="${CARGO_TARGET_DIR:-$root/target}"
cd "$root"
cargo build --release -p if20-plugin --lib --bin smoke_clap
mkdir -p "$HOME/.clap"
cp -f "$target_dir/release/libif20_plugin.so" "$HOME/.clap/if-20.clap.tmp"
mv -f "$HOME/.clap/if-20.clap.tmp" "$HOME/.clap/if-20.clap"
ls -lh "$HOME/.clap/if-20.clap"

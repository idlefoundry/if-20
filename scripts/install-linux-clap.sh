#!/usr/bin/env bash
set -euo pipefail
root="$(cd "$(dirname "$0")/.." && pwd)"
cd "$root"
python3 scripts/prepare-deps.py
cargo build --release -p if20-plugin --lib --bin smoke_clap
target_dir="$(cargo metadata --format-version 1 --no-deps | python3 -c 'import sys,json; print(json.load(sys.stdin)["target_directory"])')"
mkdir -p "$HOME/.clap"
cp -f "$target_dir/release/libif20_plugin.so" "$HOME/.clap/if-20.clap.tmp"
mv -f "$HOME/.clap/if-20.clap.tmp" "$HOME/.clap/if-20.clap"
ls -lh "$HOME/.clap/if-20.clap"

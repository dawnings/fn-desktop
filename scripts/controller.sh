#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")/.."
case "${1:-}" in
 x86_64/generic) cpu=x86_64 ;;
 arm64/rk3576) cpu=aarch64 ;;
 *) exit 2 ;;
esac
export ZIG_GLOBAL_CACHE_DIR="$PWD/dist/zig-cache"
export PATH="$PWD/dist/zig/ziglang:$PATH"
export TARGET_CC="$PWD/scripts/zig-cc"
export TARGET_AR="$PWD/scripts/zig-ar"
export FN_CPU="$cpu"
triple=$cpu-unknown-linux-musl
export "CARGO_TARGET_$(echo "$cpu" | tr a-z A-Z)_UNKNOWN_LINUX_MUSL_LINKER=rust-lld"
cargo build --locked --release --target "$triple"
mkdir -p "dist/$1"
for bin in controller live opener; do cp "target/$triple/release/$bin" "dist/$1/$bin"; done

#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")/.."
export ZIG_GLOBAL_CACHE_DIR="$PWD/dist/zig-cache" PATH="$PWD/dist/zig/ziglang:$PATH"
export CARGO_TARGET_X86_64_UNKNOWN_LINUX_GNU_LINKER="$PWD/scripts/zig-gnu"
export TARGET_CC="$PWD/scripts/zig-gnu" TARGET_AR="$PWD/scripts/zig-ar"
export CARGO_TARGET_DIR="$PWD/dist/slint-target"
cargo build --locked --manifest-path shell/Cargo.toml --features window --release --target x86_64-unknown-linux-gnu -j 7
cp "$CARGO_TARGET_DIR/x86_64-unknown-linux-gnu/release/"{fn-shell,live-ui} dist/x86_64/generic/

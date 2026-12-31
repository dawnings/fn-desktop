#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")/.."
export ZIG_GLOBAL_CACHE_DIR="$PWD/dist/zig-cache" PATH="$PWD/dist/zig/ziglang:$PATH"
export CARGO_TARGET_X86_64_UNKNOWN_LINUX_GNU_LINKER="$PWD/scripts/zig-gnu"
export TARGET_CC="$PWD/scripts/zig-gnu" TARGET_AR="$PWD/scripts/zig-ar"
export CARGO_TARGET_DIR="$PWD/dist/smith-target"
export FN_COMPOSITOR_LIBS="${FN_COMPOSITOR_LIBS:-$PWD/dist/smith-libs}"
if [[ ! -r "$FN_COMPOSITOR_LIBS/libxkbcommon.so" ]]; then
 mkdir -p "$FN_COMPOSITOR_LIBS"
 docker cp -L fn-kodi-213-amd-dev:/usr/lib/x86_64-linux-gnu/libxkbcommon.so.0 "$FN_COMPOSITOR_LIBS/libxkbcommon.so"
fi
cargo build --locked --manifest-path compositor/Cargo.toml --release --target x86_64-unknown-linux-gnu -j 7
cp "$CARGO_TARGET_DIR/x86_64-unknown-linux-gnu/release/fn-compositor" dist/x86_64/generic/

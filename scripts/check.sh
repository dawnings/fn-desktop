#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")/.."
cargo fmt --check
cargo test --locked
cargo clippy --locked --all-targets -- -D warnings
node --check web/app.js
for f in scripts/*.sh tests/*.sh fnos/cmd/* providers/main opener/cmd/*; do bash -n "$f"; done

node tests/opener.cjs

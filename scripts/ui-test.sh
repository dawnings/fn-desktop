#!/bin/sh
set -eu
cd "$(dirname "$0")/.."
mkdir -p dist/panels
cp ../飞牛影视/admin.js dist/panels/film.js
cp providers/live/admin.js dist/panels/live.js
cp ../飞牛串流/admin.js dist/panels/stream.js
cp ../飞牛游戏厅/admin.js dist/panels/arcade.js
cp ../肥牛监控/admin.js dist/panels/monitor.js
cargo build --locked
cp target/debug/controller dist/preview
node tests/ui.cjs

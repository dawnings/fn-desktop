#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")/.."
target=${1:?x86_64/generic or arm64/rk3576}
case "$target" in x86_64/generic|arm64/rk3576);; *) exit 2;; esac
source "scripts/targets/$target/target.env"
sh scripts/prepare.sh
name=fn-kodi-213-${arch%64}-dev
if docker container inspect "$name" >/dev/null 2>&1; then
 test "$(docker inspect -f '{{(index .Mounts 0).Source}}' "$name")" = "$PWD/vendor/kodi"
 docker start "$name"
else
 docker run -d --name "$name" --platform "linux/$arch" -v "$PWD/vendor/kodi:/src:ro" ubuntu:24.04 sleep infinity
fi
trap 'docker stop "$name" >/dev/null' EXIT
docker exec -i "$name" sh <scripts/deps.sh
docker exec -e JOBS="${JOBS:-6}" -i "$name" sh <scripts/compile.sh
mkdir -p "dist/$target"
docker cp "$name:/stage/usr" "dist/$target/"

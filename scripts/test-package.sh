#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")/.."
target=${1:?target}
case "$target" in x86_64/generic|arm64/rk3576);; *) exit 2;; esac
source "scripts/targets/$target/target.env"
film_stage="${FN_FILM_REPO:-$PWD/../飞牛影视}/dist/$target/film-stage.txt"
test -r "$film_stage" || { echo "请先在影视仓库构建并打包 $target" >&2; exit 1; }
name=fn-kodi-213-${arch%64}-dev
docker start "$name"
trap 'docker stop "$name" >/dev/null' EXIT
docker exec "$name" sh -c 'if test -d /tmp/pkg; then mv /tmp/pkg /tmp/previous-$(date +%s); fi'
docker cp "$(cat "dist/$target/stage.txt")/." "$name:/tmp/pkg"
for service in film live; do
 dest=/tmp/provider-$service-$$
 if [[ $service = film ]];then user=daemon; stage="$film_stage"; else user=www-data; stage="dist/$target/live-stage.txt"; fi
 docker cp "$(cat "$stage")/." "$name:$dest"
 docker exec "$name" chown -R "$user" "$dest"
 docker exec -u "$user" -w "$dest" -e FN_DESKTOP_USER=ubuntu -e TRIM_APPDEST="$dest/app" -e TRIM_PKGVAR="$dest/var" -e TRIM_PKGTMP="$dest/tmp" "$name" cmd/main start
done
for file in input-client.c input-client.sh acl.py package.sh native.py slint.py playback.py streams.py film_fixture.py; do docker cp "tests/$file" "$name:/tmp/$file"; done
docker exec "$name" chown -R ubuntu:ubuntu /tmp/pkg
open=
if [[ $target = x86_64/generic ]];then
 dest=/tmp/provider-open-$$
 docker cp "$(cat dist/$target/open-stage.txt)/." "$name:$dest"
 docker exec "$name" chown -R nobody "$dest"
 docker exec -u nobody -w "$dest" -e FN_DESKTOP_USER=ubuntu -e TRIM_APPDEST="$dest/app" -e TRIM_PKGVAR="$dest/var" -e TRIM_PKGTMP="$dest/tmp" "$name" cmd/main start
 # Only the fixture gateway account needs to connect to the test socket.
 open=$dest/app/app.sock
 docker exec "$name" chgrp ubuntu "$dest" "$dest/app" "$open"
 docker exec "$name" chmod g+x "$dest" "$dest/app"
 docker exec "$name" chmod g+rw "$open"
fi
docker exec -u ubuntu -e FN_OPEN_USER=nobody -e TEST_OPENER="$open" "$name" bash /tmp/package.sh

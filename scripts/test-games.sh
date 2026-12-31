#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")/.."
name=fn-kodi-213-amd-dev
target=x86_64/generic
base=/tmp/fngames-$$
docker start "$name"
mkdir -p dist/screenshots/games
trap 'docker cp "$name:$base/testshots/." dist/screenshots/games/ || true; docker cp "$name:$base/tmp/desktop/compositor.log" dist/screenshots/games/events.log || true; docker stop "$name" >/dev/null' EXIT
docker cp "$(cat "dist/$target/stage.txt")/." "$name:$base"
docker exec "$name" chown -R ubuntu "$base"
for file in input-client.c input-client.sh slint.py playback.py test-games.py; do docker cp "tests/$file" "$name:/tmp/$file"; done
docker exec -u ubuntu -w "$base" "$name" bash -c 'bash /tmp/input-client.sh; cp test-client/client /tmp/fn-test-client'
for service in stream arcade;do
 dest="$base-$service"
 if [[ $service == stream ]];then user=daemon; repo=../飞牛串流;else user=www-data;repo=../飞牛游戏厅;fi
 docker cp "$(cat "$repo/dist/$target/stage.txt")/." "$name:$dest"
 if [[ $service == stream ]];then
  docker exec "$name" mkdir -p "$dest/app/runtime"
  docker cp tests/game-fixture.sh "$name:$dest/app/runtime/moonlight"
 fi
 docker exec "$name" chown -R "$user" "$dest"
 docker exec -u "$user" -w "$dest" -e FN_DESKTOP_USER=ubuntu -e TRIM_APPDEST="$dest/app" -e TRIM_PKGVAR="$dest/var" -e TRIM_PKGTMP="$dest/tmp" "$name" cmd/main start
done
docker exec -u ubuntu -w "$base" "$name" bash -ec '
 export TRIM_APPDEST=$PWD/app TRIM_PKGTMP=$PWD/tmp TRIM_PKGVAR=$PWD/var TRIM_PKGETC=$PWD/etc
 export XDG_RUNTIME_DIR=$PWD/xdg WAYLAND_DISPLAY=wayland-games HOME=$PWD/home LIBGL_ALWAYS_SOFTWARE=1 FN_DISABLE_VAAPI=1 FN_STREAM_USER=daemon FN_ARCADE_USER=www-data
 mkdir -m 700 xdg home etc
 mkdir -p var/media
 weston -B headless --debug --shell=kiosk-shell.so --renderer=pixman --socket=$WAYLAND_DISPLAY --width=1280 --height=720 --idle-time=0 >weston.log 2>&1 &
 sleep 1
 cmd/main start
 trap "cmd/main stop" EXIT
 python3 /tmp/test-games.py "$PWD/app/app.sock"
'

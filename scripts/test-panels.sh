#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")/.."
name=fn-kodi-213-amd-dev
target=x86_64/generic
base=/tmp/fnpanels-$$
docker start "$name"
trap 'docker stop "$name" >/dev/null' EXIT
docker cp "$(cat "dist/$target/stage.txt")/." "$name:$base"
docker exec "$name" chown -R ubuntu "$base"
for file in slint.py playback.py; do docker cp "tests/$file" "$name:/tmp/$file"; done
docker cp tests/test-panels.py "$name:/tmp/test-panels.py"
docker cp tests/rtsp-fixture.py "$name:/tmp/fixture.py"
for id in film live stream monitor arcade; do
 case $id in
 film) stage="../飞牛影视/dist/$target/film-stage.txt"; user=daemon;;
 live) stage="dist/$target/live-stage.txt"; user=www-data;;
 stream) stage="../飞牛串流/dist/$target/stage.txt"; user=games;;
 monitor) stage="../肥牛监控/dist/$target/stage.txt"; user=mail;;
 arcade) stage="../飞牛游戏厅/dist/$target/stage.txt"; user=backup;;
 esac
 dest="$base-$id"
 docker cp "$(cat "$stage")/." "$name:$dest"
 if [[ $id = stream ]];then docker cp tests/game-fixture.sh "$name:$dest/app/runtime/moonlight";fi
 docker exec "$name" chown -R "$user" "$dest"
 docker exec -u "$user" -w "$dest" -e FN_DESKTOP_USER=ubuntu -e TRIM_APPDEST="$dest/app" -e TRIM_PKGVAR="$dest/var" -e TRIM_PKGTMP="$dest/tmp" "$name" cmd/main start
done
docker exec -u ubuntu -w "$base" "$name" bash -ec '
 export TRIM_APPDEST=$PWD/app TRIM_PKGTMP=$PWD/tmp TRIM_PKGVAR=$PWD/var TRIM_PKGETC=$PWD/etc
 export XDG_RUNTIME_DIR=$PWD/xdg WAYLAND_DISPLAY=wayland-games HOME=$PWD/home LIBGL_ALWAYS_SOFTWARE=1 FN_DISABLE_VAAPI=1 FN_MONITOR_USER=mail FN_FILM_USER=daemon FN_LIVE_USER=www-data FN_STREAM_USER=games FN_ARCADE_USER=backup
 mkdir -m 700 xdg home etc
 mkdir -p var/media
 weston -B headless --debug --shell=kiosk-shell.so --renderer=pixman --socket=$WAYLAND_DISPLAY --width=1280 --height=720 --idle-time=0 >weston.log 2>&1 &
 sleep 1
 cmd/main start
 trap "cmd/main stop" EXIT
 python3 /tmp/fixture.py >fixture.log 2>&1 &
 python3 /tmp/test-panels.py "$PWD/app/app.sock"
'

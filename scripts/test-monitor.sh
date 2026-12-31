#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")/.."
name=fn-kodi-213-amd-dev
target=x86_64/generic
base=/tmp/fnmonitor-$$
docker start "$name"
mkdir -p dist/screenshots/monitor
trap 'docker cp "$name:$base/testshots/." dist/screenshots/monitor/ || true; docker cp "$name:$base/tmp/desktop/compositor.log" dist/screenshots/monitor/events.log || true; docker stop "$name" >/dev/null' EXIT
docker cp "$(cat "dist/$target/stage.txt")/." "$name:$base"
docker exec "$name" chown -R ubuntu "$base"
for file in slint.py playback.py; do docker cp "tests/$file" "$name:/tmp/$file"; done
docker cp tests/test-monitor.py "$name:/tmp/test-monitor.py"
docker cp tests/rtsp-fixture.py "$name:/tmp/fixture.py"
dest="$base-monitor"
docker cp "$(cat "../肥牛监控/dist/$target/stage.txt")/." "$name:$dest"
docker exec "$name" chown -R daemon "$dest"
docker exec -u daemon -w "$dest" -e FN_DESKTOP_USER=ubuntu -e TRIM_APPDEST="$dest/app" -e TRIM_PKGVAR="$dest/var" -e TRIM_PKGTMP="$dest/tmp" "$name" cmd/main start
docker exec -u ubuntu -w "$base" "$name" bash -ec '
 export TRIM_APPDEST=$PWD/app TRIM_PKGTMP=$PWD/tmp TRIM_PKGVAR=$PWD/var TRIM_PKGETC=$PWD/etc
 export XDG_RUNTIME_DIR=$PWD/xdg WAYLAND_DISPLAY=wayland-games HOME=$PWD/home LIBGL_ALWAYS_SOFTWARE=1 FN_DISABLE_VAAPI=1 FN_MONITOR_USER=daemon
 mkdir -m 700 xdg home etc
 mkdir -p var/media
 weston -B headless --debug --shell=kiosk-shell.so --renderer=pixman --socket=$WAYLAND_DISPLAY --width=1280 --height=720 --idle-time=0 >weston.log 2>&1 &
 sleep 1
 cmd/main start
 trap "cmd/main stop" EXIT
 python3 /tmp/fixture.py >fixture.log 2>&1 &
 python3 /tmp/test-monitor.py "$PWD/app/app.sock"
'

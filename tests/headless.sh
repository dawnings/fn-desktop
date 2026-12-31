#!/bin/sh
set -eu
export FN_DISABLE_VAAPI=1 LIBGL_ALWAYS_SOFTWARE=1
export HOME=/tmp/fn-test XDG_RUNTIME_DIR=/tmp/fn-test/run WAYLAND_DISPLAY=wayland-1
export KODI_HOME=/stage/usr/share/kodi KODI_BIN_HOME=/stage/usr/lib/aarch64-linux-gnu/kodi
export FN_PLAYER_SOCKET=$XDG_RUNTIME_DIR/player.sock
umask 077
mkdir -p "$XDG_RUNTIME_DIR" "$HOME/media"
cd "$HOME"
ffmpeg -nostdin -loglevel error -y -f lavfi -i testsrc2=size=320x180:rate=24 -t 90 -c:v mpeg4 media/test.mp4
weston -B headless --socket=wayland-1 --width=1280 --height=720 --idle-time=0 >weston.log 2>&1 &
sleep 2
/tmp/controller -socket "$XDG_RUNTIME_DIR/app.sock" -media "$HOME/media" -player "$FN_PLAYER_SOCKET" >controller.log 2>&1 &
exec "$KODI_BIN_HOME/kodi-wayland" --windowing=wayland >player.log 2>&1

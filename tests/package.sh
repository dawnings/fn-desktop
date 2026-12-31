#!/bin/bash
set -euo pipefail
cd /tmp/pkg
export TRIM_APPDEST=$PWD/app TRIM_PKGTMP=$PWD/tmp TRIM_PKGVAR=$PWD/var TRIM_PKGETC=$PWD/etc
export XDG_RUNTIME_DIR=$PWD/xdg WAYLAND_DISPLAY=wayland-test HOME=$PWD/home LIBGL_ALWAYS_SOFTWARE=1 FN_DISABLE_VAAPI=1
mkdir -p "$XDG_RUNTIME_DIR" "$HOME" etc var/media
echo 'pcm.!default { type null }' >"$HOME/.asoundrc"
chmod 700 "$XDG_RUNTIME_DIR"
opts=()
if [[ -x app/fn-shell ]]; then
 opts+=(--debug --shell=kiosk-shell.so --renderer=pixman)
 mkdir -p etc/apps.d
 echo '{"id":"live","name":"肥牛直播","mode":"exclusive"}' >etc/apps.d/live.json
fi
weston -B headless "${opts[@]}" --socket="$WAYLAND_DISPLAY" --width=1280 --height=720 --idle-time=0 >weston.log 2>&1 &
weston_pid=$!
mkdir -p streams
python3 /tmp/streams.py >streams.log 2>&1 &
http_pid=$!
python3 /tmp/acl.py >acl.log 2>&1 &
acl_pid=$!
export FN_FILM_USER=daemon FN_LIVE_USER=www-data FN_ACL_SOCKET="$PWD/acl.sock" TRIM_API_TOKEN=fixture
trap 'cmd/main stop; kill "$weston_pid" "$http_pid" "$acl_pid"' EXIT
ffmpeg -nostdin -loglevel error -y -f lavfi -i testsrc2=size=320x180:rate=24 -t 90 -c:v mpeg4 var/media/test.mp4
ffmpeg -nostdin -loglevel error -y -i var/media/test.mp4 -c:v mpeg2video -f mpegts streams/one.ts
cp streams/one.ts streams/two.ts
printf '#EXTM3U\n#EXTINF:-1,Channel A\nhttp://127.0.0.1:18092/one.ts\n#EXTINF:-1,Channel B\nhttp://127.0.0.1:18092/two.ts\n' >var/media/channels.m3u
mkdir -p external
mv var/media/test.mp4 external/test.mp4
cp external/test.mp4 external/episode.mp4
echo 'http://127.0.0.1:18092' >etc/tv-origin
export TRIM_DATA_ACCESSIBLE_PATHS=$PWD/external
echo "$TRIM_DATA_ACCESSIBLE_PATHS" >etc/shared-roots
cat >etc/films.json <<JSON
[{"item":{"title":"原片验证","ancestor_name":"电影","vote_average":"8.1","release_date":"2026-01-01","local_path":"$PWD/external/test.mp4","local_size":$(stat -c %s external/test.mp4)}}]
JSON
for i in 1 2; do
 ffmpeg -nostdin -loglevel error -y -f lavfi -i "color=blue:size=320x180" -frames:v 1 "var/media/$i.jpg"
 ffmpeg -nostdin -loglevel error -y -f lavfi -i anullsrc -t 12 "var/media/$i.wav"
done
# Headless test fixture only. Add an edit control to exercise Kodi's own modal keyboard.
sed -i '/<control type="fixedlist" id="9000">/a\  <onup>9900</onup>' app/share/kodi/addons/skin.estuary/xml/Home.xml
sed -i '/<controls>/a\  <control type="edit" id="9900"><left>120</left><top>200</top><width>600</width><height>60</height><font>font14</font><label>Test</label><ondown>9000</ondown></control>' app/share/kodi/addons/skin.estuary/xml/Home.xml
cmd/main start
cmd/main status
cmd/main start
for ((i=0;i<45;i++)); do [[ -S tmp/desktop/player.sock ]] && break; sleep 1; done
[[ -S tmp/desktop/player.sock ]] || { tail -10 tmp/desktop/player.log; exit 1; }
if [[ ! -x app/fn-shell ]]; then python3 /tmp/native.py "$PWD/tmp/desktop/player.sock"; fi
python3 /tmp/playback.py "$PWD/app/app.sock"
if grep -qE 'UDP: Listening|JSONRPC Server: Successfully initialized' tmp/desktop/log/kodi.log; then exit 1; fi
grep -Fq "VideoPlayer::OpenFile: $PWD/external/test.mp4" tmp/desktop/log/kodi.log
grep -Fq "VideoPlayer::OpenFile: $PWD/external/episode.mp4" tmp/desktop/log/kodi.log
echo "Original file OK"
cmd/main stop
if cmd/main status; then exit 1; else [[ $? == 3 ]]; fi
[[ ! -e app/app.sock && ! -e tmp/desktop/player.sock ]]
echo "Lifecycle OK"

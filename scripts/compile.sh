#!/bin/sh
set -eu
mkdir -p /build
cd /build
cmake -G Ninja /src -DCMAKE_INSTALL_PREFIX=/usr -DCORE_PLATFORM_NAME=wayland -DAPP_RENDER_SYSTEM=gles -DENABLE_DVDCSS=OFF -DENABLE_INTERNAL_CROSSGUID=OFF -DENABLE_PYTHON=OFF -DENABLE_TESTING=OFF -DENABLE_UPNP=OFF -DENABLE_MICROHTTPD=OFF -DCMAKE_BUILD_TYPE=Release -DCMAKE_CXX_FLAGS_RELEASE="-O1 -DNDEBUG" "$@"
ninja -j "${JOBS:-6}" kodi
DESTDIR=/stage cmake --install . --strip
skin=/stage/usr/share/kodi/addons/skin.estuary
sed -i 's/NotoSans-Regular.ttf/wqy-zenhei.ttc/g' "$skin/xml/Font.xml"
cp /usr/share/fonts/truetype/wqy/wqy-zenhei.ttc "$skin/fonts/"
cp /usr/share/doc/fonts-wqy-zenhei/copyright "$skin/fonts/wqy-LICENSE"

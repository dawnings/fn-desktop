#!/bin/sh
set -eu
cd "$(dirname "$0")/.."
mkdir -p vendor
archive=vendor/kodi.tar.gz
test -f "$archive" || curl -fL --retry 3 https://codeload.github.com/xbmc/xbmc/tar.gz/a3a448d26b8d560a65655dab2cd122994dc4e146 -o "$archive"
echo "23a28ac78a9736031c51a60d17b1040a22429d66f1f81f79e9710f827b0606d3  $archive" | shasum -a 256 -c -
if ! test -d vendor/kodi; then
 mkdir -p vendor/kodi
 tar -xzf "$archive" --strip-components=1 -C vendor/kodi
fi
cp kodi/FnBridge.* vendor/kodi/xbmc/application/
if ! grep -q 'FN::Pump' vendor/kodi/xbmc/application/Application.cpp; then
 patch -d vendor/kodi -p1 < kodi/application.patch
fi
cp kodi/Home.xml vendor/kodi/addons/skin.estuary/xml/Home.xml
if ! grep -q FN_DISABLE_VAAPI vendor/kodi/xbmc/windowing/wayland/WinSystemWaylandEGLContextGLES.cpp; then
 patch -d vendor/kodi -p1 < kodi/wayland.patch
fi
if ! grep -q FN_PLAYER_SOCKET vendor/kodi/xbmc/network/NetworkServices.cpp; then
 patch -d vendor/kodi -p1 < kodi/network.patch
fi
if ! grep -q FnPlay vendor/kodi/xbmc/interfaces/builtins/PlayerBuiltins.cpp; then
 patch -d vendor/kodi -p1 < kodi/media.patch
fi
if ! grep -q FN_PLAYER_SOCKET vendor/kodi/xbmc/interfaces/json-rpc/InputOperations.cpp; then
 patch -d vendor/kodi -p1 < kodi/keyboard.patch
fi
if ! grep -q 'HasExtension(fileName, ".ttc")' vendor/kodi/xbmc/guilib/GUIFontManager.cpp; then
 patch -d vendor/kodi -p1 < kodi/fonts.patch
fi

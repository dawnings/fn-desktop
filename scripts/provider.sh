#!/bin/bash
set -euo pipefail
target=$1
source "scripts/targets/$target/target.env"
out="$PWD/dist/$target"
service=live
pkg=$(mktemp -d "$out/$service.XXXXXX")
mkdir -p "$pkg/app" "$pkg/config" "$pkg/wizard" "$pkg/cmd"
cp fnos/cmd/* "$pkg/cmd/"
cp providers/main "$pkg/cmd/main"
cp "$out/$service" "$pkg/app/provider"
if [[ $target = x86_64/generic ]];then cp "$out/live-ui" "$pkg/app/surface";fi
name="fn-desktop-$service"
title="肥牛直播"
desc="肥牛桌面的直播扩展，支持导入 M3U 频道列表和换台。"
icon=live
version=$(sed -n 's/^version=//p' fnos/manifest)
cat >"$pkg/manifest" <<MANIFEST
appname=$name
version=$version
display_name=$title
desktop_uidir=ui
desc=$desc
platform=$platform
source=thirdparty
maintainer=fn-desktop community
ctl_stop=true
checkport=false
install_dep_apps=fn-desktop
MANIFEST
printf '{"defaults":{"run-as":"package"},"username":"%s","groupname":"%s"}\n' "$name" "$name" >"$pkg/config/privilege"
echo '{}' >"$pkg/config/resource"
mkdir -p "$pkg/app/ui/images"
cp providers/live/config "$pkg/app/ui/config"
for size in 64 256; do
  file=ICON.PNG
  if [[ $size == 256 ]]; then file=ICON_256.PNG; fi
  sips -z "$size" "$size" "kodi/ui/$icon.png" --out "$pkg/$file" >/dev/null
  cp "$pkg/$file" "$pkg/app/ui/images/icon_$size.png"
done
(cd "$pkg";if [[ ${2:-debug} == signed ]];then fnpack build;else fnpack build --nosign;fi
mv ./*.fpk "$out/$name-$platform-$version.fpk")
echo "$pkg" >"$out/$service-stage.txt"

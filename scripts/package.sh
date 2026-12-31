#!/bin/bash
set -euo pipefail
cd "$(dirname "$0")/.."
target=${1:?target}
case "$target" in x86_64/generic|arm64/rk3576);; *) exit 2;; esac
source "scripts/targets/$target/target.env"
out="$PWD/dist/$target"
if [[ "$target" = x86_64/generic ]]; then bash scripts/compositor.sh; bash scripts/shell-build.sh; fi
scripts/controller.sh "$target"
scripts/provider.sh "$@"
if [[ "$target" = x86_64/generic ]];then scripts/opener.sh "${2:-debug}";fi
pkg=$(mktemp -d "$out/fpk.XXXXXX")
cp -R fnos/. "$pkg/"
sed "s/^platform=.*/platform=$platform/" fnos/manifest > "$pkg/manifest"
cp "$out/controller" "$pkg/app/"
if [[ "$target" = x86_64/generic ]]; then
 cp "$out/fn-shell" "$out/fn-compositor" compositor/LICENSE-Smithay "$pkg/app/"
 mkdir -p "$pkg/app/wallpapers"
 cp kodi/ui/dusk.png "$pkg/app/wallpapers/"
 for name in coast-blue-hour dunes-sunset forest-morning texture-charcoal; do
  src="recovery-016/staged/images/wallpapers/$name.png"
  if [[ -r $src ]]; then cp "$src" "$pkg/app/wallpapers/";else cp kodi/ui/dusk.png "$pkg/app/wallpapers/$name.png"; fi
 done
fi
mkdir -p "$pkg/app/lib" "$pkg/app/share"
cp -R "$out/usr/lib/$triplet/kodi" "$pkg/app/lib/"
cp -R "$out/usr/share/kodi" "$pkg/app/share/"
cp kodi/Home.xml "$pkg/app/share/kodi/addons/skin.estuary/xml/Home.xml"
cp -R kodi/ui "$pkg/app/share/kodi/addons/skin.estuary/fnui"
# Disable the public add-on repository and first-run network updates.
mkdir -p "$pkg/app/lib/kodi/addons"
mv "$pkg/app/share/kodi/addons/repository.xbmc.org" "$out/repository-$(basename "$pkg")"
sed '/>repository.xbmc.org</d' "$out/usr/share/kodi/system/addon-manifest.xml" >"$pkg/app/share/kodi/system/addon-manifest.xml"
cp -R vendor/kodi/LICENSES vendor/kodi/LICENSE.md "$pkg/app/"
if [[ "${disable_vaapi:-0}" = 1 ]]; then touch "$pkg/app/disable-vaapi"; fi
cd "$pkg"
if [[ "${2:-debug}" == signed ]]; then fnpack build; else fnpack build --nosign; fi
version=$(sed -n 's/^version=//p' manifest)
mv ./*.fpk "$out/fn-desktop-${platform}-$version.fpk"
echo "$pkg" >"$out/stage.txt"

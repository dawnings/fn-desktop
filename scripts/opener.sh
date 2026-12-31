#!/bin/bash
set -euo pipefail
out="$PWD/dist/x86_64/generic"
stage=$(mktemp -d "$out/open.XXXXXX")
cp -R opener/. "$stage/"
cp "$out/opener" "$stage/app/"
mv "$stage/web" "$stage/app/web"
cp -R vendor/display-control-community-0.1.6/app/ui/vendor/trimjs-web-app-0.4.2 "$stage/app/web/trim"
(cd "$stage";if [[ ${1:-debug} == signed ]];then fnpack build;else fnpack build --nosign;fi
mv ./*.fpk "$out/fn-desktop-open-x86-0.6.0-1.fpk")
echo "$stage" >"$out/open-stage.txt"

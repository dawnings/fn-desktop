#!/bin/bash
set -euo pipefail
mkdir -p test-client
cd test-client
src=/usr/share/wayland-protocols
for proto in xdg text; do
 if [[ $proto == xdg ]];then xml=$src/stable/xdg-shell/xdg-shell.xml;else xml=$src/unstable/text-input/text-input-unstable-v3.xml;fi
 wayland-scanner client-header "$xml" "$proto.h"
 wayland-scanner private-code "$xml" "$proto.c"
done
cc -I. /tmp/input-client.c xdg.c text.c -lwayland-client -o client

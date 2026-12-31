#!/bin/bash
set -eu
[[ $2 == test.local ]] || exit 8
case $1 in
pair) [[ $3 == --pin && $4 =~ ^[0-9]{4}$ ]];sleep 2;;
list) printf 'Desktop\nDisconnect\nCrash\nTimeout\n';;
stream) case $3 in
 Desktop) exec /tmp/fn-test-client raw;;
 Disconnect) exec timeout 2 /tmp/fn-test-client raw;;
 Crash) kill -KILL $$;;
 Timeout) exec sleep 30;;
 *) exit 4;;
 esac;;
*) exit 1;;
esac

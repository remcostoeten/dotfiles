#!/usr/bin/env bash
# usage: run.sh <binary> <probe|measure|attrib|layout> [ENV=VAL ...]
# Starts a debug build of a Tauri app with the WebKit inspector on, runs one rig
# scenario inside the real window and stops the app again.
set -u
HERE="$(cd "$(dirname "$0")" && pwd)"
RIG="$HERE/../rig"
binary=${1:?path to the app binary}
scenario=${2:-probe}
shift 2 || shift $#
port=${INSPECTOR_PORT:-9341}

launch_env=(WEBKIT_INSPECTOR_HTTP_SERVER="127.0.0.1:$port")
if [ "${RIG_REAL_PROFILE:-0}" != "1" ]; then
	home=$(mktemp -d "${TMPDIR:-/tmp}/rig-profile-XXXXXX")
	mkdir -p "$home/config" "$home/data" "$home/cache"
	launch_env+=(XDG_CONFIG_HOME="$home/config" XDG_DATA_HOME="$home/data" XDG_CACHE_HOME="$home/cache")
fi
log=$(mktemp "${TMPDIR:-/tmp}/rig-app-XXXXXX.log")

env -u GDK_BACKEND -u WEBKIT_DISABLE_DMABUF_RENDERER -u WEBKIT_DMABUF_RENDERER_FORCE_SHM \
	"${launch_env[@]}" "$@" "$binary" >"$log" 2>&1 &
pid=$!
sleep "${RIG_BOOT_WAIT:-5}"

case "$scenario" in
attrib) export RIG_ATTRIB=1 ;;
layout) export RIG_LAYOUT=1 ;;
esac
format=$scenario
[ "$scenario" = probe ] && format=measure
bun "$HERE/drive.mjs" "$port" "${RIG_SCENARIO:-$RIG/scenarios/$scenario.js}" | python3 "$RIG/report.py" "$format"

kill "$pid" 2>/dev/null
sleep 1
kill -9 "$pid" 2>/dev/null
grep -iE "renderer|protocol error|GBM|panicked" "$log" | head -6
echo "app log: $log"

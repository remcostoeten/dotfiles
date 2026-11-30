#!/usr/bin/env bash
set -u
HERE="$(cd "$(dirname "$0")" && pwd)"
WIDTH=${RIG_W:-2560}
HEIGHT=${RIG_H:-1440}
INSPECTOR_PORT=${INSPECTOR_PORT:-9333}
BLOCKED_PORTS=" 1 7 9 11 13 15 17 19 20 21 22 23 25 37 42 43 53 69 77 79 87 95 101 102 103 104 109 110 111 113 115 117 119 123 135 137 139 143 161 179 389 427 465 512 513 514 515 526 530 531 532 540 548 554 556 563 587 601 636 989 990 993 995 1719 1720 1723 2049 3659 4045 4190 5060 5061 6000 6566 6665 6666 6667 6668 6669 6679 6697 10080 "

usage() {
	sed -n '/^## Commands/,/^## Reading/p' "$HERE/README.md" | sed '$d'
}

renderer_env() {
	case "${RIG_MODE:-software}" in
	software) echo "GDK_BACKEND=x11 WEBKIT_DISABLE_DMABUF_RENDERER=1" ;;
	gpu) echo "GDK_BACKEND=x11 WEBKIT_DMABUF_RENDERER_FORCE_SHM=1" ;;
	wayland) echo "GDK_BACKEND=wayland __NV_DISABLE_EXPLICIT_SYNC=1" ;;
	*)
		echo "RIG_MODE must be software, gpu or wayland" >&2
		exit 2
		;;
	esac
}

check_url() {
	local port
	port=$(printf '%s' "$1" | sed -n 's#^[a-z]*://[^/:]*:\([0-9]*\).*#\1#p')
	if [ -n "$port" ] && [[ "$BLOCKED_PORTS" == *" $port "* ]]; then
		echo "Port $port is on WebKit's restricted list and will not load. Serve on another port." >&2
		exit 2
	fi
}

need_app() {
	export RIG_APP="${RIG_APP:-$PWD/rig.app.js}"
	if [ ! -f "$RIG_APP" ]; then
		echo "No app config at $RIG_APP. Copy assets/rig.app.template.js and set RIG_APP." >&2
		exit 2
	fi
}

run_scenario() {
	local url=$1 scenario=$2
	check_url "$url"
	# shellcheck disable=SC2046
	env $(renderer_env) python3 "$HERE/run_scenario.py" "$url" "$WIDTH" "$HEIGHT" \
		"${RIG_SCENARIO:-$HERE/scenarios/$scenario.js}" 2>&1
}

command=${1:-help}
shift || true

case "$command" in
doctor)
	python3 -c "import gi; gi.require_version('Gtk','3.0'); gi.require_version('WebKit2','4.1'); from gi.repository import WebKit2; print('WebKitGTK', WebKit2.get_major_version(), WebKit2.get_minor_version(), WebKit2.get_micro_version())" ||
		echo "Missing PyGObject or the WebKit2 4.1 typelib (Arch: python-gobject webkit2gtk-4.1, Debian: python3-gi gir1.2-webkit2-4.1)"
	command -v bun >/dev/null && echo "bun $(bun --version)" || echo "Missing bun (needed for timeline and the real-binary driver)"
	echo "session ${XDG_SESSION_TYPE:-unknown}, WAYLAND_DISPLAY=${WAYLAND_DISPLAY:-} DISPLAY=${DISPLAY:-}"
	for modes in /sys/class/drm/*/modes; do
		first=$(head -1 "$modes" 2>/dev/null)
		[ -n "$first" ] && echo "$(basename "$(dirname "$modes")"): $first"
	done
	lsmod 2>/dev/null | grep -q '^nvidia' && echo "NVIDIA driver loaded: WebKitGTK frame pacing is capped at 60 Hz"
	;;
serve)
	exec python3 "$HERE/serve.py" "$1" "$2"
	;;
probe)
	run_scenario "$1" probe | python3 "$HERE/report.py" measure
	;;
matrix)
	for mode in software gpu wayland; do
		echo "== $mode"
		RIG_MODE=$mode run_scenario "$1" probe | python3 "$HERE/report.py" measure
	done
	;;
measure)
	need_app
	RIG_ONLY="${2:-}" run_scenario "$1" measure | python3 "$HERE/report.py" measure
	;;
attrib)
	need_app
	RIG_ATTRIB=1 RIG_ONLY="${2:-}" run_scenario "$1" attrib | python3 "$HERE/report.py" attrib
	;;
layout)
	need_app
	RIG_LAYOUT=1 RIG_ONLY="${2:-}" run_scenario "$1" layout | python3 "$HERE/report.py" layout
	;;
wheel)
	need_app
	check_url "$1"
	# shellcheck disable=SC2046
	env $(renderer_env) RIG_SCROLL="${2:-}" python3 "$HERE/wheel.py" "$1" "$WIDTH" "$HEIGHT" 2>&1 |
		python3 "$HERE/report.py" plain
	;;
timeline)
	need_app
	check_url "$1"
	# shellcheck disable=SC2046
	env $(renderer_env) RIG_ONLY=150000 WEBKIT_INSPECTOR_HTTP_SERVER="127.0.0.1:$INSPECTOR_PORT" \
		python3 "$HERE/run_scenario.py" "$1" "$WIDTH" "$HEIGHT" "$HERE/scenarios/hold.js" \
		>/dev/null 2>&1 &
	holder=$!
	for _ in $(seq 1 60); do
		curl -s -m 1 "http://127.0.0.1:$INSPECTOR_PORT/" | grep -q "socket/1/1/WebPage" && break
		sleep 0.3
	done
	sleep 5
	INSPECTOR_PORT=$INSPECTOR_PORT bun "$HERE/timeline.mjs" "${2:-idle}"
	kill "$holder" 2>/dev/null
	wait "$holder" 2>/dev/null
	;;
*)
	usage
	;;
esac

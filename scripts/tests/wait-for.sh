#!/usr/bin/env bash
set -euo pipefail

repo_root="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/../.." && pwd)"
wait_for="$repo_root/bin/wait-for"

tmp_dir="$(mktemp -d)"
trap 'kill $(jobs -p) 2>/dev/null || true; rm -rf "$tmp_dir"' EXIT

expect() {
    local want="$1" name="$2" got=0
    shift 2
    "$wait_for" "$@" >"$tmp_dir/out" 2>&1 || got=$?
    if [ "$got" -ne "$want" ]; then
        printf 'FAIL %s: exit %s, wanted %s\n' "$name" "$got" "$want"
        cat "$tmp_dir/out"
        exit 1
    fi
    printf 'ok   %s\n' "$name"
}

log="$tmp_dir/server.log"

printf 'booting\nready on 3000\n' >"$log"
expect 0 "log match" log "$log" 'ready on [0-9]+' --timeout 5

printf 'Error: port is already allocated\n' >"$log"
expect 1 "fail pattern wins before the timeout" log "$log" ready --fail 'already allocated' --timeout 30
grep -q 'already allocated' "$tmp_dir/out"

sleep 0.1 &
dead=$!
wait "$dead"
expect 1 "dead process fails fast" port 1 --pid "$dead" --timeout 30

expect 124 "timeout" log "$log" never --timeout 1

sleep 1 &
expect 0 "waits for a process to exit" pid "$!" --timeout 10

expect 2 "unknown mode" nonsense target
expect 2 "bad log regex" log "$log" 'ready(' --timeout 30
expect 2 "bad --fail regex" log "$log" ready --fail 'a[' --timeout 30

#!/usr/bin/env bash
set -euo pipefail

repo_root="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/../.." && pwd)"
pipeline="$repo_root/bin/pipeline"

tmp_dir="$(mktemp -d)"
trap 'rm -rf "$tmp_dir"' EXIT

git -C "$tmp_dir" init -q
git -C "$tmp_dir" remote add origin https://bitbucket.org/team/app.git
git -C "$tmp_dir" -c user.name=test -c user.email=test@example.com -c commit.gpgsign=false commit -q --allow-empty -m test
git -C "$tmp_dir" update-ref refs/remotes/origin/feature HEAD
pushed="$(git -C "$tmp_dir" rev-parse HEAD)"
mkdir "$tmp_dir/fake"
cat >"$tmp_dir/fake/curl" <<'FAKE'
#!/usr/bin/env bash
count=$(($(cat "$PIPELINE_FIXTURE.count" 2>/dev/null || echo 0) + 1))
echo "$count" >"$PIPELINE_FIXTURE.count"
[ "$count" -gt "${PIPELINE_FAILURES:-0}" ] || exit 7
cat "$PIPELINE_FIXTURE"
FAKE
chmod +x "$tmp_dir/fake/curl"

expect() {
    local want="$1" name="$2" state="$3" commit="${4:-$pushed}" failures="${5:-0}" got=0
    rm -f "$tmp_dir/fixture.json.count"
    printf '{"values":[{"build_number":7,"target":{"ref_name":"feature","commit":{"hash":"%s"}},"state":%s}]}' \
        "$commit" "$state" >"$tmp_dir/fixture.json"
    (cd "$tmp_dir" && PATH="$tmp_dir/fake:$PATH" PIPELINE_FIXTURE="$tmp_dir/fixture.json" PIPELINE_FAILURES="$failures" \
        XDG_CONFIG_HOME="$tmp_dir" BITBUCKET_ACCESS_TOKEN=test PIPELINE_WAIT_TIMEOUT=8 PIPELINE_WAIT_INTERVAL=1 \
        PIPELINE_WAIT_GRACE=2 "$pipeline" --wait feature) >"$tmp_dir/out" 2>&1 || got=$?
    if [ "$got" -ne "$want" ]; then
        printf 'FAIL %s: exit %s, wanted %s\n' "$name" "$got" "$want"
        cat "$tmp_dir/out"
        exit 1
    fi
    printf 'ok   %s\n' "$name"
}

success='{"name":"COMPLETED","result":{"name":"SUCCESSFUL"}}'

expect 0 "success" "$success"
expect 1 "failure" '{"name":"COMPLETED","result":{"name":"FAILED"}}'
expect 3 "paused at a manual step" '{"name":"IN_PROGRESS","stage":{"name":"PAUSED"}}'
expect 124 "still running" '{"name":"IN_PROGRESS","stage":{"name":"RUNNING"}}'
expect 1 "a previous commit's success is ignored" "$success" 0000000000000000000000000000000000000000
grep -q 'No pipeline' "$tmp_dir/out"
expect 0 "retries failed requests" "$success" "$pushed" 3
expect 1 "gives up after repeated failures" "$success" "$pushed" 99
grep -q 'failed 5 times' "$tmp_dir/out"

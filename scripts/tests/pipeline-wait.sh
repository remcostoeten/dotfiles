#!/usr/bin/env bash
set -euo pipefail

repo_root="$(cd -- "$(dirname -- "${BASH_SOURCE[0]}")/../.." && pwd)"
pipeline="$repo_root/bin/pipeline"

tmp_dir="$(mktemp -d)"
trap 'rm -rf "$tmp_dir"' EXIT

git -C "$tmp_dir" init -q
git -C "$tmp_dir" remote add origin https://bitbucket.org/team/app.git
mkdir "$tmp_dir/fake"
cat >"$tmp_dir/fake/curl" <<'FAKE'
#!/usr/bin/env bash
cat "$PIPELINE_FIXTURE"
FAKE
chmod +x "$tmp_dir/fake/curl"

expect() {
    local want="$1" state="$2" branch="$3" got=0
    printf '{"values":[{"build_number":7,"target":{"ref_name":"feature"},"state":%s}]}' "$state" >"$tmp_dir/fixture.json"
    (cd "$tmp_dir" && PATH="$tmp_dir/fake:$PATH" PIPELINE_FIXTURE="$tmp_dir/fixture.json" \
        XDG_CONFIG_HOME="$tmp_dir" BITBUCKET_ACCESS_TOKEN=test PIPELINE_WAIT_TIMEOUT=1 PIPELINE_WAIT_INTERVAL=1 \
        "$pipeline" --wait "$branch") >"$tmp_dir/out" 2>&1 || got=$?
    if [ "$got" -ne "$want" ]; then
        printf 'FAIL %s: exit %s, wanted %s\n' "$state" "$got" "$want"
        cat "$tmp_dir/out"
        exit 1
    fi
    printf 'ok   exit %s for %s\n' "$want" "$state"
}

expect 0 '{"name":"COMPLETED","result":{"name":"SUCCESSFUL"}}' feature
expect 1 '{"name":"COMPLETED","result":{"name":"FAILED"}}' feature
expect 1 '{"name":"IN_PROGRESS","stage":{"name":"PAUSED"}}' feature
expect 124 '{"name":"IN_PROGRESS","stage":{"name":"RUNNING"}}' feature

#!/usr/bin/env bash
# Stop and SubagentStop hook, layer 2 of ADR 0047 (local gates). When the branch changed a Rust path, or any file inside a package folder (a data file a test reads counts), against the merge base with origin/main, it runs `cargo clippy --workspace --all-targets --locked -- -D warnings` and `cargo test --workspace --locked`, and sends the agent back to work when either fails. Every crate's tests run, so a crate that depends on a changed crate is tested too.
# Inert until the Cargo workspace exists (M1): with no root Cargo.toml it does nothing.
# Claude Code ignores "onFailure" on Stop and SubagentStop, and a hook it kills at its timeout lets the agent stop. So this script fails closed by itself: when it cannot read its input, the repository, or the changed paths, it blocks the stop, with a `decision: "block"` result on stdout and exit 2; and it stops its own checks at a deadline below the timeout in .claude/settings.json and blocks the stop then too.
# Loop guard: when the agent already continues because of a stop hook (`stop_hook_active`), a failure is reported as a message and the agent may stop, so the hook never blocks without end.

input=$(cat)
export LC_ALL=C

# The deadline in seconds for all checks together. It stays below the hook timeout in .claude/settings.json; the argument lets the tests try a short one.
deadline=${1:-1500}

# Read without jq, so the loop guard holds even when jq is missing.
active=false
case "$input" in
  *'"stop_hook_active":true'* | *'"stop_hook_active": true'*) active=true ;;
esac

# fail_closed <reason>: blocks the stop, or, when the agent already continues because of a stop hook, lets it stop and shows the reason.
fail_closed() {
  if [ "$active" = true ]; then
    if command -v jq >/dev/null 2>&1; then
      jq -n --arg m "Stop checks could not run: $1" '{systemMessage: $m}'
    else
      printf '%s\n' '{"systemMessage": "Stop checks could not run: the stop hook needs jq."}'
    fi
    exit 0
  fi
  if command -v jq >/dev/null 2>&1; then
    jq -n --arg r "Stop checks could not run: $1" '{decision: "block", reason: $r}'
  else
    printf '%s\n' '{"decision": "block", "reason": "Stop checks could not run: the stop hook needs jq. Install jq."}'
  fi
  echo "Stop blocked: $1" >&2
  exit 2
}

command -v jq >/dev/null 2>&1 || fail_closed "the stop hook needs jq to read its input. Install jq."
a=$(printf '%s' "$input" | jq -r 'if .stop_hook_active == true then "true" else "false" end' 2>/dev/null) || fail_closed "the stop hook cannot read its input as the JSON Claude Code sends."
active=$a
case "$deadline" in
  '' | *[!0-9]*) fail_closed "the deadline \`$deadline\` is not a whole number of seconds." ;;
esac
cwd=$(printf '%s' "$input" | jq -r '.cwd // empty') || fail_closed "the stop hook cannot read its input as the JSON Claude Code sends."

# The session's directory, or, when the agent left the repository, the project directory Claude Code started in.
root=
for d in "$cwd" "$CLAUDE_PROJECT_DIR"; do
  [ -n "$d" ] || continue
  root=$(git -C "$d" rev-parse --show-toplevel 2>/dev/null) && break
  root=
done
[ -n "$root" ] || fail_closed "neither the session directory nor the project directory is in a git repository, so the changed paths are unknown."
[ -f "$root/Cargo.toml" ] || exit 0
cd "$root" || fail_closed "the stop hook cannot enter $root."
rootp=$(pwd -P) || fail_closed "the stop hook cannot resolve $root."

base=$(git merge-base HEAD origin/main 2>/dev/null) || fail_closed "$root has no merge base with origin/main, so the changed paths are unknown. Run \`git fetch origin\`, then stop again."
# --no-renames lists both paths of a move, so a file moved out of a package still counts for that package.
# --ignore-submodules=none lists a changed gitlink that .gitmodules would otherwise hide.
changed=$(git -c core.quotePath=false diff --no-renames --ignore-submodules=none --name-only "$base" --) || fail_closed "\`git diff\` failed in $root."
untracked=$(git -c core.quotePath=false ls-files --others --exclude-standard) || fail_closed "\`git ls-files\` failed in $root."

tmp=$(mktemp -d) || fail_closed "the stop hook cannot create a temporary folder."
trap 'rm -rf "$tmp"' EXIT
start=$SECONDS

# bounded <command...>: runs the command in a process group of its own, with its output in $tmp/out and $tmp/err, and stops it when the deadline passes. Sets rc, 124 when the deadline passed. The whole group is killed at the end, so no test process outlives the hook.
bounded() {
  left=$((deadline - (SECONDS - start)))
  if [ "$left" -le 0 ]; then
    rc=124
    return
  fi
  set -m
  "$@" >"$tmp/out" 2>"$tmp/err" &
  pid=$!
  set +m
  (
    trap 'kill "$sp" 2>/dev/null; exit 0' TERM
    sleep "$left" &
    sp=$!
    wait "$sp"
    kill -TERM -- "-$pid" 2>/dev/null
  ) &
  wd=$!
  wait "$pid" 2>/dev/null
  rc=$?
  kill -KILL -- "-$pid" 2>/dev/null
  kill -TERM "$wd" 2>/dev/null
  wait "$wd" 2>/dev/null
  if [ "$rc" -ne 0 ] && [ $((SECONDS - start)) -ge "$deadline" ]; then rc=124; fi
}

fail() {
  tail_out=$(cat "$tmp/out" "$tmp/err" | tail -n 30)
  if [ "$active" = true ]; then
    jq -n --arg m "Stop checks still fail after one retry: \`$1\` failed in $root." '{systemMessage: $m}'
  else
    jq -n --arg r "\`$1\` failed in $root. Fix it, run it again until it passes, then stop. Last lines of its output:
$tail_out
A reviewer agent never changes the branch; it reports this failure as a finding instead (ADR 0047)." '{decision: "block", reason: $r}'
  fi
  exit 0
}

late() {
  if [ "$active" = true ]; then
    jq -n --arg m "Stop checks did not finish within $deadline seconds: \`$1\` was stopped in $root." '{systemMessage: $m}'
  else
    jq -n --arg r "\`$1\` did not finish within $deadline seconds in $root, so the stop checks did not pass. Run it yourself until it passes, then stop." '{decision: "block", reason: $r}'
  fi
  exit 0
}

# run_check <command...>: runs one check within the deadline and blocks the stop when it fails or runs late.
run_check() {
  bounded "$@"
  [ "$rc" -ne 124 ] || late "$*"
  [ "$rc" -eq 0 ] || fail "$*"
}

# A Rust or cargo path counts at once. Any other changed file counts when it lies inside a package folder, since a test can read it (include_str!, a fixture); a path git had to quote counts, since it cannot be placed.
rust=0
others=()
while IFS= read -r f; do
  case "$f" in
    '') ;;
    \"* | *.rs | Cargo.toml | */Cargo.toml | Cargo.lock | rust-toolchain | rust-toolchain.toml | *clippy.toml | *rustfmt.toml | .cargo/*) rust=1 ;;
    *) others+=("$f") ;;
  esac
done <<EOF
$changed
$untracked
EOF

if [ "$rust" -eq 0 ] && [ "${#others[@]}" -gt 0 ]; then
  run_check cargo metadata --no-deps --format-version 1 --locked
  dirs=$(jq -r '.packages[].manifest_path' "$tmp/out") || fail_closed "the stop hook cannot read the output of \`cargo metadata\`."
  while IFS= read -r manifest; do
    [ -n "$manifest" ] || continue
    d=$(cd "$(dirname "$manifest")" && pwd -P) || fail_closed "the stop hook cannot resolve the folder of $manifest."
    case "$d" in
      "$rootp")
        rust=1
        break
        ;;
      "$rootp"/*) rel=${d#"$rootp"/} ;;
      *) continue ;;
    esac
    for f in "${others[@]}"; do
      case "$f" in "$rel"/*)
        rust=1
        break 2
        ;;
      esac
    done
  done <<EOF
$dirs
EOF
fi
[ "$rust" -eq 1 ] || exit 0

run_check cargo clippy --workspace --all-targets --locked -- -D warnings
run_check cargo test --workspace --locked
exit 0

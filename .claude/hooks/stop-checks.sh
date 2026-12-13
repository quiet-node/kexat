#!/usr/bin/env bash
# Stop and SubagentStop hook, layer 2 of ADR 0047 (local gates). When Rust paths changed against the merge base with origin/main, it runs `cargo clippy --workspace --all-targets --locked -- -D warnings` and `cargo test --locked` scoped to the changed crates, and sends the agent back to work when either fails.
# Inert until the Cargo workspace exists (M1): with no root Cargo.toml it does nothing.
# Claude Code ignores "onFailure" on Stop and SubagentStop, so this script fails closed by itself: when it cannot read its input, the repository, or the changed paths, it exits 2, which keeps the agent working.
# Loop guard: when the agent already continues because of a stop hook (`stop_hook_active`), a failure is reported as a message and the agent may stop, so the hook never blocks without end.

input=$(cat)
export LC_ALL=C
nl=$'\n'

# Read without jq, so the loop guard holds even when jq is missing.
active=false
case "$input" in
  *'"stop_hook_active":true'* | *'"stop_hook_active": true'*) active=true ;;
esac

# fail_closed <reason>: blocks the stop with exit 2, or, when the agent already continues because of a stop hook, lets it stop and shows the reason.
fail_closed() {
  if [ "$active" = true ]; then
    if command -v jq >/dev/null 2>&1; then
      jq -n --arg m "Stop checks could not run: $1" '{systemMessage: $m}'
    else
      printf '%s\n' '{"systemMessage": "Stop checks could not run: the stop hook needs jq."}'
    fi
    exit 0
  fi
  echo "Stop blocked: $1" >&2
  exit 2
}

command -v jq >/dev/null 2>&1 || fail_closed "the stop hook needs jq to read its input. Install jq."
a=$(printf '%s' "$input" | jq -r 'if .stop_hook_active == true then "true" else "false" end' 2>/dev/null) || fail_closed "the stop hook cannot read its input as the JSON Claude Code sends."
active=$a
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
changed=$(git -c core.quotePath=false diff --name-only "$base" --) || fail_closed "\`git diff\` failed in $root."
untracked=$(git -c core.quotePath=false ls-files --others --exclude-standard) || fail_closed "\`git ls-files\` failed in $root."

fail() {
  tail_out=$(printf '%s\n' "$2" | tail -n 30)
  if [ "$active" = true ]; then
    jq -n --arg m "Stop checks still fail after one retry: \`$1\` failed in $root." '{systemMessage: $m}'
  else
    jq -n --arg r "\`$1\` failed in $root. Fix it, run it again until it passes, then stop. Last lines of its output:
$tail_out
A reviewer agent never changes the branch; it reports this failure as a finding instead (ADR 0047)." '{decision: "block", reason: $r}'
  fi
  exit 0
}

# A Rust path inside one package scopes the tests to that package. A workspace-wide file, a path git had to quote, or a Rust file outside every package runs every crate's tests.
rust=0
full=0
files=
while IFS= read -r f; do
  case "$f" in
    '') continue ;;
    \"*)
      rust=1
      full=1
      continue
      ;;
    *.rs | Cargo.toml | */Cargo.toml | Cargo.lock | rust-toolchain | rust-toolchain.toml | *clippy.toml | *rustfmt.toml | .cargo/*) rust=1 ;;
    *) continue ;;
  esac
  case "$f" in
    Cargo.toml | Cargo.lock | rust-toolchain | rust-toolchain.toml | clippy.toml | .clippy.toml | rustfmt.toml | .rustfmt.toml | .cargo/*) full=1 ;;
    *) files=$files$f$nl ;;
  esac
done <<EOF
$changed
$untracked
EOF
[ "$rust" -eq 1 ] || exit 0

if ! out=$(cargo clippy --workspace --all-targets --locked -- -D warnings 2>&1); then
  fail "cargo clippy --workspace --all-targets --locked -- -D warnings" "$out"
fi

selected=
if [ "$full" -eq 0 ]; then
  meta=$(cargo metadata --no-deps --format-version 1 --locked 2>/dev/null) || fail "cargo metadata --no-deps --format-version 1 --locked" "$(cargo metadata --no-deps --format-version 1 --locked 2>&1 >/dev/null)"
  pkgs=$(printf '%s' "$meta" | jq -r '.packages[] | "\(.name)\t\(.manifest_path)"') || fail_closed "the stop hook cannot read the output of \`cargo metadata\`."
  names=()
  rels=()
  n=0
  while IFS="$(printf '\t')" read -r name manifest; do
    [ -n "$name" ] || continue
    d=$(cd "$(dirname "$manifest")" && pwd -P) || fail_closed "the stop hook cannot resolve the folder of $manifest."
    case "$d" in
      "$rootp") rel= ;;
      "$rootp"/*) rel=${d#"$rootp"/} ;;
      *) continue ;;
    esac
    names[n]=$name
    rels[n]=$rel
    n=$((n + 1))
  done <<EOF
$pkgs
EOF
  # Each file belongs to the package whose folder is the longest prefix of its path.
  while IFS= read -r f; do
    [ -n "$f" ] || continue
    best=-1
    pick=
    i=0
    while [ "$i" -lt "$n" ]; do
      r=${rels[i]}
      if [ -z "$r" ]; then
        l=0
      else
        case "$f" in "$r"/*) l=${#r} ;; *) l=-1 ;; esac
      fi
      if [ "$l" -gt "$best" ]; then
        best=$l
        pick=${names[i]}
      fi
      i=$((i + 1))
    done
    if [ -z "$pick" ]; then
      full=1
      break
    fi
    selected=$selected$pick$nl
  done <<EOF
$files
EOF
fi

if [ "$full" -eq 1 ]; then
  set -- --workspace --locked
else
  set -- --locked
  for p in $(printf '%s' "$selected" | sort -u); do
    set -- "$@" -p "$p"
  done
fi
if ! out=$(cargo test "$@" 2>&1); then
  fail "cargo test $*" "$out"
fi
exit 0

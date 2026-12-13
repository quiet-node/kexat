#!/usr/bin/env bash
# Tests for the local agent hooks, layer 2 of ADR 0047. Each case feeds a hook the JSON input Claude Code sends it and checks the exit code and the message. Run: bash .claude/hooks/test-hooks.sh
# Every repository below is a throwaway under a temporary folder; the git configuration is isolated from the machine's, so the result is the same on a developer Mac and in CI.

for tool in jq git cargo; do
  command -v "$tool" >/dev/null 2>&1 || {
    echo "The hook tests need $tool." >&2
    exit 1
  }
done
export LC_ALL=C
export GIT_CONFIG_GLOBAL=/dev/null
export GIT_CONFIG_NOSYSTEM=1
unset CLAUDE_PROJECT_DIR GIT_DIR GIT_WORK_TREE GIT_INDEX_FILE
here=$(cd "$(dirname "$0")" && pwd)
repo=$(cd "$here/../.." && pwd)
settings="$repo/.claude/settings.json"
work=$(mktemp -d)
trap 'rm -rf "$work"' EXIT
work=$(cd "$work" && pwd -P)
hooktmp="$work/hooktmp"
plain="$work/plain"
nojq="$work/nojq"
mkdir -p "$hooktmp" "$plain" "$nojq"
ln -s "$(command -v cat)" "$nojq/cat"
failures=0
passes=0
nl=$'\n'
tab=$'\t'
ed=$(printf '\342\200\224')
en=$(printf '\342\200\223')
robot=$(printf '\360\237\244\226')
runs_before="runs other text before the commit"
cannot_tree="cannot build the tree the commit stores"
cannot_msg="the hook cannot read the message"
expansion="shell expansion"
material="key or token material"

# Throwaway values for the secret scan. Each is built from parts at run time, so this file holds no key material and passes the scan itself. None of them is a real key or token.
alnum=AbCdEfGhIjKlMnOpQrStUvWxYz0123456789
b32=QPZRY9X8GF2TVDW0S3JN54KHCE6MUA7LQPZRY9X8GF2TVDW0S3JN54KHCE6MUA7L
b32_lower=$(printf '%s' "$b32" | tr 'A-Z' 'a-z')
age_prefix="AGE-SECRET-""KEY-1"
age_upper="$age_prefix${b32:0:58}"
age_lower="$(printf '%s' "$age_prefix" | tr 'A-Z' 'a-z')${b32_lower:0:58}"
age_short="$age_prefix${b32:0:57}"
age_pq_prefix="AGE-SECRET-""KEY-PQ-1"
age_pq="$age_pq_prefix${b32:0:58}"
age_pq_lower="$(printf '%s' "$age_pq_prefix" | tr 'A-Z' 'a-z')${b32_lower:0:58}"
hex64=0123456789abcdef0123456789abcdef0123456789abcdef0123456789abcdef
ghp="gh""p_$alnum"
gho="gh""o_$alnum"
gh_fine="github""_pat_$alnum${alnum}_$alnum"
aws="AK""IAABCDEFGHIJ234567"
slack="xo""xb-1234567890-abcdefghij"
stripe="sk""_live_$alnum"
anthropic="sk""-ant-api03-$alnum$alnum"
openai="sk""-proj-$alnum"
google="AI""za${alnum:0:35}"
gitlab="gl""pat-${alnum:0:20}"
npm="np""m_$alnum"
pem_head="-----BEGIN ""OPENSSH PRIVATE KEY-----"
pem_rsa="-----BEGIN ""RSA PRIVATE KEY-----"
pem_pgp="-----BEGIN ""PGP PRIVATE KEY BLOCK-----"
pem_pub="-----BEGIN ""PUBLIC KEY-----"
pem_body="$alnum$alnum"

# Runs a hook with the given JSON on stdin and keeps its exit code, stdout, and stderr. TMPDIR points at an empty folder, so a temporary folder the hook leaves behind shows. With project_dir set, the hook gets it as CLAUDE_PROJECT_DIR.
project_dir=
run() {
  if [ -n "$project_dir" ]; then
    printf '%s' "$2" | TMPDIR="$hooktmp" CLAUDE_PROJECT_DIR="$project_dir" bash "$here/$1" >"$work/out" 2>"$work/err"
  else
    printf '%s' "$2" | TMPDIR="$hooktmp" bash "$here/$1" >"$work/out" 2>"$work/err"
  fi
  code=$?
  out=$(cat "$work/out")
  err=$(cat "$work/err")
}

# Runs a hook with a PATH that holds only cat, so jq cannot be found.
run_nojq() {
  printf '%s' "$2" | TMPDIR="$hooktmp" PATH="$nojq" /bin/bash "$here/$1" >"$work/out" 2>"$work/err"
  code=$?
  out=$(cat "$work/out")
  err=$(cat "$work/err")
}

# pre <command> [cwd]: the PreToolUse input for a Bash command, run in $dirty unless another cwd is given.
pre() {
  jq -cn --arg c "$1" --arg d "${2:-$dirty}" '{session_id: "test", transcript_path: "/dev/null", cwd: $d, permission_mode: "default", hook_event_name: "PreToolUse", tool_name: "Bash", tool_input: {command: $c, description: "test"}, tool_use_id: "toolu_test"}'
}

# stop <stop_hook_active> [cwd]
stop() {
  jq -cn --argjson a "$1" --arg d "${2:-$ws}" '{session_id: "test", transcript_path: "/dev/null", cwd: $d, permission_mode: "default", hook_event_name: "Stop", stop_hook_active: $a, last_assistant_message: "done", background_tasks: [], session_crons: []}'
}

subagent_stop() {
  jq -cn --arg d "${1:-$ws}" '{session_id: "test", transcript_path: "/dev/null", cwd: $d, permission_mode: "default", hook_event_name: "SubagentStop", stop_hook_active: false, agent_id: "def456", agent_type: "", agent_transcript_path: "/dev/null", last_assistant_message: "done"}'
}

result() {
  if [ "$1" -eq 1 ]; then
    passes=$((passes + 1))
    echo "pass  $2 (exit $code)"
  else
    echo "FAIL  $2 (exit $code, expected $3)"
    echo "      stdout: $out"
    echo "      stderr: $err"
    failures=$((failures + 1))
  fi
}

# check <name> <expected exit code> <stream> <text the stream must contain, or "" for an empty stream>
check() {
  if [ "$3" = "stdout" ]; then stream=$out; else stream=$err; fi
  if [ "$code" -ne "$2" ]; then
    ok=0
  elif [ -z "$4" ]; then
    [ -z "$stream" ] && ok=1 || ok=0
  else
    case "$stream" in *"$4"*) ok=1 ;; *) ok=0 ;; esac
  fi
  result "$ok" "$1" "$2 with $3 ${4:+containing \"$4\"}"
}

# absent <name> <text>: neither stream of the last run contains the text. Used to prove a blocked secret is never echoed.
absent() {
  case "$out$err" in *"$2"*) ok=0 ;; *) ok=1 ;; esac
  result "$ok" "$1" "no output containing the value"
}

# expect_ok <name> <command...>: the command succeeds.
expect_ok() {
  name=$1
  shift
  out=
  err=$("$@" 2>&1 >/dev/null)
  code=$?
  [ "$code" -eq 0 ] && ok=1 || ok=0
  result "$ok" "$name" "exit 0"
}

check_tmp_empty() {
  [ -z "$(ls -A "$hooktmp")" ] && code=0 || code=1
  out=
  err=$(ls -A "$hooktmp")
  check "$1" 0 stderr ""
}

git_init() {
  git init --quiet -b main .
  git config user.name test
  git config user.email test@example.invalid
  git config commit.gpgsign true
}

base_commit() {
  git add -A
  git -c commit.gpgsign=false commit --quiet -m base
  git update-ref refs/remotes/origin/main HEAD
}

# make_docs <dir>: a repository with no Cargo.toml, as Kexat is before M1.
make_docs() {
  rm -rf "$1"
  mkdir -p "$1/docs"
  cd "$1" || exit 1
  git_init
  printf '# Notes\n' >README.md
  printf 'Plain text.\n' >docs/a.md
  base_commit
}

# make_crate <dir>: one package at the root, with modules a and b.
make_crate() {
  rm -rf "$1"
  mkdir -p "$1/src"
  cd "$1" || exit 1
  git_init
  printf '[package]\nname = "hooktest"\nversion = "0.0.0"\nedition = "2021"\n' >Cargo.toml
  printf '/target\n' >.gitignore
  printf 'pub mod a;\npub mod b;\n' >src/lib.rs
  printf 'pub fn one() -> u8 {\n    1\n}\n\n#[cfg(test)]\nmod tests {\n    #[test]\n    fn one_is_one() {\n        assert_eq!(super::one(), 1);\n    }\n}\n' >src/a.rs
  printf 'pub fn one() -> u8 {\n    1\n}\n' >src/b.rs
  cargo generate-lockfile --quiet --offline 2>/dev/null || cargo generate-lockfile --quiet
  base_commit
}

# make_ws <b-passes|b-fails>: a workspace with crates hook-a and hook-b. The test of hook-b fails with b-fails.
make_ws() {
  rm -rf "$ws"
  mkdir -p "$ws/crates/a/src" "$ws/crates/b/src"
  cd "$ws" || exit 1
  git_init
  printf '[workspace]\nmembers = ["crates/a", "crates/b"]\nresolver = "2"\n' >Cargo.toml
  printf '/target\n' >.gitignore
  for c in a b; do
    printf '[package]\nname = "hook-%s"\nversion = "0.0.0"\nedition = "2021"\n' "$c" >"crates/$c/Cargo.toml"
  done
  if [ "$1" = "b-fails" ]; then expected=2; else expected=1; fi
  printf 'pub fn one() -> u8 {\n    1\n}\n\n#[cfg(test)]\nmod tests {\n    #[test]\n    fn one_is_one() {\n        assert_eq!(super::one(), 1);\n    }\n}\n' >crates/a/src/lib.rs
  printf 'pub fn one() -> u8 {\n    1\n}\n\n#[cfg(test)]\nmod tests {\n    #[test]\n    fn one_is_one() {\n        assert_eq!(super::one(), %s);\n    }\n}\n' "$expected" >crates/b/src/lib.rs
  cargo generate-lockfile --quiet --offline 2>/dev/null || cargo generate-lockfile --quiet
  base_commit
}

clean="$work/clean"
dirty="$work/dirty"
s="$work/scan"
crate="$work/crate"
ws="$work/ws"

echo "Settings (.claude/settings.json)"
expect_ok "settings.json is valid JSON" jq -e . "$settings"
expect_ok "only documented top-level keys" jq -e 'keys - ["$schema", "permissions", "hooks"] == []' "$settings"
expect_ok "only documented keys in each hook group and handler" jq -e '[.hooks[][] | (keys - ["matcher", "hooks"]), (.hooks[] | keys - ["type", "command", "args", "onFailure", "timeout"])] | all(. == [])' "$settings"
expect_ok "PreToolUse on Bash runs commit-checks.sh in exec form with onFailure block" jq -e '[.hooks.PreToolUse[] | select(.matcher == "Bash") | .hooks[] | select(.type == "command" and .command == "bash" and .args == ["${CLAUDE_PROJECT_DIR}/.claude/hooks/commit-checks.sh"] and .onFailure == "block")] | length == 1' "$settings"
expect_ok "Stop runs stop-checks.sh" jq -e '[.hooks.Stop[] | .hooks[] | select(.type == "command" and .command == "bash" and .args == ["${CLAUDE_PROJECT_DIR}/.claude/hooks/stop-checks.sh"])] | length == 1' "$settings"
expect_ok "SubagentStop runs stop-checks.sh with no matcher, so every agent type matches" jq -e '[.hooks.SubagentStop[] | select(has("matcher") | not) | .hooks[] | select(.type == "command" and .command == "bash" and .args == ["${CLAUDE_PROJECT_DIR}/.claude/hooks/stop-checks.sh"])] | length == 1' "$settings"
for f in $(jq -r '.hooks[][].hooks[].args[]' "$settings" | sed 's|^\${CLAUDE_PROJECT_DIR}/||'); do
  expect_ok "the hook script $f exists" test -f "$repo/$f"
done
for rule in 'Bash(git push *main)' 'Bash(git push *main *)' 'Bash(git -C * push *main)' 'Bash(git -C * push *main *)' 'Bash(git push *--all*)' 'Bash(git push *--mirror*)'; do
  expect_ok "permissions.deny holds $rule" jq -e --arg r "$rule" '.permissions.deny | index($r) != null' "$settings"
done
for f in commit-checks.sh stop-checks.sh test-hooks.sh; do
  expect_ok "$f parses under bash -n" bash -n "$here/$f"
done

echo
echo "Commit hook (commit-checks.sh): where the commit runs"
make_docs "$clean"
make_docs "$dirty"
printf 'A dash %s here.\n' "$ed" >docs/dash.md
git add docs/dash.md
run commit-checks.sh "$(pre 'git commit -s -m "Add a"' "$clean")"
check "clean repo: git commit -s passes" 0 stderr ""
run commit-checks.sh "$(pre 'git commit -s -m "Add a"')"
check "repo with a staged em dash: git commit is blocked" 2 stderr "em dash"
check "same state: the reason names the file" 2 stderr "docs/dash.md"
for c in 'ls -la' 'git status && git log --oneline -3' 'echo commit' 'git log --oneline | grep commit' 'git status; echo commit'; do
  run commit-checks.sh "$(pre "$c")"
  check "repo with a staged em dash: $c is not a commit" 0 stderr ""
done
run commit-checks.sh "$(pre 'git -C . commit -s -m x')"
check "git -C . commit is checked" 2 stderr "em dash"
run commit-checks.sh "$(pre 'git --no-pager commit -s -m x')"
check "git --no-pager commit is checked" 2 stderr "em dash"
run commit-checks.sh "$(pre "git \\${nl}  commit -s -m x")"
check "git, backslash-newline, commit is checked" 2 stderr "em dash"
run commit-checks.sh "$(pre "git com\\${nl}mit -s -m x")"
check "git com, backslash-newline, mit is joined into a commit and checked" 2 stderr "em dash"
run commit-checks.sh "$(pre "gi\\${nl}t commit -s -m x")"
check "gi, backslash-newline, t commit is joined into a commit and checked" 2 stderr "em dash"
odd="$work/odd\\${nl}dir"
cp -R "$clean" "$odd"
run commit-checks.sh "$(pre "cd '$odd' && git commit -s -m x")"
check "a backslash-newline inside single quotes stays in the directory name" 0 stderr ""
run commit-checks.sh "$(pre "git 'commit' -s -m x")"
check "git 'commit' is blocked as a commit it cannot place" 2 stderr "only inside a quoted string"
run commit-checks.sh "$(pre 'git "commit" -s -m x')"
check "git \"commit\" is blocked as a commit it cannot place" 2 stderr "only inside a quoted string"
run commit-checks.sh "$(pre "git \"com\\${nl}mit\" -s -m x")"
check "git \"com, backslash-newline, mit\" is blocked" 2 stderr "only inside a quoted string"
run commit-checks.sh "$(pre "git com\"\\${nl}\"mit -s -m x")"
check "git com\"backslash-newline\"mit is blocked" 2 stderr "only inside a quoted string"
run commit-checks.sh "$(pre "sh -c 'git commit -s -m x'")"
check "sh -c 'git commit' is blocked as a commit it cannot place" 2 stderr "only inside a quoted string"
run commit-checks.sh "$(pre "bash <<'EOF'${nl}git commit -s -m x${nl}EOF")"
check "a commit inside a here-document that bash runs is blocked" 2 stderr "only inside a quoted string"
run commit-checks.sh "$(pre 'gh pr comment 54 --body "run git commit"' "$clean")"
check "a quoted mention of git commit is blocked with the file advice" 2 stderr "--body-file"
run commit-checks.sh "$(pre 'env git commit -s -m x')"
check "env git commit is blocked as text before the commit" 2 stderr "$runs_before"

run commit-checks.sh "$(pre "git -C \"$dirty\" commit -s -m x" "$clean")"
check "cwd clean: git -C <dirty> commit checks the dirty repo" 2 stderr "em dash"
run commit-checks.sh "$(pre "git -C \"$dirty\" 'commit' -s -m x" "$clean")"
check "cwd clean: git -C <dirty> 'commit' is blocked" 2 stderr "only inside a quoted string"
run commit-checks.sh "$(pre "cd \"$dirty\" && git commit -s -m x" "$clean")"
check "cwd clean: cd <dirty> && git commit checks the dirty repo" 2 stderr "em dash"
run commit-checks.sh "$(pre "cd \"$dirty\" && git commit -s -m x" "$plain")"
check "cwd outside a repository: cd <dirty> && git commit checks the dirty repo" 2 stderr "em dash"
run commit-checks.sh "$(pre "git -C \"$clean\" commit -s -m x")"
check "cwd dirty: git -C <clean> commit passes" 0 stderr ""
run commit-checks.sh "$(pre "cd \"$clean\" && git commit -s -m x")"
check "cwd dirty: cd <clean> && git commit passes" 0 stderr ""
run commit-checks.sh "$(pre "cd \"$clean\"; git commit -s -m \"Add the git commit hook\"")"
check "cwd dirty: cd <clean>; git commit with git commit in the message passes" 0 stderr ""
run commit-checks.sh "$(pre "cd \"$clean\";git commit -s -m x")"
check "cwd dirty: cd <clean>;git commit passes" 0 stderr ""
run commit-checks.sh "$(pre "cd \"$work\" && cd clean && git commit -s -m x")"
check "cwd dirty: cd <dir> && cd <subdir> && git commit checks the clean repo" 0 stderr ""
run commit-checks.sh "$(pre "cd \"$dirty\" \\${nl}  && git commit -s -m x" "$clean")"
check "cwd clean: cd <dirty>, backslash-newline, && git commit checks the dirty repo" 2 stderr "em dash"
run commit-checks.sh "$(pre "cd \"$dirty\"${nl}git commit -s -m x" "$clean")"
check "cd before a newline is blocked" 2 stderr "changes directory in a form the hook does not follow"
run commit-checks.sh "$(pre "cd \"$dirty\" || exit 1; git commit -s -m x" "$clean")"
check "cd before || is blocked" 2 stderr "changes directory in a form the hook does not follow"
run commit-checks.sh "$(pre 'git commit -s -m x && cd ..' "$clean")"
check "a cd after the commit is blocked" 2 stderr "changes directory in a form the hook does not follow"
run commit-checks.sh "$(pre "true | cd \"$clean\" && git commit -s -m x")"
check "a cd after | is blocked" 2 stderr "changes directory in a form the hook does not follow"
run commit-checks.sh "$(pre "false || cd \"$clean\" && git commit -s -m x")"
check "a cd after || is blocked" 2 stderr "changes directory in a form the hook does not follow"
run commit-checks.sh "$(pre "false && cd \"$clean\"; git commit -s -m x")"
check "a cd after && that may not run is blocked" 2 stderr "changes directory in a form the hook does not follow"
run commit-checks.sh "$(pre "cd \"\$TARGET\" && git commit -s -m x" "$clean")"
check "cd to a directory only the shell can expand is blocked" 2 stderr "cannot be resolved"
run commit-checks.sh "$(pre "( cd \"$clean\" && true ) && git commit -s -m x")"
check "a subshell with cd before the commit is blocked" 2 stderr "opens a subshell"
run commit-checks.sh "$(pre "( cd \"$clean\" && git commit -s -m x )")"
check "a commit inside ( ) is blocked" 2 stderr "opens a subshell"
run commit-checks.sh "$(pre "v=\$(cd \"$clean\") && git commit -s -m x")"
check "\$( cd ) before git commit is blocked" 2 stderr "opens a subshell"
run commit-checks.sh "$(pre "pushd \"$dirty\" && git commit -s -m x" "$clean")"
check "pushd before git commit is blocked" 2 stderr "which can move the commit"
run commit-checks.sh "$(pre "cd \"$dirty\" && popd && git commit -s -m x" "$clean")"
check "popd before git commit is blocked" 2 stderr "which can move the commit"
run commit-checks.sh "$(pre "GIT_DIR=\"$dirty/.git\" GIT_WORK_TREE=\"$dirty\" git commit -s -m x" "$clean")"
check "GIT_DIR= git commit is blocked" 2 stderr "which can move the commit"
run commit-checks.sh "$(pre "git --git-dir=\"$dirty/.git\" commit -s -m x" "$clean")"
check "git --git-dir= commit is blocked" 2 stderr "which can move the commit"
run commit-checks.sh "$(pre "GIT_INDEX_FILE=/tmp/i git commit -s -m x" "$clean")"
check "GIT_INDEX_FILE= git commit is blocked" 2 stderr "which can move the commit"
run commit-checks.sh "$(pre "git --exec-path=/tmp commit -s -m x" "$clean")"
check "git --exec-path= commit is blocked" 2 stderr "before \`commit\`"
run commit-checks.sh "$(pre "git commit -s -m x && git -C \"$dirty\" commit -s -m y" "$clean")"
check "two commits in one command are blocked" 2 stderr "more than one commit"
run commit-checks.sh "$(pre 'git commit -s -m x' "$plain")"
check "cwd outside a repository: git commit is blocked" 2 stderr "is not in a git repository"

echo "-- nothing runs between the hook and the commit"
make_docs "$s"
printf 'A dash %s here.\n' "$ed" >>docs/a.md
run commit-checks.sh "$(pre 'git commit -s -m x' "$s")"
check "clean index, em dash in the working tree only: git commit passes, since it stores the index" 0 stderr ""
for c in 'git add -A && git commit -s -m x' 'git add . ; git commit -s -m x' "git add -A${nl}git commit -s -m x" "printf x > docs/b.md && git commit -s -am x" "cd \"$s\" && git add -A && git commit -s -m x" 'true; git commit -s -m x' 'X=1 git commit -s -m x' "cat >msg <<'EOF'${nl}x${nl}EOF${nl}git commit -s -F msg"; do
  run commit-checks.sh "$(pre "$c" "$s")"
  label=${c//$nl/<newline>}
  check "same state: ${label//$s/<repo>} is blocked" 2 stderr "$runs_before"
done

echo "-- the tree the commit stores"
make_docs "$s"
printf 'A dash %s here.\n' "$ed" >>docs/a.md
git add docs/a.md
printf 'Plain text.\n' >docs/a.md
index=$(git rev-parse --git-path index)
before_sum=$(cksum <"$index")
run commit-checks.sh "$(pre 'git commit -s -m x' "$s")"
check "em dash staged, working tree fixed: git commit is blocked" 2 stderr "em dash"
check_tmp_empty "same state: the temporary folder is removed after a block"
run commit-checks.sh "$(pre 'git commit -s -m "fix -a flag"' "$s")"
check "same state: -a inside the message is not -a" 2 stderr "em dash"
run commit-checks.sh "$(pre 'git commit -s -m "fix; tidy"' "$s")"
check "same state: ; inside the message, no -a: blocked" 2 stderr "em dash"
run commit-checks.sh "$(pre 'git commit -s -m "fix; tidy" -a' "$s")"
check "same state: ; inside the message does not hide a later -a" 0 stderr ""
run commit-checks.sh "$(pre 'git commit -s -am x' "$s")"
check "same state: git commit -s -am checks the working tree it commits" 0 stderr ""
run commit-checks.sh "$(pre 'git commit -s --all -m x' "$s")"
check "same state: git commit --all checks the working tree it commits" 0 stderr ""
run commit-checks.sh "$(pre 'git commit -sam x' "$s")"
check "same state: git commit -sam checks the working tree it commits" 0 stderr ""
run commit-checks.sh "$(pre 'git commit -s -ma' "$s")"
check "same state: in -ma the a is the message, not -a" 2 stderr "em dash"
out=
err=
[ "$(cksum <"$index")" = "$before_sum" ] && code=0 || code=1
check "same state: the real index is byte for byte the same after the hook runs" 0 stderr ""
[ "$(git diff --cached --name-only)" = "docs/a.md" ] && code=0 || code=1
check "same state: the staged set is unchanged after -a runs" 0 stderr ""
git add docs/a.md
run commit-checks.sh "$(pre 'git commit -s -m x' "$s")"
check "fixed file staged again: git commit passes" 0 stderr ""
check_tmp_empty "same state: the temporary folder is removed after a pass"

make_docs "$s"
printf 'A dash %s here.\n' "$ed" >>docs/a.md
run commit-checks.sh "$(pre 'git commit -s -am x' "$s")"
check "em dash in a tracked file in the working tree: git commit -am is blocked" 2 stderr "em dash"
git checkout --quiet -- docs/a.md
printf 'A dash %s here.\n' "$ed" >docs/new.md
run commit-checks.sh "$(pre 'git commit -s -am x' "$s")"
check "em dash in an untracked file: git commit -am passes, since -a adds no untracked file" 0 stderr ""
rm docs/new.md
git worktree add --quiet "$work/wt" HEAD
printf 'A dash %s here.\n' "$ed" >>"$work/wt/docs/a.md"
run commit-checks.sh "$(pre 'git commit -s -am x' "$work/wt")"
check "linked worktree with an em dash in a tracked file: git commit -am is blocked" 2 stderr "em dash"
run commit-checks.sh "$(pre 'git commit -s -m x' "$work/wt")"
check "same worktree: git commit stores its index, which is clean" 0 stderr ""

make_docs "$s"
printf 'A dash %s here.\n' "$ed" >docs/dash.md
git add docs/dash.md
rm docs/dash.md
run commit-checks.sh "$(pre 'git commit -s -m x' "$s")"
check "em dash file staged, then deleted from the working tree: git commit is blocked" 2 stderr "docs/dash.md"
run commit-checks.sh "$(pre 'git commit -s -am x' "$s")"
check "same state: git commit -am stores the deletion and passes" 0 stderr ""

echo "-- forms whose stored tree the hook cannot build"
make_docs "$s"
for c in 'git commit -s -m x docs/a.md' 'git commit -s -m x -- docs/a.md' 'git commit -s -m x "docs/a.md"' 'git commit -s -o -m x docs/a.md' 'git commit -s --only -m x docs/a.md' 'git commit -s -i -m x docs/a.md' 'git commit -s --include -m x docs/a.md' 'git commit -s -ai -m x' 'git commit -s -p -m x' 'git commit -s --patch -m x' 'git commit -s --interactive -m x' 'git commit -s --pathspec-from-file=paths -m x' 'git commit -s --pathspec-from-file paths -m x' 'git commit -s --al -m x' 'git commit -s -S key -m x' 'git commit -s -m'; do
  run commit-checks.sh "$(pre "$c" "$s")"
  check "clean repo: $c is blocked" 2 stderr "$cannot_tree"
done
printf 'Add a\n' >msg.txt
for c in 'git commit -s -mx' 'git commit -s -m x' 'git commit -s --message=x' 'git commit -s --message x' 'git commit -sm x' 'git commit -s --author "A B <a@example.invalid>" -m x' "git commit -s --author='A B <a@example.invalid>' -m x" 'git commit -s -F msg.txt' 'git commit -s --file=msg.txt' 'git commit -sF msg.txt' 'git commit -s --amend -m x' 'git commit -s --amend --no-edit -m x' 'git commit -s -S -m x' 'git commit -s -Skey -m x' 'git commit -s --gpg-sign=key -m x' 'git commit -s --date "2026-12-06 10:00" -m x' 'git commit -s -m x 2>&1 | tail -1' 'git commit -s -m x >/dev/null' 'git commit -s -m x > out.txt' 'git commit -s -m x # note' 'git commit -s -u -v -m x' 'git commit -s --allow-empty -m x' 'git commit -s --no-verify -m x' 'git commit -s --dry-run -m x'; do
  run commit-checks.sh "$(pre "$c" "$s")"
  check "clean repo: $c passes" 0 stderr ""
done

echo "-- sign-off and signing"
make_docs "$s"
for c in 'git commit -m x' 'git commit -s --no-signoff -m x' 'git commit --trailer "Signed-off-by: A <a@example.invalid>" -m x'; do
  run commit-checks.sh "$(pre "$c" "$s")"
  check "clean repo: $c is blocked for the sign-off" 2 stderr "sign-off"
done
for c in 'git commit --signoff -m x' 'git commit -m x -s' 'git commit --no-signoff -s -m x'; do
  run commit-checks.sh "$(pre "$c" "$s")"
  check "clean repo: $c passes" 0 stderr ""
done
run commit-checks.sh "$(pre 'git commit -s --no-gpg-sign -m x' "$s")"
check "clean repo: --no-gpg-sign is blocked" 2 stderr "signing"
for c in 'git -c commit.gpgsign=false commit -s -m x' 'git -c commit.gpgSign=0 commit -s -m x' 'git -c "commit.gpgsign=false" commit -s -m x' "git -c 'commit.gpgsign'=no commit -s -m x" 'git -c gpg.program=true commit -s -m x' 'git -c user.name=x commit -s -m x' 'git --config-env=commit.gpgsign=V commit -s -m x' 'git --config-env commit.gpgsign=V commit -s -m x'; do
  run commit-checks.sh "$(pre "$c" "$s")"
  check "clean repo: $c is blocked as a git option before commit" 2 stderr "before \`commit\`"
done
git config commit.gpgsign false
run commit-checks.sh "$(pre 'git commit -s -m x' "$s")"
check "commit.gpgsign false in the repository: git commit -s is blocked" 2 stderr "signing"
git config --unset commit.gpgsign
run commit-checks.sh "$(pre 'git commit -s -m x' "$s")"
check "commit.gpgsign unset: git commit -s is blocked" 2 stderr "signing"
for c in 'git commit -s -S -m x' 'git commit -s --gpg-sign -m x' 'git commit -sS -m x'; do
  run commit-checks.sh "$(pre "$c" "$s")"
  check "commit.gpgsign unset: $c passes" 0 stderr ""
done
git config commit.gpgsign true

echo "-- the message"
make_docs "$s"
printf 'Add a\n' >msg.txt
for c in 'git commit -s -C HEAD' 'git commit -s -c HEAD' 'git commit -s --reuse-message=HEAD' 'git commit -s --reedit-message HEAD' 'git commit -s --fixup HEAD' 'git commit -s --squash=HEAD' 'git commit -s -t msg.txt' 'git commit -s --template msg.txt' 'git commit -s -e -m x' 'git commit -s --edit -m x' 'git commit -s --trailer "Key: v" -m x' 'git commit -s --cleanup=verbatim -m x' 'git commit -s --amend --no-edit' 'git commit -s' 'git commit -s --amend' 'git commit -s -m x -m y' 'git commit -s -m x -F msg.txt' 'git commit -s --allow-empty-message -m x'; do
  run commit-checks.sh "$(pre "$c" "$s")"
  check "clean repo: $c is blocked" 2 stderr "$cannot_msg"
done
run commit-checks.sh "$(pre "git commit -s -F - <<'EOF'${nl}Add the hooks${nl}EOF" "$s")"
check "title-only here-document message passes" 0 stderr ""
run commit-checks.sh "$(pre "git commit -s -F - <<'EOF'${nl}${nl}Add the hooks  ${nl}${nl}Signed-off-by: Test <test@example.invalid>${nl}${nl}EOF" "$s")"
check "title, blank line, and a Signed-off-by trailer pass; blank lines and trailing spaces are cleaned as git does" 0 stderr ""
run commit-checks.sh "$(pre "git commit -s -F - <<-\"EOF\"${nl}${tab}Add the hooks${nl}${tab}EOF" "$s")"
check "<<- with a quoted delimiter and tabs passes" 0 stderr ""
run commit-checks.sh "$(pre "git commit -s -F - <<\\EOF${nl}Add the hooks${nl}EOF" "$s")"
check "a delimiter quoted with a backslash passes" 0 stderr ""
run commit-checks.sh "$(pre "git commit -s -F - <<'EOF'${nl}Add the hooks${nl}${nl}This explains why.${nl}EOF" "$s")"
check "title and a body paragraph are blocked" 2 stderr "single title line"
run commit-checks.sh "$(pre "git commit -s -F - <<'EOF'${nl}Add the hooks${nl}and more${nl}EOF" "$s")"
check "two lines with no blank line are blocked" 2 stderr "single title line"
run commit-checks.sh "$(pre "git commit -s -F - <<'EOF'${nl}Add the hooks${nl}${nl}Reviewed-by: A <a@example.invalid>${nl}EOF" "$s")"
check "a trailer other than Signed-off-by is blocked" 2 stderr "single title line"
run commit-checks.sh "$(pre "git commit -s -F - <<'EOF'${nl}Add the hooks${nl}# a comment line${nl}EOF" "$s")"
check "a # line is kept by git without an editor, so it is blocked" 2 stderr "single title line"
printf 'Add the hooks\n\nThis explains why.\n' >body.txt
run commit-checks.sh "$(pre 'git commit -s -F body.txt' "$s")"
check "a message file with a body is blocked" 2 stderr "single title line"
run commit-checks.sh "$(pre "git commit -s -F - <<'EOF'${nl}Add the hooks${nl}${nl}Co-Authored-By: Claude <noreply@anthropic.com>${nl}EOF" "$s")"
check "a Co-Authored-By footer is blocked as attribution" 2 stderr "attribution"
run commit-checks.sh "$(pre "git commit -s -F - <<'EOF'${nl}Add the hooks${nl}${nl}Signed-off-by: Claude <noreply@anthropic.com>${nl}EOF" "$s")"
check "a sign-off by a tool address is blocked as attribution" 2 stderr "attribution"
run commit-checks.sh "$(pre 'git commit -s -m "Add hooks (Generated with Claude Code)"' "$s")"
check "a Generated with footer in the title is blocked as attribution" 2 stderr "attribution"
run commit-checks.sh "$(pre "git commit -s -m 'Add hooks $robot'" "$s")"
check "a robot emoji in the title is blocked as attribution" 2 stderr "attribution"
run commit-checks.sh "$(pre 'git commit -s -m "Add Claude Code hooks"' "$s")"
check "a title that names Claude Code as a subject passes" 0 stderr ""
run commit-checks.sh "$(pre 'git commit -s -m ""' "$s")"
check "an empty message is blocked" 2 stderr "empty"
run commit-checks.sh "$(pre 'git commit -s -m "   "' "$s")"
check "a message of spaces is blocked" 2 stderr "empty"
run commit-checks.sh "$(pre "git commit -s -m 'Don'\\''t break'" "$s")"
check "'\\'' inside a single-quoted message passes" 0 stderr ""
run commit-checks.sh "$(pre 'git commit -s -m "Say \"cd\" here"' "$s")"
check "escaped double quotes inside a message pass" 0 stderr ""
run commit-checks.sh "$(pre "git commit -s -m Fix\\ it" "$s")"
check "an escaped space in a message passes" 0 stderr ""
run commit-checks.sh "$(pre "git commit -s -m \"Add\"' the hooks'" "$s")"
check "adjacent quoted strings are read as one message" 0 stderr ""
run commit-checks.sh "$(pre 'git commit -s -m "Cost is \$5"' "$s")"
check "an escaped dollar sign in double quotes is literal and passes" 0 stderr ""
run commit-checks.sh "$(pre "git commit -s -m x # don't" "$s")"
check "an apostrophe in a comment passes" 0 stderr ""
for c in 'git commit -s -m "$TITLE"' 'git commit -s -m "$(cat title)"' 'git commit -s -m "`cat title`"' "git commit -s -m \$'Add\\x20it'" 'git commit -s -m Add*' 'git commit -s -m ~x' 'git commit -s -m "a"$b' 'git commit -s -F "$FILE"'; do
  run commit-checks.sh "$(pre "$c" "$s")"
  check "clean repo: $c is blocked" 2 stderr "$expansion"
done
run commit-checks.sh "$(pre 'git commit -s -F missing.txt' "$s")"
check "a message file that does not exist is blocked" 2 stderr "not a readable file"
run commit-checks.sh "$(pre 'git commit -s -F /dev/stdin' "$s")"
check "a message file that is not a regular file is blocked" 2 stderr "not a readable file"
awk 'BEGIN { for (i = 0; i < 70000; i++) printf "x"; print "" }' >big.txt
run commit-checks.sh "$(pre 'git commit -s -F big.txt' "$s")"
check "a message file over 64 KB is blocked" 2 stderr "larger than"
run commit-checks.sh "$(pre 'git commit -s -F -' "$s")"
check "-F - with no here-document is blocked" 2 stderr "here-document"
run commit-checks.sh "$(pre 'git commit -s -F - < msg.txt' "$s")"
check "-F - with a redirected file is blocked" 2 stderr "here-document"
run commit-checks.sh "$(pre 'git commit -s -F - <<< "Add it"' "$s")"
check "-F - with a here-string is blocked" 2 stderr "here-document"
run commit-checks.sh "$(pre "git commit -s -F - <<'A' 3<<'B'${nl}Add it${nl}A${nl}x${nl}B" "$s")"
check "-F - with two here-documents is blocked" 2 stderr "here-document"
for c in "git commit -s -F - <<'EOF' < body.txt${nl}Add it${nl}EOF" "git commit -s -F - <<'EOF' <<< \"Add it\"${nl}Add it${nl}EOF" "git commit -s -F - 3<<'EOF' < body.txt${nl}Add it${nl}EOF" "git commit -s -F - 0<<'EOF'${nl}Add it${nl}EOF"; do
  run commit-checks.sh "$(pre "$c" "$s")"
  label=${c//$nl/<newline>}
  check "-F - with another input beside the here-document is blocked: $label" 2 stderr "here-document and no other input"
done
run commit-checks.sh "$(pre "git commit -s -F - <<EOF${nl}\$(git add -A)${nl}EOF" "$s")"
check "a here-document with an unquoted delimiter is blocked" 2 stderr "delimiter is not quoted"
run commit-checks.sh "$(pre "git commit -s -F - <<'EOF'${nl}Fix the cd handling; git commit it with pushd's help${nl}EOF" "$s")"
check "a here-document body that mentions cd, git commit, ;, and pushd is read only as the message" 0 stderr ""
run commit-checks.sh "$(pre "git commit -s -F - <<'EOF'${nl}Fix it${nl}EOF${nl}git commit -s -m y" "$s")"
check "a commit after the here-document is still read" 2 stderr "more than one commit"
run commit-checks.sh "$(pre "git commit -s -F - <<'EOF'${nl}Fix it${nl}EOF${nl}cd .." "$s")"
check "a cd after the here-document is still read" 2 stderr "changes directory in a form the hook does not follow"
run commit-checks.sh "$(pre "git commit -s -F - <<'EOF'${nl}Fix it" "$s")"
check "a here-document with no end line is read to the end" 0 stderr ""
run commit-checks.sh "$(pre "git commit -s -m x && cat <<'EOF'${nl}git commit -m y${nl}EOF" "$s")"
check "a here-document read by another command is blocked" 2 stderr "here-document that the commit does not read"
printf 'Add a %s b\n' "$ed" >docs/m.txt
run commit-checks.sh "$(pre 'git -C docs commit -s -F m.txt' "$s")"
check "-F is read from the directory git -C moves to" 2 stderr "em dash in the commit message"
run commit-checks.sh "$(pre 'cd docs && git commit -s -F ../msg.txt' "$s")"
check "-F is read relative to the directory cd moves to" 0 stderr ""
rm docs/m.txt

echo "-- em dashes (AGENTS.md section 3 rule 7)"
make_docs "$s"
run commit-checks.sh "$(pre "git commit -s -m 'Add a $ed b'" "$s")"
check "an em dash in a -m message is blocked" 2 stderr "em dash in the commit message"
run commit-checks.sh "$(pre "git commit -s -F - <<'EOF'${nl}Add a $ed b${nl}EOF" "$s")"
check "an em dash in a here-document message is blocked" 2 stderr "em dash in the commit message"
run commit-checks.sh "$(pre "git commit -s -m \$'Add \\xe2\\x80\\x94 b'" "$s")"
check "an em dash written as \$'\\x..' escapes is blocked as shell expansion" 2 stderr "$expansion"
printf 'A range 1%s2.\n' "$en" >docs/en.md
git add docs/en.md
run commit-checks.sh "$(pre 'git commit -s -m x' "$s")"
check "an en dash is not an em dash: the commit passes" 0 stderr ""
printf 'bin\000%s\n' "$ed" >docs/blob.bin
git add docs/blob.bin
run commit-checks.sh "$(pre 'git commit -s -m x' "$s")"
check "em dash bytes in a binary file are not text: the commit passes" 0 stderr ""
mkdir -p "docs/a b"
printf 'A dash %s here.\n' "$ed" >"docs/a b/c.md"
git add "docs/a b/c.md"
run commit-checks.sh "$(pre 'git commit -s -m x' "$s")"
check "an em dash in a file whose path has a space is blocked and named" 2 stderr "docs/a b/c.md"

echo "-- secrets (AGENTS.md section 3 rule 4); every value is a generated throwaway"
make_docs "$clean"
# stage_secret <name> <content>: a copy of the clean repo with one staged file; then the hook runs.
scan_case() {
  rm -rf "$s"
  cp -R "$clean" "$s"
  cd "$s" || exit 1
  printf '%s\n' "$2" >docs/value.txt
  git add docs/value.txt
  run commit-checks.sh "$(pre 'git commit -s -m x' "$s")"
}
for pair in "age identity, upper case|$age_upper" "age identity, lower case|$age_lower" "age post-quantum identity|$age_pq" "age post-quantum identity, lower case|$age_pq_lower" "GitHub classic token|$ghp" "GitHub OAuth token|$gho" "GitHub fine-grained token|$gh_fine" "AWS access key id|key = $aws" "Slack token|$slack" "Stripe live key|$stripe" "Anthropic API key|$anthropic" "OpenAI project key|$openai" "Google API key|$google" "GitLab token|$gitlab" "npm token|$npm" "OpenSSH private key|$pem_head$nl$pem_body" "RSA private key in a code string|let k = \"$pem_rsa\\n$pem_body\";" "encrypted RSA private key with headers|$pem_rsa${nl}Proc-Type: 4,ENCRYPTED${nl}DEK-Info: AES-128-CBC,00${nl}${nl}$pem_body" "PGP private key block|$pem_pgp${nl}${nl}$pem_body"; do
  name=${pair%%|*}
  value=${pair#*|}
  scan_case "$name" "$value"
  check "staged $name is blocked" 2 stderr "$material"
  check "same state: the reason names the file" 2 stderr "docs/value.txt"
  absent "same state: the value is never printed" "${value##*$nl}"
done
for pair in "a prose mention of the age prefix|The \`$age_prefix\` prefix marks an age identity." "an age placeholder|identity: $age_prefix..." "an age identity one character short|$age_short" "a prose mention of the age post-quantum prefix|Post-quantum identities start with \`$age_pq_prefix\`." "a PEM header named in prose with a long URL path on the next line|The file starts with $pem_head as the reference shows:${nl}https://example.invalid/docs/en/repositories/configuring/managing/rulesets/about" "a PEM header named in prose with a hex digest nearby|Its header is $pem_head and the file digest is${nl}sha256:$hex64" "a prose mention of GitHub prefixes|GitHub classic tokens start with \`gh""p_\` and OAuth tokens with \`gh""o_\`." "a GitHub prefix with a short tail|gh""p_abc123" "a prose mention of AWS key ids|AWS access key ids start with AK""IA." "a word that ends in sk- material|task-$alnum" "a PEM header followed by prose|$pem_head${nl}The body is base64 and is never shown here." "a PEM header in a code fence with no body|\`\`\`${nl}$pem_head${nl}\`\`\`" "a PEM header at the end of the file|The header reads $pem_head" "a public key with a body|$pem_pub$nl$pem_body" "an sk-ant placeholder|key: sk""-ant-..."; do
  name=${pair%%|*}
  value=${pair#*|}
  scan_case "$name" "$value"
  check "staged $name passes (format names in prose do not block)" 0 stderr ""
done
scan_case "binary" "x"
printf 'bin\000%s\n' "$ghp" >docs/token.bin
git add docs/token.bin
run commit-checks.sh "$(pre 'git commit -s -m x' "$s")"
check "a token inside a binary file is blocked" 2 stderr "docs/token.bin"
rm -rf "$s"
cp -R "$clean" "$s"
cd "$s" || exit 1
printf '%s\n' "$ghp" >docs/value.txt
run commit-checks.sh "$(pre 'git commit -s -m x' "$s")"
check "a token in an untracked file only: the commit passes" 0 stderr ""
git add docs/value.txt
rm docs/value.txt
run commit-checks.sh "$(pre 'git commit -s -m x' "$s")"
check "a token staged, then deleted from the working tree: blocked" 2 stderr "$material"
git rm --quiet --cached docs/value.txt
printf '%s\n' "$ghp" >>docs/a.md
run commit-checks.sh "$(pre 'git commit -s -am x' "$s")"
check "a token in a tracked file with -a: blocked" 2 stderr "$material"
git checkout --quiet -- docs/a.md
run commit-checks.sh "$(pre "git commit -s -m 'Rotate $ghp'" "$s")"
check "a token in the commit message is blocked" 2 stderr "$material"
absent "same state: the token is never printed" "$ghp"
run commit-checks.sh "$(pre "git commit -s -F - <<'EOF'${nl}Add it${nl}${nl}$pem_head${nl}$pem_body${nl}EOF" "$s")"
check "a private key in a here-document message is blocked" 2 stderr "$material"
run commit-checks.sh "$(pre 'git commit -s -S -m "Check the scans"' "$repo")"
check "this repository's own index passes the em dash and secret scans" 0 stderr ""

echo "-- cargo checks run only when the stored tree has a root Cargo.toml"
make_docs "$s"
printf 'fn broken( {\n' >broken.rs
git add broken.rs
run commit-checks.sh "$(pre 'git commit -s -m x' "$s")"
check "no Cargo.toml: a staged Rust file that does not compile passes, the cargo checks are inert" 0 stderr ""
printf '[package]\nname = "x"\nversion = "0.0.0"\nedition = "2021"\n' >Cargo.toml
run commit-checks.sh "$(pre 'git commit -s -m x' "$s")"
check "Cargo.toml in the working tree but not staged: still inert" 0 stderr ""
make_crate "$crate"
run commit-checks.sh "$(pre 'git commit -s -m "Add a"' "$crate")"
check "clean crate: git commit passes" 0 stderr ""
printf 'pub fn  two()->u8{2}\n' >>src/a.rs
git add src/a.rs
cargo fmt
run commit-checks.sh "$(pre 'git commit -s -m x' "$crate")"
check "staged code unformatted, working tree formatted: blocked" 2 stderr "cargo fmt --check"
check "same state: the reason says to stage the formatted result" 2 stderr "stage the result with \`git add\`"
check "same state: the output names the repository, not the temporary folder" 2 stderr "$crate/src/a.rs"
check_tmp_empty "same state: the temporary folder is removed after a cargo block"
run commit-checks.sh "$(pre 'git commit -s -am x' "$crate")"
check "same state: git commit -am stores the formatted file and passes" 0 stderr ""
make_crate "$crate"
printf 'pub fn two() -> u8 {\n    missing()\n}\n' >>src/a.rs
git add src/a.rs
run commit-checks.sh "$(pre 'git commit -s -m x' "$crate")"
check "crate that does not compile: blocked" 2 stderr "cargo check --all-targets --locked"
make_crate "$crate"
printf 'pub mod a;\npub mod b;\npub mod c;\n' >src/lib.rs
printf 'pub fn three() -> u8 {\n    3\n}\n' >src/c.rs
git add src/lib.rs
run commit-checks.sh "$(pre 'git commit -s -m x' "$crate")"
check "module declared in a staged file, its file untracked: blocked" 2 stderr "If the output says a file does not exist"
make_docs "$s"
mkdir src
printf '[package]\nname = "x"\nversion = "0.0.0"\nedition = "2021"\n' >Cargo.toml
printf 'pub fn  one()->u8{1}\n' >src/lib.rs
git add Cargo.toml src/lib.rs
run commit-checks.sh "$(pre 'git commit -s -m x' "$s")"
check "a commit that adds Cargo.toml turns the cargo checks on" 2 stderr "cargo fmt --check"

echo "-- a hook that fails blocks"
run commit-checks.sh 'not json'
check "input that is not JSON: blocked" 2 stderr "cannot read its input"
run commit-checks.sh '{"tool_input": {"command": "git commit -s -m x"}}'
check "input with no cwd: blocked" 2 stderr "no cwd"
run_nojq commit-checks.sh "$(pre 'git commit -s -m x' "$clean")"
check "no jq and a command that mentions commit: blocked" 2 stderr "needs jq"
run_nojq commit-checks.sh "$(pre 'ls' "$clean")"
check "no jq and a command with no commit: passes" 0 stderr ""

echo "-- cost"
TIMEFORMAT=%R
# fastest <command>: the shortest of three runs of the hook on the command, in seconds, in $fastest. The shortest run is the one least slowed by other work on a shared machine.
fastest() {
  fastest=
  for _ in 1 2 3; do
    { time run commit-checks.sh "$(pre "$1" "$clean")"; } 2>"$work/time"
    fastest=$(awk -v a="$fastest" -v b="$(cat "$work/time")" 'BEGIN { print (a == "" || b + 0 < a + 0) ? b : a }')
  done
}
# timed <name> <n> <make>: "<make> n" prints a command that is not a commit. Its cost is compared with its cost at a quarter of the length on the same machine. Linear cost gives at most 4 times; quadratic cost gives about 16 times, so the limit is 8 times plus 0.1 seconds of jitter. The hook must also end within 10 seconds.
timed() {
  fastest "$($3 $(($2 / 4)))"
  small=$fastest
  fastest "$($3 "$2")"
  big=$fastest
  check "$1 is not a commit" 0 stderr ""
  out=
  err="took $big seconds, and $small seconds at a quarter of the length"
  awk -v b="$big" -v s="$small" 'BEGIN { exit !(b <= 10 && b <= 8 * s + 0.1) }' && code=0 || code=1
  check "same command: within 10 seconds, and 4 times the length costs less than 8 times as much ($err)" 0 stderr "took"
}
json_lines() {
  i=0
  while [ "$i" -lt "$2" ]; do
    printf '  "%s%d": "value", "k": "v",\n' "$1" "$i"
    i=$((i + 1))
  done
}
quoted_doc() { printf "cat > fixture.json <<'EOF'\n{\n%s\n}\nEOF" "$(json_lines key "$1")"; }
unquoted_doc() { printf 'cat > fixture.json <<EOF\n{\n%s\n}\nEOF' "$(json_lines "$2" "$1")"; }
plain_keys() { unquoted_doc "$1" key; }
commit_keys() { unquoted_doc "$1" commit; }
marked_words() { printf 'echo '; i=0; while [ "$i" -lt "$1" ]; do printf 'x#y \\< commit '; i=$((i + 1)); done; }
script_doc() { printf "cat > setup.sh <<'EOF'\n# release commit\n%s\nEOF" "$(i=0; while [ "$i" -lt "$1" ]; do printf 'run_step_%04d --flag value --other-flag value2 \\\n' "$i"; i=$((i + 1)); done)"; }
echo_continued() { printf 'echo commit %s' "$(i=0; while [ "$i" -lt "$1" ]; do printf 'a\\\n'; i=$((i + 1)); done)"; }
timed "a 30 KB here-document full of double quotes" 1000 quoted_doc
timed "a 46 KB here-document with an unquoted delimiter" 1500 plain_keys
timed "42 KB of plain text with comment marks, escapes, and the word commit" 3000 marked_words
timed "a 51 KB unquoted here-document whose keys say commit" 1500 commit_keys
timed "a 44 KB quoted here-document that mentions a commit, with 900 backslash-newlines" 900 script_doc
timed "echo commit with 6000 backslash-newlines" 6000 echo_continued

echo
echo "Stop hook (stop-checks.sh)"
make_ws b-fails
run stop-checks.sh "$(stop false)"
check "no change against origin/main: nothing runs" 0 stdout ""
printf 'notes\n' >README.md
run stop-checks.sh "$(stop false)"
check "change with no Rust file: nothing runs" 0 stdout ""
printf '// changed\n' >>crates/a/src/lib.rs
run stop-checks.sh "$(stop false)"
check "change to crate a: only a's tests run, b's failing test is not run" 0 stdout ""
printf '// changed\n' >>crates/b/src/lib.rs
run stop-checks.sh "$(stop false)"
check "change to crates a and b: b's failing test blocks the stop" 0 stdout '"decision": "block"'
check "same state: the tests are scoped to both crates with -p" 0 stdout "cargo test --locked -p hook-a -p hook-b"
check "same state: the reason says a reviewer reports instead of fixing" 0 stdout "A reviewer agent never changes the branch"
run stop-checks.sh "$(subagent_stop)"
check "same failure on SubagentStop with an empty agent type: blocked" 0 stdout '"decision": "block"'
run stop-checks.sh "$(stop true)"
check "same failure with stop_hook_active true: stop is allowed with a message" 0 stdout '"systemMessage"'
case "$out" in *'"decision"'*) code=1 ;; *) code=0 ;; esac
check "same state: stop_hook_active true never blocks" 0 stderr ""
project_dir=$ws
run stop-checks.sh "$(stop false "$plain")"
check "cwd outside a repository: the project directory is checked" 0 stdout '"decision": "block"'
project_dir=
run stop-checks.sh "$(stop false "$plain")"
check "cwd outside a repository and no project directory: blocked" 2 stderr "is in a git repository"

make_ws b-fails
printf 'pub fn two() -> u8 {\n    2\n}\n' >crates/b/src/extra.rs
run stop-checks.sh "$(stop false)"
check "an untracked file in crate b: b's tests run" 0 stdout "cargo test --locked -p hook-b"

make_ws b-fails
printf '// changed\n' >>crates/b/src/lib.rs
git add -A
git -c commit.gpgsign=false commit --quiet -m change
run stop-checks.sh "$(stop false)"
check "a committed change to crate b, clean working tree: found against the merge base" 0 stdout "cargo test --locked -p hook-b"

# Cargo.lock changes by mode only, since --locked refuses a lock file whose text differs from the one cargo writes.
for f in Cargo.toml Cargo.lock .cargo/config.toml tools/x.rs clippy.toml rustfmt.toml; do
  make_ws b-fails
  mkdir -p "$(dirname "$f")"
  if [ "$f" = Cargo.lock ]; then chmod +x "$f"; else printf '\n' >>"$f"; fi
  run stop-checks.sh "$(stop false)"
  check "change to $f: every crate's tests run" 0 stdout "cargo test --workspace --locked"
done

make_ws b-passes
printf 'pub fn two() -> u8 {\n    let unused = 3;\n    2\n}\n' >>crates/a/src/lib.rs
run stop-checks.sh "$(stop false)"
check "clippy warning in crate a: blocked" 0 stdout "cargo clippy --workspace --all-targets --locked -- -D warnings"

make_crate "$crate"
printf 'pub fn two() -> u8 {\n    let unused = 3;\n    2\n}\n' >>src/b.rs
run stop-checks.sh "$(stop false "$crate")"
check "single package at the root: clippy runs on it" 0 stdout "cargo clippy"
make_crate "$crate"
printf '// changed\n' >>src/b.rs
run stop-checks.sh "$(stop false "$crate")"
check "single package at the root, passing change: nothing to report" 0 stdout ""

make_docs "$s"
printf 'fn broken( {\n' >broken.rs
run stop-checks.sh "$(stop false "$s")"
check "no Cargo.toml: a broken Rust file is not checked, the stop hook is inert" 0 stdout ""

make_ws b-passes
git update-ref -d refs/remotes/origin/main
printf '// changed\n' >>crates/a/src/lib.rs
run stop-checks.sh "$(stop false)"
check "no origin/main to compare with: blocked" 2 stderr "origin/main"
run stop-checks.sh "$(stop true)"
check "same state with stop_hook_active true: stop is allowed with a message" 0 stdout '"systemMessage"'

echo "-- a stop hook that fails blocks by itself, since onFailure has no effect on Stop"
run stop-checks.sh 'not json'
check "input that is not JSON: blocked" 2 stderr "cannot read its input"
run_nojq stop-checks.sh "$(stop false)"
check "no jq: blocked" 2 stderr "needs jq"
run_nojq stop-checks.sh "$(stop true)"
check "no jq with stop_hook_active true: stop is allowed with a message" 0 stdout '"systemMessage"'

echo
if [ "$failures" -eq 0 ]; then
  echo "All $passes hook cases passed."
else
  echo "$failures of $((passes + failures)) hook cases failed."
  exit 1
fi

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
gh_fine="github""_pat_${alnum:0:22}_$alnum${alnum:0:23}"
aws="AK""IAABCDEFGHIJ234567"
slack="xo""xb-1234567890-abcdefghij"
stripe="sk""_live_$alnum"
anthropic="sk""-ant-api03-$alnum$alnum${alnum:0:21}AA"
openai="sk""-proj-$alnum$alnum$alnum$alnum"
pem_generic="-----BEGIN ""PRIVATE KEY-----"
putty="PuTTY-User-""Key-File-3:"
b64_head="LS0tLS1""CRUdJTi"
aws_secret="aws_secret_access_""key = ${alnum}AbCd"
pypi="py""pi-AgEIcHlwaS5vcmc$alnum$alnum"
hf="hf""_${alnum:0:34}"
xapp="xa""pp-1-A0123456789-0123456789012-$alnum$alnum"
dckr="dc""kr_pat_${alnum:0:27}"
slack_hook="https://hooks.sl""ack.com/services/T0000000/B0000000/${alnum:0:24}"
sendgrid="S""G.${alnum:0:22}.${alnum}AbCdEfG"
google="AI""za${alnum:0:35}"
gitlab="gl""pat-${alnum:0:20}"
npm="np""m_$alnum"
pem_head="-----BEGIN ""OPENSSH PRIVATE KEY-----"
pem_rsa="-----BEGIN ""RSA PRIVATE KEY-----"
cr=$(printf '\r')
pem_pgp="-----BEGIN ""PGP PRIVATE KEY BLOCK-----"
pem_pub="-----BEGIN ""PUBLIC KEY-----"
pem_body="$alnum$alnum"
pem_b64=$(printf '%s\n%s\n' "$pem_rsa" "$pem_body" | base64 | tr -d '\n')

# Runs a hook with the given JSON on stdin and keeps its exit code, stdout, and stderr. TMPDIR points at an empty folder, so a temporary folder the hook leaves behind shows. With project_dir set, the hook gets it as CLAUDE_PROJECT_DIR; with hook_path set, it runs with that PATH; with hook_arg set, it gets that argument.
project_dir=
hook_path=
hook_arg=
run() {
  envs=(TMPDIR="$hooktmp")
  [ -z "$project_dir" ] || envs+=(CLAUDE_PROJECT_DIR="$project_dir")
  [ -z "$hook_path" ] || envs+=(PATH="$hook_path")
  printf '%s' "$2" | env "${envs[@]}" "$BASH" "$here/$1" ${hook_arg:+"$hook_arg"} >"$work/out" 2>"$work/err"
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

# Automatic maintenance is off for this one commit, since git runs it in the background and it can repack the repository while a case compares snapshots. It is not turned off in the repository's configuration, so the hook's git commands run with git's defaults.
base_commit() {
  git add -A
  git -c maintenance.auto=false -c commit.gpgsign=false commit --quiet -m base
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

# make_ws <b-passes|b-fails>: a workspace with crates hook-a and hook-b. hook-a depends on hook-b, and one of its tests reads crates/a/data.txt. The test of hook-b fails with b-fails.
make_ws() {
  rm -rf "$ws"
  mkdir -p "$ws/crates/a/src" "$ws/crates/b/src"
  cd "$ws" || exit 1
  git_init
  printf '[workspace]\nmembers = ["crates/a", "crates/b"]\nresolver = "2"\n' >Cargo.toml
  printf '/target\n' >.gitignore
  printf '[package]\nname = "hook-a"\nversion = "0.0.0"\nedition = "2021"\n\n[dependencies]\nhook-b = { path = "../b" }\n' >crates/a/Cargo.toml
  printf '[package]\nname = "hook-b"\nversion = "0.0.0"\nedition = "2021"\n' >crates/b/Cargo.toml
  if [ "$1" = "b-fails" ]; then expected=2; else expected=1; fi
  printf 'pub fn two() -> u8 {\n    hook_b::one() + 1\n}\n\n#[cfg(test)]\nmod tests {\n    #[test]\n    fn two_is_two() {\n        assert_eq!(super::two(), 2);\n    }\n\n    #[test]\n    fn data_is_ok() {\n        assert_eq!(include_str!("../data.txt").trim(), "ok");\n    }\n}\n' >crates/a/src/lib.rs
  printf 'ok\n' >crates/a/data.txt
  printf 'pub fn one() -> u8 {\n    1\n}\n\npub fn flag() -> u8 {\n    1\n}\n\n#[cfg(test)]\nmod tests {\n    #[test]\n    fn flag_is_expected() {\n        assert_eq!(super::flag(), %s);\n    }\n}\n' "$expected" >crates/b/src/lib.rs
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
expect_ok "only documented top-level keys" jq -e 'keys - ["$schema", "extraKnownMarketplaces", "enabledPlugins", "permissions", "hooks"] == []' "$settings"
expect_ok "the one extra marketplace is Keel, pinned to a full commit hash of quiet-node/keel (ADR 0058)" jq -e '(.extraKnownMarketplaces | keys) == ["keel"] and (.extraKnownMarketplaces.keel | keys) == ["source"] and (.extraKnownMarketplaces.keel.source | keys) == ["ref", "repo", "source"] and .extraKnownMarketplaces.keel.source.source == "github" and .extraKnownMarketplaces.keel.source.repo == "quiet-node/keel" and (.extraKnownMarketplaces.keel.source.ref | test("^[0-9a-f]{40}$"))' "$settings"
expect_ok "the one enabled plugin is keel@keel (ADR 0058)" jq -e '.enabledPlugins == {"keel@keel": true}' "$settings"
expect_ok "only documented keys in each hook group and handler" jq -e '[.hooks[][] | (keys - ["matcher", "hooks"]), (.hooks[] | keys - ["type", "command", "args", "onFailure", "timeout"])] | all(. == [])' "$settings"
expect_ok "PreToolUse on Bash runs commit-checks.sh in exec form with onFailure block" jq -e '[.hooks.PreToolUse[] | select(.matcher == "Bash") | .hooks[] | select(.type == "command" and .command == "bash" and .args == ["${CLAUDE_PROJECT_DIR}/.claude/hooks/commit-checks.sh"] and .onFailure == "block")] | length == 1' "$settings"
expect_ok "Stop runs stop-checks.sh" jq -e '[.hooks.Stop[] | .hooks[] | select(.type == "command" and .command == "bash" and .args == ["${CLAUDE_PROJECT_DIR}/.claude/hooks/stop-checks.sh"])] | length == 1' "$settings"
expect_ok "SubagentStop runs stop-checks.sh with no matcher, so every agent type matches" jq -e '[.hooks.SubagentStop[] | select(has("matcher") | not) | .hooks[] | select(.type == "command" and .command == "bash" and .args == ["${CLAUDE_PROJECT_DIR}/.claude/hooks/stop-checks.sh"])] | length == 1' "$settings"
for f in $(jq -r '.hooks[][].hooks[].args[]' "$settings" | sed 's|^\${CLAUDE_PROJECT_DIR}/||'); do
  expect_ok "the hook script $f exists" test -f "$repo/$f"
done
# Claude Code's own matching is not run here: each deny rule is tried as a shell pattern, where * also matches any text, to show which push commands the rules name. Whether Claude Code matches them the same way is checked only against its documentation.
denied() {
  set -f
  for rule in $(jq -r '.permissions.deny[] | select(startswith("Bash(git ")) | sub("^Bash\\("; "") | sub("\\)$"; "") | gsub(" "; "\u0001")' "$settings"); do
    pattern=$(printf '%s' "$rule" | tr '\001' ' ')
    case "$1" in $pattern)
      set +f
      return 0
      ;;
    esac
  done
  set +f
  return 1
}
for c in 'git push origin main' 'git push -u origin main' 'git push origin main --force' 'git push --force origin +main' 'git push origin HEAD:main' 'git push origin feature:refs/heads/main' 'git push origin refs/heads/main' 'git -C . push origin main' 'git -C . push origin HEAD:main' 'git push --all origin' 'git push --mirror origin'; do
  expect_ok "the deny rules name $c" denied "$c"
done
for c in 'git push origin fix/domain' 'git push -u origin docs/main-notes' 'git push origin harness/hooks-and-settings' 'git push origin maintenance' 'git push origin domain:domain' 'git commit -s -m "Deny a push to main in settings"' 'git -C . push origin fix/domain'; do
  out=
  err=
  denied "$c" && code=1 || code=0
  check "the deny rules do not name $c" 0 stderr ""
done
for f in commit-checks.sh stop-checks.sh test-hooks.sh; do
  expect_ok "$f parses under bash -n" bash -n "$here/$f"
done
default_deadline=$(sed -n 's/^deadline=\${1:-\([0-9][0-9]*\)}$/\1/p' "$here/stop-checks.sh")
for e in Stop SubagentStop; do
  expect_ok "$e sets a timeout longer than the stop hook's own deadline of ${default_deadline:-none} seconds" jq -e --argjson d "${default_deadline:-999999}" --arg e "$e" '[.hooks[$e][].hooks[] | .timeout // 0] | all(. > $d)' "$settings"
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
check "sh -c 'git commit' is blocked as indirection the hook cannot follow" 2 stderr "cannot follow"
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
run commit-checks.sh "$(pre "git commit -s -F - <<EOF${nl}Add it${nl}EOF" "$s")"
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
for pair in "age identity, upper case|$age_upper" "age identity, lower case|$age_lower" "age post-quantum identity|$age_pq" "age post-quantum identity, lower case|$age_pq_lower" "GitHub classic token|$ghp" "GitHub OAuth token|$gho" "GitHub fine-grained token|$gh_fine" "AWS access key id|key = $aws" "Slack token|$slack" "Stripe live key|$stripe" "Anthropic API key|$anthropic" "OpenAI project key|$openai" "Google API key|$google" "GitLab token|$gitlab" "npm token|$npm" "OpenSSH private key|$pem_head$nl$pem_body" "RSA private key in a code string|let k = \"$pem_rsa\\n$pem_body\";" "encrypted RSA private key with headers|$pem_rsa${nl}Proc-Type: 4,ENCRYPTED${nl}DEK-Info: AES-128-CBC,00${nl}${nl}$pem_body" "PGP private key block|$pem_pgp${nl}${nl}$pem_body" "PKCS 8 private key|$pem_generic$nl$pem_body" "OpenSSH private key with CRLF line ends|$pem_head$cr$nl$pem_body$cr" "private key whose body is 7 lines below the header|$pem_rsa${nl}Proc-Type: 4,ENCRYPTED${nl}DEK-Info: x${nl}Comment: a${nl}Comment: b${nl}Comment: c${nl}${nl}$pem_body" "base64-wrapped private key|tls.key: $pem_b64" "PuTTY private key file|$putty ssh-ed25519${nl}Encryption: none${nl}Private-Lines: 1${nl}$pem_body" "AWS secret access key|$aws_secret" "PyPI token|$pypi" "Hugging Face token|$hf" "Slack app token|$xapp" "Docker access token|$dckr" "Slack webhook URL|$slack_hook" "SendGrid key|$sendgrid" "GitHub token after an underscore|TOKEN_$ghp"; do
  name=${pair%%|*}
  value=${pair#*|}
  scan_case "$name" "$value"
  check "staged $name is blocked" 2 stderr "$material"
  check "same state: the reason names the file" 2 stderr "docs/value.txt"
  absent "same state: the value is never printed" "${value##*$nl}"
done
for pair in "a prose mention of the age prefix|The \`$age_prefix\` prefix marks an age identity." "an age placeholder|identity: $age_prefix..." "an age identity one character short|$age_short" "a prose mention of the age post-quantum prefix|Post-quantum identities start with \`$age_pq_prefix\`." "a PEM header named in prose with a long URL path on the next line|The file starts with $pem_head as the reference shows:${nl}https://example.invalid/docs/en/repositories/configuring/managing/rulesets/about" "a PEM header named in prose with a hex digest nearby|Its header is $pem_head and the file digest is${nl}sha256:$hex64" "a prose mention of GitHub prefixes|GitHub classic tokens start with \`gh""p_\` and OAuth tokens with \`gh""o_\`." "a GitHub prefix with a short tail|gh""p_abc123" "a prose mention of AWS key ids|AWS access key ids start with AK""IA." "a word that ends in sk- material|task-$alnum" "a PEM header followed by prose|$pem_head${nl}The body is base64 and is never shown here." "a PEM header in a code fence with no body|\`\`\`${nl}$pem_head${nl}\`\`\`" "a PEM header at the end of the file|The header reads $pem_head" "a public key with a body|$pem_pub$nl$pem_body" "an sk-ant placeholder|key: sk""-ant-..." "a prose mention of base64-wrapped PEM|A base64-wrapped PEM file starts with $b64_head." "a base64-wrapped certificate|tls.crt: $b64_head""BDRVJUSUZJQ0FURS0tLS0tCk1JSUI$alnum" "a prose mention of the PuTTY header|A .ppk file begins with $putty and the key type." "an AWS secret placeholder|aws_secret_access_""key = <your secret key>" "a PyPI prefix in prose|PyPI tokens start with py""pi-AgEIcHlwaS5vcmc." "a Hugging Face prefix in prose|Hugging Face tokens start with hf""_." "a Slack app prefix in prose|Slack app tokens start with xa""pp-1-." "a Docker prefix in prose|Docker tokens start with dc""kr_pat_." "a short fine-grained GitHub prefix|github""_pat_11ABC" "a Slack webhook placeholder|https://hooks.sl""ack.com/services/T000/B000/XXXX" "a SendGrid prefix in prose|SendGrid keys start with S""G. and two dot-separated parts."; do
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


echo "-- forms found in review: redirections, escapes, substitutions, delimiters"
make_docs "$s"
printf 'A dash %s here.\n' "$ed" >>docs/a.md
for c in 'git commit -s -m x 2>&1 -a' 'git commit -s -m x >&2 -a' 'git commit -s -m x &>/dev/null -a' 'git commit -s -m x &>>log.txt -a' 'git commit -s -m x >| out.txt -a' 'git commit -s -m x 2>&- -a' 'git commit>/dev/null -s -am x' 'git commit</dev/null -s -am x' 'git commit 2>&1 -s -am x' "git c\\ommit -s -am x" "\\git commit -s -am x" "git comm\\it -s -am x"; do
  run commit-checks.sh "$(pre "$c" "$s")"
  check "em dash in a tracked file: $c is read with its -a and blocked" 2 stderr "em dash"
done
run commit-checks.sh "$(pre 'git commit -s -m x >&2 --no-gpg-sign' "$s")"
check "an option after >&2 is still read: --no-gpg-sign is blocked" 2 stderr "signing"
git checkout --quiet -- docs/a.md
for c in 'git commit -s -m x `git add -A`' 'git commit -s -m x --date=`git add -A`now' 'git commit -s -m x --date=$(git add -A)now' 'git commit -s -m x >$(git${IFS}add${IFS}-A)/dev/null' 'git commit -s -m x <(true)' 'git commit -s -m x >(cat)' 'git commit -s -m x --date="$(git add -A)"' 'git commit -s -m x --date=$NOW' 'git${IFS}commit -s -am x' 'git$IFS"commit" -s -am x' 'git$x commit -s -m x' 'git -C $D commit -s -m x'; do
  run commit-checks.sh "$(pre "$c" "$s")"
  check "clean repo: $c is blocked" 2 stderr "$expansion"
done
for c in "git commit -s -F - <<'E'OF${nl}x${nl}EOF${nl}git add -A${nl}E" "git commit -s -F - <<E'OF'${nl}x${nl}EOF" "git commit -s -F - <<\"E\"OF${nl}x${nl}EOF" "git commit -s -F - <<E\\OF${nl}x${nl}EOF" "git commit -s -m x; cat <<'E'OF${nl}x${nl}EOF"; do
  run commit-checks.sh "$(pre "$c" "$s")"
  label=${c//$nl/<newline>}
  check "a here-document delimiter that mixes quoted and plain text is blocked: $label" 2 stderr "here-document delimiter"
done

echo "-- indirection the hook cannot follow is blocked where it can be seen"
for c in "eval 'git commit -s -m x'" 'echo commit -s -am x | xargs git' "bash -c 'git commit -s -am x'" 'sh -c "git commit -s -m x"' "zsh -c 'git c\\ommit -s -m x'" 'git commit-tree HEAD^{tree} -m x' 'git update-ref refs/heads/main HEAD' 'git -c alias.x=commit x -s -am x' 'git config alias.ci commit' 'git config --local alias.ci "commit -a"'; do
  run commit-checks.sh "$(pre "$c" "$s")"
  check "clean repo: $c is blocked" 2 stderr "cannot follow"
done
for c in 'git log --oneline -3' 'git config user.name test' 'git show HEAD --stat' 'echo update the docs'; do
  run commit-checks.sh "$(pre "$c" "$s")"
  check "clean repo: $c passes" 0 stderr ""
done

echo "-- git hooks of the repository can change the commit after this hook"
make_docs "$s"
for h in pre-commit prepare-commit-msg commit-msg post-commit; do
  printf '#!/bin/sh\nexit 0\n' >".git/hooks/$h"
  chmod +x ".git/hooks/$h"
  run commit-checks.sh "$(pre 'git commit -s -m x' "$s")"
  check "an executable $h git hook blocks the commit" 2 stderr "git hook"
  run commit-checks.sh "$(pre 'git commit -s -n -m x' "$s")"
  check "same state with -n: still blocked" 2 stderr "git hook"
  rm ".git/hooks/$h"
done
printf '#!/bin/sh\nexit 0\n' >.git/hooks/pre-commit
run commit-checks.sh "$(pre 'git commit -s -m x' "$s")"
check "a pre-commit file that is not executable does not run, so the commit passes" 0 stderr ""
rm .git/hooks/pre-commit
mkdir -p hooksdir
printf '#!/bin/sh\nexit 0\n' >hooksdir/prepare-commit-msg
chmod +x hooksdir/prepare-commit-msg
git config core.hooksPath hooksdir
run commit-checks.sh "$(pre 'git commit -s -m x' "$s")"
check "an executable hook in core.hooksPath blocks the commit" 2 stderr "git hook"
git config --unset core.hooksPath
mkdir -p "$work/ownerhooks"
printf '#!/bin/sh\nexit 0\n' >"$work/ownerhooks/commit-msg"
chmod +x "$work/ownerhooks/commit-msg"
printf '[core]\n\thooksPath = %s\n' "$work/ownerhooks" >"$work/ownerconfig"
GIT_CONFIG_GLOBAL="$work/ownerconfig"
run commit-checks.sh "$(pre 'git commit -s -m x' "$s")"
check "a core.hooksPath in the user's own git configuration is the owner's setup and is not checked" 0 stderr ""
git config core.hooksPath "$work/ownerhooks"
run commit-checks.sh "$(pre 'git commit -s -m x' "$s")"
check "the same folder set as core.hooksPath in the repository's configuration blocks" 2 stderr "git hook"
git config --unset core.hooksPath
GIT_CONFIG_GLOBAL=/dev/null

echo "-- the scans do not trust repository attributes or file names"
for a in '*.md binary' '*.md -diff' '*.md -text'; do
  make_docs "$s"
  printf '%s\n' "$a" >.gitattributes
  printf 'A dash %s here.\n' "$ed" >docs/n.md
  git add .gitattributes docs/n.md
  run commit-checks.sh "$(pre 'git commit -s -m x' "$s")"
  check ".gitattributes \"$a\" does not hide an em dash" 2 stderr "docs/n.md"
done
make_docs "$s"
printf '*.md binary\n' >.git/info/attributes
printf 'A dash %s here.\n' "$ed" >docs/n.md
git add docs/n.md
run commit-checks.sh "$(pre 'git commit -s -m x' "$s")"
check ".git/info/attributes does not hide an em dash" 2 stderr "docs/n.md"
make_docs "$s"
git config core.bigFileThreshold 1
printf 'A dash %s here.\n' "$ed" >docs/n.md
printf '%s\n' "$ghp" >docs/t.txt
git add docs/n.md docs/t.txt
run commit-checks.sh "$(pre 'git commit -s -m x' "$s")"
check "core.bigFileThreshold=1 does not hide an em dash" 2 stderr "docs/n.md"
git rm --quiet --cached docs/n.md
run commit-checks.sh "$(pre 'git commit -s -m x' "$s")"
check "core.bigFileThreshold=1 does not hide a token" 2 stderr "$material"
for name in "$(printf 'k\303\251.pem')" "$(printf 'k\tx.pem')" 'k"x.pem' '-k.pem' "$(printf 'k\nx.pem')"; do
  make_docs "$s"
  printf '%s\n%s\n' "$pem_generic" "$pem_body" >"docs/$name"
  git add -- "docs/$name"
  run commit-checks.sh "$(pre 'git commit -s -m x' "$s")"
  label=$(printf '%s' "$name" | od -An -c | tr -s ' ')
  check "a private key in a file whose name git quotes is blocked:$label" 2 stderr "$material"
done

echo "-- the real repository is left as it was"
GIT_TRACE="$work/trace" make_docs "$s"
out=
err=$(grep 'git maintenance run' "$work/trace")
grep -q 'built-in: git commit' "$work/trace" && code=0 || code=1
check "the setup commit starts no background git maintenance" 0 stderr ""
err=$(git config --get-regexp '^(maintenance|gc)\.' 2>&1)
code=$?
check "the test repository's configuration leaves git maintenance at its defaults" 1 stderr ""
printf 'New line.\n' >>docs/a.md
snapshot() { git count-objects -v; find . -path ./.git -prune -o -print | sort; cksum <"$(git rev-parse --git-path index)"; }
before=$(snapshot)
run commit-checks.sh "$(pre 'git commit -s -am x' "$s")"
check "git commit -am with a new blob passes" 0 stderr ""
out=
err=
[ "$(snapshot)" = "$before" ] && code=0 || code=1
check "same state: no object, file, or index change in the repository after -a" 0 stderr ""

echo "-- the author is checked for attribution"
run commit-checks.sh "$(pre "git commit -s --author='Claude <noreply@anthropic.com>' -m x" "$s")"
check "an author that is the tool's address is blocked as attribution" 2 stderr "attribution"
run commit-checks.sh "$(pre 'git commit -s --author="$WHO" -m x' "$s")"
check "an author that only the shell can expand is blocked" 2 stderr "$expansion"

echo "-- round 2: only allowlisted git shapes are read; anything else that mentions commit blocks"
make_docs "$s"
printf 'A dash %s here.\n' "$ed" >>docs/a.md
for c in 'git 2>&1 commit -s -am x' 'git >/dev/null commit -s -am x' 'git <&- commit -s -am x' 'git -P commit -s -am x' 'git --paginate commit -s -am x' 'git --no-optional-locks commit -s -am x' 'git -C . 2>&1 commit -s -am x' 'git --version; echo commit' 'git -c core.pager=cat log; git commit -s -am x'; do
  run commit-checks.sh "$(pre "$c" "$s")"
  check "$c is blocked as a git shape the hook does not accept" 2 stderr "cannot prove what runs"
done
git checkout --quiet -- docs/a.md
for c in 'git --no-pager -C . commit -s -m x' 'git -C . --no-pager commit -s -m x' 'git -C . status && echo commit' 'git log --oneline --grep commit'; do
  run commit-checks.sh "$(pre "$c" "$s")"
  check "allowlisted shape: $c passes" 0 stderr ""
done
for c in 'git -c Alias.x=commit x -s -am x' 'git config ALIAS.ci commit' 'git config Alias.ci log' 'git -c ALIAS.y=status y'; do
  run commit-checks.sh "$(pre "$c" "$s")"
  check "alias in any letter case: $c is blocked" 2 stderr "cannot follow"
done
run commit-checks.sh "$(pre 'git commit -s -m "Fix \$(x) parsing"' "$s")"
check "an escaped \$( in double quotes is literal and passes" 0 stderr ""
run commit-checks.sh "$(pre 'git commit -s -m "Fix \`x\` parsing"' "$s")"
check "an escaped backtick in double quotes is literal and passes" 0 stderr ""
run commit-checks.sh "$(pre "git commit -s -m 'Fix \$(x) and \`y\` parsing'" "$s")"
check "\$( and a backtick in single quotes pass" 0 stderr ""
run commit-checks.sh "$(pre 'git commit -s -m "Fix $(x) parsing"' "$s")"
check "a substitution in double quotes blocks" 2 stderr "$expansion"
check "same state: the reason says to use single quotes or -F" 2 stderr "single quotes, or write the message to a file"

echo "-- round 2: the scans read raw staged blobs, not a checkout"
make_docs "$s"
printf '*.txt working-tree-encoding=UTF-16\n' >.gitattributes
printf 'A dash %s here.\n' "$ed" | iconv -f UTF-8 -t UTF-16 >docs/u.txt
git add .gitattributes docs/u.txt
run commit-checks.sh "$(pre 'git commit -s -m x' "$s")"
check "an em dash in a working-tree-encoding UTF-16 file is read from the raw blob" 2 stderr "docs/u.txt"
make_docs "$s"
printf '*.txt working-tree-encoding=UTF-16\n' >.gitattributes
printf 'tok=%s\n' "$ghp" | iconv -f UTF-8 -t UTF-16 >docs/u.txt
git add .gitattributes docs/u.txt
run commit-checks.sh "$(pre 'git commit -s -m x' "$s")"
check "a token in a working-tree-encoding UTF-16 file is read from the raw blob" 2 stderr "$material"
make_docs "$s"
git config filter.hide.smudge "sed s/gh""p_/xxx_/"
git config filter.hide.clean cat
printf '*.txt filter=hide\n' >.gitattributes
printf 'tok=%s\n' "$ghp" >docs/u.txt
git add .gitattributes docs/u.txt
run commit-checks.sh "$(pre 'git commit -s -m x' "$s")"
check "a token behind a smudge filter is read from the raw blob" 2 stderr "$material"
make_docs "$s"
printf '*.md ident\n' >.gitattributes
printf 'A dash %s here.\n' "$ed" >docs/i.md
git add .gitattributes docs/i.md
run commit-checks.sh "$(pre 'git commit -s -m x' "$s")"
check "an em dash in a file with the ident attribute is read from the raw blob" 2 stderr "docs/i.md"
make_docs "$s"
ln -s "$ghp" docs/link
git add docs/link
run commit-checks.sh "$(pre 'git commit -s -m x' "$s")"
check "a token used as a symbolic link target is read" 2 stderr "docs/link"
for kind in "OPENSSH " "RSA " ""; do
  for wrap in 64 76; do
    make_docs "$s"
    printf -- '-----BEGIN %sPRIVATE KEY-----\n%s\n-----END %sPRIVATE KEY-----\n' "$kind" "$pem_body$pem_body" "$kind" | base64 | tr -d '\n' | fold -w "$wrap" >docs/k.b64
    git add docs/k.b64
    run commit-checks.sh "$(pre 'git commit -s -m x' "$s")"
    check "a base64-wrapped '${kind}PRIVATE KEY' folded at $wrap columns is blocked" 2 stderr "$material"
  done
done
make_docs "$s"
printf -- '-----BEGIN CERTIFICATE-----\n%s\n-----END CERTIFICATE-----\n' "$pem_body$pem_body" | base64 | tr -d '\n' | fold -w 64 >docs/c.b64
printf 'The value is base64 and starts with %s, the base64 of a PEM header.\n' "$b64_head" >docs/prose.md
git add docs/c.b64 docs/prose.md
run commit-checks.sh "$(pre 'git commit -s -m x' "$s")"
check "a folded base64 certificate and a prose mention of the base64 PEM prefix pass" 0 stderr ""

echo "-- round 2: any program the repository installs to run inside git commit blocks"
for h in reference-transaction post-index-change pre-auto-gc post-rewrite any-name .hidden; do
  make_docs "$s"
  printf '#!/bin/sh\nexit 0\n' >".git/hooks/$h"
  chmod +x ".git/hooks/$h"
  run commit-checks.sh "$(pre 'git commit -s -m x' "$s")"
  check "an executable .git/hooks/$h blocks the commit" 2 stderr "git hook"
done
make_docs "$s"
chmod +x .git/hooks/*.sample 2>/dev/null
printf '#!/bin/sh\nexit 0\n' >.git/hooks/pre-commit.sample
chmod +x .git/hooks/pre-commit.sample
run commit-checks.sh "$(pre 'git commit -s -m x' "$s")"
check "executable *.sample files do not run, so the commit passes" 0 stderr ""
make_docs "$s"
printf '#!/bin/sh\nexit 0\n' >.git/hooks/pre-commit
chmod +x .git/hooks/pre-commit
git config core.hooksPath ""
run commit-checks.sh "$(pre 'git commit -s -m x' "$s")"
check "an empty core.hooksPath still checks the repository's own hooks folder" 2 stderr "git hook"
make_docs "$s"
mkdir -p hk
printf '#!/bin/sh\nexit 0\n' >hk/pre-commit
chmod +x hk/pre-commit
printf '[core]\n\thooksPath = hk\n' >.git/inc
git config include.path inc
run commit-checks.sh "$(pre 'git commit -s -m x' "$s")"
check "a core.hooksPath from a file the repository includes blocks" 2 stderr "git hook"
git config --unset include.path
git config extensions.worktreeConfig true
git config --worktree core.hooksPath ./hk/
run commit-checks.sh "$(pre 'git commit -s -m x' "$s")"
check "a core.hooksPath in the worktree configuration blocks" 2 stderr "git hook"
git config --worktree --unset core.hooksPath
export GIT_CONFIG_COUNT=1 GIT_CONFIG_KEY_0=core.hooksPath GIT_CONFIG_VALUE_0="$s/hk"
run commit-checks.sh "$(pre 'git commit -s -m x' "$s")"
check "a core.hooksPath from the environment blocks" 2 stderr "git hook"
unset GIT_CONFIG_COUNT GIT_CONFIG_KEY_0 GIT_CONFIG_VALUE_0
make_docs "$s"
git config core.fsmonitor "$s/fsm.sh"
run commit-checks.sh "$(pre 'git commit -s -m x' "$s")"
check "a core.fsmonitor command in the repository's configuration blocks" 2 stderr "core.fsmonitor"
git config core.fsmonitor false
run commit-checks.sh "$(pre 'git commit -s -m x' "$s")"
check "core.fsmonitor false passes" 0 stderr ""

echo "-- final round: dashed git programs and hooks defined in configuration"
make_docs "$s"
printf 'A dash %s here.\n' "$ed" >>docs/a.md
for c in '"$(git --exec-path)/git-commit" -s -am x' '/usr/libexec/git-core/git-commit -s -am x' './git-core/git-commit -s -am x' 'git-commit -s -am x' "'git-commit' -s -am x" '"/opt/git/libexec/git-core/git-commit" -s -am x' 'cd /tmp && git-commit -s -am x'; do
  run commit-checks.sh "$(pre "$c" "$s")"
  check "a dashed git program is blocked: $c" 2 stderr "dashed git program"
done
git checkout --quiet -- docs/a.md
for c in 'ls git-notes.md' 'cat docs/git-notes.md && git status'; do
  run commit-checks.sh "$(pre "$c" "$s")"
  check "a git- file name in a command that does not mention commit passes: $c" 0 stderr ""
done
make_docs "$s"
git config hook.stage.command 'git add -A'
git config hook.stage.event pre-commit
run commit-checks.sh "$(pre 'git commit -s -m x' "$s")"
check "a hook defined in the repository's configuration blocks" 2 stderr "hook.stage.command"
make_docs "$s"
git config Hook.Mixed.command true
run commit-checks.sh "$(pre 'git commit -s -m x' "$s")"
check "a configured hook with a mixed-case section name blocks" 2 stderr "configuration defines a git hook"
make_docs "$s"
git config hook.only.event pre-commit
run commit-checks.sh "$(pre 'git commit -s -m x' "$s")"
check "a hook event with no command defines no hook and passes" 0 stderr ""
make_docs "$s"
git config extensions.worktreeConfig true
git config --worktree hook.wt.command true
run commit-checks.sh "$(pre 'git commit -s -m x' "$s")"
check "a hook defined in the worktree configuration blocks" 2 stderr "configuration defines a git hook"
make_docs "$s"
printf '[hook "inc"]\n\tcommand = true\n' >.git/inc
git config include.path inc
run commit-checks.sh "$(pre 'git commit -s -m x' "$s")"
check "a hook defined in a file the repository includes blocks" 2 stderr "configuration defines a git hook"
make_docs "$s"
printf '[hook "incif"]\n\tcommand = true\n' >.git/inc
git config "includeIf.gitdir:$s/.git.path" inc
run commit-checks.sh "$(pre 'git commit -s -m x' "$s")"
check "a hook defined in a file the repository includes conditionally blocks" 2 stderr "configuration defines a git hook"
make_docs "$s"
export GIT_CONFIG_COUNT=1 GIT_CONFIG_KEY_0=hook.env.command GIT_CONFIG_VALUE_0=true
run commit-checks.sh "$(pre 'git commit -s -m x' "$s")"
check "a hook defined through GIT_CONFIG_* in the environment blocks" 2 stderr "configuration defines a git hook"
unset GIT_CONFIG_COUNT GIT_CONFIG_KEY_0 GIT_CONFIG_VALUE_0
run commit-checks.sh "$(pre 'git -c hook.cl.command=true -c hook.cl.event=pre-commit commit -s -m x' "$s")"
check "a hook defined with -c on the command line blocks" 2 stderr "cannot prove what runs"
printf '[hook "owner"]\n\tcommand = true\n\tevent = pre-commit\n' >"$work/ownerhookconfig"
GIT_CONFIG_GLOBAL="$work/ownerhookconfig"
run commit-checks.sh "$(pre 'git commit -s -m x' "$s")"
check "a hook defined in the user's own git configuration is the owner's setup and is not checked" 0 stderr ""
GIT_CONFIG_GLOBAL=/dev/null
make_docs "$s"
printf '#!/bin/sh\nexit 0\n' >.git/hooks/pre-commit
chmod +x .git/hooks/pre-commit
git config core.hooksPath ""
run commit-checks.sh "$(pre 'git commit -s -m x' "$s")"
check "empty core.hooksPath: the block says why and how to clear it" 2 stderr "core.hooksPath is set to an empty value"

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
check "staged code unformatted, working tree formatted: blocked" 2 stderr "cargo fmt --all --check"
check "same state: the reason says to stage the formatted result" 2 stderr "stage the result with \`git add\`"
check "same state: the output names the repository, not the temporary folder" 2 stderr "$crate/src/a.rs"
check_tmp_empty "same state: the temporary folder is removed after a cargo block"
run commit-checks.sh "$(pre 'git commit -s -am x' "$crate")"
check "same state: git commit -am stores the formatted file and passes" 0 stderr ""
make_crate "$crate"
printf 'pub fn two() -> u8 {\n    missing()\n}\n' >>src/a.rs
git add src/a.rs
run commit-checks.sh "$(pre 'git commit -s -m x' "$crate")"
check "crate that does not compile: blocked" 2 stderr "cargo check --workspace --all-targets --locked"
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
check "a commit that adds Cargo.toml turns the cargo checks on" 2 stderr "cargo fmt --all --check"

make_docs "$s"
mkdir -p src crates/m/src
printf '[package]\nname = "root"\nversion = "0.0.0"\nedition = "2021"\n\n[workspace]\nmembers = ["crates/m"]\n' >Cargo.toml
printf '/target\n' >.gitignore
printf 'pub fn r() {}\n' >src/lib.rs
printf '[package]\nname = "m"\nversion = "0.0.0"\nedition = "2021"\n' >crates/m/Cargo.toml
printf 'pub fn m() -> u8 {\n    missing()\n}\n' >crates/m/src/lib.rs
cargo generate-lockfile --quiet --offline 2>/dev/null || cargo generate-lockfile --quiet
git add -A
before=$(snapshot)
run commit-checks.sh "$(pre 'git commit -s -m x' "$s")"
check "root package with a broken member crate: blocked by cargo check --workspace" 2 stderr "cargo check --workspace --all-targets --locked"
out=
err=
[ "$(snapshot)" = "$before" ] && code=0 || code=1
check "same state: the build leaves no target folder or other file in the repository" 0 stderr ""
printf 'pub fn  m()->u8{1}\n' >crates/m/src/lib.rs
git add -A
run commit-checks.sh "$(pre 'git commit -s -m x' "$s")"
check "root package with an unformatted member crate: blocked by cargo fmt --all" 2 stderr "cargo fmt --all --check"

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
# CPU seconds (user plus system, the hook's child processes included), not wall time, so other work on a loaded machine does not count toward the hook's cost.
TIMEFORMAT='%U %S'
# fastest <command>: the smallest CPU time of three runs of the hook on the command, in $fastest.
fastest() {
  fastest=
  for _ in 1 2 3; do
    { time run commit-checks.sh "$(pre "$1" "$clean")"; } 2>"$work/time"
    fastest=$(awk -v a="$fastest" '{ b = $1 + $2 } END { print (a == "" || b < a + 0) ? b : a }' "$work/time")
  done
}
# timed <name> <n> <make>: "<make> n" prints a command that is not a commit. Its CPU cost is compared with its cost at a quarter of the length. Linear cost gives at most 4 times; quadratic cost gives about 16 times, so the limit is 8 times plus 0.1 seconds of clock granularity. The hook must also use under 10 CPU seconds.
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
# A cargo that logs each call and then runs the real cargo, so a check that passes still shows that it ran.
cargobin="$work/cargobin"
mkdir -p "$cargobin"
cat >"$cargobin/cargo" <<EOF
#!/bin/sh
printf '%s\n' "\$*" >>"$work/cargo.log"
exec "$(command -v cargo)" "\$@"
EOF
chmod +x "$cargobin/cargo"
# A cargo that never finishes, for the deadline.
slowbin="$work/slowbin"
mkdir -p "$slowbin"
printf '#!/bin/sh\nexec sleep 30\n' >"$slowbin/cargo"
chmod +x "$slowbin/cargo"
logged() {
  out=
  err=$(cat "$work/cargo.log" 2>/dev/null)
  case "$nl$err$nl" in *"$nl$1$nl"*) code=0 ;; *) code=1 ;; esac
}

make_ws b-fails
run stop-checks.sh "$(stop false)"
check "no change against origin/main: nothing runs" 0 stdout ""
printf 'notes\n' >README.md
run stop-checks.sh "$(stop false)"
check "change to a file outside every package: nothing runs" 0 stdout ""
printf '// changed\n' >>crates/a/src/lib.rs
run stop-checks.sh "$(stop false)"
check "change to crate a: every crate's tests run, so b's failing test blocks" 0 stdout "cargo test --workspace --locked"
check "same state: the stop is blocked" 0 stdout '"decision": "block"'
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
check "same state: the block is also given as JSON on stdout" 2 stdout '"decision": "block"'

make_ws b-fails
printf 'pub fn two() -> u8 {\n    2\n}\n' >crates/b/src/extra.rs
run stop-checks.sh "$(stop false)"
check "an untracked file in crate b: the tests run" 0 stdout "cargo test --workspace --locked"

make_ws b-fails
printf '// changed\n' >>crates/b/src/lib.rs
git add -A
git -c commit.gpgsign=false commit --quiet -m change
run stop-checks.sh "$(stop false)"
check "a committed change to crate b, clean working tree: found against the merge base" 0 stdout "cargo test --workspace --locked"

make_ws b-fails
git update-index --add --cacheinfo "160000,1111111111111111111111111111111111111111,crates/a/sub"
mkdir crates/a/sub
git -c commit.gpgsign=false commit --quiet -m change
printf '[submodule "sub"]\n\tpath = crates/a/sub\n\turl = ./sub\n\tignore = all\n' >.gitmodules
run stop-checks.sh "$(stop false)"
check "a gitlink added in crate a that .gitmodules says to ignore still counts as changed: the tests run" 0 stdout "cargo test --workspace --locked"
# The same with a gitlink that the base already holds, then moved or removed by the change under test.
for change in moved removed; do
  make_ws b-fails
  git update-index --add --cacheinfo "160000,1111111111111111111111111111111111111111,crates/a/sub"
  mkdir crates/a/sub
  base_commit
  if [ "$change" = moved ]; then
    git update-index --cacheinfo "160000,2222222222222222222222222222222222222222,crates/a/sub"
  else
    git update-index --force-remove crates/a/sub
    rmdir crates/a/sub
  fi
  git -c commit.gpgsign=false commit --quiet -m change
  printf '[submodule "sub"]\n\tpath = crates/a/sub\n\turl = ./sub\n\tignore = all\n' >.gitmodules
  run stop-checks.sh "$(stop false)"
  check "a gitlink $change in crate a that .gitmodules says to ignore still counts as changed: the tests run" 0 stdout "cargo test --workspace --locked"
done

# Cargo.lock changes by mode only, since --locked refuses a lock file whose text differs from the one cargo writes.
for f in Cargo.toml Cargo.lock .cargo/config.toml tools/x.rs clippy.toml rustfmt.toml; do
  make_ws b-fails
  mkdir -p "$(dirname "$f")"
  if [ "$f" = Cargo.lock ]; then chmod +x "$f"; else printf '\n' >>"$f"; fi
  run stop-checks.sh "$(stop false)"
  check "change to $f: the tests run" 0 stdout "cargo test --workspace --locked"
done

make_ws b-passes
printf 'bad\n' >crates/a/data.txt
run stop-checks.sh "$(stop false)"
check "a data file that a test of crate a reads: the tests run and the stop is blocked" 0 stdout "cargo test --workspace --locked"
make_ws b-passes
printf 'pub fn one() -> u8 {\n    5\n}\n\npub fn flag() -> u8 {\n    1\n}\n' >crates/b/src/lib.rs
run stop-checks.sh "$(stop false)"
check "a change to crate b that breaks the tests of crate a, which depends on it: blocked" 0 stdout "cargo test --workspace --locked"
make_ws b-passes
printf 'notes\n' >crates/b/NOTES.md
rm -f "$work/cargo.log"
hook_path="$cargobin:$PATH"
run stop-checks.sh "$(stop false)"
check "a text file inside crate b, everything passes: nothing to report" 0 stdout ""
logged "test --workspace --locked"
check "same state: the tests ran" 0 stderr "test --workspace --locked"

make_ws b-passes
printf 'pub fn three() -> u8 {\n    let unused = 3;\n    3\n}\n' >>crates/a/src/lib.rs
run stop-checks.sh "$(stop false)"
check "clippy warning in crate a: blocked" 0 stdout "cargo clippy --workspace --all-targets --locked -- -D warnings"

make_crate "$crate"
printf 'pub fn two() -> u8 {\n    let unused = 3;\n    2\n}\n' >>src/b.rs
run stop-checks.sh "$(stop false "$crate")"
check "single package at the root: clippy runs on it" 0 stdout "cargo clippy"
make_crate "$crate"
printf '// changed\n' >>src/b.rs
rm -f "$work/cargo.log"
run stop-checks.sh "$(stop false "$crate")"
check "single package at the root, passing change: nothing to report" 0 stdout ""
logged "clippy --workspace --all-targets --locked -- -D warnings"
check "same state: clippy ran" 0 stderr "clippy"
logged "test --workspace --locked"
check "same state: the tests ran" 0 stderr "test --workspace --locked"

make_docs "$s"
printf 'fn broken( {\n' >broken.rs
rm -f "$work/cargo.log"
run stop-checks.sh "$(stop false "$s")"
check "no Cargo.toml: a broken Rust file is not checked, the stop hook is inert" 0 stdout ""
out=
err=
[ ! -f "$work/cargo.log" ] && code=0 || code=1
check "same state: cargo never ran" 0 stderr ""
hook_path=

make_ws b-passes
git update-ref -d refs/remotes/origin/main
printf '// changed\n' >>crates/a/src/lib.rs
run stop-checks.sh "$(stop false)"
check "no origin/main to compare with: blocked" 2 stderr "origin/main"
check "same state: the block is also given as JSON on stdout" 2 stdout '"decision": "block"'
run stop-checks.sh "$(stop true)"
check "same state with stop_hook_active true: stop is allowed with a message" 0 stdout '"systemMessage"'

echo "-- the stop hook ends within its own deadline, below the timeout in the settings"
make_ws b-passes
printf '// changed\n' >>crates/a/src/lib.rs
hook_path="$slowbin:$PATH"
hook_arg=2
SECONDS=0
run stop-checks.sh "$(stop false)"
took=$SECONDS
check "a check that runs past the deadline blocks the stop" 0 stdout "did not finish within 2 seconds"
check "same state: as a decision" 0 stdout '"decision": "block"'
out=
err="took $took seconds"
[ "$took" -lt 20 ] && code=0 || code=1
check "same state: the hook stopped the check instead of waiting for it" 0 stderr "took"
run stop-checks.sh "$(stop true)"
check "same state with stop_hook_active true: stop is allowed with a message" 0 stdout '"systemMessage"'
hook_arg=abc
run stop-checks.sh "$(stop false)"
check "a deadline that is not a number blocks" 2 stderr "deadline"
hook_path=
hook_arg=

echo "-- round 2: a file moved out of a package, and the process group at the deadline"
make_ws b-passes
mkdir -p docs
git mv crates/a/data.txt docs/data.txt
run stop-checks.sh "$(stop false)"
check "a staged git mv of a data file out of crate a still runs the checks, which fail" 0 stdout '"decision": "block"'
treebin="$work/treebin"
mkdir -p "$treebin"
printf '#!/bin/sh\nsleep 37 &\nsleep 38 &\nwait\n' >"$treebin/cargo"
chmod +x "$treebin/cargo"
make_ws b-passes
printf '// changed\n' >>crates/a/src/lib.rs
hook_path="$treebin:$PATH"
hook_arg=2
run stop-checks.sh "$(stop false)"
check "a check whose children outlive it is stopped at the deadline" 0 stdout "did not finish within 2 seconds"
sleep 1
out=
err=$(pgrep -f 'sleep 3[78]' 2>/dev/null)
[ -z "$err" ] && code=0 || code=1
check "same state: no child process of the check survives the hook" 0 stderr ""
pkill -f 'sleep 3[78]' 2>/dev/null
hook_path=
hook_arg=

echo "-- a stop hook that fails blocks by itself, since onFailure has no effect on Stop"
run stop-checks.sh 'not json'
check "input that is not JSON: blocked" 2 stderr "cannot read its input"
check "same state: the block is also given as JSON on stdout" 2 stdout '"decision": "block"'
run_nojq stop-checks.sh "$(stop false)"
check "no jq: blocked" 2 stderr "needs jq"
check "same state: the block is also given as JSON on stdout" 2 stdout '"decision": "block"'
run_nojq stop-checks.sh "$(stop true)"
check "no jq with stop_hook_active true: stop is allowed with a message" 0 stdout '"systemMessage"'

echo
if [ "$failures" -eq 0 ]; then
  echo "All $passes hook cases passed."
else
  echo "$failures of $((passes + failures)) hook cases failed."
  exit 1
fi

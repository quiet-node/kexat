#!/bin/bash
# Checks parts of run.sh and admin-other-user.sh with stub programs, as an ordinary user, in a temporary folder.
# It generates no value, starts no target and needs no guest: ./test-scripts.sh
# shellcheck disable=SC2016 # quoted patterns are literal
set -u
cd "$(dirname "$0")" || exit 2
tmp=$(mktemp -d) || exit 2
trap 'rm -rf "$tmp"' EXIT
failures=0

check() { # description, status of the test
    if [ "$2" = 0 ]; then
        echo "ok: $1"
    else
        echo "FAILED: $1"
        failures=$((failures + 1))
    fi
}

part() { # first line pattern, last line pattern, script
    sed -n "/$1/,/$2/p" "$3"
}

mkdir "$tmp/bin"
export OUT="$tmp" BIN="$tmp/bin" PIDS=""

{
    echo 'cleanup() { : >"$OUT/cleaned"; }'
    part '^main() {' "trap 'exit 130'" run.sh
    part '^    echo "raw output' '^exit ' run.sh
} >"$tmp/part.sh"
/bin/bash "$tmp/part.sh" >/dev/null
[ -e "$tmp/cleaned" ]
check "run.sh ends its child programs when it finishes" $?

printf 'live a 11 c a\nlive b 12 c b\nlive d 13 c d\n' >"$tmp/session"
printf '#!/bin/sh\necho "OBSERVED | case=$3"\n[ "$3" != b ]\n' >"$tmp/bin/probe"
chmod +x "$tmp/bin/probe"
sed -n '/^while read/,$p' admin-other-user.sh >"$tmp/part.sh"
/bin/bash "$tmp/part.sh" >"$tmp/other-user.txt"
{ part '^other_user() {' '^}' run.sh; echo other_user; } >"$tmp/part.sh"
HERE=. /bin/bash "$tmp/part.sh" </dev/null >"$tmp/shown.txt"
grep -q 'case=a' "$tmp/shown.txt" && grep -q 'case=d' "$tmp/shown.txt"
check "one failed probe keeps the results of the other cases" $?
grep -q 'INCONCLUSIVE | case=b reader=nobody' "$tmp/shown.txt"
check "a failed probe is reported as INCONCLUSIVE for its case" $?

folder_check() { # folder
    { sed -n '/^OUT=/,/^\[ -s/p' admin-other-user.sh | sed '$d'; echo 'echo accepted'; } >"$tmp/part.sh"
    /bin/bash "$tmp/part.sh" "$1" | grep -q accepted
}
! folder_check /Users/a/invalid.kexat.spike.tm-sp-27.x/../../Shared/evil
check "the root script refuses a path that leads out of the spike's folder" $?
{ grep '^\[\[ \$OUT =~' admin-other-user.sh; echo 'echo accepted'; } >"$tmp/part.sh"
OUT=/Users/a/invalid.kexat.spike.tm-sp-27.Ab12Cd /bin/bash "$tmp/part.sh" | grep -q accepted
check "the root script accepts the folder run.sh makes" $?
! OUT=/Users/a/invalid.kexat.spike.tm-sp-27.x/y /bin/bash "$tmp/part.sh" | grep -q accepted
check "the root script refuses a folder below the spike's folder" $?

printf '#!/bin/sh\necho "PROBE $*"\n' >"$tmp/bin/probe"
: >"$tmp/session"
touch "$tmp/plain.env" "$tmp/plain.stdin"
echo '3 held held' >"$tmp/plain.status"
echo '4 held not-held' >"$tmp/plain-gc.status"
{
    echo 'launch() { :; }'
    part '^wait_for_file() {' '^}' run.sh
    part '^read_status() {' '^}' run.sh
    part '^probe_live() {' '^}' run.sh
    part '^parent_and_grandchild() {' '^}' run.sh
    part '^inherited() {' '^}' run.sh
    echo 'parent_and_grandchild plain x'
} >"$tmp/part.sh"
/bin/bash "$tmp/part.sh" >"$tmp/shown.txt"
grep -q 'PROBE live plain .*env=.*stdin=' "$tmp/shown.txt" && grep -q 'PROBE live plain-grandchild .*env=' "$tmp/shown.txt"
check "the child is probed for both values and the grandchild for the environment value" $?
! grep -q 'PROBE live plain-grandchild .*stdin=' "$tmp/shown.txt"
check "the grandchild is not probed for a value it never held" $?
sed -n '/^while read/,$p' admin-other-user.sh >"$tmp/part.sh"
/bin/bash "$tmp/part.sh" >"$tmp/shown.txt"
grep -q 'PROBE --as-nobody live plain-grandchild .*env=' "$tmp/shown.txt" && ! grep -q 'plain-grandchild .*stdin=' "$tmp/shown.txt"
check "the other-user part does not probe the grandchild for it either" $?

{ echo 'stop() { echo "$1"; exit 2; }'; grep 'SSH_CONNECTION' run.sh; echo 'echo accepted'; } >"$tmp/part.sh"
! SSH_CONNECTION="192.0.2.1 1 192.0.2.2 22" /bin/bash "$tmp/part.sh" | grep -q accepted
check "run.sh refuses a remote login" $?
env -u SSH_CONNECTION /bin/bash "$tmp/part.sh" | grep -q accepted
check "run.sh accepts a local Terminal" $?

[ "$failures" = 0 ]

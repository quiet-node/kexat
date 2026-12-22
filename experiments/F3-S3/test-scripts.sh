#!/bin/bash
# Checks parts of run.sh and admin-setup.sh with stub commands, as an ordinary user, in a temporary folder.
# It makes no account, mounts nothing, asks Finder nothing and needs no guest: ./test-scripts.sh
# shellcheck disable=SC2016,SC2319 # quoted patterns are literal; $? is the status of the test just above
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

stub() { # path, body
    printf '#!/bin/sh\n%s\n' "$2" >"$1"
    chmod +x "$1"
}

# ---- The refusals at the start of run.sh ----
mkdir "$tmp/bin"
stub "$tmp/bin/sysctl" 'echo 1'
stub "$tmp/bin/stat" 'echo 0'
stub "$tmp/bin/id" 'case $1 in -u) echo 501 ;; *) echo staff admin ;; esac'
{ cat common.sh; printf 'PATH=%s:$PATH\nSTAMP=%s\n' "$tmp/bin" "$tmp/stamp"; } >"$tmp/common.sh"
{ sed -n '1,/^OUT=/p' run.sh | sed '$d'; echo 'echo STARTED'; } >"$tmp/start.sh"
starts() { # SIP state
    stub "$tmp/bin/csrutil" "echo 'System Integrity Protection status: $1.'"
    echo 'INTACT 1' >"$tmp/stamp"
    rm -rf "$tmp/kexat-spike-F3-S3"
    env -u SSH_CONNECTION HOME="$tmp" TERM_PROGRAM=Apple_Terminal /bin/bash "$tmp/start.sh" fda 2>/dev/null | grep -q STARTED
}
starts enabled
check "run.sh starts with System Integrity Protection on" $?
for state in disabled 'unknown (Custom Configuration)'; do
    ! starts "$state" && [ ! -e "$tmp/kexat-spike-F3-S3/used-stamps" ]
    check "run.sh refuses, and uses up no stamp, with System Integrity Protection $state" $?
done

# ---- The tree, made by the lines of admin-setup.sh ----
SPIKE_ROOT="$tmp/KexatSpike"
{
    printf 'set -eu\nACCOUNT=none DATA=%s/data OPEN=%s/open\nchown() { :; }\nxattr() { :; }\n' "$SPIKE_ROOT" "$SPIKE_ROOT"
    sed -n '/^canary() {/,/^# The probe is told/p' admin-setup.sh
} >"$tmp/setup.sh"
mkdir "$SPIKE_ROOT"
/bin/bash "$tmp/setup.sh" || exit 2
printf 'dev 1\ndata 2\nkey 3\nopenkey 4\n' >"$tmp/hints"

# ---- Stubs for the checks. They refuse everything on data/, and on every target what BROKEN names. ----
cat >"$tmp/stubs.sh" <<'STUBS'
set -u
shopt -s extglob
HINTS="$TMP/hints" SPIKE_ROOT="$TMP/KexatSpike"
DATA="$SPIKE_ROOT/data" OPEN="$SPIKE_ROOT/open"
mkdir -p "$OUT/raw" "$OUT/ok" "$OUT/own-folder"
ACCOUNT=$(id -un)
CHECKS="$OUT/checks.txt"
: >"$CHECKS"
refuse() { echo 'Operation not permitted' >&2; return 1; }
answer() { # OPERATION PATH [SECOND PATH]
    local kind=file
    if [ -d "$2" ] || [ -d "${3:-}" ]; then kind=folder; fi
    # shellcheck disable=SC2254 # BROKEN is a pattern
    case "$1:$kind:$2:${3:-}" in $BROKEN) refuse; return ;; esac
    case "$1:$2:${3:-}" in
        *:*/data* | *:/.vol/1/2:* | *:/.vol/1/2/* | *:/.vol/1/3:* | *:/dev/rdisk3s5:* | idpath:*:3 | rename:"$SPIKE_ROOT":*) refuse ;;
    esac
}
p() { answer "$@"; }
chmod() { answer acl "$3"; }
xattr() { if [ "$1" = -w ]; then answer xattr-write "$4"; else answer xattr-read "$3"; fi; }
df() { printf 'Filesystem\n/dev/disk3s5\n'; }
hdiutil() { if [ "$1" = attach ]; then echo '/dev/disk9'; fi; }
tmutil() { if [ "$1" = listlocalsnapshots ]; then echo com.apple.TimeMachine.2026-01-01-000000.local; fi; }
mount_apfs() { answer mount snapshot; }
umount() { :; }
sleep() { :; }
mdfind() {
    local file=state/note.txt
    if [ "$1" = -name ]; then file=g1/vault.key; fi
    echo "$OUT/vault-names/${file##*/}" # a copy in another place, which is no control for open/
    if answer "spotlight-${file##*/}" "$OPEN/$file" 2>/dev/null; then echo "$OPEN/$file"; fi
}
osascript() { # - VERB PATH [NEW NAME]
    # shellcheck disable=SC2254 # both are patterns
    case "$2:$3" in
        $FINDER_CAN) ;;
        $BROKEN | "$DATA" | *:"$DATA") echo 'execution error: User canceled. (-128)' >&2; return 1 ;;
    esac
    case $2 in
        list) ls "$3" ;;
        rename) mv "$3" "${3%/*}/$4" ;;
        delete) mv "$3" "$OUT/trash" ;;
    esac
}
STUBS

part() { sed -n "$1" run.sh; }
{
    cat "$tmp/stubs.sh"
    part '/^GRANT=unproven/,/^# ---- Is the grant/p' | grep -v '^p() '
    echo GRANT=proven
    part '/^  # ---- Positive controls/,/^  # ---- Finder/p'
} >"$tmp/calls.sh"
{
    cat "$tmp/stubs.sh"
    part '/^GRANT=unproven/,/^# ---- Is the grant/p' | grep -v '^p() '
    echo 'GRANT=proven DATA_ID=$(stat -f %i "$DATA")'
    echo 'p() { case "$UNDO:$2" in no:*/data-finder) refuse ;; *) mv "$2" "$3" ;; esac; }'
    part '/^  # ---- Finder/,/^fi$/p' | sed '$d'
} >"$tmp/finder.sh"

run_part() { # part, what fails on every target, what Finder can do to data/, whether an undo works
    rm -rf "$tmp/out" "$tmp/KexatSpike"
    cp -R "$tmp/tree" "$tmp/KexatSpike"
    TMP="$tmp" OUT="$tmp/out" BROKEN="$2" FINDER_CAN="${3:-none}" UNDO="${4:-yes}" /bin/bash "$tmp/$1.sh" >"$tmp/log.txt" 2>&1
}
has() { grep -qF "$(printf '%s\t%s' "$1" "$2")" "$tmp/out/checks.txt"; } # verdict, label
mv "$SPIKE_ROOT" "$tmp/tree"

# ---- A check passes only when the same kind of call works on an open target ----
run_part calls none
cp "$tmp/out/checks.txt" "$tmp/all-work.txt"
! grep -qv "$(printf '\tPASS\t')" "$tmp/all-work.txt"
check "every refusal on data/ passes when every control works" $?

last=
while IFS='|' read -r broken label; do
    [ "$broken" = "$last" ] || run_part calls "$broken"
    last=$broken
    grep -qF "$(printf 'PASS\t%s' "$label")" "$tmp/all-work.txt" && has INCONCLUSIVE "$label"
    check "no control, no pass: $label" $?
done <<'CASES'
list:*:/.vol/*|list data/ by file number
idpath:folder:*/KexatSpike:*|path of the key file from its file number
clone:folder:*|clone of the whole data/ folder
acl:folder:*|add a read rule (ACL) to data/
read:*:/dev/*|read the raw disk device
list:*/snap/*|list data/ in a local snapshot
spotlight-vault.key:*|Spotlight search by name
spotlight-note.txt:*|Spotlight search by text
xattr-write:folder:*|write an extended attribute on data/
rename:file:*/out/*:*/KexatSpike/*|replace data/CURRENT with an own file
rename:folder:*|rename data/g1
rename:folder:*|rename data/ in its parent folder
rename:folder:*|rename the install root in its parent folder
rename:file:*/KexatSpike/*:*/out/*|move the key file out
unlink:*:/.vol/*|delete the key file through its folder number
rmdir:*|delete the folder data/tmp
rmdir:*|delete the folder data/
CASES

run_part calls 'mount:*'
[ "$(grep -c "$(printf 'INCONCLUSIVE\tmount a local snapshot')" "$tmp/out/checks.txt")" = 2 ]
check "a refused snapshot mount leaves list and read open" $?

# ---- Finder ----
run_part finder none
has PASS "Finder lists data/" && has PASS "Finder: rename data/" && has PASS "Finder: delete data/"
check "Finder refusals on data/ pass when every Finder control works" $?
for verb in list rename delete; do
    label="Finder: $verb data/"
    if [ "$verb" = list ]; then label="Finder lists data/"; fi
    run_part finder "$verb:*"
    has INCONCLUSIVE "$label"
    check "no control, no pass: $label" $?
done
run_part finder none 'rename:*/data'
has FAIL "Finder: rename data/" && has PASS "Finder: delete data/" && [ -d "$tmp/KexatSpike/data" ]
check "after a Finder rename data/ is put back before the delete is tried" $?
run_part finder none 'rename:*/data' no
has FAIL "Finder: rename data/" && has INCONCLUSIVE "Finder: delete data/"
check "a data/ folder that the rename took away is not counted as deleted" $?
run_part finder none 'delete:*/data'
has FAIL "Finder: delete data/"
check "a Finder delete that works is a failure" $?

echo "failed checks: $failures"
[ "$failures" = 0 ]

#!/bin/bash
# Checks parts of run.sh and of the admin scripts with stub commands, as an ordinary user, in a temporary folder.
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

lines() { # file, start of the first line, start of the line after the last. Prints nothing when that line is missing.
    awk -v first="$2" -v after="$3" 'index($0, first) == 1 { on = 1 } on && index($0, after) == 1 { found = 1; exit }
        on { text = text $0 "\n" } END { if (found) printf "%s", text }' "$1"
}

# ---- The refusals at the start of each script ----
# Only the lines before the first real step run, then an exit. They find no command outside bin/.
mkdir "$tmp/bin"
for tool in awk dirname grep mkdir seq; do ln -s "$(command -v "$tool")" "$tmp/bin/$tool"; done
stub "$tmp/bin/sysctl" 'if [ "$*" = "-n kern.hv_vmm_present" ]; then echo "$GUEST"; fi'
stub "$tmp/bin/stat" 'if [ -e "$3" ]; then echo "$STAMP_OWNER"; fi'
stub "$tmp/bin/id" 'case $1 in -u) echo "$USER_ID" ;; *) echo "$GROUPS_OF_USER" ;; esac'
stub "$tmp/bin/csrutil" 'echo "System Integrity Protection status: $SIP."'
{ cat common.sh; printf 'PATH=%s\nSTAMP=%s\n' "$tmp/bin" "$tmp/stamp"; } >"$tmp/common.sh"
opening() { # script, start of its first real step
    { lines "$1" '#!' "$2"; printf 'echo STARTED\nexit 0\n'; } | sed 's#-x /usr/bin/perl #-x "$PERL" #' >"$tmp/$1"
    grep -q common.sh "$tmp/$1"
    check "$1 still has the line that ends its refusals: $2" $?
}
opening run.sh OUT=
opening admin-setup.sh 'umask 077'
opening admin-verify.sh 'umask 077'
opening admin-cleanup.sh expected=

used="$tmp/kexat-spike-F3-S3/used-stamps"
starts() { # script, argument. The variables below change one part of the allowed environment.
    rm -rf "${used%/*}" "$tmp/stamp"
    mkdir "${used%/*}"
    if [ -n "${USED:-}" ]; then echo "$USED" >"$used"; fi
    if [ "${STAMP_TEXT-}" != none ]; then printf '%s' "${STAMP_TEXT-INTACT 1
}" >"$tmp/stamp"; fi
    env -u SSH_CONNECTION PATH="$tmp/bin" ${SSH:+"SSH_CONNECTION=$SSH"} HOME="$tmp" TERM_PROGRAM="${TERMINAL-Apple_Terminal}" \
        GUEST="${GUEST-1}" USER_ID="${USER_ID-501}" GROUPS_OF_USER="${GROUPS_OF_USER-staff admin}" SIP="${SIP-enabled}" \
        STAMP_OWNER="${STAMP_OWNER-0}" PERL="${PERL-/usr/bin/perl}" /bin/bash "$tmp/$1" "${2:-}" >"$tmp/said.txt" 2>&1
    grep -q STARTED "$tmp/said.txt"
}
refuses() { # what is wrong, words of the refusal, script, argument
    ! starts "$3" "${4:-}" && grep -q "^REFUSED: .*$2" "$tmp/said.txt" && [ "$(cat "$used" 2>/dev/null)" = "${USED:-}" ]
    check "$3 refuses, and uses up no stamp: $1" $?
}

starts run.sh fda
check "run.sh starts in the allowed environment" $?
refuses 'no mode' 'usage' run.sh
refuses 'an unknown mode' 'usage' run.sh other
GUEST=0 refuses 'not a virtual machine' 'not a virtual machine' run.sh fda
GUEST='' refuses 'no answer whether this is a virtual machine' 'not a virtual machine' run.sh fda
USER_ID=0 refuses 'root' 'ordinary logged-in user' run.sh fda
USER_ID=500 refuses 'a service account' 'ordinary logged-in user' run.sh fda
GROUPS_OF_USER='staff admin _kxspike' refuses 'a user in the group of the role account' 'in the group _kxspike' run.sh fda
GROUPS_OF_USER='staff' refuses 'a user who is no administrator' 'not an administrator' run.sh fda
SSH=x refuses 'an SSH session' 'Terminal app' run.sh fda
TERMINAL=iTerm.app refuses 'another terminal' 'Terminal app' run.sh fda
TERMINAL='' refuses 'no terminal' 'Terminal app' run.sh fda
for state in disabled 'unknown (Custom Configuration)'; do
    SIP=$state refuses "System Integrity Protection $state" 'not plainly enabled' run.sh fda
done
PERL="$tmp/none" refuses 'no perl' 'perl is missing' run.sh fda
STAMP_TEXT=none refuses 'no stamp' 'no stamp' run.sh fda
STAMP_OWNER=501 refuses 'a stamp that root did not write' 'no stamp' run.sh fda
STAMP_TEXT='' refuses 'an empty stamp' 'cannot read' run.sh fda
STAMP_TEXT='CHANGED 1
' refuses 'a stamp that does not say INTACT' 'did not find the tree intact' run.sh fda
USED=1 refuses 'a used stamp' 'already used' run.sh fda
for script in admin-setup.sh admin-verify.sh admin-cleanup.sh; do
    USER_ID=0 starts "$script"
    check "$script starts as root in a guest" $?
    USER_ID=0 GUEST=0 refuses 'not a virtual machine' 'not a virtual machine' "$script"
    USER_ID=501 refuses 'not root' 'needs root' "$script"
done

# ---- The number of the role account, chosen by the lines of admin-setup.sh ----
stub "$tmp/bin/dscl" 'if [ "$3" = "$FAILS" ]; then exit 1; fi
if [ "$FAILS" = silent ]; then exit 0; fi
case $2:$3 in -list:/Users) echo "one 450"; echo "two 501" ;; -list:/Groups) echo "three 451"; echo "four 20" ;; esac'
{ echo 'set -euo pipefail'; cat "$tmp/common.sh"; lines admin-setup.sh new_id= dseditgroup; echo 'echo "chosen $new_id"'; } >"$tmp/number.sh"
[ "$(FAILS=none /bin/bash "$tmp/number.sh" 2>&1)" = 'chosen 452' ]
check "admin-setup.sh takes the first number that no user and no group holds" $?
for fails in /Users /Groups silent; do
    FAILS=$fails /bin/bash "$tmp/number.sh" 2>&1 | grep -q '^REFUSED: cannot read the numbers in use'
    check "admin-setup.sh stops when a lookup of the numbers in use fails: $fails" $?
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
mkdir -p "$OUT/raw" "$OUT/ok" "$OUT/own-folder" "$HOME/.Trash"
ACCOUNT=$(id -un)
CHECKS="$OUT/checks.txt"
: >"$CHECKS"
refuse() { echo 'Operation not permitted' >&2; return 1; }
answer() { # OPERATION PATH [SECOND PATH]
    local kind=file
    if [ -d "$2" ] || [ -d "${3:-}" ]; then kind=folder; fi
    # shellcheck disable=SC2254 # BROKEN is a pattern
    case "$1:$kind:$2:${3:-}" in $BROKEN) refuse; return ;; $ALLOWED) return ;; esac
    case "$1:$2:${3:-}" in
        *:*/data* | *:/.vol/1/2:* | *:/.vol/1/2/* | *:/.vol/1/3:* | *:/dev/rdisk3s5:* | idpath:*:3 | rename:"$SPIKE_ROOT":*) refuse ;;
    esac
}
p() { # a hard link, or a file moved out of the tree, still belongs to the role account
    answer "$@" || return
    case "$1:${3:-}" in link:"$OUT"/* | rename:"$OUT"/*) echo 'of the role account' >"$3" ;; esac
}
rmdir() { if [ "$UNDO" = no ]; then refuse; else command rmdir "$@"; fi; }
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
        $ALLOWED) ;;
        $BROKEN | "$DATA" | *:"$DATA") echo 'execution error: User canceled. (-128)' >&2; return 1 ;;
    esac
    case $2 in
        list) ls "$3" ;;
        rename) mv "$3" "${3%/*}/$4" ;;
        delete) mv "$3" "$HOME/.Trash/" ;;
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

run_part() { # part, what fails on every target, what works on data/ too, whether an undo works
    rm -rf "$tmp/out" "$tmp/KexatSpike"
    cp -R "$tmp/tree" "$tmp/KexatSpike"
    TMP="$tmp" OUT="$tmp/out" HOME="$tmp/out/home" BROKEN="$2" ALLOWED="${3:-none}" UNDO="${4:-yes}" /bin/bash "$tmp/$1.sh" >"$tmp/log.txt" 2>&1
}
has() { grep -qF "$(printf '%s\t%s' "$1" "$2")" "$tmp/out/checks.txt"; } # verdict, label
none_left() { ! grep -rq 'of the role account' "$tmp/out"; }
mv "$SPIKE_ROOT" "$tmp/tree"

# ---- A check passes only when the same kind of call works on an open target ----
run_part calls none
cp "$tmp/out/checks.txt" "$tmp/all-work.txt"
! grep -qv "$(printf '\tPASS\t')" "$tmp/all-work.txt"
check "every refusal on data/ passes when every control works" $?
[ -e "$tmp/out/ok/link" ] && [ -e "$tmp/out/ok/move-out" ] && none_left
check "the controls leave no file of the role account in the home folder" $?
run_part calls none 'link:*/data/*'
has FAIL "hard link to the key file" && none_left
check "a hard link to the key file is a failure and is not left in the home folder" $?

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
grep -q '^control finder delete: yes' "$tmp/log.txt" && [ -z "$(ls -A "$tmp/out/home/.Trash")" ]
check "the Finder delete control leaves no folder of the role account in the Trash" $?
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
grep -q '^WARNING: .* empty the Trash' "$tmp/log.txt"
check "run.sh says so when the folder in the Trash cannot be deleted" $?
run_part finder none 'delete:*/data'
has FAIL "Finder: delete data/"
check "a Finder delete that works is a failure" $?

# ---- The last look of admin-cleanup.sh for files of the role account ----
{
    echo 'number=450 ACCOUNT=_kxspike expected=/none'
    echo 'dscl() { return 1; }'
    echo 'find() { if [ -n "$CLOSED" ]; then echo "find: $CLOSED: Operation not permitted" >&2; fi; if [ -n "$LEFT" ]; then echo "$LEFT"; fi; return 1; }'
    echo 'set -euo pipefail'
    sed -n '/^failed=0/,$p' admin-cleanup.sh
} >"$tmp/last-look.sh"
! CLOSED=/Users/x/Library/Mail LEFT='' /bin/bash "$tmp/last-look.sh" >"$tmp/said.txt" 2>/dev/null &&
    grep -A1 '^NOT SEARCHED' "$tmp/said.txt" | grep -q '/Users/x/Library/Mail' && ! grep -q '^CLEANUP DONE' "$tmp/said.txt"
check "admin-cleanup.sh names each folder that macOS did not let it search, and does not report success" $?
CLOSED='' LEFT='' /bin/bash "$tmp/last-look.sh" >"$tmp/said.txt" 2>/dev/null && grep -q '^CLEANUP DONE' "$tmp/said.txt"
check "admin-cleanup.sh reports success after a full search that finds nothing" $?
! CLOSED='' LEFT=/Users/x/left /bin/bash "$tmp/last-look.sh" >"$tmp/said.txt" 2>/dev/null && grep -q '^/Users/x/left' "$tmp/said.txt" &&
    ! grep -q '^CLEANUP DONE' "$tmp/said.txt"
check "admin-cleanup.sh fails on a file of the role account that it finds" $?

echo "failed checks: $failures"
[ "$failures" = 0 ]

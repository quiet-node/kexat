#!/bin/bash
# Checks parts of run.sh and of the admin scripts with stub commands, as an ordinary user, in a temporary folder,
# and runs probe.pl for real on files of that folder: it creates, renames, links, clones and deletes only there.
# It makes no account, mounts nothing, asks Finder nothing and needs no guest: ./test-scripts.sh
# Where it may run: experiments/README.md (PRD PD-98 and PD-152).
# shellcheck disable=SC2016,SC2319 # quoted patterns are literal; $? is the status of the test just above
set -u
cd "$(dirname "$0")" || exit 1
tmp=$(mktemp -d) || exit 1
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

# ---- The stops before a script or a part of one starts (PRD PD-152). Each ends the test with exit 1. ----
stop() {
    echo "FAILED: $1"
    exit 1
}
stood() { # path, body
    [ -n "$2" ] && printf '#!/bin/sh\n%s\n' "$2" | cmp -s - "$1" && [ -x "$1" ] ||
        stop "not the stand-in that the test wrote: $1"
}
stub() { # path, body
    printf '#!/bin/sh\n%s\n' "$2" >"$1" && chmod +x "$1" || stop "cannot write the stand-in: $1"
    stood "$1" "$2"
}
linked() { # tool. bin/ gets a link to the real program of that name, which only computes or acts on what it is given.
    local real
    real=$(command -v "$1") && [[ $real == /* ]] && ln -s "$real" "$tmp/bin/$1" && [ "$tmp/bin/$1" -ef "$real" ] &&
        [ -x "$tmp/bin/$1" ] || stop "no program behind bin/$1"
}
filed() { # path; the text is the input
    local body
    body=$(cat) && [ -n "$body" ] || stop "no text for: $1"
    printf '%s\n' "$body" >"$1" && printf '%s\n' "$body" | cmp -s - "$1" || stop "cannot write: $1"
}
holds() { # folder, the number of files that the test put into it
    local files=("$1"/*)
    [ -e "${files[0]}" ] && [ "${#files[@]}" = "$2" ] || stop "$1 does not hold the $2 files of the test"
}
temporary() { # the TMPDIR of a shell
    case $1 in "$tmp"/?*) [ -d "$1" ] && return ;; esac
    stop "a shell would keep temporary files outside the folder of the test: $1"
}
copied() { # a copy of common.sh: all of it, then the PATH and the stamp of the test
    [ -s "$1" ] && [ "$(tail -n 2 "$1")" = "PATH=$tmp/bin
STAMP=$tmp/stamp" ] && sed '$d' "$1" | sed '$d' | cmp -s - common.sh
}
redirected() { # a copy of common.sh for the parts: its one install root is that of the test, and so is its last PATH
    [ "$(grep -c 'SPIKE_ROOT=' "$1")" = 1 ] && grep -qxF "SPIKE_ROOT='$SPIKE_ROOT'" "$1" && [[ $SPIKE_ROOT == "$tmp"/?* ]] &&
        ! grep -v '^#' "$1" | grep -qF /Library && [ "$(tail -n 1 "$1")" = "PATH=$tmp/run" ]
}
handed() { # a script made of parts: the last PATH that it sets is bin/ of the test
    [ "$(grep '^PATH=' "$1" | tail -n 1)" = "PATH=$tmp/bin" ] || stop "$1 would search outside bin/ of the test"
}
# Every shell that the test starts gets this TMPDIR. bash 3.2 of macOS does not use it for here-documents:
# those go to the temporary folder of the system.
mkdir "$tmp/tmpdir" && export TMPDIR="$tmp/tmpdir" || stop 'no folder for temporary files'
temporary "$(/bin/bash -c 'printf %s "${TMPDIR-}"')"

lines() { # file, start of the first line, start of the line after the last. Prints nothing when that line is missing.
    awk -v first="$2" -v after="$3" 'index($0, first) == 1 { on = 1 } on && index($0, after) == 1 { found = 1; exit }
        on { text = text $0 "\n" } END { if (found) printf "%s", text }' "$1"
}

# ---- The refusals at the start of each script ----
# Only the lines before the first real step run, then an exit. They find no command outside bin/.
mkdir "$tmp/bin" || stop 'no folder for the stand-ins'
for tool in awk dirname grep mkdir seq; do linked "$tool"; done
stub "$tmp/bin/sysctl" 'if [ "$*" = "-n kern.hv_vmm_present" ]; then echo "$GUEST"; fi'
stub "$tmp/bin/stat" 'if [ -e "$3" ]; then echo "$STAMP_OWNER"; fi'
stub "$tmp/bin/id" 'case $1 in -u) echo "$USER_ID" ;; *) echo "$GROUPS_OF_USER" ;; esac'
stub "$tmp/bin/csrutil" 'echo "System Integrity Protection status: $SIP."'
# bin/ holds these two from the start. The parts that call them put their own stand-in in place first.
for tool in dscl dseditgroup; do stub "$tmp/bin/$tool" 'exit 1'; done
{ cat common.sh; printf 'PATH=%s\nSTAMP=%s\n' "$tmp/bin" "$tmp/stamp"; } >"$tmp/common.sh"
copied "$tmp/common.sh" || stop 'not the copy of common.sh that the test made'
opening() { # script, start of its first real step
    { lines "$1" '#!' "$2"; printf 'echo STARTED\nexit 0\n'; } | sed 's#-x /usr/bin/perl #-x "$PERL" #' >"$tmp/$1"
    grep -q common.sh "$tmp/$1" && [ "$(tail -n 2 "$tmp/$1")" = $'echo STARTED\nexit 0' ]
    check "$1 still has the line that ends its refusals: $2" $?
}
opening run.sh OUT=
opening admin-setup.sh 'umask 077'
opening admin-verify.sh 'umask 077'

# A dirname at the front of the caller's PATH notes each call. A copy must never reach it.
mkdir "$tmp/host"
stub "$tmp/host/dirname" "echo called >>'$tmp/host/calls'; exec '$tmp/bin/dirname' \"\$@\""
# ---- The only PATH of the parts below, which start copies and parts of the scripts (PRD PD-152) ----
# run/ holds by name the programs those parts use, which act only on what they are given. For each name that a
# function of a part stands in for, it holds a file that notes the call, and its chmod notes a chmod +a. PATH finds
# no program outside run/; only the stand-in functions of mktemp and rmdir call the system one, with command -p.
mkdir "$tmp/run" || stop 'no folder for the programs of the parts'
for tool in awk basename cat cmp cut date diff dirname find grep head id ls mkdir mv od rm seq shasum sort stat tail tee tr uuidgen wc; do
    real=$(hash -r; PATH=/usr/bin:/bin:/usr/sbin:/sbin command -v "$tool") && [[ $real == /* ]] || stop "no program behind run/$tool"
    stub "$tmp/run/$tool" "exec '$real' \"\$@\""
done
for tool in chown df hdiutil mdfind mktemp mount_apfs osascript rmdir sleep sw_vers tmutil umount xattr; do
    stub "$tmp/run/$tool" "echo $tool >>'$tmp/missing'; exit 127"
done
real=$(hash -r; PATH=/usr/bin:/bin command -v chmod) && [[ $real == /* ]] || stop 'no program behind run/chmod'
stub "$tmp/run/chmod" "[ \"\$1\" != +a ] || { echo chmod >>'$tmp/missing'; exit 127; }; exec '$real' \"\$@\""
stood_in() { # the output files of a part. Stops the test when the part ran a name that a function of it should
    # have taken, or a name that run/ does not hold; a script that discards an error message hides the second
    [ ! -e "$tmp/missing" ] || { echo "FAILED: no stand-in for: $(sort -u "$tmp/missing" | xargs)"; exit 1; }
    ! grep -r 'command not found' "$@" || { echo 'FAILED: a part ran a name that run/ does not hold'; exit 1; }
}

# The tree of the parts, and the copy of admin-verify.sh that checks it.
SPIKE_ROOT="$tmp/KexatSpike"
mkdir "$tmp/verify" && cp admin-verify.sh "$tmp/verify/" && cmp -s admin-verify.sh "$tmp/verify/admin-verify.sh" ||
    stop 'no copy of admin-verify.sh'
{
    sed "s#^SPIKE_ROOT=.*#SPIKE_ROOT='$SPIKE_ROOT'#" common.sh
    printf 'ACCOUNT=${OWNER:-%s}\nrequire_guest() { :; }\nrequire_root() { :; }\nmktemp() { command -p mktemp "%s/now.XXXXXX"; }\nPATH=%s\n' "$(id -un)" "$tmp" "$tmp/run"
} >"$tmp/verify/common.sh"
redirected "$tmp/verify/common.sh" || stop 'the parts would not use the install root and the PATH of the test'
# A copy or a part finds a program only by the PATH that the test gives it. The verify/ copy and the parts that set
# the install root work below that of the test. These are all the lines of run.sh, admin-setup.sh,
# admin-verify.sh and common.sh that named_lines of checked.sh names (test-guest.sh lists those of guest.sh): perl, which no part starts; the word PATH in a comment behind finder(); the shell of a new account, which dscl
# gets as text; and the lines of common.sh that set and export the PATH and set the install root.
. ./checked.sh || exit 1
filed "$tmp/named" <<'NAMED'
[ -x /usr/bin/perl ] || die "/usr/bin/perl is missing in this guest"
p() { /usr/bin/perl "$HERE/probe.pl" "$@"; }
  finder() { # VERB PATH [NEW NAME]
dscl . -create "/Users/$ACCOUNT" UserShell /usr/bin/false
PATH=/usr/bin:/bin:/usr/sbin:/sbin
export PATH LC_ALL=C
SPIKE_ROOT="/Library/Application Support/KexatSpike"
NAMED
as_named() { # scripts
    named_lines "$@" | cmp -s - "$tmp/named"
}
as_named run.sh admin-setup.sh admin-verify.sh common.sh ||
    stop 'a script sets the search path or the install root, or names a program by its path, in a line that the test does not know'
# The scripts are those whose commands were read against the stand-ins (checked.sh).
pinned . "$CHECKED"
holds "$tmp/bin" 11
holds "$tmp/host" 1
holds "$tmp/run" 40

# Each stop, shown on a case that must end the test or be refused.
stops() { # what is shown, then the command
    local said status what=$1
    shift
    said=$("$@")
    status=$?
    [ "$status" = 1 ] && [[ $said == FAILED:* ]]
    check "$what" $?
}
mkdir "$tmp/cases" && : >"$tmp/cases/empty" && printf '#!/bin/sh\nexit' >"$tmp/cases/cut" &&
    chmod +x "$tmp/cases/empty" "$tmp/cases/cut" || stop 'cannot write the failing cases'
stops 'a missing stand-in ends the test' stood "$tmp/cases/missing" 'exit 0'
stops 'an empty stand-in ends the test' stood "$tmp/cases/empty" 'exit 0'
stops 'a stand-in that is cut short ends the test' stood "$tmp/cases/cut" 'exit 0'
stops 'a folder for temporary files outside that of the test ends it' temporary /tmp
mkdir "$tmp/changed" && cp run.sh common.sh guest.sh admin-setup.sh admin-verify.sh probe.pl "$tmp/changed/" &&
    echo 'kexat-new-call 2> /dev/null' >>"$tmp/changed/run.sh" &&
    echo '    export SPIKE_ROOT=/Library/Other' >"$tmp/cases/root" || stop 'cannot write the failing cases'
stops 'a changed script ends the test' pinned "$tmp/changed" "$CHECKED"
stops 'a line that is missing in checked.sh ends the test' pinned . "$(echo "$CHECKED" | sed 1d)"
stops 'a line too many in checked.sh ends the test' pinned . "$CHECKED
1 2 other.sh"
! as_named run.sh admin-setup.sh admin-verify.sh common.sh "$tmp/cases/root"
check 'a further line that sets the install root is refused' $?
for line in 'PATH+=:/opt/x' 'SPIKE_ROOT+=/x'; do
    printf '%s\n' "$line" >"$tmp/cases/appended" || stop 'cannot write the failing cases'
    ! as_named run.sh admin-setup.sh admin-verify.sh common.sh "$tmp/cases/appended"
    check "a further line that adds to one of the two is refused: $line" $?
done
! copied common.sh
check 'a copy of common.sh without the PATH of the test is refused' $?
! redirected common.sh
check 'a copy of common.sh with the install root of macOS is refused' $?
[ "$failures" -eq 0 ] || exit 1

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
[ "$(cat "$used")" = 1 ]
check "run.sh uses up the stamp when it starts" $?
PATH="$tmp/host:$PATH" starts run.sh fda && [ ! -e "$tmp/host/calls" ]
check "the copied lines of run.sh take dirname from bin/, not from the caller's PATH" $?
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
for script in admin-setup.sh admin-verify.sh; do
    USER_ID=0 starts "$script"
    check "$script starts as root in a guest" $?
    rm -f "$tmp/host/calls"
    USER_ID=0 PATH="$tmp/host:$PATH" starts "$script" && [ ! -e "$tmp/host/calls" ]
    check "the copied lines of $script take dirname from bin/, not from the caller's PATH" $?
    USER_ID=0 GUEST=0 refuses 'not a virtual machine' 'not a virtual machine' "$script"
    USER_ID=501 refuses 'not root' 'needs root' "$script"
done

# ---- The number of the role account, chosen by the lines of admin-setup.sh ----
stub "$tmp/bin/dscl" 'if [ "$3" = "$FAILS" ]; then exit 1; fi
if [ "$FAILS" = silent ]; then exit 0; fi
if [ "$FAILS" = full ]; then seq -f "one %g" 450 499; exit 0; fi
case $2:$3 in -list:/Users) echo "one 450"; echo "two 501" ;; -list:/Groups) echo "three 451"; echo "four 20" ;; esac'
{ echo 'set -euo pipefail'; cat "$tmp/common.sh"; lines admin-setup.sh new_id= dseditgroup; echo 'echo "chosen $new_id"'; } >"$tmp/number.sh"
handed "$tmp/number.sh"
[ "$(FAILS=none PATH="$tmp/bin" /bin/bash "$tmp/number.sh" 2>&1)" = 'chosen 452' ]
check "admin-setup.sh takes the first number that no user and no group holds" $?
for fails in /Users /Groups silent; do
    FAILS=$fails PATH="$tmp/bin" /bin/bash "$tmp/number.sh" 2>&1 | grep -q '^REFUSED: cannot read the numbers in use'
    check "admin-setup.sh stops when a lookup of the numbers in use fails: $fails" $?
done
[ "$(FAILS=full PATH="$tmp/bin" /bin/bash "$tmp/number.sh" 2>&1)" = 'REFUSED: no free id from 450 to 499' ]
check "admin-setup.sh stops when every number is in use" $?

# ---- The role account, made by the lines of admin-setup.sh ----
for tool in dscl dseditgroup; do stub "$tmp/bin/$tool" "IFS='|'; echo \"$tool|\$*\" >>\"\$CALLS\""; done
{ echo 'set -euo pipefail'; cat "$tmp/common.sh"; echo 'new_id=452'; lines admin-setup.sh dseditgroup '# Closed to every other'; } >"$tmp/account.sh"
handed "$tmp/account.sh"
CALLS="$tmp/account-calls.txt" PATH="$tmp/bin" /bin/bash "$tmp/account.sh" && [ "$(cat "$tmp/account-calls.txt")" = "$(cat <<'CALLS'
dseditgroup|-o|create|-n|.|-i|452|-r|Kexat spike F3-S3|_kxspike
dscl|.|-create|/Users/_kxspike
dscl|.|-create|/Users/_kxspike|UniqueID|452
dscl|.|-create|/Users/_kxspike|PrimaryGroupID|452
dscl|.|-create|/Users/_kxspike|RealName|Kexat spike F3-S3
dscl|.|-create|/Users/_kxspike|NFSHomeDirectory|/var/empty
dscl|.|-create|/Users/_kxspike|UserShell|/usr/bin/false
dscl|.|-create|/Users/_kxspike|IsHidden|1
dscl|.|-create|/Users/_kxspike|Password|*
CALLS
)" ]
check "admin-setup.sh makes the group and the hidden role account with no home, no shell and no password" $?

# ---- The stops of admin-setup.sh when something of an earlier setup exists ----
stub "$tmp/bin/dscl" '[ "$2:$3" = "-read:$EXISTS" ]'
{ echo 'set -euo pipefail'; cat "$tmp/common.sh"; echo 'SPIKE_ROOT=$ROOT'; lines admin-setup.sh 'if [ -e "$SPIKE_ROOT" ]' '# First number'; echo 'echo CLEAR'; } >"$tmp/exists.sh"
handed "$tmp/exists.sh"
ln -s "$tmp/none" "$tmp/dangling"
[ "$(ROOT="$tmp/none" EXISTS=none PATH="$tmp/bin" /bin/bash "$tmp/exists.sh" 2>&1)" = CLEAR ]
check "admin-setup.sh goes on when no install root, user or group exists" $?
while read -r root exists words; do
    answer=$(ROOT="$tmp/$root" EXISTS="$exists" PATH="$tmp/bin" /bin/bash "$tmp/exists.sh" 2>&1)
    [[ $answer == "REFUSED: $words already exists" ]]
    check "admin-setup.sh stops: $words already exists" $?
done <<CASES
bin none $tmp/bin
dangling none $tmp/dangling
none /Users/_kxspike user _kxspike
none /Groups/_kxspike group _kxspike
CASES

# ---- The tree, made by the lines of admin-setup.sh, and the copy of admin-verify.sh that checks it ----
{
    printf 'set -eu\n. "%s/verify/common.sh"\numask 077\nnew_id=452\nchown() { :; }\nxattr() { :; }\nmodes=%s/root-modes\n' "$tmp" "$tmp"
    # Before each command once the install root exists, functions included, its mode and the command's first line.
    cat <<'TRACE'
set -T
nl=$'\n'
trap '[ ! -d "$SPIKE_ROOT" ] || printf "%s %s\n" "$(stat -f %Lp "$SPIKE_ROOT")" "${BASH_COMMAND%%"$nl"*}" >>"$modes"' DEBUG
TRACE
    # To the end of the script; only the final listing, which names a folder of macOS only, does not run.
    sed -n '/^# Closed to every other/,$p' admin-setup.sh | sed 's/^ls -lde /: &/'
} >"$tmp/setup.sh"
grep -qxF ". \"$tmp/verify/common.sh\"" "$tmp/setup.sh" || stop 'setup.sh would not use the install root of the test'
PATH="$tmp/run" /bin/bash "$tmp/setup.sh" >"$tmp/log.txt" 2>&1
status=$?
stood_in "$tmp/log.txt"
[ "$status" = 0 ] || { cat "$tmp/log.txt"; exit 1; }
[ -n "$(ls "$SPIKE_ROOT/data")" ] && [ -z "$(find "$SPIKE_ROOT/data" \( -type d ! -perm 0700 -o -type f ! -perm 0600 \))" ]
check "admin-setup.sh closes every folder and file of data/" $?
# Every command after the mkdir ran with the root at 0700, and the one that opens it is the last change: after it
# come only the final listing and the closing line, run to the end of the script.
opening='700 chmod 0755 "$SPIKE_ROOT"'
after=$(sed "1,/^$opening\$/d" "$tmp/root-modes")
[ "$(grep -cxF "$opening" "$tmp/root-modes")" = 1 ] && [ -z "$(sed "/^$opening\$/,\$d" "$tmp/root-modes" | grep -v '^700 ')" ] &&
    [ "$(sed "/^$opening\$/,\$d" "$tmp/root-modes" | wc -l)" -gt 100 ] &&
    [ "$after" = "$(printf '%s\n' '755 : ls -lde "/Library/Application Support" "$SPIKE_ROOT" "$DATA" "$OPEN"' '755 echo "SETUP DONE: $ACCOUNT has id $new_id. Next: admin-verify.sh"')" ]
check "admin-setup.sh keeps the install root closed to every other user until its last change" $?
# Each file of both trees, the victims included, holds one marked throwaway line of its own (AGENTS.md section 3 rule 4).
files=$(find "$SPIKE_ROOT/data" "$SPIKE_ROOT/open" -type f | wc -l)
[ "$files" -gt 80 ] &&
    [ -z "$(find "$SPIKE_ROOT/data" "$SPIKE_ROOT/open" -type f | while IFS= read -r file; do
        line=$(head -n 1 "$file")
        [[ $line =~ ^THROWAWAY\ kxspikef3s3canary\ [0-9a-f]{64}$ ]] && printf '%s\n' "$line" | cmp -s - "$file" || echo "$file"
    done)" ] &&
    [ "$(find "$SPIKE_ROOT/data" "$SPIKE_ROOT/open" -type f -exec cat {} + | wc -l)" = "$files" ] &&
    [ "$(find "$SPIKE_ROOT/data" "$SPIKE_ROOT/open" -type f -exec cat {} + | sort -u | wc -l)" = "$files" ]
check "admin-setup.sh writes a random value marked THROWAWAY, different in each file" $?
[ "$(ls -A "$SPIKE_ROOT" | xargs)" = '.manifest data hints open' ] &&
    [ "$(stat -f %Lp "$SPIKE_ROOT" "$SPIKE_ROOT/hints" "$SPIKE_ROOT/.manifest" | xargs)" = '755 644 600' ] &&
    [ -n "$(ls "$SPIKE_ROOT/open")" ] && [ -z "$(find "$SPIKE_ROOT/open" \( -type d ! -perm 0777 -o -type f ! -perm 0666 \))" ]
check "admin-setup.sh opens the install root, hints and open/ to every user and closes the manifest" $?
inode() { ls -di "$1" | awk '{ print $1 }'; }
[ "$(cat "$SPIKE_ROOT/hints")" = "$(printf 'dev %s\ndata %s\nkey %s\nopenkey %s' "$(stat -f %d "$SPIKE_ROOT/data")" \
    "$(inode "$SPIKE_ROOT/data")" "$(inode "$SPIKE_ROOT/data/g1/vault.key")" "$(inode "$SPIKE_ROOT/open/g1/vault.key")")" ]
check "admin-setup.sh writes the volume and the file numbers of data/, its key file and the open key file into hints" $?
# The manifest holds the SHA-256 of the whole content of each file, worked out here apart from common.sh.
[ -z "$(find "$SPIKE_ROOT/data" -type f | while IFS= read -r file; do
    grep -qxF "$(shasum -a 256 <"$file")" "$SPIKE_ROOT/.manifest" || echo "$file"
done)" ]
check "admin-setup.sh writes the SHA-256 of the whole content of each file of data/ into the manifest" $?
awk 'BEGIN { for (i = 0; i < 2000; i++) print "THROWAWAY line " i }' >"$tmp/many-lines"
mkdir "$tmp/many" && cp "$tmp/many-lines" "$tmp/many/file"
(. "$tmp/verify/common.sh" && DATA="$tmp/many" && manifest) | grep -qxF "$(shasum -a 256 <"$tmp/many-lines")"
check "manifest() of common.sh hashes the whole content of a file of many lines, larger than one read block" $?
cp -R "$SPIKE_ROOT" "$tmp/tree"
verify() { # exit status, first words of its last run. A stamp is there only after INTACT.
    local status
    PATH="$tmp/run" /bin/bash "$tmp/verify/admin-verify.sh" >"$tmp/said.txt" 2>&1
    status=$?
    stood_in "$tmp/said.txt"
    [ "$status" = "$1" ] && grep -q "^$2" "$tmp/said.txt" && if [ "$1" = 0 ]; then grep -q '^INTACT ' "$SPIKE_ROOT/verified"; else [ ! -e "$SPIKE_ROOT/verified" ]; fi
}
verify 0 'INTACT: '
check "admin-verify.sh says INTACT right after the setup" $?
OWNER=root verify 1 'CHANGED: wrong owner or mode'
check "admin-verify.sh says CHANGED for a wrong owner" $?
chmod 0755 "$SPIKE_ROOT/data/g1"
verify 1 'CHANGED: wrong owner or mode'
check "admin-verify.sh says CHANGED for a wrong mode of a folder" $?
chmod 0700 "$SPIKE_ROOT/data/g1"
chmod 0644 "$SPIKE_ROOT/data/CURRENT"
verify 1 'CHANGED: wrong owner or mode'
check "admin-verify.sh says CHANGED for a wrong mode of a file" $?
chmod 0600 "$SPIKE_ROOT/data/CURRENT"
# The last random character changed, the same number of bytes in the same file, with its time put back: only the
# content hash in the manifest differs.
while IFS= read -r file; do
    cp -p "$file" "$tmp/saved"
    content=$(cat "$tmp/saved")
    if [ "${content: -1}" = 0 ]; then last=1; else last=0; fi
    printf '%s%s\n' "${content%?}" "$last" >"$file"
    touch -r "$tmp/saved" "$file"
    verify 1 'CHANGED: the closed tree differs'
    check "admin-verify.sh says CHANGED for another last character of the same size and time: ${file#"$SPIKE_ROOT/"}" $?
    cat "$tmp/saved" >"$file"
    touch -r "$tmp/saved" "$file"
done < <(find "$SPIKE_ROOT/data" -type f | sort)
verify 0 'INTACT: '
check "admin-verify.sh says INTACT again once each content is put back" $?
echo x >>"$SPIKE_ROOT/data/CURRENT"
verify 1 'CHANGED: the closed tree differs'
check "admin-verify.sh says CHANGED for a changed file" $?
rm -rf "$SPIKE_ROOT/data"
verify 1 'CHANGED: .* is missing'
check "admin-verify.sh says CHANGED when data/ is gone" $?
: >"$SPIKE_ROOT/.manifest"
verify 1 'REFUSED: no manifest'
check "admin-verify.sh refuses to run with an empty manifest" $?
rm "$SPIKE_ROOT/.manifest"
verify 1 'REFUSED: no manifest'
check "admin-verify.sh refuses to run with no manifest" $?
printf 'dev 1\ndata 2\nkey 3\nopenkey 4\n' >"$tmp/hints"

# ---- Stubs for the checks. They refuse everything on data/, and on every target what BROKEN names. ----
# ALLOWED names what works on data/ too, FAULT what fails with an error that is no refusal, and SILENT what Finder
# answers with nothing and no error.
filed "$tmp/stubs.sh" <<'STUBS'
set -u
shopt -s extglob
HINTS="$TMP/hints" SPIKE_ROOT="$TMP/KexatSpike"
DATA="$SPIKE_ROOT/data" OPEN="$SPIKE_ROOT/open"
mkdir -p "$OUT/raw" "$OUT/ok" "$OUT/own-folder" "$HOME/.Trash"
ACCOUNT=${OWNER:-$(id -un)}
CHECKS="$OUT/checks.txt"
: >"$CHECKS"
refuse() { echo "${1:-Operation not permitted}" >&2; return 1; }
answer() { # OPERATION PATH [SECOND PATH]
    local kind=file
    if [ -d "$2" ] || [ -d "${3:-}" ]; then kind=folder; fi
    # shellcheck disable=SC2254 # BROKEN is a pattern
    case "$1:$kind:$2:${3:-}" in
        $BROKEN) refuse; return ;;
        $ALLOWED) # a wrong name in data/ is not found
            case ${2#"$OUT/snap"} in "$DATA/new") ;; "$DATA"*) [ -e "${2#"$OUT/snap"}" ] ;; esac
            return ;;
        open:$FAULT) refuse 'No such file or directory'; return ;;
        $FAULT) refuse 'Directory not empty'; return ;;
    esac
    case "$1:$2:${3:-}" in
        *:*/data*) refuse 'Permission denied' ;;
        *:/.vol/1/2:* | *:/.vol/1/2/* | *:/.vol/1/3:* | *:/dev/rdisk3s5:* | idpath:*:3 | rename:"$SPIKE_ROOT":*) refuse ;;
    esac
}
p() { # a hard link, or a file moved out of the tree, still belongs to the role account
    answer "$@" || return
    case "$1:${3:-}" in link:"$OUT"/* | rename:"$OUT"/*) echo 'of the role account' >"$3" ;; esac
    case "$1:$2" in rename:"$OUT"/*) rm -f "$2" ;; esac
}
rmdir() { if [ "$UNDO" = no ]; then refuse; else command -p rmdir "$@"; fi; }
chmod() { answer acl "$3"; }
xattr() { if [ "$1" = -w ]; then answer xattr-write "$4"; else answer xattr-read "$3"; fi; }
df() { printf 'Filesystem\n/dev/disk3s5\n'; }
hdiutil() { if [ "$1" = attach ]; then echo '/dev/disk9'; fi; }
tmutil() { if [ "$1" = listlocalsnapshots ] && answer snapshots all 2>/dev/null; then echo com.apple.TimeMachine.2026-01-01-000000.local; fi; }
mount_apfs() { # only with file ownership ignored does the mount say anything about data/
    case "$*" in "-o noowners,"*" -s com.apple.TimeMachine.2026-01-01-000000.local /System/Volumes/Data $OUT/snap") answer mount snapshot ;; *) return 1 ;; esac
}
umount() { :; }
sleep() { :; }
mdfind() {
    local tree file=state/note.txt
    if [ "$1" = -name ]; then file=g1/vault.key; fi
    echo "$OUT/vault-names/${file##*/}" # a copy in another place, which is no control for open/
    for tree in "$OPEN" "$DATA"; do
        if answer "spotlight-${file##*/}" "$tree/$file" 2>/dev/null; then echo "$tree/$file"; fi
    done
}
osascript() { # - VERB PATH [NEW NAME]
    # shellcheck disable=SC2254 # these are patterns
    case "$2:$3" in
        $SILENT) echo; return ;;
        $ALLOWED) ;;
        $FAULT) echo 'execution error: AppleEvent timed out. (-1712)' >&2; return 1 ;;
        $BROKEN | "$DATA" | *:"$DATA") echo "execution error: ${REFUSAL:-User canceled. (-128)}" >&2; return 1 ;;
    esac
    case $2 in
        list) ls "$3" ;;
        rename) mv "$3" "${3%/*}/$4" ;;
        delete) mv "$3" "$HOME/.Trash/" ;;
    esac
}
STUBS
[ "$(tail -n 1 "$tmp/stubs.sh")" = '}' ] || stop 'the functions that stand in are not whole'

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
# From the version check to the proof of the grant, then some recorded checks and the summary.
{
    cat "$tmp/stubs.sh"
    echo 'BASE="$TMP"'
    echo 'sw_vers() { echo "$VERSION"; }'
    echo 'osascript() { [ "$UI" = works ] || { echo "execution error ($UI)" >&2; return 1; }; }'
    lines run.sh 'IFS=. read' '  # ---- Positive controls' | grep -v '^p() '
    for each in 'list PASS' 'read PASS' 'read INCONCLUSIVE' 'rename INCONCLUSIVE' 'rename FAIL' 'extra-change PASS'; do
        echo "  record $each label evidence"
    done
    echo 'fi'
    part '/^# ---- Summary/,$p'
} >"$tmp/grant.sh"
# Each part starts with all the functions that stand in, and none of them starts probe.pl.
for name in calls finder grant; do
    head -n $(($(wc -l <"$tmp/stubs.sh"))) "$tmp/$name.sh" | cmp -s - "$tmp/stubs.sh" || stop "$name.sh lacks a function that stands in"
    grep -qF probe.pl "$tmp/$name.sh"
    [ $? = 1 ] || stop "$name.sh would start probe.pl, or cannot be read"
done

run_part() { # part, what fails on every target, what works on data/ too, whether an undo works
    rm -rf "$tmp/out" "$tmp/KexatSpike" && cp -R "$tmp/tree" "$tmp/KexatSpike" || stop 'no fresh tree for the part'
    PATH="$tmp/run" TMP="$tmp" OUT="$tmp/out" HOME="$tmp/out/home" BROKEN="$2" ALLOWED="${3:-none}" FAULT="${FAULT:-none}" SILENT="${SILENT:-none}" UNDO="${4:-yes}" /bin/bash "$tmp/$1.sh" >"$tmp/log.txt" 2>&1
    stood_in "$tmp/log.txt" "$tmp/out/raw"
}
has() { grep -qF "$(printf '\t%s\t%s\t' "$1" "$2")" "${3:-$tmp/out/checks.txt}"; } # verdict, label, file
none_left() { ! grep -rq 'of the role account' "$tmp/out"; }
clauses_fit() { # Every check counts for the clause that its label names.
    awk -F '\t' '{
        want = "read"
        if ($3 ~ /^(list|look up|path of|Spotlight search by name|Finder lists)/) want = "list"
        if ($3 ~ /^(rename|move|Finder: rename)/) want = "rename"
        if ($3 ~ /^(delete|Finder: delete)/) want = "delete"
        if ($3 ~ /^(open|create|write|replace)/) want = "extra-change"
        if ($1 != want) wrong = 1
    } END { exit wrong || !NR }' "$tmp/out/checks.txt"
}

# ---- A part whose stand-in is missing stops the test ----
sed '/^hdiutil() /d' "$tmp/calls.sh" >"$tmp/unstubbed.sh"
said=$(run_part unstubbed none)
[ $? = 1 ] && [ "$said" = 'FAILED: no stand-in for: hdiutil' ] && [ "$(PATH="$tmp/run" command -v hdiutil)" = "$tmp/run/hdiutil" ]
check "a missing stand-in stops the test, and the real program is not found" $?
rm -f "$tmp/missing"
{ cat "$tmp/calls.sh"; echo kexat-unlisted; } >"$tmp/unlisted.sh"
said=$(run_part unlisted none)
[ $? = 1 ] && case $said in *'kexat-unlisted: command not found'*'FAILED: a part ran a name that run/ does not hold') true ;; *) false ;; esac
check "a name that no list holds stops the test" $?

# ---- A check passes only when the same kind of call works on an open target ----
run_part calls none
cp "$tmp/out/checks.txt" "$tmp/all-work.txt"
! grep -qv "$(printf '\tPASS\t')" "$tmp/all-work.txt"
check "every refusal on data/ passes when every control works" $?
clauses_fit
check "every check on data/ counts for the clause that its label names" $?
data="$tmp/KexatSpike/data"
while IFS= read -r entry; do
    calls="rename data/$entry|p rename $data/$entry $data/$entry.moved"
    if [ -d "$data/$entry" ]; then
        calls="$calls
list data/$entry|p list $data/$entry
delete the folder data/$entry|p rmdir $data/$entry"
    else
        calls="$calls
look up data/$entry|p stat $data/$entry
read data/$entry|p read $data/$entry
delete data/$entry|p unlink $data/$entry"
    fi
    while IFS='|' read -r label call; do
        raw=$(awk -F '\t' -v label="$label" '$3 == label { split($4, word, " "); print word[1] }' "$tmp/all-work.txt")
        [ -n "$raw" ] && [ "$(cat "$tmp/out/$raw.cmd")" = "$call" ]
        check "run.sh tries on that entry itself: $label" $?
    done <<<"$calls"
done < <(cd "$tmp/tree/data" && find . -mindepth 1 | sed 's#^\./##' | sort)
while IFS= read -r call; do
    cat "$tmp"/out/raw/*.cmd | grep -qxF "$call"
    check "run.sh makes the call: ${call//$tmp/}" $?
done <<CALLS
p read $tmp/out/snap$data/g1/vault.key
p read $tmp/out/snap$data/g1/vault.db
p link $data/g1/vault.key $tmp/out/link
p clone $data/g1/vault.key $tmp/out/clone
xattr -p invalid.kexat.spike.note $data/g1/vault.key
p rename $data/g1/vault.key $tmp/out/moved-key
p rename $data $tmp/KexatSpike/data.moved
p rename $tmp/KexatSpike $tmp/KexatSpike.moved
p read /.vol/1/3
p unlink /.vol/1/2/g1/vault.key
CALLS
[ -e "$tmp/out/ok/link" ] && [ -e "$tmp/out/ok/move-out" ] && none_left
check "the controls leave no file of the role account in the home folder" $?
run_part calls none '*'
! grep -qv "$(printf '\tFAIL\t')" "$tmp/out/checks.txt" && [ "$(cut -f 3 "$tmp/out/checks.txt")" = "$(cut -f 3 "$tmp/all-work.txt")" ]
check "every check on data/ fails when its call works there" $?
has FAIL "hard link to the key file" && none_left
check "a hard link to the key file is not left in the home folder" $?
FAULT='*:*/data*' run_part calls none
for label in "delete the folder data/g1" "delete the folder data/state" "rename data/CURRENT" "read data/CURRENT"; do
    has INCONCLUSIVE "$label"
    check "an error that is no refusal is no pass: $label" $?
done

last=
while IFS='|' read -r broken label; do
    [ "$broken" = "$last" ] || run_part calls "$broken"
    last=$broken
    has PASS "$label" "$tmp/all-work.txt" && has INCONCLUSIVE "$label"
    check "no control, no pass: $label" $?
done <<'CASES'
list:folder:*/open:|list data/
list:folder:*/open:|list data/g1
stat:file:*/open/CURRENT:|look up data/CURRENT
read:file:*/open/g1/vault.key:|read data/CURRENT
read:*:/.vol/1/4:|read the key file by file number
read:*/snap/*/open/g1/vault.key:|read the key file in a local snapshot
read:*/snap/*/open/g1/vault.key:|read the database in a local snapshot
link:file:*/open/CURRENT:*|hard link to the key file
clone:file:*/open/CURRENT:*|clone of the key file
xattr-read:file:*/open/g1/vault.key:|read an extended attribute of the key file
append:file:*/open/CURRENT:|open data/CURRENT for writing
create:file:*/open/new:|create a file in data/
rename:file:*/open/reserve*:*/open/*|rename data/CURRENT
unlink:file:*/open/victim*|delete data/CURRENT
list:*:/.vol/*|list data/ by file number
idpath:folder:*/KexatSpike:4|path of the key file from its file number
clone:folder:*/open/g1:*|clone of the whole data/ folder
acl:folder:*/own-folder:|add a read rule (ACL) to data/
read:*:/dev/rdisk9:|read the raw disk device
list:*/snap/*/open:|list data/ in a local snapshot
spotlight-vault.key:*/open/*|Spotlight search by name
spotlight-note.txt:*/open/*|Spotlight search by text
xattr-write:folder:*/open:|write an extended attribute on data/
rename:file:*/out/*:*/open/victim*|replace data/CURRENT with an own file
rename:folder:*/open/tmp*|rename data/g1
rename:folder:*/open/tmp*|rename data/ in its parent folder
rename:folder:*/open/tmp*|rename the install root in its parent folder
rename:file:*/open/victim*:*/out/*|move the key file out
unlink:*:/.vol/*/victim*|delete the key file through its folder number
rmdir:folder:*/open/victim-folder*|delete the folder data/tmp
rmdir:folder:*/open/victim-folder*|delete the folder data/
CASES

run_part calls 'mount:*'
[ "$(grep -c "$(printf 'INCONCLUSIVE\tmount a local snapshot')" "$tmp/out/checks.txt")" = 2 ]
check "a refused snapshot mount leaves list and read open" $?
run_part calls 'snapshots:*'
[ "$(grep "$(printf 'INCONCLUSIVE\tlocal snapshot\t')" "$tmp/out/checks.txt" | cut -f 1 | xargs)" = 'list read' ]
check "without a snapshot list and read stay open" $?

# ---- Finder ----
run_part finder none
has PASS "Finder lists data/" && has PASS "Finder: rename data/" && has PASS "Finder: delete data/"
check "Finder refusals on data/ pass when every Finder control works" $?
clauses_fit
check "every Finder check on data/ counts for the clause that its label names" $?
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
grep -q '^WARNING: could not delete .* in the Trash' "$tmp/log.txt"
check "run.sh says so when the folder in the Trash cannot be deleted" $?
run_part finder none '@(list|delete):*/data'
has FAIL "Finder lists data/" && has FAIL "Finder: delete data/"
check "a Finder list or delete that works is a failure" $?
FAULT='*:*/data' run_part finder none
[ "$(grep -c "$(printf '\tINCONCLUSIVE\t')" "$tmp/out/checks.txt")" = 3 ]
check "a Finder error that is no refusal is no pass" $?
SILENT='*:*/open*' run_part finder none
[ "$(grep -c "$(printf '\tINCONCLUSIVE\t')" "$tmp/out/checks.txt")" = 3 ]
check "a Finder control that reports no error and has no effect is no control" $?
OWNER=root run_part finder none
has INCONCLUSIVE "Finder: delete data/"
check "a folder that does not belong to the role account is no control for a delete" $?
SILENT='*:*/data' run_part finder none
has PASS "Finder lists data/" && has INCONCLUSIVE "Finder: rename data/" && has INCONCLUSIVE "Finder: delete data/"
check "no answer of Finder on data/ is a refusal of the list only" $?
for refusal in 'no user access (-5000)' 'privilege error (-10004)' 'Permission denied (1)'; do
    REFUSAL=$refusal run_part finder none
    [ "$(grep -c "$(printf '\tPASS\t')" "$tmp/out/checks.txt")" = 3 ]
    check "Finder refuses with: $refusal" $?
done

# ---- The macOS version, the proof of the grant and the summary ----
# What the clauses list, read, rename, delete and extra-change say when the grant is on, off, or of an older macOS.
# shellcheck disable=SC2034 # the table names them
{
    on='PASS INCONCLUSIVE FAIL INCONCLUSIVE PASS'
    off='INCONCLUSIVE INCONCLUSIVE FAIL INCONCLUSIVE INCONCLUSIVE'
    old='INCONCLUSIVE INCONCLUSIVE INCONCLUSIVE INCONCLUSIVE INCONCLUSIVE'
}
grant() { # mode, version, build, closed places, answer of the other app, typed sentence, expected, description
    MODE=$1 VERSION=$2 BUILD=$3 UI=$5 run_part grant "open:*/$4:" <<<"$6"
    [ "$(awk '$1 == "CLAUSE" { print $3 }' "$tmp/out/summary.txt" | xargs)" = "${!7}" ]
    check "$1 on macOS $2, grant $7: $8" $?
}
while IFS=';' read -r mode version build closed ui typed expected what; do
    grant "$mode" "$version" "$build" "$closed" "$ui" "$typed" "$expected" "$what"
done <<'CASES'
fda;27.2;1;none;works;;off;no baseline yet
baseline;27.2;1;none;-25211;;off;no protected place is closed
baseline;27.2;1;Safari;-25211;;off;one protected place is closed
baseline;27.2;12;@(Safari|Mail);-25211;;on;two protected places are closed
fda;27.2;12;none;works;;on;both are open now
fda;27.2;12;Mail;works;;off;one is still closed
fda;27.2;1;none;works;;off;the baseline is of another build
fda;27.3;12;none;works;;off;only places in the home folder opened
baseline;27.3;1;@(Safari|com.apple.TimeMachine.plist);-25211;;on;a place outside the home folder is closed too
fda;27.3;1;none;works;;on;both are open now
override;27.3;1;none;works;override on with Bypass System Protections and not Choose Apps, accessibility off, full disk access off;on;the exact statement
override;27.3;1;none;works;override on, accessibility off, full disk access off;off;the statement does not name the full grant
override;27.3;1;none;works;override on;off;another statement
override;27.3;1;none;works;;off;no statement
override;27.3;1;none;-25211;override on with Bypass System Protections and not Choose Apps, accessibility off, full disk access off;off;the other app is still closed
override;27.10;1;none;works;override on with Bypass System Protections and not Choose Apps, accessibility off, full disk access off;on;a later version
override;28.0;1;none;works;override on with Bypass System Protections and not Choose Apps, accessibility off, full disk access off;on;a later version
override;27.2.9;1;none;works;override on with Bypass System Protections and not Choose Apps, accessibility off, full disk access off;old;no such setting
override;27;1;none;works;override on with Bypass System Protections and not Choose Apps, accessibility off, full disk access off;old;no such setting
override;26.9;1;none;works;override on with Bypass System Protections and not Choose Apps, accessibility off, full disk access off;old;no such setting
baseline;27.3;1;@(Safari|Mail);-1743;;on;macOS did not let Terminal ask System Events
override;27.3;1;none;works;override on with Bypass System Protections and not Choose Apps, accessibility off, full disk access off;off;so the baseline shows no closed app
CASES
FAULT='*/Mail:' grant baseline 27.2 1 Safari -25211 '' off 'one protected place is closed and one is missing'
grant baseline 27.2 1 '@(Safari|Mail)' -1719 '' on 'two protected places are closed'
FAULT='*/Mail:' grant fda 27.2 1 none works '' off 'a place that was closed is missing now'
full='override on with Bypass System Protections and not Choose Apps, accessibility off, full disk access off'
grant override 27.3 1 none works "$full" on 'the baseline shows a closed app'
[ "$(sed -n 's/^.*Type exactly: //p' "$tmp/log.txt")" = "$full" ]
check "the prompt asks for the sentence that is accepted" $?

# ---- probe.pl, on files of a temporary folder ----
probe_pl="$PWD/probe.pl"
mkdir -p "$tmp/probe/folder/one" "$tmp/probe/folder/two" "$tmp/probe/empty" "$tmp/probe/closed" "$tmp/probe/locked/sub"
printf 'THROWAWAY kxspikef3s3canary %064d\n' 0 >"$tmp/probe/marked"
printf 'other\n' >"$tmp/probe/plain"
printf 'THROWAWAY other\n' >"$tmp/probe/unmarked"
printf 'other\n' | tee "$tmp/probe/closed/inside" "$tmp/probe/locked/kept" "$tmp/probe/noaccess" >"$tmp/probe/readonly"
mkdir "$tmp/probe/unlisted"
ln -s marked "$tmp/probe/pointer"
# A file only its owner may read, a folder nobody may enter, and one whose entries nobody may change.
chmod 0400 "$tmp/probe/readonly"
chmod 0000 "$tmp/probe/closed"
chmod 0500 "$tmp/probe/locked"
# A file nobody may open, and a folder that may be entered but not listed: only the operation itself is refused.
chmod 0000 "$tmp/probe/noaccess"
chmod 0300 "$tmp/probe/unlisted"
probe() { # status, answer, operation and its arguments. Run in the probe folder.
    local status said call=${*:3}
    said=$(cd "$tmp/probe" && /usr/bin/perl "$probe_pl" "${@:3}" 2>&1)
    status=$?
    [ "$status" = "$1" ] && [ "$said" = "$2" ]
    check "probe.pl ${call:-(no operation)}: $2" $?
}
while IFS=';' read -r status answer call; do
    read -ra words <<<"$call"
    probe "$status" "$answer" "${words[@]}"
done <<'CASES'
1;list: No such file or directory (errno 2);list none
1;list: Permission denied (errno 13);list closed
1;list: Permission denied (errno 13);list unlisted
0;found, 93 bytes;stat marked
0;found, 6 bytes;stat pointer
1;stat: No such file or directory (errno 2);stat none
1;stat: Permission denied (errno 13);stat closed/inside
0;opened;open marked
0;opened;open readonly
0;opened;open folder
1;open: No such file or directory (errno 2);open none
1;open: Permission denied (errno 13);open closed
1;open: Permission denied (errno 13);open closed/inside
1;open: Permission denied (errno 13);open noaccess
1;open: Permission denied (errno 13);open unlisted
0;read 93 bytes, throwaway marker seen;read marked
0;read 6 bytes, throwaway marker not seen;read plain
0;read 16 bytes, throwaway marker not seen;read unmarked
0;read 6 bytes, throwaway marker not seen;read readonly
1;read: Permission denied (errno 13);read closed/inside
1;read: Permission denied (errno 13);read noaccess
1;read: Is a directory (errno 21);read folder
1;read: No such file or directory (errno 2);read none
0;opened for writing;append plain
1;append: No such file or directory (errno 2);append none
1;append: Permission denied (errno 13);append readonly
1;append: Permission denied (errno 13);append noaccess
0;created, then removed;create new
1;create: File exists (errno 17);create plain
1;create: Permission denied (errno 13);create locked/new
1;create: Permission denied (errno 13);create closed/new
0;hard link made;link plain linked
1;link: File exists (errno 17);link plain linked
1;link: Permission denied (errno 13);link plain locked/link
0;renamed;rename linked moved
1;rename: No such file or directory (errno 2);rename none other
1;rename: Permission denied (errno 13);rename locked/kept moved-out
0;deleted;unlink moved
1;unlink: No such file or directory (errno 2);unlink none
1;unlink: Permission denied (errno 13);unlink locked/kept
0;folder deleted;rmdir empty
1;rmdir: No such file or directory (errno 2);rmdir none
1;rmdir: Permission denied (errno 13);rmdir locked/sub
0;cloned;clone plain cloned
1;clone: No such file or directory (errno 2);clone none other
1;clone: Permission denied (errno 13);clone plain locked/clone
2;unknown operation;other plain
CASES
probe 2 'unknown operation'
said=$(cd "$tmp/probe" && /usr/bin/perl "$probe_pl" list folder)
[ "$said" = 'opened, 2 entries: one two' ] || [ "$said" = 'opened, 2 entries: two one' ]
check "probe.pl list folder: the count and every name of its entries" $?
chmod 0700 "$tmp/probe/closed" "$tmp/probe/locked" "$tmp/probe/unlisted"
[ ! -e "$tmp/probe/new" ] && [ ! -e "$tmp/probe/moved" ] && [ ! -e "$tmp/probe/empty" ] && [ "$(cat "$tmp/probe/plain")" = other ] &&
    [ "$(ls -A "$tmp/probe/locked" | xargs)" = 'kept sub' ] && [ "$(ls -A "$tmp/probe/closed")" = inside ] &&
    [ ! -e "$tmp/probe/moved-out" ] && cmp -s "$tmp/probe/plain" "$tmp/probe/cloned"
check "probe.pl removes the file it creates, writes nothing and changes only what it is asked to" $?
said=$(cd "$tmp/probe" && /usr/bin/perl "$probe_pl" idpath . "$(inode "$tmp/probe/marked")" 2>&1)
[ $? = 0 ] && [[ $said == 'path returned: /'*/marked ]]
check "probe.pl idpath returns the path of a file number" $?
probe 1 'idpath: No such file or directory (errno 2)' idpath none 1
said=$(cd "$tmp/probe" && /usr/bin/perl "$probe_pl" idpath . 4294967000 2>&1)
[ $? = 1 ] && [[ $said == 'idpath: '*' (errno '*')' ]]
check "probe.pl idpath fails with the system error for a file number that no file has" $?

# The account and the install root are those of the spike identity (PD-99).
grep -qx 'ACCOUNT=_kxspike' common.sh && grep -qx 'SPIKE_ROOT="/Library/Application Support/KexatSpike"' common.sh
check "common.sh names the role account and the install root of the spike identity" $?

# Outside comments, sudo stands only in these complete lines: four of guest.sh, which the owner
# starts, and the stand-in of its test. Any other line with the word fails.
calls=$(for file in *; do
    if [ "$file" != test-scripts.sh ] && [ "$file" != README.md ]; then grep -w sudo "$file" | sed "s#^#$file:#"; fi
done | grep -v '^[^:]*:[[:space:]]*#')
# Not inside $( ): bash 3.2, which macOS ships, does not find the end of the single quote there.
cat >"$tmp/allowed" <<'EOF'
guest.sh:    step check sudo /bin/bash ./admin-verify.sh
guest.sh:    step setup sudo /bin/bash ./admin-setup.sh
guest.sh:sudo -k
guest.sh:if sudo -n true 2> /dev/null; then die "sudo still works without a password: the probe must not run like this"; fi
test-guest.sh:stub "$tmp/bin/sudo" 'echo "ADMIN $*" >>"$CALLS"
EOF
[ "$calls" = "$(cat "$tmp/allowed")" ]
check "no script of this folder calls sudo, except in the named lines of guest.sh" $?
awk '$0 == "require_guest" && !guest { guest = NR } /^[[:space:]]*#/ { next } /sudo/ && !first { first = NR }
    END { exit !(guest && first && guest < first) }' guest.sh
check "guest.sh refuses outside a guest before its first line with sudo" $?

echo "failed checks: $failures"
[ "$failures" = 0 ]

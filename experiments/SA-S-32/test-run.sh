#!/bin/bash
# Runs run.sh of SA/S-32 against stand-ins, on Linux. CI starts it on a GitHub-hosted runner: bash experiments/SA-S-32/test-run.sh
# It is not run on a development machine (ADR 0042, amendment of 2026-12-25).
# run.sh gets a PATH that holds one folder: the stand-ins and links to a few programs that only read, compare or make a temporary folder. So the sudo of the runner, and every program of macOS, cannot be reached by name.
# A green test says nothing about macOS and is no spike result.
# shellcheck disable=SC2016 # quoted patterns are literal
set -u
cd "$(dirname "$0")" || exit 1
tmp=$(mktemp -d) || exit 1
trap 'rm -rf "$tmp"' EXIT

stop() { # what is wrong
    echo "FAILED: $1"
    exit 1
}
[[ $OSTYPE == linux* ]] || stop 'this test is for Linux'
# run.sh as it was when its commands were last read against the stand-ins (ADR 0042, the condition on stand-ins), as
# cksum prints it. cksum finds a change, not an intent to deceive: after a change, read every command, see that each has
# a stand-in where it could change the machine, then update this line. The pattern below is a second net.
[ "$(cksum run.sh)" = '2310245095 10192 run.sh' ] ||
    stop 'run.sh changed since its commands were read against the stand-ins'
# daemon.c writes the line that run.sh compares with.
grep -q -F 'fprintf(out, "%s account=%s uid=%u\n", SPIKE_TAG, account->pw_name, (unsigned)uid)' daemon.c ||
    stop 'daemon.c does not write the line that run.sh expects'
# A call by a path, or a change of PATH, would pass the stand-ins by. The two paths left are the first line and the shell of the account.
! grep -v -x -F -e '#!/bin/bash' -e '        sudo -n dscl . -create "/Users/$ACCOUNT" UserShell /usr/bin/false &&' run.sh | grep -q -E '/s?bin/|/usr/|PATH=|command -p|(^|[;&| ])exec ' ||
    stop 'run.sh calls a program by its path or changes PATH'

# ---- The stand-ins ----
# Files under /Library are kept under $FAKE. A call that no stand-in knows is noted in $MISSING.
mkdir "$tmp/bin" || stop 'no folder for the stand-ins'
cat >"$tmp/stand-in" <<'EOS' || stop 'cannot write the stand-in'
#!/bin/bash
name=${0##*/}
call="$name $*"
echo "$call" >>"$STATE/calls"
# The case under test makes one call fail.
# shellcheck disable=SC2053 # a pattern
[[ $call == $FAIL_CALL ]] && exit 1
# Or makes it succeed without doing or printing anything.
# shellcheck disable=SC2053
[[ $call == $SILENT_CALL ]] && exit 0
unknown() {
    echo "$call" >>"$MISSING"
    exit 64
}
# What a start by launchd does: the program writes its line, unless the case says that it does not.
start() { # label
    local plist="$FAKE/Library/LaunchDaemons/$1.plist" program out tag
    { read -r program && read -r out; } < <(/bin/sed -n 's:^<string>\(/Library/.*\)</string>$:\1:p' "$plist")
    tag=$(/bin/cat "$FAKE$program")
    /bin/grep -q -F '<string>_kxspike</string>' "$plist" || unknown
    /bin/grep -q -F '<key>RunAtLoad</key>' "$plist" || unknown
    # The constraint must hold the CDHash of the genuine program, not of another.
    ! /bin/grep -q SpawnConstraint "$plist" || { /bin/grep -q -F '<key>cdhash</key>' "$plist" &&
        /bin/grep -q -F '<data>111111111111111111111111111=</data>' "$plist"; } || unknown
    local kind=$tag
    ! /bin/grep -q SpawnConstraint "$plist" || kind=constrained-$tag
    if [[ " $NO_RUN " == *" $kind "* ]]; then
        [ "$kind" != constrained-foreign ] || : >"$STATE/refused"
        return 0
    fi
    [ "$kind" != constrained-foreign ] || [ -z "$SECOND_SAYS" ] || tag=$SECOND_SAYS
    [ "$kind" != constrained-genuine ] || [ -z "$FIRST_SAYS" ] || tag=$FIRST_SAYS
    if [ -z "$SLOW" ]; then
        echo "$tag account=$SAYS_ACCOUNT uid=$(/bin/cat "$STATE/uid")" >"$FAKE$out"
    else # the program writes its line only after that many waits
        echo "$tag account=$SAYS_ACCOUNT uid=$(/bin/cat "$STATE/uid")" >"$STATE/pending"
        echo "$FAKE$out" >"$STATE/pending.path"
        echo "$SLOW" >"$STATE/pending.waits"
    fi
}
case $name in
    uname) echo "$SYSTEM" ;;
    sw_vers) echo 'ProductVersion: 15.0' ;;
    csrutil) echo 'System Integrity Protection status: disabled.' ;;
    fdesetup) echo 'FileVault is Off.' ;;
    dscl)
        case $* in
            '. -list /Users UniqueID') printf '%s' "$USERS" ;;
            '. -list /Groups PrimaryGroupID') printf '%s' "$GIDS" ;;
            *) unknown ;;
        esac
        ;;
    id)
        if [ "$*" = -un ]; then echo "$USER_NAME"; exit 0; fi
        [ "$*" = '-u _kxspike' ] || unknown
        [ -f "$STATE/uid" ] || exit 1
        if [ -n "$ID_SAYS" ]; then echo "$ID_SAYS"; else /bin/cat "$STATE/uid"; fi
        ;;
    clang)
        tag='' out=''
        while [ $# -gt 0 ]; do
            case $1 in
                -DSPIKE_TAG=*) tag=${1#*=\"} tag=${tag%\"} ;;
                -o) out=$2; shift ;;
            esac
            shift
        done
        [ -z "$SAME_BUILD" ] || tag=same
        echo "$tag" >"$out"
        ;;
    codesign)
        case $1 in
            -f) [ $# = 6 ] && [ "$1 $2 $3 $4 $5" = '-f -s - -i invalid.kexat.spike.sas32' ] || unknown ;;
            -d) # the CDHash depends on the content of the file
                case $(/bin/cat "${!#}") in
                    genuine) h=1111111111111111111111111111111111111111 ;;
                    *) h=2222222222222222222222222222222222222222 ;;
                esac
                echo "CDHash=${CDHASH:-$h}" >&2
                ;;
            *) unknown ;;
        esac
        ;;
    xxd) /bin/cat ;;
    base64) # the value depends on the input, which the xxd stand-in passes through
        in=$(/bin/cat)
        echo "${DATA:-${in:0:27}=}"
        ;;
    cat)
        case ${1:-} in
            /Library/*) exec /bin/cat "$FAKE$1" ;;
            '') # the call that writes a plist
                n=$(($(/bin/cat "$STATE/plists" 2>/dev/null || echo 0) + 1))
                echo "$n" >"$STATE/plists"
                [ "$n" != "$FAIL_PLIST" ] || exit 1
                exec /bin/cat
                ;;
            *) unknown ;;
        esac
        ;;
    sleep)
        if [ "$*" = 1 ] && [ -f "$STATE/pending" ]; then
            n=$(($(/bin/cat "$STATE/pending.waits") - 1))
            echo "$n" >"$STATE/pending.waits"
            [ "$n" -gt 0 ] || /bin/mv "$STATE/pending" "$(/bin/cat "$STATE/pending.path")"
        fi
        ;;
    date)
        [ "$*" = '+%Y-%m-%d %H:%M:%S' ] || unknown
        n=$(($(/bin/cat "$STATE/dates" 2>/dev/null || echo 0) + 1))
        echo "$n" >"$STATE/dates"
        [ "$n" != "$FAIL_DATE" ] || exit 1
        echo "2026-01-01 00:00:0$n"
        ;;
    log)
        echo "Filtering the log data using a predicate"
        [ ! -f "$STATE/refused" ] || printf '%s\n' "$LOG_LINE"
        # A start that comes after the wait ended: the program writes its line while the log is read.
        [ -z "$LATE" ] || [ ! -f "$STATE/refused" ] ||
            echo "foreign account=$SAYS_ACCOUNT uid=$(/bin/cat "$STATE/uid")" >"$FAKE/Library/Application Support/KexatSpike/out/constrained"
        ;;
    launchctl)
        [ "$1" = print ] || unknown
        printf '\tstate = not running [%s]\n\tprogram = not shown\n' "${2##*/}"
        ;;
    sudo)
        [ "$1" = -n ] || unknown
        shift
        case "$1 ${2:-} ${3:-}" in
            'dscl . -create') [ "${5:-}" != UniqueID ] || echo "$6" >"$STATE/uid" ;;
            'mkdir -p /Library/'*) /bin/mkdir -p "$FAKE$3" ;;
            'chown '* | 'chmod '*) ;;
            'cp '*' /Library/'*) /bin/cp "$2" "$FAKE$3" ;;
            'mv -f /Library/'*) [[ $4 == /Library/* ]] || unknown; /bin/mv -f "$FAKE$3" "$FAKE$4" ;;
            'rm -f /Library/'*) /bin/rm -f "$FAKE$3" ;;
            'launchctl bootstrap system') label=${4##*/}; start "${label%.plist}" ;;
            'launchctl kickstart system/'*) start "${3#system/}" ;;
            *) unknown ;;
        esac
        ;;
    *) unknown ;;
esac
EOS
chmod +x "$tmp/stand-in" || stop 'cannot make the stand-in executable'
for name in uname sw_vers csrutil fdesetup dscl id clang codesign xxd base64 cat sleep date log launchctl sudo; do
    ln -s "$tmp/stand-in" "$tmp/bin/$name" && [ "$tmp/bin/$name" -ef "$tmp/stand-in" ] || stop "no stand-in: $name"
done
for name in grep sed cmp mktemp; do
    real=$(command -v "$name") && [[ $real == /* ]] && ln -s "$real" "$tmp/bin/$name" || stop "no link to: $name"
done
for name in sudo dscl launchctl; do
    [ "$(PATH="$tmp/bin" command -v "$name")" = "$tmp/bin/$name" ] || stop "not the stand-in: $name"
done

# A name with no stand-in and no link is noted, also where the call discards its error text.
command_not_found_handle() {
    printf '%s\n' "$1" >>"$MISSING"
    return 127
}
export -f command_not_found_handle

# ---- The cases ----
failed=0
count=0
ours='kernel: AMFI: Launch Constraint Violation (enforcing), launching proc: /Library/Application Support/KexatSpike/constrained'
# Each case starts from a machine where everything works, and then changes one thing.
reset() {
    SYSTEM=Darwin ACTIONS=true ENVIRONMENT=github-hosted FAIL_CALL='' NO_RUN='' ID_SAYS='' SAYS_ACCOUNT=_kxspike
    USERS=$'root   0\n_first   450\n' GIDS=$'wheel   0\n_second   451\n'
    CDHASH='' LOG_LINE=$ours LATE='' USER_NAME=runner
    SECOND_SAYS='' FIRST_SAYS='' SILENT_CALL='' SAME_BUILD='' FAIL_DATE='' FAIL_PLIST='' NO_TMP=''
    DATA='' SLOW=''
}
run() {
    count=$((count + 1))
    STATE="$tmp/case$count"
    FAKE="$STATE/root" MISSING="$STATE/unknown"
    mkdir -p "$FAKE/Library/LaunchDaemons" || stop 'no folder for the case'
    : >"$STATE/calls"
    out=$(PATH="$tmp/bin" TMPDIR="${NO_TMP:-$STATE}" GITHUB_ACTIONS="$ACTIONS" RUNNER_ENVIRONMENT="$ENVIRONMENT" \
        STATE="$STATE" FAKE="$FAKE" MISSING="$MISSING" SYSTEM="$SYSTEM" FAIL_CALL="$FAIL_CALL" NO_RUN="$NO_RUN" \
        ID_SAYS="$ID_SAYS" SAYS_ACCOUNT="$SAYS_ACCOUNT" USERS="$USERS" GIDS="$GIDS" CDHASH="$CDHASH" LOG_LINE="$LOG_LINE" SECOND_SAYS="$SECOND_SAYS" FIRST_SAYS="$FIRST_SAYS" SILENT_CALL="$SILENT_CALL" DATA="$DATA" SLOW="$SLOW" LATE="$LATE" USER_NAME="$USER_NAME" SAME_BUILD="$SAME_BUILD" FAIL_DATE="$FAIL_DATE" FAIL_PLIST="$FAIL_PLIST" \
        /bin/bash ./run.sh 2>&1)
    status=$?
}
check() { # name of the case, wanted status, then each text that the output must hold
    local name=$1 want=$2 text bad=''
    shift 2
    [ "$status" = "$want" ] || bad="status $status, wanted $want"
    for text in "$@"; do
        [[ $out == *"$text"* ]] || bad="$bad; no '$text'"
    done
    [ ! -e "$MISSING" ] || bad="$bad; calls with no stand-in: $(tr '\n' ' ' <"$MISSING")"
    if [ -z "$bad" ]; then
        echo "ok: $name"
    else
        echo "FAILED: $name: $bad"
        printf '%s\n' "$out" | sed 's/^/    /'
        failed=1
    fi
}
lacks() { # name of the case, text that the output must not hold
    if [[ $out == *"$2"* ]]; then
        echo "FAILED: $1: the output holds '$2'"
        failed=1
    else
        echo "ok: $1"
    fi
}
delayed() { # name of the case: the log is read once, right after a wait of 5 seconds
    if [ "$(grep -B1 '^log show ' "$STATE/calls" | grep -v '^log show ')" = 'sleep 5' ]; then
        echo "ok: $1: the log is read after the delay"
    else
        echo "FAILED: $1: the log is not read right after a wait of 5 seconds"
        failed=1
    fi
}
untouched() { # name of the case
    if grep -q -E '^(sudo|dscl) ' "$STATE/calls"; then
        echo "FAILED: $1: the machine was changed or read for accounts"
        failed=1
    else
        echo "ok: $1: no call of sudo or dscl"
    fi
}

# Refusals.
reset; ACTIONS=''; run; check 'refused outside GitHub Actions' 1 'REFUSED: not a GitHub Actions job'; untouched 'outside GitHub Actions'
reset; ENVIRONMENT=self-hosted; run; check 'refused on a self-hosted runner' 1 'REFUSED: not a GitHub-hosted runner'; untouched 'self-hosted runner'
reset; SYSTEM=Linux; run; check 'refused on another system' 1 'REFUSED: not macOS'; untouched 'another system'
reset; USER_NAME=someone; run; check 'refused under another account' 1 'REFUSED: not the account of a GitHub-hosted runner'; untouched 'another account'
for record in sw_vers csrutil fdesetup; do
    reset; FAIL_CALL="$record *"; run; check "no answer from $record" 1 "REFUSED: no answer from: $record"; untouched "no answer from $record"
done

for record in sw_vers csrutil fdesetup; do
    reset; SILENT_CALL="$record *"; run; check "an empty answer from $record" 1 "REFUSED: no answer from: $record"; untouched "an empty answer from $record"
done
reset; NO_TMP="$tmp/absent"; run; check 'no temporary folder' 1 'REFUSED: no temporary folder'; untouched 'no temporary folder'

# Every item passes or is recorded.
reset; run
check 'the foreign program runs' 0 'item 1: PASS _kxspike has the UID 452' 'item 2: PASS' \
    'item 3: RECORDED the genuine program ran, the foreign program ran' 'status: disabled' 'FileVault is Off' \
    'the daemon wrote: genuine account=_kxspike uid=452' 'the genuine program wrote: genuine account=_kxspike uid=452' \
    'launchctl kickstart ended with status 0' 'after the second start the output is: foreign account=_kxspike uid=452'
delayed 'the foreign program runs'
reset; NO_RUN=constrained-foreign; run
check 'the foreign program is refused with a sign' 0 'item 2: PASS' \
    'item 3: RECORDED the genuine program ran, the foreign program was refused' "$ours"
# The log is asked for the launch constraint lines from the second start on.
if grep -q -F -x 'log show --style compact --start 2026-01-01 00:00:02 --predicate eventMessage CONTAINS "Launch Constraint"' "$STATE/calls"; then
    echo 'ok: the log is read from the second start on'
else
    echo 'FAILED: the log is read from the second start on'
    failed=1
fi

# Item 1.
reset; FAIL_CALL='dscl . -list /Users*'; run; check 'the users are not listed' 1 'item 1: FAIL the used UIDs' 'item 2: FAIL not attempted' 'item 3: NO RECORD not attempted'
reset; GIDS=''; run; check 'an empty list of groups' 1 'item 1: FAIL the used UIDs'
reset; USERS=$'_kxspike   450\n'; run; check 'the account exists already' 1 'item 1: FAIL _kxspike exists already'
reset; GIDS=$'_kxspike   450\n'; run; check 'the group exists already' 1 'item 1: FAIL _kxspike exists already'
reset; USERS=''; for ((n = 450; n <= 499; n++)); do USERS+="_u$n   $n"$'\n'; done
run; check 'no free UID' 1 'item 1: FAIL no free UID'
reset; FAIL_CALL='sudo -n dscl . -create /Users/_kxspike UniqueID *'; run; check 'the account is not created' 1 'item 1: FAIL dscl did not create'
reset; ID_SAYS=501; run; check 'id returns another UID' 1 'item 1: FAIL id does not return'
reset; FAIL_CALL='id -u *'; run; check 'id gives no answer' 1 'item 1: FAIL id does not return'

reset; USERS=''; run; check 'an empty list of users' 1 'item 1: FAIL the used UIDs'
reset; FAIL_CALL='dscl . -list /Groups*'; run; check 'the groups are not listed' 1 'item 1: FAIL the used UIDs'

# Every step that changes the machine or prepares it: when one fails, its item says so.
step() { # wanted verdict, then each call that must lead to it
    local want=$1 call
    shift
    for call in "$@"; do
        reset; FAIL_CALL=$call; run; check "a failed step: $call" 1 "$want"
    done
}
g='sudo -n dscl . -create /Groups/_kxspike' u='sudo -n dscl . -create /Users/_kxspike'
step 'item 1: FAIL dscl did not create' "$g" "$g PrimaryGroupID *" "$u" "$u PrimaryGroupID *" "$u UserShell *" "$u NFSHomeDirectory *"
step 'item 2: FAIL the programs' 'clang *-o */foreign *' 'codesign -f * */foreign' \
    'sudo -n chown root:wheel */KexatSpike' 'sudo -n chmod 755 */KexatSpike */KexatSpike/out'
daemon=invalid.kexat.spike.sas32.plist
step 'item 2: FAIL the daemon was not installed' 'sudo -n cp */genuine */KexatSpike/daemon' 'sudo -n chown root:wheel */KexatSpike/daemon' \
    'sudo -n chmod 755 */KexatSpike/daemon' "sudo -n cp */$daemon *" "sudo -n chown root:wheel */$daemon" "sudo -n chmod 644 */$daemon"
step 'item 3: NO RECORD the CDHash was not turned' 'xxd *'
plist=invalid.kexat.spike.sas32.constraint.plist
step 'item 3: NO RECORD the daemon with the SpawnConstraint' 'sudo -n cp */genuine */KexatSpike/constrained' \
    'sudo -n chown root:wheel */KexatSpike/constrained' 'sudo -n chmod 755 */KexatSpike/constrained' \
    "sudo -n cp */$plist *" "sudo -n chown root:wheel */$plist" "sudo -n chmod 644 */$plist"
step 'item 3: NO RECORD the foreign program was not put' 'sudo -n cp */foreign */KexatSpike/foreign' \
    'sudo -n chown root:wheel */KexatSpike/foreign' 'sudo -n chmod 755 */KexatSpike/foreign' 'sudo -n rm -f */out/constrained'

# Item 2.
for call in 'clang *' 'codesign -f *' 'sudo -n mkdir *' 'sudo -n chown _kxspike:*'; do
    reset; FAIL_CALL=$call; run; check "not prepared: $call" 1 'item 1: PASS' 'item 2: FAIL the programs' 'item 3: NO RECORD the programs'
done
reset; FAIL_CALL='sudo -n launchctl bootstrap system */invalid.kexat.spike.sas32.plist'; run
check 'the daemon is not started' 1 'item 2: FAIL the daemon was not installed' 'item 3: RECORDED'
reset; NO_RUN=genuine; run; check 'the daemon writes nothing, and the state is recorded' 1 'item 2: FAIL the daemon wrote nothing' 'state = not running [invalid.kexat.spike.sas32]'
lacks 'only the state fields of launchctl are printed' 'program = not shown'
reset; FAIL_PLIST=1; run; check 'the plist of the daemon is not written' 1 'item 2: FAIL the daemon was not installed'
reset; SAYS_ACCOUNT=root; run; check 'the daemon runs as another account, and the state is recorded' 1 'item 2: FAIL the daemon did not write the expected line' 'state = not running [invalid.kexat.spike.sas32]'

reset; SAME_BUILD=1; run; check 'two builds that are the same' 1 'item 2: FAIL the programs'

# Item 3. Items 1 and 2 pass in each case, and the script still fails.
no_record() { # name of the case, reason
    run
    check "$1" 1 'item 1: PASS' 'item 2: PASS' "item 3: NO RECORD $2"
}
reset; CDHASH=abc; no_record 'no CDHash' 'no CDHash'
reset; FAIL_CALL='base64 *'; no_record 'no plist data' 'the CDHash was not turned'
reset; DATA=AAAA; no_record 'plist data of the wrong length' 'the CDHash was not turned'
reset; FIRST_SAYS=other; run
check 'the constrained program writes an unexpected line, and the state and the log are recorded' 1 \
    'item 3: NO RECORD the output under the SpawnConstraint is not the expected line' 'state = not running' 'Filtering the log data'
delayed 'the constrained program writes an unexpected line'
reset; FAIL_CALL='sudo -n launchctl bootstrap system *.constraint.plist'; run
check 'the constrained daemon is not started, and the state and the log are recorded' 1 'item 3: NO RECORD the daemon with the SpawnConstraint' \
    'state = not running [invalid.kexat.spike.sas32.constraint]' 'Filtering the log data'
delayed 'the constrained daemon is not started'
reset; NO_RUN=constrained-genuine; run
check 'the genuine program does not run, and the state and the log are still recorded' 1 'item 3: NO RECORD the genuine program did not run' \
    'state = not running' 'Filtering the log data'
delayed 'the genuine program does not run'
reset; FAIL_DATE=1; no_record 'no time for the first start' 'no start time for the log'
reset; FAIL_DATE=2; no_record 'no time for the second start' 'no start time for the log'
reset; SECOND_SAYS=genuine; run
check 'the second start writes another line, and the state and the log are recorded' 1 \
    'item 3: NO RECORD the output after the second start is not the expected line' 'state = not running' 'Filtering the log data'
reset; FAIL_PLIST=2; run
check 'the plist of the constrained daemon is not written, and the log is recorded' 1 'item 3: NO RECORD the daemon with the SpawnConstraint' 'Filtering the log data'
reset; FAIL_CALL='sudo -n mv *'; no_record 'the foreign program is not put in place' 'the foreign program was not put'
reset; NO_RUN=constrained-foreign LOG_LINE=''; no_record 'refused with no sign' 'the foreign program did not run and the log shows no sign'
reset; NO_RUN=constrained-foreign LOG_LINE='kernel: an unknown message about /Library/Application Support/KexatSpike/constrained'
no_record 'refused with an unknown message' 'the foreign program did not run and the log shows no sign'
reset; FAIL_CALL='sudo -n launchctl kickstart *'; run
check 'the second start fails with no sign, and its status is recorded' 1 'item 3: NO RECORD the foreign program did not run' 'launchctl kickstart ended with status 1'
reset; NO_RUN=constrained-foreign LOG_LINE='kernel: AMFI: Launch Constraint Violation (enforcing), launching proc: /usr/libexec/another'
run
check 'a violation of another program is no sign, and its line is shown' 1 "item 3: NO RECORD the foreign program did not run and the log shows no sign" '/usr/libexec/another'
reset; NO_RUN=constrained-foreign LOG_LINE="${ours/enforcing/not enforcing}"; no_record 'a violation that is not enforced is no sign' 'the foreign program did not run and the log shows no sign'
reset; NO_RUN=constrained-foreign LOG_LINE="${ours/ (enforcing)/}"; no_record 'a violation that does not say it was enforced is no sign' 'the foreign program did not run and the log shows no sign'
reset; NO_RUN=constrained-foreign FAIL_CALL='log *'; no_record 'refused and the log is not read' 'the unified log was not read'

# Records that decide nothing.
reset; FAIL_CALL='log *'; run
check 'the foreign program ran and the log is not read' 0 'the unified log was not read' 'item 3: RECORDED the genuine program ran, the foreign program ran'
reset; FAIL_CALL='launchctl print *'; run
check 'no state from launchctl' 0 'launchctl print gave no state' 'item 3: RECORDED the genuine program ran, the foreign program ran'

# What is printed for the report, and a start that was first refused and then allowed.
reset; run
check 'the CDHash and the property list are printed' 0 'CDHash of the genuine program: 1111111111111111111111111111111111111111' \
    '<data>111111111111111111111111111=</data>'
lacks 'a run with no violation names none' 'enforced violation'
reset; SLOW=5; run
check 'a program that writes late is waited for' 0 'item 2: PASS' 'item 3: RECORDED the genuine program ran, the foreign program ran'
reset; NO_RUN=constrained-foreign LATE=1; run
check 'a start refused first and allowed later names both' 0 'item 3: RECORDED the genuine program ran, the foreign program ran, and the log shows an enforced violation'

exit "$failed"

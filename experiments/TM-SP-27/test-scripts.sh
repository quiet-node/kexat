#!/bin/bash
# Checks run.sh and admin-other-user.sh, as an ordinary user, in a temporary folder. It runs parts of them, and copies of them that find
# only stub programs and a few harmless system tools, and whose folders lie in the temporary folder.
# It does not build or start probe.c or target.c and needs no guest: ./test-scripts.sh
# Where it may run: experiments/README.md (PRD PD-98 and PD-152).
# shellcheck disable=SC2016,SC2319 # quoted patterns are literal; $? is the status of the test just above
set -u
cd "$(dirname "$0")" || exit 2
tmp=$(mktemp -d) && tmp=$(cd "$tmp" && pwd -P) || exit 2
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
echo 'OBSERVED | case=a' >"$tmp/other-user.txt"
HERE=. /bin/bash "$tmp/part.sh" </dev/null >"$tmp/shown.txt"
[ "$(tail -n 2 "$tmp/shown.txt")" = $'OBSERVED | case=a\nINCONCLUSIVE | reader=nobody | the other-user part was not run to its end' ]
check "run.sh shows what an unfinished other-user part printed and calls the part INCONCLUSIVE" $?

printf '#!/bin/sh\necho "PROBE $*"\n' >"$tmp/bin/probe"
: >"$tmp/session"
touch "$tmp/plain.env" "$tmp/plain.stdin"
echo '3 held held' >"$tmp/plain.status"
echo '4 held not-held' >"$tmp/plain-gc.status"
export REPORT="$tmp/home/Library/Logs/DiagnosticReports/kxspike-cplain 1.ips"
mkdir -p "${REPORT%/*}"
touch "$tmp/crash.env" "$tmp/crash.stdin"
echo '3 held held' >"$tmp/crash.status"
{
    echo 'launch() { [ -s "$OUT/$1.status" ] || return 1; [ -z "${REPORT_PID:-}" ] || echo "\"pid\" : $REPORT_PID," >"$REPORT"; }'
    echo 'sleep() { :; }'
    echo 'ps() { [ "$4" != 3 ] || echo "sleep 3607"; }' # only process 3 has become /bin/sleep
    grep '^APPLE_CONTROL=' run.sh
    part '^wait_for_file() {' '^}' run.sh
    part '^read_status() {' '^}' run.sh
    part '^probe_live() {' '^}' run.sh
    part '^parent_and_grandchild() {' '^}' run.sh
    part '^inherited() {' '^}' run.sh
    part '^apple_target() {' '^}' run.sh
    part '^crash_report() {' '^}' run.sh | sed "s| /Library/Logs/DiagnosticReports| '$tmp/system-reports'|"
    echo '"$@"'
} >"$tmp/run-part.sh"
/bin/bash "$tmp/run-part.sh" parent_and_grandchild plain x >"$tmp/shown.txt"
grep -q 'PROBE live plain .*env=.*stdin=' "$tmp/shown.txt" && grep -q 'PROBE live plain-grandchild .*env=' "$tmp/shown.txt"
check "the child is probed for both values and the grandchild for the environment value" $?
! grep -q 'PROBE live plain-grandchild .*stdin=' "$tmp/shown.txt"
check "the grandchild is not probed for a value it never held" $?
grep -q '^OBSERVED VISIBLE | case=plain-grandchild .*value=env ' "$tmp/shown.txt" && grep -q '^OBSERVED NOT VISIBLE | case=plain-grandchild .*value=stdin ' "$tmp/shown.txt"
check "a value the grandchild holds is reported as visible and one it does not hold as not visible" $?
/bin/bash "$tmp/run-part.sh" inherited env unknown a | grep -q '^INCONCLUSIVE | case=a '
check "an unknown report of the grandchild is INCONCLUSIVE" $?
sed -n '/^while read/,$p' admin-other-user.sh >"$tmp/part.sh"
/bin/bash "$tmp/part.sh" >"$tmp/shown.txt"
grep -q 'PROBE --as-nobody live plain-grandchild .*env=' "$tmp/shown.txt" && ! grep -q 'plain-grandchild .*stdin=' "$tmp/shown.txt"
check "the other-user part does not probe the grandchild for it either" $?

: >"$tmp/session"
HOME="$tmp/home" REPORT_PID=31 /bin/bash "$tmp/run-part.sh" crash_report crash kxspike-cplain >"$tmp/shown.txt"
grep -q '^INCONCLUSIVE | case=crash route=crash-report | no readable report' "$tmp/shown.txt" && [ ! -s "$tmp/session" ]
check "the crash report of a process with a longer pid is not taken" $?
HOME="$tmp/home" REPORT_PID=3 /bin/bash "$tmp/run-part.sh" crash_report crash kxspike-cplain >"$tmp/shown.txt"
/bin/bash "$tmp/part.sh" >>"$tmp/shown.txt"
probed="file crash $REPORT kxspike-cplain env=$tmp/crash.env stdin=$tmp/crash.stdin"
grep -qxF "PROBE $probed" "$tmp/shown.txt" && grep -qxF "PROBE --as-nobody $probed" "$tmp/shown.txt"
check "both readers probe the crash report of the process for its values" $?

ends() { # case, status of its child, status of the grandchild, number of probes, last line expected, function, its arguments
    printf '%s' "$2" >"$tmp/$1.status"
    printf '%s' "$3" >"$tmp/$1-gc.status"
    HOME="$tmp/home" /bin/bash "$tmp/run-part.sh" "${@:6}" >"$tmp/shown.txt"
    [ "$(tail -n 1 "$tmp/shown.txt")" = "$5" ] && [ "$(grep -c '^PROBE ' "$tmp/shown.txt")" = "$4" ]
    check "child '$2', grandchild '$3', $4 probes: $5" $?
}
family=(parent_and_grandchild plain x)
crash=(crash_report crash kxspike-cplain)
touch "$tmp/apple.env" "$tmp/apple.stdin"
ends plain "" "" 0 "INCONCLUSIVE | case=plain | the child did not start" "${family[@]}"
ends plain "3 held not-held" "4 held held" 0 "INCONCLUSIVE | case=plain | the child does not hold both values" "${family[@]}"
ends plain "3 not-held held" "4 held held" 0 "INCONCLUSIVE | case=plain | the child does not hold both values" "${family[@]}"
ends plain "3 held held" "" 1 "INCONCLUSIVE | case=plain-grandchild | the grandchild did not start" "${family[@]}"
ends plain "3 held held" "4 not-held held" 1 "INCONCLUSIVE | case=plain-grandchild | the grandchild does not hold the environment value" "${family[@]}"
ends apple "" "" 0 "INCONCLUSIVE | case=apple | the launcher did not start" apple_target
ends apple "5 held held" "" 0 "INCONCLUSIVE | case=apple | the process did not become /bin/sleep" apple_target
ends apple "3 not-held held" "" 0 "INCONCLUSIVE | case=apple | the launcher does not hold the value" apple_target
ends apple "3 held held" "" 1 "PROBE live apple 3 3607 env=$tmp/apple.env" apple_target
ends crash "" "" 0 "INCONCLUSIVE | case=crash | the child did not start" "${crash[@]}"
REPORT_PID=3 ends crash "3 held not-held" "" 0 "INCONCLUSIVE | case=crash | the child does not hold both values" "${crash[@]}"
REPORT_PID=3 ends crash "3 not-held held" "" 0 "INCONCLUSIVE | case=crash | the child does not hold both values" "${crash[@]}"
# The report of process 3 from the checks above is still there, but it is older than this start.
ends crash "3 held held" "" 0 "INCONCLUSIVE | case=crash route=crash-report | no readable report after 180 seconds" "${crash[@]}"

printf '#!/bin/sh\nexit 1\n' >"$tmp/bin/probe"
REPORT_PID=3 ends crash "3 held held" "" 0 "INCONCLUSIVE | case=crash reader=same-user | the probe ended with an error" "${crash[@]}"
/bin/bash "$tmp/run-part.sh" probe_live a 11 c a | grep -q '^INCONCLUSIVE | case=a reader=same-user '
check "a failed probe of the same user is reported as INCONCLUSIVE" $?

# From here on whole copies of the two scripts run. The stubs describe a guest where nothing is wrong. A variable changes one answer.

stub() { # path, body
    printf '#!/bin/sh\n%s\n' "$2" >"$1"
    chmod +x "$1"
}

unset OUT BIN PIDS SSH_CONNECTION
export CALLS="$tmp/calls" CHILD="$tmp/child" HOME="$tmp/Users/a"
mkdir -p "$tmp/stubs" "$tmp/planted" "$tmp/copy" "$HOME"
sip="System Integrity Protection status: enabled."
# The stand-in for the target programs reports that it holds no value, so run.sh probes nothing.
stub "$CHILD" 'echo "child ${0##*/} $1 $2" >>"$CALLS"
echo "0 x x" >"$3"'
stub "$tmp/stubs/sysctl" 'echo "${GUEST:-1}"'
stub "$tmp/stubs/id" '[ "$1" = -u ] && echo "${USER_ID:-0}"'
stub "$tmp/stubs/csrutil" 'echo "${SIP:-'"$sip"'}"'
stub "$tmp/stubs/xcode-select" '[ -z "${NO_TOOLS:-}" ]'
stub "$tmp/stubs/clang" 'echo clang >>"$CALLS"
for word; do
    if [ "${before:-}" = -o ]; then
        [ "${word##*/}" != "${NO_BUILD:-}" ] || exit 1
        /bin/cp "$CHILD" "$word"
    fi
    before=$word
done'
stub "$tmp/stubs/codesign" 'for word; do :; done
name=${word##*/}
if [ "$1" = -f ]; then [ "$name" != "${NO_SIGN:-}" ]; exit; fi
runtime=
case $name in *hard) runtime=,runtime ;; esac
if [ "$name" = "${WRONG_FLAG:-}" ]; then
    if [ -n "$runtime" ]; then runtime=; else runtime=,runtime; fi
fi
echo "flags=0x2(adhoc$runtime)" >&2'
stub "$tmp/stubs/xxd" '[ -n "${NO_VALUE:-}" ] || exec /usr/bin/xxd "$@"'
stub "$tmp/stubs/sleep" 'exec /bin/sleep 0.1'
for name in sw_vers ps dscl; do
    stub "$tmp/stubs/$name" :
done
for tool in /bin/cat /bin/mkdir /bin/rm /usr/bin/dirname /usr/bin/grep /usr/bin/head /usr/bin/mktemp /usr/bin/tee /usr/bin/touch /usr/bin/tr /usr/bin/wc /bin/date; do
    ln -s "$tool" "$tmp/stubs/"
done
for script in run.sh admin-other-user.sh; do
    sed -e "s|^export PATH=/usr/bin:/bin:/usr/sbin:/sbin\$|export PATH='$tmp/stubs'|" -e "s|=~ ^/Users/|=~ ^$tmp/Users/|" "$script" >"$tmp/copy/$script"
done

run() { # settings NAME=VALUE, script, arguments. Sets shown and status.
    local settings=()
    while [[ $1 == *=* ]]; do
        settings+=("$1")
        shift
    done
    local script=$1
    shift
    : >"$CALLS"
    shown=$(env PATH="$tmp/stubs" ${settings[@]+"${settings[@]}"} /bin/bash "$tmp/copy/$script" "$@" 2>&1 </dev/null)
    status=$?
}

refuses() { # description, status expected, whole output expected, then as for run. Nothing may be written or started before the refusal.
    local what=$1 code=$2 text=$3 before
    shift 3
    before=$(find "$HOME" -ls)
    run "$@"
    [ "$status" = "$code" ] && [ "$shown" = "$text" ] && [ ! -s "$CALLS" ] && [ "$(find "$HOME" -ls)" = "$before" ]
    check "$what" $?
}

stops() { # description, last line expected, then as for run
    local what=$1 text=$2
    shift 2
    run "$@"
    [ "$status" = 2 ] && [ "${shown##*$'\n'}" = "INCONCLUSIVE | setup | $text" ]
    check "$what" $?
}

for name in sysctl id; do
    stub "$tmp/planted/$name" 'echo planted >>"$CALLS"'
done

# run.sh

refuses "run.sh refuses to start outside a virtual machine" 2 "INCONCLUSIVE | setup | not a guest: refusing to start" GUEST=0 USER_ID=501 run.sh
refuses "run.sh ignores programs planted in the caller's PATH" 2 "INCONCLUSIVE | setup | not a guest: refusing to start" GUEST=0 PATH="$tmp/planted" run.sh
refuses "run.sh refuses to start as root" 2 "INCONCLUSIVE | setup | run as the ordinary guest user, not as root" USER_ID=0 run.sh
refuses "run.sh refuses a remote login" 2 "INCONCLUSIVE | setup | remote login: use the Terminal app on the guest's own screen" \
    USER_ID=501 SSH_CONNECTION="192.0.2.1 1 192.0.2.2 22" run.sh
custom="System Integrity Protection status: unknown (Custom Configuration)."
refuses "run.sh refuses to start when SIP is not plainly enabled" 2 "$custom"$'\n'"INCONCLUSIVE | setup | SIP is not plainly enabled" USER_ID=501 SIP="$custom" run.sh
refuses "run.sh refuses to start without the Command Line Tools" 2 "$sip"$'\n'"INCONCLUSIVE | setup | Command Line Tools are missing (clang)" USER_ID=501 NO_TOOLS=1 run.sh
stops "run.sh stops when it cannot make its folder" "cannot create the output directory" USER_ID=501 HOME="$tmp/none" run.sh
stops "run.sh stops when a program cannot be built" "cannot build kxspike-plain" USER_ID=501 NO_BUILD=kxspike-plain run.sh
stops "run.sh stops when a program cannot be signed" "cannot sign kxspike-plain" USER_ID=501 NO_SIGN=kxspike-plain run.sh
stops "run.sh stops when a value cannot be generated" "cannot generate a value" USER_ID=501 NO_VALUE=1 run.sh
for name in kxspike-hard kxspike-chard; do
    stops "run.sh stops when $name lacks the hardened runtime" "hardened runtime flag is missing" USER_ID=501 WRONG_FLAG="$name" run.sh
done
stops "run.sh stops when kxspike-plain has the hardened runtime" "the plain program has the hardened runtime" USER_ID=501 WRONG_FLAG=kxspike-plain run.sh
run USER_ID=501 run.sh
[ "$status" = 0 ] && [[ $shown == *"info | /bin/sleep flags="*"raw output: $HOME/invalid.kexat.spike.tm-sp-27."* ]]
check "run.sh passes every start check in a guest where nothing is wrong" $?
[[ $shown == *$'\nINCONCLUSIVE | reader=nobody | the other-user part was not run to its end\n'* ]]
check "run.sh reports a skipped other-user part as INCONCLUSIVE" $?
[ "$(grep '^child ' "$CALLS")" = "child kxspike-plain plain-control spawn
child kxspike-hard hardened-control spawn
child kxspike-plain apple-launcher apple
child kxspike-cplain crash-plain-control crash
child kxspike-chard crash-hardened-control crash" ]
check "run.sh starts every case with its own program" $?

# admin-other-user.sh

spike="$HOME/invalid.kexat.spike.tm-sp-27.Ab12Cd"
for folder in "$spike" "$spike/below" "$HOME/other.Ab12Cd" "$tmp/Shared/evil"; do
    mkdir -p "$folder/bin"
    echo 'live a 11 c a' >"$folder/session"
    stub "$folder/bin/probe" 'echo "PROBE $*"'
done
ln -s "$tmp/Shared/evil" "$HOME/invalid.kexat.spike.tm-sp-27.link"
ln -s "$spike" "$HOME/link"

refuses "the root script refuses to start outside a virtual machine" 2 "INCONCLUSIVE | not a guest: refusing to start" GUEST=0 admin-other-user.sh "$spike"
refuses "the root script ignores programs planted in the caller's PATH" 2 "INCONCLUSIVE | not a guest: refusing to start" GUEST=0 PATH="$tmp/planted" admin-other-user.sh "$spike"
refuses "the root script refuses to start without root" 2 "INCONCLUSIVE | needs root" USER_ID=501 admin-other-user.sh "$spike"
usage="usage: admin-other-user.sh <output directory printed by run.sh>"
refuses "the root script refuses to start without a folder" 64 "$usage" admin-other-user.sh
refuses "the root script refuses a second argument" 64 "$usage" admin-other-user.sh "$spike" x

foreign="INCONCLUSIVE | not an output directory of this spike"
refuses "the root script refuses a folder of another name" 2 "$foreign" admin-other-user.sh "$HOME/other.Ab12Cd"
refuses "the root script refuses a folder below the spike's folder" 2 "$foreign" admin-other-user.sh "$spike/below"
refuses "the root script refuses a path that leads out of the spike's folder" 2 "$foreign" admin-other-user.sh "$spike/../../../Shared/evil"
refuses "the root script refuses a link with the spike's name that leads elsewhere" 2 "$foreign" admin-other-user.sh "$HOME/invalid.kexat.spike.tm-sp-27.link"
for folder in "$spike" "$HOME/link"; do
    run admin-other-user.sh "$folder"
    [ "$status" = 0 ] && [[ $shown == *"PROBE --as-nobody live a 11 c env=$spike/a.env"*"other-user part complete" ]]
    check "the root script accepts the folder run.sh makes, given as ${folder##*/}" $?
done

unprepared="INCONCLUSIVE | run.sh has not prepared this directory"
mv "$spike/bin/probe" "$tmp/probe"
refuses "the root script refuses a folder without the probe" 2 "$unprepared" admin-other-user.sh "$spike"
mv "$tmp/probe" "$spike/bin/probe"
: >"$spike/session"
refuses "the root script refuses a folder without recorded objects" 2 "$unprepared" admin-other-user.sh "$spike"

[ "$failures" = 0 ]

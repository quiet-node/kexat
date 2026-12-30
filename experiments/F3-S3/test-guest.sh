#!/bin/bash
# Test of guest.sh. CI starts it on a GitHub-hosted runner: bash experiments/F3-S3/test-guest.sh
# It is not run on a development machine (ADR 0042, amendment of 2026-12-25).
# It runs a copy of guest.sh beside stand-ins for the scripts that guest.sh starts, with a
# PATH that holds only stand-ins and a fixed list of ordinary tools, and a home in a
# temporary folder. It needs no guest, no root and no network, and changes nothing outside
# that folder. What the real scripts and macOS print is not tested here.
# shellcheck disable=SC2016,SC2319 # quoted patterns are literal; $? is the status of the test just above
set -u
cd "$(dirname "$0")" || exit 1
tmp=$(mktemp -d) || exit 1
trap 'rm -rf "$tmp"' EXIT
export CALLS="$tmp/calls" RIGHT="$tmp/right" COUNT="$tmp/count"
failures=0

check() { # description, status of the test
    if [ "$2" = 0 ]; then
        echo "ok: $1"
    else
        echo "FAILED: $1"
        failures=$((failures + 1))
    fi
}

# ---- The stops before a script starts (PRD PD-152). Each ends the test with exit 1. ----
stop() { # what is wrong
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
temporary() { # the TMPDIR of a shell
    case $1 in "$tmp"/?*) [ -d "$1" ] && return ;; esac
    stop "a shell would keep temporary files outside the folder of the test: $1"
}
# Every shell that the test starts gets this TMPDIR. bash 3.2 of macOS does not use it for here-documents:
# those go to the temporary folder of the system.
mkdir "$tmp/tmpdir" && export TMPDIR="$tmp/tmpdir" || stop 'no folder for temporary files'
temporary "$(/bin/sh -c 'printf %s "${TMPDIR-}"')"

mkdir "$tmp/bin" "$tmp/F3-S3" || stop 'no folders for the stand-ins'
# If NTH_FAILS is "<tool> <n>", the calls of that tool are counted in the file $COUNT, and call n
# does its work and then fails, so that only its exit status tells. At its end it notes that in
# $CALLS. "real" is the path of the tool itself.
counted='if [ "${NTH_FAILS%% *}" = "${0##*/}" ]; then
    calls=0
    [ ! -s "$COUNT" ] || read -r calls <"$COUNT"
    calls=$((calls + 1))
    echo "$calls" >"$COUNT"
    if [ "$calls" -eq "${NTH_FAILS#* }" ]; then
        trap "echo ${0##*/} failed >>$CALLS" 0
        { "$real" "$@"; exit 2; }
    fi
fi
'
wrapper() { # name of a tool, the lines of its stand-in after the counted ones
    real=$(command -v "$1") && [[ $real == /* ]] || stop "no program behind the stand-in of $1"
    stub "$tmp/bin/$1" "real=$real
$counted$2"
}
for tool in dirname tail; do wrapper "$tool" 'exec "$real" "$@"'; done
stub "$tmp/bin/sysctl" 'if [ "$*" = "-n kern.hv_vmm_present" ]; then echo "${GUEST-1}"; else echo "UNEXPECTED sysctl $*" >>"$CALLS"; fi'
stub "$tmp/bin/id" 'if [ "$*" = -u ]; then echo "${USER_ID-501}"; else echo "UNEXPECTED id $*" >>"$CALLS"; fi'
# GREP_FAILS is a pattern of the call that fails.
wrapper grep 'case "$*" in ${GREP_FAILS-}) echo "grep: failed" >&2; exit 2 ;; esac
exec "$real" "$@"'
wrapper awk '[ -z "${AWK_FAILS-}" ] || { echo part; exit 1; }
exec "$real" "$@"'
# TEE_FAILS is the kind of the text that is not saved well, although all of it is in the file.
wrapper tee '"$real" "$@"
case "$*" in *-"${TEE_FAILS-none}".txt) exit 1 ;; esac'
# The administrator's right lasts from a command that ran with it until -k takes it back.
stub "$tmp/bin/sudo" 'echo "ADMIN $*" >>"$CALLS"
case "$*" in
    -k) [ -n "${KEEPS_RIGHT-}" ] || PATH=/usr/bin:/bin rm -f "$RIGHT" ;;
    "-n true") [ -e "$RIGHT" ] ;;
    "/bin/bash ./"*) if [ -n "${MISTYPED-}" ]; then echo "3 incorrect password attempts" >&2; exit 1; fi; : >"$RIGHT"; exec "$@" ;;
    *) exit 1 ;;
esac'

cp guest.sh "$tmp/F3-S3/guest.sh"
{ cat common.sh; printf 'PATH=%s\n' "$tmp/bin"; } >"$tmp/F3-S3/common.sh"
stub "$tmp/F3-S3/admin-setup.sh" 'echo setup >>"$CALLS"
case "${SETUP_FAILS-}" in early) echo "REFUSED: no free id" >&2; exit 1 ;; silent) exit 0 ;; esac
echo "SETUP DONE: _kxspike has id 450. Next: admin-verify.sh"
[ -z "${SETUP_FAILS-}" ]'
stub "$tmp/F3-S3/admin-verify.sh" 'echo check >>"$CALLS"
case "${CHECK-intact}" in
    intact) echo "INTACT: 12 files, owner _kxspike, 0700 and 0600, unchanged since setup" ;;
    changed) echo "CHANGED: wrong owner or mode:"; exit 1 ;;
    refused) echo "REFUSED: not a guest" >&2; exit 1 ;;
    late) echo "INTACT: 12 files"; exit 1 ;;
    silent) ;;
esac'
# RESULT is the verdict of the clause read; GRANT the state of the grant, empty for none.
stub "$tmp/F3-S3/run.sh" 'PATH=/usr/bin:/bin
echo "probe $1" >>"$CALLS"
[ -z "${PROBE_STOPS-}" ] || { echo "REFUSED: SIP is off" >&2; exit 1; }
[ -z "${PROBE_BREAKS-}" ] || { printf "GRANT for mode %s: proven\nread\t%s\tcat\texit 0\n" "$1" "$PROBE_BREAKS"; exit 130; }
if [ "$1" = override ]; then read -r answer; echo "typed $answer" >>"$CALLS"; echo "tester statement: $answer"; fi
runs="$HOME/kexat-spike-F3-S3"
mkdir -p "$runs"
set -- "$1" "$runs/2027010$(ls "$runs" | wc -l | tr -d " ")T030405Z-$1"
mkdir "$2" "$2/raw"
for name in environment checks summary targets; do echo text >"$2/$name.txt"; done
echo text >"$2/raw/listing"
[ -z "${GRANT-proven}" ] || echo "GRANT for mode $1: ${GRANT-proven}"
for clause in list read rename delete extra-change; do
    verdict=PASS
    [ "$clause" != "${CLAUSE-read}" ] || verdict="${RESULT-PASS}"
    printf "CLAUSE %-12s %-12s (3 checks, 0 fail, 0 inconclusive)\n" "$clause" "$verdict"
done
echo "Raw output: $2"
exit "${PROBE_ENDS-0}"'

# The copies are whole, the common.sh copy ends with the PATH of the test, and no stand-in is missing.
copied() { # a copy of common.sh
    [ -s "$1" ] && [ "$(tail -n 1 "$1")" = "PATH=$tmp/bin" ] && sed '$d' "$1" | cmp -s - common.sh
}
cmp -s guest.sh "$tmp/F3-S3/guest.sh" && copied "$tmp/F3-S3/common.sh" || stop 'not the copies that the test made'
set -- "$tmp/bin"/*
[ $# -eq 8 ] || stop 'bin/ does not hold the eight stand-ins'
set -- "$tmp/F3-S3"/*
[ $# -eq 5 ] || stop 'F3-S3/ does not hold its five files'

# Each stop, shown on a case that must end the test.
stops() { # what is shown, then the command
    status=0
    said=$(shift && "$@") || status=$?
    [ "$status" = 1 ] && [[ $said == FAILED:* ]]
    check "$1" $?
}
mkdir "$tmp/cases" && : >"$tmp/cases/empty" && printf '#!/bin/sh\nexit' >"$tmp/cases/cut" &&
    chmod +x "$tmp/cases/empty" "$tmp/cases/cut" || stop 'cannot write the failing cases'
stops 'a missing stand-in ends the test' stood "$tmp/cases/missing" 'exit 0'
stops 'an empty stand-in ends the test' stood "$tmp/cases/empty" 'exit 0'
stops 'a stand-in that is cut short ends the test' stood "$tmp/cases/cut" 'exit 0'
stops 'a folder for temporary files outside that of the test ends it' temporary /tmp
! copied common.sh
check 'a copy of common.sh without the PATH of the test is refused' $?
[ "$failures" -eq 0 ] || exit 1

# The scripts of this folder and probe.pl are those whose commands were read against the stand-ins (checked.sh).
. ./checked.sh || exit 1
pinned . "$CHECKED"
mkdir "$tmp/changed" && cp guest.sh common.sh run.sh admin-setup.sh admin-verify.sh probe.pl "$tmp/changed/" &&
    echo 'kexat-new-call 2> /dev/null' >>"$tmp/changed/guest.sh" || stop 'cannot write the failing cases'
stops 'a changed script ends the test' pinned "$tmp/changed" "$CHECKED"
stops 'a line that is missing in checked.sh ends the test' pinned . "$(echo "$CHECKED" | sed 1d)"
stops 'a line too many in checked.sh ends the test' pinned . "$CHECKED
1 2 other.sh"
case "$(changed_scripts "$tmp/changed" "$CHECKED")" in *'(guest.sh)'*'then update the line'*) true ;; *) false ;; esac
check 'the stop names the changed script and what to do' $?
[ "$failures" -eq 0 ] || exit 1

# A hosted runner gives root rights without a password, so the copy must find only what is in bin/.
# The three lines of guest.sh that name a path. The word that gives the administrator's right is left out of them,
# since test-scripts.sh searches the files of this folder for it.
listed="$(printf '%s\n' '    step check /bin/bash ./admin-verify.sh' '    step setup /bin/bash ./admin-setup.sh' \
    'step probe /bin/bash ./run.sh "$mode"')"
no_path() { # a script. The lines of it that name a path are the listed ones, and no other.
    [ -r "$1" ] && [ "$(named_lines "$1" | sed -E 's/^( *step (check|setup)) su[d]o /\1 /')" = "$listed" ]
}
found="$(. "$tmp/F3-S3/common.sh" && for tool in "$tmp"/bin/*; do
    [ "$(command -v "${tool##*/}")" = "$tool" ] || echo "${tool##*/}"
done)" || stop 'cannot read the copy of common.sh'
[ -z "$found" ] && [ "$(grep -c '^\. \./common\.sh || exit 1$' guest.sh)" = 1 ] &&
    no_path guest.sh
check "the copy of guest.sh finds commands only in bin/" $?
# Among them each form that the checks before these lists refused.
for line in 'PATH=/x' 'CDPATH=/x' 'PATH+=:/x' 'SPIKE_ROOT=/x' 'SPIKE_ROOT+=/x' 'command -p x' '/usr/x' '/bin/x' \
    '/sbin/x' '/opt/x' 'export PATH' '/bin/bashbug x' '/usr/bin/bash x'; do
    { cat guest.sh && printf '%s\n' "$line"; } >"$tmp/changed/word" || stop 'cannot write the failing cases'
    ! no_path "$tmp/changed/word"
    check "a further line that names a path is refused: $line" $?
done
[ "$failures" -eq 0 ] || exit 1

# A name for which there is no stand-in: bash 4 or newer calls this function also where the call discards its error
# text, and the run then ends the test. It does not see a name that holds a slash, that exec starts or that a program
# other than bash starts. bash 3.2 of macOS has no such function: there the pinned files and the reading stand.
export MISSING="$tmp/missing"
command_not_found_handle() {
    printf '%s\n' "$1" >>"$MISSING"
    printf '%s: command not found\n' "$1" >&2
    return 127
}
export -f command_not_found_handle

number=0
new_home() {
    number=$((number + 1))
    home="$tmp/home$number"
    mkdir -p "$home/kexat-screen"
    rm -f "$RIGHT"
}
sentence='override on with Bypass System Protections and not Choose Apps, accessibility off, full disk access off'
run() { # mode. The variables above change one part of the allowed environment.
    : >"$CALLS"
    rm -f "$MISSING"
    status=0
    printf '%s\n' "$sentence" | env -u SSH_CONNECTION PATH="$tmp/bin" ${SSH:+"SSH_CONNECTION=$SSH"} HOME="$home" \
        TERM_PROGRAM="${TERMINAL-Apple_Terminal}" /bin/bash "$tmp/F3-S3/guest.sh" "$@" >"$tmp/said.txt" 2>&1 || status=$?
    [ ! -e "$MISSING" ] || stop "guest.sh $* calls a program that has no stand-in: $(head -n 1 "$MISSING")"
    if grep -q 'command not found' "$tmp/said.txt"; then
        stop "guest.sh $* calls only the commands that the test knows: $(grep -m 1 'command not found' "$tmp/said.txt")"
    fi
    if grep -q '^UNEXPECTED ' "$CALLS"; then
        stop "guest.sh $* only reads with sysctl and id: $(grep -m 1 '^UNEXPECTED ' "$CALLS")"
    fi
}
export_only() { # NAME=value, mode
    export "${1?}"
    run "$2"
    unset "${1%%=*}"
}
if [[ $OSTYPE != darwin* ]]; then
    new_home
    awk '{ print } $0 == ". ./common.sh || exit 1" { print "kexat-new-call 2> /dev/null" }' guest.sh \
        >"$tmp/F3-S3/guest.sh" || stop 'cannot write the failing cases'
    answer=$(run baseline)
    [ $? = 1 ] && [[ $answer == 'FAILED: '*'no stand-in: kexat-new-call' ]]
    check 'a call with no stand-in ends the test, also when it discards its error text' $?
    cp guest.sh "$tmp/F3-S3/guest.sh" && cmp -s guest.sh "$tmp/F3-S3/guest.sh" || stop 'not the copy that the test made'
fi
calls() { [ "$(cat "$CALLS")" = "$1" ]; }
screens() { [ "$(cd "$home/kexat-screen" && printf '%s ' *)" = "$1 " ]; }
refused() { # words of the refusal, the last line; no package
    [ "$status" -eq 1 ] && tail -n 1 "$tmp/said.txt" | grep -q "^REFUSED: .*$1" && [ ! -e "$home/F3-S3-output.txt" ]
}
finished() { # the package exists and guest.sh says that the guest is finished
    [ "$status" -eq 1 ] && grep -q '^GUEST FINISHED: ' "$tmp/said.txt" && [ -s "$home/F3-S3-output.txt" ]
}
packed() { # the names in the package
    sed -n 's/^FILE //p' "$home/F3-S3-output.txt"
}
begins_with_check() { [ "$(head -n 2 "$CALLS")" = "ADMIN /bin/bash ./admin-verify.sh
check" ]; }
# README.md, step 11: the package of the fda run is renamed before a further run.
keep_package() {
    [ ! -e "$home/F3-S3-output.txt" ] || mv "$home/F3-S3-output.txt" "$home/F3-S3-output-fda.txt"
}
after() { # the modes that have run, with status 0, in a new home, and no package left
    new_home
    local mode
    for mode in "$@"; do
        run "$mode"
        [ "$status" -eq 0 ] || check "the preparation of a case: $mode" 1
        keep_package
    done
}

probe_calls='ADMIN -k
ADMIN -n true
probe MODE
ADMIN /bin/bash ./admin-verify.sh
check'

# ---- The three runs ----
new_home
run baseline
[ "$status" -eq 0 ] && calls "ADMIN /bin/bash ./admin-setup.sh
setup
ADMIN /bin/bash ./admin-verify.sh
check
${probe_calls/MODE/baseline}"
check "baseline: setup, check, probe without the administrator's right, check" $?
screens '01-baseline-setup.txt 02-baseline-check.txt 03-baseline-probe.txt 04-baseline-check.txt'
check "baseline saves the text of each script in its own file" $?
grep -q '^INTACT: ' "$home/kexat-screen/02-baseline-check.txt" && [ "$(grep -c '^CLAUSE ' "$home/kexat-screen/03-baseline-probe.txt")" = 5 ]
check "the files hold the text" $?
[ "$(grep '^CLAUSE ' "$tmp/said.txt")" = "$(grep '^CLAUSE ' "$home/kexat-screen/03-baseline-probe.txt")" ] && [ "$(grep -cE 'PASS|FAIL|INCONCLUSIVE' "$tmp/said.txt")" = 5 ]
check "the verdict lines reach the screen unchanged, and guest.sh adds none" $?
[ ! -e "$home/F3-S3-output.txt" ]
check "baseline makes no package" $?
run fda
[ "$status" -eq 0 ] && calls "${probe_calls/MODE/fda}"
check "fda: probe, check, with the check of the run before" $?
packed | grep -q -- '-fda/summary.txt$' && ! packed | grep -q override && grep -q '^PACKAGE: ' "$tmp/said.txt"
check "the package after fda holds that run and no override run" $?
run override
[ "$status" -eq 1 ] && calls '' && grep -q 'guest.sh starts nothing.*first rename this one (README.md, steps 11 and 13)$' "$tmp/said.txt"
check "override does not start beside the package of the fda run, and says to rename it" $?
keep_package
run override
[ "$status" -eq 0 ] && calls "ADMIN -k
ADMIN -n true
probe override
typed $sentence
ADMIN /bin/bash ./admin-verify.sh
check"
check "override: the sentence that is typed reaches the script" $?
expected="$(cd "$home" && printf '%s\n' kexat-screen/*.txt kexat-spike-F3-S3/*/{environment,checks,summary}.txt kexat-spike-F3-S3/*-baseline/targets.txt)"
[ "$(cat "$home/F3-S3-output.txt")" = "$(cd "$home" && for file in $expected; do echo "FILE $file"; sed 's/^/:/' "$file"; done; echo END)" ] &&
    [ "$(printf '%s\n' "$expected" | wc -l)" -eq 18 ]
check "the package after override holds exactly the files of README.md step 13" $?
run override
[ "$status" -eq 1 ] && calls '' && grep -q 'guest.sh starts nothing' "$tmp/said.txt"
check "nothing runs after the package was made" $?

# ---- The package alone ----
new_home
export_only RESULT=FAIL baseline
finished && mv "$home/F3-S3-output.txt" "$home/first.txt"
echo 'a run by hand' >"$home/kexat-screen/05-fda-probe.txt"
run package
[ "$status" -eq 0 ] && calls '' && [ "$(packed | grep -c '^kexat-screen/')" -eq 5 ] && grep -qx ':a run by hand' "$home/F3-S3-output.txt"
check "package makes the package again, with a run by hand after a FAIL, and starts nothing" $?
run package
[ "$status" -eq 1 ] && calls '' && grep -q 'guest.sh starts nothing' "$tmp/said.txt"
check "package does not touch a package that exists" $?
after baseline fda
plain="$sentence"
sentence=$'wrong\033[D sentence \303\251'
run override
sentence="$plain"
[ "$status" -eq 0 ] && grep -q $'wrong\033' "$home/kexat-screen/07-override-probe.txt" && grep -qx ':tester statement: wrong?\[D sentence ??' "$home/F3-S3-output.txt" &&
    [ -z "$(LC_ALL=C tr -d '\t\n\40-\176' <"$home/F3-S3-output.txt")" ]
check "the package holds plain text only, also after an arrow key in the sentence" $?

# ---- Where it runs, and wrong usage ----
for arguments in '' other 'baseline fda' 'package now' '--force'; do
    new_home
    # shellcheck disable=SC2086 # the words are the arguments
    run $arguments
    [ "$status" -eq 2 ] && calls '' && screens '*'
    check "wrong usage ends with status 2 and starts nothing: \"$arguments\"" $?
done
while IFS='|' read -r assignment words; do
    new_home
    export_only "$assignment" baseline
    refused "$words" && calls '' && screens '*'
    check "guest.sh refuses and starts nothing: $assignment" $?
done <<'EOF'
GUEST=0|guest
GUEST=|guest
USER_ID=0|own account
SSH=192.168.64.1 5 192.168.64.5 22|SSH
TERMINAL=iTerm.app|Terminal
TERMINAL=|Terminal
EOF
new_home
rmdir "$home/kexat-screen"
run baseline
refused 'is missing' && calls ''
check "guest.sh refuses without the folder for the texts" $?
new_home
mv "$home/kexat-screen" "$home/elsewhere"
ln -s elsewhere "$home/kexat-screen"
run baseline
refused 'is missing' && calls ''
check "guest.sh refuses a link in place of that folder" $?
new_home
ln -s /nowhere "$home/F3-S3-output.txt"
run baseline
[ "$status" -eq 1 ] && calls '' && grep -q 'guest.sh starts nothing' "$tmp/said.txt"
check "guest.sh refuses beside a dead link in place of the package" $?
new_home
mv "$tmp/F3-S3/common.sh" "$tmp/F3-S3/kept"
run baseline
mv "$tmp/F3-S3/kept" "$tmp/F3-S3/common.sh"
[ "$status" -eq 1 ] && calls '' && screens '*'
check "guest.sh stops when common.sh cannot be read" $?

# ---- Order ----
while IFS='|' read -r before mode; do
    # shellcheck disable=SC2086 # the words are the modes
    after $before
    run "$mode"
    last="${before##* }"
    refused "not the next run: the last one was ${last:-none}\..* an earlier one needs a new guest" && calls ''
    check "$mode is refused after \"$before\"" $?
done <<'EOF'
|fda
|override
baseline|override
baseline fda|baseline
EOF
for name in notes.txt 02-baseline-check.txt 01-other-setup.txt 1-baseline-setup.txt; do
    new_home
    echo x >"$home/kexat-screen/$name"
    run baseline
    refused 'not the file number 1 of this script.* keep this guest and raise it' && calls ''
    check "guest.sh refuses beside a file it did not make: $name" $?
done
for target in /nowhere "$tmp/F3-S3/guest.sh"; do
    new_home
    ln -s "$target" "$home/kexat-screen/01-baseline-setup.txt"
    run baseline
    refused 'not the file number 1 of this script.* keep this guest and raise it' && calls ''
    check "guest.sh refuses beside a link to ${target##*/}" $?
done

# ---- Repeats ----
after baseline
run baseline
[ "$status" -eq 0 ] && calls "${probe_calls/MODE/baseline}"
check "a repeated baseline has no second setup" $?
for mode in baseline fda; do
    if [ "$mode" = baseline ]; then new_home; else after baseline; fi
    export_only GRANT=unproven "$mode"
    refused 'grant is unproven'
    check "$mode with an unproven grant is not done, and the guest is not finished" $?
    run "$mode"
    [ "$status" -eq 0 ]
    check "$mode can be repeated after an unproven grant" $?
done
# The modes that have run well, a fault, the mode that then runs with it, the words of the
# refusal, and the next mode, which must not follow.
while IFS='|' read -r before fault mode words next; do
    # shellcheck disable=SC2086 # the words are the modes
    after $before
    export_only "$fault" "$mode"
    run "$next"
    refused "$mode run is $words: run guest.sh $mode again" && calls '' && run "$mode" && [ "$status" -eq 0 ] && keep_package && run "$next" && [ "$status" -eq 0 ]
    check "$next does not follow a $mode with $fault after \"$before\", and $mode can be repeated" $?
done <<'EOF'
|GRANT=unproven|baseline|unproven|fda
baseline|GRANT=unproven|fda|unproven|override
baseline fda|GRANT=unproven|fda|unproven|override
baseline fda|PROBE_BREAKS=PASS|fda|not complete|override
baseline|PROBE_ENDS=1|fda|not complete|override
|TEE_FAILS=probe|baseline|not complete|fda
EOF
after baseline fda
export_only GRANT=unproven override
refused 'grant is unproven' && run override && [ "$status" -eq 0 ] && [ -s "$home/F3-S3-output.txt" ]
check "override can be repeated after a sentence that was typed wrong" $?
after baseline fda
export_only GRANT= override
[ "$status" -eq 0 ] && [ -s "$home/F3-S3-output.txt" ]
check "override on a macOS that prints no grant line ends with the package" $?
after baseline
export_only PROBE_STOPS=1 fda
refused 'did not finish' && run override && refused 'fda run is not complete: run guest.sh fda again' && calls ''
check "a probe that stopped is not complete, and override does not follow it" $?
run fda
[ "$status" -eq 0 ]
check "it can be repeated" $?
while IFS='|' read -r before mode; do
    # shellcheck disable=SC2086 # the words are the modes
    after $before
    export_only PROBE_ENDS=1 "$mode"
    refused 'did not finish, or not with status 0' && [ "$(tail -n 1 "$CALLS")" = check ]
    check "$mode is not done when its probe prints every verdict, but ends with an error" $?
done <<'EOF'
|baseline
baseline|fda
baseline fda|override
EOF
after baseline
export_only PROBE_BREAKS=PASS fda
export_only GRANT=unproven fda
run override
refused 'fda run is unproven: run guest.sh fda again' && calls ''
check "the proof of a run that was broken off is no proof for the next one" $?

# ---- Results that end the use of the guest ----
for clause in list read rename delete extra-change; do
    after baseline
    export CLAUSE="$clause"
    export_only RESULT=FAIL fda
    unset CLAUSE
    finished && [ "$(tail -n 1 "$CALLS")" = check ] && packed | grep -q -- '-fda/summary.txt$'
    check "a FAIL of the clause $clause: last check, package, finished" $?
done
rm "$home/F3-S3-output.txt"
run fda
finished && calls ''
check "no run follows a FAIL, and a missing package is made" $?
after baseline
export RESULT=FAIL
export_only MISTYPED=1 fda
unset RESULT
finished && packed | grep -q -- '-fda/summary.txt$'
check "a FAIL and a wrong password at the last check: package, finished" $?
after baseline
export RESULT=FAIL
export_only CHECK=late fda
unset RESULT
finished && grep -q '^GUEST FINISHED: .*FAIL, and after it the check printed INTACT, but ended with status 1' "$tmp/said.txt"
check "a FAIL and a check that failed after its last line: package, finished" $?
after baseline
export_only PROBE_BREAKS=FAIL fda
finished && run fda && [ "$status" -eq 1 ] && calls ''
check "a FAIL of a probe that was broken off: package, finished" $?
after baseline
export_only PROBE_BREAKS=PASS fda
refused 'did not finish' && run fda && [ "$status" -eq 0 ]
check "a probe that was broken off without a FAIL can be repeated" $?
after baseline
export_only RESULT=INCONCLUSIVE fda
[ "$status" -eq 0 ] && grep -q ':CLAUSE read  *INCONCLUSIVE' "$home/F3-S3-output.txt"
check "an INCONCLUSIVE clause does not end the use of the guest" $?
after baseline
export_only CHECK=changed fda
finished && grep -q '^CHANGED: ' "$home/kexat-screen/06-fda-check.txt"
check "CHANGED after a probe: package, finished" $?
new_home
export_only CHECK=changed baseline
finished && ! grep -q '^probe' "$CALLS" && [ "$(packed | wc -l)" -eq 2 ]
check "CHANGED before the first probe: no probe, and the package holds what exists" $?
rm "$home/F3-S3-output.txt"
run baseline
finished && calls ''
check "no run follows CHANGED, and a missing package is made" $?
new_home
export CHECK=changed
export_only AWK_FAILS=1 baseline
unset CHECK
[ "$status" -eq 1 ] && ! grep -q '^PACKAGE: ' "$tmp/said.txt" && tail -n 1 "$tmp/said.txt" | grep -q '^REFUSED: .* is not whole: rename it, then run guest.sh package$' &&
    [ "$(tail -n 1 "$CALLS")" = check ] && run baseline && [ "$status" -eq 1 ] && calls '' && tail -n 1 "$tmp/said.txt" | grep -q '^REFUSED: .*first rename this one (README.md, steps 11 and 13)$'
check "a package that is not whole is not reported as one" $?
mv "$home/F3-S3-output.txt" "$home/first.txt" && run package
[ "$status" -eq 0 ] && calls '' && [ "$(packed | wc -l)" -eq 2 ]
check "it is made again after it was renamed, as the refusal says" $?

# ---- Texts that cannot be saved ----
while read -r kind last; do
    new_home
    export_only "TEE_FAILS=$kind" baseline
    refused "text of the $kind could not be saved" && [ "$(tail -n 1 "$CALLS")" = "$last" ]
    check "guest.sh stops when the text of a step is not saved: $kind" $?
    case "$kind" in
        setup) run baseline; finished && calls '' ;;
        check) run baseline; [ "$status" -eq 0 ] && begins_with_check ;;
        probe) run fda; refused 'baseline run is not complete: run guest.sh baseline again' && calls '' ;;
    esac
    check "the next call does not count that step: $kind" $?
done <<'EOF'
setup setup
check check
probe probe baseline
EOF
new_home
chmod 500 "$home/kexat-screen"
run baseline
chmod 700 "$home/kexat-screen"
refused 'cannot make' && calls ''
check "guest.sh starts nothing when the file for the text cannot be made" $?
after baseline
for ((n = 5; n <= 99; n++)); do echo text >"$home/kexat-screen/$(printf '%02d' "$n")-baseline-probe.txt"; done
run baseline
refused 'holds 99 texts.* run guest.sh package, then use a new guest' && calls ''
check "guest.sh stops after 99 texts" $?

# ---- Texts that cannot be searched ----
new_home
export CHECK=changed
export_only 'GREP_FAILS=*CHANGED*' baseline
unset CHECK
refused 'cannot search' && ! grep -q '^probe' "$CALLS"
check "no probe follows a check whose text could not be searched for CHANGED" $?
new_home
export RESULT=FAIL
export_only 'GREP_FAILS=*FAIL |*' baseline
refused 'cannot search' && [ "$(tail -n 1 "$CALLS")" = check ]
check "a probe whose text could not be searched for a FAIL is not done" $?
export_only 'GREP_FAILS=*FAIL |*' baseline
unset RESULT
refused 'cannot search' && calls ''
check "nothing runs while the earlier texts cannot be searched for a FAIL" $?
run baseline
finished && calls ''
check "the FAIL ends the use of the guest as soon as the search works" $?
new_home
export_only 'GREP_FAILS=*SETUP DONE*' baseline
refused 'cannot search' && [ "$(tail -n 1 "$CALLS")" = setup ]
check "a setup whose text could not be searched does not end the use of the guest" $?

# ---- Each call of a tool fails once ----
# Call 1 of a tool fails after its work, then call 2, and so on, until a run makes no such call.
# Each of these runs has to end with the refusal that belongs to the tool, without DONE, and to do
# nothing after the failure: no call of the same tool, of a script or for the administrator's right, and no
# package, but for the one that awk made. The last run, in which nothing failed, ends as the row
# says. A row holds the modes that ran before, the mode, one variable of the stand-ins, that exit
# status, and the tools that are called.
while IFS='|' read -r before mode setting ends tools; do
    used=""
    for tool in awk dirname grep tail tee; do
        case "$tool" in
            awk) words='is not whole: rename it, then run guest.sh package$' ;;
            dirname) words='the folder of this script cannot be opened$' ;;
            grep) words='cannot search ' ;;
            tail) words='cannot read ' ;;
            tee) words='could not be saved in ' ;;
        esac
        n=1 wrong=""
        while :; do
            after $before
            : >"$COUNT"
            export "$setting" "NTH_FAILS=$tool $n"
            run "$mode"
            unset "${setting%%=*}" NTH_FAILS
            read -r count <"$COUNT" || count=0
            [ "$count" -ge "$n" ] || break
            [ "$status" -eq 1 ] && tail -n 1 "$tmp/said.txt" | grep -q "^REFUSED: .*$words" &&
                ! grep -qE '^(PACKAGE|DONE): ' "$tmp/said.txt" && [ "$count" -eq "$n" ] && [ "$(tail -n 1 "$CALLS")" = "$tool failed" ] &&
                { [ "$tool" = awk ] || [ ! -e "$home/F3-S3-output.txt" ]; } || wrong="$wrong $n"
            n=$((n + 1))
        done
        [ "$n" -gt 1 ] || continue
        used="$used $tool"
        [ -z "$wrong" ] && [ "$status" -eq "$ends" ] && ! grep -q "$words" "$tmp/said.txt"
        check "$mode with $setting stops at each of its $((n - 1)) calls of $tool when that call fails, and does nothing after it${wrong:+, but not at call$wrong}" $?
    done
    [ "$used" = " $tools" ]
    check "$mode with $setting was tried with a failure of each tool that it calls:$used" $?
done <<'EOF'
|baseline|CHECK=intact|0|dirname grep tail tee
baseline|fda|CHECK=intact|0|awk dirname grep tail tee
baseline fda|override|CHECK=intact|0|awk dirname grep tail tee
baseline|package|CHECK=intact|0|awk dirname
baseline|fda|CHECK=late|1|dirname grep tail tee
baseline|fda|RESULT=FAIL|1|awk dirname grep tail tee
EOF

# ---- Checks and rights ----
while read -r state words; do
    new_home
    export_only "CHECK=$state" baseline
    refused "$words" && ! grep -q probe "$CALLS"
    check "no probe follows a check that printed no INTACT or failed: $state" $?
    run baseline
    [ "$status" -eq 0 ] && begins_with_check
    check "the next call begins with a check: $state" $?
done <<'EOF'
refused did not print INTACT
silent did not print INTACT
late printed INTACT, but ended with status 1
EOF
: >"$home/kexat-screen/02-baseline-check.txt"
run fda
keep_package
run override
[ -f "$home/kexat-screen/02-baseline-check.txt" ] && [ ! -s "$home/kexat-screen/02-baseline-check.txt" ] && [ "$status" -eq 0 ] &&
    [ "$(packed | grep -c .)" -eq 18 ] && ! packed | grep -q '02-baseline-check' && grep -q '^LEFT OUT.*: kexat-screen/02-baseline-check.txt$' "$tmp/said.txt"
check "the empty text of a step that was broken off stays out of the package, and is named" $?
after baseline fda
ln -sf "$home/kexat-screen/01-baseline-setup.txt" "$home"/kexat-spike-F3-S3/*-fda/summary.txt
run override
[ "$status" -eq 0 ] && ! packed | grep -q -- '-fda/summary' && grep -q '^LEFT OUT.*-fda/summary.txt$' "$tmp/said.txt"
check "a link stays out of the package, and is named" $?
for state in early late silent; do
    new_home
    export_only "SETUP_FAILS=$state" baseline
    finished && ! grep -qE 'check|probe' "$CALLS" && rm "$home/F3-S3-output.txt" && run baseline && finished && calls ''
    check "a setup that did not finish: package, finished, and nothing follows: $state" $?
done
# A step that was broken off behind the last word of its script: the file has all but the last line.
broken_off() { # the last file that is left of a baseline run
    after baseline
    local file
    for file in "$home"/kexat-screen/*; do [[ ! "${file##*/}" > "$1" ]] || rm "$file"; done
    sed '$d' "$home/kexat-screen/$1" > "$tmp/edited" && cat "$tmp/edited" > "$home/kexat-screen/$1" # no sed -i: GNU and BSD differ
    [ -s "$home/kexat-screen/$1" ] || check "the preparation of a case: $1" 1
}
broken_off 01-baseline-setup.txt
run baseline
finished && calls ''
check "a setup that was broken off behind its last word did not finish" $?
broken_off 02-baseline-check.txt
run baseline
[ "$status" -eq 0 ] && begins_with_check
check "the next call begins with a check after one that was broken off behind its last word" $?
broken_off 03-baseline-probe.txt
run fda
refused 'baseline run is not complete: run guest.sh baseline again' && calls ''
check "a probe that was broken off behind its last word is not complete" $?
broken_off 04-baseline-check.txt
run fda
[ "$status" -eq 0 ] && begins_with_check
check "the next run begins with a check after one that was broken off behind its last word" $?
new_home
: >"$home/kexat-screen/01-baseline-setup.txt"
run baseline
refused 'nothing to pack.* use a new guest if a run was started in this one' && calls ''
check "a setup that was broken off without a text leaves nothing to pack" $?
new_home
run package
refused 'nothing to pack.* Start with guest.sh baseline' && calls ''
check "package before the first run says where to start" $?
after baseline
export_only MISTYPED=1 fda
refused 'did not print INTACT' && run fda && [ "$status" -eq 0 ] && [ "$(sed -n 2p "$CALLS")" = check ]
check "a wrong password at the last check: the repeat begins with a check" $?
after baseline
: >"$RIGHT"
export_only KEEPS_RIGHT=1 fda
refused 'without a password' && ! grep -q probe "$CALLS"
check "no probe runs while the administrator's right lasts" $?

if [ "$failures" -ne 0 ]; then
    echo "$failures checks failed"
    exit 1
fi
echo "all checks passed"

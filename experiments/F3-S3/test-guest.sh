#!/bin/bash
# Test of guest.sh. CI starts it on a GitHub-hosted runner: bash experiments/F3-S3/test-guest.sh
# It is not run on a development machine (ADR 0042, amendment of 2026-12-25).
# It runs a copy of guest.sh beside stand-ins for the scripts that guest.sh starts, with a
# PATH that holds only stand-ins and a fixed list of ordinary tools, and a home in a
# temporary folder. It needs no guest, no root and no network, and changes nothing outside
# that folder. What the real scripts and macOS print is not tested here.
# shellcheck disable=SC2016,SC2319 # quoted patterns are literal; $? is the status of the test just above
set -u
cd "$(dirname "$0")" || exit 2
tmp=$(mktemp -d) || exit 2
trap 'rm -rf "$tmp"' EXIT
export CALLS="$tmp/calls" RIGHT="$tmp/right"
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

mkdir "$tmp/bin" "$tmp/F3-S3"
for tool in dirname grep gzip tee; do ln -s "$(command -v "$tool")" "$tmp/bin/$tool"; done
stub "$tmp/bin/sysctl" 'if [ "$*" = "-n kern.hv_vmm_present" ]; then echo "${GUEST-1}"; fi'
stub "$tmp/bin/id" 'echo "${USER_ID-501}"'
stub "$tmp/bin/tar" '[ -z "${TAR_FAILS-}" ] || { echo part; exit 1; }
exec '"$(command -v tar)"' "$@"'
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
[ -z "${SETUP_FAILS-}" ] || { echo "REFUSED: no free id" >&2; exit 1; }
echo "SETUP DONE: _kxspike has id 450. Next: admin-verify.sh"'
stub "$tmp/F3-S3/admin-verify.sh" 'echo check >>"$CALLS"
case "${CHECK-intact}" in
    intact) echo "INTACT: 12 files, owner _kxspike, 0700 and 0600, unchanged since setup" ;;
    changed) echo "CHANGED: wrong owner or mode:"; exit 1 ;;
    refused) echo "REFUSED: not a guest" >&2; exit 1 ;;
    silent) ;;
esac'
# RESULT is the verdict of the clause read; GRANT the state of the grant, empty for none.
stub "$tmp/F3-S3/run.sh" 'PATH=/usr/bin:/bin
echo "probe $1" >>"$CALLS"
[ -z "${PROBE_STOPS-}" ] || { echo "REFUSED: SIP is off" >&2; exit 1; }
[ -z "${PROBE_BREAKS-}" ] || { printf "read\t%s\tcat\texit 0\n" "$PROBE_BREAKS"; exit 130; }
if [ "$1" = override ]; then read -r answer; echo "typed $answer" >>"$CALLS"; fi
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
echo "Raw output: $2"'

# A hosted runner gives root rights without a password, so the copy must find only what is in bin/.
found="$(. "$tmp/F3-S3/common.sh" && for tool in "$tmp"/bin/*; do
    [ "$(command -v "${tool##*/}")" = "$tool" ] || echo "${tool##*/}"
done)"
[ -z "$found" ] && [ "$(grep -c '^\. \./common\.sh$' guest.sh)" = 1 ] &&
    ! grep -v '^[[:space:]]*#' guest.sh | sed 's#/bin/bash##g' | grep -qE 'PATH=|command -p|/(usr|bin|sbin)/'
check "the copy of guest.sh finds commands only in bin/" $?
[ "$failures" -eq 0 ] || exit 1

# ---- The text of guest.sh ----
# For the lines that no case runs, as in ../test-host.sh, which also tests command-words.awk.
# Only these lines call a command in another way: the ones that test-scripts.sh lists, and four.
{ sed -n 's/^guest\.sh://p' test-scripts.sh; cat <<'EOF'; } >"$tmp/exact"
. ./common.sh
step() {
    "$@" 2>&1 | tee -a "$file"
step probe /bin/bash ./run.sh "$mode"
EOF
functions="$(sed -n 's/^\([a-z_]*\)() .*/\1/p' guest.sh | grep -vx step | tr '\n' ' ')die require_guest"
words="$(grep -vxFf "$tmp/exact" guest.sh | awk -v known="dirname grep gzip id sysctl tar tee $functions [ [[ : cd continue echo exit local printf return set shift umask" -f ../command-words.awk 2>&1)"
[ "$words" = 'every command is known' ]
check "guest.sh calls only the commands that the test knows, in every line: $words" $?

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
    status=0
    printf '%s\n' "$sentence" | env -u SSH_CONNECTION PATH="$tmp/bin" ${SSH:+"SSH_CONNECTION=$SSH"} HOME="$home" \
        TERM_PROGRAM="${TERMINAL-Apple_Terminal}" /bin/bash "$tmp/F3-S3/guest.sh" "$@" >"$tmp/said.txt" 2>&1 || status=$?
    if grep -q 'command not found' "$tmp/said.txt"; then
        check "guest.sh $* calls only the commands that the test knows: $(grep -m 1 'command not found' "$tmp/said.txt")" 1
    fi
}
export_only() { # NAME=value, mode
    export "${1?}"
    run "$2"
    unset "${1%%=*}"
}
calls() { [ "$(cat "$CALLS")" = "$1" ]; }
screens() { [ "$(cd "$home/kexat-screen" && printf '%s ' *)" = "$1 " ]; }
refused() { # words of the refusal, the last line; no package
    [ "$status" -eq 1 ] && tail -n 1 "$tmp/said.txt" | grep -q "^REFUSED: .*$1" && [ ! -e "$home/F3-S3-output.tar.gz" ]
}
finished() { # the package exists and guest.sh says that the guest is finished
    [ "$status" -eq 1 ] && grep -q '^GUEST FINISHED: ' "$tmp/said.txt" && [ -s "$home/F3-S3-output.tar.gz" ]
}
after() { # the modes that have run, with status 0, in a new home
    new_home
    local mode
    for mode in "$@"; do
        run "$mode"
        [ "$status" -eq 0 ] || check "the preparation of a case: $mode" 1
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
[ ! -e "$home/F3-S3-output.tar.gz" ]
check "baseline makes no package" $?
run fda
[ "$status" -eq 0 ] && calls "${probe_calls/MODE/fda}"
check "fda: probe, check, with the check of the run before" $?
run override
[ "$status" -eq 0 ] && calls "ADMIN -k
ADMIN -n true
probe override
typed $sentence
ADMIN /bin/bash ./admin-verify.sh
check"
check "override: the sentence that is typed reaches the script" $?
expected="$(cd "$home" && printf '%s\n' kexat-screen/*.txt kexat-spike-F3-S3/*/{environment,checks,summary}.txt kexat-spike-F3-S3/*-baseline/targets.txt | sort)"
[ "$(tar -tzf "$home/F3-S3-output.tar.gz" | sort)" = "$expected" ] && [ "$(printf '%s\n' "$expected" | wc -l)" -eq 18 ]
check "the package after override holds exactly the files of README.md step 13" $?
run override
[ "$status" -eq 1 ] && calls '' && grep -q 'this guest is finished' "$tmp/said.txt"
check "nothing runs after the package was made" $?

# ---- Where it runs, and wrong usage ----
for arguments in '' other 'baseline fda' '--force'; do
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

# ---- Order ----
while IFS='|' read -r before mode; do
    # shellcheck disable=SC2086 # the words are the modes
    after $before
    run "$mode"
    refused 'not the next run' && calls ''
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
    refused 'not the file number' && calls ''
    check "guest.sh refuses beside a file it did not make: $name" $?
done
new_home
ln -s /nowhere "$home/kexat-screen/01-baseline-setup.txt"
run baseline
refused 'not the file number' && calls ''
check "guest.sh refuses beside a link" $?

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
while IFS='|' read -r before mode next; do
    # shellcheck disable=SC2086 # the words are the modes
    after $before
    export_only GRANT=unproven "$mode"
    run "$next"
    refused "$mode run is unproven" && calls '' && run "$mode" && [ "$status" -eq 0 ] && run "$next" && [ "$status" -eq 0 ]
    check "$next does not follow an unproven $mode, which can still be repeated" $?
done <<'EOF'
|baseline|fda
baseline|fda|override
EOF
after baseline fda
export_only GRANT=unproven override
refused 'grant is unproven' && run override && [ "$status" -eq 0 ] && [ -s "$home/F3-S3-output.tar.gz" ]
check "override can be repeated after a sentence that was typed wrong" $?
after baseline fda
export_only GRANT= override
[ "$status" -eq 0 ] && [ -s "$home/F3-S3-output.tar.gz" ]
check "override on a macOS that prints no grant line ends with the package" $?
after baseline
export_only PROBE_STOPS=1 fda
refused 'did not finish' && run override && refused 'fda run is not complete' && calls ''
check "a probe that stopped is not complete, and override does not follow it" $?
run fda
[ "$status" -eq 0 ]
check "it can be repeated" $?

# ---- Results that end the use of the guest ----
for clause in list read rename delete extra-change; do
    after baseline
    export CLAUSE="$clause"
    export_only RESULT=FAIL fda
    unset CLAUSE
    finished && [ "$(tail -n 1 "$CALLS")" = check ] && tar -tzf "$home/F3-S3-output.tar.gz" | grep -q -- '-fda/summary.txt$'
    check "a FAIL of the clause $clause: last check, package, finished" $?
done
rm "$home/F3-S3-output.tar.gz"
run fda
finished && calls ''
check "no run follows a FAIL, and a missing package is made" $?
after baseline
export RESULT=FAIL
export_only MISTYPED=1 fda
unset RESULT
finished && tar -tzf "$home/F3-S3-output.tar.gz" | grep -q -- '-fda/summary.txt$'
check "a FAIL and a wrong password at the last check: package, finished" $?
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
[ "$status" -eq 0 ]
check "an INCONCLUSIVE clause does not end the use of the guest" $?
after baseline
export_only CHECK=changed fda
finished && grep -q '^CHANGED: ' "$home/kexat-screen/06-fda-check.txt"
check "CHANGED after a probe: package, finished" $?
new_home
export_only CHECK=changed baseline
finished && ! grep -q '^probe' "$CALLS" && [ "$(tar -tzf "$home/F3-S3-output.tar.gz" | wc -l)" -eq 2 ]
check "CHANGED before the first probe: no probe, and the package holds what exists" $?
rm "$home/F3-S3-output.tar.gz"
run baseline
finished && calls ''
check "no run follows CHANGED, and a missing package is made" $?
new_home
export CHECK=changed
export_only TAR_FAILS=1 baseline
unset CHECK
[ "$status" -eq 1 ] && ! grep -q '^PACKAGE: ' "$tmp/said.txt" && tail -n 1 "$tmp/said.txt" | grep -q '^REFUSED: .*by hand' &&
    run baseline && [ "$status" -eq 1 ] && calls '' && tail -n 1 "$tmp/said.txt" | grep -q '^REFUSED: .*by hand'
check "a package that is not whole is not reported as one" $?

# ---- Checks and rights ----
for state in refused silent; do
    new_home
    export_only "CHECK=$state" baseline
    refused 'did not print INTACT' && ! grep -q probe "$CALLS"
    check "no probe follows a check that printed no INTACT: $state" $?
done
run baseline
[ "$status" -eq 0 ] && [ "$(head -n 2 "$CALLS")" = "ADMIN /bin/bash ./admin-verify.sh
check" ]
check "the next call begins with a check" $?
run fda
run override
[ -f "$home/kexat-screen/02-baseline-check.txt" ] && [ ! -s "$home/kexat-screen/02-baseline-check.txt" ] && [ "$status" -eq 0 ] &&
    [ "$(tar -tzf "$home/F3-S3-output.tar.gz" | grep -c .)" -eq 18 ] && ! tar -tzf "$home/F3-S3-output.tar.gz" | grep -q '02-baseline-check'
check "the empty text of a step that was broken off stays out of the package" $?
new_home
export_only SETUP_FAILS=1 baseline
finished && ! grep -qE 'check|probe' "$CALLS" && rm "$home/F3-S3-output.tar.gz" && run baseline && finished && calls ''
check "a setup that did not finish: package, finished, and nothing follows" $?
new_home
: >"$home/kexat-screen/01-baseline-setup.txt"
run baseline
refused 'nothing to pack' && calls ''
check "a setup that was broken off without a text leaves nothing to pack" $?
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

#!/bin/bash
# Runs test-scripts.sh on Linux, without its cases of probe.pl. CI starts it on a GitHub-hosted runner:
# bash experiments/F3-S3/test-parts.sh
# It is not run on a development machine (ADR 0042, amendment of 2026-12-25).
# Only bash 4 or newer sees a call that has no stand-in when the call discards its error text, and macOS has bash 3.2. So
# a copy of test-scripts.sh runs here, with stand-ins for stat and ls that take the forms macOS takes. They read the files
# of the test with the programs of Linux: what macOS prints is not tested here. probe.pl calls system calls by their macOS
# numbers, so it is never started.
# shellcheck disable=SC2016 # quoted patterns are literal
set -u
cd "$(dirname "$0")" || exit 1
tmp=$(mktemp -d) || exit 1
trap 'rm -rf "$tmp"' EXIT

# ---- The stops before a script or a part of one starts (PRD PD-152). Each ends the test with exit 1. ----
stop() { # what is wrong
    echo "FAILED: $1"
    exit 1
}
[[ $OSTYPE == linux* ]] || stop 'this test is for Linux; on macOS test-scripts.sh runs itself'
# The scripts are those whose commands were read against the stand-ins. The copy checks this again, and shows the stop.
. ./checked.sh || exit 1
pinned . "$CHECKED"

# ---- The stand-ins of stat and ls ----
# A call whose first words they do not know is noted as a call with no stand-in, and ends the test like one.
mkdir "$tmp/macos" "$tmp/F3-S3" || stop 'no folders for the stand-ins and the copy'
stub() { # name of the program; the body is the input, where REAL is the program of the machine
    local body real
    real=$(command -v "$1") && [[ $real == /* ]] || stop "no program behind the stand-in of $1"
    body="#!/bin/sh
$(sed "s#REAL#$real#")
echo \"$1 \$*\" >>\"\$MISSING\"
exit 64"
    printf '%s\n' "$body" >"$tmp/macos/$1" && chmod +x "$tmp/macos/$1" &&
        printf '%s\n' "$body" | cmp -s - "$tmp/macos/$1" || stop "cannot write the stand-in: $1"
}
stub stat <<'EOF'
case "$1 $2" in
    '-f %Lp') shift 2; exec REAL -c %a "$@" ;;
    '-f %d' | '-f %i') format=$2; shift 2; exec REAL -c "$format" "$@" ;;
esac
EOF
# -e and @ add the access rules and the names of extended attributes, which no file of the test has. -T gives the
# time to the second.
stub ls <<'EOF'
case $1 in
    -ldeinT@) shift; exec REAL -ldin --time-style=+%s "$@" ;;
    -A | -di | /*) exec REAL "$@" ;;
esac
EOF
for call in 'stat -f %z' 'stat -c %a' 'ls -lde'; do
    rm -f "$tmp/noted"
    # shellcheck disable=SC2086 # the words of the call
    ! MISSING="$tmp/noted" PATH="$tmp/macos" $call "$tmp" && [ "$(cat "$tmp/noted")" = "$call $tmp" ] ||
        stop "a form that no stand-in knows is not noted: $call"
    echo "ok: a form that no stand-in knows is noted: $call"
done

# ---- The copy ----
# It differs in three places: run/ gets the two stand-ins, the cases of probe.pl are gone, and one case is added, a call
# with no stand-in that discards its error text.
# The part that is left out, as cksum prints it. It was read: it holds the cases of probe.pl and no other. When it
# changes, read it again before its line changes, so that a case added there is not left out unseen.
from='^# ---- probe\.pl, on files of a temporary folder ----$'
to='^check "probe\.pl idpath fails '
LEFT_OUT='84053836 4858'
left_out() { sed -n "/$from/,/$to/p" "$1" | cksum; } # a test-scripts.sh
[ "$(left_out test-scripts.sh)" = "$LEFT_OUT" ] || stop 'the part of test-scripts.sh that the copy leaves out is not as it was read'
sed "/$from/a\\
check 'one more case' 0" test-scripts.sh >"$tmp/longer.sh" && [ "$(left_out "$tmp/longer.sh")" != "$LEFT_OUT" ] ||
    stop 'a case added to the part that is left out is not seen'
echo 'ok: a case added to the part that the copy leaves out ends the test'
copy="$tmp/F3-S3/test-scripts.sh"
search='PATH=/usr/bin:/bin:/usr/sbin:/sbin command -v "$tool"'
quiet='{ cat "$tmp/calls.sh"; echo "kexat-quiet 2>/dev/null"; } >"$tmp/quiet.sh"'
start='run_part quiet none >/dev/null'
cp ./* "$tmp/F3-S3/" &&
    sed -e "s#$search#PATH=$tmp/macos:/usr/bin:/bin:/usr/sbin:/sbin command -v \"\$tool\"#" \
        -e "/$from/,/$to/d" \
        -e '/^check "a name that no list holds stops the test" /a\' -e "$quiet\\" -e "$start" \
        test-scripts.sh >"$copy" || stop 'cannot write the copy'
added="$(grep -F "$search" test-scripts.sh | sed "s#PATH=#PATH=$tmp/macos:#")
$quiet
$start"
[ "$(diff test-scripts.sh "$copy" | sed -n 's/^> //p')" = "$added" ] && ! grep -q probe_pl "$copy" &&
    [ "$(tail -n 5 test-scripts.sh)" = "$(tail -n 5 "$copy")" ] || stop 'the copy differs from test-scripts.sh in another place'

# ---- A name for which there is no stand-in ----
# bash 4 or newer calls this function also where the call discards its error text. Exported, it reaches the copy and
# every bash that the copy starts. It does not see a name that holds a slash, that exec starts or that a program other
# than bash starts.
export MISSING="$tmp/unknown"
command_not_found_handle() {
    printf '%s\n' "$1" >>"$MISSING"
    printf '%s: command not found\n' "$1" >&2
    return 127
}
export -f command_not_found_handle

# The names in a folder are sorted as on macOS, where the case counts and a dot comes first.
PATH="$tmp/macos:$PATH" TMPDIR="$tmp" LC_ALL=C /bin/bash "$copy"
status=$?
# Two cases of the copy call a name with no stand-in on purpose, one of them with its error text discarded. Both must be
# noted, which shows that the function works in the copy, and nothing else may be.
[ "$(LC_ALL=C sort "$MISSING")" = $'kexat-quiet\nkexat-unlisted' ] ||
    stop "the calls with no stand-in are not the two of the cases: $(cat "$MISSING" 2>/dev/null | xargs)"
echo 'ok: the two calls with no stand-in on purpose were noted, also the one that discards its error text, and no other'
exit "$status"

#!/bin/bash
# TM/SP-27: can another program read a value handed to a child program?
# Runs only in a disposable macOS guest, as the ordinary guest user. It never asks for root.
# This row records facts: each verdict is OBSERVED VISIBLE, OBSERVED NOT VISIBLE or INCONCLUSIVE.
set -u
set +a +x
umask 077
ulimit -c 0
export PATH=/usr/bin:/bin:/usr/sbin:/sbin

HERE=$(cd "$(dirname "$0")" && pwd) || exit 2
ID=invalid.kexat.spike.tm-sp-27
APPLE_CONTROL=3607 # the argument target.c gives /bin/sleep
PIDS=""

stop() { echo "INCONCLUSIVE | setup | $1"; exit 2; }

[ "$(sysctl -n kern.hv_vmm_present 2>/dev/null)" = 1 ] || stop "not a guest: refusing to start"
[ "$(id -u)" != 0 ] || stop "run as the ordinary guest user, not as root"
[ -z "${SSH_CONNECTION:-}" ] || stop "remote login: use the Terminal app on the guest's own screen"
sw_vers
csrutil status
# With SIP off the kernel applies other rules to the environment, so no line would mean anything.
[ "$(csrutil status)" = "System Integrity Protection status: enabled." ] || stop "SIP is not plainly enabled"
xcode-select -p >/dev/null 2>&1 || stop "Command Line Tools are missing (clang)"

OUT=$(mktemp -d "$HOME/$ID.XXXXXX") || stop "cannot create the output directory"
BIN="$OUT/bin"

# Only processes started here are ended: the recorded pid must still run one of our programs.
# shellcheck disable=SC2329 # called by the trap in main
cleanup() {
    local pid
    for pid in $PIDS; do
        case "$(ps -o command= -p "$pid" 2>/dev/null)" in
            "$BIN/"* | "sleep $APPLE_CONTROL"*) kill "$pid" 2>/dev/null ;;
        esac
    done
}

wait_for_file() { # path, seconds
    local n=0
    while [ ! -s "$1" ]; do
        [ "$n" -lt "$2" ] || return 1
        sleep 1
        n=$((n + 1))
    done
}

build() { # source, output name, extra codesign arguments
    local src=$1 name=$2
    shift 2
    clang -O0 -Wall -Wextra -o "$BIN/$name" "$HERE/$src" || stop "cannot build $name"
    codesign -f -s - -i "$ID.$name" "$@" "$BIN/$name" || stop "cannot sign $name"
}

# The prefix marks the value as a throwaway. It is shorter than the 16 characters probe.c looks for,
# so every match holds random characters and one value is not taken for another.
new_value() { # file
    { printf 'CANARY-' && head -c 24 /dev/urandom | xxd -p | tr -d '\n'; } >"$1"
    [ "$(wc -c <"$1")" -eq 55 ] || stop "cannot generate a value"
}

# Starts one child with one value in its environment and another through a pipe on standard input.
launch() { # case, program, control, mode, optional grandchild arguments
    local name=$1 prog=$2 control=$3 mode=$4
    shift 4
    new_value "$OUT/$name.env"
    new_value "$OUT/$name.stdin"
    printf '%s' "$(<"$OUT/$name.stdin")" |
        KXSPIKE_VALUE="$(<"$OUT/$name.env")" "$BIN/$prog" "$control" "$mode" \
            "$OUT/$name.status" "$OUT/$name.env" "$OUT/$name.stdin" "$@" >/dev/null 2>&1 &
    wait_for_file "$OUT/$name.status" 20
}

read_status() { # status file. Sets S_PID, S_ENV, S_STDIN.
    S_PID=0 S_ENV=unknown S_STDIN=unknown
    [ -s "$1" ] && read -r S_PID S_ENV S_STDIN <"$1"
}

probe_live() { # case, pid, control, value files of that case
    # Read by admin-other-user.sh: kind, case, pid, control, value case
    echo "live $1 $2 $3 $4" >>"$OUT/session"
    local values=("env=$OUT/$4.env")
    [ -e "$OUT/$4.stdin" ] && values+=("stdin=$OUT/$4.stdin")
    KXSPIKE_PROBE_CONTROL=probe-control-text "$BIN/probe" live "$1" "$2" "$3" "${values[@]}" ||
        echo "INCONCLUSIVE | case=$1 reader=same-user | the probe ended with an error"
}

parent_and_grandchild() { # case, program
    local name=$1
    if ! launch "$name" "$2" "$name-control" spawn "$BIN/kxspike-plain" "$name-gc-control" "$OUT/$name-gc.status"; then
        echo "INCONCLUSIVE | case=$name | the child did not start"
        return
    fi
    read_status "$OUT/$name.status"
    PIDS="$PIDS $S_PID"
    echo "info | case=$name pid=$S_PID child holds: env=$S_ENV stdin=$S_STDIN"
    if [ "$S_ENV $S_STDIN" != "held held" ]; then
        echo "INCONCLUSIVE | case=$name | the child does not hold both values"
        return
    fi
    probe_live "$name" "$S_PID" "$name-control" "$name"

    if ! wait_for_file "$OUT/$name-gc.status" 20; then
        echo "INCONCLUSIVE | case=$name-grandchild | the grandchild did not start"
        return
    fi
    read_status "$OUT/$name-gc.status"
    PIDS="$PIDS $S_PID"
    inherited env "$S_ENV" "$name-grandchild"
    inherited stdin "$S_STDIN" "$name-grandchild"
    if [ "$S_ENV" != held ]; then
        echo "INCONCLUSIVE | case=$name-grandchild | the grandchild does not hold the environment value"
        return
    fi
    # The probes look only for values the grandchild holds: a value it never held says nothing about a route.
    cp "$OUT/$name.env" "$OUT/$name-grandchild.env"
    [ "$S_STDIN" = held ] && cp "$OUT/$name.stdin" "$OUT/$name-grandchild.stdin"
    probe_live "$name-grandchild" "$S_PID" "$name-gc-control" "$name-grandchild"
}

inherited() { # value, held or not-held, case
    local verdict=INCONCLUSIVE
    [ "$2" = held ] && verdict="OBSERVED VISIBLE"
    [ "$2" = not-held ] && verdict="OBSERVED NOT VISIBLE"
    echo "$verdict | case=$3 reader=grandchild route=inheritance value=$1 | grandchild reports: $2; its parent had read standard input to the end"
}

apple_target() {
    local n=0
    if ! launch apple kxspike-plain apple-launcher apple; then
        echo "INCONCLUSIVE | case=apple | the launcher did not start"
        return
    fi
    read_status "$OUT/apple.status"
    PIDS="$PIDS $S_PID"
    echo "info | case=apple pid=$S_PID the process held before it became /bin/sleep: env=$S_ENV stdin=$S_STDIN"
    # /bin/sleep never receives the standard input value, so there is nothing to look for.
    rm -f "$OUT/apple.stdin"
    while [[ "$(ps -o command= -p "$S_PID" 2>/dev/null)" != "sleep $APPLE_CONTROL"* ]]; do
        n=$((n + 1))
        if [ "$n" -gt 10 ]; then
            echo "INCONCLUSIVE | case=apple | the process did not become /bin/sleep"
            return
        fi
        sleep 1
    done
    if [ "$S_ENV" != held ]; then
        echo "INCONCLUSIVE | case=apple | the launcher does not hold the value"
        return
    fi
    probe_live apple "$S_PID" "$APPLE_CONTROL" apple
}

crash_report() { # case, program
    local name=$1 prog=$2 n=0 found="" file dir
    touch "$OUT/$name.start"
    if ! launch "$name" "$prog" "$name-control" crash; then
        echo "INCONCLUSIVE | case=$name | the child did not start"
        return
    fi
    read_status "$OUT/$name.status"
    echo "info | case=$name pid=$S_PID child held at the crash: env=$S_ENV stdin=$S_STDIN"
    if [ "$S_ENV $S_STDIN" != "held held" ]; then
        echo "INCONCLUSIVE | case=$name | the child does not hold both values"
        return
    fi
    while [ -z "$found" ] && [ "$n" -lt 180 ]; do
        sleep 5
        n=$((n + 5))
        for dir in "$HOME/Library/Logs/DiagnosticReports" /Library/Logs/DiagnosticReports; do
            while IFS= read -r file; do
                # The report must be about this process, not an earlier one of the same name.
                if grep -Eq "\"pid\"[[:space:]]*:[[:space:]]*$S_PID([^0-9]|\$)" "$file" 2>/dev/null; then
                    found=$file
                fi
            done < <(find "$dir" -type f -name "*$prog*" -newer "$OUT/$name.start" 2>/dev/null)
        done
    done
    if [ -z "$found" ]; then
        echo "INCONCLUSIVE | case=$name route=crash-report | no readable report after $n seconds"
        return
    fi
    sleep 5 # lets the writer finish
    echo "info | case=$name report found within $n seconds; the file, its directory and their access rules:"
    ls -le "$found"
    ls -lde "$(dirname "$found")"
    KXSPIKE_PROBE_CONTROL=probe-control-text "$BIN/probe" file "$name" "$found" "$prog" \
        "env=$OUT/$name.env" "stdin=$OUT/$name.stdin" ||
        echo "INCONCLUSIVE | case=$name reader=same-user | the probe ended with an error"
    printf 'file %s %s %s %s\n' "$name" "$prog" "$name" "$found" >>"$OUT/session"
}

other_user() {
    echo
    echo "Other-user part. The person at the guest types this in a second Terminal window:"
    echo "  sudo '$HERE/admin-other-user.sh' '$OUT' | tee '$OUT/other-user.txt'"
    if [ -t 0 ]; then
        read -r -p "Press Return here when that command has ended, or to leave this part out: " _
    fi
    if grep -q '^other-user part complete$' "$OUT/other-user.txt" 2>/dev/null; then
        cat "$OUT/other-user.txt"
    else
        echo "INCONCLUSIVE | reader=nobody | the other-user part was not run to its end"
    fi
}

main() {
    trap cleanup EXIT
    trap 'exit 130' INT TERM
    date '+date: %Y-%m-%d'
    sw_vers
    csrutil status
    sysctl hw.model
    clang --version | head -1
    mkdir "$BIN" || stop "cannot create the build directory"
    : >"$OUT/session"
    build probe.c probe
    build target.c kxspike-plain
    build target.c kxspike-hard -o runtime
    build target.c kxspike-cplain
    build target.c kxspike-chard -o runtime
    local name
    for name in kxspike-plain kxspike-hard kxspike-cplain kxspike-chard; do
        echo "info | $name $(codesign -dv "$BIN/$name" 2>&1 | grep -o 'flags=[^ ]*')"
    done
    codesign -dv "$BIN/kxspike-hard" 2>&1 | grep -q 'flags=.*runtime' || stop "hardened runtime flag is missing"
    codesign -dv "$BIN/kxspike-chard" 2>&1 | grep -q 'flags=.*runtime' || stop "hardened runtime flag is missing"
    codesign -dv "$BIN/kxspike-plain" 2>&1 | grep -q 'flags=.*runtime' && stop "the plain program has the hardened runtime"
    echo "info | /bin/sleep $(codesign -dv /bin/sleep 2>&1 | grep -oE 'flags=[^ ]*|Platform identifier=.*' | tr '\n' ' ')"

    parent_and_grandchild plain kxspike-plain
    parent_and_grandchild hardened kxspike-hard
    apple_target
    crash_report crash-plain kxspike-cplain
    crash_report crash-hardened kxspike-chard
    other_user
    echo "raw output: $OUT/raw.txt"
    exit 0 # main runs in a pipeline's subshell, where only an exit fires the trap
}

main 2>&1 | tee "$OUT/raw.txt"
exit "${PIPESTATUS[0]}"

#!/bin/bash
# Items (1) to (3) of the spike SA/S-32 (IMPLEMENTATION_PLAN section 2), under the ADR 0042 amendment of 2026-12-28. Item (4) is a job of the workflow.
# Programs are called by name, so that the test can put stand-ins before them; the workflow sets PATH to the system folders.
# Nothing is cleaned up: a hosted machine is used once and then destroyed.
# It stays within bash 3.2, the bash of macOS.
set -u -o pipefail

die() {
    echo "REFUSED: $*"
    exit 1
}

# This runs on a GitHub-hosted macOS machine and nowhere else: it uses root and leaves an account and daemons behind.
[ "${GITHUB_ACTIONS:-}" = true ] || die 'not a GitHub Actions job'
[ "${RUNNER_ENVIRONMENT:-}" = github-hosted ] || die 'not a GitHub-hosted runner'
[ "$(uname -s)" = Darwin ] || die 'not macOS'

# The state of the machine comes first (row: "Record csrutil status and fdesetup status first").
for record in 'sw_vers' 'csrutil status' 'fdesetup status'; do
    echo "\$ $record"
    # shellcheck disable=SC2086 # the words of the command
    answer=$($record) && [ -n "$answer" ] || die "no answer from: $record"
    echo "$answer"
done

# The spike identity of PRD PD-99.
ACCOUNT=_kxspike
PREFIX=invalid.kexat.spike
ROOT='/Library/Application Support/KexatSpike'
DAEMONS=/Library/LaunchDaemons
work=$(mktemp -d) || die 'no temporary folder'
uid='' why='' prepared=''

create_account() {
    local users gids n
    users=$(dscl . -list /Users UniqueID) && [ -n "$users" ] &&
        gids=$(dscl . -list /Groups PrimaryGroupID) && [ -n "$gids" ] ||
        { why='the used UIDs and GIDs were not read'; return 1; }
    ! grep -q "^$ACCOUNT[[:space:]]" <<<"$users"$'\n'"$gids" || { why="$ACCOUNT exists already"; return 1; }
    for ((n = 450; n <= 499; n++)); do
        grep -q "[[:space:]]$n\$" <<<"$users"$'\n'"$gids" || { uid=$n; break; }
    done
    [ -n "$uid" ] || { why='no free UID from 450 to 499'; return 1; }
    sudo -n dscl . -create "/Groups/$ACCOUNT" &&
        sudo -n dscl . -create "/Groups/$ACCOUNT" PrimaryGroupID "$uid" &&
        sudo -n dscl . -create "/Users/$ACCOUNT" &&
        sudo -n dscl . -create "/Users/$ACCOUNT" UniqueID "$uid" &&
        sudo -n dscl . -create "/Users/$ACCOUNT" PrimaryGroupID "$uid" &&
        sudo -n dscl . -create "/Users/$ACCOUNT" UserShell /usr/bin/false &&
        sudo -n dscl . -create "/Users/$ACCOUNT" NFSHomeDirectory /var/empty ||
        { why='dscl did not create the group and the account'; return 1; }
    n=$(id -u "$ACCOUNT") && [ "$n" = "$uid" ] || { why="id does not return the UID $uid"; return 1; }
}

build() { # genuine or foreign
    clang -Wall -Werror "-DSPIKE_TAG=\"$1\"" -o "$work/$1" "${0%/*}/daemon.c" &&
        codesign -f -s - -i "$PREFIX.sas32" "$work/$1"
}

# A program that launchd starts from a system folder belongs to root; only the output folder belongs to the role account.
install_program() { # built program, installed name
    sudo -n cp "$work/$1" "$ROOT/$2" &&
        sudo -n chown root:wheel "$ROOT/$2" &&
        sudo -n chmod 755 "$ROOT/$2"
}

cdhash_of() { # built program
    codesign -d -vvv "$work/$1" 2>&1 | sed -n 's/^CDHash=\([0-9a-f]\{40\}\)$/\1/p'
}

prepare() {
    build genuine && build foreign && ! cmp -s "$work/genuine" "$work/foreign" &&
        sudo -n mkdir -p "$ROOT/out" &&
        sudo -n chown root:wheel "$ROOT" &&
        sudo -n chown "$ACCOUNT:$ACCOUNT" "$ROOT/out" &&
        sudo -n chmod 755 "$ROOT" "$ROOT/out" &&
        prepared=1 || return 1
    # Recorded, so that the report can compare them with the property list of item (3).
    echo "CDHash of the genuine program: $(cdhash_of genuine)"
    echo "CDHash of the foreign program: $(cdhash_of foreign)"
}

start_daemon() { # label, program name, output name, CDHash as base64 or nothing
    local constraint=''
    [ -z "$4" ] || constraint="<key>SpawnConstraint</key>
<dict>
<key>cdhash</key>
<data>$4</data>
</dict>"
    cat >"$work/$1.plist" <<PLIST || return 1
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
<key>Label</key>
<string>$1</string>
<key>UserName</key>
<string>$ACCOUNT</string>
<key>ProgramArguments</key>
<array>
<string>$ROOT/$2</string>
<string>$ROOT/out/$3</string>
</array>
<key>RunAtLoad</key>
<true/>
$constraint
</dict>
</plist>
PLIST
    sudo -n cp "$work/$1.plist" "$DAEMONS/$1.plist" &&
        sudo -n chown root:wheel "$DAEMONS/$1.plist" &&
        sudo -n chmod 644 "$DAEMONS/$1.plist" &&
        cat "$DAEMONS/$1.plist" &&
        sudo -n launchctl bootstrap system "$DAEMONS/$1.plist"
}

# Sets said to what the program wrote, or to nothing after 30 seconds.
wait_for() { # output name
    local i
    for ((i = 0; i < 30; i++)); do
        said=$(cat "$ROOT/out/$1" 2>/dev/null) && [ -n "$said" ] && return 0
        sleep 1
    done
    said=''
    return 1
}

item1() {
    create_account
}

item2() {
    prepare || { why='the programs were not built, signed or put in place'; return 1; }
    install_program genuine daemon && start_daemon "$PREFIX.sas32" daemon daemon '' ||
        { why='the daemon was not installed and started'; return 1; }
    wait_for daemon || { why='the daemon wrote nothing'; launchd_state "$PREFIX.sas32"; return 1; }
    echo "the daemon wrote: $said"
    [ "$said" = "genuine account=$ACCOUNT uid=$uid" ] || { why="the daemon did not write the expected line for $ACCOUNT"; launchd_state "$PREFIX.sas32"; return 1; }
}

# Starts the genuine program as a service, moves the foreign one to its path and starts the service again.
# Sets why to what was observed. It returns 1 where there is nothing to record.
swap() { # label, installed name, with or without, CDHash as base64 or nothing
    local label=$1 name=$2 with=$3 since ran='' other='' sign='' unread=''
    since=$(date '+%Y-%m-%d %H:%M:%S') || { why='no start time for the log'; return 1; }
    install_program genuine "$name" && start_daemon "$label" "$name" "$name" "$4" ||
        { why="the daemon $with the SpawnConstraint was not installed and started"; launchd_state "$label"; constraint_lines "$since"; return 1; }
    wait_for "$name" ||
        { why="the genuine program did not run $with the SpawnConstraint"; launchd_state "$label"; constraint_lines "$since"; return 1; }
    [ "$said" = "genuine account=$ACCOUNT uid=$uid" ] ||
        { why="the output $with the SpawnConstraint is not the expected line: $said"; launchd_state "$label"; constraint_lines "$since"; return 1; }
    echo "the genuine program wrote: $said"

    # A move gives the path a new file. Writing into the old one could be refused for its cached signature, not for the constraint.
    install_program foreign foreign &&
        sudo -n mv -f "$ROOT/foreign" "$ROOT/$name" &&
        sudo -n rm -f "$ROOT/out/$name" ||
        { why='the foreign program was not put at the path'; return 1; }
    since=$(date '+%Y-%m-%d %H:%M:%S') || { why='no start time for the log'; return 1; }
    # A refused start may make this command fail, so its status is recorded and decides nothing.
    sudo -n launchctl kickstart "system/$label"
    echo "launchctl kickstart ended with status $?"
    wait_for "$name"
    # The state is recorded and decides nothing: the output of launchctl has no fixed format.
    launchd_state "$label"
    sleep 5 # the unified log is written with a delay
    constraint_lines "$since" || unread=1
    # A violation counts only when it was enforced and names the program of this service.
    [ -n "$unread" ] || sign=$(grep -F 'AMFI: Launch Constraint Violation (enforcing)' <<<"$lines" | grep -F "$ROOT/$name")
    # Read once more: launchd may have started the program after the wait ended.
    [ -n "$said" ] || said=$(cat "$ROOT/out/$name" 2>/dev/null)
    if [ -n "$said" ]; then
        echo "after the second start the output is: $said"
        if [ "$said" = "foreign account=$ACCOUNT uid=$uid" ]; then ran=1; else other=1; fi
    fi
    if [ -n "$other" ]; then
        why="the output after the second start is not the expected line: $said"
        return 1
    elif [ -n "$ran" ]; then
        why="the genuine program ran, the foreign program ran${sign:+, and the log shows an enforced violation}"
    elif [ -n "$unread" ]; then
        why='the unified log was not read'
        return 1
    elif [ -n "$sign" ]; then
        why='the genuine program ran, the foreign program was refused and the log shows the violation'
    else
        why='the foreign program did not run and the log shows no sign of a refusal'
        return 1
    fi
}

# Recorded with no pass or fail. It is NO RECORD where a step before these records failed, where the genuine program did not run, where either program wrote another line than expected, or where the foreign program did not run and the log shows no enforced violation that names it.
item3() {
    local cdhash data
    [ -n "$prepared" ] || { why='the programs were not built, signed or put in place'; return 1; }
    cdhash=$(cdhash_of genuine) && [ ${#cdhash} -eq 40 ] || { why='no CDHash of the genuine program'; return 1; }
    data=$(printf '%s' "$cdhash" | xxd -r -p | base64) && [ ${#data} -eq 28 ] ||
        { why='the CDHash was not turned into plist data'; return 1; }
    swap "$PREFIX.sas32.constraint" constrained with "$data"
}

# The same swap with no SpawnConstraint, to tell whether a refusal can be tied to the constraint. It is not part of the row's criterion and decides no status.
control() {
    [ -n "$prepared" ] || { why='the programs were not built, signed or put in place'; return 1; }
    swap "$PREFIX.sas32.control" control without ''
}

launchd_state() { # label
    local state
    state=$(launchctl print "system/$1") &&
        grep -E '^[[:space:]]*(state|runs|last exit code|last exit reason|job state) = ' <<<"$state" ||
        echo "launchctl print gave no state for $1"
}

# Sets lines to the launch constraint lines of the unified log since the given time, and shows all of them: the machine is gone after the job.
constraint_lines() { # start time
    lines=$(log show --style compact --start "$1" --predicate 'eventMessage CONTAINS "Launch Constraint"') ||
        { echo 'the unified log was not read'; return 1; }
    echo "$lines"
}

status=0
if item1; then
    echo "item 1: PASS $ACCOUNT has the UID $uid"
    if item2; then
        echo "item 2: PASS the daemon runs as $ACCOUNT"
    else
        echo "item 2: FAIL $why"
        status=1
    fi
    if item3; then
        echo "item 3: RECORDED $why"
    else
        echo "item 3: NO RECORD $why"
        status=1
    fi
    if control; then
        echo "item 3 control: RECORDED $why"
    else
        echo "item 3 control: NO RECORD $why"
    fi
else
    echo "item 1: FAIL $why"
    echo 'item 2: FAIL not attempted, item 1 failed'
    echo 'item 3: NO RECORD not attempted, item 1 failed'
    echo 'item 3 control: NO RECORD not attempted, item 1 failed'
    status=1
fi
exit "$status"

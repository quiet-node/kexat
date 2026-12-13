#!/bin/sh
# Read-only inventory of spike-identity state left on this Mac (spikes/CLEANUP.md
# section 6). It lists what exists and changes nothing. It needs no root: checks
# that need root are reported as "NOT CHECKED" for the owner to run by hand.
#
# Usage: verify-clean.sh -p PREFIX [-r INSTALL_ROOT] [-a ROLE_ACCOUNT]...
#
# Exit status: 1 spike state found; 2 usage error; 3 nothing found by the
# checks that ran. There is no 0: some checks always need root, so a run of this
# script alone never proves the clean state. Every NOT CHECKED and REVIEW line
# is covered by the owner's checks of CLEANUP.md section 6.

set -u

usage() {
    echo "usage: verify-clean.sh -p PREFIX [-r INSTALL_ROOT] [-a ROLE_ACCOUNT]..." >&2
    exit 2
}

prefix=''
root=''
accounts=''
while getopts 'p:r:a:' opt; do
    case "$opt" in
        p) prefix="$OPTARG" ;;
        r) root="$OPTARG" ;;
        a) accounts="$accounts$OPTARG
" ;;
        *) usage ;;
    esac
done
shift $((OPTIND - 1))
[ "$#" -eq 0 ] || usage

# The prefix is the spike-only reverse-DNS prefix (plan 2.1 "Identity").
case "$prefix" in
    '') echo "refused: a prefix is required" >&2; exit 2 ;;
    *[!A-Za-z0-9.-]*) echo "refused: the prefix may hold only letters, digits, dots and hyphens" >&2; exit 2 ;;
    .* | *.) echo "refused: the prefix may not start or end with a dot" >&2; exit 2 ;;
    *.*) ;;
    *) echo "refused: the prefix must contain a dot" >&2; exit 2 ;;
esac
if [ "${#prefix}" -lt 5 ]; then
    echo "refused: the prefix must be at least 5 characters" >&2
    exit 2
fi
case "$root" in
    '' | /*) ;;
    *) echo "refused: the install root must be an absolute path" >&2; exit 2 ;;
esac
while IFS= read -r a; do
    case "$a" in
        '') ;;
        _*) case "$a" in *[!A-Za-z0-9_.-]*) echo "refused: bad role account name" >&2; exit 2 ;; esac ;;
        *) echo "refused: a role account name starts with an underscore" >&2; exit 2 ;;
    esac
done <<END_OF_ACCOUNTS
$accounts
END_OF_ACCOUNTS

found=0

finding() {
    echo "FOUND: $1"
    found=1
}

not_checked() {
    echo "NOT CHECKED: $1"
}

# Print each line of standard input that holds the prefix as a fixed string.
match_prefix() {
    grep -F -- "$prefix" || true
}

# $1 is a label, $2 the matched lines; prints nothing when $2 is empty.
report() {
    if [ -n "$2" ]; then
        finding "$1"
        printf '%s\n' "$2" | sed 's/^/    /'
    fi
}

# Runs a listing command and reports the lines that hold the prefix. A command
# that fails is reported as NOT CHECKED, never as clean.
check() {
    label="$1"
    shift
    if out="$("$@" 2>/dev/null)"; then
        report "$label" "$(printf '%s\n' "$out" | match_prefix)"
    else
        not_checked "$label (the listing command failed)"
    fi
}

# A directory that does not exist holds nothing to find.
check_dir() {
    if [ -d "$2" ]; then
        check "$1" ls -1 "$2"
    fi
}

uid="$(id -u)"

# Taken once, before any grep of the prefix runs, so the listing holds no such
# grep. This script's own command line holds the prefix and is dropped by name.
if procs="$(ps -axo pid,user,command 2>/dev/null)"; then
    procs="$(printf '%s\n' "$procs" | grep -v -F -- 'verify-clean.sh' || true)"
    report "processes" "$(printf '%s\n' "$procs" | match_prefix)"
else
    procs=''
    not_checked "processes (the listing command failed)"
fi

check "launchd jobs in the system domain" launchctl print system
check "launchd jobs in this user's GUI domain" launchctl print "gui/$uid"
check "disabled overrides in the system domain" launchctl print-disabled system
check "disabled overrides in this user's GUI domain" launchctl print-disabled "gui/$uid"
check_dir "LaunchDaemon plists" /Library/LaunchDaemons
check_dir "global LaunchAgent plists" /Library/LaunchAgents
check_dir "this user's LaunchAgent plists" "$HOME/Library/LaunchAgents"
check "installer receipts" pkgutil --pkgs
check_dir "system-wide Chrome native messaging manifests" /Library/Google/Chrome/NativeMessagingHosts

if [ -n "$root" ]; then
    if [ -e "$root" ]; then
        finding "install root exists: $root"
    fi
    report "processes running from the install root" "$(printf '%s\n' "$procs" | grep -F -- "$root" || true)"
else
    not_checked "install root (pass -r)"
fi

if ! dscl . -list /Users UniqueID > /dev/null 2>&1; then
    not_checked "role accounts and the UID 450 to 499 review (dscl failed)"
elif [ -n "$accounts" ]; then
    while IFS= read -r a; do
        [ -n "$a" ] || continue
        if dscl . -read "/Users/$a" UniqueID > /dev/null 2>&1; then
            finding "role account exists: $a"
        fi
        if dscl . -read "/Groups/$a" PrimaryGroupID > /dev/null 2>&1; then
            finding "group with the role account's name exists: $a"
        fi
    done <<END_OF_ACCOUNTS
$accounts
END_OF_ACCOUNTS
else
    not_checked "role accounts (pass -a for each)"
fi

range="$(dscl . -list /Users UniqueID 2>/dev/null | awk '$2 >= 450 && $2 <= 499' || true)"
if [ -n "$range" ]; then
    echo "REVIEW: local accounts with UID 450 to 499; each must be explained in the spike report"
    printf '%s\n' "$range" | sed 's/^/    /'
fi

not_checked "files owned by role-account UIDs, including /private/var/folders (needs root; CLEANUP.md 4.5)"
not_checked "packet-filter anchors and state (needs root; CLEANUP.md 4.11)"
not_checked "GUI domains of other logged-in users (CLEANUP.md 4.1)"
not_checked "keychain items and Secure Enclave keys (CLEANUP.md 4.12)"
not_checked "settings without a spike name (CLEANUP.md section 5)"

if [ "$found" -ne 0 ]; then
    exit 1
fi
exit 3

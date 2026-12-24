#!/bin/sh
# Read-only inventory of spike-identity state left on this Mac (experiments/CLEANUP.md
# section 5). It lists what exists and changes nothing. It needs no root: checks
# that need root or a person are named on "NOT CHECKED (manual)" lines with the
# row of the table in CLEANUP.md section 3 that covers each.
#
# Usage: verify-clean.sh -p PREFIX -r INSTALL_ROOT -a ROLE_ACCOUNT [-a ROLE_ACCOUNT]...
#
# Exit status:
#   1  spike state found
#   2  usage error, including a refused prefix
#   3  nothing found; only the manual checks remain (the accepted result)
#   4  nothing found, but a listing failed or -r or -a was not given
# There is no 0: this script alone never proves the clean state.

set -u

usage() {
    echo "usage: verify-clean.sh -p PREFIX -r INSTALL_ROOT -a ROLE_ACCOUNT [-a ROLE_ACCOUNT]..." >&2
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

# The prefix is the spike-only reverse-DNS prefix (plan 2.1 "Identity", PD-99).
case "$prefix" in
    '') echo "refused: a prefix is required" >&2; exit 2 ;;
    *[!A-Za-z0-9.-]*) echo "refused: the prefix may hold only letters, digits, dots and hyphens" >&2; exit 2 ;;
    .* | *. | *..* | -*) echo "refused: the prefix may not start or end with a dot, hold an empty label or start with a hyphen" >&2; exit 2 ;;
    *.*) ;;
    *) echo "refused: the prefix must contain a dot" >&2; exit 2 ;;
esac
case "$(printf '%s' "$prefix" | tr '[:upper:]' '[:lower:]')" in
    com.apple | com.apple.*) echo "refused: the prefix may not be com.apple or under it" >&2; exit 2 ;;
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
        -* | *[!A-Za-z0-9_.-]*) echo "refused: bad role account name" >&2; exit 2 ;;
    esac
done <<END_OF_ACCOUNTS
$accounts
END_OF_ACCOUNTS

# Matches the prefix only as a whole identifier or followed by a dot, so that
# com.example never matches com.example2 or org.com.example.
prefix_re="(^|[^A-Za-z0-9.-])$(printf '%s' "$prefix" | sed 's/[.]/\\./g')(\$|[^A-Za-z0-9-])"

found=0
failed=0

finding() {
    echo "FOUND: $1"
    found=1
}

check_failed() {
    echo "NOT CHECKED (failed): $1"
    failed=1
}

manual() {
    echo "NOT CHECKED (manual): $1"
}

# Print each line of standard input that names the prefix. Bytes, not characters,
# are compared, so that a byte that is no text cannot hide the prefix beside it.
match_prefix() {
    LC_ALL=C grep -a -E -- "$prefix_re" || true
}

# Leaves out a launchd override that reads "=> enabled", which is not spike state:
# entries stay listed that way after launchctl enable, in print-disabled and in the
# disabled section of print. Only launchctl listings may be filtered with it: in any
# other listing a program or a file could take itself out by such a name.
drop_enabled() {
    LC_ALL=C grep -a -v -E -- '^[[:space:]]*"[^"]*"[[:space:]]*=>[[:space:]]*enabled[[:space:]]*$' || true
}

# $1 is a label, $2 the matched lines; prints nothing when $2 is empty.
report() {
    if [ -n "$2" ]; then
        finding "$1"
        printf '%s\n' "$2" | sed 's/^/    /'
    fi
}

# Runs a listing command and reports the lines that name the prefix. The
# command's own status is checked before its output is filtered, so a failed
# listing is never read as clean.
check() {
    label="$1"
    shift
    if out="$("$@" 2>/dev/null)"; then
        [ "$1" != launchctl ] || out="$(printf '%s\n' "$out" | drop_enabled)"
        report "$label" "$(printf '%s\n' "$out" | match_prefix)"
    else
        check_failed "$label (the listing command failed)"
    fi
}


# A directory that does not exist holds nothing to find; one that exists but
# cannot be read is a failed listing.
check_dir() {
    if [ -d "$2" ]; then
        check "$1" ls -1 "$2"
    elif [ -e "$2" ]; then
        check_failed "$1 ($2 is not a directory)"
    fi
}

uid="$(id -u)"

# Taken once, before any grep of the prefix runs, so the listing holds no such
# grep. This script's own command line holds the prefix: the script and its child
# processes are dropped by number, never by name, since any program can put a name
# in its command line. -ww keeps ps from cutting a long line at the terminal width.
if procs="$(ps -axwwo pid,ppid,user,command 2>/dev/null)" &&
    procs="$(printf '%s\n' "$procs" | LC_ALL=C awk -v self="$$" '$1 != self && $2 != self')"; then
    report "processes" "$(printf '%s\n' "$procs" | match_prefix)"
else
    procs=''
    check_failed "processes (the listing command failed)"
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
    parent="${root%/*}"
    [ -n "$parent" ] || parent=/
    if [ -e "$root" ] || [ -L "$root" ]; then
        finding "install root exists: $root"
    elif [ ! -d "$parent" ] || [ ! -x "$parent" ]; then
        # A missing root reads as absent only when its parent can be searched;
        # otherwise the test cannot tell absent from unreadable.
        check_failed "install root (its parent $parent cannot be searched)"
    fi
    if [ -n "$procs" ]; then
        report "processes running from the install root" "$(printf '%s\n' "$procs" | LC_ALL=C grep -a -F -- "$root" || true)"
    fi
else
    check_failed "install root (pass -r)"
fi

if ! users="$(dscl . -list /Users UniqueID 2>/dev/null)"; then
    check_failed "role accounts and the UID 450 to 499 review (dscl failed)"
else
    if [ -n "$accounts" ]; then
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
        check_failed "role accounts (pass -a for each)"
    fi
    range="$(printf '%s\n' "$users" | awk '$2 >= 450 && $2 <= 499')"
    if [ -n "$range" ]; then
        echo "REVIEW: local accounts with UID 450 to 499; each must be explained (CLEANUP.md section 5)"
        printf '%s\n' "$range" | sed 's/^/    /'
    fi
fi

manual "state that only a guest may hold and that needs root to see: files of role accounts, packet-filter rules, jobs of other logged-in users (row 5)"
manual "keychain items and Secure Enclave keys (row 6)"
manual "copied key blobs (row 7)"
manual "privacy permissions (row 8)"
manual "login items (row 9)"
manual "test certificates, signing identities and trust settings (row 12)"
manual "settings without a spike name (row 13)"
manual "every other row that applies to the run (CLEANUP.md section 3)"

if [ "$found" -ne 0 ]; then
    exit 1
fi
if [ "$failed" -ne 0 ]; then
    exit 4
fi
exit 3

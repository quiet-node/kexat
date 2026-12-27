#!/bin/sh
# The host side of a guest run (CLEANUP.md), started by the owner in the Terminal of the
# separate test account. F3/S3 is the first run that uses it.
#
# Usage: /bin/sh host.sh before               once, before the run: the private note, and UTM
#        /bin/sh host.sh results <address>    after the last guest step: fetches the results
#        /bin/sh host.sh after                once before and once after the removals
#
# It deletes nothing and changes no setting: it prints what the owner removes, by exact
# path or as one command. It overwrites no file.
#
# Exit status: 0 done, and for "after": each check that this script makes is clean;
# 1 stopped, or "after" found something or a listing failed; 2 wrong usage;
# 3 only "after": nothing found, but the answer sheet names things to read or open.

PATH=/usr/bin:/bin:/usr/sbin:/sbin
LC_ALL=C
export PATH LC_ALL
set -uC
umask 077

# Read from the digest field of UTM.dmg at
# https://api.github.com/repos/utmapp/UTM/releases/tags/v5.0.9-2 on 2026-12-25.
utm_url=https://github.com/utmapp/UTM/releases/download/v5.0.9-2/UTM.dmg
utm_sha256=1a76ddcf61ab424a5ae1d1b68a16a9b2e84b748716afce905ee77740d8e86127
# IMPLEMENTATION_PLAN section 2.1, "Identity values".
keychain_id=invalid.kexat.spike.keychain

state_before="$HOME/state-before.txt"
settings_before="$HOME/settings-before.txt"
names="$HOME/private-names.txt"
utm_dmg="$HOME/UTM.dmg"
utm_app="$HOME/Applications/UTM.app"
results="$HOME/kexat-results"
tab="$(printf '\t')"

stop() {
    printf 'STOP: %s\n' "$*" >&2
    exit 1
}

usage() {
    echo "usage: host.sh before | results <address> | after" >&2
    exit 2
}

# ---- What "before" saves and "after" compares ----

# Runs find with the arguments given, which end with -print0 for -print. Prints each path as one
# line, with "?" for a line break in it, and then each line of its messages after "find: ". So no
# part of a path that find lists passes as a path of its own or as a message, and a path with a
# line break equals none that this script knows. A message about a name with a line break is
# split, and each part stays behind "find: ". Ends with the exit status of find, or with 2.
listing() {
    {
        said="$({ { find "$@"; echo "exit status $?" >&2; } | tr '\n\000' '?\n' >&3 || echo "exit status 2"; } 2>&1)"
    } 3>&1
    printf '%s\n' "$said" | sed -e '$d' -e 's/^find: //' -e 's/^/find: /' || return 2
    return "${said##*exit status }"
}

# The files, receipts and trust settings of the Mac, as the command of CLEANUP.md section 2 lists
# them, and the exit status of find. The receipts and the trust settings have a label.
state() {
    {
        listing "$HOME" /Applications /Library /Users/Shared -maxdepth 3 -print0
        echo "exit status $?"
        {
            pkgutil --pkgs
            security dump-trust-settings
            security dump-trust-settings -d
            security dump-trust-settings -s
        } 2>&1 | sed 's/^/receipt or trust setting: /'
    } | sort
}

# Fails unless the saved state $1 holds each folder it starts from, one end of find that is no
# crash, and a receipt of macOS.
state_is_whole() {
    for start in "$HOME" /Applications /Library /Users/Shared; do
        grep -qxF -- "$start" "$1" || return 1
    done
    case "$(grep '^exit status ' "$1")" in
        'exit status 0' | 'exit status 1') grep -q '^receipt or trust setting: com\.apple\.' "$1" ;;
        *) return 1 ;;
    esac
}

readings='fingerprints touch-id sleep debugging keychain-files identities trust trust-admin trust-system receipts apps crash-reports outside-home'

# Prints what the reading $1 shows now, with every error, and then its exit status.
reading() {
    case "$1" in
        fingerprints) bioutil -c ;;
        touch-id) bioutil -r ;;
        # The settings of the whole Mac, and those of each power source. What "pmset -g" prints
        # after them depends on the power source and on who keeps the Mac awake at this moment.
        sleep)
            whole_mac="$(pmset -g)" && sources="$(pmset -g custom)" && [ -n "$sources" ] &&
                case "$whole_mac" in
                    'System-wide power settings:'*'Currently in use:'*) printf '%s\n' "${whole_mac%%Currently in use:*}" "$sources" ;;
                    'System-wide power settings:'*) echo 'pmset -g does not print the heading "Currently in use:"'; false ;;
                    *) echo 'pmset -g does not start with the heading "System-wide power settings:"'; false ;;
                esac
            ;;
        debugging) DevToolsSecurity -status ;;
        # -q prints a line break in a name as "?", so that each name is one line.
        keychain-files) ls -Aq "$HOME/Library/Keychains" ;;
        identities) security find-identity -p codesigning ;;
        trust) security dump-trust-settings ;;
        trust-admin) security dump-trust-settings -d ;;
        trust-system) security dump-trust-settings -s ;;
        receipts) pkgutil --pkgs ;;
        apps) listing "$HOME" /Applications /Users/Shared -name '*.app' -prune -print0 ;;
        crash-reports)
            [ ! -e "$HOME/Library/Logs/DiagnosticReports" ] || ls -Aq "$HOME/Library/Logs/DiagnosticReports"
            ;;
        outside-home) listing /Applications /Library /Users/Shared /private/tmp /private/var -user "$account" -print0 ;;
    esac < /dev/null 2>&1
    echo "exit status $?"
}

# Fails if the text $2 of the reading $1 shows that its command did not work. A trust
# listing ends with status 1 when there is nothing to list, and says so. So does find after
# a folder it may not read; sort_lines judges what it said. Only the last line is the exit
# status. Sets "ended" to it. Limit: an empty text fails only for the kinds named first, and a
# text with exit status 0 is not judged by its wording here.
reading_worked() {
    ended="$(printf '%s\n' "$2" | tail -n 1)"
    case "$1:$2" in
        fingerprints:exit* | touch-id:exit* | debugging:exit* | identities:exit* | trust*:exit*) return 1 ;;
        trust*:*'No Trust Settings were found'* | apps:* | outside-home:*) [ "$ended" = 'exit status 0' ] || [ "$ended" = 'exit status 1' ] ;;
        *) [ "$ended" = 'exit status 0' ] ;;
    esac
}

# Prints the reading $1 as "before" saved it.
saved() {
    awk -v start="== $1" '/^== / { on = $0 == start; next } on' "$settings_before"
}

# ---- Names ----

plain_name() {
    [ -n "$1" ] && rest="$(printf '%s' "$1" | tr -d '\40-\176')" && [ -z "$rest" ]
}

# Adds the name $1 to the names file, once.
add_line() {
    if [ -e "$names" ] && grep -qxF -- "$1" "$names"; then return 0; fi
    # The owner adds names by hand, and the last line may have no line end.
    if [ -s "$names" ]; then
        last="$(tail -c 1 "$names")" || stop "cannot read $names"
        [ -z "$last" ] || echo >> "$names"
    fi
    printf '%s\n' "$1" >> "$names" || stop "cannot write $names"
}

# Adds a name as CLEANUP.md section 2 asks: a name of several words, or with a letter that
# is not plain, gets its longest plain part on a line of its own. The full spelling of the
# second kind stays with the owner, because the names file is plain ASCII.
by_hand=""
add_name() { # what it is, the name
    [ -n "$2" ] || stop "no $1 was printed"
    if plain_name "$2"; then
        add_line "$2"
        case "$2" in *' '*) ;; *) return 0 ;; esac
    else
        by_hand="$by_hand
  - the $1, spelled in plain letters: it holds a letter or sign that is not plain ASCII"
    fi
    parts="$(printf '%s\n' "$2" | tr -cs 'A-Za-z0-9\n' '\n')" &&
        part="$(printf '%s\n' "$parts" | awk 'length($0) > length(best) { best = $0 } END { print best }')" ||
        stop "the longest plain part of the $1 cannot be read"
    [ -z "$part" ] || add_line "$part"
}

# ---- Every use ----

folder="$(dirname "$0")" && here="$(cd "$folder" && pwd)" || stop "the folder of this script cannot be opened"
case "${1:-}" in
    before | after) [ $# -eq 1 ] || usage ;;
    results) [ $# -eq 2 ] || usage ;;
    *) usage ;;
esac
[ "$(sysctl -n kern.hv_vmm_present 2>&1)" = 0 ] || stop "this is not plainly a real Mac: host.sh runs on the host, never in a guest"
[ -d "$HOME" ] || stop "the home folder $HOME does not exist"
# "after" compares paths with those of the scripts and of the home, and gives them to find.
case "$here$HOME" in *[!A-Za-z0-9._/-]*) stop "$here or $HOME holds a character that is no plain letter, digit, point, hyphen or underscore" ;; esac
[ "$(id -u)" -ge 501 ] || stop "this is not an ordinary account"
account="$(id -un)" && [ -n "$account" ] || stop "the account has no name"
groups="$(id -Gn)" && [ -n "$groups" ] || stop "the groups of $account cannot be read"
case " $groups " in
    *" admin "*) stop "$account is an administrator: log in as the separate test account, a Standard account" ;;
esac

# "results" and "after" need the note that "before" wrote in this account.
needs_note() {
    for file in "$state_before" "$settings_before" "$names"; do
        [ -s "$file" ] || stop "$file is missing or empty: \"host.sh before\" did not finish in this account"
    done
    [ "$(head -n 1 "$names")" = "$account" ] || stop "the note in $names does not start with the name of this account, $account"
}

before() {
    for file in "$state_before" "$settings_before" "$names" "$HOME/state-after.txt" "$HOME/answers.txt" "$results" "$utm_dmg" "$utm_app" /Applications/UTM.app; do
        if [ -e "$file" ] || [ -L "$file" ]; then stop "$file exists already, from an earlier run or start. Nothing was changed"; fi
    done

    echo "Saving the state of the Mac. This takes a few minutes."
    # The names file comes first, and with the account's own name on its first line.
    add_line "$account"
    full_name="$(id -F)" || stop "id -F failed"
    add_name "full name of this account" "$full_name"
    for command in hostname 'scutil --get ComputerName' 'scutil --get LocalHostName'; do
        # shellcheck disable=SC2086 # the words of one of the three commands above
        name="$($command)" || stop "$command failed"
        add_name "name that \"$command\" prints" "$name"
    done
    users="$(dscl . -list /Users UniqueID)" || stop "the accounts of this Mac cannot be listed"
    others="$(printf '%s\n' "$users" | awk -v me="$account" '$2 >= 501 && $1 == me { found = 1 } $2 >= 501 && $1 != me { print $1 } END { exit !found }')" ||
        stop "the list of accounts does not hold $account"
    for other in $others; do
        add_name "name of another account" "$other"
        full_name="$(dscl . -read "/Users/$other" RealName)" &&
            full_name="$(printf '%s\n' "$full_name" | awk '{ sub(/^RealName:/, ""); sub(/^ +/, "") } NF { print; exit }')" ||
            stop "the full name of the account $other cannot be read"
        [ -z "$full_name" ] || add_name "full name of another account" "$full_name"
    done

    for name in $readings; do
        text="$(reading "$name")"
        reading_worked "$name" "$text" || stop "the reading \"$name\" failed: $(printf '%s\n' "$text" | tail -n 2 | tr '\n' ' '). $again"
        printf '== %s\n%s\n' "$name" "$text" >> "$settings_before" || stop "cannot write $settings_before"
    done
    state > "$state_before" || stop "cannot write $state_before"
    state_is_whole "$state_before" || stop "the listing in $state_before is not whole. $again"

    echo "Fetching UTM."
    curl --proto '=https' --proto-redir '=https' -fL -o "$utm_dmg" "$utm_url" || stop "the download of UTM failed. $again"
    sum="$(shasum -a 256 < "$utm_dmg" | cut -d ' ' -f 1)"
    [ "$sum" = "$utm_sha256" ] || stop "the SHA-256 of $utm_dmg is not the expected one but \"$sum\". Do not open this file. $again"
    mounted="$(hdiutil attach -nobrowse -readonly "$utm_dmg" < /dev/null)" || stop "$utm_dmg cannot be opened. $again"
    volume="$(printf '%s\n' "$mounted" | awk -F "$tab" '$NF ~ /^\/Volumes\// { print $NF }')"
    [ -d "$volume/UTM.app" ] || stop "$utm_dmg holds no UTM.app where it should be: \"$volume\". $again"
    [ -d "$HOME/Applications" ] || mkdir "$HOME/Applications" || stop "$HOME/Applications cannot be made. $again"
    ditto "$volume/UTM.app" "$utm_app" || stop "UTM cannot be copied. $again"
    hdiutil detach "$volume" > /dev/null || stop "the disk image at $volume cannot be closed. $again"
    codesign --verify --deep --strict --verbose=2 "$utm_app" || stop "the signature of $utm_app is not valid. Do not start it. $again"
    assessed="$(spctl --assess --type execute --verbose=2 "$utm_app" 2>&1)" || stop "macOS does not accept $utm_app: $assessed. Do not start it. $again"
    printf '%s\n' "$assessed"
    echo "UTM.dmg SHA-256: $sum"

    password="throwaway-$(openssl rand -hex 6)"
    printf '%s\n' "$password" | grep -qE '^throwaway-[0-9a-f]{12}$' || stop "no password could be made"
    cat << EOF || stop "the list of what to record by hand cannot be shown. $again"

Saved: $state_before, $settings_before and $names.

Record by hand in the private note, before UTM starts for the first time:
  - every list in System Settings, Privacy & Security, with its entries
  - General, Login Items & Extensions
  - Touch ID & Password: the switches, and Apple Watch unlock
  - Bluetooth: the paired keyboard
  - General, Sharing: Remote Login
  - Keychain Access: the items of the login keychain
Add to $names, one on each line, in plain letters and with no empty line:
  - the names of your devices: phone, watch, keyboard, drives$by_hand

The password of the new guest, for the paper. This script saves it nowhere and does not show it again:

EOF
    # Not in the text above: bash 3.2 puts such a text into a temporary file. printf is part
    # of the shell, so the password is in no argument list either.
    printf '    %s\n\n' "$password"
}
again="To start again, first delete by hand what this start made: $state_before, $settings_before, $names, and, if they are there, $utm_dmg and $utm_app"

# ---- results ----

# Reads the package that guest.sh makes: "FILE <name>", the lines of that file, each behind a
# ":", and "END" as the last line. Prints "whole", or one line for each fault. Only the files of
# step 13 of the F3/S3 README may be in it, each once and none empty.
read_package() {
    awk '
        BEGIN {
            two = "[0-9][0-9]"
            mode = "(baseline|fda|override)"
            run = "kexat-spike-F3-S3/" two two two two "T" two two two "Z-"
            screen_text = "^kexat-screen/" two "-" mode "-(setup|check|probe)[.]txt$"
            run_file = "^" run mode "/(environment|checks|summary)[.]txt$"
            targets = "^" run "baseline/targets[.]txt$"
        }
        function fault(text) { print text; faults++ }
        ended { fault("after END: " $0); next }
        /^FILE / {
            if (name != "" && !lines) fault("empty: " name)
            name = substr($0, 6); lines = 0
            if (name !~ screen_text && name !~ run_file && name !~ targets) fault("unexpected name: " name)
            if (name in seen) fault("twice: " name)
            if (++files == 201) fault("more than 200 files")
            seen[name]; next
        }
        $0 == "END" { ended = 1; next }
        /^:/ && name != "" { lines++; next }
        { fault("unexpected line: " $0) }
        END {
            if (name != "" && !lines) fault("empty: " name)
            if (!ended) fault("the last line is not END")
            if (!faults) print "whole"
        }'
}

# Prints each file that the package of a whole run must hold and that is not in the names $1.
missing_files() {
    printf '%s\n' "$1" | grep -qE '^kexat-screen/..-baseline-setup\.txt$' || echo "the screen text of the setup"
    for mode in baseline fda override; do
        for kind in probe check; do
            printf '%s\n' "$1" | grep -qE "^kexat-screen/..-$mode-$kind\.txt\$" || echo "the screen text of the $mode $kind"
        done
        for file in environment checks summary; do
            printf '%s\n' "$1" | grep -qE -- "-$mode/$file\.txt\$" || echo "$file.txt of the $mode run"
        done
    done
    # One after the setup and one after the baseline run.
    [ "$(printf '%s\n' "$1" | grep -cE '^kexat-screen/..-baseline-check\.txt$')" -ge 2 ] || echo "a second screen text of the baseline check"
    printf '%s\n' "$1" | grep -q -- '-baseline/targets\.txt$' || echo "targets.txt of the baseline run"
}

fetch_results() {
    printf '%s\n' "$1" | awk -F . 'NR > 1 || NF != 4 { bad = 1 } { for (i = 1; i <= NF; i++) if ($i !~ /^(0|[1-9][0-9]?[0-9]?)$/ || $i > 255) bad = 1 } END { exit bad }' ||
        stop "the address is not a plain IPv4 address, such as 192.168.64.5"
    needs_note
    if [ -e "$results" ] || [ -L "$results" ]; then stop "$results exists already"; fi

    printf 'Short account name of the guest (the guest prints it with: id -un): '
    read -r guest_account || stop "no account name was typed"
    printf '%s\n' "$guest_account" | grep -qxE '[A-Za-z0-9_][A-Za-z0-9_.-]*' || stop "that is not a short account name"
    printf 'Computer name of the guest (the guest prints it with: scutil --get ComputerName): '
    read -r guest_computer || stop "no computer name was typed"
    add_name "account name of the guest" "$guest_account"
    add_name "computer name of the guest" "$guest_computer"
    add_line "$1"
    [ -z "$by_hand" ] || printf 'Add to %s by hand:%s\n' "$names" "$by_hand"

    mkdir "$results" || stop "$results cannot be made"
    echo "Type the password of the guest when ssh asks for it."
    package="$results/F3-S3-output.txt"
    # The guest decides what arrives, so the reading ends at the limit, and cat -v prints the
    # control characters of its messages, but for tab and line end, as plain text. ssh asks for the
    # password on the terminal.
    { ssh "$guest_account@$1" 'cat F3-S3-output.txt' < /dev/null 2>&1 >&3 | cat -v >&2; } 3>&1 |
        head -c 20000001 > "$package" || stop "cannot write $package"
    size="$(wc -c < "$package")"
    [ "$size" -gt 0 ] || stop "the package did not arrive. Keep the guest. To try again, first rename the folder $results"
    [ "$size" -le 20000000 ] || stop "the package holds more than 20 MB, far more than the results. Nothing was unpacked. Keep the guest"
    [ "$(tr -cd '\t\n\040-\176' < "$package" | wc -c)" -eq "$size" ] ||
        stop "the package holds a byte that is no plain text. Nothing was unpacked. Keep the guest"
    faults="$(read_package < "$package" | head -n 20 | cut -c 1-200)"
    [ "$(tail -c 1 "$package" | wc -l)" -eq 1 ] || faults="the last line does not end"
    if [ "$faults" != whole ]; then
        printf '%s\n' "$faults"
        stop "the package holds something else than the results. Nothing was unpacked. Keep the guest"
    fi

    list="$(sed -n 's/^FILE //p' "$package")"
    # shellcheck disable=SC2086 # the names have the fixed form that read_package asks for, with no space
    (
        cd "$results" || exit 1
        for file in $list; do mkdir -p "${file%/*}" || exit 1; done
        awk '/^FILE / { if (name != "") close(name); name = substr($0, 6); next } /^:/ { print substr($0, 2) > name }' F3-S3-output.txt || exit 1
        # What was written must give the package again.
        { awk 'FNR == 1 { print "FILE " FILENAME } { print ":" $0 }' $list && echo END; } | cmp -s - F3-S3-output.txt
    ) || stop "not every file arrived whole. Keep the guest"

    missing="$(missing_files "$list")"
    if [ -n "$missing" ]; then
        printf '%s\n' "$missing" | sed 's/^/missing: /'
        stop "the results in $results are not those of a whole run. Keep the guest until it is clear why"
    fi
    echo "The results are in $results, and every expected file is there."
    echo "Read them and copy them into the report before the guest is deleted."
}

# ---- after ----

# One line for each finding: row, result, text. The results are "clean"; "READ", a list for
# the owner to read or a folder to open; "FOUND"; and "FAILED", a command that did not work or
# a message that the script does not know.
# "verdict" is the exit status for the worst of them.
notes=""
verdict=0
note() { # row, result, text or list
    notes="$notes$(printf '%s\n' "$3" | awk -v head="$1$tab$2$tab" '{ print head $0 }')
" || stop "a finding cannot be noted"
    case "$2" in
        FOUND | FAILED) verdict=1 ;;
        READ) [ "$verdict" -eq 1 ] || verdict=3 ;;
    esac
}

# Notes the lines $4 for row $1 as $2, after the label $3, if there are any.
note_list() {
    [ -z "$4" ] || note "$1" "$2" "$(printf '%s\n' "$4" | awk -v label="$3" '{ print label ": " $0 }')"
}

# Prints the lines of standard input that the text $1 does not hold, or not as often, and words
# for an empty one. The text goes through a pipe, because a listing can be longer than the
# arguments and variables of a command.
not_in() {
    { [ -z "$1" ] || printf '%s\n' "$1"; printf '\001\n'; cat - || echo "cat failed"; } |
        awk 'new { if (!(old[$0]-- > 0)) print ($0 == "" ? "(an empty line)" : $0); next } $0 == "\001" { new = 1; next } { old[$0]++ }'
}

# Runs grep for a list. A failure becomes a line of that list, so that the row is not clean.
pick() {
    grep "$@" || [ $? -eq 1 ] || echo "grep failed"
}

# What find says about a place that is closed to this account, or that went away while it ran.
closed='^find: .*: (Permission denied|Operation not permitted|No such file or directory)$'

# Sorts the lines $2 of listing for row $1: notes each message, and sets "paths" to the others.
sort_lines() {
    messages="$(printf '%s\n' "$2" | pick '^find: ')"
    paths="$(printf '%s\n' "$2" | pick -v -e '^find: ' -e '^$')"
    note_list "$1" READ "not searched, open it in Finder and look" "$(printf '%s\n' "$messages" | pick -E -- "$closed")"
    note_list "$1" FAILED "no known message" "$(printf '%s\n' "$messages" | pick -vE -- "$closed")"
}

# Runs find for row $1 with the arguments after it, and sorts what it prints.
search() {
    row="$1"
    shift
    lines="$(listing "$@")"
    [ $? -le 1 ] || note "$row" FAILED "find ended early"
    sort_lines "$row" "$lines"
}

# Makes the reading $2 again for row $1, or notes that it failed. Sets "old" to what "before"
# saved and "now" to what it shows now.
read_again() {
    old="$(saved "$2")"
    now="$(reading "$2")"
    if [ -n "$old" ] && reading_worked "$2" "$now"; then return 0; fi
    note "$1" FAILED "the reading \"$2\" did not work: $(printf '%s\n' "$now" | tail -n 2 | tr '\n' ' ')"
    return 1
}

# Row $1 is clean only if the reading $2 is what "before" saved. Fails if it did not work.
same_as_before() {
    read_again "$1" "$2" || return 1
    if [ "$old" = "$now" ]; then
        note "$1" clean "$2 is as before"
    else
        note_list "$1" FOUND "$2, before" "$(printf '%s\n' "$old" | not_in "$now")"
        note_list "$1" FOUND "$2, now" "$(printf '%s\n' "$now" | not_in "$old")"
        note "$1" FOUND "$2 is not as before"
    fi
}

# Sets "new" to the lines of the reading $2 that "before" did not save, or notes for row $1
# that it failed.
new_since_before() {
    new=""
    read_again "$1" "$2" || return 1
    # Without the last line of each, which is the exit status.
    old="${old%exit status *}"
    if ! new="$(printf '%s' "${now%exit status *}" | not_in "${old%?}")"; then
        note "$1" FAILED "the comparison of \"$2\" did not work"
        return 1
    fi
    note "$1" clean "the reading \"$2\" worked"
}

after() {
    needs_note
    state_is_whole "$state_before" || stop "the listing in $state_before is not whole"
    case "$HOME/" in
        "$here/"*) stop "the scripts are in $here itself: fetch them into a folder of their own (CLEANUP.md section 2)" ;;
    esac
    [ -f "$here/verify-clean.sh" ] || stop "$here/verify-clean.sh is missing: fetch the scripts again (CLEANUP.md section 2)"
    clone="; of these, only a clone of this repository may stay, checked as step 4.14 says"
    # The exact paths that are left out: the scripts, the files of the note and of "after", UTM
    # with its folders, and the end of find. Whatever else the comparison, or the search for names,
    # prints is on the sheet.
    own="$(printf '%s\n' 'exit status 0' 'exit status 1' "$here" "$here/host.sh" "$here/verify-clean.sh" "$here/check-report.sh" "$state_before" "$settings_before" "$names" "$HOME/Applications" "$utm_app" "$utm_app/Contents")"
    n=1
    suffix=""
    while [ -e "$HOME/state-after$suffix.txt" ] || [ -e "$HOME/answers$suffix.txt" ]; do
        own="$(printf '%s\n' "$own" "$HOME/state-after$suffix.txt" "$HOME/answers$suffix.txt")"
        n=$((n + 1))
        suffix="-$n"
    done
    state_after="$HOME/state-after$suffix.txt"
    sheet="$HOME/answers$suffix.txt"
    own="$(printf '%s\n' "$own" "$state_after")"

    echo "Looking at the Mac. This takes a few minutes."
    state > "$state_after" || stop "cannot write $state_after"

    # Row 4. The content of the clipboard is never shown.
    if clipboard="$(pbpaste 2>&1)"; then
        if [ -z "$clipboard" ]; then note 4 clean "the clipboard holds no text"
        else note 4 FOUND "the clipboard holds text. To empty it: pbcopy < /dev/null"; fi
    else note 4 FAILED "pbpaste failed"; fi

    # Row 5.
    note 5 clean "what the two searches show, and each failure of one, is listed"
    search 5 "$HOME" /Users/Shared -size +1G -print0
    note_list 5 FOUND "larger than 1 GB" "$paths"
    # UTM holds firmware with such names, and belongs to row 16.
    search 5 "$HOME" /Users/Shared -path "$utm_app" -prune -o \( -iname '*.utm' -o -iname '*.dmg' -o -iname '*.img' -o -iname '*.iso' -o -iname '*.raw' -o -iname '*.qcow2' -o -iname '*.vmdk' -o -iname '*.asif' -o -iname '*.sparseimage' -o -iname '*.sparsebundle' \) -print0
    note_list 5 FOUND "guest or disk image" "$paths"

    # Row 6. Status 44 means that there is no such item. The values are never asked for.
    for kind in generic internet; do
        security "find-$kind-password" -s "$keychain_id" > /dev/null 2>&1
        case $? in
            44) note 6 clean "no $kind password of a spike" ;;
            0) note 6 FOUND "a $kind password of a spike. To delete it: security delete-$kind-password -s $keychain_id" ;;
            *) note 6 FAILED "security find-$kind-password failed" ;;
        esac
    done
    if new_since_before 6 keychain-files; then note_list 6 FOUND "new in $HOME/Library/Keychains" "$new"; fi

    # Row 9, and the end check of CLEANUP.md section 5.
    checked="$(/bin/sh "$here/verify-clean.sh" -p invalid.kexat.spike -r '/Library/Application Support/KexatSpike' -a _kxspike -a _kxspike-parse -a _kxspike-courier 2>&1)"
    case $? in
        3) note 9 clean "verify-clean.sh ended with status 3" ;;
        1) note 9 FOUND "verify-clean.sh ended with status 1; its text is below" ;;
        *) note 9 FAILED "verify-clean.sh did not end with status 1 or 3; its text is below" ;;
    esac
    printf '%s\n' "$checked" | grep -q '^REVIEW:'
    [ $? -eq 1 ] || note 9 READ "verify-clean.sh lists accounts that must be explained; its text is below"
    if running="$(ps -axwwo pid,user,command 2>&1)" && printf '%s\n' "$running" | awk -v me="$$" '$1 == me { found = 1 } END { exit !found }'; then
        note 9 clean "the processes are listed below"
    else note 9 FAILED "ps does not list this script"; fi

    # Row 10. UTM is a tool and belongs to row 16.
    if new_since_before 10 apps; then
        # Every message counts, not only a new one: a folder that was closed before the run too
        # was never searched (CLEANUP.md section 2).
        sort_lines 10 "$(printf '%s\n' "$now" | pick '^find: '; printf '%s\n' "$new" | pick -v '^find: ')"
        note_list 10 FOUND "new app" "$(printf '%s\n' "$paths" | pick -vxF -- "$utm_app")"
    fi

    # Rows 11 and 14: the receipts, and the comparison, which names a new receipt, and a new line
    # of the trust settings, as well.
    if new_since_before 11 receipts; then note_list 11 FOUND "new installer receipt" "$new"; fi
    if state_is_whole "$state_after" && added="$(not_in "$(cat "$state_before")" < "$state_after")"; then
        note 11 clean "the comparison ran"
        note 14 clean "the comparison ran"
        sort_lines 14 "$(pick '^find: ' "$state_after"; printf '%s\n' "$added" | pick -v '^find: ' | pick -vxF -- "$own")"
        programs='/(LaunchAgents|LaunchDaemons|PrivilegedHelperTools)(/|$)|/Applications/'
        note_list 11 FOUND "new since the run began" "$(printf '%s\n' "$paths" | pick -E -- "$programs")"
        paths="$(printf '%s\n' "$paths" | pick -vE -- "$programs")"
        places='/(Desktop|Documents|Downloads|\.Trash)/|^/Users/Shared/'
        note_list 14 FOUND "new since the run began$clone" "$(printf '%s\n' "$paths" | pick -E -- "$places")"
        note_list 14 READ "new since the run began" "$(printf '%s\n' "$paths" | pick -vE -- "$places")"
    else
        note 11 FAILED "the listing in $state_after is not whole, or the comparison did not work"
        note 14 FAILED "the listing in $state_after is not whole, or the comparison did not work"
    fi

    # Row 12. What was there before the run counts as well (CLEANUP.md step 4.12).
    if same_as_before 12 identities && ! printf '%s\n' "$now" | grep -qxE ' *0 identities found'; then
        note 12 FOUND "there are signing identities: read security find-identity -p codesigning"
    fi
    same_as_before 12 trust
    same_as_before 12 trust-system
    if same_as_before 12 trust-admin && [ "$ended" = 'exit status 0' ]; then
        note 12 READ "the administrator has trust settings: read security dump-trust-settings -d"
    fi

    # Row 13.
    for name in fingerprints touch-id sleep debugging; do same_as_before 13 "$name"; done

    # Row 14, the names, and the list of known SSH hosts. What lies directly in the folder of the
    # scripts is listed too; of it, only the three scripts are left out.
    search 14 "$HOME" -mindepth 1 -path "$here" -o \( -path "$here/*" -o -iname '*kexat*' \) -print0 -prune
    note_list 14 FOUND "name of the run$clone" "$(printf '%s\n' "$paths" | pick -vxF -- "$own")"
    addresses="$(grep -xE '[0-9]+\.[0-9]+\.[0-9]+\.[0-9]+' "$names")" ||
        note 14 READ "no address of a guest was read from $names: look for it by hand in the list of known SSH hosts"
    for address in $addresses; do
        said="$(ssh-keygen -F "$address" 2>&1)"
        case $?:$said in
            0:*) note 14 FOUND "the guest is in the list of known SSH hosts. To take it out: ssh-keygen -R $address" ;;
            1:) note 14 clean "the address of the guest is not in the list of known SSH hosts" ;;
            *'No such file or directory'*) note 14 clean "there is no list of known SSH hosts" ;;
            *) note 14 FAILED "ssh-keygen -F failed" ;;
        esac
    done

    # Row 15. macOS writes in /private/var for each account and makes a folder in /private/tmp
    # for each login, so new files there are to be read.
    if new_since_before 15 outside-home; then
        # A place that was closed before the run too can stay unread (CLEANUP.md step 4.15).
        note 15 clean "$(printf '%s\n' "$now" | grep -cE -- "$closed") places are closed to this account or went away; each new one is listed"
        sort_lines 15 "$(printf '%s\n' "$now" | pick '^find: ' | pick -vE -- "$closed"; printf '%s\n' "$new" | pick -v '^find: '; printf '%s\n' "$new" | pick -E -- "$closed")"
        places='^/private/(var/|tmp/com\.apple\.launchd\.)'
        note_list 15 FOUND "new outside the home" "$(printf '%s\n' "$paths" | pick -vE -- "$places")"
        note_list 15 READ "new outside the home" "$(printf '%s\n' "$paths" | pick -E -- "$places")"
    fi

    # Row 16: what stays, for the report.
    if [ -e "$utm_app" ]; then
        if version="$(defaults read "$utm_app/Contents/Info" CFBundleShortVersionString 2>&1)" && [ -n "$version" ]; then
            note 16 clean "stays, for the report: UTM $version at $utm_app"
        else note 16 FAILED "the version of $utm_app cannot be read"; fi
    fi
    search 16 "$HOME" /Users/Shared -iname '*.ipsw' -print0
    note_list 16 READ "restore image" "$paths"

    # Row 18.
    if new_since_before 18 crash-reports; then note_list 18 READ "new in $HOME/Library/Logs/DiagnosticReports" "$new"; fi

    write_sheet > "$sheet" || stop "cannot write $sheet: it is not whole"
    cat -v "$sheet"
    echo "Saved: $state_after and $sheet."
    if [ "$verdict" -eq 1 ]; then
        echo "NOT CLEAN: remove or explain each FOUND line by hand, settle each FAILED line, then run this again."
        echo "The parts of the sheet marked \"by eye\" remain as well."
        return 1
    fi
    echo "The parts of the sheet marked \"by eye\" remain: this script answers none of them."
    if [ "$verdict" -eq 3 ]; then
        echo "Nothing was found, but read each READ line of the sheet and open each folder it names."
        return 3
    fi
    echo "Every check that this script makes is clean."
}

# The rows of CLEANUP.md section 3, each with what only a person can check.
rows() {
    cat << 'EOF'
1|Online accounts: logins, listed devices, stored items, keys, chat history; lines on remote SSH hosts|the services list no device, session or key of the run
2|Cloud copies, with versions and deleted items|the websites show no folder of the run, deleted ones included
3|External drive, with its trash|the drive holds no folder of the run
4|Folder shared with a guest; the clipboard|the shared folder is gone, and Show Clipboard in the Edit menu of Finder shows no picture or file
5|The guest, with its clones, snapshots, saved states and disk images|the guest tool lists no guest, and no path of the private note exists
6|Secure Enclave keys and keychain items; a damaged keychain|the app that made keys finds none (does not apply if no spike app ran on the host)
7|Copied key blobs, captured ciphertext|no path of the private note exists
8|Privacy permissions|every list in Privacy & Security equals the private note
9|Running processes, launchd jobs, login items|no process of the run in the list, and Login Items & Extensions equals the private note
10|Every copy of a spike app or command-line program|no program or library is left at a path of the private note
11|Test software of plan 2.2 item 5, with its data|Keychain Access lists no item that the private note does not name
12|Test certificates, signing identities, trust settings|Keychain Access shows no test certificate in the login and System keychains
13|Settings: fingerprints, Touch ID, Watch unlock, sleep, keyboard, Remote Login, debugging|Touch ID & Password, Bluetooth and Sharing equal the private note
14|Other files in the home of the test account, and its Trash|Desktop, Documents, Downloads and the Trash hold nothing of the run, and the shell history no command of it
15|Files of the test account outside its home|each new line belongs to macOS or to another program
16|Tools: guest tool and its restore images, Rust, Go, Xcode|the report names each tool that stays, with its version, and any restore image
17|Paper or photo with a guest password or a recovery key|each one is destroyed or deleted
18|System records: crash reports, system log, network records|no crash report of a spike app, the guest tool or test software is left
19|Content of deleted files: disk blocks, swap, local snapshots, a backup of the Mac|no check is possible; write that
20|GitHub: run logs, artifacts, caches, test packages, attestations|no artifact, cache or test package of the run is left
21|The public report, its raw output and pull request|the last check of all: CLEANUP.md step 4.21
EOF
}

write_sheet() {
    echo "Answer sheet for CLEANUP.md section 5 item 4. Private: it can hold names and paths."
    echo "Answers: yes, nothing there, or no."
    echo
    { printf '%s\001\n' "$notes" && rows; } | awk -F '|' '
        BEGIN { split("clean READ FOUND FAILED", word, " "); for (i in word) rank[word[i]] = i + 0 }
        $0 == "\001" { in_rows = 1; next }
        !in_rows {
            split($0, field, "\t")
            if (rank[field[2]] > worst[field[1]]) worst[field[1]] = rank[field[2]]
            next
        }
        { rows++ }
        END { exit (rows != 21) }
        { printf "%s | %s | commands: %s | by eye: %s | answer:\n", $1, $2, worst[$1] ? word[worst[$1]] : "none", $3 }' || return 1
    echo
    echo "What the commands showed, by row:"
    sorted="$(printf '%s' "$notes" | sort -s -t "$tab" -k 1,1n)" &&
        printf '%s\n' "$sorted" | awk -F "$tab" '{ print "row " $1 ", " $2 ": " substr($0, length($1) + length($2) + 3) }' || return 1
    echo
    echo "verify-clean.sh printed:"
    printf '%s\n' "$checked"
    echo
    echo "Processes now:"
    printf '%s\n' "$running"
}

case "$1" in
    before) before ;;
    results) fetch_results "$2" ;;
    after) after ;;
esac

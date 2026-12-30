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
# 1 stopped, or "after" found something or a command failed; 2 wrong usage;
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
line_end="
"

# What the owner has to do before a second start, once this start has made something that would
# stop it. Every message ends with it.
again=""
stop() {
    printf 'STOP: %s\n' "$*${again:+. $again}" >&2
    exit 1
}

usage() {
    echo "usage: host.sh before | results <address> | after" >&2
    exit 2
}

# Searches the text $1 with grep and the arguments after it, and sets "picked" to what grep
# prints. Fails if no line fits. If grep itself fails the script ends, as it does for every text
# tool below: what a tool left out looks like something that is not there.
pick() {
    searched="$1"
    shift
    picked="$(printf '%s\n' "$searched" | grep "$@")" && return 0
    [ $? -eq 1 ] || stop "a search failed"
    return 1
}

# ---- What "before" saves and "after" compares ----

# Runs find with the arguments given, which end with -print0 for -print. Prints each path as one
# line, with "?" for a line break in it, and then each line of its messages after "find: ". So no
# part of a path that find lists passes as a path of its own or as a message, and a path with a
# line break equals none that this script knows. A message about a name with a line break is
# split, and each part stays behind "find: ". Ends with the exit status of find, or with 99 if a
# text tool failed.
listing() {
    {
        said="$({ { find "$@"; echo "exit status $?" >&2; } | tr '\n\000' '?\n' >&3 || echo "exit status 99"; } 2>&1)"
    } 3>&1
    printf '%s\n' "$said" | sed -e '$d' -e 's/^find: //' -e 's/^/find: /' || return 99
    return "${said##*exit status }"
}

# Sets "state" to the files, receipts and trust settings of the Mac, as the command of CLEANUP.md
# section 2 lists them, and the exit status of find. The receipts and the trust settings have a
# label.
read_state() {
    files="$(listing "$HOME" /Applications /Library /Users/Shared -maxdepth 3 -print0)"
    ended=$?
    [ "$ended" -ne 99 ] || stop "the files of the Mac cannot be listed"
    others="$({
        pkgutil --pkgs
        security dump-trust-settings
        security dump-trust-settings -d
        security dump-trust-settings -s
    } 2>&1 | sed 's/^/receipt or trust setting: /')" || stop "the receipts and trust settings cannot be listed"
    state="$(printf '%s\n' "$files" "exit status $ended" "$others" | sort)" || stop "the state of the Mac cannot be sorted"
}

# Fails unless the state $1 holds each folder it starts from, one end of find that is no crash,
# and a receipt of macOS.
state_is_whole() {
    for start in "$HOME" /Applications /Library /Users/Shared; do
        pick "$1" -qxF -- "$start" || return 1
    done
    pick "$1" '^exit status '
    case "$picked" in
        'exit status 0' | 'exit status 1') pick "$1" -q '^receipt or trust setting: com\.apple\.' ;;
        *) return 1 ;;
    esac
}

readings='fingerprints touch-id sleep debugging keychain-files identities trust trust-admin trust-system receipts apps crash-reports outside-home'

# Prints what the reading $1 shows now, with every error, and then its exit status. Fails if a
# text tool failed.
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
    ended=$?
    echo "exit status $ended"
    [ "$ended" -ne 99 ]
}

# Fails if the text $2 of the reading $1 shows that its command did not work. A trust
# listing ends with status 1 when there is nothing to list, and says so. So does find after
# a folder it may not read; sort_lines judges what it said. Only the last line is the exit
# status. Sets "ended" to it, and "shown" to the line before it and it. Limit: an empty text
# fails only for the kinds named first, and a text with exit status 0 is not judged by its
# wording here.
reading_worked() {
    ended="${2##*$line_end}"
    shown="${2%exit status *}"
    shown="${shown%$line_end}"
    shown="${shown##*$line_end} $ended"
    case "$1:$2" in
        fingerprints:exit* | touch-id:exit* | debugging:exit* | identities:exit* | trust*:exit*) return 1 ;;
        trust*:*'No Trust Settings were found'* | apps:* | outside-home:*) [ "$ended" = 'exit status 0' ] || [ "$ended" = 'exit status 1' ] ;;
        *) [ "$ended" = 'exit status 0' ] ;;
    esac
}

# ---- Names ----

plain_name() {
    rest="$(printf '%s' "$1" | tr -d '\40-\176')" || stop "a name cannot be checked"
    [ -z "$rest" ]
}

# Adds the name $1 to the names file, once.
add_line() {
    if [ -s "$names" ]; then
        text="$(cat "$names")" || stop "cannot read $names"
        if pick "$text" -qxF -- "$1"; then return 0; fi
        # The owner adds names by hand, and the last line may have no line end.
        last="$(tail -c 1 "$names")" || stop "cannot read $names"
        [ -z "$last" ] || echo >> "$names" || stop "cannot write $names"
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
case " $groups " in *" admin "*) stop "$account is an administrator: log in as the separate test account, a Standard account" ;; esac

# "results" and "after" need the note that "before" wrote in this account. Sets "noted" to the
# names in it.
needs_note() {
    for file in "$state_before" "$settings_before" "$names"; do
        [ -s "$file" ] || stop "$file is missing or empty: \"host.sh before\" did not finish in this account. Once the run has begun it is too late to start it: stop and raise it (CLEANUP.md rule 8)"
    done
    noted="$(cat "$names")" || stop "cannot read $names"
    [ "${noted%%$line_end*}" = "$account" ] || stop "the note in $names does not start with the name of this account, $account. Put that name back on the first line, or log in to the account in which \"host.sh before\" ran"
}

before() {
    for file in "$state_before" "$settings_before" "$names" "$HOME/state-after.txt" "$HOME/answers.txt" "$results" "$utm_dmg" "$utm_app" /Applications/UTM.app; do
        if [ -e "$file" ] || [ -L "$file" ]; then stop "$file exists already, from an earlier run or start. Nothing was changed. CLEANUP.md section 2 says how to go on"; fi
    done
    again="To start again, first delete by hand what this start made, as far as it is there: $state_before, $settings_before, $names, $utm_dmg and $utm_app. An empty folder Applications may stay. If a disk image of UTM is still open, close it before that: hdiutil info shows its place under /Volumes, and hdiutil detach with that place in quotes closes it"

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
        stop "the list of accounts does not hold $account, or cannot be read"
    for other in $others; do
        add_name "name of another account" "$other"
        full_name="$(dscl . -read "/Users/$other" RealName)" &&
            full_name="$(printf '%s\n' "$full_name" | awk '{ sub(/^RealName:/, ""); sub(/^ +/, "") } NF { print; exit }')" ||
            stop "the full name of the account $other cannot be read"
        [ -z "$full_name" ] || add_name "full name of another account" "$full_name"
    done

    for name in $readings; do
        text="$(reading "$name")" || stop "the reading \"$name\" cannot be made into a text"
        reading_worked "$name" "$text" || stop "the reading \"$name\" failed: $shown"
        printf '== %s\n%s\n' "$name" "$text" >> "$settings_before" || stop "cannot write $settings_before"
    done
    read_state
    printf '%s\n' "$state" > "$state_before" || stop "cannot write $state_before"
    state_is_whole "$state" || stop "the listing in $state_before is not whole"

    echo "Fetching UTM."
    curl --proto '=https' --proto-redir '=https' -fL -o "$utm_dmg" "$utm_url" || stop "the download of UTM failed"
    sum="$(shasum -a 256 < "$utm_dmg")" || stop "the SHA-256 of $utm_dmg cannot be made"
    sum="${sum%% *}"
    [ "$sum" = "$utm_sha256" ] || stop "the SHA-256 of $utm_dmg is not the expected one but \"$sum\". Do not open this file"
    mounted="$(hdiutil attach -nobrowse -readonly "$utm_dmg" < /dev/null)" || stop "$utm_dmg cannot be opened"
    volume="$(printf '%s\n' "$mounted" | awk -F "$tab" '$NF ~ /^\/Volumes\// { print $NF }')" || stop "the place of the disk image cannot be read"
    [ -d "$volume/UTM.app" ] || stop "$utm_dmg holds no UTM.app where it should be: \"$volume\""
    [ -d "$HOME/Applications" ] || mkdir "$HOME/Applications" || stop "$HOME/Applications cannot be made"
    ditto "$volume/UTM.app" "$utm_app" || stop "UTM cannot be copied"
    hdiutil detach "$volume" > /dev/null || stop "the disk image at $volume cannot be closed"
    codesign --verify --deep --strict --verbose=2 "$utm_app" || stop "the signature of $utm_app is not valid. Do not start it"
    assessed="$(spctl --assess --type execute --verbose=2 "$utm_app" 2>&1)" || stop "macOS does not accept $utm_app: $assessed. Do not start it"
    printf '%s\n' "$assessed"
    echo "UTM.dmg SHA-256: $sum"

    password="throwaway-$(openssl rand -hex 6)"
    pick "$password" -qE '^throwaway-[0-9a-f]{12}$' || stop "no password could be made"
    cat << EOF || stop "the list of what to record by hand cannot be shown"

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
    printf '    %s\n\n' "$password" || stop "the password cannot be shown"
}

# ---- results ----

# Reads the package that guest.sh makes: "FILE <name>", the lines of that file, each behind a
# ":", and "END" as the last line. Prints "whole", or the start of each of the first 20 faults.
# Only the files of step 13 of the F3/S3 README may be in it, each once and none empty.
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
        function fault(text) { if (++faults <= 20) print substr(text, 1, 200) }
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
            if (!ended || !files) fault("the last line is not END, or no file is in it")
            if (!faults) print "whole"
        }'
}

# Adds $1 to "missing" if no name in "list" fits the pattern $2.
must_hold() {
    pick "$list" -qE -- "$2" || missing="${missing}missing: $1$line_end"
}

fetch_results() {
    printf '%s\n' "$1" | awk -F . 'NR > 1 || NF != 4 { bad = 1 } { for (i = 1; i <= NF; i++) if ($i !~ /^(0|[1-9][0-9]?[0-9]?)$/ || $i > 255) bad = 1 } END { exit bad }' ||
        stop "the address is not a plain IPv4 address, such as 192.168.64.5, or cannot be checked"
    needs_note
    if [ -e "$results" ] || [ -L "$results" ]; then stop "$results exists already. To fetch the results again, first rename that folder"; fi

    printf 'Short account name of the guest (the guest prints it with: id -un): '
    read -r guest_account || stop "no account name was typed"
    pick "$guest_account" -qxE '[A-Za-z0-9_][A-Za-z0-9_.-]*' || stop "that is not a short account name"
    printf 'Computer name of the guest (the guest prints it with: scutil --get ComputerName): '
    read -r guest_computer || stop "no computer name was typed"
    add_name "account name of the guest" "$guest_account"
    add_name "computer name of the guest" "$guest_computer"
    add_line "$1"
    [ -z "$by_hand" ] || printf 'Add to %s by hand:%s\n' "$names" "$by_hand"

    mkdir "$results" || stop "$results cannot be made"
    again="To fetch the results again, first rename the folder $results"
    echo "Type the password of the guest when ssh asks for it."
    package="$results/F3-S3-output.txt"
    # The guest decides what arrives, so the reading ends at the limit, and cat -v prints the
    # control characters of its messages, but for tab and line end, as plain text. If cat fails,
    # the package gets a line that is a fault. ssh asks for the password on the terminal.
    { ssh "$guest_account@$1" 'cat F3-S3-output.txt' < /dev/null 2>&1 >&3 | cat -v >&2 || echo "cat failed"; } 3>&1 |
        head -c 20000001 > "$package" || stop "cannot write $package"
    size="$(wc -c < "$package")" || stop "cannot read $package"
    [ "$size" -gt 0 ] || stop "the package did not arrive. Keep the guest"
    [ "$size" -le 20000000 ] || stop "the package holds more than 20 MB, far more than the results. Nothing was unpacked. Keep the guest"
    plain="$({ { tr -cd '\t\n\040-\176' < "$package" || echo failed >&3; } | wc -c; } 3>&1)" || stop "cannot read $package"
    [ "$plain" -eq "$size" ] || stop "the package holds a byte that is no plain text, or was not read whole. Nothing was unpacked. Keep the guest"
    faults="$(read_package < "$package")" || stop "cannot read $package"
    last="$(tail -c 1 "$package")" || stop "cannot read $package"
    [ -z "$last" ] || faults="the last line does not end"
    if [ "$faults" != whole ]; then
        printf '%s\n' "$faults"
        stop "the package holds something else than the results. Nothing was unpacked. Keep the guest"
    fi

    list="$(sed -n 's/^FILE //p' "$package")" || stop "cannot read $package"
    # shellcheck disable=SC2086 # the names have the fixed form that read_package asks for, with no space
    (
        cd "$results" || exit 1
        for file in $list; do mkdir -p "${file%/*}" || exit 1; done
        awk '/^FILE / { if (name != "") close(name); name = substr($0, 6); next } /^:/ { print substr($0, 2) > name }' F3-S3-output.txt || exit 1
        # What was written must give the package again.
        { awk 'FNR == 1 { print "FILE " FILENAME } { print ":" $0 }' $list && echo END; } | cmp -s - F3-S3-output.txt
    ) || stop "not every file arrived whole. Keep the guest"

    missing=""
    must_hold "the screen text of the setup" '^kexat-screen/..-baseline-setup\.txt$'
    # 0.1 needs no override run (PRD PD-174 (b)). A package with any file of one must hold them all.
    modes="baseline fda"
    if pick "$list" -qE -- '-override[-/]'; then modes="$modes override"; fi
    for mode in $modes; do
        for kind in probe check; do must_hold "the screen text of the $mode $kind" "^kexat-screen/..-$mode-$kind\.txt\$"; done
        for file in environment checks summary; do must_hold "$file.txt of the $mode run" "-$mode/$file\.txt\$"; done
    done
    # One after the setup and one after the baseline run.
    pick "$list" -cE '^kexat-screen/..-baseline-check\.txt$'
    [ "$picked" -ge 2 ] || missing="${missing}missing: a second screen text of the baseline check$line_end"
    must_hold "targets.txt of the baseline run" '-baseline/targets\.txt$'
    if [ -n "$missing" ]; then
        printf '%s' "$missing"
        stop "the results in $results are not those of a whole run. Keep the guest until it is clear why: after a FAIL, CHANGED or a setup that did not finish it is expected, as step 13 of F3-S3/README.md says"
    fi
    echo "The results are in $results, and every expected file is there."
    [ "$modes" != "baseline fda" ] || echo "No override run is in them, which 0.1 does not need, by PRD PD-174."
    echo "Read them and copy them into the report before the guest is deleted."
}

# ---- after ----

# One line for each finding, as it stands on the sheet: row, result, text. The results are
# "clean"; "READ", a list for the owner to read or a folder to open; "FOUND"; and "FAILED", a
# command that did not work or a message that the script does not know.
# "verdict" is the exit status for the worst of them.
notes=""
verdict=0
note() { # row, result, text or list, what stands before each line of it
    notes="$notes$(printf '%s\n' "$3" | awk -v head="row $1, $2: ${4-}" '{ print head $0 }')
" || stop "a finding cannot be noted"
    case "$2" in
        FOUND | FAILED) verdict=1 ;;
        READ) [ "$verdict" -eq 1 ] || verdict=3 ;;
    esac
}

# Notes for row $1 as $2, each after the label $3, the lines of the text $4 that grep finds with
# the arguments after it.
note_list() {
    row="$1" result="$2" label="$3"
    shift 3
    pick "$@"
    [ -z "$picked" ] || note "$row" "$result" "$picked" "$label: "
}

# Sets "new" to the lines of the text $2 that the text $1 does not hold, or not as often, and
# words for an empty one. Each text is empty or ends with a line end. They go through a pipe,
# because a listing can be longer than the arguments and variables of a command.
compare() {
    new="$(printf '%s\001\n%s' "$1" "$2" |
        awk 'new { if (!(old[$0]-- > 0)) print ($0 == "" ? "(an empty line)" : $0); next } $0 == "\001" { new = 1; next } { old[$0]++ } END { exit !new }')" ||
        stop "two listings cannot be compared"
}

# What find says about a place that is closed to this account, or that went away while it ran.
closed='^find: .*: (Permission denied|Operation not permitted|No such file or directory)$'

# Notes for row $1 each message of find in the text $2, and sets "paths" to the paths in $3.
sort_lines() {
    note_list "$1" READ "not searched, open it in Finder and look" "$2" -E -- "$closed"
    pick "$2" '^find: '
    note_list "$1" FAILED "no known message" "$picked" -vE -- "$closed"
    pick "$3" -v -e '^find: ' -e '^$'
    paths="$picked"
}

# Runs find for row $1 with the arguments after it, and sorts what it prints.
search() {
    row="$1"
    shift
    lines="$(listing "$@")"
    status=$?
    [ "$status" -ne 99 ] || stop "what find printed cannot be read"
    [ "$status" -le 1 ] || note "$row" FAILED "find ended early"
    sort_lines "$row" "$lines" "$lines"
}

# Makes the reading $2 again for row $1, or notes that it failed. Sets "old" to what "before"
# saved and "now" to what it shows now.
read_again() {
    old="$(awk -v start="== $2" '/^== / { on = $0 == start; next } on' "$settings_before")" || stop "cannot read $settings_before"
    now="$(reading "$2")" || stop "the reading \"$2\" cannot be made into a text"
    if reading_worked "$2" "$now" && [ -n "$old" ]; then return 0; fi
    note "$1" FAILED "the reading \"$2\" did not work, or $settings_before does not hold it: $shown"
    return 1
}

# Row $1 is clean only if the reading $2 is what "before" saved. Fails if it did not work.
same_as_before() {
    read_again "$1" "$2" || return 1
    if [ "$old" = "$now" ]; then note "$1" clean "$2 is as before"; return 0; fi
    compare "$now$line_end" "$old$line_end"
    note_list "$1" FOUND "$2, before" "$new" .
    compare "$old$line_end" "$now$line_end"
    note_list "$1" FOUND "$2, now" "$new" .
    note "$1" FOUND "$2 is not as before"
}

# Sets "new" to the lines of the reading $2 that "before" did not save, or notes for row $1
# that it failed.
new_since_before() {
    read_again "$1" "$2" || return 1
    # Without the last line of each, which is the exit status.
    compare "${old%exit status *}" "${now%exit status *}"
    note "$1" clean "the reading \"$2\" worked"
}

after() {
    needs_note
    saved_state="$(cat "$state_before")" || stop "cannot read $state_before"
    state_is_whole "$saved_state" || stop "the listing in $state_before is not whole, so nothing can be compared with it: stop and raise it (CLEANUP.md rule 8)"
    case "$HOME/" in "$here/"*) stop "the scripts are in $here itself: fetch them into a folder of their own (CLEANUP.md section 2)" ;; esac
    [ -f "$here/verify-clean.sh" ] || stop "$here/verify-clean.sh is missing: fetch the scripts again (CLEANUP.md section 2)"
    clone="only a clone of this repository may stay, checked as step 4.14 says"
    # The exact paths that are left out: the scripts, the files of the note and of "after", UTM
    # with its folders, and the end of find. Whatever else the comparison, or the search for names,
    # prints is on the sheet.
    own="$(printf '%s\n' 'exit status 0' 'exit status 1' "$here" "$here/host.sh" "$here/verify-clean.sh" "$here/check-report.sh" "$state_before" "$settings_before" "$names" "$HOME/Applications" "$utm_app" "$utm_app/Contents")"
    n=1 suffix=""
    while [ -e "$HOME/state-after$suffix.txt" ] || [ -e "$HOME/answers$suffix.txt" ]; do
        own="$(printf '%s\n' "$own" "$HOME/state-after$suffix.txt" "$HOME/answers$suffix.txt")"
        n=$((n + 1))
        suffix="-$n"
    done
    state_after="$HOME/state-after$suffix.txt"
    sheet="$HOME/answers$suffix.txt"
    own="$(printf '%s\n' "$own" "$state_after")"

    echo "Looking at the Mac. This takes a few minutes."
    read_state
    printf '%s\n' "$state" > "$state_after" || stop "cannot write $state_after"

    # Row 4. The content of the clipboard is never shown.
    if clipboard="$(pbpaste 2>&1)"; then
        if [ -z "$clipboard" ]; then note 4 clean "the clipboard holds no text"
        else note 4 FOUND "the clipboard holds text. To empty it: pbcopy < /dev/null"; fi
    else note 4 FAILED "pbpaste failed"; fi

    # Row 5.
    note 5 clean "what the two searches show, and each failure of one, is listed"
    search 5 "$HOME" /Users/Shared -size +1G -print0
    note_list 5 FOUND "larger than 1 GB" "$paths" .
    # UTM holds firmware with such names, and belongs to row 16.
    search 5 "$HOME" /Users/Shared -path "$utm_app" -prune -o \( -iname '*.utm' -o -iname '*.dmg' -o -iname '*.img' -o -iname '*.iso' -o -iname '*.raw' -o -iname '*.qcow2' -o -iname '*.vmdk' -o -iname '*.asif' -o -iname '*.sparseimage' -o -iname '*.sparsebundle' \) -print0
    note_list 5 FOUND "guest or disk image" "$paths" .

    # Row 6. Status 44 means that there is no such item. The values are never asked for.
    for kind in generic internet; do
        security "find-$kind-password" -s "$keychain_id" > /dev/null 2>&1
        case $? in
            44) note 6 clean "no $kind password of a spike" ;;
            0) note 6 FOUND "a $kind password of a spike. To delete it: security delete-$kind-password -s $keychain_id" ;;
            *) note 6 FAILED "security find-$kind-password failed" ;;
        esac
    done
    if new_since_before 6 keychain-files; then note_list 6 FOUND "new in $HOME/Library/Keychains" "$new" .; fi

    # Row 9, and the end check of CLEANUP.md section 5.
    checked="$(/bin/sh "$here/verify-clean.sh" -p invalid.kexat.spike -r '/Library/Application Support/KexatSpike' -a _kxspike -a _kxspike-parse -a _kxspike-courier 2>&1)"
    case $? in
        3) note 9 clean "verify-clean.sh ended with status 3" ;;
        1) note 9 FOUND "verify-clean.sh ended with status 1; its text is below" ;;
        *) note 9 FAILED "verify-clean.sh did not end with status 1 or 3; its text is below" ;;
    esac
    if pick "$checked" -q '^REVIEW:'; then note 9 READ "verify-clean.sh lists accounts that must be explained; its text is below"; fi
    if running="$(ps -axwwo pid,user,command 2>&1)" && pick "$running" -qE "^ *$$ "; then
        note 9 clean "the processes are listed below"
    else note 9 FAILED "ps does not list this script"; fi

    # Row 10. UTM is a tool and belongs to row 16.
    if new_since_before 10 apps; then
        # Every message counts, not only a new one: a folder that was closed before the run too
        # was never searched (CLEANUP.md section 2).
        sort_lines 10 "$now" "$new"
        note_list 10 FOUND "new app" "$paths" -vxF -- "$utm_app"
    fi

    # Rows 11 and 14: the receipts, and the comparison, which names a new receipt, and a new line
    # of the trust settings, as well.
    if new_since_before 11 receipts; then note_list 11 FOUND "new installer receipt" "$new" .; fi
    if state_is_whole "$state"; then
        compare "$saved_state$line_end" "$state$line_end"
        note 11 clean "the comparison ran"
        note 14 clean "the comparison ran"
        pick "$new" -vxF -- "$own"
        sort_lines 14 "$state" "$picked"
        programs='/(LaunchAgents|LaunchDaemons|PrivilegedHelperTools)(/|$)|/Applications/'
        note_list 11 FOUND "new since the run began" "$paths" -E -- "$programs"
        pick "$paths" -vE -- "$programs"
        paths="$picked"
        places='/(Desktop|Documents|Downloads|\.Trash)/|^/Users/Shared/'
        note_list 14 FOUND "new since the run began; of what the run made, $clone" "$paths" -E -- "$places"
        note_list 14 READ "new since the run began" "$paths" -vE -- "$places"
    else
        for n in 11 14; do note "$n" FAILED "the listing in $state_after is not whole"; done
    fi

    # Row 12. What was there before the run counts as well (CLEANUP.md step 4.12).
    if same_as_before 12 identities && ! pick "$now" -qxE ' *0 identities found'; then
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
    note_list 14 FOUND "name of the run; of these, $clone" "$paths" -vxF -- "$own"
    pick "$noted" -xE '[0-9]+\.[0-9]+\.[0-9]+\.[0-9]+' ||
        note 14 READ "no address of a guest was read from $names: look for it by hand in the list of known SSH hosts"
    for address in $picked; do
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
        pick "$now" -cE -- "$closed"
        note 15 clean "$picked places are closed to this account or went away; each new one is listed"
        pick "$now" -vE -- "$closed"
        others="$picked"
        pick "$new" -E -- "$closed"
        sort_lines 15 "$others$line_end$picked" "$new"
        places='^/private/(var/|tmp/com\.apple\.launchd\.)'
        note_list 15 FOUND "new outside the home" "$paths" -vE -- "$places"
        note_list 15 READ "new outside the home" "$paths" -E -- "$places"
    fi

    # Row 16: what stays, for the report.
    if [ -e "$utm_app" ]; then
        if version="$(defaults read "$utm_app/Contents/Info" CFBundleShortVersionString 2>&1)" && [ -n "$version" ]; then
            note 16 clean "stays, for the report: UTM $version at $utm_app"
        else note 16 FAILED "the version of $utm_app cannot be read"; fi
    fi
    search 16 "$HOME" /Users/Shared -iname '*.ipsw' -print0
    note_list 16 READ "restore image" "$paths" .

    # Row 18.
    if new_since_before 18 crash-reports; then note_list 18 READ "new in $HOME/Library/Logs/DiagnosticReports" "$new" .; fi

    make_sheet
    shown="$(printf '%s\n' "$text" | cat -v)" || stop "the answer sheet cannot be shown"
    printf '%s\n' "$shown" || stop "the answer sheet cannot be shown"
    printf '%s\n' "$text" > "$sheet" || stop "cannot write $sheet: it is not whole"
    echo "Saved: $state_after and $sheet."
    if [ "$verdict" -eq 1 ]; then
        echo "NOT CLEAN: for each FOUND line follow the step of its row in CLEANUP.md section 4, or section 5 item 3 if that one names it. Write on the newest sheet why it stays only if the Remove and the Check of its step both allow that, and raise every other FOUND line that comes again by CLEANUP.md rule 8. Settle each FAILED line, and raise it by CLEANUP.md rule 8 if it comes again. After a removal or a settled line run this again. A line that has its reason comes again, and needs no further run."
        echo "The READ lines and the parts of the sheet marked \"by eye\" remain as well."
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

# Sets "text" to the answer sheet.
make_sheet() {
    lines="$(rows)" || stop "the table of the answer sheet cannot be made"
    table="$(printf '%s\001\n%s\n' "$notes" "$lines" | awk -F '|' '
        BEGIN { split("clean READ FOUND FAILED", word, " "); for (i in word) rank[word[i]] = i + 0 }
        $0 == "\001" { in_rows = NR; next }
        !in_rows {
            split($0, field, /[ ,:]+/)
            if (rank[field[3]] > worst[field[2]]) worst[field[2]] = rank[field[3]]
            next
        }
        END { exit (NR != in_rows + 21) }
        { printf "%s | %s | commands: %s | by eye: %s | answer:\n", $1, $2, worst[$1] ? word[worst[$1]] : "none", $3 }')" ||
        stop "the table of the answer sheet cannot be made"
    findings="$(printf '%s' "$notes" | sort -s -k 2,2n)" || stop "the findings cannot be sorted"
    text="$(printf '%s\n' "Answer sheet for CLEANUP.md section 5 item 4. Private: it can hold names and paths." "Answers: yes, nothing there, or no." "" "$table" "" "What the commands showed, by row:" "$findings" "" "verify-clean.sh printed:" "$checked" "" "Processes now:" "$running")"
}

case "$1" in
    before) before ;;
    results) fetch_results "$2" ;;
    after) after ;;
esac

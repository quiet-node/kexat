#!/bin/bash
# The guest side of the three runs of F3/S3 (README.md, "Steps"), started by the owner in
# the Terminal window of the guest, in this folder, as the guest's own account.
#
# Usage: /bin/bash ./guest.sh baseline    setup, check, probe, check
#        /bin/bash ./guest.sh fda         probe, check, and the package for the host
#        /bin/bash ./guest.sh override    the same, for 0.2 only (PRD PD-174)
#        /bin/bash ./guest.sh package     only the package, again, after runs by hand
#
# The privacy switches between the runs are the owner's (README.md). The setup and the
# checks ask for the administrator password of the guest; before each probe that right is
# given up again. The scripts it starts are unchanged, and so are the verdicts they print:
# this one saves the text, keeps the order and stops when a result ends the use of the
# guest. It deletes nothing and overwrites nothing.
#
# Exit status: 0 the step is done, 1 stopped or the guest is finished, 2 wrong usage.

set -uC
umask 077
folder="$(dirname "$0")" && cd "$folder" || { echo "REFUSED: the folder of this script cannot be opened" >&2; exit 1; }
. ./common.sh || exit 1

case "$#:${1:-}" in
    1:baseline | 1:fda | 1:override | 1:package) mode="$1" ;;
    *)
        echo "usage: guest.sh baseline | fda | override | package" >&2
        exit 2
        ;;
esac

require_guest
[ "$(id -u)" -ge 501 ] || die "run this as the guest's own account"
[ -z "${SSH_CONNECTION:-}" ] || die "not over SSH: use the Terminal window of the guest"
[ "${TERM_PROGRAM:-}" = Apple_Terminal ] || die "not in Terminal"

screen="$HOME/kexat-screen"
output=kexat-spike-F3-S3
package="$HOME/F3-S3-output.txt"
[ -d "$screen" ] && [ ! -L "$screen" ] || die "$screen is missing: README.md step 2 makes it"
if [ -e "$package" ] || [ -L "$package" ]; then die "$package exists, so guest.sh starts nothing. Before the override run, or to make the package again, first rename this one (README.md, steps 11 and 13)"; fi

# The screen texts are the record of what was done: NN-<mode>-<setup, check or probe>.txt.
count=0
last=""
last_mode=""
for file in "$screen"/*; do
    [ -e "$file" ] || [ -L "$file" ] || continue
    count=$((count + 1))
    last="${file##*/}"
    [[ "$last" =~ ^$(printf '%02d' "$count")-(baseline|fda|override)-(setup|check|probe)\.txt$ ]] && [ -f "$file" ] && [ ! -L "$file" ] ||
        die "$file is not the file number $count of this script. Name a text that you saved by hand as README.md says above the steps, and move any other file out of this folder. If a text of guest.sh is missing, keep this guest and raise it by CLEANUP.md rule 8"
    last_mode="${BASH_REMATCH[1]}"
done

# Whether the file $2 holds a line of the pattern $1. A search that failed is no answer.
holds() {
    grep -qE -- "$1" "$2"
    case $? in
        0) return 0 ;;
        1) return 1 ;;
        *) die "cannot search $2" ;;
    esac
}

# Whether one screen file of the kind $1, a pattern, holds a line of the pattern $2.
seen() {
    local file
    for file in "$screen"/*-$1.txt; do
        if [ -e "$file" ] && holds "$2" "$file"; then return 0; fi
    done
    return 1
}

whole='^CLAUSE extra-change +(PASS|FAIL|INCONCLUSIVE) '
# The verdict of a clause, or the record of one check, which a probe that is broken off leaves in place of a verdict.
failed=$'^(CLAUSE [a-z-]+ +FAIL |[a-z-]+\tFAIL\t)'

# The last line of a screen file, before the exit status of its command.
ended="STEP ENDED with status"

# Runs the command after $1 and saves its text in the next screen file, of the kind $1, with the
# exit status behind it. Sets "file" to that file and "status" to the exit status.
step() {
    local kind="$1"
    shift
    count=$((count + 1))
    [ "$count" -le 99 ] || die "$screen holds 99 texts, and there is no number for a further one: run guest.sh package, then use a new guest"
    file="$screen/$(printf '%02d' "$count")-$mode-$kind.txt"
    : > "$file" || die "cannot make $file"
    "$@" 2>&1 | tee -a "$file"
    local both=("${PIPESTATUS[@]}")
    status="${both[0]}"
    [ "${both[1]}" -eq 0 ] && echo "$ended $status" >> "$file" || die "the text of the $kind could not be saved in $file"
}

# Whether the screen file $1 is that of a step that ended with status 0, and holds a line of the
# pattern $2. A later call has only these files. A step that was broken off, or whose text could
# not be saved, has not the last line, whatever else its file holds.
went_well() {
    local end
    [ -f "$1" ] || return 1
    end="$(tail -n 1 "$1")" || die "cannot read $1"
    [ "$end" = "$ended 0" ] && holds "$2" "$1"
}

# Writes the package of README.md step 13, with the plain files of that step that are not
# empty: a step that was broken off can leave an empty one, and host.sh takes that for a loss.
pack() {
    local list=() file
    cd "$HOME" || die "cannot open $HOME"
    for file in kexat-screen/*.txt "$output"/*/environment.txt "$output"/*/checks.txt "$output"/*/summary.txt "$output"/*-baseline/targets.txt; do
        if [ -s "$file" ] && [ -f "$file" ] && [ ! -L "$file" ]; then list+=("$file")
        elif [ -e "$file" ] || [ -L "$file" ]; then echo "LEFT OUT, empty or no plain file: $file"; fi
    done
    [ "${#list[@]}" -gt 0 ] || die "there is nothing to pack: no step has left a text. Start with guest.sh baseline, or use a new guest if a run was started in this one"
    # One text: "FILE <name>", the lines of that file, each behind a ":", and "END" as the last
    # line. A byte that is no plain text, such as an arrow key in the typed sentence, becomes a
    # "?", because host.sh takes only plain text. The files themselves stay as they are.
    LC_ALL=C awk 'FNR == 1 { print "FILE " FILENAME } { gsub(/[^\t -~]/, "?"); print ":" $0 } END { print "END" }' "${list[@]}" > "$package" ||
        die "the package $package is not whole: rename it, then run guest.sh package"
    echo "PACKAGE: $package, ${#list[@]} files. Fetch it from the host with host.sh results."
}

finished() {
    echo "GUEST FINISHED: $1. guest.sh starts no further run in this guest."
    pack
    echo "Next: README.md step 13, then what its table says for this result."
    exit 1
}

check_installation() {
    step check sudo /bin/bash ./admin-verify.sh
    if holds '^CHANGED: ' "$file"; then finished "the check printed CHANGED"; fi
    if went_well "$file" '^INTACT: '; then return; fi
    local why="the check did not print INTACT"
    if holds '^INTACT: ' "$file"; then why="the check printed INTACT, but ended with status $status"; fi
    if seen '*-probe' "$failed"; then finished "a run printed a FAIL, and after it $why"; fi
    die "$why. Run guest.sh $mode again"
}

# Runs by hand add results after the first package (README.md, step 13).
if [ "$mode" = package ]; then
    pack
    exit 0
fi

# A step that was broken off after such a result has left no package yet.
if seen '*-check' '^CHANGED: ' || seen '*-probe' "$failed"; then finished "an earlier step printed CHANGED or a FAIL"; fi
case "$mode:$last_mode" in
    baseline: | baseline:baseline | fda:fda | override:override) ;;
    fda:baseline | override:fda)
        # The next run would end the repeats of this one, and without its proof the row stays open.
        # The newest run counts, not an earlier one.
        newest=""
        for file in "$screen"/*-"$last_mode"-probe.txt; do newest="$file"; done
        went_well "$newest" "$whole" || die "the $last_mode run is not complete: run guest.sh $last_mode again"
        holds "^GRANT for mode $last_mode: proven" "$newest" || die "the grant of the $last_mode run is unproven: run guest.sh $last_mode again"
        ;;
    *) die "$mode is not the next run: the last one was ${last_mode:-none}. The order is baseline, fda, override. Only the last run can be repeated here, and an earlier one needs a new guest" ;;
esac

if [ "$count" -eq 0 ]; then
    step setup sudo /bin/bash ./admin-setup.sh
fi
went_well "$screen/01-baseline-setup.txt" '^SETUP DONE: ' || finished "the setup did not finish"

# The probe needs an INTACT that no run has used: the last step must be a check that printed it.
case "$last" in
    *-check.txt) went_well "$screen/$last" '^INTACT: ' || check_installation ;;
    *) check_installation ;;
esac

# The probe runs without the administrator's right.
sudo -k
if sudo -n true 2> /dev/null; then die "sudo still works without a password: the probe must not run like this"; fi
[ "$mode" != override ] || echo "If the script asks for a sentence, type it."
step probe /bin/bash ./run.sh "$mode"
probe="$file"
check_installation

if holds "$failed" "$probe"; then finished "the $mode run printed a FAIL"; fi
went_well "$probe" "$whole" || die "the $mode run did not finish, or not with status 0. See its text, then run guest.sh $mode again"
if holds '^GRANT for mode .*: unproven' "$probe"; then
    die "the grant is unproven. Follow README.md for this run, then run guest.sh $mode again"
fi
if [ "$mode" != baseline ]; then pack; fi
echo "DONE: $mode. Next: the step after this run in README.md."

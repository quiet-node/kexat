#!/bin/sh
# Checks the folder with a spike's report before it leaves the test account
# (CLEANUP.md step 4.21). Read only.
#
# Usage: check-report.sh <report folder> <names file>    in the test account
#        check-report.sh <report folder>                 on the copy outside it
#
# Only what a search can read in full may leave: plain files and folders, paths of
# A-Z a-z 0-9 . _ - and contents of printable ASCII, tab and line feed. The names, one
# on each line of the names file, are then searched without regard to letter case,
# spaces, punctuation and line breaks. The checksum covers every path and content.
#
# Exit status: 0 no fault and no name; 1 a fault; 2 wrong usage; 3 no fault, but a
# name to read; 4 no fault, and no names file was given.
set -u
export LC_ALL=C

usage() {
    echo "usage: check-report.sh <report folder> [<names file>]" >&2
    exit 2
}
[ $# -eq 1 ] || { [ $# -eq 2 ] && [ -n "$2" ]; } || usage
[ -d "$1" ] || usage
names=""
if [ $# -eq 2 ]; then
    case "$2" in /*) names="$2" ;; *) names="$PWD/$2" ;; esac
fi
cd -- "$1" || usage

# Prints $1, the faults, and ends, unless there are none.
stop_on() {
    [ -n "$1" ] || return 0
    printf '%s\n' "$1" | cat -v
    echo "STOP: this folder must not leave the test account."
    exit 1
}

# Succeeds if standard input holds nothing but printable ASCII, tab and line feed.
plain() {
    [ "$(tr -d '\11\12\40-\176' | wc -c)" -eq 0 ]
}

checksum() {
    find . -type f | sort | while IFS= read -r file; do shasum -a 256 < "$file" && echo "$file"; done |
        shasum -a 256 | cut -d ' ' -f 1
}

# Every message of a command that fails is a fault too.
stop_on "$({
    find . ! -name . -name '*[!A-Za-z0-9._-]*' | sed 's/^/not a plain path: /'
    find . ! -type f ! -type d | sed 's/^/not a file or folder: /'
    [ -s pull-request.txt ] || echo "pull-request.txt is missing or empty"
} 2>&1)"
stop_on "$(find . -type f 2>&1 | while IFS= read -r file; do
    plain < "$file" || echo "not plain ASCII text: $file"
    [ -z "$names" ] || ! [ "$file" -ef "$names" ] || echo "the names file is in the report folder: $file"
done 2>&1)"
before="$(checksum 2>&1)"
[ "${#before}" -eq 64 ] || stop_on "no checksum: $before"

hits=""
if [ -n "$names" ]; then
    { [ -f "$names" ] && [ -s "$names" ] && plain < "$names"; } ||
        stop_on "the names file is missing, empty or not plain ASCII text"
    ! grep -qv '[A-Za-z0-9]' "$names" || stop_on "the names file has a line without a letter or digit"
    list="$(cat "$names")"
    # Keeps only letters and digits, and joins each line to the end of the text before
    # it, so that a name is found over line breaks.
    search='
        function squeeze(text) { gsub(/[^A-Za-z0-9]/, "", text); return tolower(text) }
        BEGIN {
            count = split(ENVIRON["NAMES"], name, "\n")
            for (i = 1; i <= count; i++) {
                key[i] = squeeze(name[i])
                if (length(key[i]) > longest) longest = length(key[i])
            }
        }
        {
            line = squeeze($0)
            for (i = 1; i <= count; i++) {
                keep = length(key[i]) - 1
                start = length(tail) - keep + 1
                if (index(substr(tail, start < 1 ? 1 : start) line, key[i])) print place ":" NR ": " name[i]
            }
            tail = tail line
            if (length(tail) >= longest) tail = substr(tail, length(tail) - longest + 2)
        }'
    hits="$({
        find . ! -name . | while IFS= read -r path; do
            printf '%s\n' "$path" | NAMES="$list" awk -v place="path $path" "$search" || echo "the search failed: $path"
            [ -d "$path" ] || NAMES="$list" awk -v place="$path" "$search" < "$path" || echo "the search failed: $path"
        done
    } 2>&1)"
    case "$hits" in *"the search failed"*) stop_on "$hits" ;; esac
fi
[ "$(checksum 2>&1)" = "$before" ] || stop_on "the folder changed during the check"

if [ -n "$hits" ]; then
    printf '%s\n' "$hits"
    echo "READ: each line above holds a private name or an ordinary word that contains it."
fi
echo "checksum: $before"
[ -z "$hits" ] || exit 3
[ -n "$names" ] || { echo "No names file was given: private names were not searched."; exit 4; }
echo "No fault and no private name found. Read the files as well."

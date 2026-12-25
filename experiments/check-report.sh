#!/bin/sh
# Checks the folder with a spike's report before it leaves the test account
# (CLEANUP.md step 4.21). Read only.
#
# Usage: check-report.sh <spike> <report folder> <names file>
#        check-report.sh <spike> <report folder>                 no search for names
# A report is checked with it only in the test account. Outside that account, the copy is
# compared with the checksum by the command in CLEANUP.md step 4.21.
#
# It protects a careful person from mistakes and from what a spike left behind. It does
# not stop a caller who sets out to skip it: such a caller can copy the files without it.
#
# <spike> is the name of the spike's folder, such as F1-SP-1. Allowed are only
# pull-request.txt and, in experiments/<spike>, README.md, which must be there, and the
# file kinds listed below: no name that starts with a dot, no link and no file that can
# be run, so that no Git hook, setting or agent instruction comes along. Contents are
# printable ASCII, tab and line feed.
#
# The search covers plain text: the names, one on each line of the names file, are
# found without regard to letter case, spaces, punctuation and line breaks. It decodes
# nothing, so a name inside hex or base64 is not found; CLEANUP.md has a rule for that.
# The checksum covers every path and content.
#
# Exit status: 0 no fault and no name; 1 a fault; 2 wrong usage; 3 no fault, but a
# name to read; 4 no fault, and no names file was given.

# Starts again without the caller's environment, which can change what a command does,
# and with the system's folders as PATH, so that no other program is run. The mark of
# the second start holds the process number, which exec keeps, so that nobody skips the
# clean start by mistake.
case "${1:-}" in
    "--clean-$$") shift ;;
    *) exec /usr/bin/env -i PATH=/usr/bin:/bin LC_ALL=C /bin/sh "$0" "--clean-$$" "$@" ;;
esac
set -u

usage() {
    echo "usage: check-report.sh <spike> <report folder> [<names file>]" >&2
    exit 2
}
[ $# -eq 2 ] || { [ $# -eq 3 ] && [ -n "$3" ]; } || usage
case "$1" in "" | *[!A-Z0-9-]*) usage ;; esac
spike="experiments/$1"
shift
[ -d "$1" ] || usage

part='[A-Za-z0-9_-][A-Za-z0-9._-]*'
kinds='txt|csv|tsv|json|log|sh|py|pl|rs|toml|lock|c|swift|go|mod|sum|plist'
folders="\./experiments|\./$spike(/$part)*"
files="\./pull-request\.txt|\./$spike(/$part)*/(README\.md|$part\.($kinds))"

case "$1" in /*) report="$1" ;; *) report="$PWD/$1" ;; esac
names=""
if [ $# -eq 2 ]; then
    case "$2" in /*) names="$2" ;; *) names="$PWD/$2" ;; esac
fi

# Prints $1, the faults, and ends, unless there are none.
stop_on() {
    [ -n "$1" ] || return 0
    printf '%s\n' "$1" | cat -v
    echo "STOP: this folder must not leave the test account."
    exit 1
}
cd "$report" || stop_on "the report folder cannot be opened"

# Succeeds if standard input holds nothing but printable ASCII, tab and line feed.
plain() {
    [ "$(tr -d '\11\12\40-\176' | wc -c)" -eq 0 ]
}

# The command in CLEANUP.md step 4.21 must give the same value: change both together.
checksum() {
    find . | sort | while IFS= read -r path; do
        printf '%s\n' "$path"
        [ ! -f "$path" ] || shasum -a 256 < "$path"
    done | shasum -a 256 | cut -d ' ' -f 1
}

before="$(checksum 2>&1)"
# Every message of a command that fails is a fault too.
stop_on "$({
    find . ! -name . -name '*[!A-Za-z0-9._-]*' | sed 's/^/not a plain path: /'
    find . ! -type f ! -type d | sed 's/^/not a file or folder: /'
    find . -type d ! -name . | grep -vxE "$folders" | sed 's/^/not allowed in a report: /'
    find . -type f | grep -vxE "$files" | sed 's/^/not allowed in a report: /'
    find . -type f \( -perm -100 -o -perm -010 -o -perm -001 \) | sed 's/^/can be run: /'
    for file in pull-request.txt "$spike/README.md"; do
        { [ -f "$file" ] && [ -s "$file" ]; } || echo "$file is missing or empty"
    done
} 2>&1)"
stop_on "$(find . -type f 2>&1 | while IFS= read -r file; do
    plain < "$file" || echo "not plain ASCII text: $file"
    [ -z "$names" ] || ! [ "$file" -ef "$names" ] || echo "the names file is in the report folder: $file"
done 2>&1)"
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
echo "Read the files as well. Only plain text was searched: check where each block of hex, base64 or other encoded data comes from."
[ -z "$hits" ] || exit 3
[ -n "$names" ] || { echo "No names file was given: private names were not searched."; exit 4; }
echo "No fault, and no private name in plain text."

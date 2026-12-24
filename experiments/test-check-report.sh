#!/bin/sh
# Test of check-report.sh: which report folders it lets out of the test account.
# It needs a POSIX shell with mktemp and shasum, calls no git, and changes nothing
# outside its temporary folder.
set -eu
# No repository that the caller's environment names can be reached from here.
unset $(env | sed -n 's/^\(GIT_[A-Za-z0-9_]*\)=.*/\1/p')
here="$(cd "$(dirname "$0")" && pwd)"
work="$(mktemp -d)"
trap 'chmod -R u+rwx "$work"; rm -rf "$work"' EXIT
cd "$work"
failures=0

# $1 is a label, $2 the exit status that must follow, $3 the commands that change the
# report folder or the names file, $4 words that the output must hold.
expect() {
    [ ! -d case ] || chmod -R u+rwX case
    rm -rf case
    mkdir -p case/report/experiments/F1-SP-1
    printf 'docs/1-report\ndocs: add a report\n\nThe text.\n' > case/report/pull-request.txt
    printf '# Report\n\nRun in `<test account>`.\n' > case/report/experiments/F1-SP-1/README.md
    printf '%s\n' secretacct 'Jose Privatename' 'Desk 27" iMac' 192.168.64.7 > case/names.txt
    status=0
    (cd case && eval "$3") || { echo "FAILED: $1: the case cannot be set up"; failures=1; return; }
    "$here/check-report.sh" case/report case/names.txt > out.txt 2>&1 || status=$?
    if [ "$status" -eq "$2" ] && grep -qF -- "${4:-}" out.txt; then
        echo "ok: $1"
    else
        echo "FAILED: $1: exit status $status, expected $2 and \"${4:-}\""
        cat -v out.txt | sed 's/^/    /'
        failures=1
    fi
}
report=report/experiments/F1-SP-1/README.md

expect "a clean report" 0 :
expect "an empty file and a hidden file" 0 ': > report/empty; echo target > report/.gitignore'
expect "a tab" 0 'printf "a\tb\n" >> $report'

# Paths.
expect "a space in a path" 1 'echo x > "report/a b"' 'a b'
expect "an accent in a path" 1 'echo x > "report/José"'
expect "a quotation mark in a path" 1 "echo x > 'report/a\"b'"
expect "a line break in a path" 1 'echo x > "report/a
b"'
expect "a byte that is no text in a path" 1 'echo x > "report/$(printf "a\377")"'
expect "a folder with a space" 1 'mkdir "report/a b"'
expect "a symbolic link to a file" 1 'ln -s ../names.txt report/link' link
expect "a symbolic link to a folder" 1 'ln -s .. report/link' link
expect "a pipe" 1 'mkfifo report/pipe' pipe

# Contents.
expect "an accent" 1 'echo "José" >> $report' README.md
expect "a text in UTF-16" 1 'printf "s\000e\000" >> $report' README.md
expect "a picture" 1 'printf "\211PNG\r\n" > report/a.png' a.png
expect "a carriage return" 1 'printf "a\r\n" >> $report' README.md
expect "an escape character" 1 'printf "\033[0m" >> $report' README.md
expect "a delete character" 1 'printf "\177" >> $report' README.md
expect "no pull request text" 1 'rm report/pull-request.txt' pull-request.txt
expect "an empty pull request text" 1 ': > report/pull-request.txt' pull-request.txt
if [ "$(id -u)" -ne 0 ]; then
    expect "a file that cannot be read" 1 'chmod 000 $report'
    expect "a folder that cannot be read" 1 'chmod 000 report/experiments'
fi

# Names.
expect "a name" 3 'echo "ran as secretacct" >> $report' 'README.md:4: secretacct'
expect "a name in other letter case" 3 'echo "ran as SecretAcct" >> $report' 'README.md:4: secretacct'
expect "a name inside a word" 3 'echo "/Users/secretacct2/x" >> $report'
expect "a name with a hyphen for the space" 3 'echo "Jose-Privatename.local" >> $report'
expect "a name over a line break" 3 'printf "by Jose\n> Privatename\n" >> $report' 'README.md:5: Jose Privatename'
expect "a name over two line breaks" 3 'printf "by Jose\n\nPrivatename\n" >> $report' 'README.md:6: Jose Privatename'
expect "a name with a quotation mark" 3 'echo "on Desk 27\\\" iMac" >> $report'
expect "a network address" 3 'echo "ssh 192.168.64.7" >> $report'
expect "a name at the very end without a line break" 3 'printf secretacct >> $report'
expect "a name in the pull request text" 3 'echo secretacct >> report/pull-request.txt' 'pull-request.txt:5: secretacct'
expect "a name as a file name" 3 'echo x > report/Jose_Privatename.txt' 'Jose_Privatename.txt'
expect "a name as a folder name" 3 'mkdir report/secretacct' secretacct
expect "a name that starts in one file and ends in the next" 0 'printf Jose > report/a; printf Privatename > report/b'
expect "a names file without a line break at its end" 3 'printf "other\nsecretacct" > names.txt; echo secretacct >> $report'

# The names file.
expect "a name with an accent in the names file" 1 'echo "José" >> names.txt' 'names file'
expect "an empty line in the names file" 1 'echo >> names.txt' 'names file'
expect "a name without a letter or digit" 1 'echo "--" >> names.txt' 'names file'
expect "an empty names file" 1 ': > names.txt' 'names file'
expect "no names file" 1 'rm names.txt' 'names file'
expect "a folder as the names file" 1 'rm names.txt; mkdir names.txt' 'names file'
expect "a names file inside the report folder" 1 'mv names.txt report/n; ln -s report/n names.txt' 'names file'
expect "a names file with a second link inside the report folder" 1 'ln names.txt report/n' 'names file'

# $1 is a label, $2 the exit status that must follow, the rest the arguments.
expect_call() {
    label="$1" wanted="$2" status=0
    shift 2
    "$here/check-report.sh" "$@" > out.txt 2>&1 || status=$?
    if [ "$status" -eq "$wanted" ]; then
        echo "ok: $label"
    else
        echo "FAILED: $label: exit status $status, expected $wanted"
        failures=1
    fi
}
expect "the folder for the calls below" 0 :
expect_call "no argument" 2
expect_call "three arguments" 2 case/report case/names.txt x
expect_call "an empty names argument" 2 case/report ""
expect_call "a folder that does not exist" 2 case/none case/names.txt
expect_call "a file as the folder" 2 case/names.txt case/names.txt

# The checksum: the same for a true copy, another one for every change.
checksum() {
    "$here/check-report.sh" "$@" 2>&1 | sed -n 's/^checksum: \([0-9a-f]\{64\}\)$/\1/p'
}
first="$(checksum case/report case/names.txt)"
cp -R case/report copy
expect_call "a copy without the names file" 4 copy
same() {
    if [ -n "$first" ] && [ "$(checksum copy)" "$2" "$first" ]; then
        echo "ok: $1"
    else
        echo "FAILED: $1"
        failures=1
    fi
}
same "the checksum of a true copy" =
echo x >> copy/pull-request.txt
same "the checksum after a changed file" !=
cp case/report/pull-request.txt copy/
echo x > copy/new
same "the checksum after an added file" !=
mv copy/new copy/pull-request2.txt
same "the checksum after a renamed file" !=
rm copy/pull-request2.txt
same "the checksum after the change is undone" =
rm "copy/experiments/F1-SP-1/README.md"
same "the checksum after a removed file" !=

mkdir bin
{ echo '#!/bin/sh'; echo 'command -p find "$@" | sort -r'; } > bin/find
chmod +x bin/find
cp case/report/experiments/F1-SP-1/README.md copy/experiments/F1-SP-1/
if [ "$(PATH="$work/bin:$PATH" checksum copy)" = "$first" ]; then
    echo "ok: the checksum on a disk that lists files in another order"
else
    echo "FAILED: the checksum depends on the order of the files on the disk"
    failures=1
fi
rm bin/find

# A folder that changes while it is checked: the stand-in for awk, which searches the
# names, changes a file first.
{ echo '#!/bin/sh'; echo 'echo x >> "$CHANGED"'; echo 'command -p awk "$@"'; } > bin/awk
chmod +x bin/awk
CHANGED="$work/case/report/pull-request.txt" PATH="$work/bin:$PATH" \
    expect_call "a folder that changes during the check" 1 case/report case/names.txt
printf '#!/bin/sh\nexit 2\n' > bin/awk
PATH="$work/bin:$PATH" expect_call "a search for names that fails" 1 case/report case/names.txt
exit "$failures"

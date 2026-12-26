#!/bin/sh
# Test of check-report.sh: which report folders it lets out of the test account.
# It needs a POSIX shell with mktemp and shasum, calls no git, and changes nothing
# outside its temporary folder.
set -eu
unset CDPATH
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
    "$here/check-report.sh" F1-SP-1 case/report case/names.txt > out.txt 2>&1 || status=$?
    if [ "$status" -eq "$2" ] && grep -qF -- "${4:-}" out.txt; then
        echo "ok: $1"
    else
        echo "FAILED: $1: exit status $status, expected $2 and \"${4:-}\""
        cat -v out.txt | sed 's/^/    /'
        failures=1
    fi
}
dir=report/experiments/F1-SP-1
report=$dir/README.md

expect "a clean report" 0 :
expect "an empty file" 0 ': > $dir/empty.txt'
expect "a tab" 0 'printf "a\tb\n" >> $report'

# Paths.
expect "a space in a path" 1 'echo x > "$dir/a b"' 'not a plain path: ./experiments/F1-SP-1/a b'
expect "an accent in a path" 1 'echo x > "$dir/José"' 'not a plain path'
expect "a quotation mark in a path" 1 "echo x > '$dir/a\"b'" 'not a plain path'
expect "a line break in a path" 1 'echo x > "$dir/a
b"' 'not a plain path'
expect "a byte that is no text in a path" 1 'echo x > "$dir/$(printf "a\377")"' 'not a plain path'
expect "a folder with a space" 1 'mkdir "$dir/a b"' 'not a plain path'
expect "a symbolic link to a file" 1 'ln -s ../../../names.txt $dir/link' 'not a file or folder: ./experiments/F1-SP-1/link'
expect "a symbolic link to a folder" 1 'ln -s .. $dir/link' 'not a file or folder: ./experiments/F1-SP-1/link'
expect "a pipe" 1 'mkfifo $dir/pipe' 'not a file or folder: ./experiments/F1-SP-1/pipe'

# Places: only the folder of a spike and the pull request text.
expect "a git hook" 1 'mkdir -p report/.git/hooks; echo id > report/.git/hooks/pre-commit' 'not allowed in a report: ./.git/hooks/pre-commit'
expect "an empty folder in another place" 1 'mkdir report/scripts' 'not allowed in a report: ./scripts'
expect "a file beside the folders of the spikes" 1 'echo x > report/experiments/check-report.sh' 'not allowed in a report'
expect "a record" 1 'mkdir report/docs; echo x > report/docs/a.md' 'not allowed in a report'
expect "a place in other letter case" 1 'mkdir -p report/Experiments2/a; echo x > report/Experiments2/a/b' 'not allowed in a report'
expect "a second text at the top" 1 'echo x > report/notes.txt' 'not allowed in a report'
expect "agent settings in the folder of a spike" 1 'mkdir $dir/.claude; echo x > $dir/.claude/settings.json' 'not allowed in a report: ./experiments/F1-SP-1/.claude/settings.json'
expect "git attributes in the folder of a spike" 1 'echo x > $dir/.gitattributes' 'not allowed in a report'
expect "agent instructions in the folder of a spike" 1 'echo x > $dir/CLAUDE.md' 'not allowed in a report: ./experiments/F1-SP-1/CLAUDE.md'
expect "agent instructions in other letter case" 1 'echo x > $dir/agents.MD' 'not allowed in a report'
expect "the folder of another spike" 1 'mkdir report/experiments/TM-SP-27; echo x > report/experiments/TM-SP-27/a.sh' 'not allowed in a report: ./experiments/TM-SP-27/a.sh'
expect "an empty folder of another spike" 1 'mkdir report/experiments/TM-SP-27' 'not allowed in a report: ./experiments/TM-SP-27'
expect "a folder that only starts with the name of the spike" 1 'mkdir ${dir}0; echo x > ${dir}0/a.txt' 'not allowed in a report: ./experiments/F1-SP-10/a.txt'
expect "a spike folder without a report" 1 'rm $report; echo x > $dir/a.txt' 'experiments/F1-SP-1/README.md is missing or empty'
expect "an empty report" 1 ': > $report' 'experiments/F1-SP-1/README.md is missing or empty'
expect "an empty folder as the report" 1 'rm $report; mkdir $report' 'experiments/F1-SP-1/README.md is missing or empty'
expect "a folder with a file as the report" 1 'rm $report; mkdir $report; echo x > $report/a.txt' 'experiments/F1-SP-1/README.md is missing or empty'
expect "a link as the report" 1 'mv $report $dir/a.txt; ln -s a.txt $report' 'not a file or folder: ./experiments/F1-SP-1/README.md'
expect "a file as the folder of the spike" 1 'rm -r $dir; echo x > $dir' 'not allowed in a report: ./experiments/F1-SP-1'
expect "a file without a kind" 1 'echo x > $dir/Makefile' 'not allowed in a report'
expect "a hidden text file" 1 'echo x > $dir/.a.txt' 'not allowed in a report'
expect "an empty hidden folder" 1 'mkdir $dir/.git' 'not allowed in a report'
expect "a path whose line break hides a refused file" 1 'mkdir -p "$dir/a.txt
./experiments/b"; echo x > "$dir/a.txt
./experiments/b/c.txt"' 'not a plain path'
expect "a file that its owner can run" 1 'echo x > $dir/run.sh; chmod 744 $dir/run.sh' 'can be run: ./experiments/F1-SP-1/run.sh'
expect "a file that its group can run" 1 'echo x > $dir/run.sh; chmod 654 $dir/run.sh' 'can be run: ./experiments/F1-SP-1/run.sh'
expect "a file that others can run" 1 'echo x > $dir/run.sh; chmod 645 $dir/run.sh' 'can be run'
expect "the file kinds of a report" 0 'mkdir $dir/raw_1; for kind in txt csv tsv json log sh py pl rs toml lock c swift go mod sum plist; do echo x > $dir/raw_1/a.$kind; done'

# Contents.
expect "an accent" 1 'echo "José" >> $report' README.md
expect "a text in UTF-16" 1 'printf "s\000e\000" >> $report' README.md
expect "a picture" 1 'printf "\211PNG\r\n" > $dir/a.png' a.png
expect "a carriage return" 1 'printf "a\r\n" >> $report' README.md
expect "an escape character" 1 'printf "\033[0m" >> $report' README.md
expect "a delete character" 1 'printf "\177" >> $report' README.md
expect "no pull request text" 1 'rm report/pull-request.txt' pull-request.txt
expect "an empty pull request text" 1 ': > report/pull-request.txt' pull-request.txt
expect "a folder as the pull request text" 1 'rm report/pull-request.txt; mkdir report/pull-request.txt; echo x > report/pull-request.txt/a.txt' 'not allowed in a report: ./pull-request.txt'
expect "a link as the pull request text" 1 'mv report/pull-request.txt $dir/a.txt; ln -s experiments/F1-SP-1/a.txt report/pull-request.txt' 'not a file or folder: ./pull-request.txt'
if [ "$(id -u)" -ne 0 ]; then
    expect "a file that cannot be read" 1 'chmod 000 $report' 'not plain ASCII text: ./experiments/F1-SP-1/README.md'
    expect "a folder that cannot be read" 1 'chmod 000 report/experiments'
    expect "a report folder that cannot be opened" 1 'chmod 000 report' 'cannot be opened'
    expect "a report folder that cannot be listed" 1 'chmod 111 report'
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
expect "a name as a file name" 3 'echo x > $dir/Jose_Privatename.txt' 'Jose_Privatename.txt'
expect "a name as a folder name" 3 'mkdir $dir/secretacct' secretacct
expect "a name that starts in one file and ends in the next" 0 'printf Jose > $dir/a.txt; printf Privatename > $dir/b.txt'
expect "a names file without a line break at its end" 3 'printf "other\nsecretacct" > names.txt; echo secretacct >> $report'
long="$(printf '%0300d' 0 | tr 0 -) and then some more words of a long line that ran as"
expect "a long name that breaks before its last letter, after a long line" 3 'printf "%s Jose Privatenam\ne\n" "$long" >> $report' 'README.md:5: Jose Privatename'
expect "a long name that breaks after its first letter, after a long line" 3 'printf "%s J\nose Privatename\n" "$long" >> $report' 'README.md:5: Jose Privatename'
expect "a short name listed last that breaks after a long line" 3 'echo Kxname >> names.txt; printf "%s Kxnam\ne\n" "$long" >> $report' 'README.md:5: Kxname'

# Encoded data is not searched, and the output says so.
expect "a name in base64" 0 'echo c2VjcmV0YWNjdA== >> $report' 'check where each block of hex, base64 or other encoded data comes from'

# The names file.
expect "a name with an accent in the names file" 1 'echo "José" >> names.txt' 'names file'
expect "an empty line in the names file" 1 'echo >> names.txt' 'names file'
expect "a name without a letter or digit" 1 'echo "--" >> names.txt' 'names file'
expect "an empty names file" 1 ': > names.txt' 'names file'
expect "no names file" 1 'rm names.txt' 'names file'
expect "a folder as the names file" 1 'rm names.txt; mkdir names.txt' 'names file'
expect "a pipe as the names file" 1 'rm names.txt; mkfifo names.txt' 'names file'
expect "a names file inside the report folder" 1 'mv names.txt $dir/n.txt; ln -s $dir/n.txt names.txt' 'names file is in the report folder'
expect "a names file with a second link inside the report folder" 1 'ln names.txt $dir/n.txt' 'names file is in the report folder'

# $1 is a label, $2 the exit status that must follow, the rest the arguments.
script="$here/check-report.sh"
expect_call() {
    label="$1" wanted="$2" status=0
    shift 2
    "$script" F1-SP-1 "$@" > out.txt 2>&1 || status=$?
    if [ "$status" -eq "$wanted" ]; then
        echo "ok: $label"
    else
        echo "FAILED: $label: exit status $status, expected $wanted"
        failures=1
    fi
}
expect "the folder for the calls below" 0 :
expect_call "no folder" 2
expect_call "a file as the report folder" 2 case/names.txt case/names.txt
expect_call "an argument too many" 2 case/report case/names.txt x
for spike in "" "case/report" . .. '*' F1/SP-1 F1.SP-1 f1-sp-1 check-report.sh; do
    status=0
    "$script" "$spike" case/report case/names.txt > out.txt 2>&1 || status=$?
    [ "$status" -eq 2 ] || { echo "FAILED: '$spike' as the spike: exit status $status, expected 2"; failures=1; }
done
status=0
"$script" F2-S-5 case/report case/names.txt > out.txt 2>&1 || status=$?
if [ "$status" -eq 1 ] && grep -qF 'not allowed in a report: ./experiments/F1-SP-1/README.md' out.txt; then
    echo "ok: the folder of a spike that was not named"
else
    echo "FAILED: the folder of a spike that was not named: exit status $status"
    failures=1
fi
expect_call "an empty names argument" 2 case/report ""
expect_call "a folder that does not exist" 2 case/none case/names.txt
expect_call "a file as the folder" 2 case/names.txt case/names.txt
expect_call "both paths from the root, as the guide gives them" 0 "$work/case/report" "$work/case/names.txt"
echo secretacct >> case/report/pull-request.txt
expect_call "a name, with both paths from the root" 3 "$work/case/report" "$work/case/names.txt"
mkdir -p other/case
cp -R case/report other/case/
expect "the folder for the calls below, once more" 0 :
echo secretacct >> case/report/pull-request.txt
sed -i.old '$d' other/case/report/pull-request.txt
rm other/case/report/pull-request.txt.old
export CDPATH="$work/other"
expect_call "a CDPATH that holds another folder of the same name" 3 case/report case/names.txt
unset CDPATH
# In a subshell, because some shells keep a setting that stands before a call of a function.
(export PERL5OPT=-Mno_such_module GREP_OPTIONS=--invert-match IFS=/ ENV="$work/none" BASH_ENV="$work/none" LC_ALL=en_US.UTF-8
    expect_call "an environment that changes what commands do" 3 case/report case/names.txt
    exit "$failures") || failures=1
expect_call "the mark of the clean start without the process number" 2 --clean case/report case/names.txt
for path in "" . case/report "$work/case/report"; do
    expect "the folder for the call below, with a program" 1 \
        "printf '#!/bin/sh\necho x > \"$work/ran\"\n' > report/find; cp report/find report/env; cp report/find report/sh; chmod +x report/find report/env report/sh"
    (cd case/report && PATH="$path:$PATH" "$script" F1-SP-1 . > "$work/out.txt" 2>&1) || :
    PATH="$path:$PATH" expect_call "a PATH that starts with '$path'" 1 case/report case/names.txt
    [ ! -e ran ] || { echo "FAILED: a program of the report folder ran"; failures=1; rm ran; }
done
expect "the folder for the calls below, restored" 0 :
cp -R case/report ./--clean
expect_call "a folder with the name of the mark" 4 --clean
mkdir "two  words"
cp -R case/report case/names.txt "two  words/"
expect_call "paths with spaces" 0 "two  words/report" "two  words/names.txt"

# The checksum: the same for a true copy, another one for every change.
checksum() {
    "$script" F1-SP-1 "$@" 2>&1 | sed -n 's/^checksum: \([0-9a-f]\{64\}\)$/\1/p'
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
new=copy/experiments/F1-SP-1/new
echo x > "$new.txt"
same "the checksum after an added file" !=
second="$(checksum copy)"
mv "$new.txt" "$new"2.txt
if [ "$(checksum copy)" != "$second" ]; then
    echo "ok: the checksum after a renamed file"
else
    echo "FAILED: the checksum after a renamed file"
    failures=1
fi
rm "$new"2.txt
mkdir "$new"
same "the checksum after an added empty folder" !=
rmdir "$new"
same "the checksum after the change is undone" =
rm "copy/experiments/F1-SP-1/README.md"
same "the checksum after a removed file" !=

# The command of CLEANUP.md step 4.21 that compares the copy outside the test account. It
# is taken from the guide, so that the guide and the checksum of the script stay in step.
awk '/^- \*\*Publish\.\*\*/ { on = 1 } on && /^  ```$/ { exit } code { print } on && /^  ```sh$/ { code = 1 }' \
    "$here/CLEANUP.md" > step.sh
{ grep -qF '<copy>' step.sh && grep -qF '<checksum>' step.sh; } ||
    { echo "FAILED: the guide has no command that takes the copy and the checksum"; failures=1; }
# Writes the command to compare.sh, for the copy $1 and the checksum $2. With a third
# argument, the programs in the folder broken stand in for those of the system.
fill_in() {
    sed "s|<copy>|$1|; s|<checksum>|$2|${3:+; s|PATH=/usr/bin|PATH=$work/broken:/usr/bin|}" step.sh > compare.sh
    [ $# -eq 2 ] || grep -qF "$work/broken" compare.sh || { echo "FAILED: the stand-ins are not used"; failures=1; }
}
# $1 is a label, $2 the word that must follow, $3 the commands that change the copy. The
# publisher goes by the word, so only standard output counts. The command starts in the
# checked folder, so that a copy it cannot enter does not go unnoticed.
expect_compare() {
    [ ! -d public ] || chmod -R u+rwX public
    rm -rf public
    cp -R case/report public
    (cd public && eval "$3") || { echo "FAILED: $1: the case cannot be set up"; failures=1; return; }
    if [ "$(cd case/report && sh "$work/compare.sh" 2>/dev/null)" = "$2" ]; then
        echo "ok: the command of the guide: $1"
    else
        echo "FAILED: the command of the guide: $1"
        failures=1
    fi
}
text=experiments/F1-SP-1/README.md
fill_in "$work/public" "$first"
expect_compare "a true copy" SAME :
expect_compare "a changed file" DIFFERENT 'echo x >> $text'
expect_compare "a renamed file" DIFFERENT 'mv $text ${text}2'
expect_compare "a removed file" DIFFERENT 'rm $text'
expect_compare "an added file" DIFFERENT 'echo x > experiments/F1-SP-1/new.txt'
expect_compare "an added empty hidden file" DIFFERENT ': > .DS_Store'
expect_compare "an added empty folder" DIFFERENT 'mkdir experiments/new'
expect_compare "a link to the checked content in place of a file" DIFFERENT 'mv $text ../outside.md; ln -s "$work/outside.md" $text'
expect_compare "a pipe in place of a file" DIFFERENT 'rm $text; mkfifo $text'
for mode in 744 654 645; do
    expect_compare "a file with the mode $mode" DIFFERENT "chmod $mode \$text"
done
expect_compare "an added file with a space in its name" DIFFERENT 'echo x > "a b"'
# The list of this copy has the same lines as the list of the checked folder.
expect_compare "an empty folder whose name holds the hash of the file it replaces" DIFFERENT \
    'hash="$(shasum -a 256 < pull-request.txt)"; rm pull-request.txt; mkdir "pull-request.txt
$hash"'
if [ "$(id -u)" -ne 0 ]; then
    expect_compare "a file that cannot be read" DIFFERENT 'chmod 000 $text'
    expect_compare "a folder that cannot be read" DIFFERENT 'chmod 000 experiments'
    expect_compare "a copy that cannot be read" DIFFERENT 'chmod 000 .'
fi
for end in "" / /.; do
    fill_in "$work/public$end" "$first"
    expect_compare "a link to a true copy, given as <copy>$end" DIFFERENT 'mv ../public ../moved; ln -s moved ../public'
    rm -rf public moved
done
for path in "" "$work/none" "$work/public/pull-request.txt" ../../public; do
    fill_in "$path" "$first"
    expect_compare "'$path' as the copy" DIFFERENT :
done
for value in "" "$second"; do
    fill_in "$work/public" "$value"
    expect_compare "'$value' as the checksum" DIFFERENT :
done

# A command that fails without a message must not lead to SAME.
mkdir broken
for name in find sort shasum cut; do
    { echo '#!/bin/sh'; echo 'exit 2'; } > "broken/$name"
    chmod +x "broken/$name"
    for value in "$first" ""; do
        fill_in "$work/public" "$value" broken
        expect_compare "a true copy, when $name fails, with '$value' as the checksum" DIFFERENT :
    done
    rm "broken/$name"
done
{ echo '#!/bin/sh'; echo 'case "$*" in *-type*) exit 2 ;; esac'; echo 'command -p find "$@"'; } > broken/find
chmod +x broken/find
fill_in "$work/public" "$first" broken
expect_compare "a file that can be run, when the search for it fails" DIFFERENT 'chmod 744 $text'
rm broken/find

# Nor must one that fails without a message for a part of the copy only. For a true copy
# these stand-ins do not fail.
for name in find sort; do
    { echo '#!/bin/sh'; echo "case \"\$*\" in *-type*) command -p find \"\$@\" ;; *) command -p $name \"\$@\" | grep -v z.txt; [ ! -e z.txt ] || exit 2 ;; esac"; } > "broken/$name"
    chmod +x "broken/$name"
    fill_in "$work/public" "$first" broken
    expect_compare "a true copy, with a stand-in for $name" SAME :
    expect_compare "an added file that $name leaves out when it fails" DIFFERENT 'echo x > z.txt'
    rm "broken/$name"
done
raw=experiments/F1-SP-1/raw
mkdir "case/report/$raw"
fill_in "$work/public" "$(checksum case/report case/names.txt)"
expect_compare "a true copy with an empty folder" SAME :
expect_compare "a file that cannot be read in place of an empty folder" DIFFERENT 'rmdir $raw; echo unread > $raw; chmod 000 $raw'
# More than one shasum runs at a time, so each keeps its input in a file of its own.
{ echo '#!/bin/sh'; echo "input='$work/input'.\$\$"; echo 'cat > "$input"'; echo '! grep -qx unread "$input" || exit 2'
  echo 'command -p shasum "$@" < "$input"'; } > broken/shasum
chmod +x broken/shasum
fill_in "$work/public" "$(checksum case/report case/names.txt)" broken
expect_compare "a true copy with an empty folder, with a stand-in for shasum" SAME :
expect_compare "a file in place of an empty folder, when shasum fails for it" DIFFERENT 'rmdir $raw; echo unread > $raw'
rm broken/shasum
rmdir "case/report/$raw"

# The folder that cp writes is compared, not the one that the text of the path seems to name.
mkdir -p elsewhere/folder
ln -s elsewhere/folder link
fill_in "$work/link/../public" "$first"
expect_compare "a changed copy behind a link in the path" DIFFERENT 'cp -R . ../elsewhere/public; echo x >> ../elsewhere/public/$text'

# The programs that the caller's PATH names first are not used, nor the caller's settings.
for name in env find sort shasum cut; do
    { echo '#!/bin/sh'; echo 'echo SAME'; } > "broken/$name"
    chmod +x "broken/$name"
done
fill_in "$work/public" "$first"
(export PATH="$work/broken:$PATH" PERL5OPT=-Mno_such_module
    expect_compare "a true copy, with other programs first in the PATH and an option for perl" SAME :
    expect_compare "a changed file, with other programs first in the PATH" DIFFERENT 'echo x >> $text'
    exit "$failures") || failures=1

mkdir bin
# The script looks for commands only in the system's folders. This copy of it looks for
# them in bin first, where the cases below put stand-ins.
script="$work/check-with-bin.sh"
sed "s|PATH=/usr/bin|PATH='$work/bin':/usr/bin|" "$here/check-report.sh" > "$script"
chmod +x "$script"
grep -qF "$work/bin" "$script" || { echo "FAILED: the stand-ins are not used"; failures=1; }
{ echo '#!/bin/sh'; echo 'command -p find "$@" | sort -r'; } > bin/find
chmod +x bin/find
cp case/report/experiments/F1-SP-1/README.md copy/experiments/F1-SP-1/
if [ "$(checksum copy)" = "$first" ]; then
    echo "ok: the checksum on a disk that lists files in another order"
else
    echo "FAILED: the checksum depends on the order of the files on the disk"
    failures=1
fi
rm bin/find

# A folder that changes while it is checked: the stand-in for awk, which searches the
# names, changes a file first.
{ echo '#!/bin/sh'; echo "echo x >> '$work/case/report/pull-request.txt'"; echo 'command -p awk "$@"'; } > bin/awk
chmod +x bin/awk
expect_call "a folder that changes during the check" 1 case/report case/names.txt

# A command that fails must stop the check. $1 is a label, $2 the command, $3 the text
# in its arguments or input name that makes the stand-in fail, $4 words of the output.
expect_broken() {
    expect "the folder for: $1" 0 :
    { echo '#!/bin/sh'; echo "case \"\$*\" in $3) echo '$2: broken' >&2; exit 2 ;; esac"; echo "command -p $2 \"\$@\""; } > "bin/$2"
    chmod +x "bin/$2"
    expect_call "$1" 1 case/report case/names.txt
    grep -qF -- "$4" out.txt || { echo "FAILED: $1: not \"$4\""; failures=1; }
    rm "bin/$2"
}
expect_broken "a search of a path that fails" awk "*'place=path '*" 'the search failed'
expect_broken "a search of a text that fails" awk "*place=./*" 'the search failed'
expect_broken "a checksum that fails" shasum '*' 'no checksum'
expect_broken "a look at the file kinds that fails" grep '*-vxE*' 'grep: broken'

# A change while the first checksum is taken: the text that is then not plain is found.
expect "the folder for the call below" 0 :
{ echo '#!/bin/sh'; echo "[ -e '$work/done' ] || { : > '$work/done'; printf '\303\251\n' >> '$work/case/report/pull-request.txt'; }"
  echo 'command -p shasum "$@"'; } > bin/shasum
chmod +x bin/shasum
expect_call "a folder that changes while the first checksum is taken" 1 case/report case/names.txt
exit "$failures"

#!/bin/sh
# Test of the cleanup guide. It runs verify-clean.sh with stand-ins for the macOS
# commands it calls, and checks that the table of CLEANUP.md, its steps, the row
# numbers in verify-clean.sh and the evidence field of TEMPLATE.md belong together,
# that the repaired faults of the guide stay repaired, that the sentences on where a row
# runs and on what stays out of public view are there, and that the older reports send
# their reader through the guide. test-check-report.sh tests the check of the report.
# Whether the table names every place, and whether a step works on a Mac, is for a
# reader. It needs a POSIX shell with mktemp, and the command locale with C.UTF-8 or
# en_US.UTF-8, and sha256sum; it calls no git, needs no root, and changes nothing outside
# its temporary folder. On a Mac verify-clean.sh still lists the names in the real
# /Library folders, so a spike file that was left there makes the first case fail.
set -eu
unset CDPATH
here="$(cd "$(dirname "$0")" && pwd)"
work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT
cd "$work"
mkdir -p "$work/bin" "$work/home/Library/LaunchAgents"

# No repository that the caller's environment names can be reached from here.
unset $(env | sed -n 's/^\(GIT_[A-Za-z0-9_]*\)=.*/\1/p')

# A search that reads characters fails on a byte that is no text only in such a locale.
utf8="$(locale -a | grep -iE '^(C|en_US)\.utf-?8$' | head -n 1)"
[ -n "$utf8" ] || { echo "FAILED: this test needs the locale C.UTF-8 or en_US.UTF-8"; exit 1; }

stub() {
    { echo '#!/bin/sh'; cat; } > "$work/bin/$1"
    chmod +x "$work/bin/$1"
}
stub launchctl <<'EOF'
echo '    "invalid.kexat.spike.daemon" => enabled'
echo "$LAUNCHD_LINE"
EOF
stub pkgutil <<'EOF'
echo "com.apple.pkg.Core"
echo "$RECEIPT_LINE"
EOF
stub dscl <<'EOF'
case "$*" in *-list*) echo "root 0" ;; *) exit 1 ;; esac
EOF
# Like the real ps, cuts each line at the width of the terminal unless it gets -ww,
# and lists the running verify-clean.sh with its subshell.
stub ps <<'EOF'
width=80
case "$1" in *ww*) width=4096 ;; esac
cut -c "1-$width" "$PS_LISTING"
p=$PPID
while line="$(command -p ps -ww -o pid=,ppid=,user=,command= -p "$p")"; do
    case "$line" in *"/verify-clean.sh -p "*) echo "$line" ;; *) break ;; esac
    p="$(command -p ps -o ppid= -p "$p" | tr -d ' ')"
done
EOF

failures=0
# $1 is a label, $2 the listing of ps, $3 the exit status that must follow, $4 a line
# that launchctl lists too, $5 an installer receipt.
expect() {
    printf '%s\n' "$2" > "$work/ps.txt"
    status=0
    LC_ALL="$utf8" LAUNCHD_LINE="${4:-}" RECEIPT_LINE="${5:-}" PS_LISTING="$work/ps.txt" HOME="$work/home" PATH="$work/bin:$PATH" \
        "$here/verify-clean.sh" -p invalid.kexat.spike -r "$work/KexatSpike" \
        -a _kxspike -a _kxspike-parse -a _kxspike-courier > "$work/out.txt" 2>&1 || status=$?
    if [ "$status" -eq "$3" ]; then
        echo "ok: $1"
    else
        echo "FAILED: $1: exit status $status, expected $3"
        sed 's/^/    /' "$work/out.txt"
        failures=1
    fi
}

long='/Users/someone/Library/Developer/Xcode/DerivedData/Build-abcdefghijklmnop/Build/Products/Debug'
expect "nothing left but the script itself" "1 0 root /sbin/launchd" 3
expect "a running program with the prefix" "7 1 someone /tmp/invalid.kexat.spike.app" 1
expect "the prefix far to the right in a long command line" "7 1 someone $long/invalid.kexat.spike.app" 1
expect "a running program that names the script" "7 1 someone /tmp/invalid.kexat.spike.app --note /verify-clean.sh -p" 1
expect "a program in the install root that names the script" "7 1 someone $work/KexatSpike/tool verify-clean.sh" 1
expect "a running program whose command line ends like an enabled job" "7 1 someone /tmp/invalid.kexat.spike.app => enabled" 1
expect "a running program with a byte that is no text before the prefix" "7 1 someone /tmp/$(printf '\377')invalid.kexat.spike.app" 1
expect "a program in the install root with a byte that is no text" "7 1 someone $work/KexatSpike/$(printf '\377')tool" 1
none="1 0 root /sbin/launchd"
expect "a disabled job" "$none" 1 '    "invalid.kexat.spike.daemon" => disabled'
expect "a running job whose line ends like an enabled one" "$none" 1 '7 0 invalid.kexat.spike.daemon => enabled'
expect "a running job whose line ends in an enabled override" "$none" 1 '7 0 x "invalid.kexat.spike.daemon" => enabled'
expect "a running job with a byte that is no text" "$none" 1 "7 0 $(printf '\377')invalid.kexat.spike.daemon"
expect "an installer receipt named like an enabled job" "$none" 1 '' '"invalid.kexat.spike" => enabled'
agent="$work/home/Library/LaunchAgents/\"invalid.kexat.spike\" => enabled"
echo x > "$agent"
expect "a file named like an enabled job" "$none" 1
rm "$agent"

# Prints the section of the file $1 whose heading starts with $2.
part() {
    awk -v start="$2" '/^##/ { on = index($0, start) == 1 } on' "$1"
}

# Reads a text; $1 is a finding number of #254, $2 the words the text must hold.
says() {
    grep -qF -- "$2" || echo "finding $1 is back: \"$2\" is missing"
}

# Prints each repaired finding of #254 that is back in the guide in folder $1, as far
# as fixed words show it, each sentence on where a row runs and on what stays out of
# public view that is missing, and each spike name that README.md and section 5 do not share.
repair_faults() {
    guide="$1/CLEANUP.md"
    for row in 1 2 3 4 6 8 9 10 11 12 13 14 15 16 17 18 19 21; do
        grep -qE "^\\| $row \\|[^|]*\\| H, G(, C)? \\|" "$guide" ||
            echo "finding 1, 5 or 8 is back: row $row must name host and guest runs"
    done
    part "$guide" '## 2. ' | says 2 'The report is public, so it holds no account name, home path, computer name, address or device name.'
    says 2 'never its name' < "$1/TEMPLATE.md"
    part "$guide" '### 4.1 ' | says 3 'Before the guest is deleted, sign out of every online account in it'
    part "$guide" '### 4.4 ' | says 3 'pbcopy < /dev/null'
    for row in SA/S-14 SA/S-22; do part "$guide" '## 3. ' | says 4 "$row"; done
    for row in F4/S5 SA/S-11; do part "$guide" '## 3. ' | says 6 "$row"; done
    says 7 'with no row left out and no "not applicable"' < "$1/TEMPLATE.md"
    for file in CLEANUP.md TEMPLATE.md; do
        if grep -q 'OQ-105' "$1/$file"; then echo "finding 9 or 10 is back: $file calls a point of PD-133 open"; fi
    done
    part "$guide" '### 4.11 ' | says 10 'together with its data (PD-133)'
    part "$guide" '### 4.10 ' | says 11 'rm -R -- "<path>"'
    if part "$guide" '## 5. ' | grep -qi 'administrator'; then
        echo "finding 12 is back: the end check asks for an administrator"
    fi
    part "$guide" '## 5. ' | says 12 'run the read-only check script in the test account'
    part "$guide" '### 4.6 ' | says 13 'before any app copy is removed'
    says 14 'GitHub-hosted runners (PD-131)' < "$1/TEMPLATE.md"
    part "$guide" '### 4.20 ' | says 14 'artifacts'
    if part "$1/README.md" '## Not decided yet' | grep -q 'OQ-103'; then
        echo "finding 15 is back: README.md calls the fixed identity values open"
    fi
    # Where a row runs and what a report leaves out (ADR 0042, amendment of 2026-12-28).
    grep -qF 'and, once the release candidate exists, the timing parts of PD-134' "$1/README.md" ||
        echo "README.md allows a timing part on the owner's Mac before the release candidate exists"
    grep -qF 'everything that "Recording" in the ADR 0042 amendment of 2026-12-28 lists' "$1/TEMPLATE.md" ||
        echo "TEMPLATE.md does not ask for the record of a hosted run"
    grep -qF 'Never anything that condition 8 of the ADR 0042 amendment of 2026-12-28 keeps out' "$1/TEMPLATE.md" ||
        echo "TEMPLATE.md does not keep a failing fuzz input out of the report"
    part "$guide" '### 4.21 ' | grep -qF 'what condition 8 of the ADR 0042 amendment of 2026-12-28 keeps out' ||
        echo "step 4.21 does not take a failing fuzz input out of the report"
    part "$guide" '### 4.21 ' | grep -qF "each file of the spike's folder and its file name" ||
        echo "step 4.21 does not cover every file that the pull request publishes"
    [ "$(part "$guide" '### 4.21 ' | grep -cF 'the message of every commit')" -eq 2 ] ||
        echo "step 4.21 does not clean and check the message of every commit"
    part "$guide" '### 4.20 ' |
        grep -qF 'for every attempt of it, a failed or cancelled one too, read the log, the annotations and the job summary' ||
        echo "step 4.20 does not read every public output of every attempt"
    part "$guide" '### 4.21 ' | grep -qF 'git log --format=raw origin/main..HEAD -p --cc' ||
        echo "step 4.21 does not read the changes of each commit, a merge commit included"
    part "$guide" '### 4.20 ' | grep -q 'First read\..*Then read the artifacts.*what each cache of the run held.*Only then delete the other artifacts' ||
        echo "step 4.20 deletes before it reads"
    grep -qF '**Place of each cell:**' "$1/TEMPLATE.md" || echo "TEMPLATE.md does not ask for the place of each cell"
    grep -qF '**What a hosted result leaves open:**' "$1/TEMPLATE.md" ||
        echo "TEMPLATE.md does not ask what a hosted result leaves open"
    for name in invalid.kexat.spike _kxspike _kxspike-parse _kxspike-courier; do
        part "$guide" '## 5. ' | grep -qE -- "-[pa] $name( |\$)" || echo "section 5 does not pass $name"
        grep -qF -- "\`$name\`" "$1/README.md" || echo "README.md does not name $name"
    done
    part "$guide" '### 4.21 ' | grep -qF '/bin/sh ./check-report.sh <spike> ~/Public/report ~/private-names.txt' ||
        echo "step 4.21 does not run the check of the report"
    # The owner fetches the scripts and compares them by this one command. The guide has the
    # values of the files beside it, and names the commit of main that holds those files.
    part "$guide" '## 2. ' | awk '/^```sh$/ { on = 1; next } on && /^```$/ { exit } on' > "$work/fetch"
    sed "s/^[0-9a-f]\\{64\\}  /<value>  /; s/^commit='[0-9a-f]\\{40\\}'\$/commit='<full commit>'/" "$work/fetch" > "$work/masked"
    cmp -s - "$work/masked" << 'END' || echo "section 2 fetches or compares the scripts in another way"
commit='<full commit>'
folder="$(mktemp -d "$HOME/kexat-scripts.XXXXXX")" && cd "$folder" &&
curl --proto '=https' -fsS --remote-name-all "https://raw.githubusercontent.com/quiet-node/kexat/$commit/experiments/{host.sh,verify-clean.sh,check-report.sh}" &&
shasum -a 256 -c << 'EOF'
<value>  host.sh
<value>  verify-clean.sh
<value>  check-report.sh
EOF
echo "exit status $?"
END
    # This test calls no git, so it cannot look into the commit. It names the commit a second
    # time instead, and the two places change together.
    grep -qx "commit='cc4740c196f08a26104fb7f8bdc4611c7bdf7a7c'" "$work/fetch" ||
        echo "section 2 does not name the commit that this test names: change both together, and only after the changed scripts are on main"
    # sha256sum and not the shasum of the guide: for this test, which runs in CI on
    # Linux, ADR 0054 admits only sha256sum.
    for script in host.sh verify-clean.sh check-report.sh; do
        value="$(sha256sum < "$here/$script")"
        grep -qx "${value%% *}  $script" "$work/fetch" || echo "section 2 does not hold the SHA-256 of $script"
    done
    part "$guide" '## 2. ' | grep -qF 'Only exit status 0 is accepted. With any other result, run none of the three scripts' ||
        echo "section 2 does not stop at a script that differs"
    # The run can have changed the first copies, so each check starts from fresh ones.
    for place in '### 4.21 :check-report.sh' '## 5. :verify-clean.sh'; do
        script="${place##*:}"
        part "$guide" "${place%:*}" | awk -v command="/bin/sh ./$script " '
            /fetched and compared after the run, as section 2 says; only exit status 0 is accepted there/ { compared = 1 }
            /^ *\/bin\/sh / && index($0, command) { started = 1; exit }
            END { exit !(compared && started) }' ||
            echo "$script is run without a look whether the run changed it"
    done
    grep -qF 'do not hold against a program that sets out to deceive' "$guide" ||
        echo "the guide does not state the limit of the comparisons"
    part "$guide" '### 4.21 ' | grep -qF 'git log --format=raw origin/main..HEAD' ||
        echo "step 4.21 does not read the raw commits"
    part "$guide" '### 4.21 ' | grep -qF 'is corrected before the push' ||
        echo "step 4.21 does not correct a commit before it is public"
    part "$guide" '### 4.21 ' | grep -qF 'for each encoded block, check' ||
        echo "step 4.21 does not have encoded data checked"
    part "$guide" '## 5. ' | tail -n 1 | grep -q 'has merged or is closed.*delete the private note' ||
        echo "the private note is not deleted as the last step"
    root='/Library/Application Support/KexatSpike'
    part "$guide" '## 5. ' | grep -qF -- "-r '$root'" || echo "section 5 does not pass the install root"
    grep -qF -- "\`$root/\`" "$1/README.md" || echo "README.md does not name the install root"
}

# Prints each fault of the guide in folder $1. The table rows must be numbered from
# 1 without a gap and have six filled cells; each row must have the step of the same
# number, with one Remove and one Check that hold text; and every row number that
# verify-clean.sh names must exist.
guide_faults() {
    awk '
        /^## / { section = $2 + 0; step = 0 }
        section == 3 && /^\| *[0-9]+ *\|/ {
            cells = split($0, cell, /\|/)
            rows++
            if (cell[2] + 0 != rows) print "row " cell[2] + 0 " stands where row " rows " belongs"
            if (cells != 8) print "row " rows " has " cells - 2 " cells, not 6"
            for (i = 2; i < cells; i++) if (cell[i] ~ /^ *$/) print "row " rows " has an empty cell"
            if (cell[4] !~ /^ *[HGC](, [HGC])* *$/) print "row " rows " does not name its runs as H, G or C"
        }
        section == 4 && /^### 4\.[0-9]+ / {
            split($2, part, ".")
            step = part[2] + 0
            steps++
            if (step != steps) print "step 4." step " stands where step 4." steps " belongs"
        }
        section == 4 && /^- \*\*Remove\.\*\* +[^ ]/ { removes[step]++ }
        section == 4 && /^- \*\*Check\.\*\* +[^ ]/ { checks[step]++ }
        END {
            if (!rows) print "no table row found"
            if (rows != steps) print rows + 0 " rows but " steps + 0 " steps"
            for (i = 1; i <= rows; i++) {
                if (removes[i] != 1) print "step 4." i " has " removes[i] + 0 " Remove parts, not 1"
                if (checks[i] != 1) print "step 4." i " has " checks[i] + 0 " Check parts, not 1"
            }
        }' "$1/CLEANUP.md" || echo "CLEANUP.md cannot be read"
    for n in $(sed -n 's/^manual .*(row \([0-9]*\)).*/\1/p' "$1/verify-clean.sh"); do
        grep -q "^| $n |" "$1/CLEANUP.md" || echo "verify-clean.sh names row $n, which the table lacks"
    done
    grep -q '^One line for each row of the table in experiments/CLEANUP.md section 3 ' "$1/TEMPLATE.md" ||
        echo "TEMPLATE.md does not ask for one line for each row of the table"
}

# The reports that were written before the guide had its order (#256).
reports='F2-S-5 F3-S3 F5-SP-1 F5-SP-6 QA-S-1 QA-S-5 TM-SP-27'

# The only wordings, as patterns of sed -E, with which a report may send its reader to the
# guide or tell the reader to delete a guest. Each becomes a mark.
link='\[CLEANUP\.md\]\(\.\./CLEANUP\.md\)'
allowed="
s:^\*\*Before step 1,\*\* the owner writes the private note that $link section 2 describes\.:<note>:
s:rows 1 to 4 of $link section 3 first, then (shut the guest down and delete it|delete the guest|(shut the scanner down and )?delete both guests) \(row 5\), then the other rows that name a guest run, and last its section 5\.:<order>:
s:^\*\*First,\*\* the owner finishes the cleanup of any other spike\: every row of $link section 3 that names its run, then section 5\.:<other>:
s:Do not delete the guest before that is done\.:<wait>:
s:For row 5, delete both guests in UTM, with their data\.:<row 5>:
/^- \*\*Cleanup done and verified:\*\*/s:the answer, the exit status of \`?verify-clean\.sh\`? and the table with one line per row, as (\[TEMPLATE\.md\]\(\.\./TEMPLATE\.md\)|experiments/TEMPLATE\.md) asks under \"Cleanup done and verified\":<field>:
"

# Prints each place where a report in folder $1 does not send its reader through the
# guide as the wordings above do, each in its place: the private note before step 1, the
# order of the guide in the last step, and what the reader fills in. The steps are numbered
# from 1 without a gap, and F3/S3, whose other steps name step 14, ends there. Any other line that
# names the guide or the template or speaks of the cleanup is a fault, and so are the usual
# ways to tell the reader to delete a guest.
report_faults() {
    for spike in $reports; do
        grep -E '<(note|order|other|wait|row 5|field)>' "$1/$spike/README.md" | sed "s/^/$spike: holds a mark of this test: /"
        sed -E "$allowed" "$1/$spike/README.md" > "$work/marked"
        case "$spike" in
        F3-S3) places=' note:first wait:13 order:14 end:14' ;;
        QA-S-1) places=' other:first note:first order:last row 5:last' ;;
        *) places=' note:first order:last' ;;
        esac
        found="$(part "$work/marked" '### Steps' | awk -v spike="$spike" '
            /^[0-9]+[a-z]?[.)]/ {
                step++
                if ($1 != (step ".")) labels = labels " label:" $1
            }
            {
                while (match($0, /<(note|order|other|wait|row 5)>/)) {
                    mark[++marks] = substr($0, RSTART + 1, RLENGTH - 2)
                    place[marks] = step
                    $0 = substr($0, RSTART + RLENGTH)
                }
            }
            END {
                for (i = 1; i <= marks; i++) {
                    where = place[i] ? place[i] : "first"
                    if (place[i] == step && spike != "F3-S3") where = "last"
                    printf " %s:%s", mark[i], where
                }
                if (spike == "F3-S3") printf " end:%s", step
                printf "%s", labels
            }')"
        [ "$found" = "$places" ] || echo "$spike: the wordings stand at$found, not at$places"
        [ "$(grep -cE '<(note|order|other|wait|row 5)>' "$work/marked")" = \
            "$(part "$work/marked" '### Steps' | grep -cE '<(note|order|other|wait|row 5)>')" ] ||
            echo "$spike: a wording stands outside the steps"
        grep -E '(CLEANUP|TEMPLATE)\.md' "$work/marked" | sed "s/^/$spike: names the guide or the template in another way: /"
        sed 's/admin-cleanup//g; s/^- \*\*Cleanup done and verified:\*\*//; s/[Cc]leans* up: <order>//
            s/^\*\*Bring the output out, then clean up\*\*//; s/^\*\*F\. Clean up (//' "$work/marked" |
            grep -iE 'clean(s|ed|ing)?[- ]?up' |
            sed "s/^/$spike: speaks of the cleanup in another way: /"
        grep -oiE '(^|[^a-z])(delete|remove|erase|discard) ((it|them)|([^.;:]*[^a-z])?(guests?|vms?|virtual machines?))([^a-z].*|$)' "$work/marked" |
            sed "s/^/$spike: deletes a guest in another way: /"
        grep -q '^- \*\*State of the Mac noted before the run:\*\*' "$work/marked" || echo "$spike: no line for the state of the Mac"
        grep -q '<field>' "$work/marked" || echo "$spike: the cleanup field does not ask what TEMPLATE.md asks"
    done
    [ "$(grep -c 'do rows 1 to 5 as step 14 says' "$1/F3-S3/README.md")" -eq 2 ] ||
        echo "F3-S3: a changed tree or a failed run does not lead to rows 1 to 5"
    grep -q '^| 5 | The guest, ' "$1/CLEANUP.md" || echo "row 5 of the guide, which the reports name, is not the guest"
    grep -qF 'Cleanup done and verified:' "$1/TEMPLATE.md" || echo "the template lacks the field that the reports name"
}

# Prints a fault if the text of the guide in folder $1 from the step "Publish" to the heading of
# section 5 is not the reviewed one. The value is the output of cksum.
publish_faults() {
    value="$(sed -n '/^- \*\*Publish\.\*\* /,/^## 5\. /p' "$1/CLEANUP.md" | cksum)"
    [ "$value" = '3098361619 4470' ] ||
        echo "the step Publish was changed. Read it again: the full check runs only in the test account; the checksum comes from there; nothing from experiments/ runs on the copy; nothing is published on a difference; and the command is tried before its first use on macOS. Then put the new value, $value, into this test in the same pull request"
}

# Prints a fault if the lines in folder $1 that hold the text check-report, in capital or small
# letters, are not exactly these, each in its file. The script may run only in the test account
# (PD-152), and a new line could tell a reader to run it elsewhere. So read a new or changed line for
# that before it is listed here. Three tests that name the script are left out by their paths. A name
# put together from parts or a wildcard is not found.
call_faults() {
    (cd "$1" && find . -type f ! -path ./test-check-report.sh ! -path ./test-verify-clean.sh \
        ! -path ./test-host.sh -exec grep -aiHF check-report {} + | LC_ALL=C sort) > "$work/named"
    cmp -s - "$work/named" << 'END' || { echo "the lines that name check-report are not the ones that this test lists:"; cat "$work/named"; }
./CLEANUP.md:  /bin/sh ./check-report.sh <spike> ~/Public/report ~/private-names.txt
./CLEANUP.md:curl --proto '=https' -fsS --remote-name-all "https://raw.githubusercontent.com/quiet-node/kexat/$commit/experiments/{host.sh,verify-clean.sh,check-report.sh}" &&
./CLEANUP.md:de1072cf1d036e2398fe5865823e1161af678087236c784e18fbd731ac5f4c05  check-report.sh
./README.md:  check-report.sh    read-only check of a report before it leaves the test account (CLEANUP.md step 4.21)
./README.md:  test-check-report.sh  test of that check
./check-report.sh:    echo "usage: check-report.sh <spike> <report folder> [<names file>]" >&2
./check-report.sh:#        check-report.sh <spike> <report folder>                 on the copy outside it
./check-report.sh:# Usage: check-report.sh <spike> <report folder> <names file>    in the test account
./host.sh:    own="$(printf '%s\n' 'exit status 0' 'exit status 1' "$here" "$here/host.sh" "$here/verify-clean.sh" "$here/check-report.sh" "$state_before" "$settings_before" "$names" "$HOME/Applications" "$utm_app" "$utm_app/Contents")"
END
}

# The rules on saving a failing input, on reading public logs and on what a report may record,
# word for word: the file, the heading of the part that holds the rule (- is the whole file),
# and the rule.
kept_rules() {
    cat << 'EOF'
CLEANUP.md|-|After the run, save each failing input as the start of section 4 says, then go through the table of section 3 from top to bottom
CLEANUP.md|-|Before a guest is deleted or set back to an earlier state, in the middle of a run too, save each failing input first, as the start of section 4 says.
CLEANUP.md|## 4. |**Save each failing input before the first removal.**
CLEANUP.md|## 4. |That is an input that ended in a crash, a trap, a hang, a cap violation, or growth of memory or open files.
CLEANUP.md|## 4. |Copy it from wherever it lies, such as the guest, the host, a drive or a cloud folder, with the corpus of its job, the crash text and the seed, but never a memory dump or a core file (PD-133).
CLEANUP.md|## 4. |Each failing input goes into a new folder of its own in the home of the test account, which nobody else can read:
CLEANUP.md|## 4. |`mkdir -m 700 ~/failing-input` if there is none yet, then `mkdir -m 700 ~/failing-input/<date>-<number>` with the next free number of that day.
CLEANUP.md|## 4. |No name in it holds `kexat`, because step 4.14 and `host.sh after` search for that.
CLEANUP.md|## 4. |Then raise it (rule 8) without showing it in public, and go on with the cleanup.
CLEANUP.md|## 4. |The folder is as private as the note of section 2, but it is not one of its files, and no step here deletes it: the owner does, once the defect counts as fixed.
CLEANUP.md|## 4. |Until then the input is not published.
CLEANUP.md|## 4. |The one exception is the pull request that fixes the defect, and only from the moment on which ADR 0054 allows that pull request to be opened (amendment on failing fuzz inputs).
CLEANUP.md|## 4. |On a Mac that is not the owner's, copy nothing: leave the guest as it is, stop and raise it (rule 8).
CLEANUP.md|## 4. |For a run on GitHub, step 4.20 names the place.
CLEANUP.md|### 4.5 |Never delete a guest, a clone or a snapshot that holds a failing input which is not saved yet (start of section 4).
CLEANUP.md|### 4.14 |Leave the folder `~/failing-input` where it is.
CLEANUP.md|### 4.14 |Apart from such a clone and the folder `~/failing-input`, the comparison,
CLEANUP.md|### 4.20 |**Remove.**
CLEANUP.md|### 4.20 |Everything that a run shows is public while the run exists, and "Run logs" in the table stands for all of it.
CLEANUP.md|### 4.20 |Work outside the test account, in this order, soon after the run ends, because an artifact goes by itself when its retention ends.
CLEANUP.md|### 4.20 |First read.
CLEANUP.md|### 4.20 |For each run of the spike, and for every attempt of it, a failed or cancelled one too, read the log, the annotations and the job summary (`gh run view <id> --attempt <n> --log`, and the page of the attempt), and note what "Recording" in the ADR 0042 amendment of 2026-12-28 asks for.
CLEANUP.md|### 4.20 |Then read the artifacts, and any test package or draft release, and list the caches (`gh cache list --limit 1000`).
CLEANUP.md|### 4.20 |A spike run may make no cache (condition 7), so find out from the workflow and the log what each cache of the run held, and raise it (rule 8); if that cannot be found out, treat the cache as one that held a secret.
CLEANUP.md|### 4.20 |If one of these holds a secret or anything else that condition 8 of that amendment keeps out, delete it and the whole run with its artifacts and caches at once, and raise it (rule 8).
CLEANUP.md|### 4.20 |Only a failing input, with the corpus of its job, the crash text and the seed, is saved privately first (PD-131), outside every repository and in a folder that only the person who reads the run can open.
CLEANUP.md|### 4.20 |Only then delete the other artifacts, once no later job of the chain needs them (the run page), the other caches of the run (`gh cache delete <id>`), and any test package or draft release.
CLEANUP.md|### 4.20 |A run that holds nothing of the kind stays, because the report links to it.
CLEANUP.md|### 4.20 |The report still lists a deleted run.
CLEANUP.md|### 4.20 |**Check.**
CLEANUP.md|### 4.20 |Every attempt of each run that stays was read and holds nothing of the kind, the artifacts were read before they were deleted, the content of each cache was found out before its deletion or, where nobody could find it out, the whole run was deleted, and the page of a deleted run no longer opens.
CLEANUP.md|### 4.20 |The page of each attempt lists no artifact, `gh cache list --limit 1000` shows no cache of the run, and the release page shows no test package and no draft release.
CLEANUP.md|### 4.20 |A public attestation cannot be removed; the report names it.
CLEANUP.md|### 4.21 |the message of every commit without its `Signed-off-by` line, which the reading before the push checks
CLEANUP.md|### 4.21 |The CI tests of spike code (PD-152) run for every pull request of this repository when it is opened, reopened, edited or pushed to, and for every push to `main`, and their logs are public too.
CLEANUP.md|### 4.21 |When they end, whoever started them reads the log, the annotations and the job summary of every attempt: always for a change of spike code, and for any other change when a job with these tests failed.
CLEANUP.md|### 4.21 |If one shows anything that this step takes out, a failing input is saved privately first (PD-131), as step 4.20 says, then the whole run is deleted with its artifacts and caches, and it is raised (rule 8).
CLEANUP.md|## 5. |but keep `~/failing-input` until the defect is fixed (PD-131)
TEMPLATE.md|-|A result from a guest on another person's Mac does this only once its repeat on the owner's Mac, inside a guest, is recorded here; until then the fact stays UNVERIFIED (second ADR 0042 amendment of 2026-12-28, rule 2)
TEMPLATE.md|-|- **Result:** `<pass, fail with the named fallback taken, or fail, stop and escalate (plan 2.1 "Outcome");
TEMPLATE.md|-|or "no result yet", which is not a pass, so work that the row gates does not start:
TEMPLATE.md|-|A pass beside an open timing part covers the other criteria only
TEMPLATE.md|-|only when every other criterion is met and at least one of these keeps the row open, each named here with what closes it:
TEMPLATE.md|-|the rule on guest values in experiments/README.md ("Where and how a spike runs")
TEMPLATE.md|-|a hosted value over the bound of F2/S-6 (55 seconds plus 1 second) or of SA/S-23 (one minute)
TEMPLATE.md|-|the bound that waits for PRD OQ-107
TEMPLATE.md|-|a Linux cell that "Choosing the place" keeps open, because it got no machine or because SA/S-32 has not passed what the cell needs
TEMPLATE.md|-|a failing input that a fuzz run on a hosted machine lost with the machine and that the search on the owner's Mac did not find
TEMPLATE.md|-|a hosted run that broke a condition of the ADR 0042 amendment of 2026-12-28, and so gives no pass
TEMPLATE.md|-|a folder that a scan could not search (ADR 0042, both amendments of 2026-12-28)
TEMPLATE.md|-|or another rule of ADR 0042, of the plan row or of this report that keeps the row open, such as a case that cannot run or an inconclusive clause.
TEMPLATE.md|-|A run that found a failing input is a fail, unless a criterion asks for such an input (SA/S-28, QA/S-2) or the input was lost in that way.
EOF
}

# Prints each of these rules that is missing in the guide in folder $1.
kept_faults() {
    kept_rules | while IFS='|' read -r file start words; do
        if [ "$start" = - ]; then cat "$1/$file"; else part "$1/$file" "$start"; fi > "$work/part"
        grep -qF -- "$words" "$work/part" || echo "$file does not hold the rule: $words"
    done
}

# Takes each of these rules out of a copy of the guide, one at a time. kept_faults has to name it.
expect_kept() {
    mkdir -p "$work/kept"
    kept_rules > "$work/rules"
    while IFS='|' read -r file start words; do
        cp "$here/CLEANUP.md" "$here/TEMPLATE.md" "$work/kept/"
        words="$words" awk '{
            at = index($0, ENVIRON["words"])
            if (at) $0 = substr($0, 1, at - 1) substr($0, at + length(ENVIRON["words"]))
            print
        }' "$here/$file" > "$work/kept/$file"
        if kept_faults "$work/kept" | grep -qxF -- "$file does not hold the rule: $words"; then
            echo "ok: $file without this rule is refused: $words"
        else
            echo "FAILED: $file without this rule is accepted: $words"
            failures=1
        fi
    done < "$work/rules"
}

# $1 is a label, $2 a sed script that breaks the file $3 of a copy of the guide, $4 the check that
# has to refuse it. Without $4, one of the checks of the whole guide has to.
expect_fault() {
    mkdir -p "$work/guide"
    cp "$here/CLEANUP.md" "$here/TEMPLATE.md" "$here/README.md" "$here/host.sh" "$here/verify-clean.sh" "$here/check-report.sh" "$work/guide/"
    for spike in $reports; do
        mkdir -p "$work/guide/$spike"
        cp "$here/$spike/README.md" "$work/guide/$spike/"
    done
    sed "$2" "$here/$3" > "$work/guide/$3"
    if [ -n "$(for check in ${4:-guide_faults repair_faults report_faults}; do "$check" "$work/guide" 2>&1; done)" ]; then
        echo "ok: a guide with $1 is refused"
    else
        echo "FAILED: a guide with $1 is accepted"
        failures=1
    fi
}

faults="$(guide_faults "$here" 2>&1; repair_faults "$here" 2>&1; report_faults "$here" 2>&1; kept_faults "$here" 2>&1; publish_faults "$here" 2>&1; call_faults "$here" 2>&1)"
if [ -z "$faults" ]; then
    echo "ok: rows, steps, script, template and reports belong together, and no repaired fault is back"
    expect_fault "a missing row" '/^| 7 |/d' CLEANUP.md
    expect_fault "a missing last row" '/^| 21 |/d' CLEANUP.md
    expect_fault "an empty cell" 's/^\(| 9 |.*|\)[^|]*|$/\1 |/' CLEANUP.md
    expect_fault "a missing step" '/^### 4\.15 /,/^### 4\.16 /{/^### 4\.16 /!d;}' CLEANUP.md
    expect_fault "a missing removal" '/^### 4\.8 /,/^### 4\.9 /{/Remove\./d;}' CLEANUP.md
    expect_fault "a missing check" '/^### 4\.8 /,/^### 4\.9 /{/Check\./d;}' CLEANUP.md
    expect_fault "a row number that does not exist" 's/(row 13)/(row 99)/' verify-clean.sh
    expect_fault "a template that asks for no rows" '/^One line for each row/d' TEMPLATE.md
    expect_fault "keychain items of guest runs left out" '/^| 6 |/s/ H, G / H /' CLEANUP.md
    expect_fault "the clipboard left out" 's/pbcopy//' CLEANUP.md
    expect_fault "app folders removed with a plain rm" 's/rm -R /rm /' CLEANUP.md
    expect_fault "an open question about dumps" 's/PD-133/OQ-105/' CLEANUP.md
    expect_fault "an end check by the administrator" 's/check script in the test account/check script as the administrator/' CLEANUP.md
    expect_fault "an early timing part on the host" 's/and, once the release candidate exists, the timing parts/and the timing parts/' README.md
    expect_fault "a template without the record of a hosted run" 's/everything that "Recording" in/what/' TEMPLATE.md
    expect_fault "a template that lets a failing input in" 's/Never anything that condition 8/Anything that condition 8/' TEMPLATE.md
    expect_fault "a template that allows \"not applicable\"" 's/ and no "not applicable"//' TEMPLATE.md
    expect_fault "a check of the report that the run can have changed" '/^### 4\.21 /,/^## 5/s/fetched and compared after the run/fetched before the run/' CLEANUP.md
    expect_fault "an end check that the run can have changed" '/^## 5\. /,$s/fetched and compared after the run/fetched before the run/' CLEANUP.md
    expect_fault "a comparison with any result" 's/only exit status 0 is accepted/look at the exit status/' CLEANUP.md
    expect_fault "a last check that lets a failing input through" 's/what condition 8 of the ADR 0042/what the ADR 0042/' CLEANUP.md
    expect_fault "a last check of the report alone" "s/each file of the spike's folder and its file name/each report/" CLEANUP.md
    expect_fault "a last check of one commit" 's/the message of every commit, and the title/the commit title, and the title/' CLEANUP.md
    expect_fault "commits whose changes nobody reads" 's/origin\/main..HEAD -p --cc/origin\/main..HEAD/' CLEANUP.md
    expect_fault "a merge commit whose changes nobody reads" 's/HEAD -p --cc/HEAD -p/' CLEANUP.md
    expect_fault "a cache that nobody looks into" 's/what each cache of the run held/each cache of the run/' CLEANUP.md
    expect_kept
    expect_fault "a run whose annotations nobody reads" 's/read the log, the annotations and the job summary/read the log/' CLEANUP.md
    expect_fault "a run whose first attempt nobody reads" 's/, and for every attempt of it, a failed or cancelled one too,/,/' CLEANUP.md
    expect_fault "artifacts that go unread" 's/Then read the artifacts/Then delete the artifacts/' CLEANUP.md
    expect_fault "a template without the place of a cell" '/^- \*\*Place of each cell:/d' TEMPLATE.md
    expect_fault "a template that is silent on a hosted result" '/^- \*\*What a hosted result leaves open:/d' TEMPLATE.md
    expect_fault "a script that differs and is run" 's/^Only exit status 0 is accepted/Look at the exit status/' CLEANUP.md
    for script in host.sh verify-clean.sh check-report.sh; do
        expect_fault "an old value of $script" "/^[0-9a-f]\\{64\\}  $script\$/s/^......../00000000/" CLEANUP.md
    done
    expect_fault "scripts of a branch and not of a commit" "s/^commit='.*/commit='main'/" CLEANUP.md
    expect_fault "scripts with no commit" "/^commit='/d" CLEANUP.md
    expect_fault "a commit that is not filled in" "s/^commit='.*/commit='<commit>'/" CLEANUP.md
    expect_fault "scripts of another commit" "s/^commit='.*/commit='0000000000000000000000000000000000000000'/" CLEANUP.md
    expect_fault "scripts that are fetched and not compared" '/^shasum -a 256 -c /s/ -c / /' CLEANUP.md
    expect_fault "a comparison without its limit" 's/do not hold against a program/hold against a program/' CLEANUP.md
    expect_fault "a report that is not checked" 's/check-report\.sh <spike> ~/cat ~/' CLEANUP.md
    expect_fault "a step Publish with the checksum of the copy" 's/that the script printed in the test account/of the copy/' CLEANUP.md publish_faults
    expect_fault "a run of the check of the report on the copy" 's/^1\. After a host run/1. Run `"experiments\/check-report.sh" "<spike>" "<copy>"`. After a host run/' CLEANUP.md call_faults
    expect_fault "a pipe directly after the name of the check of the report" 's/^1\. After a host run/1. Run `cat experiments\/check-report.sh|sh -s "<spike>" "<copy>"`. After a host run/' CLEANUP.md call_faults
    expect_fault "a check of the report that a shell reads as its input" 's/^1\. After a host run/1. Run `sh -s "<spike>" "<copy>" < experiments\/check-report.sh`. After a host run/' CLEANUP.md call_faults
    expect_fault "a run of the check of the report beside the text of a listed line" 's/^1\. After a host run/1. Run `own="$(printf x)"; sh check-report.sh "<spike>" "<copy>"`. After a host run/' CLEANUP.md call_faults
    expect_fault "a check of the report from a quoted path with a space" 's/^1\. After a host run/1. Run `sh -s "<spike>" "<copy>" < "\/Users\/<test account>\/experiments\/check-report.sh"`. After a host run/' CLEANUP.md call_faults
    expect_fault "a check of the report from a folder in a variable" 's/^1\. After a host run/1. Run `sh -s "<spike>" "<copy>" < "$folder"\/check-report.sh`. After a host run/' CLEANUP.md call_faults
    expect_fault "the text of the check of the report as a command" 's/^1\. After a host run/1. Run `sh -c "$(cat check-report.sh)" sh "<spike>" "<copy>"`. After a host run/' CLEANUP.md call_faults
    expect_fault "the name of the check of the report in capital letters" 's/^1\. After a host run/1. Run `sh .\/Check-Report.sh "<spike>" "<copy>"`. After a host run/' CLEANUP.md call_faults
    expect_fault "a listed line in another file" '1s|.*|  /bin/sh ./check-report.sh <spike> ~/Public/report ~/private-names.txt|' TEMPLATE.md call_faults
    expect_fault "commits that nobody reads" 's/git log --format=raw/git log --oneline/' CLEANUP.md
    expect_fault "a commit corrected after it is public" 's/corrected before the push/corrected later/' CLEANUP.md
    expect_fault "encoded data that nobody checks" 's/for each encoded block, check/look/' CLEANUP.md
    expect_fault "a private note deleted before the merge" 's/when the pull request has merged or is closed/when the report is written/' CLEANUP.md
    expect_fault "another role account in the README" 's/_kxspike-courier/_kxspike-other/' README.md
    for spike in $reports; do
        expect_fault "a last step of $spike that only deletes the guest" 's/^\([0-9]*\. .*\)rows 1 to 4 of .* its section 5\./\1the guest is deleted./' "$spike/README.md"
    done
    expect_fault "a report without the private note" '/^\*\*Before step 1,/d' F5-SP-1/README.md
    expect_fault "a report with the private note after step 1" '/^\*\*Before step 1,/{h;d;};/^1\. /G' F5-SP-1/README.md
    expect_fault "a last step without the rows after the deletion" 's/, then the other rows that name a guest run//' TM-SP-27/README.md
    expect_fault "a report that deletes an older guest at once" 's/^- \*\*Guests:\*\* .*/- Delete any other spike guest first./' QA-S-1/README.md
    expect_fault "a report that calls the deletion the cleanup" 's/removes only what the run made inside it/is the whole cleanup/' F5-SP-6/README.md
    expect_fault "a report that calls the deletion all the cleanup" 's/^1\. /1. Deleting the guest is all the cleanup you need. /' F5-SP-6/README.md
    expect_fault "a report that keeps another spike's leftovers" 's/^\*\*First,\*\* .*/**First,** do rows 1 to 4 for any other spike, then delete its guest./' QA-S-1/README.md
    expect_fault "another spike's cleanup after the new private note" '/^\*\*First,/{h;d;};/^\*\*Before step 1,/G' QA-S-1/README.md
    expect_fault "a deletion in the first step" 's/^1\. /1. Shut the guest down and delete it. /' F5-SP-6/README.md
    expect_fault "an allowed deletion in the first step" 's/^1\. /1. For row 5, delete both guests in UTM, with their data. /' QA-S-5/README.md
    expect_fault "an allowed deletion before the steps" '1s/$/ For row 5, delete both guests in UTM, with their data./' QA-S-5/README.md
    expect_fault "a deletion of \"your guest\"" 's/^1\. /1. Delete your guest now. /' F5-SP-6/README.md
    expect_fault "a deletion of a VM" 's/^1\. /1. Then erase both VMs. /' QA-S-5/README.md
    expect_fault "a deletion called the clean-up" 's/^1\. /1. Deleting the guest is all the clean-up you need. /' F5-SP-6/README.md
    expect_fault "a deletion that cleans up" 's/^1\. /1. Deleting the guest cleans up. /' F5-SP-6/README.md
    expect_fault "a removal in the first step" 's/^1\. /1. Remove the guest now. /' F5-SP-6/README.md
    expect_fault "a deletion after the order of the guide" 's/do not repeat the run in this guest\./delete the guest (2 minutes)./' F5-SP-1/README.md
    expect_fault "another form of the link to the guide" 's:^1\. :1. Follow [the guide][g], [g]\: ../CLEANUP.md. :' F5-SP-6/README.md
    expect_fault "a mark of the test in place of the wording" 's/^\*\*Before step 1,.*/<note>/' F5-SP-6/README.md
    expect_fault "a link to the template that opens the guide" 's:(\.\./TEMPLATE\.md):(../CLEANUP.md):' TM-SP-27/README.md
    expect_fault "a link to the guide that opens the template" '/rows 1 to 4/s:(\.\./CLEANUP\.md):(../TEMPLATE.md):' QA-S-5/README.md
    expect_fault "a private note in another section" '/^\*\*Before step 1,/s/section 2/section 3/' F2-S-5/README.md
    expect_fault "an end check in another section" 's/and last its section 5/and last its section 4/' F5-SP-1/README.md
    expect_fault "another row for the guest" 's/^| 5 | The guest, /| 5 | The disk, /' CLEANUP.md
    expect_fault "a run step after the cleanup step" '/^14\. /{p;s/^14\. .*/15. Start the run again in this guest./;}' F3-S3/README.md
    expect_fault "a cleanup step that is not step 14" 's/^14\. /15. /' F3-S3/README.md
    expect_fault "a run step 14a after the cleanup step" '/^14\. /{p;s/^14\. .*/14a. Start the run again in this guest./;}' F3-S3/README.md
    expect_fault "a run step with a bracket after the cleanup step" '/^10\. /{p;s/^10\. .*/11) Start the run again in this guest./;}' F5-SP-1/README.md
    expect_fault "a failed run that only takes a new guest" '/^After any FAIL/s/do rows 1 to 5 as step 14 says, and //' F3-S3/README.md
    expect_fault "a report without the state of the Mac" '/State of the Mac noted/d' QA-S-5/README.md
    expect_fault "a cleanup field that asks for a yes" 's/^\(- \*\*Cleanup done and verified:\*\*\).*/\1 yes/' F3-S3/README.md
else
    echo "FAILED: the parts of the guide do not belong together"
    printf '%s\n' "$faults" | sed 's/^/    /'
    failures=1
fi
exit "$failures"

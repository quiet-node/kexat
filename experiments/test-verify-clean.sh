#!/bin/sh
# Test of the cleanup guide. It runs verify-clean.sh with stand-ins for the macOS
# commands it calls, and checks that the table of CLEANUP.md, its steps, the row
# numbers in verify-clean.sh and the evidence field of TEMPLATE.md belong together,
# that the repaired faults of the guide stay repaired, and that the command of step
# 4.21 finds a private name wherever a push would publish it.
# Whether the table names every place, and whether a step works on a Mac, is for a
# reader. It needs only a POSIX shell with mktemp and git, no root, and changes
# nothing outside its temporary folder. On a Mac verify-clean.sh still lists the names in the real
# /Library folders, so a spike file that was left there makes the first case fail.
set -eu
here="$(cd "$(dirname "$0")" && pwd)"
work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT
mkdir -p "$work/bin" "$work/home/Library/LaunchAgents"

# Only the throwaway repositories of this test may be reached, also when it is started
# from a git hook, and no setting of the caller may change what git prints.
unset $(git rev-parse --local-env-vars)
export GIT_CONFIG_GLOBAL=/dev/null GIT_CONFIG_NOSYSTEM=1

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
# as fixed words show it, and each spike name that README.md and section 5 do not share.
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
    for name in invalid.kexat.spike _kxspike _kxspike-parse _kxspike-courier; do
        part "$guide" '## 5. ' | grep -qE -- "-[pa] $name( |\$)" || echo "section 5 does not pass $name"
        grep -qF -- "\`$name\`" "$1/README.md" || echo "README.md does not name $name"
    done
    for file in CLEANUP.md TEMPLATE.md; do
        grep -qF 'yes, except the GitHub login' "$1/$file" || echo "$file does not name the answer of row 1"
    done
    part "$guide" '## 5. ' | grep -qF 'whatever the answers are, end the GitHub login' ||
        echo "a cleanup with an answer no does not end the GitHub login"
    for place in Sessions 'personal access tokens' 'authorized apps' 'SSH and GPG keys' 'Keychain Access'; do
        part "$guide" '## 5. ' | grep -qF "$place" || echo "the end of the GitHub login leaves out: $place"
    done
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

# $1 is a label, $2 a sed script that breaks the file $3 of a copy of the guide.
expect_fault() {
    mkdir -p "$work/guide"
    cp "$here/CLEANUP.md" "$here/TEMPLATE.md" "$here/README.md" "$here/verify-clean.sh" "$work/guide/"
    sed "$2" "$here/$3" > "$work/guide/$3"
    if [ -n "$(guide_faults "$work/guide" 2>&1; repair_faults "$work/guide" 2>&1)" ]; then
        echo "ok: a guide with $1 is refused"
    else
        echo "FAILED: a guide with $1 is accepted"
        failures=1
    fi
}

faults="$(guide_faults "$here" 2>&1; repair_faults "$here" 2>&1)"
if [ -z "$faults" ]; then
    echo "ok: rows, steps, script and template belong together, and no repaired fault is back"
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
    expect_fault "a template that allows \"not applicable\"" 's/ and no "not applicable"//' TEMPLATE.md
    expect_fault "another role account in the README" 's/_kxspike-courier/_kxspike-other/' README.md
else
    echo "FAILED: the parts of the guide do not belong together"
    printf '%s\n' "$faults" | sed 's/^/    /'
    failures=1
fi

# Runs the command of step 4.21 in a clone of a small repository. $1 is a label, $2
# changes the clone, $3 says whether the output must show a line with a private name.
leak_command="$(part "$here/CLEANUP.md" '### 4.21 ' | awk '/```/ { on = /```sh/; next } on' |
    sed 's/<file with the title and text>/..\/pr.txt/')"
leaks="$work/leaks"

# Commits everything in the current folder; $1 is the message, $2 the author, $3 the committer.
save() {
    git add -A
    GIT_AUTHOR_NAME="${2:-Public}" GIT_AUTHOR_EMAIL=public@example.invalid \
        GIT_COMMITTER_NAME="${3:-Public}" GIT_COMMITTER_EMAIL=public@example.invalid \
        git commit -q --allow-empty -m "$1"
}

expect_leak() {
    rm -rf "$leaks"
    mkdir -p "$leaks/public"
    printf '%s\n' 'José Privatename' 'Müller' 'Desk 27" iMac' '李雷' secretacct > "$leaks/private-names.txt"
    echo "title and text" > "$leaks/pr.txt"
    hits="$(
        cd "$leaks/public" && git init -q -b main && save "docs: start" &&
            git clone -q "$leaks/public" "$leaks/clone" 2>/dev/null &&
            cd "$leaks/clone" && git checkout -q -b docs/1-report && eval "$2" >&2 &&
            { HOME="$leaks" sh -c "$leak_command" 2>&1 || true; }
    )" || hits='the command could not be run'
    case "$hits" in
        *fatal:* | *error:*) shown=failed ;;
        *Privatename* | *[Ss]ecret[Aa]cct* | *M*ller* | *Desk*iMac* | *"ran as M-fM-^]M-^N"*) shown=yes ;;
        '') shown=no ;;
        *) shown=hidden ;;
    esac
    if [ "$shown" = "$3" ]; then
        echo "ok: step 4.21 with $1"
    else
        echo "FAILED: step 4.21 with $1: private name shown: $shown, expected: $3"
        printf '%s\n' "$hits" | sed 's/^/    /'
        failures=1
    fi
}
expect_leak "no private name" 'echo clean > report.md; save "docs: report"' no
expect_leak "a name in a file" 'echo "ran as SecretAcct" > report.md; save "docs: report"' yes
expect_leak "a name that a later commit removes" \
    'echo secretacct > report.md; save "docs: report"; echo clean > report.md; save "docs: clean"' yes
expect_leak "a name in a commit message" 'save "docs: run as secretacct"' yes
expect_leak "a name as the author" 'save "docs: report" secretacct' yes
expect_leak "a name as the committer" 'save "docs: report" Public secretacct' yes
expect_leak "a name after a picture" \
    'printf "PNG\\000\\001data\\n" > a.png; echo secretacct > report.md; save "docs: report"' yes
expect_leak "a name inside a picture" 'printf "PNG\\000\\001 secretacct\\n" > a.png; save "docs: report"' yes
expect_leak "a name with an accent as a file name" 'echo x > "José Privatename.txt"; save "docs: report"' yes
expect_leak "a name with a quotation mark as a file name" 'echo x > "Desk 27\" iMac.txt"; save "docs: report"' yes
expect_leak "a name with an accent stored as a separate character" \
    'printf "ran as Mu\\314\\210ller\\n" > report.md; save "docs: report"' yes
expect_leak "a name in UTF-16 text" \
    'printf "\\377\\376M\\000\\374\\000l\\000l\\000e\\000r\\000" > report.txt; save "docs: report"' yes
expect_leak "a name in another script" 'echo "ran as 李雷" > report.md; save "docs: report"' yes
expect_leak "a name that a mailmap replaces" \
    'echo "Public <public@example.invalid> secretacct <public@example.invalid>" > ../map
    git config mailmap.file "$PWD/../map"; save "docs: report" secretacct' yes
expect_leak "a name that a text converter replaces" \
    'echo "* diff=hide" > .git/info/attributes; git config diff.hide.textconv "echo hidden #"
    echo secretacct > report.md; save "docs: report"' yes
expect_leak "a name that only a merge brought in and a later commit removes" \
    'git checkout -q -b side; echo side > side.md; save "docs: side"; git checkout -q docs/1-report
    echo report > report.md; save "docs: report"
    git -c user.name=Public -c user.email=public@example.invalid merge -q --no-commit side; echo secretacct > side.md
    save "docs: merge"; echo clean > side.md; save "docs: clean"' yes
expect_leak "a name in the branch name" 'git checkout -q -b docs/2-secretacct' yes
expect_leak "a name in the pull request text" 'echo "run by secretacct" > ../pr.txt' yes
exit "$failures"

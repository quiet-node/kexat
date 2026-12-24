#!/bin/sh
# Test of the cleanup guide. It runs verify-clean.sh with stand-ins for the macOS
# commands it calls, and checks that the table of CLEANUP.md, its steps, the row
# numbers in verify-clean.sh and the evidence field of TEMPLATE.md belong together.
# Whether the table names every place, and whether a step works, is for a reader.
# It needs only a POSIX shell with mktemp, no root, and changes nothing outside its
# temporary folder. On a Mac verify-clean.sh still lists the names in the real
# /Library folders, so a spike file that was left there makes the first case fail.
set -eu
here="$(cd "$(dirname "$0")" && pwd)"
work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT
mkdir "$work/bin" "$work/home"

stub() {
    { echo '#!/bin/sh'; cat; } > "$work/bin/$1"
    chmod +x "$work/bin/$1"
}
stub launchctl <<'EOF'
echo "nothing here"
EOF
stub pkgutil <<'EOF'
echo "com.apple.pkg.Core"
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
# $1 is a label, $2 the listing of ps, $3 the exit status that must follow.
expect() {
    printf '%s\n' "$2" > "$work/ps.txt"
    status=0
    PS_LISTING="$work/ps.txt" HOME="$work/home" PATH="$work/bin:$PATH" \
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
    cp "$here/CLEANUP.md" "$here/TEMPLATE.md" "$here/verify-clean.sh" "$work/guide/"
    sed "$2" "$here/$3" > "$work/guide/$3"
    if [ -n "$(guide_faults "$work/guide" 2>&1)" ]; then
        echo "ok: a guide with $1 is refused"
    else
        echo "FAILED: a guide with $1 is accepted"
        failures=1
    fi
}

faults="$(guide_faults "$here" 2>&1)"
if [ -z "$faults" ]; then
    echo "ok: rows, steps, script and template belong together"
    expect_fault "a missing row" '/^| 7 |/d' CLEANUP.md
    expect_fault "a missing last row" '/^| 21 |/d' CLEANUP.md
    expect_fault "an empty cell" 's/^\(| 9 |.*|\)[^|]*|$/\1 |/' CLEANUP.md
    expect_fault "a missing step" '/^### 4\.15 /,/^### 4\.16 /{/^### 4\.16 /!d;}' CLEANUP.md
    expect_fault "a missing removal" '/^### 4\.8 /,/^### 4\.9 /{/Remove\./d;}' CLEANUP.md
    expect_fault "a missing check" '/^### 4\.8 /,/^### 4\.9 /{/Check\./d;}' CLEANUP.md
    expect_fault "a row number that does not exist" 's/(row 13)/(row 99)/' verify-clean.sh
    expect_fault "a template that asks for no rows" '/^One line for each row/d' TEMPLATE.md
else
    echo "FAILED: the parts of the guide do not belong together"
    printf '%s\n' "$faults" | sed 's/^/    /'
    failures=1
fi
exit "$failures"

#!/bin/bash
# Checks derive-identity.py, scan-disk.py and parts of the shell scripts with stub programs, as an ordinary user, in a temporary folder.
# It builds nothing, calls no Go tool and needs no guest: ./test-scripts.sh
# Every key here is synthetic.
# shellcheck disable=SC2016,SC2319 # quoted patterns are literal; $? is the status of the test just above
set -u
cd "$(dirname "$0")" || exit 2
tmp=$(mktemp -d) || exit 2
trap 'rm -rf "$tmp"' EXIT
python=$(command -v python3) || exit 2
failures=0

check() { # description, status of the test
    if [ "$2" = 0 ]; then
        echo "ok: $1"
    else
        echo "FAILED: $1"
        failures=$((failures + 1))
    fi
}

stub() { # path, body
    printf '#!/bin/sh\n%s\n' "$2" >"$1"
    chmod +x "$1"
}

lines() { # file, start of the first line, start of the line after the last. Prints nothing when that line is missing.
    awk -v first="$2" -v after="$3" 'index($0, first) == 1 { on = 1 } on && index($0, after) == 1 { found = 1; exit }
        on { text = text $0 "\n" } END { if (found) printf "%s", text }' "$1"
}

function_of() { # file, name
    sed -n "/^$2() {/,/^}/p" "$1"
}

# ---- How derive-identity.py reads a typed key (ADR 0016 amendment of 2026-12-22, Proposed) ----
derived() { # text, as printf reads it
    # shellcheck disable=SC2059 # the text holds escapes
    printf "$1\n" | "$python" -I -B derive-identity.py --labels raw --emit check 2>/dev/null
}
CANONICAL=0123456789ABCDEFGHJKMNPQRS
same_key() { # what is typed, text, canonical key
    local wanted
    wanted=$(derived "$3")
    [ "${#wanted}" -gt 64 ] && [ "$(derived "$2")" = "$wanted" ]
    check "derive-identity.py reads $1" $?
}
no_key() { # what is typed, text
    [ -z "$(derived "$2")" ]
    check "derive-identity.py refuses $1" $?
}
hyphens=--------------------------------------
same_key 'dash-separated groups' 01234-56789-ABCDE-FGHJK-MNPQRS "$CANONICAL"
same_key 'lower case' 0123456789abcdefghjkmnpqrs "$CANONICAL"
same_key 'O, I and L in either case' OoIiLl-6789ABCDEFGHJKMNPQRS 0011116789ABCDEFGHJKMNPQRS
same_key 'a text of 64 bytes' "$CANONICAL$hyphens" "$CANONICAL"
no_key 'a text of 65 bytes' "$CANONICAL$hyphens-"
no_key 'a longer text that starts with a whole key' "$CANONICAL$hyphens--$CANONICAL"
no_key '25 symbols' 0123456789ABCDEFGHJKMNPQR
no_key '27 symbols' "${CANONICAL}T"
no_key 'an empty line' ''
no_key 'U' 0123456789ABCDEFGHJKMNPQRU
no_key 'lower-case u' 0123456789ABCDEFGHJKMNPQRu
no_key 'spaces between groups' '01234 56789 ABCDE FGHJK MNPQRS'
no_key 'a space at the end' "$CANONICAL "
no_key 'a tab' "$CANONICAL\\t"
no_key 'a carriage return' "$CANONICAL\\r"
no_key 'an en dash' '0123456789\342\200\223ABCDEFGHJKMNPQRS'
no_key 'a dotless i' '\304\261123456789ABCDEFGHJKMNPQRS'
no_key 'a long s' '0123456789ABCDEFGHJKMNPQR\305\277'

# ---- What scan-disk.py counts as unreadable ----
# A start time in the future makes every file older than the run.
scan_key=synthetic-key-0123456789
scan="$tmp/scan"
mkdir -p "$scan/locked/below" "$scan/plain" "$tmp/linked"
echo "$scan_key" >"$scan/locked/below/key.txt"
echo old >"$scan/plain/closed.txt"
echo "$scan_key" >"$tmp/linked/target.txt"
ln -s "$tmp/linked/target.txt" "$tmp/linked/history"
chmod 311 "$scan/locked"
chmod 000 "$scan/plain/closed.txt"
later=$(($(date +%s) + 3600))
scanned() { # what is scanned, words of the last line, start time, path, record of an earlier scan
    printf 'synthetic-canary-0123456789\n%s\n' "$scan_key" | "$python" -I -B scan-disk.py "$3" "${5-/dev/null}" "$4" >"$tmp/said.txt" 2>&1
    tail -n 1 "$tmp/said.txt" | grep -q "$2"
    check "scan-disk.py: $1" $?
}
scanned 'a folder that cannot be listed counts, although it is older' 'secret=0 unreadable=1$' "$later" "$scan/locked"
scanned 'a file that cannot be read counts when it changed after the start' 'secret=0 unreadable=1$' 0 "$scan/plain"
scanned 'a file that cannot be read does not count when it is older' 'secret=0 unreadable=0$' "$later" "$scan/plain"
scanned 'a path given as a symbolic link is read' 'secret=1 unreadable=0$' "$later" "$tmp/linked/history"
scanned 'a missing path is skipped' 'files=0 unsearched=0 canary=0 secret=0 unreadable=0$' 0 "$tmp/missing"
scanned 'an empty path stops the scan' '^scan-disk: a path is empty$' 0 ''
scanned 'the record of an earlier scan holds a folder and a file' 'secret=0 unreadable=2$' 0 "$scan"
cp "$tmp/said.txt" "$tmp/record.txt"
scanned 'a folder in the record is counted apart' 'unsearched=1 canary=0 secret=0 unreadable=0$' "$later" "$scan" "$tmp/record.txt"
scanned 'a file in the record still counts' 'secret=0 unreadable=1$' 0 "$scan/plain" "$tmp/record.txt"
mkdir -m 311 "$scan/plain/new"
scanned 'a folder that is not in the record counts' 'unsearched=1 canary=0 secret=0 unreadable=1$' "$later" "$scan" "$tmp/record.txt"
scanned 'a missing record stops the scan' '^FileNotFoundError' 0 "$scan/plain" "$tmp/missing"
chmod 700 "$scan/locked" "$scan/plain/new"
# The scan ends right after its first file, as a signal would end it: nothing is written at the exit.
printf 'synthetic-canary-0123456789\n%s\n' "$scan_key" | "$python" -I -B -c 'import os, runpy, sys
os.walk = lambda *_, **__: os._exit(9)
sys.argv = sys.argv[1:]
runpy.run_path(sys.argv[0], run_name="__main__")' scan-disk.py 0 /dev/null "$tmp/linked/target.txt" >"$tmp/said.txt" 2>&1
[ $? = 9 ] && grep -q '^key material found in:' "$tmp/said.txt"
check "scan-disk.py: a key that was found is reported, although the scan is killed" $?

# ---- The refusals at the start of each script ----
# Only the lines before the first real step run, then an exit. They find no command outside bin/.
mkdir "$tmp/bin"
stub "$tmp/bin/sysctl" 'if [ "$*" = "-n kern.hv_vmm_present" ]; then echo "$GUEST"; fi'
stub "$tmp/bin/id" 'if [ "$*" = -u ]; then echo "$USER_ID"; fi'
stub "$tmp/bin/sw_vers" ''
stub "$tmp/bin/csrutil" ''
stub "$tmp/bin/xcode-select" 'exit "$NO_TOOLS"'
{ cat lib.sh; printf 'PATH=%s\n' "$tmp/bin"; } >"$tmp/lib.sh"
opening() { # script, start of its first real step
    { lines "$1" '#!' "$2"; printf 'echo STARTED\nexit 0\n'; } >"$tmp/$1"
    grep -qF '. "$HERE/lib.sh"' "$tmp/$1"
    check "$1 reads lib.sh before its first real step: $2" $?
}
starts() { # script. The variables below change one part of the allowed environment.
    GUEST="${GUEST-1}" USER_ID="${USER_ID-501}" NO_TOOLS="${NO_TOOLS-0}" /bin/bash "$tmp/$1" >"$tmp/said.txt" 2>&1
    grep -q STARTED "$tmp/said.txt"
}
refuses() { # what is wrong, words of the refusal, script
    ! starts "$3" && grep -q "^INCONCLUSIVE | setup | $2" "$tmp/said.txt"
    check "$3 refuses to start: $1" $?
}
opening build.sh TOOLS=
opening run.sh new_output
opening write-vectors.sh new_output
for script in build.sh run.sh write-vectors.sh; do
    starts "$script"
    check "$script starts in the allowed environment" $?
    GUEST=0 refuses 'not a virtual machine' 'not a guest' "$script"
    GUEST='' refuses 'no answer whether this is a virtual machine' 'not a guest' "$script"
    USER_ID=0 refuses 'root' 'run as the ordinary guest user' "$script"
    NO_TOOLS=2 refuses 'no Command Line Tools' 'the Command Line Tools are missing' "$script"
done

# ---- The refusals after that, before any check ----
# Each part runs in its own shell, with stubs in place of the system commands and an exit after the last line.
part() { # name, stubs. The extracted lines come on standard input.
    { printf 'set -u\nHERE=%s BIN=%s OUT=%s\n' "$tmp/spike" "$tmp/spike/target/bin" "$tmp/out"
        sed -n '/^stop() /p' lib.sh
        printf '%s\n' "$2"
        cat
        printf 'echo STARTED\nexit 0\n'; } >"$tmp/$1.sh"
}
part_refuses() { # what is wrong, words of the refusal, part, stubs that make it wrong
    { sed '/^# broken$/,$d' "$tmp/$3.sh"; printf '%s\n' "$4"; sed '1,/^# broken$/d' "$tmp/$3.sh"; } >"$tmp/broken.sh"
    /bin/bash "$tmp/broken.sh" >"$tmp/said.txt" 2>&1
    ! grep -q STARTED "$tmp/said.txt" && grep -q "^INCONCLUSIVE | setup | $2" "$tmp/said.txt"
    check "$3 stops: $1" $?
}
part_works() { # part
    /bin/bash "$tmp/$1.sh" >"$tmp/said.txt" 2>&1
    grep -q STARTED "$tmp/said.txt"
    check "$1 goes on when nothing is wrong" $?
}
mkdir -p "$tmp/spike/target/bin" "$tmp/spike/go-reference" "$tmp/out" "$tmp/home"
: >"$tmp/spike/target/bin.sha256"
: >"$tmp/spike/target/versions.txt"

{ function_of lib.sh new_output; echo new_output; } | part new_output "ID=stub HOME=$tmp/home
# broken"
part_works new_output
part_refuses 'no output directory' 'cannot create the output directory' new_output 'mktemp() { return 1; }'
part_refuses 'no temporary directory' 'cannot create the temporary directory' new_output 'mkdir() { return 1; }'

{ function_of lib.sh prepare; echo prepare; } | part prepare 'shasum() { :; }
xcrun() { echo true; }
sandbox() { case $1 in */true) ;; *) return 1 ;; esac; }
SANDBOX=(sandbox)
# broken'
part_works prepare
part_refuses 'nothing is built' 'nothing is built' prepare 'HERE=/nonexistent'
part_refuses 'a changed program' 'the programs differ' prepare 'shasum() { return 1; }'
part_refuses 'no python3' 'python3 is missing' prepare 'xcrun() { return 1; }'
part_refuses 'the outside write fails' 'sandbox control: a write outside' prepare 'OUT=/nonexistent'
part_refuses 'the sandbox starts nothing' 'sandbox control: sandbox-exec does not start' prepare 'sandbox() { return 71; }'
part_refuses 'the sandbox allows a write' 'sandbox control: a write inside' prepare 'sandbox() { "$@"; }'
part_refuses 'the sandboxed write works but reports an error' 'sandbox control: a write inside' prepare \
    'sandbox() { "$@"; case $1 in */true) ;; *) return 1 ;; esac; }'

lines build.sh TOOLS= '(cd "$HERE" && cargo' | part toolchains "HOME=$tmp/home
rustc() { echo 'rustc 1.100.1 (stub)'; }
go() { echo go1.27.5; }
command() { echo go1.27.5; }
# broken"
part_works toolchains
part_refuses 'another Rust version' 'Rust 1.100.1 is not in' toolchains 'rustc() { echo "rustc 1.100.0 (stub)"; }'
part_refuses 'another Go version' 'Go 1.27.5 is not in' toolchains 'go() { echo go1.27.4; }; command() { echo go1.27.4; }'
part_refuses 'no folder for the files of the Go tool' 'cannot create .*/go-home' toolchains 'mkdir() { case $2 in */go-home) return 1 ;; esac; }'
part_refuses 'no program directory' 'cannot create .*/bin' toolchains 'mkdir() { case $2 in */bin) return 1 ;; esac; }'

{ lines run.sh 'main() {' '    KEY=$(new_recovery_key)'; printf '}\nmain\n'; } | part main 'require_guest() { :; }
sysctl() { :; }
prepare() { :; }
scan_disk() { cat >/dev/null; [ "$1" = /dev/null ] && echo "unreadable folder: stub"; }
# broken'
part_works main
grep -qx 'unreadable folder: stub' "$tmp/said.txt" && grep -qx 'unreadable folder: stub' "$tmp/out/unlistable.txt"
check "run.sh records and prints the folders it cannot list before the first recovery key" $?
part_refuses 'the disk scan before the first recovery key fails' 'the first disk scan failed' main 'scan_disk() { return 1; }'
part_refuses 'not in a guest' 'stub guest' main 'require_guest() { stop "stub guest"; }'
part_refuses 'the programs are not ready' 'stub prepare' main 'prepare() { stop "stub prepare"; }'

lines write-vectors.sh new_output 'echo "Vectors:' | part vectors "SYNTHETIC_KEYS=$CANONICAL RECIPIENT=stub
new_output() { :; }
prepare() { :; }
derivation_agrees() { :; }
derive() { :; }
# broken"
part_works vectors
part_refuses 'the programs are not ready' 'stub prepare' vectors 'prepare() { stop "stub prepare"; }'
part_refuses 'no output file' 'cannot write the vectors' vectors 'OUT=/nonexistent'
part_refuses 'the implementations disagree' 'the implementations do not agree' vectors 'derivation_agrees() { return 1; }'
part_refuses 'the derivation script gives no identity' 'the derivation script failed' vectors 'derive() { [ "$3" != identity ]; }'
part_refuses 'the derivation script gives no seed' 'the derivation script failed' vectors 'derive() { [ "$3" != check ]; }'
part_refuses 'a vector is not written' 'cannot write the vectors' vectors 'printf() { case $1 in "%s"*) return 1 ;; esac; }'

rm -f "$tmp/out/"*
/bin/bash "$tmp/vectors.sh" >/dev/null 2>&1
[ "$(ls "$tmp/out")" = vectors.tsv ] && [ "$(grep -c "$CANONICAL" "$tmp/out/vectors.tsv")" = 2 ]
check "write-vectors.sh leaves vectors.tsv with every vector, and no partial file" $?
rm -f "$tmp/out/"*
part_refuses 'a later vector fails' 'the implementations do not agree' vectors 'derivation_agrees() { [ "$2" = raw ]; }'
[ -z "$(ls "$tmp/out")" ]
check "write-vectors.sh leaves no vectors file when a later vector fails" $?

lines run.sh '    KEY=$(new_recovery_key)' '    check_seed_control' | part first_keys "BIG_BYTES=10 SMALL_BYTES=10 COUNT=$tmp/count
new_recovery_key() { echo >>\"\$COUNT\"; printf '%026d' \"\$(wc -l <\"\$COUNT\")\"; }
# broken"
part_works first_keys
part_refuses 'a short recovery key' 'no recovery keys' first_keys 'new_recovery_key() { echo 0; }'
part_refuses 'two equal recovery keys' 'no recovery keys' first_keys "new_recovery_key() { echo $CANONICAL; }"
part_refuses 'no large plaintext' 'cannot write the plaintext' first_keys 'head() { [ "$2" != 10 ]; }; SMALL_BYTES=11'
part_refuses 'no small plaintext' 'cannot write the plaintext' first_keys 'head() { [ "$2" != 11 ]; }; SMALL_BYTES=11'

lines run.sh '    derivation_agrees "$OTHER_KEY"' '    check_round_trips' | part recipients "KEY=1 OTHER_KEY=2 READING=raw RECIPIENT=
derivation_agrees() { :; }
# broken"
part_works recipients
part_refuses 'no first recipient' 'no recipient' recipients 'derivation_agrees() { [ "$1" != 1 ]; }'
part_refuses 'no second recipient' 'no second recipient' recipients 'derivation_agrees() { [ "$1" != 2 ]; }'

# ---- No inherited variable carries a key to a child program ----
for name in KEY OTHER_KEY SYNTHETIC_KEYS key seed identity script_identity script_check synthetic; do
    for scope in '' local; do
        env "$name=inherited" HERE=. NAME="$name" SCOPE="$scope" /bin/bash -c '. ./lib.sh
            hold() { if [ -n "$SCOPE" ]; then local "$NAME"; fi; eval "$NAME=synthetic-text"; /usr/bin/env; }; hold' >"$tmp/said.txt" 2>&1
        grep -q '^NAME=' "$tmp/said.txt" && ! grep -q 'synthetic-text' "$tmp/said.txt"
        check "an exported $name does not carry a ${scope:-global} key to a child" $?
    done
done

# ---- What the exit codes of the programs mean ----
cat >"$tmp/verdicts.sh" <<'STUBS'
set -u
HERE=. BIN=bin SANDBOX=(sandbox) PASSED=0 FAILED=0 UNDECIDED=0
derive() { if [ "$3" = check ] && [ "$SCRIPT" != 0 ]; then return "$SCRIPT"; fi; echo "SECRET-$1"; }
sandbox() {
    cat >/dev/null
    case "$*" in
        */rust-age\ seed-check*) return "$SEED" ;;
        */encodecheck) return "$ENCODE" ;;
        */rust-age\ recipient) echo "$CRATE"; return "$ACCEPT" ;;
        */age-keygen*) echo age1pq1same; return "$KEYGEN" ;;
    esac
}
STUBS
{
    function_of lib.sh derivation_agrees
    function_of run.sh result
    function_of run.sh check_derivation
} >>"$tmp/verdicts.sh"
cp "$tmp/verdicts.sh" "$tmp/one.sh"
echo 'check_derivation stub 0123 raw' >>"$tmp/one.sh"
verdict() { # wanted verdict, what happens. The variables below are the exit codes.
    SCRIPT="${SCRIPT-0}" SEED="${SEED-0}" ENCODE="${ENCODE-0}" ACCEPT="${ACCEPT-0}" KEYGEN="${KEYGEN-0}" CRATE="${CRATE-age1pq1same}" \
        /bin/bash "$tmp/one.sh" >"$tmp/said.txt" 2>&1
    grep -q "^$1 | derivation, stub, labels raw | " "$tmp/said.txt" && ! grep -q SECRET "$tmp/said.txt"
    check "derivation is $1: $2" $?
}
verdict PASS 'all agree'
SCRIPT=1 verdict INCONCLUSIVE 'the script gives no seed'
SEED=3 verdict FAIL 'the seeds differ'
SEED=2 verdict INCONCLUSIVE 'the seeds could not be compared'
ENCODE=3 verdict FAIL 'the Bech32 texts differ'
ENCODE=2 verdict INCONCLUSIVE 'the Bech32 texts could not be compared'
ACCEPT=3 verdict FAIL 'the crate refuses the identity'
for code in 2 4 71 126 127; do
    ACCEPT=$code verdict INCONCLUSIVE "the crate side could not check the identity, exit $code"
done
for code in 101 134 139; do
    ACCEPT=$code verdict FAIL "the crate side crashes on the identity, exit $code"
done
for code in 1 2 134; do
    KEYGEN=$code verdict FAIL "the Go reference refuses the identity or crashes on it, exit $code"
done
for code in 71 126 127; do
    KEYGEN=$code verdict INCONCLUSIVE "the Go reference did not start, exit $code"
done
CRATE=age1pq1other verdict FAIL 'the recipients differ'
CRATE=other verdict FAIL 'the recipient is of another type'

{
    printf 'set -u\nPASSED=0 FAILED=0 UNDECIDED=0 STDERR=%s PLAIN=%s\n' "$tmp/stderr.txt" "$tmp/plain.txt"
    echo 'decrypt() { echo "$SAID" >"$STDERR"; : >"$PLAIN"; return "$CODE"; }'
    function_of run.sh result
    sed -n '/^error_line() /p' run.sh
    function_of run.sh check_refused
    echo "check_refused stub \"\$READER\" key file $tmp/lib.sh"
} >"$tmp/refused.sh"
refusal() { # wanted verdict, reader, exit code, error text
    READER=$2 CODE=$3 SAID=$4 /bin/bash "$tmp/refused.sh" >"$tmp/said.txt" 2>&1
    grep -q "^$1 | stub | " "$tmp/said.txt"
    check "a bad file is $1: $2, exit $3, $4" $?
}
refusal PASS rust 3 'refused: No matching keys found'
refusal PASS go 1 'age: error: no identity matched any of the recipients'
refusal FAIL rust 3 'refused: identity: invalid Bech32 encoding'
refusal FAIL rust 2 'setup: standard input: no complete line'
refusal FAIL rust 101 'thread main panicked'
refusal FAIL go 1 'age: error: reading "-": failed to read "-": no identities found'
refusal FAIL go 1 'age: error: failed to open input file "damaged.age": open damaged.age: no such file or directory'
refusal FAIL go 2 'panic: stub'
refusal INCONCLUSIVE rust 90 ''

# ---- The last pinned vector counts without a line feed at the end of the file ----
{
    printf 'set -u\nHERE=%s PASSED=0 FAILED=0 UNDECIDED=0\n' "$tmp/pinned"
    echo 'derivation_agrees() { RECIPIENT=recipient; }; derive() { echo "$3"; }'
    function_of run.sh result
    function_of run.sh check_vectors
    echo check_vectors
} >"$tmp/pinned.sh"
mkdir "$tmp/pinned"
pinned() { # wanted result, recipient of the last vector
    printf 'raw\tkey\tcheck\tidentity\trecipient\nraw\tkey\tcheck\tidentity\t%s' "$2" >"$tmp/pinned/vectors.tsv"
    [ "$(/bin/bash "$tmp/pinned.sh" 2>&1)" = "$1" ]
    check "a last vector without a line feed: $1" $?
}
pinned 'PASS | pinned vectors | 2 vectors match' recipient
pinned 'FAIL | pinned vectors | 1 of 2 vectors do not match, 0 could not be compared' other

# ---- No program outside the sandbox reads a key ----
# Each program is a stub that notes its name when it starts outside the stub sandbox. The list of noted programs must be the one below: none of those reads a key. No other program is found by its name; one that is called by its full path is not noticed.
noted="$tmp/noted"
mkdir "$noted" "$tmp/noted-out"
noting() { # name, body
    stub "$noted/$1" "[ -n \"\${INSIDE-}\" ] || echo $1 >>$tmp/outside.txt
$2"
}
for tool in cat getconf head shasum sysctl tail tr xxd; do noting "$tool" "exec $(command -v "$tool") \"\$@\""; done
noting rust-age '/bin/cat >/dev/null; if [ "$1" = recipient ]; then echo age1pq1same; fi'
noting encodecheck '/bin/cat >/dev/null'
noting age-keygen '/bin/cat >/dev/null; echo age1pq1same'
noting python '/bin/cat >/dev/null
case "$*" in
    *scan-disk.py*) echo "texts=15 files=1 canary=1 secret=0 unreadable=0" ;;
    *) for last; do :; done; echo "$last" ;;
esac'
stub "$noted/sandbox" 'INSIDE=1; export INSIDE; exec "$@"'
printf 'raw\tkey\tcheck\tidentity\tage1pq1same\n' >"$tmp/pinned/vectors.tsv"
{
    printf 'set -u\nHERE=%s BIN=%s PY=%s OUT=%s SANDBOX=(%s)\n' "$tmp/pinned" "$noted" "$noted/python" "$tmp/noted-out" "$noted/sandbox"
    echo 'KEY=stub OTHER_KEY=stub SYNTHETIC_KEYS=stub READING=raw STARTED=0 CALLS=0 PASSED=0 FAILED=0 UNDECIDED=0'
    for name in derive derivation_agrees; do function_of lib.sh "$name"; done
    for name in result new_call new_recovery_key check_seed_control check_vectors decrypt scan_disk check_disk; do function_of run.sh "$name"; done
    echo 'made=$(new_recovery_key); check_seed_control; check_vectors; decrypt rust stub stub; status=$?; check_disk'
    lines write-vectors.sh 'for reading in' 'mv "$OUT/'
    echo '[ "${#made}" = 26 ] && [ "$status" = 0 ] && [ "$FAILED" = 0 ] && echo ENDED'
} >"$tmp/outside.sh"
: >"$tmp/outside.txt"
PATH="$noted" /bin/bash "$tmp/outside.sh" >"$tmp/said.txt" 2>&1 </dev/null
grep -q '^ENDED$' "$tmp/said.txt" && ! grep -q 'not found' "$tmp/said.txt" &&
    [ "$(sort "$tmp/outside.txt" | uniq -c | awk '{ printf "%s %s, ", $1, $2 }')" = '1 cat, 2 getconf, 1 head, 6 shasum, 1 sysctl, 1 tail, 1 xxd, ' ]
check "only sandboxed programs read a key" $?

# ---- The verdict of the disk check ----
{
    printf 'set -u\nOUT=%s KEY=stub OTHER_KEY=stub PASSED=0 FAILED=0 UNDECIDED=0\n' "$tmp/out"
    echo 'derive() { :; }; sysctl() { :; }'
    echo 'scan_disk() { cat >/dev/null; [ "$1" = "$OUT/unlistable.txt" ] && echo "$SAID" && return "$CODE"; }'
    function_of run.sh result
    function_of run.sh check_disk
    echo check_disk
} >"$tmp/disk.sh"
disk() { # wanted verdict, output of the scan that gets the record, its exit code when it fails
    SAID=$2 CODE=${3-0} /bin/bash "$tmp/disk.sh" >"$tmp/said.txt" 2>&1
    grep -q "^$1 | identity never on disk | " "$tmp/said.txt"
    check "the disk check is $1: ${2//$'\n'/, }${3:+, exit $3}" $?
}
found='key material found in: stub'
disk PASS 'texts=15 files=9 unsearched=3 canary=1 secret=0 unreadable=0'
disk INCONCLUSIVE 'texts=15 files=9 unsearched=3 canary=1 secret=0 unreadable=1'
disk INCONCLUSIVE 'texts=15 files=9 unsearched=3 canary=0 secret=0 unreadable=0'
disk FAIL "$found"$'\n'"texts=15 files=9 unsearched=3 canary=1 secret=1 unreadable=0"
disk FAIL "$found"$'\n'"texts=14 files=9 unsearched=3 canary=0 secret=1 unreadable=1"
disk FAIL "$found" 1
disk INCONCLUSIVE 'texts=15 files=9 unsearched=3 canary=1 secret=0 unreadable=0' 1

# ---- The verdict rules of run.sh, with a stub for everything around the rule ----
rule() { # name, functions of run.sh, stubs and the call
    {
        printf 'set -u\nHERE=%s OUT=%s PASSED=0 FAILED=0 UNDECIDED=0\n' "$tmp/rules" "$tmp/rules"
        for name in result $2; do function_of run.sh "$name"; done
        sed -n '/^error_line() /p; /^memory_line() /p' run.sh
        printf '%s\n' "$3"
    } >"$tmp/rule-$1.sh"
}
ruled() { # rule, start of the wanted line, what happens. The variables before the call make it happen.
    /bin/bash "$tmp/rule-$1.sh" >"$tmp/said.txt" 2>&1
    grep -q "^$2" "$tmp/said.txt"
    check "$1, $3: $2" $?
}
mkdir "$tmp/rules"

rule round_trips check_round_trips 'BIG_BYTES=9 RECIPIENT_1=one KEY=key
encrypt() { STDERR=$OUT/stderr.$1.txt; echo "age: error: stub" >"$STDERR"; : >"$4"; [ "$1" != "${BROKEN-}" ]; }
check_accepted() { echo "accepted $1 | $2 $3 ${4##*/} ${5##*/}"; }
check_round_trips'
for writer in rust go; do
    BROKEN=$writer ruled round_trips "FAIL | stream of 9 bytes, written by $writer | .*age: error: stub.*/stderr.$writer.txt" 'an encrypt call fails, and the line names its error file'
done

# ---- raw.txt names the synthetic keys by number ----
{
    cat "$tmp/verdicts.sh"
    sed -n '/^SYNTHETIC_KEYS=/p' lib.sh
    printf 'KEY=%s\nmain() {\n' 7777777777777777777777777W
    lines run.sh '    for reading in raw terminated; do' '    check_vectors'
    printf '}\nmain\n'
} >"$tmp/names.sh"
SCRIPT=0 SEED=0 ENCODE=0 ACCEPT=0 KEYGEN=0 CRATE=age1pq1same /bin/bash "$tmp/names.sh" >"$tmp/said.txt" 2>&1
[ "$(grep -c '^PASS | derivation, ' "$tmp/said.txt")" = 10 ] &&
    [ "$(grep -c '^PASS | derivation, synthetic key [1-4], ' "$tmp/said.txt")" = 8 ] &&
    ! grep -qE '[0-9A-HJKMNP-TV-Z]{26}' "$tmp/said.txt"
check "run.sh prints no recovery key in the derivation checks" $?

# ---- The Go tool keeps its own files in target/ ----
# The lines run with stub programs only. The stub writes where the real tool keeps its usage counters.
build_home="$tmp/build-home"
mkdir -p "$tmp/build/go-reference" "$build_home" "$tmp/build-bin"
printf 'name = "age"\n' >"$tmp/build/Cargo.lock"
for tool in cp grep mkdir mv rm touch; do ln -s "$(command -v "$tool")" "$tmp/build-bin/$tool"; done
stub "$tmp/build-bin/rustc" 'echo "rustc 1.100.1 (stub)"'
stub "$tmp/build-bin/cargo" 'mkdir -p "$CARGO_TARGET_DIR/release"; touch "$CARGO_TARGET_DIR/release/kexat-spike-f5-sp-6"; echo "HOME=$HOME" >"$CARGO_TARGET_DIR/home.txt"'
stub "$tmp/build-bin/go" 'mkdir -p "$HOME/Library/Application Support/go/telemetry"
echo "$1" >>"$CALLS"
case $1 in
    env) echo go1.27.5 ;;
    version) echo "dep filippo.io/age v1.4.0 h1:1WiolPTPrUqRHJEnqIBkUs31omwmDJTLFwVln7MHorI=" ;;
esac'
stub "$tmp/build-bin/codesign" ''
stub "$tmp/build-bin/shasum" 'echo "stub checksum"; exit "${SHASUM-0}"'
{
    printf 'set -u\nHERE=%s BIN=%s\n' "$tmp/build" "$tmp/build/target/bin"
    sed -n '/^stop() /p' lib.sh
    lines build.sh TOOLS= 'echo "Built.'
    printf 'echo STARTED\nexit 0\n'
} >"$tmp/build-part.sh"
CALLS="$tmp/go-calls.txt" HOME="$build_home" PATH="$tmp/build-bin" /bin/bash "$tmp/build-part.sh" >"$tmp/said.txt" 2>&1
grep -q STARTED "$tmp/said.txt" && [ "$(tr '\n' ' ' <"$tmp/go-calls.txt")" = 'env build version ' ]
check "the lines of build.sh run to the end with stub programs" $?
[ -z "$(ls -A "$build_home")" ] && [ -n "$(find "$tmp/build/target" -name telemetry)" ]
check "every go command of build.sh keeps its usage counters in target/" $?
grep -qxF "HOME=$build_home" "$tmp/build/target/cargo/home.txt"
check "the other commands of build.sh keep the user's HOME" $?

: >"$tmp/go-calls.txt"
SHASUM=1 CALLS="$tmp/go-calls.txt" HOME="$build_home" PATH="$tmp/build-bin" /bin/bash "$tmp/build-part.sh" >"$tmp/said.txt" 2>&1
grep -q 'cannot record the checksums' "$tmp/said.txt" && [ ! -e "$tmp/build/target/bin.sha256" ]
check "build.sh leaves no checksum list when it cannot finish it" $?

echo "failed checks: $failures"
[ "$failures" = 0 ]

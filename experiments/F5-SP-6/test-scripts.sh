#!/bin/bash
# Checks derive-identity.py, scan-disk.py and parts of the shell scripts with stub programs, as an ordinary user, in a temporary folder.
# It builds nothing, calls no Go tool and needs no guest: ./test-scripts.sh
# Where it may run: experiments/README.md (PRD PD-98 and PD-152).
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

verdicts() { # name of a check, or nothing for every check. Prints how many verdict lines said.txt holds for it, with or without a return code before the verdict.
    awk -F ' [|] ' -v name="${1-}" '$1 ~ /^([0-9]+ )?(PASS|FAIL|INCONCLUSIVE)$/ && (name == "" || $2 == name) { count++ } END { print count + 0 }' "$tmp/said.txt"
}

# ---- How derive-identity.py reads a typed key (ADR 0016 amendment of 2026-12-24) ----
derived() { # text, as printf reads it
    # shellcheck disable=SC2059 # the text holds escapes
    printf "$1\n" | "$python" -I -S -B derive-identity.py --emit check 2>/dev/null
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
# Only the fifth committed vector holds T, V, W, X and Y, so each value from S to Z is also checked here on its own, as the last symbol of a key.
"$python" -I -B - <<'END'
import runpy
read = runpy.run_path("derive-identity.py")["recovery_key_bytes"]
values = {b"S": 25, b"T": 26, b"V": 27, b"W": 28, b"X": 29, b"Y": 30, b"Z": 31}
raise SystemExit(any(read(b"0" * 25 + symbol) != value.to_bytes(17, "big") for symbol, value in values.items()))
END
check "derive-identity.py gives S to Z the values of Crockford base32" $?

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
    printf 'synthetic-canary-0123456789\n%s\n' "$scan_key" | "$python" -I -S -B scan-disk.py "$3" "${5-/dev/null}" "$4" >"$tmp/said.txt" 2>&1
    tail -n 1 "$tmp/said.txt" | grep -q "$2"
    check "scan-disk.py: $1" $?
}
scanned 'a folder that cannot be listed counts, although it is older' 'secret=0 unreadable=1$' "$later" "$scan/locked"
scanned 'a file that cannot be read counts when it changed after the start' 'secret=0 unreadable=1$' 0 "$scan/plain"
scanned 'a file that cannot be read does not count when it is older' 'secret=0 unreadable=0$' "$later" "$scan/plain"
just_before=$(date +%s)
mkdir "$tmp/backdated"
echo "$scan_key" >"$tmp/backdated/key.txt"
touch -t 202001010000 "$tmp/backdated/key.txt"
chmod 000 "$tmp/backdated/key.txt"
scanned 'a new file that cannot be read counts, although its modify date is old' 'secret=0 unreadable=1$' "$just_before" "$tmp/backdated"
scanned 'a path given as a symbolic link is read' 'secret=1 unreadable=0$' "$later" "$tmp/linked/history"
mkdir "$scan/unnamed"
echo "$scan_key" >"$scan/unnamed/key.txt"
chmod 444 "$scan/unnamed"
scanned 'a file whose state cannot be read counts, although it is older' 'secret=0 unreadable=1$' "$later" "$scan/unnamed"
chmod 700 "$scan/unnamed"
rm -r "$scan/unnamed"
scan_key=1234567890123456789 scanned 'a text of 19 characters stops the scan' '^scan-disk: the texts to look for are missing$' 0 "$scan/plain"
scan_key=12345678901234567890 scanned 'a text of 20 characters is enough' '^texts=2 ' 0 "$scan/plain"
echo synthetic-canary-0123456789 | "$python" -I -S -B scan-disk.py 0 /dev/null "$scan/plain" 2>&1 | grep -q '^scan-disk: the texts to look for are missing$'
check "scan-disk.py: a canary without any key stops the scan" $?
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
printf 'synthetic-canary-0123456789\n%s\n' "$scan_key" | "$python" -I -S -B -c 'import os, runpy, sys
os.walk = lambda *_, **__: os._exit(9)
sys.argv = sys.argv[1:]
runpy.run_path(sys.argv[0], run_name="__main__")' scan-disk.py 0 /dev/null "$tmp/linked/target.txt" >"$tmp/said.txt" 2>&1
[ $? = 9 ] && grep -q '^key material found in:' "$tmp/said.txt"
check "scan-disk.py: a key that was found is reported, although the scan is killed" $?
# The seed is a throwaway one, generated for this run.
throwaway_seed=$(head -c 32 /dev/urandom | xxd -p -c 64)
mkdir -p "$tmp/two/first" "$tmp/two/second"
echo nothing >"$tmp/two/first/plain.txt"
echo "$throwaway_seed" >"$tmp/two/second/text"
printf %s "$throwaway_seed" | xxd -r -p >"$tmp/two/second/raw"
printf 'synthetic-canary-0123456789\n%s\n' "$throwaway_seed" |
    "$python" -I -S -B scan-disk.py 0 /dev/null "$tmp/two/first" "$tmp/two/second" >"$tmp/said.txt" 2>&1
for form in text raw; do
    grep -q "^key material found in: .*/two/second/$form\$" "$tmp/said.txt"
    check "scan-disk.py: a seed in the second folder is found, form $form" $?
done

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
    ! starts "$3" && grep -q "^INCONCLUSIVE | setup | $2" "$tmp/said.txt" && [ "$(verdicts)" = 1 ]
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
    ! grep -q STARTED "$tmp/said.txt" && grep -q "^INCONCLUSIVE | setup | $2" "$tmp/said.txt" && [ "$(verdicts)" = 1 ]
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
part_refuses 'no list of versions' 'the list of versions is missing' prepare 'cat() { return 1; }'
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

{ function_of lib.sh vector_of; lines write-vectors.sh new_output 'echo "Vectors:'; } | part vectors "SYNTHETIC_KEYS='$CANONICAL second' RECIPIENT=stub SANDBOX=(/usr/bin/env)
new_output() { :; }
prepare() { :; }
derivation_agrees() { :; }
derive() { case \$2 in identity) echo \"identity of \$1\" ;; check) printf 'seed of %s\\nsecond line\\n' \"\$1\" ;; esac; }
# broken"
part_works vectors
part_refuses 'the programs are not ready' 'stub prepare' vectors 'prepare() { stop "stub prepare"; }'
part_refuses 'no output file' 'cannot write the vectors' vectors 'OUT=/nonexistent'
part_refuses 'the implementations disagree' 'the implementations do not agree' vectors 'derivation_agrees() { return 1; }'
part_refuses 'the derivation script gives no identity' 'cannot make a vector' vectors 'derive() { [ "$2" != identity ]; }'
part_refuses 'the derivation script gives no seed' 'cannot make a vector' vectors 'derive() { [ "$2" != check ]; }'
part_refuses 'the identity text gets no checksum' 'cannot make a vector' vectors 'SANDBOX=(false)'
part_refuses 'the checksum of the identity text is empty' 'cannot make a vector' vectors 'SANDBOX=(true)'
part_refuses 'the checksum of the identity text is too short' 'cannot make a vector' vectors 'SANDBOX=(echo)'
part_refuses 'the checksum of the identity text is too long' 'cannot make a vector' vectors "SANDBOX=(echo $(printf '%065d' 0))"
for symbol in g A; do
    part_refuses "the checksum of the identity text holds the symbol $symbol" 'cannot make a vector' vectors "SANDBOX=(echo $(printf '%063d' 0)$symbol)"
done
part_refuses 'a vector is not written' 'cannot write the vectors' vectors 'printf() { [ "$BASH_SUBSHELL" != 0 ] || case $1 in "%s"*) return 1 ;; esac; }'

rm -f "$tmp/out/"*
/bin/bash "$tmp/vectors.sh" >/dev/null 2>&1
[ "$(ls "$tmp/out")" = vectors.tsv ] && [ "$(grep -v '^#' "$tmp/out/vectors.tsv")" = "$(for key in "$CANONICAL" second; do
    digest=$(printf 'identity of %s' "$key" | shasum -a 256)
    printf '%s\tseed of %s\t%s\tstub\n' "$key" "$key" "${digest%% *}"
done)" ]
check "write-vectors.sh leaves vectors.tsv with all four columns of every vector, and no partial file" $?
rm -f "$tmp/out/"*
part_refuses 'a later vector fails' 'the implementations do not agree' vectors 'derivation_agrees() { [ "$1" != second ]; }'
[ -z "$(ls "$tmp/out")" ]
check "write-vectors.sh leaves no vectors file when a later vector fails" $?

lines run.sh '    KEY=$(new_recovery_key)' '    check_seed_control' | part first_keys "BIG_BYTES=10 SMALL_BYTES=10 COUNT=$tmp/count
new_recovery_key() { echo >>\"\$COUNT\"; printf '%026d' \"\$(wc -l <\"\$COUNT\")\"; }
# broken"
part_works first_keys
part_refuses 'a short recovery key' 'no recovery keys' first_keys 'new_recovery_key() { echo 0; }'
part_refuses 'only the first recovery key is short' 'no recovery keys' first_keys "new_recovery_key() { echo \"\${KEY+0}${CANONICAL%?}\"; }"
part_refuses 'only the second recovery key is short' 'no recovery keys' first_keys "new_recovery_key() { local key=\${KEY-0$CANONICAL}; echo \"\${key#?}\"; }"
part_refuses 'two equal recovery keys' 'no recovery keys' first_keys "new_recovery_key() { echo $CANONICAL; }"
part_refuses 'no large plaintext' 'cannot write the plaintext' first_keys 'head() { [ "$2" != 10 ]; }; SMALL_BYTES=11'
part_refuses 'no small plaintext' 'cannot write the plaintext' first_keys 'head() { [ "$2" != 11 ]; }; SMALL_BYTES=11'

lines run.sh '    derivation_agrees "$OTHER_KEY"' '    check_round_trips' | part recipients "KEY=1 OTHER_KEY=2 RECIPIENT=
derivation_agrees() { :; }
# broken"
part_works recipients
part_refuses 'no first recipient' 'no recipient' recipients 'derivation_agrees() { [ "$1" != 1 ]; }'
part_refuses 'no second recipient' 'no second recipient' recipients 'derivation_agrees() { [ "$1" != 2 ]; }'

# ---- The synthetic keys are five different ones that hold every symbol ----
HERE=. /bin/bash -c '. ./lib.sh; for key in $SYNTHETIC_KEYS; do echo "$key"; done' >"$tmp/said.txt"
[ "$(wc -l <"$tmp/said.txt")" -eq 5 ] && [ "$(sort -u "$tmp/said.txt" | grep -cxE '[0-9A-HJKMNP-TV-Z]{26}')" = 5 ]
check "lib.sh holds five different synthetic keys" $?
[ "$(fold -w 1 <"$tmp/said.txt" | grep -xE '[0-9A-HJKMNP-TV-Z]' | sort -u | wc -l)" -eq 32 ]
check "the synthetic keys together hold all 32 symbols" $?

# ---- The committed vectors ----
# The derivation script gives the seed and the identity of each vector. Whether the recipient is right is for run.sh to show, with the age crate and the Go reference.
{
    printf 'set -u\nHERE=. PY=%s SANDBOX=(/usr/bin/env)\n' "$python"
    for name in derive vector_of; do function_of lib.sh "$name"; done
    echo 'while IFS=$'"'\\t'"' read -r key seed digest RECIPIENT; do vector_of "$key" || echo "no vector"; done'
} >"$tmp/committed.sh"
{ printf 'HERE=here PY=echo SANDBOX=(/usr/bin/env)\n'; function_of lib.sh derive; echo 'derive key check'; } | /bin/bash >"$tmp/command.txt"
[ "$(cat "$tmp/command.txt")" = '-I -S -B here/derive-identity.py --emit check' ]
check "lib.sh runs derive-identity.py with -I and -S" $?
grep -v '^#' vectors.tsv >"$tmp/committed.txt"
[ "$(cut -f 1 "$tmp/committed.txt")" = "$(cat "$tmp/said.txt")" ]
check "vectors.tsv holds one vector for each synthetic key, in the order of lib.sh" $?
/bin/bash "$tmp/committed.sh" <"$tmp/committed.txt" 2>&1 | cmp -s - "$tmp/committed.txt"
check "derive-identity.py gives the seed and the identity checksum of every committed vector" $?
# A recipient has 1216 key bytes, which are 1946 symbols, and 6 symbols of checksum after its 7-character prefix.
well_formed() { awk -F '\t' 'NF != 4 || length($4) != 1959 || $4 !~ /^age1pq1[02-9ac-hj-np-z]+$/ { bad = 1 } END { exit bad || NR != 5 }'; }
well_formed <"$tmp/committed.txt"
check "every committed vector has four columns and a well-formed recipient" $?
! sed '1s/$/	extra/' "$tmp/committed.txt" | well_formed && ! sed '4s/.$//' "$tmp/committed.txt" | well_formed && ! sed '2s/age1pq1./age1pq1b/' "$tmp/committed.txt" | well_formed
check "a fifth column, a short recipient and a wrong symbol are refused" $?
cat >"$tmp/recipients.py" <<'PY'
import runpy, sys
bech32 = runpy.run_path("derive-identity.py")["bech32"]
for line in sys.stdin:
    recipient = line.rstrip("\n").split("\t")[3]
    number = 0
    for symbol in recipient[7:-6]:
        number = number << 5 | "qpzry9x8gf2tvdw0s3jn54khce6mua7l".index(symbol)
    if bech32("age1pq", (number >> 2).to_bytes(1216, "big")).lower() != recipient:
        sys.exit("a recipient does not carry its checksum")
PY
recipients_intact() { "$python" -I -B "$tmp/recipients.py" 2>/dev/null; }
recipients_intact <"$tmp/committed.txt"
check "the recipient of every committed vector carries its Bech32 checksum" $?
damaged=
for line in 1 2 3 4 5; do
    awk -v line="$line" 'NR == line { at = length($0) - 900; $0 = substr($0, 1, at - 1) (substr($0, at, 1) == "q" ? "p" : "q") substr($0, at + 1) } 1' "$tmp/committed.txt" >"$tmp/damaged.txt"
    well_formed <"$tmp/damaged.txt" && ! cmp -s "$tmp/committed.txt" "$tmp/damaged.txt" && ! recipients_intact <"$tmp/damaged.txt" || damaged="$damaged $line"
done
[ -z "$damaged" ]
check "one changed symbol in the recipient of any vector is refused$damaged" $?
! grep -qi 'AGE-SECRET-KEY' vectors.tsv
check "vectors.tsv holds no identity text" $?
grep -E '^ +(echo|printf) .# ' write-vectors.sh | sed -e 's/$/ || exit/' >"$tmp/header.sh"
[ -s "$tmp/header.sh" ] && [ "$(/bin/bash "$tmp/header.sh")" = "$(grep '^#' vectors.tsv)" ]
check "write-vectors.sh writes the comment lines of the committed vectors.tsv" $?

# ---- The Rust program ----
# Only the guest compiles it. Here its text is compared with derive-identity.py and with the calls in lib.sh and run.sh.
bytes_of() { # file, name of a constant. Prints its text, with a zero byte as \0 in both languages.
    sed -nE "s/^(const )?$2(: &\[u8\])? = b\"(.*)\";?\$/\3/p" "$1" | sed 's/\\x00/\\0/g'
}
# The imports and the derivation in full, from the line that is read to the comparison: a second binding of the label, the key or the seed anywhere in it would change what is compared.
rust_derivation() { # file
    sed -n -e '/^use /p' -e '/const CROCKFORD:/p' -e '/const RECOVERY_KEY_SYMBOLS:/p' \
        -e '/fn read_line(/,/^}$/p' -e '/fn recovery_key_bytes(/,/^}$/p' -e '/fn seed_check(/,/^}$/p' "$1"
}
cat >"$tmp/derivation.txt" <<'RUST'
use std::fs::File;
use std::io::{self, BufRead, BufReader, Read, Write};
use std::process::ExitCode;
use age::secrecy::ExposeSecret;
use age::{Decryptor, Encryptor, pq};
use hkdf::Hkdf;
use sha2::Sha256;
use subtle::ConstantTimeEq;
use zeroize::Zeroizing;
const CROCKFORD: &[u8] = b"0123456789ABCDEFGHJKMNPQRSTVWXYZ";
const RECOVERY_KEY_SYMBOLS: usize = 26;
fn read_line(input: &mut impl BufRead) -> Result<Zeroizing<String>, Failure> {
    let mut line = Zeroizing::new(String::with_capacity(LINE_CAP as usize));
    input
        .take(LINE_CAP)
        .read_line(&mut line)
        .map_err(|error| Failure::Setup(format!("standard input: {error}")))?;
    if line.pop() != Some('\n') {
        return Err(Failure::Setup("standard input: no complete line".into()));
    }
    Ok(line)
}
fn recovery_key_bytes(text: &str) -> Result<Zeroizing<[u8; 17]>, Failure> {
    if text.len() != RECOVERY_KEY_SYMBOLS {
        return Err(Failure::Setup("recovery key: not 26 symbols".into()));
    }
    let mut key = Zeroizing::new([0u8; 17]);
    for symbol in text.bytes() {
        let mut carry = CROCKFORD
            .iter()
            .position(|candidate| *candidate == symbol)
            .and_then(|value| u16::try_from(value).ok())
            .ok_or_else(|| Failure::Setup("recovery key: symbol outside the alphabet".into()))?;
        // Multiply the 17-byte number by 32 and add the symbol, lowest byte first.
        for byte in key.iter_mut().rev() {
            let [high, low] = ((u16::from(*byte) << 5) | carry).to_be_bytes();
            *byte = low;
            carry = u16::from(high);
        }
    }
    Ok(key)
}
fn seed_check(info: &[u8]) -> Result<(), Failure> {
    let mut input = io::stdin().lock();
    let recovery_key = recovery_key_bytes(&read_line(&mut input)?)?;
    let other = read_line(&mut input)?;
    if other.len() != 64 {
        return Err(Failure::Setup("the second line is not a 32-byte seed".into()));
    }

    let mut seed = Zeroizing::new([0u8; 32]);
    Hkdf::<Sha256>::new(Some(SALT), &recovery_key[..])
        .expand(info, &mut seed[..])
        .map_err(|_| Failure::Setup("HKDF refused the output length".into()))?;
    let mut hex = Zeroizing::new(String::with_capacity(64));
    for byte in seed.iter() {
        for digit in [byte >> 4, byte & 15] {
            hex.push(char::from_digit(u32::from(digit), 16).unwrap_or('?'));
        }
    }
    if bool::from(hex.as_bytes().ct_eq(other.as_bytes())) {
        Ok(())
    } else {
        Err(Failure::Refused("the two seeds differ".into()))
    }
}
RUST
rust_labels_match() { # file
    local salt info
    salt=$(bytes_of derive-identity.py SALT) && info=$(bytes_of derive-identity.py INFO)
    [ -n "$salt" ] && [ "$info" = "${info%'\0'}"'\0' ] && [ "$(bytes_of "$1" SALT)" = "$salt" ] &&
        [ "$(bytes_of "$1" INFO)" = "$info" ] && [ "$(bytes_of "$1" INFO_UNTERMINATED)" = "${info%'\0'}" ] &&
        grep -qF '["seed-check"] => seed_check(INFO),' "$1" && grep -qF '["seed-check", "unterminated"] => seed_check(INFO_UNTERMINATED),' "$1" &&
        [ "$(grep -c INFO "$1")" = 4 ] && [ "$(grep -c SALT "$1")" = 2 ] && rust_derivation "$1" | cmp -s - "$tmp/derivation.txt"
}
grep -ohE '"\$BIN/rust-age" [a-z-]+( [a-z]+)?' lib.sh run.sh | sed 's/^[^ ]* //' | sort -u >"$tmp/calls.txt"
rust_arguments_match() { # file. Each pattern in full, so that no arm takes an argument the scripts do not give; then the words against the calls.
    [ "$(sed -nE '/ args\.as_slice\(\) \{$/,/^    \};$/s/^        ([^ ].*) => .*/\1/p' "$1")" = '["seed-check"]
["seed-check", "unterminated"]
["recipient"]
["encrypt", recipient]
["decrypt", file]
_' ] &&
        sed -nE 's/^ *\[(".*)\] => .*/\1/p' "$1" | sed -E -e 's/, [a-z]+$//' -e 's/[",]//g' | sort -u | cmp -s - "$tmp/calls.txt"
}
rust_labels_match src/main.rs
check "the Rust program has the salt, the label and the derivation written here, and the wrong label only for the negative control" $?
rust_arguments_match src/main.rs && [ -s "$tmp/calls.txt" ]
check "the Rust program takes the arguments that lib.sh and run.sh give it, and no other" $?
missed=
for fault in 's/v1\\0"/v1"/' 's|recovery-salt/v1|recovery-salt/v2|' 's/identity\/v1";/identity\/v1\\0";/' 's/seed_check(INFO)/seed_check(INFO_UNTERMINATED)/' 's/expand(info, /expand(INFO_UNTERMINATED, /' 's/expand(info, /expand(b"other", /' 's/Some(SALT)/None/' 's/let mut seed = /let info = INFO; &/' 's/let mut seed = /let info: \&[u8] = b"other"; &/' 's/let mut seed = /let recovery_key = [0u8; 17]; &/' 's/let mut hex = /seed[0] = 0; &/' \
    's/^use sha2::Sha256;/use sha2::Sha512_256 as Sha256;/' 's/b"0123456789A/b"1023456789A/' 's/SYMBOLS: usize = 26;/SYMBOLS: usize = 25;/' 's/line\.pop() != /line.pop() == /' 's/<< 5) | carry/<< 4) | carry/'; do
    sed "$fault" src/main.rs >"$tmp/faulty.rs"
    ! cmp -s src/main.rs "$tmp/faulty.rs" && ! rust_labels_match "$tmp/faulty.rs" || missed="$missed $fault"
done
for fault in 's/"unterminated"\]/"bare"]/' 's/\["recipient"\]/["public"]/' 's/^( *)\["recipient"\]/\1["seed-check", mode] => seed_check(mode.as_bytes()), &/' 's/^( *)_ => /\1[mode] => seed_check(mode.as_bytes()), &/'; do
    sed -E "$fault" src/main.rs >"$tmp/faulty.rs"
    ! cmp -s src/main.rs "$tmp/faulty.rs" && ! rust_arguments_match "$tmp/faulty.rs" || missed="$missed $fault"
done
[ -z "$missed" ]
check "a changed label, salt, derivation or argument in the Rust program is noticed$missed" $?
# The person of the README runs the tests of the Rust program after the checks. The command must use what build.sh used, and nothing new.
sed -nE 's/^8\. .*`(PATH=[^`]*)`.*/\1/p' README.md >"$tmp/rust-tests.sh"
mkdir -p "$tmp/guest-home/kexat-tools/rust/bin"
stub "$tmp/guest-home/kexat-tools/rust/bin/cargo" 'echo "${PATH%%:*} $CARGO_HOME $CARGO_TARGET_DIR $*"'
[ "$(cd "$tmp" && HOME="$tmp/guest-home" /bin/bash rust-tests.sh)" = "$tmp/guest-home/kexat-tools/rust/bin $tmp/target/cargo-home $tmp/target/cargo test --locked --offline --release --test exit_codes" ] &&
    grep -qxF 'export CARGO_HOME="$TARGET/cargo-home" CARGO_TARGET_DIR="$TARGET/cargo"' build.sh && ! grep -q 'dev-dependencies' Cargo.toml
check "the README tests the Rust program with the toolchain, lock file and crates of build.sh, offline" $?

# ---- No inherited variable carries a key to a child program ----
for name in KEY OTHER_KEY SYNTHETIC_KEYS key keys synthetic identity script_check vector expected; do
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
derive() {
    echo >>"$DERIVED"
    [ "$(wc -l <"$DERIVED")" -ne "${BROKEN-0}" ] || return 1
    if [ "$2" = check ] && [ "$SCRIPT" != 0 ]; then return "$SCRIPT"; fi
    echo "SECRET-$1"
}
sandbox() { # Without its whole input each program ends as the real one does.
    local lines
    lines=$(grep -c '')
    case "$*" in
        */rust-age\ seed-check*) [ "$lines" -ge 2 ] || return 2 ;;
        */encodecheck | */rust-age\ recipient) [ "$lines" -ge 1 ] || return 2 ;;
        */age-keygen*) [ "$lines" -ge 1 ] || return 1 ;;
    esac
    case "$*" in
        */rust-age\ seed-check*) return "$SEED" ;;
        */encodecheck) return "$ENCODE" ;;
        */rust-age\ recipient) echo "$CRATE"; return "$ACCEPT" ;;
        */age-keygen*) echo "${REFERENCE-age1pq1same}"; return "$KEYGEN" ;;
    esac
}
STUBS
{
    function_of lib.sh derivation_agrees
    function_of run.sh result
    function_of run.sh check_derivation
} >>"$tmp/verdicts.sh"
cp "$tmp/verdicts.sh" "$tmp/one.sh"
echo 'check_derivation stub 0123' >>"$tmp/one.sh"
export DERIVED="$tmp/derived.txt" # one line for each call of the derivation script
verdict() { # wanted verdict, what happens. The variables below are the exit codes.
    : >"$DERIVED"
    SCRIPT="${SCRIPT-0}" SEED="${SEED-0}" ENCODE="${ENCODE-0}" ACCEPT="${ACCEPT-0}" KEYGEN="${KEYGEN-0}" CRATE="${CRATE-age1pq1same}" \
        /bin/bash "$tmp/one.sh" >"$tmp/said.txt" 2>&1
    grep -q "^$1 | derivation, stub | " "$tmp/said.txt" && ! grep -q SECRET "$tmp/said.txt" && [ "$(verdicts)" = 1 ]
    check "derivation is $1: $2" $?
}
verdict PASS 'all agree'
derive_calls=$(wc -l <"$DERIVED")
[ "$derive_calls" -ge 2 ]
check "the derivation script is called more than once" $?
for ((turn = 1; turn <= derive_calls; turn++)); do
    BROKEN=$turn verdict INCONCLUSIVE "only call $turn of the derivation script fails"
done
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
CRATE=age1same REFERENCE=age1same verdict FAIL 'both sides give the same recipient of another type'

{
    printf 'set -u\nPASSED=0 FAILED=0 UNDECIDED=0 STDERR=%s PLAIN=%s\n' "$tmp/stderr.txt" "$tmp/plain.txt"
    echo 'decrypt() { echo "$SAID" >"$STDERR"; printf %s "$RELEASED" >"$PLAIN"; return "$CODE"; }'
    function_of run.sh result
    sed -n '/^error_line() /p' run.sh
    function_of run.sh never_started
    function_of run.sh check_refused
    echo "check_refused stub \"\$READER\" key file $tmp/full.txt"
} >"$tmp/refused.sh"
printf 'full text' >"$tmp/full.txt"
refusal() { # wanted verdict, reader, exit code, error text, plaintext that comes out
    local named=" $tmp/stderr.txt\$" # every verdict but PASS names the error file
    [ "$1" != PASS ] || named=
    READER=$2 CODE=$3 SAID=$4 RELEASED=${5-} /bin/bash "$tmp/refused.sh" >"$tmp/said.txt" 2>&1
    grep -q "^$1 | stub | .*$named" "$tmp/said.txt" && [ "$(verdicts)" = 1 ]
    check "a bad file is $1: $2, exit $3, $4${5:+, with the output: $5}" $?
}
refusal PASS rust 3 'refused: No matching keys found'
refusal PASS go 1 'age: error: no identity matched any of the recipients'
refusal FAIL rust 3 'refused: identity: invalid Bech32 encoding'
refusal FAIL rust 2 'setup: standard input: no complete line'
refusal FAIL rust 101 'thread main panicked'
refusal FAIL go 1 'age: error: reading "-": failed to read "-": no identities found'
refusal FAIL go 1 'age: error: failed to open input file "damaged.age": open damaged.age: no such file or directory'
refusal FAIL go 2 'panic: stub'
refusal FAIL rust 139 'refused: stub'
refusal FAIL go 139 'age: error: stub'
refusal FAIL rust 3 'other text'
refusal INCONCLUSIVE rust 90 'refused: stub'
refusal PASS rust 3 'refused: stub' 'full'
refusal FAIL rust 3 'refused: stub' 'text'
refusal FAIL rust 3 'refused: stub' 'full text'
refusal FAIL rust 3 'refused: stub' 'full text and more'
refusal FAIL rust 0 'no error text' 'full text'
refusal FAIL rust 0 'no error text'
for code in 71 126 127; do
    refusal INCONCLUSIVE rust "$code" 'the reader did not start'
    refusal INCONCLUSIVE go "$code" 'the reader did not start'
done
refusal FAIL rust 71 'refused: stub' 'text'

# ---- The last pinned vector counts without a line feed at the end of the file ----
{
    printf 'set -u\nHERE=%s PASSED=0 FAILED=0 UNDECIDED=0 SANDBOX=(/usr/bin/env)\nSYNTHETIC_KEYS="one two"\n' "$tmp/pinned"
    echo 'derivation_agrees() { RECIPIENT=recipient; }; vector_of() { printf "%s\tseed\tdigest\t%s\n" "$1" "$RECIPIENT"; }'
    function_of run.sh result
    function_of run.sh check_vectors
    echo check_vectors
} >"$tmp/pinned.sh"
mkdir "$tmp/pinned"
pinned() { # wanted result, recipient of the last vector
    printf 'one\tseed\tdigest\trecipient\ntwo\tseed\tdigest\t%s' "$2" >"$tmp/pinned/vectors.tsv"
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
for tool in cat getconf head shasum sysctl tail tr wc xxd; do noting "$tool" "exec $(command -v "$tool") \"\$@\""; done
noting rust-age '/bin/cat >/dev/null; if [ "$1" = recipient ]; then echo age1pq1same; fi'
noting encodecheck '/bin/cat >/dev/null'
noting age-keygen '/bin/cat >/dev/null; echo age1pq1same'
noting python '/bin/cat >/dev/null
case "$*" in
    *scan-disk.py*) echo "texts=9 files=1 unsearched=0 canary=1 secret=0 unreadable=0" ;;
    *) for last; do :; done; echo "$last" ;;
esac'
stub "$noted/sandbox" 'INSIDE=1; export INSIDE; exec "$@"'
digest=$(printf identity | shasum -a 256) # the stub script prints the word identity as the identity, and the word check as the seed
printf 'stub\tcheck\t%s\tage1pq1same\n' "${digest%% *}" >"$tmp/pinned/vectors.tsv"
{
    printf 'set -u\nHERE=%s BIN=%s PY=%s OUT=%s SANDBOX=(%s)\n' "$tmp/pinned" "$noted" "$noted/python" "$tmp/noted-out" "$noted/sandbox"
    echo 'KEY=stub OTHER_KEY=stub SYNTHETIC_KEYS=stub STARTED=0 CALLS=0 PASSED=0 FAILED=0 UNDECIDED=0'
    for name in derive derivation_agrees vector_of; do function_of lib.sh "$name"; done
    for name in result new_call new_recovery_key check_seed_control check_vectors decrypt scan_disk check_disk; do function_of run.sh "$name"; done
    echo 'made=$(new_recovery_key); check_seed_control; check_vectors; decrypt rust stub stub; status=$?; check_disk'
    lines write-vectors.sh 'for key in' 'mv "$OUT/'
    echo '[ "${#made}" = 26 ] && [ "$status" = 0 ] && [ "$FAILED" = 0 ] && [ "$PASSED" = 2 ] && echo ENDED'
} >"$tmp/outside.sh"
: >"$tmp/outside.txt"
PATH="$noted" /bin/bash "$tmp/outside.sh" >"$tmp/said.txt" 2>&1 </dev/null
grep -q '^ENDED$' "$tmp/said.txt" && ! grep -q 'not found' "$tmp/said.txt" &&
    [ "$(sort "$tmp/outside.txt" | uniq -c | awk '{ printf "%s %s, ", $1, $2 }')" = '1 cat, 2 getconf, 1 head, 4 shasum, 1 sysctl, 1 tail, 1 xxd, ' ]
check "only sandboxed programs read a key" $?

# ---- The verdict of the disk check ----
{
    printf 'set -u\nOUT=%s KEY=first OTHER_KEY=second PASSED=0 FAILED=0 UNDECIDED=0\n' "$tmp/out"
    echo 'derive() { echo "$*"; [ "$2" != check ] || echo "$* line 2"; }; sysctl() { :; }'
    echo 'scan_disk() { cat >"$OUT/texts.txt"; [ "$1" = "$OUT/unlistable.txt" ] && echo "$SAID" && return "$CODE"; }'
    function_of run.sh result
    function_of run.sh check_disk
    echo check_disk
} >"$tmp/disk.sh"
disk() { # wanted verdict, output of the scan that gets the record, its exit code when it fails
    SAID=$2 CODE=${3-0} /bin/bash "$tmp/disk.sh" >"$tmp/said.txt" 2>&1
    grep -q "^$1 | identity never on disk | " "$tmp/said.txt" && [ "$(verdicts)" = 1 ]
    check "the disk check is $1: ${2//$'\n'/, }${3:+, exit $3}" $?
}
found='key material found in: stub'
disk PASS 'texts=9 files=9 unsearched=0 canary=1 secret=0 unreadable=0'
{
    cat "$tmp/out/canary.txt"
    for key in first second; do
        echo "$key"
        printf "$key %s\n" identity check 'check line 2'
    done
} | cmp -s - "$tmp/out/texts.txt"
check "the disk check looks for the canary and, for both keys, the key, the seed and the identity" $?
disk INCONCLUSIVE 'texts=8 files=9 unsearched=0 canary=1 secret=0 unreadable=0'
disk INCONCLUSIVE 'texts=9 files=9 unsearched=0 canary=1 secret=0 unreadable=1'
disk INCONCLUSIVE 'texts=9 files=9 unsearched=0 canary=0 secret=0 unreadable=0'
disk INCONCLUSIVE 'texts=9 files=9 unsearched=3 canary=1 secret=0 unreadable=0'
grep -q 'lines "unreadable folder:" above name them' "$tmp/said.txt"
check "the disk check says where the folders that could not be searched are named" $?
# The same function with the real scanner, on a tree with one closed folder.
mkdir -p "$tmp/closed/out" "$tmp/closed/files/shut"
chmod 000 "$tmp/closed/files/shut"
{
    printf 'set -u\nOUT=%s KEY=synthetic-first-key-0000 OTHER_KEY=synthetic-second-key-0000 PASSED=0 FAILED=0 UNDECIDED=0\n' "$tmp/closed/out"
    echo 'derive() { echo "$1 $2 line 1"; [ "$2" != check ] || echo "$1 $2 line 2"; }; sysctl() { :; }'
    printf 'scan_disk() { %s -I -S -B scan-disk.py 0 "$1" "$OUT" %s; }\n' "$python" "$tmp/closed/files"
    function_of run.sh result
    function_of run.sh check_disk
    echo 'printf "%s\n" synthetic-text-number-one synthetic-text-number-two | scan_disk /dev/null >"$OUT/unlistable.txt"; check_disk'
} >"$tmp/closed.sh"
/bin/bash "$tmp/closed.sh" >"$tmp/said.txt" 2>&1
grep -q "^unreadable folder: .*$tmp/closed/files/shut" "$tmp/said.txt" && grep -q '^INCONCLUSIVE | identity never on disk | .*unsearched=1 canary=1 secret=0 unreadable=0$' "$tmp/said.txt"
check "one closed folder makes the disk check INCONCLUSIVE, and the output names it" $?
echo synthetic-first-key-0000 >"$tmp/closed/files/leak.txt"
/bin/bash "$tmp/closed.sh" >"$tmp/said.txt" 2>&1
grep -q '^FAIL | identity never on disk | .*unsearched=1 canary=1 secret=1 unreadable=0$' "$tmp/said.txt" && ! grep -q '^INCONCLUSIVE' "$tmp/said.txt"
check "a key in another place is a FAIL although one folder is closed" $?
chmod 700 "$tmp/closed/files/shut"
disk INCONCLUSIVE 'texts=9 files=9 unsearched=10 canary=1 secret=0 unreadable=0'
disk FAIL "$found"$'\n'"texts=9 files=9 unsearched=3 canary=1 secret=1 unreadable=0"
disk FAIL "$found"$'\n'"texts=8 files=9 unsearched=3 canary=0 secret=1 unreadable=1"
disk FAIL "$found" 1
disk INCONCLUSIVE 'texts=9 files=9 unsearched=0 canary=1 secret=0 unreadable=0' 1

# ---- The verdict rules of run.sh, with a stub for everything around the rule ----
rule() { # name, functions of run.sh, stubs and the call
    {
        printf 'set -u\nHERE=%s OUT=%s PASSED=0 FAILED=0 UNDECIDED=0\n' "$tmp/rules" "$tmp/rules/out"
        for name in result $2; do function_of run.sh "$name"; done
        sed -n '/^error_line() /p; /^memory_line() /p' run.sh
        printf '%s\n' "$3"
    } >"$tmp/rule-$1.sh"
}
ruled() { # rule, start of the wanted line, what happens. The variables before the call make it happen.
    local name wanted=$2
    /bin/bash "$tmp/rule-$1.sh" >"$tmp/said.txt" 2>&1
    grep -q "^$2" "$tmp/said.txt" || { check "$1, $3: $2" 1; return; }
    # A wanted verdict, with or without a return code before it, is the only verdict of its check; a wanted verdict that names no check is the only verdict.
    # The check is named only when a field follows it, so a pattern in its place names none.
    [[ $wanted =~ ^[0-9]+\ (.*)$ ]] && wanted=${BASH_REMATCH[1]}
    case $wanted in
        PASS\ \|\ * | FAIL\ \|\ * | INCONCLUSIVE\ \|\ *)
            name=${wanted#* | }
            case $name in
                *' | '*) name=${name%% | *} ;;
                *) name= ;;
            esac
            [ "$(verdicts "$name")" = 1 ] ;;
    esac
    check "$1, $3: $2" $?
}
mkdir -p "$tmp/rules/out"

rule round_trips check_round_trips 'BIG_BYTES=9 RECIPIENT_1=one KEY=key
encrypt() { STDERR=$OUT/stderr.$1.txt; echo "age: error: stub" >"$STDERR"; : >"$4"; [ "$1" != "${BROKEN-}" ] || return "${CODE-1}"; }
check_accepted() { echo "accepted $1 | $2 $3 ${4##*/} ${5##*/}"; }
check_round_trips'
for writer in rust go; do
    BROKEN=$writer ruled round_trips "FAIL | stream of 9 bytes, written by $writer | .*age: error: stub.*/stderr.$writer.txt" 'an encrypt call fails, and the line names its error file'
    CODE=90 BROKEN=$writer ruled round_trips "INCONCLUSIVE | stream of 9 bytes, written by $writer | .*/stderr.$writer.txt" 'the plaintext does not reach the writer'
    for code in 1 90; do
        CODE=$code BROKEN=$writer /bin/bash "$tmp/rule-round_trips.sh" >"$tmp/said.txt" 2>&1
        grep -q "^[A-Z]* | stream of 9 bytes, written by $writer | " "$tmp/said.txt" && ! grep -q "^accepted .*, written by $writer, " "$tmp/said.txt"
        check "round_trips, the encrypt call of $writer ends with exit $code: no reader gets its file" $?
    done
    for reader in rust go; do
        ruled round_trips "accepted stream of 9 bytes, written by $writer, read by $reader | $reader key big.$writer.age big.plain$" 'each file is read by each reader'
    done
done

grep -qx 'BIG_BYTES=104857600' run.sh
check "the large plaintext of run.sh has 104857600 bytes" $?

rule seed_control check_seed_control 'KEY=key BIN=bin SANDBOX=(sandbox)
derive() { echo "$*"; }
sandbox() { echo "$(cat) for $*"; return "$CODE"; }
check_seed_control'
CODE=3 ruled seed_control 'PASS | ' 'the wrong seed is refused'
CODE=0 ruled seed_control 'INCONCLUSIVE | ' 'the wrong seed is accepted'
CODE=2 ruled seed_control 'INCONCLUSIVE | ' 'the seeds could not be compared'
CODE=3 ruled seed_control 'key check for bin/rust-age seed-check unterminated$' 'the Rust side makes the wrong seed from the label without its zero byte'

# The recovery key of a stub vector starts with the exit code of derivation_agrees. FAULT is run before the check, for example to put a function in the place of tr or wc.
rule vectors check_vectors 'SYNTHETIC_KEYS=${KEYS-0-a} SANDBOX=(sandbox)
sandbox() { "$@"; }
rm -f "$HERE/vectors.tsv"
[ -z "${VECTORS+set}" ] || printf "$VECTORS" >"$HERE/vectors.tsv"
derivation_agrees() { RECIPIENT=recipient; return "${1%%-*}"; }
vector_of() { [ -z "${BROKEN-}" ] && printf "%s\tseed\tdigest\t%s\n" "$1" "$RECIPIENT"; }
eval "${FAULT-}"
check_vectors'
vector() { # key, seed, identity checksum, recipient. Prints the line with its tabs as printf reads them.
    printf '%s\\t%s\\t%s\\t%s\\n' "$1" "${2-seed}" "${3-digest}" "${4-recipient}"
}
first=$(vector 0-a) second=$(vector 0-b)
other_set() { # how many vectors are repeated or not expected, how many are missing, of how many, what happens
    ruled vectors "INCONCLUSIVE | pinned vectors | repeated or not expected: $1, missing: $2 of $3\$" "$4"
}
ruled vectors 'INCONCLUSIVE | pinned vectors | vectors.tsv is missing or empty' 'there is no file'
VECTORS='' ruled vectors 'INCONCLUSIVE | pinned vectors | vectors.tsv is missing or empty' 'the file is empty'
VECTORS='# comment\n' ruled vectors 'INCONCLUSIVE | pinned vectors | vectors.tsv holds no vector' 'the file holds a comment only'
VECTORS="# comment\n$first" ruled vectors 'PASS | pinned vectors | 1 vectors match' 'all agree'
KEYS='0-a 0-b' VECTORS="$second$first" ruled vectors 'PASS | pinned vectors | 2 vectors match' 'two keys have two vectors, in any order'
KEYS='0-a 0-b' VECTORS=$first other_set 0 1 2 'a vector is missing'
VECTORS="$first$first" other_set 1 0 1 'there is a vector too many'
KEYS='0-a 0-b 0-c' VECTORS="$first$first$first" other_set 2 2 3 'one vector stands there three times'
KEYS='0-a 0-b' VECTORS="$first$first" other_set 1 1 2 'one vector stands in the place of another'
VECTORS=$second other_set 1 1 1 'a key is not a synthetic one'
VECTORS=$(vector '0-*') other_set 1 1 1 'a key is a pattern that fits a synthetic one'
VECTORS="$(vector 0-a other)$second" ruled vectors 'FAIL | pinned vectors | 1 of 2' 'a seed differs'
VECTORS="$(vector 0-a seed other)$second" ruled vectors 'FAIL | pinned vectors | 1 of 2' 'an identity checksum differs'
VECTORS="$(vector 0-a seed digest other)$second" ruled vectors 'FAIL | pinned vectors | 1 of 2' 'a recipient differs'
VECTORS="$(vector 0-a seed digest 'recipient\tmore')$second" ruled vectors 'FAIL | pinned vectors | 1 of 2' 'a vector has a column too many'
for byte in 0 001 015 377; do
    VECTORS=$(vector 0-a "se\\${byte}ed") ruled vectors 'FAIL | pinned vectors | vectors.tsv holds a byte that is not' "a line holds byte $byte (octal)"
done
VECTORS="# com\0ment\n$first" ruled vectors 'FAIL | pinned vectors | vectors.tsv holds a byte that is not' 'a comment line holds a zero byte'
uncounted() { # what happens, the fault
    VECTORS=$first FAULT=$2 ruled vectors 'INCONCLUSIVE | pinned vectors | the bytes of vectors.tsv could not be counted' "$1"
}
uncounted 'the file cannot be read' 'chmod 000 "$HERE/vectors.tsv"'
for tool in tr wc; do
    uncounted "$tool does not run" "$tool() { return 127; }"
    uncounted "$tool does its work but ends with an error" "$tool() { command $tool \"\$@\"; return 1; }"
    uncounted "$tool ends without an error but prints nothing" "$tool() { cat >/dev/null; }"
done
uncounted 'tr prints all that it reads' 'tr() { cat; }'
uncounted 'tr prints a text' 'tr() { cat >/dev/null; echo text; }'
uncounted 'tr stops early' 'tr() { command tr "$@" | head -c 5; }'
uncounted 'wc prints a text' 'wc() { cat >/dev/null; echo text; }'
for number in 0 9; do
    uncounted "wc prints $number for every input" "wc() { cat >/dev/null; echo $number; }"
done
VECTORS="$(vector 1-a)$second" ruled vectors 'FAIL | pinned vectors | 1 of 2' 'the implementations disagree'
VECTORS="$(vector 2-a)$second" ruled vectors 'INCONCLUSIVE | pinned vectors | 1 of 2' 'a vector could not be compared'
VECTORS="$(vector 1-a)$(vector 2-a)" ruled vectors 'FAIL | pinned vectors | 1 of 2' 'one vector differs and one could not be compared'
BROKEN=1 VECTORS=$first ruled vectors 'INCONCLUSIVE | pinned vectors | 1 of 1' 'the script gives no vector to compare with'

rule decrypt 'new_call decrypt' 'CALLS=0 BIN=$HERE SANDBOX=(/usr/bin/env)
derive() { echo stub; [ "${BROKEN-}" != script ]; }
cat() { command cat; [ "${BROKEN-}" != output ]; }
decrypt rust key file
echo "exit $?"'
stub "$tmp/rules/rust-age" 'cat >/dev/null; exit "${CODE-0}"'
ruled decrypt 'exit 0$' 'the reader accepts the file'
CODE=3 ruled decrypt 'exit 3$' 'the reader refuses the file'
BROKEN=script ruled decrypt 'exit 90$' 'the derivation script fails'
BROKEN=output ruled decrypt 'exit 90$' 'the plaintext cannot be written'

rule encrypt 'new_call encrypt' 'CALLS=0 BIN=$HERE/writer
head -c 200000 /dev/zero >"$OUT/full.txt"
encrypt rust recipient "${PLAINTEXT-$OUT/full.txt}" "$OUT/written.age"
echo "exit $?"'
mkdir "$tmp/rules/writer"
stub "$tmp/rules/writer/rust-age" '[ -n "${DEAF-}" ] || cat >/dev/null; exit "${CODE-0}"'
ruled encrypt 'exit 0$' 'the writer accepts the plaintext'
CODE=3 ruled encrypt 'exit 3$' 'the writer fails'
CODE=3 DEAF=1 ruled encrypt 'exit 3$' 'the writer fails before it has read the plaintext'
DEAF=1 ruled encrypt 'exit 0$' 'the writer leaves plaintext unread and reports no error, which the comparison finds'
PLAINTEXT=/nonexistent ruled encrypt 'exit 90$' 'the plaintext cannot be read'

rule new_call new_call 'CALLS=0
for turn in one two; do new_call; echo "$turn ${STDERR##*/} ${PLAIN##*/}"; done'
ruled new_call 'one stderr.1.txt plain.1.out$' 'the first call has its own files'
ruled new_call 'two stderr.2.txt plain.2.out$' 'the second call has its own files'

# Each program is a stub that prints its name and its arguments.
mkdir "$tmp/rules/bin"
for program in rust-age age; do stub "$tmp/rules/bin/$program" 'cat >/dev/null; echo "${0##*/} $*"'; done
rule programs 'new_call encrypt decrypt' 'CALLS=0 BIN=$HERE/bin SANDBOX=(/usr/bin/env)
derive() { echo stub; }
echo text >"$OUT/full.txt"
for side in rust go; do
    encrypt "$side" recipient "$OUT/full.txt" "$OUT/written.age"; echo "$side writes: $(cat "$OUT/written.age")"
    decrypt "$side" key file; echo "$side reads: $(cat "$PLAIN")"
done'
ruled programs 'rust writes: rust-age encrypt recipient$' 'encrypt starts the program of its writer'
ruled programs 'go writes: age -r recipient$' 'encrypt starts the program of its writer'
ruled programs 'rust reads: rust-age decrypt file$' 'decrypt starts the program of its reader'
ruled programs 'go reads: age -d -i - file$' 'decrypt starts the program of its reader'

# The number is what check_accepted returns: 0 lets the bad files that follow a control be tested.
rule accepted 'never_started check_accepted' 'PLAIN=$OUT/plain.txt STDERR=$OUT/stderr.txt
decrypt() { echo "refused: stub" >"$STDERR"; printf %s "$RELEASED" >"$PLAIN"; return "${CODE-0}"; }
printf "full text" >"$OUT/full.txt"
line=$(check_accepted stub rust key file "$OUT/full.txt")
echo "$? $line"'
RELEASED='full text' ruled accepted '0 PASS | ' 'the plaintext is equal'
RELEASED='full' ruled accepted '1 FAIL | .*/stderr.txt$' 'the plaintext is short'
RELEASED='full test' ruled accepted '1 FAIL | .*/stderr.txt$' 'the plaintext differs'
CODE=3 RELEASED='full text' ruled accepted '1 FAIL | .*/stderr.txt$' 'the reader ends with an error'
CODE=90 RELEASED='full text' ruled accepted '1 INCONCLUSIVE | .*/stderr.txt$' 'the pipe fails'
for code in 71 126 127; do
    CODE=$code RELEASED='' ruled accepted '1 INCONCLUSIVE | .*/stderr.txt$' "the reader did not start, exit $code"
done
CODE=71 RELEASED='full' ruled accepted '1 FAIL | .*/stderr.txt$' 'the reader wrote plaintext, so it did start'
for code in 1 2 3 101; do
    CODE=$code RELEASED='' ruled accepted '1 FAIL | .*/stderr.txt$' "the reader fails without any plaintext, exit $code"
done

rule bad_files check_bad_files "$(lines run.sh DAMAGES= PASSED=)"'
KEY=key OTHER_KEY=other-key RECIPIENT_1=one RECIPIENT_2=two PY=py
encrypt() { STDERR=$OUT/stderr.txt; echo "age: error: stub" >"$STDERR"; echo "$1 $2" >"$4"; [ "$1 $2" != "${BROKEN-}" ]; }
check_accepted() { echo "accepted $1 | $2 $3 ${4##*/} ${5##*/}"; [ "$1" != "${BROKEN-}" ]; }
check_refused() { echo "refused $1 | $2 $3 ${4##*/} ${5##*/}"; }
py() { case ${BROKEN-} in "$4 fails") return 2 ;; "$4 unchanged") cp "$5" "$6" ;; *) echo "$4" >"$6" ;; esac; }
check_bad_files'
bad_files() { # how many bad files are tested, start of a wanted line, what happens
    ruled bad_files "$2" "$3"
    [ "$(grep '^refused ' "$tmp/said.txt" | sort -u | wc -l)" -eq "$1" ]
    check "bad_files, $3: $1 bad files are tested" $?
}
pair='written by go, read by rust'
bad_files 60 "refused misaddressed, $pair | rust key other.go.age small.plain$" 'nothing is wrong'
bad_files 60 "refused truncated-one-byte, $pair | rust key damaged.age small.plain$" 'nothing is wrong'
bad_files 60 "accepted control, untouched file, $pair | rust key small.go.age small.plain$" 'nothing is wrong'
bad_files 60 "accepted control, other recipient's own key, $pair | rust other-key other.go.age small.plain$" 'nothing is wrong'
BROKEN='go one' bad_files 30 'INCONCLUSIVE | bad files, written by go | .*/stderr.txt$' 'the file is not written'
BROKEN='go two' bad_files 30 'INCONCLUSIVE | bad files, written by go | .*/stderr.txt$' 'the file for the other recipient is not written'
BROKEN="control, untouched file, $pair" bad_files 45 "INCONCLUSIVE | bad files, $pair | " 'the first control fails'
BROKEN="control, other recipient's own key, $pair" bad_files 45 "INCONCLUSIVE | bad files, $pair | " 'the second control fails'
BROKEN='tampered-nonce fails' bad_files 56 "INCONCLUSIVE | tampered-nonce, $pair | " 'a damaged copy is not made'
BROKEN='tampered-nonce unchanged' bad_files 56 "INCONCLUSIVE | tampered-nonce, $pair | " 'a damaged copy is equal to the file'

rule header check_header "BIN=$tmp/rules PY=$python"'
{ for type in $TYPES; do echo "-> $type argument"; done; echo "--- mac"; echo "-> other data"; } >"$OUT/big.stub.age"
json=
for type in ${INSPECT-$TYPES}; do json="$json${json:+, }\"$type\""; done
echo "{\"stanza_types\": [$json]}" >"$HERE/age-inspect.json"
check_header stub'
stub "$tmp/rules/age-inspect" 'cat "$0.json"; exit "${CODE-0}"'
TYPES=mlkem768x25519 ruled header 'PASS | ' 'one stanza'
TYPES='mlkem768x25519 x-grease' ruled header 'INCONCLUSIVE | ' 'one stanza and a grease stanza'
TYPES='' ruled header 'FAIL | ' 'no stanza'
TYPES=x-grease ruled header 'FAIL | ' 'a grease stanza only'
TYPES='mlkem768x25519 mlkem768x25519' ruled header 'FAIL | ' 'two stanzas'
TYPES='mlkem768x25519 X25519' ruled header 'FAIL | ' 'a stanza of another type'
TYPES=mlkem768x25519 INSPECT='mlkem768x25519 X25519' ruled header 'INCONCLUSIVE | ' 'age-inspect lists another stanza'
TYPES=mlkem768x25519 INSPECT='"' ruled header 'INCONCLUSIVE | ' 'the output of age-inspect cannot be read'
TYPES=mlkem768x25519 CODE=1 ruled header 'INCONCLUSIVE | ' 'age-inspect lists the stanza and then fails'

rule scan_disk scan_disk 'STARTED=7 PY=python SANDBOX=(echo) HOME=/home
getconf() { echo "$1"; }
scan_disk record'
ruled scan_disk "python -I -S -B $tmp/rules/scan-disk.py 7 record $tmp/rules/out $tmp/rules DARWIN_USER_TEMP_DIR DARWIN_USER_CACHE_DIR /private/tmp /private/var/tmp /home/.bash_history /home/.zsh_history /home/.zsh_sessions$" 'it runs with -I and -S, and gets the start time, the record and every place'

# ---- main calls every check and turns the verdicts into the exit code ----
checks=$(sed -n 's/^\(check_[a-z_]*\)() {.*/\1/p' run.sh)
rule main 'new_recovery_key main' "$(for name in $checks; do echo "$name() { echo \"called $name \${1-}\"; }"; done)"'
check_disk() { echo "called check_disk"; result "$VERDICT" stub stub; }
BIG_BYTES=9 SMALL_BYTES=9 SYNTHETIC_KEYS=stub SANDBOX=(/usr/bin/env)
stop() { exit 2; }
require_guest() { :; }
new_output() { :; }
sysctl() { :; }
prepare() { [ "$VERDICT" != none ] || stop; }
date() { echo 1000; }
tee() { command tee "$@"; [ -z "${TORN-}" ]; }
scan_disk() { cat >/dev/null; echo "started at $STARTED"; }
derivation_agrees() { RECIPIENT=stub; }
('"$(sed -n '/^require_guest >/,$p' run.sh)"')
echo "exit $?"'
VERDICT=none ruled main 'exit 2$' 'the setup stops'
VERDICT=FAIL ruled main 'exit 1$' 'a check fails'
TORN=1 VERDICT=PASS ruled main 'exit 2$' 'raw.txt cannot be written'
VERDICT=INCONCLUSIVE ruled main 'Checks: 0 PASS, 0 FAIL, 2 INCONCLUSIVE' 'a check is undecided'
VERDICT=PASS ruled main 'Checks: 1 PASS, 0 FAIL, 1 INCONCLUSIVE' 'a check passes'
VERDICT=PASS ruled main 'exit 3$' 'only the CI clause is open'
VERDICT=PASS ruled main 'INCONCLUSIVE | vectors committed and checked in CI | ' 'the CI clause is never decided here'
VERDICT=PASS ruled main 'started at 1000$' 'the start time is the time of the start'
# check_accepted and check_refused are called by other checks, tested above.
for name in $checks 'check_header rust' 'check_header go'; do
    case $name in check_accepted | check_refused) continue ;; esac
    VERDICT=PASS ruled main "called $name" 'it calls the check'
done

# ---- raw.txt names the synthetic keys by number ----
{
    cat "$tmp/verdicts.sh"
    sed -n '/^SYNTHETIC_KEYS=/p' lib.sh
    printf 'KEY=%s\nmain() {\n' 7777777777777777777777777W
    lines run.sh '    number=0' '    check_vectors'
    printf '}\nmain\n'
} >"$tmp/names.sh"
SCRIPT=0 SEED=0 ENCODE=0 ACCEPT=0 KEYGEN=0 CRATE=age1pq1same /bin/bash "$tmp/names.sh" >"$tmp/said.txt" 2>&1
[ "$(grep -c '^PASS | derivation, ' "$tmp/said.txt")" = 6 ] &&
    [ "$(grep -c '^PASS | derivation, synthetic key [1-5] | ' "$tmp/said.txt")" = 5 ] &&
    ! grep -qE '[0-9A-HJKMNP-TV-Z]{26}' "$tmp/said.txt"
check "run.sh prints no recovery key in the derivation checks" $?

# ---- The Go tool keeps its own files in target/ ----
# The lines run with stub programs only. The stub writes where the real tool keeps its usage counters.
build_home="$tmp/build-home"
mkdir -p "$tmp/build/go-reference" "$build_home" "$tmp/build-bin"
printf 'name = "age"\n' >"$tmp/build/Cargo.lock"
for tool in cp grep mkdir mv rm touch; do ln -s "$(command -v "$tool")" "$tmp/build-bin/$tool"; done
stub "$tmp/build-bin/rustc" 'echo "rustc 1.100.1 (stub)"'
stub "$tmp/build-bin/cargo" '[ "$1" != --version ] || exit "${NO_VERSION-0}"
mkdir -p "$CARGO_TARGET_DIR/release"; touch "$CARGO_TARGET_DIR/release/kexat-spike-f5-sp-6"; echo "HOME=$HOME" >"$CARGO_TARGET_DIR/home.txt"'
stub "$tmp/build-bin/go" 'mkdir -p "$HOME/Library/Application Support/go/telemetry"
echo "$1" >>"$CALLS"
case $1 in
    env) echo go1.27.5 ;;
    version)
        shift 2
        for file; do
            age=v1.4.0
            [ "${file##*/}" != "${OTHER_AGE-}" ] || age=v1.4.1
            echo "$file: go1.27.5"
            echo "dep filippo.io/age $age h1:${SUM-1WiolPTPrUqRHJEnqIBkUs31omwmDJTLFwVln7MHorI=}"
        done ;;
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
grep -q STARTED "$tmp/said.txt" && [ "$(tr '\n' ' ' <"$tmp/go-calls.txt")" = 'env build version version version version version ' ]
check "the lines of build.sh run to the end with stub programs" $?
[ -z "$(ls -A "$build_home")" ] && [ -n "$(find "$tmp/build/target" -name telemetry)" ]
check "every go command of build.sh keeps its usage counters in target/" $?
grep -qxF "HOME=$build_home" "$tmp/build/target/cargo/home.txt"
check "the other commands of build.sh keep the user's HOME" $?

: >"$tmp/go-calls.txt"
SHASUM=1 CALLS="$tmp/go-calls.txt" HOME="$build_home" PATH="$tmp/build-bin" /bin/bash "$tmp/build-part.sh" >"$tmp/said.txt" 2>&1
grep -q 'cannot record the checksums' "$tmp/said.txt" && [ "$(verdicts)" = 1 ] && [ ! -e "$tmp/build/target/bin.sha256" ]
check "build.sh leaves no checksum list when it cannot finish it" $?

build_stops() { # what is wrong, words of the refusal. The variables before the call make it wrong.
    CALLS="$tmp/go-calls.txt" HOME="$build_home" PATH="$tmp/build-bin" /bin/bash "$tmp/build-part.sh" >"$tmp/said.txt" 2>&1
    ! grep -q STARTED "$tmp/said.txt" && grep -q "$2\$" "$tmp/said.txt" && [ "$(verdicts)" = 1 ]
    check "build.sh stops: $1" $?
}
for program in age age-keygen age-inspect encodecheck; do
    OTHER_AGE=$program build_stops "another age version in $program only" "$program does not carry the pinned age version and checksum"
done
SUM=stub build_stops 'another age checksum' 'does not carry the pinned age version and checksum'
NO_VERSION=1 build_stops 'a version cannot be recorded' 'cannot record the versions'

# ---- Step 9 of the README copies no file that may hold a key ----
# The commands of the step run as they are written, in both shells, on stub files. The one that copies the vectors is left out: they are synthetic.
mkdir "$tmp/evidence"
grep '^9\. ' README.md | grep -oE '`[^`]*`' | tr -d '`' | grep -E '^(mkdir |out=|sed |for |grep )' |
    sed "s|<output directory of step 7>|$tmp/evidence|" >"$tmp/step9.sh"
account=$(id -un)
# The lines of the disk scan come from scan-disk.py itself: a key in raw.txt and in an error file, an error file that cannot be read, and a canary.
mkdir -p "$tmp/scanned/key" "$tmp/scanned/locked" "$tmp/scanned/empty"
echo synthetic-canary-0123456789 >"$tmp/scanned/canary.txt"
for file in raw.txt stderr.1.txt; do echo "$scan_key" >"$tmp/scanned/key/$file"; done
echo "$scan_key" >"$tmp/scanned/locked/stderr.1.txt"
chmod 000 "$tmp/scanned/locked/stderr.1.txt"
real_scan() { # how many texts, path. Prints the lines of scan-disk.py.
    local turn
    {
        echo synthetic-canary-0123456789
        echo "$scan_key"
        for ((turn = 3; turn <= $1; turn++)); do echo "synthetic-text-$turn-0123456789"; done
    } | "$python" -I -S -B scan-disk.py 0 /dev/null "$2"
}
last_line=$(real_scan 9 "$tmp/scanned/canary.txt" | tail -n 1)
first_scan_line=$(real_scan 2 "$tmp/scanned/canary.txt" | tail -n 1)
short_scan_line=$(real_scan 9 "$tmp/scanned/empty" | tail -n 1)
found_in_raw=$(real_scan 9 "$tmp/scanned/key" | grep '^key material found in: .*/raw\.txt$')
found_in_error_file=$(real_scan 9 "$tmp/scanned/key" | grep '^key material found in: .*/stderr\.1\.txt$')
unreadable_error_file=$(real_scan 9 "$tmp/scanned/locked" | grep "^unreadable file: '.*/stderr\.1\.txt'\$")
chmod 600 "$tmp/scanned/locked/stderr.1.txt"
[ "${last_line%% *}" = texts=9 ] && [ "${last_line##* canary=1 }" = 'secret=0 unreadable=0' ] && [ "${first_scan_line%% *}" = texts=2 ] &&
    [ "${short_scan_line##* canary=0 }" = 'secret=0 unreadable=0' ] && [ -n "$found_in_raw" ] && [ -n "$found_in_error_file" ] && [ -n "$unreadable_error_file" ]
check "scan-disk.py prints the lines that the step 9 cases use" $?
collects() { # what happens, files that are copied, last line of the scan, a line in raw.txt, a line in the named error file
    local shell
    {
        printf 'Output directory: /Users/%s/out\nPASS | first | evidence\n' "$account"
        printf 'FAIL | second | %s, error file /Users/%s/out/stderr.1.txt\n%s\n%s\nINCONCLUSIVE | setup | reason\n' "${EVIDENCE-text}" "$account" "${4-}" "$3"
    } >"$tmp/evidence/raw.txt"
    printf '/Users/%s/file\n%s\n' "$account" "${5-}" >"$tmp/evidence/stderr.1.txt"
    echo unnamed >"$tmp/evidence/stderr.2.txt"
    for shell in bash zsh; do
        rm -rf "$tmp/collect"
        mkdir "$tmp/collect"
        (cd "$tmp/collect" && HOME="$tmp/collect" "/bin/$shell" "$tmp/step9.sh") >"$tmp/said.txt" 2>&1
        [ -d "$tmp/collect/f5-sp-6-out" ] &&
            [ "$(cd "$tmp/collect/f5-sp-6-out" && find . -type f ! -name verdicts.txt | sort | tr '\n' ' ')" = "$2" ] &&
            ! grep -rqE "$account|$scan_key|^goroutine|^runtime stack" "$tmp/collect" &&
            [ "$(grep '^not copied: ' "$tmp/said.txt" | tr '\n' ' ')" = "$(for file in raw.txt stderr.1.txt; do
                case " $2" in *" ./$file "*) ;; *) printf 'not copied: %s ' "$file" ;; esac
            done)" ]
        check "step 9 in $shell, $1: it copies ${2:-nothing} and names each other file as not copied" $?
        [ "$(cat "$tmp/collect/f5-sp-6-out/verdicts.txt" 2>/dev/null | tr '\n' ',')" = 'PASS | first ,FAIL | second ,INCONCLUSIVE | setup | reason,' ]
        check "step 9 in $shell, $1: verdicts.txt holds each verdict without its evidence" $?
    done
}
collects 'the scan found no key' './raw.txt ./stderr.1.txt ' "$last_line"
EVIDENCE=$scan_key collects 'the scan found a key in raw.txt' './stderr.1.txt ' "$last_line" "$found_in_raw"
collects 'the scan found a key in the error file' './raw.txt ' "$last_line" "$found_in_error_file" "$scan_key"
collects 'the scan could not read the error file' './raw.txt ' "$last_line" "$unreadable_error_file" "$scan_key"
EVIDENCE=$scan_key collects 'the last scan did not run' '' "$first_scan_line" '' "$scan_key"
EVIDENCE=$scan_key collects 'the last scan did not reach the output directory' '' "$short_scan_line" '' "$scan_key"
collects 'raw.txt holds a crash trace' './stderr.1.txt ' "$last_line" 'goroutine 1 [running]:'
collects 'the error file holds a crash trace' './raw.txt ' "$last_line" '' 'goroutine 1 [running]:'
collects 'raw.txt holds a runtime stack trace' './stderr.1.txt ' "$last_line" 'runtime stack:'
collects 'the error file holds a runtime stack trace' './raw.txt ' "$last_line" '' 'runtime stack:'
# The tester writes the reason for each file that is not copied. Each of the four reasons of step 9 is checked by one fixed phrase, except the first, which has one phrase for each of its two cases: the scan did not reach the end, or did not get all 9 texts; a key was found in the file or it could not be read; a Go crash trace; a missing error file.
for phrase in 'did not search the output directory to the end' 'did not get all 9 texts' 'the scan found a key in the file or could not read it' \
    'the file holds the crash trace of a Go program' 'the error file is missing, and `No such file or directory` stands above the line'; do
    grep '^9\. ' README.md | grep -qF "$phrase"
    check "step 9 names a reason for a file that is not copied: $phrase" $?
done
# A second try finds the folder of the first one. It starts in $HOME, as the tester does.
way_back=$(grep '^9\. ' README.md | grep -oE '`[^`]*`' | tr -d '`' | grep -xF 'rm -r ~/f5-sp-6-out')
again() { # shell, what is typed before the commands. Leaves the names of all files in the home folder in $left.
    rm -rf "$tmp/collect"
    mkdir -p "$tmp/collect/f5-sp-6-out"
    echo first >"$tmp/collect/f5-sp-6-out/first-try.txt"
    { printf '%s\n' "$2"; cat "$tmp/step9.sh"; } >"$tmp/again.sh"
    (cd "$tmp/collect" && HOME="$tmp/collect" "/bin/$1" "$tmp/again.sh") >"$tmp/said.txt" 2>&1
    left=$(cd "$tmp/collect" && find . -type f | sort | tr '\n' ' ')
}
collects 'the first try' './raw.txt ./stderr.1.txt ' "$last_line"
for shell in bash zsh; do
    again "$shell" ''
    [ "$left" = './f5-sp-6-out/first-try.txt ' ] && grep -q 'File exists' "$tmp/said.txt"
    check "step 9 in $shell, a second try: it stops at mkdir and writes no file" $?
    again "$shell" "$way_back"
    [ "$left" = './f5-sp-6-out/raw.txt ./f5-sp-6-out/stderr.1.txt ./f5-sp-6-out/verdicts.txt ' ]
    check "step 9 in $shell, a second try after the way back: it copies the files again" $?
done

echo "failed checks: $failures"
[ "$failures" = 0 ]

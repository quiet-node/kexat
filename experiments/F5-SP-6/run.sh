#!/bin/bash
# F5/SP-6: does the Rust age crate write and read mlkem768x25519 backups that the Go reference reads and writes?
# Runs only in a disposable macOS guest, as the ordinary guest user, after build.sh. It never asks for root.
# Every check prints PASS, FAIL or INCONCLUSIVE with its evidence. No key is ever printed.
HERE=$(cd "$(dirname "$0")" && pwd) || exit 2
# shellcheck source=lib.sh
. "$HERE/lib.sh"

# The label reading used for the encrypted files: the text of ADR 0016 as accepted.
READING=raw
BIG_BYTES=104857600
SMALL_BYTES=200000 # three full chunks of 65536 bytes and a short one
DAMAGES="tampered-stanza-argument tampered-stanza-body tampered-stanza-added tampered-header-mac tampered-nonce
tampered-first-chunk tampered-chunks-swapped tampered-last-byte tampered-byte-appended
truncated-in-header truncated-after-header truncated-in-chunk truncated-last-chunk truncated-one-byte"
PASSED=0
FAILED=0
UNDECIDED=0
CALLS=0

# Gives each encrypt and decrypt call its own error file, and each decrypt call its own plaintext file, so that the disk scan at the end sees them all.
new_call() {
    CALLS=$((CALLS + 1))
    STDERR="$OUT/stderr.$CALLS.txt"
    PLAIN="$OUT/plain.$CALLS.out"
}

result() { # verdict, check, evidence
    echo "$1 | $2 | $3"
    case $1 in
        PASS) PASSED=$((PASSED + 1)) ;;
        FAIL) FAILED=$((FAILED + 1)) ;;
        *) UNDECIDED=$((UNDECIDED + 1)) ;;
    esac
}

new_recovery_key() {
    LC_ALL=C "${SANDBOX[@]}" tr -dc '0-9A-HJKMNP-TV-Z' </dev/urandom | "${SANDBOX[@]}" head -c 26
}

check_derivation() { # name, recovery key, label reading
    derivation_agrees "$2" "$3"
    case $? in
        0) result PASS "derivation, $1, labels $3" "script and Rust side agree on the seed, script and Go library on its Bech32 text, crate and Go reference accept the identity and agree on the recipient" ;;
        1) result FAIL "derivation, $1, labels $3" "see the lines above" ;;
        *) result INCONCLUSIVE "derivation, $1, labels $3" "the comparison could not be made" ;;
    esac
}

# The seed comparison must notice a wrong seed.
check_seed_control() {
    { printf '%s\n' "$KEY"; derive "$KEY" terminated check; } |
        "${SANDBOX[@]}" "$BIN/rust-age" seed-check raw
    if [ $? = 3 ]; then
        result PASS "control, seed comparison" "a seed made with the other label reading is refused"
    else
        result INCONCLUSIVE "control, seed comparison" "a wrong seed was not refused, so the seed checks prove nothing"
    fi
}

check_vectors() {
    local reading key seed identity recipient status script_identity script_check
    local pairs=" " count=0 wrong=0 undecided=0 unexpected=0 wanted=0 missing
    if [ ! -f "$HERE/vectors.tsv" ]; then
        result INCONCLUSIVE "pinned vectors" "no vectors.tsv is committed yet"
        return
    fi
    # write-vectors.sh writes one vector for each synthetic key and each of the two label readings.
    for key in $SYNTHETIC_KEYS; do
        pairs="${pairs}raw:$key terminated:$key "
        wanted=$((wanted + 2))
    done
    # The second test keeps a last line that has no line feed.
    while IFS=$'\t' read -r reading key seed identity recipient <&3 || [ -n "$reading" ]; do
        case $reading in '#'*) continue ;; esac
        count=$((count + 1))
        # Each pair is taken off the list once, so a second vector for it is not expected.
        case $pairs in
            *" $reading:$key "*) pairs=${pairs/" $reading:$key "/ } ;;
            *) unexpected=$((unexpected + 1)) ;;
        esac
        derivation_agrees "$key" "$reading"
        status=$?
        if [ "$status" = 0 ]; then
            # The first line of the check output is the seed.
            if ! script_identity=$(derive "$key" "$reading" identity) ||
                ! script_check=$(derive "$key" "$reading" check); then
                status=2
            elif [ "$RECIPIENT" != "$recipient" ] || [ "$script_identity" != "$identity" ] ||
                [ "${script_check%%$'\n'*}" != "$seed" ]; then
                status=1
            fi
        fi
        case $status in
            0) ;;
            1) wrong=$((wrong + 1)) ;;
            *) undecided=$((undecided + 1)) ;;
        esac
    done 3<"$HERE/vectors.tsv"
    missing=$((wanted - count + unexpected))
    if [ "$count" = 0 ]; then
        result INCONCLUSIVE "pinned vectors" "vectors.tsv holds no vector"
    elif [ "$wrong" != 0 ]; then
        result FAIL "pinned vectors" "$wrong of $count vectors do not match, $undecided could not be compared"
    elif [ "$undecided" != 0 ]; then
        result INCONCLUSIVE "pinned vectors" "$undecided of $count vectors could not be compared"
    elif [ "$unexpected" != 0 ] || [ "$missing" != 0 ]; then
        result INCONCLUSIVE "pinned vectors" "repeated or not expected: $unexpected, missing: $missing of $wanted"
    else
        result PASS "pinned vectors" "$count vectors match"
    fi
}

# Encrypts from a pipe, so the writer cannot know the length beforehand.
# Returns the exit status of the writer, or 90 when the writer ended without an error but the plaintext could not be read.
encrypt() { # writer, recipient, plaintext file, encrypted file
    local command status
    new_call
    case $1 in
        rust) command=("$BIN/rust-age" encrypt "$2") ;;
        go) command=("$BIN/age" -r "$2") ;;
    esac
    # shellcheck disable=SC2002 # the pipe is the point: the writer must see a stream, not a file
    cat "$3" | /usr/bin/time -l "${command[@]}" 2>"$STDERR" >"$4"
    status=("${PIPESTATUS[@]}")
    [ "${status[1]}" = 0 ] || return "${status[1]}"
    # 141 means that the writer stopped reading. The comparison with the plaintext judges that.
    case ${status[0]} in 0 | 141) ;; *) return 90 ;; esac
}

# Pipes the output of the derivation script into the reader. The file is an argument, the identity is not.
# Returns the exit status of the reader, or 90 when the pipe around it failed.
decrypt() { # reader, recovery key, encrypted file. The plaintext goes to PLAIN.
    local command status
    new_call
    case $1 in
        rust) command=("$BIN/rust-age" decrypt "$3") ;;
        go) command=("$BIN/age" -d -i - "$3") ;;
    esac
    derive "$2" "$READING" identity |
        /usr/bin/time -l "${SANDBOX[@]}" "${command[@]}" 2>"$STDERR" |
        cat >"$PLAIN"
    status=("${PIPESTATUS[@]}")
    [ "${status[0]}" = 0 ] && [ "${status[2]}" = 0 ] || return 90
    return "${status[1]}"
}

error_line() { grep -m 1 -E '^(setup|refused|output|age: error): ' "$STDERR" || echo "no error text"; }
memory_line() { awk '/maximum resident set size/ { print "peak memory " $1 " bytes" }' "$STDERR"; }

# 71 comes from sandbox-exec, 126 and 127 from time or the shell: none of them started the reader. Neither reader ends with one of these codes, and a reader that wrote plaintext did start.
never_started() { # exit status of the reader
    case $1 in
        71 | 126 | 127) [ ! -s "$PLAIN" ] ;;
        *) return 1 ;;
    esac
}

check_accepted() { # check name, reader, recovery key, encrypted file, expected plaintext
    local status
    decrypt "$2" "$3" "$4"
    status=$?
    if [ "$status" = 90 ]; then
        result INCONCLUSIVE "$1" "the pipe around the reader failed, error file $STDERR"
    elif never_started "$status"; then
        result INCONCLUSIVE "$1" "the reader did not start: exit $status, error file $STDERR"
    elif [ "$status" != 0 ]; then
        result FAIL "$1" "exit $status, $(error_line), error file $STDERR"
    elif cmp -s "$5" "$PLAIN"; then
        result PASS "$1" "$(wc -c <"$PLAIN" | tr -d ' ') bytes equal, $(memory_line)"
        return 0
    else
        result FAIL "$1" "exit 0, but the plaintext differs, error file $STDERR"
    fi
    return 1
}

check_refused() { # check name, reader, recovery key, encrypted file, full plaintext
    local status released reason
    decrypt "$2" "$3" "$4"
    status=$?
    released=$(wc -c <"$PLAIN" | tr -d ' ')
    reason=$(error_line)
    if [ "$status" = 90 ]; then
        result INCONCLUSIVE "$1" "the pipe around the reader failed, error file $STDERR"
    elif never_started "$status"; then
        result INCONCLUSIVE "$1" "the reader did not start: exit $status, error file $STDERR"
    elif [ "$released" -ge "$(wc -c <"$5")" ]; then
        result FAIL "$1" "exit $status, but $released bytes came out, error file $STDERR"
    elif [ "$released" != 0 ] && ! head -c "$released" "$5" | cmp -s - "$PLAIN"; then
        result FAIL "$1" "exit $status, and the $released bytes that came out are not the start of the plaintext, error file $STDERR"
    else
        # Only the reader's own refusal of the file counts: a crash, a signal, a setup error or a refused identity is not one.
        case "$2 $status $reason" in
            "rust 3 refused: identity: "* | "go 1 age: error: reading "* | "go 1 age: error: failed to open input file "*)
                result FAIL "$1" "the file was not tested: exit $status, $reason, error file $STDERR" ;;
            "rust 3 refused: "* | "go 1 age: error: "*)
                result PASS "$1" "exit $status, $released bytes released before the error, $reason" ;;
            *) result FAIL "$1" "no clean refusal: exit $status, $reason, error file $STDERR" ;;
        esac
    fi
}

check_round_trips() {
    local writer reader status
    for writer in rust go; do
        encrypt "$writer" "$RECIPIENT_1" "$OUT/big.plain" "$OUT/big.$writer.age"
        status=$?
        if [ "$status" = 90 ]; then
            result INCONCLUSIVE "stream of $BIG_BYTES bytes, written by $writer" "the plaintext could not be read, error file $STDERR"
            continue
        elif [ "$status" != 0 ]; then
            result FAIL "stream of $BIG_BYTES bytes, written by $writer" "the encrypt call failed: $(error_line). Read $STDERR first: a cause outside the program, such as a full disk, gives the same verdict"
            continue
        fi
        echo "  written by $writer: $(wc -c <"$OUT/big.$writer.age" | tr -d ' ') bytes, $(memory_line)"
        for reader in rust go; do
            check_accepted "stream of $BIG_BYTES bytes, written by $writer, read by $reader" \
                "$reader" "$KEY" "$OUT/big.$writer.age" "$OUT/big.plain"
        done
    done
}

check_bad_files() {
    local writer reader damage name
    for writer in rust go; do
        if ! encrypt "$writer" "$RECIPIENT_1" "$OUT/small.plain" "$OUT/small.$writer.age" ||
            ! encrypt "$writer" "$RECIPIENT_2" "$OUT/small.plain" "$OUT/other.$writer.age"; then
            result INCONCLUSIVE "bad files, written by $writer" "the small files were not written: $(error_line), error file $STDERR"
            continue
        fi
        for reader in rust go; do
            name="written by $writer, read by $reader"
            # Without these two controls a refusal below would say nothing about the damage.
            if ! check_accepted "control, untouched file, $name" "$reader" "$KEY" "$OUT/small.$writer.age" "$OUT/small.plain" ||
                ! check_accepted "control, other recipient's own key, $name" "$reader" "$OTHER_KEY" "$OUT/other.$writer.age" "$OUT/small.plain"; then
                result INCONCLUSIVE "bad files, $name" "a control failed, so no refusal was tested"
                continue
            fi
            check_refused "misaddressed, $name" "$reader" "$KEY" "$OUT/other.$writer.age" "$OUT/small.plain"
            for damage in $DAMAGES; do
                if ! "$PY" -I -B "$HERE/mutate.py" "$damage" "$OUT/small.$writer.age" "$OUT/damaged.age" ||
                    cmp -s "$OUT/small.$writer.age" "$OUT/damaged.age"; then
                    result INCONCLUSIVE "$damage, $name" "the damaged copy was not made"
                    continue
                fi
                check_refused "$damage, $name" "$reader" "$KEY" "$OUT/damaged.age" "$OUT/small.plain"
            done
        done
    done
}

check_header() { # writer
    local types inspected wanted=0 grease=0 other=0 type evidence
    # Stanza lines start with "-> "; the header ends at the line that starts with "---".
    types=$(LC_ALL=C awk '/^---/ { exit } /^-> / { print $2 }' "$OUT/big.$1.age")
    inspected=$(set -o pipefail; "$BIN/age-inspect" --json "$OUT/big.$1.age" |
        "$PY" -I -B -c 'import json, sys; print("\n".join(json.load(sys.stdin)["stanza_types"]))') || inspected="unreadable"
    set -f
    for type in $types; do
        case $type in
            mlkem768x25519) wanted=$((wanted + 1)) ;;
            *-grease) grease=$((grease + 1)) ;;
            *) other=$((other + 1)) ;;
        esac
    done
    set +f
    evidence="mlkem768x25519 stanzas: $wanted, random -grease stanzas: $grease, other stanzas: $other"
    if [ "$types" != "$inspected" ]; then
        result INCONCLUSIVE "header, written by $1" "$evidence; age-inspect lists different stanzas"
    elif [ "$wanted" != 1 ] || [ "$other" != 0 ]; then
        result FAIL "header, written by $1" "$evidence"
    elif [ "$grease" = 0 ]; then
        result PASS "header, written by $1" "$evidence"
    else
        result INCONCLUSIVE "header, written by $1" "$evidence; the criterion has two readings, see the README"
    fi
}

# Searches every place for the texts on standard input.
scan_disk() { # output of an earlier scan, or /dev/null
    "${SANDBOX[@]}" "$PY" -I -B "$HERE/scan-disk.py" "$STARTED" "$1" "$OUT" "$HERE" \
        "$(getconf DARWIN_USER_TEMP_DIR)" "$(getconf DARWIN_USER_CACHE_DIR)" /private/tmp /private/var/tmp \
        "$HOME/.bash_history" "$HOME/.zsh_history" "$HOME/.zsh_sessions"
}

check_disk() {
    local canary report status summary key reading
    canary="kxspike-canary-$(head -c 12 /dev/urandom | xxd -p)"
    printf '%s\n' "$canary" >"$OUT/canary.txt"
    sysctl vm.swapusage
    report=$({
        printf '%s\n' "$canary"
        for key in "$KEY" "$OTHER_KEY"; do
            printf '%s\n' "$key"
            for reading in raw terminated; do
                derive "$key" "$reading" identity
                derive "$key" "$reading" check
            done
        done
    } | scan_disk "$OUT/unlistable.txt")
    status=$?
    echo "$report"
    summary=$(echo "$report" | tail -n 1)
    # A key that was found is a failure, whatever else went wrong.
    case $report in
        *"key material found in:"*)
            result FAIL "identity never on disk" "$summary"
            return ;;
    esac
    if [ "$status" != 0 ]; then
        result INCONCLUSIVE "identity never on disk" "the scan failed"
        return
    fi
    # 15 texts: the canary, and for each of two keys the key itself and three lines for each label reading.
    case $summary in
        "texts=15 "*" canary=1 secret=0 unreadable=0")
            result PASS "identity never on disk" "every program that read a key, but not the shell that runs them, was blocked from opening files for writing; $summary" ;;
        "texts=15 "*) result INCONCLUSIVE "identity never on disk" "$summary" ;;
        *) result INCONCLUSIVE "identity never on disk" "the scan did not get all texts: $summary" ;;
    esac
}

main() {
    local synthetic reading number
    STARTED=$(date +%s)
    require_guest
    sysctl hw.model
    prepare
    # The scanner needs two texts, and no recovery key exists yet.
    printf 'stand-in text %s for the first scan\n' 1 2 | scan_disk /dev/null >"$OUT/unlistable.txt" || stop "the first disk scan failed"
    echo "First disk scan. A folder that neither this scan nor the last one can list is not searched, and the last one counts it as unsearched:"
    cat "$OUT/unlistable.txt"

    KEY=$(new_recovery_key)
    OTHER_KEY=$(new_recovery_key)
    [ "${#KEY}" = 26 ] && [ "${#OTHER_KEY}" = 26 ] && [ "$KEY" != "$OTHER_KEY" ] || stop "no recovery keys"
    head -c "$BIG_BYTES" /dev/urandom >"$OUT/big.plain" || stop "cannot write the plaintext"
    head -c "$SMALL_BYTES" /dev/urandom >"$OUT/small.plain" || stop "cannot write the plaintext"

    check_seed_control
    for reading in raw terminated; do
        number=0
        for synthetic in $SYNTHETIC_KEYS; do
            number=$((number + 1))
            check_derivation "synthetic key $number" "$synthetic" "$reading"
        done
        check_derivation "random key" "$KEY" "$reading"
    done
    check_vectors

    derivation_agrees "$OTHER_KEY" "$READING" || stop "no second recipient"
    RECIPIENT_2=$RECIPIENT
    derivation_agrees "$KEY" "$READING" || stop "no recipient"
    RECIPIENT_1=$RECIPIENT

    check_round_trips
    check_header rust
    check_header go
    check_bad_files
    check_disk
    result INCONCLUSIVE "vectors committed and checked in CI" "not decided here: it needs a commit and a CI change"

    echo "Checks: $PASSED PASS, $FAILED FAIL, $UNDECIDED INCONCLUSIVE. Label reading for the files: $READING."
    [ "$FAILED" = 0 ] || return 1
    [ "$UNDECIDED" = 0 ] || return 3
}

require_guest >/dev/null
new_output
main 2>&1 | tee "$OUT/raw.txt"
status=("${PIPESTATUS[@]}")
[ "${status[1]}" = 0 ] || stop "raw.txt is not complete"
exit "${status[0]}"

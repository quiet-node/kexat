#!/bin/bash
# Spike F5/SP-1, the one entry command: /bin/bash run.sh
# It runs in a disposable macOS guest, as an ordinary user. It builds the program,
# asks the owner to start admin-install.sh, and judges what the daemon wrote.
# Exit status: 0 every clause PASS, 1 at least one FAIL, 2 anything else.
set -u

ROOT='/Library/Application Support/KexatSpike'
LABEL='invalid.kexat.spike.sqlcipher'
ACCOUNT='_kxspike'
NAME='kexat-spike-f5-sp-1'
ROWS=60000           # the same number as ROWS in src/main.rs
WAIT_SECONDS=1800
# The value of LIBSQLITE3_FLAGS that ADR 0013 records for the core, without its setting of TEMP_STORE.
FLAGS='-USQLITE_ENABLE_LOAD_EXTENSION -DSQLITE_OMIT_LOAD_EXTENSION -USQLITE_ENABLE_FTS3 -USQLITE_ENABLE_FTS3_PARENTHESIS -USQLITE_ENABLE_FTS5 -USQLITE_ENABLE_RTREE -DSQLITE_EXTRA_INIT_MUTEXED=sqlcipher_extra_init'
HERE=$(cd "$(dirname "$0")" && pwd -P) || exit 2
cd "$HERE" || exit 2 # rustup picks the toolchain from the working directory

OUT=
die() {
    [ ! -d "$OUT" ] || echo "Raw output: $OUT" >&2
    echo "STOP: $*" >&2
    exit 2
}

[ "$(sysctl -n kern.hv_vmm_present 2>/dev/null)" = 1 ] || die 'this is not a guest'
[ "$(id -u)" -ne 0 ] || die 'do not run this as root'
[ -n "${USER:-}" ] || die 'USER is not set'
[ -n "${HOME:-}" ] || die 'HOME is not set'
[ ! -e "$ROOT" ] || die "exists already: $ROOT (run admin-cleanup.sh, or use a fresh guest)"
# Cargo reads a configuration file from this folder and from every folder above it.
folder=$HERE
while :; do
    for name in config.toml config; do
        [ ! -e "$folder/.cargo/$name" ] || die "a Cargo configuration file can change the build: $folder/.cargo/$name"
    done
    [ "$folder" != / ] || break
    folder=$(dirname "$folder")
done
OUT="$HOME/kexat-spike-F5-SP-1-$(date +%Y%m%d-%H%M%S)"
mkdir -m 0755 "$OUT" || die 'cannot create the output folder'
mkdir "$OUT/cargo-home" || die 'cannot create the Cargo home folder'

failed=0
open=0
verdict() { # RESULT CLAUSE EVIDENCE
    echo "$1: $2: $3"
    case "$1" in
        PASS) ;;
        FAIL) failed=1 ;;
        *) open=1 ;;
    esac
}

# Every value of one fact, one per line; nothing when the fact is missing.
fact() { # FILE NAME
    awk -v name="$2=" 'index($0, name) == 1 { print substr($0, length(name) + 1) }' "$1"
}
is() { [ "$(fact "$1" "$2")" = "$3" ]; }
# True only when the fact is one whole number inside the range.
between() { # FILE NAME LOW HIGH
    local value
    value=$(fact "$1" "$2")
    case "$value" in '' | *[!0-9]*) return 1 ;; esac
    [ "$value" -ge "$3" ] && [ "$value" -le "$4" ]
}
# True once the program has written its last line in full. The search comes first: after a
# last line was seen, a newline at the end of the file can only be the end of that line.
ended() { grep -q -e '^done=yes$' -e '^error\.' "$1" 2>/dev/null && [ -z "$(tail -c 1 "$1")" ]; }

# The build script takes OpenSSL instead of CommonCrypto when a variable names it. Such a
# variable can come from the calling shell or from a Cargo configuration file. So only the
# variables below are passed on, and CARGO_HOME is a folder that this script created empty;
# the start of this script refused a configuration file in this folder or above it.
clean() { # [NAME=VALUE] COMMAND
    env -i HOME="$HOME" USER="$USER" PATH="$HOME/.cargo/bin:/usr/bin:/bin:/usr/sbin:/sbin" \
        CARGO_HOME="$OUT/cargo-home" "$@"
}
build() { # TARGET_DIR [NAME=VALUE]
    local target=$1
    shift
    clean CARGO_TARGET_DIR="$target" "$@" \
        cargo build --release --locked --manifest-path "$HERE/Cargo.toml" &&
        codesign --force -s - -i "$LABEL" "$target/release/$NAME"
}

# True when the options that the program reports are those of the flags in FLAGS.
flagged() { # FILE
    local options
    options=$(fact "$1" compile_option)
    grep -qx 'EXTRA_INIT_MUTEXED=sqlcipher_extra_init' <<< "$options" &&
        grep -qx 'OMIT_LOAD_EXTENSION' <<< "$options" &&
        ! grep -q -e '^ENABLE_LOAD_EXTENSION' -e '^ENABLE_FTS3' -e '^ENABLE_FTS5' -e '^ENABLE_RTREE' <<< "$options"
}

judge_version() {
    local value
    value=$(fact "$F" cipher_version)
    case "$value" in
        '') verdict INCONCLUSIVE version 'cipher_version was not recorded' ;;
        4.21.*) verdict PASS version "cipher_version=$value" ;;
        *) verdict FAIL version "cipher_version=$value, ADR 0013 expects 4.21.x" ;;
    esac
}

judge_provider() {
    local value
    value=$(fact "$F" cipher_provider)
    if [ -z "$value" ] || [ ! -s "$OUT/otool.txt" ]; then
        verdict INCONCLUSIVE provider 'cipher_provider or the library list was not recorded'
    elif [ "$value" != commoncrypto ]; then
        verdict FAIL provider "cipher_provider=$value, ADR 0013 expects CommonCrypto"
    elif grep -q -e libcrypto -e libssl "$OUT/otool.txt"; then
        verdict FAIL provider 'the program links an OpenSSL library'
    else
        verdict PASS provider "cipher_provider=$value, no OpenSSL library linked"
    fi
}

judge_temp_store() {
    local evidence work
    evidence="daemon $(fact "$F" compile_option | grep '^TEMP_STORE='), files opened: sort $(fact "$F" sort.files_opened), table $(fact "$F" table.files_opened); control $(fact "$C" compile_option | grep '^TEMP_STORE='), files opened: sort $(fact "$C" sort.files_opened), table $(fact "$C" table.files_opened)"
    if ! fact "$F" compile_option | grep -q '^TEMP_STORE='; then
        verdict INCONCLUSIVE temp_store "no TEMP_STORE compile option recorded; $evidence"
        return
    fi
    if [ "$(fact "$F" compile_option | grep '^TEMP_STORE=')" != 'TEMP_STORE=3' ]; then
        verdict FAIL temp_store "$evidence"
        return
    fi
    for work in sort table; do
        if between "$F" "$work.files_opened" 1 100000 || is "$F" "$work.tmp_changed" yes; then
            verdict FAIL temp_store "$evidence"
            return
        fi
    done
    # From here on nothing was seen; that counts only if the observers can see.
    for work in sort table; do
        if ! is "$F" "$work.files_opened" 0 || ! is "$F" "$work.tmp_changed" no ||
            ! is "$F" "$work.complete" yes || ! is "$C" "$work.complete" yes ||
            ! between "$C" "$work.files_opened" 1 100000 || ! is "$C" "$work.tmp_changed" yes; then
            verdict INCONCLUSIVE temp_store "the $work workload or its control is not usable; $evidence"
            return
        fi
    done
    if is "$F" observer.open_file_seen yes && is "$F" observer.tmp_change_seen yes &&
        is "$F" sqlite_tmpdir_set yes && is "$C" sqlite_tmpdir_set yes &&
        [ "$(fact "$C" compile_option | grep '^TEMP_STORE=')" = 'TEMP_STORE=2' ]; then
        verdict PASS temp_store "$evidence"
    else
        verdict INCONCLUSIVE temp_store "a self-test or the control build is not usable; $evidence"
    fi
}

judge_symbols() {
    local name own image
    # Positive controls: each source of evidence must show something it has to show.
    name=$(fact "$F" image.control_write)
    own=$(fact "$F" image.own)
    if ! grep -q libSystem "$OUT/otool.txt" || ! grep -q '_dladdr$' "$OUT/undefined.txt" ||
        ! is "$F" image.control_write.own no || [ -z "$name" ] || [ "$name" = unknown ] ||
        [ -z "$own" ] || [ "$own" = unknown ]; then
        verdict INCONCLUSIVE symbols 'a positive control of otool, nm or dladdr failed'
        return
    fi
    if grep -q libsqlite3 "$OUT/otool.txt" || grep -q '_sqlite3_' "$OUT/undefined.txt"; then
        verdict FAIL symbols 'the program links libsqlite3 or imports a sqlite3 symbol'
        return
    fi
    for name in sqlite3_open_v2 sqlite3_prepare_v2 sqlite3_step; do
        image=$(fact "$F" "image.$name")
        if is "$F" "image.$name.own" no && [ -n "$image" ] && [ "$image" != unknown ]; then
            verdict FAIL symbols "$name comes from $image"
            return
        fi
        if ! is "$F" "image.$name.own" yes || ! grep -q " [Tt] _$name\$" "$OUT/defined.txt"; then
            verdict INCONCLUSIVE symbols "no evidence where $name comes from"
            return
        fi
    done
    verdict PASS symbols "defined in and resolved to $own; no libsqlite3 linked, no sqlite3 symbol imported"
}

judge_random() {
    local evidence
    evidence="encrypted: $(fact "$F" encrypted.size) bytes, header texts $(fact "$F" encrypted.header_texts), markers $(fact "$F" encrypted.markers), chi-square $(fact "$F" encrypted.chi_square), worst page $(fact "$F" encrypted.worst_page); no key $(fact "$F" open.no_key), wrong key $(fact "$F" open.wrong_key), right key $(fact "$F" open.right_key); plain control: header texts $(fact "$F" plain.header_texts), markers $(fact "$F" plain.markers), chi-square $(fact "$F" plain.chi_square), no key $(fact "$F" open.plain_no_key)"
    # Positive controls: the right key reads the file, and every check rejects a plain file.
    if ! is "$F" open.right_key "rows:$ROWS" || ! is "$F" open.plain_no_key "rows:$ROWS" ||
        ! between "$F" encrypted.size 20000000 1000000000 ||
        ! between "$F" plain.header_texts 1 1000 || ! between "$F" plain.markers "$ROWS" 1000000 ||
        ! between "$F" plain.chi_square 10000 999999999999999 ||
        ! between "$F" plain.worst_page 1000 999999999999999; then
        verdict INCONCLUSIVE random_data "a positive control failed; $evidence"
        return
    fi
    if between "$F" encrypted.header_texts 1 1000000 || between "$F" encrypted.markers 1 1000000; then
        verdict FAIL random_data "$evidence"
        return
    fi
    case "$(fact "$F" open.no_key) $(fact "$F" open.wrong_key)" in
        *rows:*) verdict FAIL random_data "$evidence"; return ;;
        'sqlite:26 sqlite:26') ;;
        *) verdict INCONCLUSIVE random_data "an open attempt failed for another reason than NOTADB (26); $evidence"; return ;;
    esac
    if ! is "$F" encrypted.header_texts 0 || ! is "$F" encrypted.markers 0 ||
        ! between "$F" encrypted.chi_square 0 999999999999999 ||
        ! between "$F" encrypted.worst_page 0 999999999999999; then
        verdict INCONCLUSIVE random_data "a measurement is missing; $evidence"
    elif between "$F" encrypted.chi_square 150 400 && between "$F" encrypted.worst_page 0 500; then
        verdict PASS random_data "$evidence"
    else
        verdict FAIL random_data "$evidence"
    fi
}

# A STOP once the owner step was printed. run.log and the output of step 6 leave the guest. run.log
# shows what the daemon wrote, its error output and the launchd state when they exist; otherwise
# (launchd never loaded the daemon) the reason of the STOP is in the output of step 6. The daemon
# never writes a key.
die_with_evidence() {
    local name
    for name in findings.txt stderr.txt; do
        echo "== $ROOT/out/$name"
        cat "$ROOT/out/$name"
        echo # the last line of the file can be unfinished
    done
    echo "== launchctl print system/$LABEL"
    launchctl print "system/$LABEL"
    die "$@"
}

main() {
    local built="$OUT/build-spike/release/$NAME" control="$OUT/build-control/release/$NAME"
    local installed="$ROOT/bin/$NAME" waited=0 pid state uid
    local spike_flags="LIBSQLITE3_FLAGS=-USQLITE_TEMP_STORE -DSQLITE_TEMP_STORE=3 $FLAGS"
    F="$OUT/findings-daemon.txt"
    C="$OUT/findings-control.txt"

    echo '== Environment'
    sw_vers
    csrutil status
    sysctl -n hw.model
    git -C "$HERE" rev-parse HEAD
    git -C "$HERE" status --porcelain -- "$HERE"
    clean rustc --version || die 'the pinned Rust toolchain is missing'
    clean cc --version | head -1

    echo '== Build'
    echo "$spike_flags"
    build "$OUT/build-spike" "$spike_flags" || die 'the spike build failed'
    build "$OUT/build-control" "LIBSQLITE3_FLAGS=$FLAGS" || die 'the control build failed'

    echo '== Control run: the same source built with SQLITE_TEMP_STORE=2, in this account'
    mkdir "$OUT/control-data" "$OUT/control-tmp" || die 'cannot create the control folders'
    SQLITE_TMPDIR="$OUT/control-tmp" "$control" once "$OUT/control-data" "$OUT/control-tmp" "$C"
    cat "$C"

    echo '== Owner step: in a second Terminal window, type this line and the password'
    printf 'sudo /bin/bash %q %q\n' "$HERE/admin-install.sh" "$built"
    until ended "$ROOT/out/findings.txt"; do
        sleep 2
        waited=$((waited + 2))
        [ "$waited" -lt "$WAIT_SECONDS" ] || die_with_evidence 'the daemon wrote no complete findings in time'
    done
    cp "$ROOT/out/findings.txt" "$F" || die_with_evidence 'cannot copy the findings'

    echo '== Findings of the daemon'
    cat "$F"
    launchctl print "system/$LABEL" > "$OUT/launchctl.txt"
    pid=$(awk '$1 == "pid" && $2 == "=" { print $3; exit }' "$OUT/launchctl.txt")
    state=$(awk '$1 == "state" && $2 == "=" { print $3; exit }' "$OUT/launchctl.txt")
    uid=$(id -u "$ACCOUNT")
    otool -L "$installed" | tail -n +2 > "$OUT/otool.txt"
    nm -u "$installed" > "$OUT/undefined.txt"
    nm "$installed" > "$OUT/defined.txt"
    echo '== Libraries linked by the installed program'
    cat "$OUT/otool.txt"
    echo "launchd: state=$state pid=$pid; findings: pid=$(fact "$F" pid) ppid=$(fact "$F" ppid) uid=$(fact "$F" uid); $ACCOUNT: uid=$uid"
    shasum -a 256 "$built" "$installed"

    # Without these the findings do not come from the running daemon of this build.
    is "$F" 'done' yes || die_with_evidence 'INCONCLUSIVE: the daemon stopped at an error, see the findings'
    if [ -z "$pid" ] || [ -z "$uid" ] || ! is "$F" pid "$pid" || [ "$state" != running ] ||
        ! is "$F" ppid 1 || ! is "$F" uid "$uid"; then
        die_with_evidence 'INCONCLUSIVE: the findings are not from the running daemon'
    fi
    cmp "$built" "$installed" || die_with_evidence 'INCONCLUSIVE: the installed program is not this build'
    flagged "$F" && flagged "$C" || die_with_evidence 'INCONCLUSIVE: a build does not have the flags of ADR 0013'

    echo '== Pass criteria, clause by clause'
    judge_version
    judge_provider
    judge_temp_store
    judge_symbols
    judge_random
    echo "Raw output: $OUT"
    [ "$failed" -eq 0 ] || return 1
    [ "$open" -eq 0 ] || return 2
}

main 2>&1 | tee "$OUT/run.log"
exit "${PIPESTATUS[0]}"

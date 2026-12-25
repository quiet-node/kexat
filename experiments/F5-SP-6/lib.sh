# shellcheck shell=bash
# Throwaway spike code for F5/SP-6: shared by build.sh, run.sh and write-vectors.sh. It does nothing when started by itself.
# Key material lives in shell variables and pipes only, except the synthetic keys below and their vectors, which write-vectors.sh writes to a file. It is never an argument of a program, and no here-document or here-string holds it, because bash 3.2 writes those to temporary files.

set -u
set +a +x
# Every variable of these scripts that holds key material. A name that the caller exported would carry the key into the environment of each child program.
unset -v KEY OTHER_KEY SYNTHETIC_KEYS key keys synthetic identity script_check vector expected
umask 077
ulimit -c 0
export PATH=/usr/bin:/bin:/usr/sbin:/sbin

BIN="$HERE/target/bin"
ID=invalid.kexat.spike.f5-sp-6
# Every program that reads a key, except the shell that runs these scripts, runs under this profile: it cannot open any file for writing except /dev/null. It can still write to a file that was open when it started, such as its error file.
PROFILE='(version 1)(allow default)(deny file-write*)(allow file-write* (literal "/dev/null"))'
SANDBOX=(/usr/bin/sandbox-exec -p "$PROFILE")
# Not secret: written down here, so never a real recovery key. The output of run.sh names them by number, in this order.
# shellcheck disable=SC2034 # used by the scripts that read this file
SYNTHETIC_KEYS="00000000000000000000000000 00000000000000000000000001 0123456789ABCDEFGHJKMNPQRS ZZZZZZZZZZZZZZZZZZZZZZZZZZ TVWXYZ0123456789ABCDEFGHJK"

stop() { echo "INCONCLUSIVE | setup | $1" >&2; exit 2; }

require_guest() {
    [ "$(sysctl -n kern.hv_vmm_present 2>/dev/null)" = 1 ] || stop "not a guest: refusing to start"
    [ "$(id -u)" != 0 ] || stop "run as the ordinary guest user, not as root"
    sw_vers
    csrutil status
    xcode-select -p >/dev/null 2>&1 || stop "the Command Line Tools are missing"
}

# Sets OUT, a new directory in the guest user's home, and keeps temporary files inside it.
new_output() {
    OUT=$(mktemp -d "$HOME/$ID.XXXXXX") || stop "cannot create the output directory"
    mkdir "$OUT/tmp" || stop "cannot create the temporary directory"
    export TMPDIR="$OUT/tmp"
    echo "Output directory: $OUT"
}

# Checks the built programs, sets PY, and proves that the sandbox blocks file writes before any key exists.
prepare() {
    [ -f "$HERE/target/bin.sha256" ] || stop "nothing is built: run build.sh first"
    (cd "$BIN" && shasum -a 256 -c ../bin.sha256) || stop "the programs differ from what build.sh built"
    cat "$HERE/target/versions.txt" || stop "the list of versions is missing"
    PY=$(xcrun -f python3) || stop "python3 is missing"
    "$PY" --version
    /usr/bin/touch "$OUT/control-outside" || stop "sandbox control: a write outside the sandbox failed"
    "${SANDBOX[@]}" /usr/bin/true || stop "sandbox control: sandbox-exec does not start a program"
    if "${SANDBOX[@]}" /usr/bin/touch "$OUT/control-inside" 2>/dev/null || [ -e "$OUT/control-inside" ]; then
        stop "sandbox control: a write inside the sandbox was not blocked"
    fi
    echo "sandbox control: a write succeeds outside and is blocked inside"
}

# Runs the candidate for the published derivation script.
derive() { # recovery key, identity or check
    printf '%s\n' "$1" | "${SANDBOX[@]}" "$PY" -I -S -B "$HERE/derive-identity.py" --emit "$2"
}

# Compares, for one recovery key: the seed between the script and the Rust side, the Bech32 text of the seed between the script and the Go library, and the recipient between the crate and the Go reference, which both must accept the identity. Sets RECIPIENT.
# Returns 0 when all of this agrees, 1 when something differs or is not accepted, 2 when it could not be compared.
derivation_agrees() { # recovery key
    local identity crate reference status
    RECIPIENT=
    derive "$1" check >/dev/null || return 2

    # seed-check reads two lines only: the recovery key and the seed, which is the first line of the check output.
    { printf '%s\n' "$1"; derive "$1" check; } | "${SANDBOX[@]}" "$BIN/rust-age" seed-check
    status=$?
    echo "  seed, script against Rust: exit $status"
    [ "$status" = 0 ] || return $((status == 3 ? 1 : 2))

    derive "$1" check | "${SANDBOX[@]}" "$BIN/encodecheck"
    status=$?
    echo "  Bech32 text, script against Go: exit $status"
    [ "$status" = 0 ] || return $((status == 3 ? 1 : 2))

    # Without an identity age-keygen ends as it does when it refuses one.
    identity=$(derive "$1" identity) || return 2
    crate=$(printf '%s\n' "$identity" | "${SANDBOX[@]}" "$BIN/rust-age" recipient)
    status=$?
    echo "  identity accepted by the crate: exit $status"
    case $status in
        0) ;;
        # The identity did not arrive, the recipient could not be written, or the program did not start (71 comes from sandbox-exec).
        2 | 4 | 71 | 126 | 127) return 2 ;;
        # 3 is a refusal. A crash on the identity counts as one.
        *) return 1 ;;
    esac
    reference=$(printf '%s\n' "$identity" | "${SANDBOX[@]}" "$BIN/age-keygen" -y)
    status=$?
    echo "  identity accepted by the Go reference: exit $status"
    case $status in
        0) ;;
        # The program did not start.
        71 | 126 | 127) return 2 ;;
        # age-keygen has one code for all its errors, so each counts as a refusal.
        *) return 1 ;;
    esac
    echo "  recipient SHA-256, crate: $(printf '%s' "$crate" | shasum -a 256)"
    echo "  recipient SHA-256, Go:    $(printf '%s' "$reference" | shasum -a 256)"
    case $crate in age1pq1*) ;; *) return 1 ;; esac
    [ "$crate" = "$reference" ] || return 1
    # shellcheck disable=SC2034 # used by the scripts that read this file
    RECIPIENT=$crate
}

# Prints one line of vectors.tsv: the recovery key, the seed, the SHA-256 of the identity text (upper case, without a line feed), and RECIPIENT as derivation_agrees set it. The identity text itself stays out of the file (PRD PD-138).
vector_of() { # synthetic recovery key
    local identity script_check digest
    identity=$(derive "$1" identity) || return 1
    script_check=$(derive "$1" check) || return 1
    digest=$(printf '%s' "$identity" | "${SANDBOX[@]}" shasum -a 256) || return 1
    digest=${digest%% *}
    # shasum that ends without an error but prints no checksum makes no vector. The digits are written out because a range such as a-f depends on the locale.
    [ "${#digest}" = 64 ] || return 1
    case $digest in *[!0123456789abcdef]*) return 1 ;; esac
    # The first line of the check output is the seed.
    printf '%s\t%s\t%s\t%s\n' "$1" "${script_check%%$'\n'*}" "$digest" "$RECIPIENT"
}

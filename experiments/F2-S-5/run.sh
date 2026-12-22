#!/bin/bash
# Spike F2/S-5, P0 part: measure and check the dependency tree of the planned crate layout.
# Runs only in a disposable macOS guest, as an ordinary user, and writes only to a new directory in that user's home.
# Exit code: 0 all checks PASS, 1 at least one FAIL, 2 at least one INCONCLUSIVE and no FAIL, 3 the run did not start or stopped early.
set -u
set -o pipefail

RUST_WANT=1.100.1
DENY_WANT=0.22.3
VET_WANT=0.10.5
MAC=aarch64-apple-darwin
LINUX=x86_64-unknown-linux-gnu
PROBE_URL=https://index.crates.io/config.json
NO_NETWORK='(version 1)(allow default)(deny network*)'

stop() {
    echo "STOPPED: $*" >&2
    exit 3
}

[ "$(sysctl -n kern.hv_vmm_present 2>/dev/null)" = 1 ] || stop "this is not a virtual machine; the row runs only in a disposable guest"
[ "$(id -u)" != 0 ] || stop "do not run this as root"
[ "$(uname -m)" = arm64 ] || stop "the guest is not arm64"
HERE=$(cd "$(dirname "$0")" && pwd -P) || stop "cannot find the folder of this script"
for name in Cargo.toml Cargo.lock deny.toml analyse.py supply-chain/config.toml supply-chain/audits.toml supply-chain/imports.lock; do
    [ -f "$HERE/$name" ] || stop "missing file: $name"
done

echo "== environment"
sw_vers
csrutil status
sysctl -n hw.model

# Nothing of the caller's setup may change what is resolved, checked or built.
for name in $(compgen -e | grep -E '^(CARGO_|RUSTC|RUSTFLAGS|CC|CFLAGS|SDKROOT|PKG_CONFIG|AARCH64_|OPENSSL_|SQLITE|SQLCIPHER_|LIBSQLITE3_)'); do
    unset "$name"
done
export RUSTUP_TOOLCHAIN=$RUST_WANT RUSTUP_AUTO_INSTALL=0 CARGO_TERM_COLOR=never

for tool in cargo rustc cargo-deny cargo-vet python3 git cc curl; do
    command -v "$tool" >/dev/null 2>&1 || stop "missing tool: $tool"
done
[ -x /usr/bin/sandbox-exec ] || stop "missing tool: /usr/bin/sandbox-exec"
want_version() {
    local got
    got=$("${@:3}" 2>&1) || stop "$1 does not start: $got"
    echo "$1: $got"
    case " $got " in *" $2 "*) ;; *) stop "$1 must be exactly $2" ;; esac
}
want_version cargo "$RUST_WANT" cargo --version
want_version rustc "$RUST_WANT" rustc --version
want_version cargo-deny "$DENY_WANT" cargo deny --version
want_version cargo-vet "$VET_WANT" cargo vet --version
python3 -c 'import sys; sys.exit(sys.version_info < (3, 9))' || stop "python3 3.9 or later is needed"

# Cargo reads a config file from every parent directory; one could redirect the registry or add flags.
dir=$HERE
while :; do
    for name in config config.toml; do
        [ ! -e "$dir/.cargo/$name" ] || stop "remove or move this Cargo config first: $dir/.cargo/$name"
    done
    [ "$dir" != / ] || break
    dir=$(dirname "$dir")
done

OUT=$(mktemp -d "$HOME/F2-S-5-$(date +%Y%m%d-%H%M%S)-XXXXXX") || stop "cannot create the output directory"
case $OUT/ in "$HERE"/*) stop "the output directory is inside the spike folder" ;; esac
export CARGO_HOME="$OUT/cargo-home" CARGO_TARGET_DIR="$OUT/target"
mkdir "$CARGO_HOME" || stop "cannot create $CARGO_HOME"
RESULTS="$OUT/results.txt"
: >"$RESULTS"
cp "$HERE/Cargo.lock" "$OUT/Cargo.lock" || stop "cannot copy Cargo.lock"
cd "$HERE" || stop "cannot enter $HERE"
echo "raw output: $OUT"

say() {
    printf '%-13s%-4s%s\n' "$1" "$2" "$3" | tee -a "$RESULTS"
}

echo "== resolve"
cargo fetch --locked >"$OUT/fetch.log" 2>&1 || stop "cargo fetch --locked failed: see $OUT/fetch.log"
cargo metadata --locked --offline --format-version 1 >"$OUT/metadata.json" 2>"$OUT/metadata.err" || stop "cargo metadata failed: see $OUT/metadata.err"
tree() {
    cargo tree --locked --offline --edges normal,build --prefix none --format '{p}' "${@:2}" >"$OUT/$1.txt" 2>"$OUT/$1.err" ||
        stop "cargo tree failed: see $OUT/$1.err"
}
for exe in kexatd kexat-courier kexat-bridge kexat-parse kexat kexat-uninstall; do
    tree "tree-$exe" --package "$exe" --target "$MAC"
done
tree tree-workspace --workspace --target "$MAC"
tree tree-kexat-crypto-linux --package kexat-crypto --target "$LINUX"

echo "== cargo-deny"
deny() {
    cargo deny --color never --locked --manifest-path "$HERE/Cargo.toml" --config "$1" check "${@:2}"
}
# Positive control: a policy that forbids libc, every licence and every registry must fail all three checks.
cat >"$OUT/deny-control.toml" <<'EOF'
[licenses]
allow = []
[licenses.private]
ignore = true
[bans]
deny = [{ crate = "libc" }]
[sources]
unknown-registry = "deny"
allow-registry = []
EOF
deny "$OUT/deny-control.toml" bans licenses sources >"$OUT/deny-control.log" 2>&1
control=PASS
for check in bans licenses sources; do
    grep -Eq "(^|[ ,])$check FAILED" "$OUT/deny-control.log" || control=INCONCLUSIVE
done
say "$control" d0 "positive control: cargo-deny rejects the tree under a policy that forbids it"
number=0
for check in advisories bans licenses sources; do
    number=$((number + 1))
    log="$OUT/deny-$check.log"
    deny "$HERE/deny.toml" "$check" >"$log" 2>&1
    code=$?
    if grep -Eq "(^|[ ,])$check FAILED" "$log"; then
        say FAIL "d$number" "cargo deny check $check, exit $code: see deny-$check.log"
    elif grep -q "unable to check for yanked crates" "$log"; then
        # cargo-deny only warns here and still reports the check as ok.
        say INCONCLUSIVE "d$number" "cargo-deny could not read the index, so yanked crates were not checked: see deny-$check.log"
    elif [ "$code" = 0 ] && grep -Eq "(^|[ ,])$check ok" "$log"; then
        if [ "$control" = PASS ]; then
            say PASS "d$number" "cargo deny check $check"
        else
            say INCONCLUSIVE "d$number" "cargo deny check $check is ok, but the positive control d0 failed"
        fi
    else
        say INCONCLUSIVE "d$number" "cargo deny check $check gave no verdict, exit $code: see deny-$check.log"
    fi
done
for db in "$CARGO_HOME"/advisory-dbs/*/; do
    [ ! -d "$db" ] || say NOTE d1 "advisory database at commit $(git -C "$db" rev-parse HEAD 2>/dev/null || echo unknown)"
done

echo "== cargo-vet"
cargo vet --locked --manifest-path "$HERE/Cargo.toml" --cache-dir "$OUT/vet-cache" --output-format json >"$OUT/vet.json" 2>"$OUT/vet.err"
echo "cargo vet exit code: $?"
if grep -n '^\[\[*exemptions' "$HERE/supply-chain/config.toml"; then
    say NOTE d6 "the store holds the exemptions above"
else
    say NOTE d6 "the store holds no exemption"
fi

echo "== judge the graph"
python3 -I -B "$HERE/analyse.py" "$OUT" >"$OUT/analyse.txt" 2>"$OUT/analyse.err"
code=$?
tee -a "$RESULTS" <"$OUT/analyse.txt"
[ "$code" = 0 ] || say INCONCLUSIVE a0 "analyse.py stopped early, exit $code: see analyse.err"

echo "== build with the network denied"
probe() {
    "$@" curl --silent --show-error --fail --max-time 20 --output /dev/null "$PROBE_URL" >>"$OUT/probe.log" 2>&1
}
offline_build() {
    "$@" cargo build --workspace --locked --offline
}
if ! /usr/bin/sandbox-exec -p "$NO_NETWORK" /usr/bin/true; then
    say INCONCLUSIVE f1 "sandbox-exec cannot start even /usr/bin/true, so the network cannot be denied"
elif ! probe env; then
    say INCONCLUSIVE f1 "the network probe fails without the sandbox too, so a denied network cannot be shown"
elif probe /usr/bin/sandbox-exec -p "$NO_NETWORK"; then
    say INCONCLUSIVE f1 "the sandbox did not stop the network probe"
elif offline_build /usr/bin/sandbox-exec -p "$NO_NETWORK" >"$OUT/build-no-network.log" 2>&1; then
    say PASS f1 "the whole workspace builds from the fetched sources with the network denied"
elif rm -rf "${OUT:?}/target" && offline_build env >"$OUT/build-network.log" 2>&1; then
    say FAIL f1 "the build works only when the network is reachable: see build-no-network.log"
else
    say INCONCLUSIVE f1 "the build fails with and without the network: see build-network.log"
fi
say INCONCLUSIVE f2 "whether a build script, a proc macro or a crate they use would fetch when it can is read from the code listed under e1, by people"

echo "== summary"
cmp -s "$HERE/Cargo.lock" "$OUT/Cargo.lock" || say INCONCLUSIVE g0 "Cargo.lock changed during the run"
fails=$(grep -c '^FAIL ' "$RESULTS")
unknown=$(grep -c '^INCONCLUSIVE ' "$RESULTS")
echo "PASS $(grep -c '^PASS ' "$RESULTS"), FAIL $fails, INCONCLUSIVE $unknown"
echo "results: $RESULTS"
[ "$fails" = 0 ] || exit 1
[ "$unknown" = 0 ] || exit 2
exit 0

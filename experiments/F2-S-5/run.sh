#!/bin/bash -p
# Spike F2/S-5, P0 part: measure and check the dependency tree of the planned crate layout.
# Runs only in a disposable macOS guest, as an ordinary user, and writes only to a new directory in that user's home.
# Exit code: 0 all checks PASS, 1 at least one FAIL, 2 at least one INCONCLUSIVE and no FAIL, 3 the run did not start or stopped early.
# Option -p: bash reads no start-up file and takes no function from the environment.
set -u
set -o pipefail

RUST_WANT=1.100.1
DENY_WANT=0.22.3
VET_WANT=0.10.5
MAC=aarch64-apple-darwin
LINUX=x86_64-unknown-linux-gnu
PROBE_URL=https://index.crates.io/config.json
# The sandbox of the build: no network, and file writes only below the folder given with -D TARGET=<folder>, or nowhere without it.
NO_NETWORK='(version 1)(allow default)(deny network*)(deny file-write*)(allow file-write* (literal "/dev/null"))(if (param "TARGET") (allow file-write* (subpath (param "TARGET"))))'

stop() {
    echo "STOPPED: $*" >&2
    exit 3
}

[ -n "${HOME:-}" ] || stop "HOME is not set"
export PATH="$HOME/.cargo/bin:/usr/bin:/bin:/usr/sbin:/sbin"
[ "$(sysctl -n kern.hv_vmm_present 2>/dev/null)" = 1 ] || stop "this is not a virtual machine; the row runs only in a disposable guest"
case $(id -u) in
    '' | *[!0-9]*) stop "cannot read the user ID" ;;
    0) stop "do not run this as root" ;;
esac
[ "$(uname -m)" = arm64 ] || stop "the guest is not arm64"

# No variable of the caller may change what is resolved, checked or built.
# Only HOME and the PATH set above stay.
# The check after the loop stops the run when a variable could not be cleared.
for name in $(compgen -e); do
    case $name in HOME | PATH) ;; *) unset "$name" ;; esac
done
[ "$(/usr/bin/env | grep -Evc '^(HOME|PATH|PWD|OLDPWD|SHLVL|_)=')" = 0 ] || stop "a variable of the caller cannot be cleared; start with: env -i HOME=\"\$HOME\" ./run.sh"

HERE=$(cd "$(dirname "$0")" && pwd -P) && cd "$HERE" || stop "cannot enter the folder of this script"
for name in Cargo.toml Cargo.lock deny.toml analyse.py supply-chain/config.toml supply-chain/audits.toml supply-chain/imports.lock; do
    [ -f "$HERE/$name" ] || stop "missing file: $name"
done

echo "== environment"
sw_vers
csrutil status
sysctl -n hw.model

export RUSTUP_TOOLCHAIN=$RUST_WANT RUSTUP_AUTO_INSTALL=0 CARGO_TERM_COLOR=never
for tool in cargo rustc cargo-deny cargo-vet python3 git cc curl; do
    command -v "$tool" >/dev/null 2>&1 || stop "missing tool: $tool"
done
[ -x /usr/bin/sandbox-exec ] || stop "missing tool: /usr/bin/sandbox-exec"
want_version() {
    local got
    got=$("${@:3}") || stop "$1 does not start"
    echo "$got"
    case $got in "$1 $2" | "$1 $2 ("*) ;; *) stop "$1 must be exactly $2" ;; esac
}
want_version cargo "$RUST_WANT" cargo --version
want_version rustc "$RUST_WANT" rustc --version
want_version cargo-deny "$DENY_WANT" cargo deny --version
want_version cargo-vet "$VET_WANT" cargo vet --version
for tool in python3 git cc; do
    "$tool" --version || stop "$tool does not start"
done
python3 -I -c 'import sys; sys.exit(sys.version_info < (3, 9))' || stop "python3 3.9 or later is needed"

# Cargo reads a config file from every parent directory, which could redirect the registry, add flags or set variables.
# cargo-deny reads a file of licence exceptions from the same places.
dir=$HERE
while :; do
    for name in .cargo/config .cargo/config.toml deny.exceptions.toml .deny.exceptions.toml .cargo/deny.exceptions.toml .config/deny.exceptions.toml; do
        [ ! -e "$dir/$name" ] || stop "remove or move this config file first: $dir/$name"
    done
    [ "$dir" != / ] || break
    dir=$(dirname "$dir")
done

OUT=$(mktemp -d "$HOME/F2-S-5-$(date +%Y%m%d-%H%M%S)-XXXXXX") && OUT=$(cd "$OUT" && pwd -P) || stop "cannot create the output directory"
case $OUT/ in "$HERE"/*) stop "the output directory is inside the spike folder" ;; esac
export CARGO_HOME="$OUT/cargo-home" CARGO_TARGET_DIR="$OUT/target"
mkdir "$CARGO_HOME" && cp Cargo.lock "$OUT/Cargo.lock" && cp -R supply-chain "$OUT/supply-chain" || stop "cannot fill the output directory"
echo "raw output: $OUT"

# The results stay in memory until the end, so nothing that runs in between can change them.
results=
say() {
    local line
    printf -v line '%-13s%-4s%s\n' "$1" "$2" "$3"
    printf '%s' "$line"
    results+=$line
}

echo "== resolve"
cargo fetch --locked >"$OUT/fetch.log" 2>&1 || stop "cargo fetch --locked failed: see $OUT/fetch.log"
metadata() {
    cargo metadata --locked --offline --format-version 1 "${@:2}" >"$OUT/$1.json" 2>"$OUT/$1.err" ||
        stop "cargo metadata failed: see $OUT/$1.err"
}
metadata metadata
metadata metadata-macos --filter-platform "$MAC"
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
# Prints the verdict line, for example "bans ok" or "bans FAILED, sources ok"; everything else goes to the log.
deny() {
    cargo deny --color never --locked --manifest-path "$HERE/Cargo.toml" --config "$2" check "${@:3}" 2>"$OUT/$1.log"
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
control=INCONCLUSIVE
[ "$(deny deny-control "$OUT/deny-control.toml" bans licenses sources)" != "bans FAILED, licenses FAILED, sources FAILED" ] || control=PASS
say "$control" d0 "positive control: cargo-deny rejects the tree under a policy that forbids it"
doubt=
[ "$control" = PASS ] || doubt="the positive control d0 failed"
# Many keys of cargo-deny remove a crate from a check or lower a check, so only the exact text of deny.toml named here can give PASS.
# The README says when this SHA-256 may change.
[ "$(shasum -a 256 <deny.toml)" = "e2f4981f057be64ef98fe57f21b7753f9622198d6b37e03d0a9f6ad35c37f95f  -" ] ||
    doubt="deny.toml is not the text that run.sh knows, so it may exempt a crate or lower a check"
number=0
for check in advisories bans licenses sources; do
    number=$((number + 1))
    verdict=$(deny "deny-$check" "$HERE/deny.toml" "$check")
    code=$?
    if [ "$verdict" = "$check FAILED" ]; then
        say FAIL "d$number" "cargo deny check $check, exit $code: see deny-$check.log"
    elif [ "$verdict" != "$check ok" ] || [ "$code" != 0 ]; then
        say INCONCLUSIVE "d$number" "cargo deny check $check gave no verdict, exit $code: see deny-$check.log"
    elif grep -q "unable to check for yanked crates" "$OUT/deny-$check.log"; then
        # cargo-deny only warns here and still reports the check as ok.
        say INCONCLUSIVE "d$number" "cargo-deny could not read the index, so yanked crates were not checked: see deny-$check.log"
    elif [ -n "$doubt" ]; then
        say INCONCLUSIVE "d$number" "cargo deny check $check is ok, but $doubt"
    else
        say PASS "d$number" "cargo deny check $check"
    fi
done
for db in "$CARGO_HOME"/advisory-dbs/*/; do
    [ ! -d "$db" ] || say NOTE d1 "advisory database at commit $(git -C "$db" rev-parse HEAD 2>/dev/null || echo unknown)"
done

echo "== cargo-vet"
cargo vet --locked --manifest-path "$HERE/Cargo.toml" --store-path "$OUT/supply-chain" --cache-dir "$OUT/vet-cache" --output-format json >"$OUT/vet.json" 2>"$OUT/vet.err"
echo "cargo vet exit code: $?"

echo "== judge the graph"
judged=$(python3 -I -B "$HERE/analyse.py" "$OUT" 2>"$OUT/analyse.err")
code=$?
if [ -n "$judged" ]; then
    printf '%s\n' "$judged"
    results+=$judged$'\n'
fi
[ "$code" = 0 ] || say INCONCLUSIVE a0 "analyse.py stopped early, exit $code: see analyse.err"

echo "== build with the network denied"
WITH_NETWORK=${NO_NETWORK/"(deny network*)"/}
sandboxed() {
    /usr/bin/sandbox-exec -D "TARGET=$OUT/target" -p "$@"
}
probe() {
    sandboxed "$1" curl --silent --show-error --fail --max-time 20 --output /dev/null "$PROBE_URL" >>"$OUT/probe.log" 2>&1
}
build() {
    rm -rf "${OUT:?}/target" && mkdir -p "$OUT/target/tmp" &&
        TMPDIR="$OUT/target/tmp" sandboxed "$1" cargo build --workspace --locked --offline >"$OUT/$2.log" 2>&1
}
if ! sandboxed "$NO_NETWORK" /usr/bin/true; then
    say INCONCLUSIVE f1 "sandbox-exec cannot start even /usr/bin/true, so the network cannot be denied"
elif sandboxed "$NO_NETWORK" /usr/bin/touch "$OUT/sandbox-probe" 2>>"$OUT/probe.log" || [ -e "$OUT/sandbox-probe" ]; then
    say INCONCLUSIVE f1 "the sandbox did not stop a file write outside the target folder"
elif ! probe "$WITH_NETWORK"; then
    say INCONCLUSIVE f1 "the network probe fails with the network allowed too, so a denied network cannot be shown"
elif probe "$NO_NETWORK"; then
    say INCONCLUSIVE f1 "the sandbox did not stop the network probe"
elif build "$NO_NETWORK" build-no-network; then
    say PASS f1 "the whole workspace builds from the fetched sources with the network denied"
elif build "$WITH_NETWORK" build-network; then
    say FAIL f1 "the build works only when the network is reachable: see build-no-network.log"
else
    say INCONCLUSIVE f1 "the build fails with and without the network: see build-network.log"
fi
say INCONCLUSIVE f2 "whether a build script, a proc macro or a crate they use would fetch when it can is read from the code listed under e1, by people"

echo "== summary"
cmp -s "$HERE/Cargo.lock" "$OUT/Cargo.lock" || say INCONCLUSIVE g0 "Cargo.lock changed during the run"
count() {
    printf '%s' "$results" | grep -c "^$1 "
}
fails=$(count FAIL)
unknown=$(count INCONCLUSIVE)
echo "PASS $(count PASS), FAIL $fails, INCONCLUSIVE $unknown"
printf '%s' "$results" >"$OUT/results.txt" || stop "cannot write $OUT/results.txt"
echo "results: $OUT/results.txt"
[ "$fails" = 0 ] || exit 1
[ "$unknown" = 0 ] || exit 2
exit 0

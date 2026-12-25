#!/bin/bash
# Checks run.sh with stub commands, as an ordinary user, in a temporary folder.
# It runs no Cargo command and needs no guest, no root and no network: ./test-scripts.sh
# Where it may run: experiments/README.md (PRD PD-98 and PD-152).
# shellcheck disable=SC2016 # quoted text is the body of a stub
# shellcheck disable=SC2319 # the status of the whole condition is meant
set -u
cd "$(dirname "$0")" || exit 2
tmp=$(mktemp -d) && tmp=$(cd "$tmp" && pwd -P) || exit 2
trap 'rm -rf "${tmp:?}"' EXIT
home="$tmp/home"
spike="$home/up/spike"
bin="$home/.cargo/bin"
failures=0

check() { # description, status of the test
    if [ "$2" = 0 ]; then
        echo "ok: $1"
    else
        echo "FAILED: $1"
        failures=$((failures + 1))
    fi
}

# One stub stands for every command that run.sh starts.
# It first reads the file "change", which a test writes to make one command ($me) behave differently.
# run.sh clears the environment, so a test cannot use variables.
cat >"$tmp/stub" <<'EOF'
#!/bin/bash -p
me=${0##*/}
[ ! -f "$HOME/change" ] || . "$HOME/change"
case "$me $*" in
    "sysctl -n kern.hv_vmm_present") echo 1 ;;
    "id -u") echo 501 ;;
    "uname -m") echo arm64 ;;
    "cargo --version") echo "cargo 1.100.1 (0000000 2026-01-01)" ;;
    "rustc --version") echo "rustc 1.100.1 (0000000 2026-01-01)" ;;
    "cargo deny --version") echo "cargo-deny 0.22.3" ;;
    "cargo vet --version") echo "cargo-vet 0.10.5" ;;
    "cargo deny "*deny-control.toml*) echo "bans FAILED, licenses FAILED, sources FAILED"; exit 1 ;;
    "cargo deny "*) echo "${!#} ok" ;;
    "python3 -I -B "*) echo "PASS         a1  stub" ;;
    "sandbox-exec "*)
        profile=$4
        shift 4
        case "$1 $profile" in /usr/bin/touch* | "curl "*"deny network"*) exit 1 ;; esac
        SANDBOXED=$profile "$@" ;;
    dirname* | mktemp* | date* | mkdir* | cp* | rm* | cat* | cmp* | grep* | shasum*) PATH=/usr/bin:/bin exec "$me" "$@" ;;
esac
EOF
chmod +x "$tmp/stub"

fresh() { # a new home folder with the stubs and a copy of the spike folder
    rm -rf "${home:?}"
    mkdir -p "$bin" "$spike"
    for name in sysctl id uname sw_vers csrutil cargo rustc cargo-deny cargo-vet python3 git cc curl sandbox-exec \
        dirname mktemp date mkdir cp rm cat cmp grep shasum; do
        ln -s "$tmp/stub" "$bin/$name"
    done
    cp -R Cargo.toml Cargo.lock deny.toml analyse.py supply-chain "$spike"
    # The copy finds commands among the stubs only.
    sed -e 's#:/usr/bin:/bin:/usr/sbin:/sbin"#"#' -e "s#/usr/bin/sandbox-exec#$bin/sandbox-exec#g" run.sh >"$spike/run.sh"
    chmod +x "$spike/run.sh"
}
run() { # variables of the caller
    env -i HOME="$home" PATH="$bin" "$@" "$spike/run.sh" >"$tmp/said.txt" 2>&1
    code=$?
    results=$(cat "$home"/F2-S-5-*/results.txt 2>/dev/null)
}
refuses() { # what is wrong, words of the message, body of the change
    [ -z "${3:-}" ] || echo "$3" >"$home/change"
    run
    [ "$code" = 3 ] && grep -q "^STOPPED: .*$2" "$tmp/said.txt" && [ -z "$results" ]
    check "stops: $1" $?
    fresh
}
gives() { # what is wrong, status, check, body of the change
    [ -z "${4:-}" ] || echo "$4" >"$home/change"
    run
    [ "$(grep -c "^[A-Z]* *$3 " <<<"$results")" = 1 ] && grep -q "^$2 *$3 " <<<"$results"
    check "$3 is $2: $1" $?
    fresh
}

fresh
! grep -Eq ':/usr/bin|/usr/bin/sandbox-exec' "$spike/run.sh"
check "the copy of run.sh uses the stubs" $?

run
[ "$code" = 2 ] && grep -q '^PASS 7, FAIL 0, INCONCLUSIVE 1$' "$tmp/said.txt" && [ "$(grep -c . <<<"$results")" = 8 ]
check "a run in the expected guest reaches the summary" $?
fresh

# ---- The refusals at the start ----
refuses 'not a virtual machine' 'not a virtual machine' 'if [ "$me" = sysctl ]; then echo 0; exit; fi'
refuses 'root' 'as root' 'if [ "$me" = id ]; then echo 0; exit; fi'
refuses 'no user ID' 'user ID' 'if [ "$me" = id ]; then exit 1; fi'
refuses 'another processor' 'not arm64' 'if [ "$me" = uname ]; then echo x86_64; exit; fi'
refuses 'the folder of the script is not found' 'folder of this script' 'if [ "$me" = dirname ]; then echo /nowhere; exit; fi'
for name in Cargo.toml Cargo.lock deny.toml analyse.py supply-chain/config.toml supply-chain/audits.toml supply-chain/imports.lock; do
    rm "${spike:?}/${name:?}"
    refuses "no $name" "missing file: $name"
done
for name in cargo rustc cargo-deny cargo-vet python3 git cc curl sandbox-exec; do
    rm "${bin:?}/${name:?}"
    refuses "no $name" "missing tool: .*$name"
done
for name in 'cargo' 'rustc' 'cargo deny' 'cargo vet' python3 git cc; do
    refuses "$name does not start" 'does not start' "if [ \"\$me \$*\" = '$name --version' ]; then exit 1; fi"
done
for wrong in 'cargo:cargo 1.100.0' 'rustc:rustc 1.100.1-nightly' 'cargo deny:cargo-deny 0.22.30' 'cargo vet:cargo-vet 0.10.6 instead of 0.10.5' 'cargo vet:other 0.10.5'; do
    refuses "${wrong#*:}" 'must be exactly' "if [ \"\$me \$*\" = '${wrong%%:*} --version' ]; then echo '${wrong#*:}'; exit; fi"
done
refuses 'an old python3' '3.9 or later' 'if [ "$me $2" = "python3 -c" ]; then exit 1; fi'
for name in .cargo/config .cargo/config.toml deny.exceptions.toml .deny.exceptions.toml .cargo/deny.exceptions.toml .config/deny.exceptions.toml; do
    mkdir -p "$home/up/.cargo" "$home/up/.config"
    : >"$home/up/$name"
    refuses "a parent folder holds $name" "config file first: $home/up/$name"
done
for name in up/spike/deny.exceptions.toml .cargo/config.toml; do
    mkdir -p "$home/.cargo"
    : >"$home/$name"
    refuses "a config file is at $name" "config file first: $home/$name"
done
refuses 'no output directory' 'create the output' 'if [ "$me" = mktemp ]; then exit 1; fi'
refuses 'the output directory is in the spike folder' 'inside the spike' 'if [ "$me" = mktemp ]; then /bin/mkdir "$HOME/up/spike/out"; echo "$HOME/up/spike/out"; exit; fi'
refuses 'the output directory cannot be filled' 'fill the output' 'if [ "$me" = cp ]; then exit 1; fi'
refuses 'cargo fetch fails' 'cargo fetch' 'if [ "$me $1" = "cargo fetch" ]; then exit 1; fi'
refuses 'cargo metadata fails' 'metadata.err' 'if [ "$me $1" = "cargo metadata" ]; then exit 1; fi'
refuses 'cargo metadata for macOS fails' 'metadata-macos.err' 'case "$me $*" in "cargo metadata"*--filter-platform*) exit 1 ;; esac'
refuses 'cargo tree fails' 'cargo tree' 'if [ "$me $1" = "cargo tree" ]; then exit 1; fi'
refuses 'results.txt cannot be written' 'cannot write' 'if [ "$me $1" = "cargo build" ]; then /bin/mkdir "$CARGO_TARGET_DIR/../results.txt"; exit; fi'

# ---- The environment of the caller ----
env -i /bin/bash -p "$spike/run.sh" >"$tmp/said.txt" 2>&1
[ $? = 3 ] && grep -q '^STOPPED: HOME is not set' "$tmp/said.txt"
check "stops: HOME is not set" $?
echo 'if [ "$me $1" = "cargo build" ]; then /usr/bin/env >"$HOME/env.txt"; fi' >"$home/change"
echo 'echo STARTUP; exit 0' >"$tmp/startup"
run PATH=/nowhere BASH_ENV="$tmp/startup" HOST_CC=x TARGET_CC=x HOST_CFLAGS=x AR=x CROSS_COMPILE=x SDKROOT=x CARGO_BUILD_RUSTC=x UNKNOWN=x
own='HOME|PATH|PWD|OLDPWD|SHLVL|_|RUSTUP_TOOLCHAIN|RUSTUP_AUTO_INSTALL|CARGO_TERM_COLOR|CARGO_HOME|CARGO_TARGET_DIR|TMPDIR|SANDBOXED'
[ "$code" = 2 ] && [ -s "$home/env.txt" ] && ! grep -Ev "^($own)=" "$home/env.txt"
check "the build gets no variable of the caller" $?
fresh
for odd in 'NOT.A.NAME=x' 'BASH_FUNC_cargo%%=() { echo hidden; }'; do
    run "$odd"
    [ "$code" = 3 ] && grep -q '^STOPPED: a variable of the caller' "$tmp/said.txt" && [ -z "$results" ]
    check "stops: a variable that cannot be cleared: ${odd%%=*}" $?
done
fresh

# ---- The arguments ----
echo 'case "$me $*" in
    *" --version") ;;
    "cargo "*) echo "$*" >>"$HOME/calls.txt"; echo "$RUSTUP_TOOLCHAIN $RUSTUP_AUTO_INSTALL $CARGO_HOME $CARGO_TARGET_DIR" >>"$HOME/setup.txt" ;;
    "python3 "*analyse.py*) echo "$*" >>"$HOME/calls.txt" ;;
esac' >"$home/change"
run
{
    echo 'fetch --locked'
    echo 'metadata --locked --offline --format-version 1'
    echo 'metadata --locked --offline --format-version 1 --filter-platform aarch64-apple-darwin'
    for name in kexatd kexat-courier kexat-bridge kexat-parse kexat kexat-uninstall; do
        echo "tree --locked --offline --edges normal,build --prefix none --format {p} --package $name --target aarch64-apple-darwin"
    done
    echo 'tree --locked --offline --edges normal,build --prefix none --format {p} --workspace --target aarch64-apple-darwin'
    echo 'tree --locked --offline --edges normal,build --prefix none --format {p} --package kexat-crypto --target x86_64-unknown-linux-gnu'
    for name in 'OUT/deny-control.toml check bans licenses sources' 'HERE/deny.toml check advisories' 'HERE/deny.toml check bans' \
        'HERE/deny.toml check licenses' 'HERE/deny.toml check sources'; do
        echo "deny --color never --locked --manifest-path HERE/Cargo.toml --config $name"
    done
    echo 'vet --locked --manifest-path HERE/Cargo.toml --store-path OUT/supply-chain --cache-dir OUT/vet-cache --output-format json'
    echo '-I -B HERE/analyse.py OUT'
    echo 'build --workspace --locked --offline'
} >"$tmp/calls.txt"
short() { sed -E -e "s#$spike#HERE#g" -e "s#$home/F2-S-5-[^/ ]*#OUT#g" "$1"; }
short "$home/calls.txt" | diff "$tmp/calls.txt" -
check "cargo, its tools and analyse.py get the expected arguments" $?
[ "$(short "$home/setup.txt" | sort -u)" = '1.100.1 0 OUT/cargo-home OUT/target' ]
check "cargo always gets the fixed toolchain and the folders of this run" $?
fresh

# ---- cargo-deny and cargo-vet ----
gives 'the policy that forbids the tree is not refused' INCONCLUSIVE d0 'case "$*" in *deny-control.toml*) echo "bans ok, licenses FAILED, sources FAILED"; exit 1 ;; esac'
gives 'the control failed' INCONCLUSIVE d2 'case "$*" in *deny-control.toml*) exit 1 ;; esac'
gives 'cargo-deny says so' FAIL d3 'case "$*" in *"check licenses") echo "licenses FAILED"; exit 4 ;; esac'
gives 'only the log says ok' INCONCLUSIVE d2 'case "$*" in *"check bans") echo "bans ok" >&2; exit ;; esac'
gives 'ok, but the exit code is not 0' INCONCLUSIVE d4 'case "$*" in *"check sources") echo "sources ok"; exit 1 ;; esac'
gives 'yanked crates were not checked' INCONCLUSIVE d1 'case "$*" in *"check advisories") echo "unable to check for yanked crates" >&2 ;; esac'
for line in 'ignore = []' 'exceptions = []' 'skip = []' 'skip-tree = []' 'allow-git = []'; do
    awk -v old="$line" '$0 == old { sub(/\[\]/, "[\"x\"]") } { print }' deny.toml >"$spike/deny.toml"
    gives "deny.toml has another value than $line" INCONCLUSIVE d2
done
printf '[sources.allow-org]\ngithub = ["x"]\n' >>"$spike/deny.toml"
gives 'deny.toml allows an organisation' INCONCLUSIVE d4
for edit in 's/^\[graph\]$/&\nexclude = ["libsqlite3-sys"]/' 's/^\[bans.build\]$/&\nbypass = [{ crate = "cc", allow-globs = ["*"] }]/' \
    's/^yanked = "deny"/yanked = "warn"/' 's/, "x86_64-unknown-linux-gnu"//' '/crate = "openssl"/d'; do
    sed "$edit" deny.toml >"$spike/deny.toml"
    run
    ! cmp -s deny.toml "$spike/deny.toml" && [ "$(grep -c '^INCONCLUSIVE *d[1-4] ' <<<"$results")" = 4 ]
    check "d1 to d4 are INCONCLUSIVE: deny.toml changed by $edit" $?
    fresh
done
echo 'if [ "$me $1" = "cargo vet" ]; then echo "$*" >>"$HOME/vet.txt"; fi' >"$home/change"
run
grep -q -- "--store-path $home/F2-S-5-[^ ]*/supply-chain " "$home/vet.txt" && diff -r supply-chain "$home"/F2-S-5-*/supply-chain
check "cargo vet uses the copy of the store that analyse.py reads" $?
fresh
gives 'analyse.py stops early' INCONCLUSIVE a0 'if [ "$me $2" = "python3 -B" ]; then exit 1; fi'

# ---- The build and the results ----
gives 'the sandbox does not start' INCONCLUSIVE f1 'if [ "$me" = sandbox-exec ]; then exit 1; fi'
gives 'the sandbox lets a file write through' INCONCLUSIVE f1 'case "$me $5" in "sandbox-exec /usr/bin/touch") exit 0 ;; esac'
gives 'the sandbox reports an error and still writes the file' INCONCLUSIVE f1 'case "$me $5" in "sandbox-exec /usr/bin/touch") : >"$6"; exit 1 ;; esac'
gives 'the network is down' INCONCLUSIVE f1 'if [ "$me" = curl ]; then exit 1; fi'
gives 'the sandbox lets the network through' INCONCLUSIVE f1 'case "$me $5" in "sandbox-exec curl") exit 0 ;; esac'
gives 'no build works' INCONCLUSIVE f1 'if [ "$me $1" = "cargo build" ]; then exit 1; fi'
# This build works only with the network, in a sandbox that limits file writes, from an empty target folder.
gives 'the build needs the network' FAIL f1 'if [ "$me $1" = "cargo build" ]; then
    case ${SANDBOXED:-} in *"(deny network*)"*) : >"$CARGO_TARGET_DIR/left"; exit 1 ;; *"(deny file-write*)"*) [ ! -e "$CARGO_TARGET_DIR/left" ]; exit ;; esac
    exit 1
fi'
gives 'Cargo.lock changed' INCONCLUSIVE g0 'if [ "$me $1" = "cargo build" ]; then echo >>"$HOME/up/spike/Cargo.lock"; fi'
echo 'if [ "$me $2" = "python3 -B" ]; then echo "FAIL         a1  stub"; exit; fi
if [ "$me $1" = "cargo build" ]; then /bin/mkdir -p "$CARGO_TARGET_DIR"; echo "PASS         a1  forged" >"$CARGO_TARGET_DIR/../results.txt"; fi' >"$home/change"
run
[ "$code" = 1 ] && grep -q '^PASS 6, FAIL 1, INCONCLUSIVE 1$' "$tmp/said.txt" && grep -q '^FAIL *a1  stub' <<<"$results" && ! grep -q forged <<<"$results"
check "code that runs in the build cannot change the results" $?

# The real sandbox with the profile of run.sh, on one harmless shell line that writes in the temporary folder.
profile=$(sed -n "s/^NO_NETWORK='\(.*\)'$/\1/p" run.sh)
mkdir "$tmp/target" "$tmp/nowhere"
write='echo x >"$1/in"; echo x >"$2/out"; echo x >/dev/null && echo ended'
[ "$(/usr/bin/sandbox-exec -D "TARGET=$tmp/target" -p "$profile" /bin/sh -c "$write" sh "$tmp/target" "$tmp" 2>/dev/null)" = ended ] &&
    [ -e "$tmp/target/in" ] && [ ! -e "$tmp/out" ]
check "the sandbox lets the build write in the target folder only" $?
[ "$(/usr/bin/sandbox-exec -p "$profile" /bin/sh -c "$write" sh "$tmp/nowhere" "$tmp/nowhere" 2>/dev/null)" = ended ] &&
    [ -z "$(ls -A "$tmp/nowhere")" ]
check "the sandbox without a target folder lets no file be written" $?

echo "failed checks: $failures"
[ "$failures" = 0 ]

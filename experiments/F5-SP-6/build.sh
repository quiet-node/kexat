#!/bin/bash
# F5/SP-6: builds the Rust side and the Go reference tools and signs them ad hoc under the spike identity (PD-99). Runs only in a disposable macOS guest.
# Every download is checked: crates against Cargo.lock, Go modules against go.sum. The output, the download caches and the files that the Go tool keeps for itself stay in target/. Temporary files and the caches of the system's own tools do not.
HERE=$(cd "$(dirname "$0")" && pwd) || exit 2
# shellcheck source=lib.sh
. "$HERE/lib.sh"
require_guest

TOOLS="$HOME/kexat-tools"
export PATH="$TOOLS/rust/bin:$TOOLS/go/bin:$PATH"
case $(rustc --version) in "rustc 1.100.1 "*) ;; *) stop "Rust 1.100.1 is not in $TOOLS/rust" ;; esac
export GOTOOLCHAIN=local
TARGET="$HERE/target"
# The Go tool writes usage counters below HOME, and no variable moves them.
mkdir -p "$TARGET/go-home" || stop "cannot create $TARGET/go-home"
go() { HOME="$TARGET/go-home" command go "$@"; }
[ "$(go env GOVERSION)" = go1.27.5 ] || stop "Go 1.27.5 is not in $TOOLS/go"

PROGRAMS=(rust-age age age-keygen age-inspect encodecheck)
mkdir -p "$BIN" || stop "cannot create $BIN"

export CARGO_HOME="$TARGET/cargo-home" CARGO_TARGET_DIR="$TARGET/cargo"
(cd "$HERE" && cargo build --locked --release) || stop "the Rust side does not build"
cp "$TARGET/cargo/release/kexat-spike-f5-sp-6" "$BIN/rust-age" || stop "cannot copy the Rust program"

export GOPATH="$TARGET/gopath" GOCACHE="$TARGET/gocache" GOMODCACHE="$TARGET/gomod"
export GOPROXY=https://proxy.golang.org GOFLAGS="-mod=readonly -modcacherw" CGO_ENABLED=0
(cd "$HERE/go-reference" && go build -o "$BIN/" ./encodecheck \
    filippo.io/age/cmd/age filippo.io/age/cmd/age-keygen filippo.io/age/cmd/age-inspect) ||
    stop "the Go reference does not build"

for program in "${PROGRAMS[@]}"; do
    codesign --force -s - -i "invalid.kexat.spike.$program" "$BIN/$program" || stop "cannot sign $program"
done

{
    rustc --version &&
        cargo --version &&
        grep -A 3 '^name = "age"$' "$HERE/Cargo.lock" &&
        go version -m "$BIN/age" "$BIN/age-keygen" "$BIN/age-inspect" "$BIN/encodecheck"
} >"$TARGET/versions.txt" || stop "cannot record the versions"
for program in age age-keygen age-inspect encodecheck; do
    go version -m "$BIN/$program" | grep -q 'filippo.io/age.*v1\.4\.0.*h1:1WiolPTPrUqRHJEnqIBkUs31omwmDJTLFwVln7MHorI=' ||
        stop "$program does not carry the pinned age version and checksum"
done
# run.sh trusts bin.sha256, so a partial list must never carry that name.
rm -f "$TARGET/bin.sha256"
(cd "$BIN" && shasum -a 256 "${PROGRAMS[@]}") >"$TARGET/bin.sha256.partial" ||
    stop "cannot record the checksums"
mv "$TARGET/bin.sha256.partial" "$TARGET/bin.sha256" || stop "cannot record the checksums"
echo "Built. Next: run.sh"

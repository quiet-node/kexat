#!/bin/bash
# SA/S-12: builds the programs of the guest and signs them ad hoc under the spike identity (PD-99), with
# the hardened runtime that ADR 0050 asks for the courier and ADR 0043 for every program.
# Runs only in a disposable guest, as the login user. Cargo checks every crate against Cargo.lock.
# Usage: build.sh
set -u
HERE=$(cd "$(dirname "$0")" && pwd) || exit 2

stop() { echo "INCONCLUSIVE | build | $1"; echo "NEXT | build | correct this and run build.sh again"; exit 2; }

[ "$(sysctl -n kern.hv_vmm_present 2>/dev/null)" = 1 ] || stop "not a guest: refusing to start; it runs only in the disposable guest"
[ "$(id -u)" != 0 ] || stop "do not start this as root"
TOOLS="$HOME/kexat-tools"
export PATH="$TOOLS/rust/bin:/usr/bin:/bin:/usr/sbin:/sbin"
case $(rustc --version) in "rustc 1.100.1 "*) ;; *) stop "Rust 1.100.1 is not in $TOOLS/rust" ;; esac

export CARGO_HOME="$HERE/target/cargo-home"
BUILT="$HERE/target/built"
PROGRAMS=(tcp tcp-hostile spike-core spike-agent test-server)

# build_in TARGET_FOLDER FOLDER ARGUMENTS: each build has its own target folder, so that no build
# replaces the program of another.
build_in() {
  local target="$HERE/target/$1" folder=$2
  shift 2
  (cd "$folder" && CARGO_TARGET_DIR="$target" cargo build --locked --release "$@") ||
    stop "$target does not build"
}
# First, so that a failed build leaves no older programs that admin-setup.sh would take.
rm -rf "${BUILT:?}" && mkdir -p "$BUILT" || stop "cannot make $BUILT"
build_in genuine "$HERE" -p courier -p spike-core -p spike-agent
build_in hostile "$HERE" -p courier --features hostile
build_in servers "$HERE/../F2-S-6" -p kit --bin test-server

cp "$HERE/target/genuine/release/kexat-courier" "$BUILT/tcp" &&
  cp "$HERE/target/hostile/release/kexat-courier" "$BUILT/tcp-hostile" &&
  cp "$HERE/target/genuine/release/spike-core" "$HERE/target/genuine/release/spike-agent" \
    "$HERE/target/servers/release/test-server" "$BUILT/" || stop "cannot copy the programs"
for program in "${PROGRAMS[@]}"; do
  case $program in tcp*) name=kexat-courier ;; *) name=$program ;; esac
  codesign --force -s - -o runtime -i "invalid.kexat.spike.$name" "$BUILT/$program" || stop "cannot sign $program"
done
# admin-setup.sh trusts programs.sha256, so a partial list must never carry that name.
(cd "$BUILT" && shasum -a 256 "${PROGRAMS[@]}") >"$BUILT/partial" &&
  mv "$BUILT/partial" "$BUILT/programs.sha256" || stop "cannot record the checksums"
echo "Built. Next, as an administrator: admin-setup.sh"

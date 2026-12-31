#!/bin/bash
# Builds kexat and kexatd as a release has them, from an empty target folder, in the checkout of GITHUB_WORKSPACE and with the packages that are fetched
# already. The two builds of a release run this script, so that they differ in the machine only (ADR 0027).
#
# Usage: build_programs.sh COMMANDS. COMMANDS is a new file for what Cargo prints and the commands that the build scripts ran. The SHA-256 of the two unsigned
# programs goes to standard output, as PROGRAM=SHA-256.
set -euo pipefail

commands=$1
start=$(dirname "$0")/start_cargo.sh
cd "$GITHUB_WORKSPACE"
[ ! -e target/release ] || { echo "There is a build already." >&2; exit 1; }
# The commit gives the date that the compiler may write into a program.
SOURCE_DATE_EPOCH=$(git show -s --format=%ct HEAD)
export SOURCE_DATE_EPOCH CC_ENABLE_DEBUG_OUTPUT=1 CARGO_NET_OFFLINE=true
{ rustc -vV; bash "$start" cargo -vV; } >"$commands"
bash "$start" cargo build --release --locked -v -p kexat -p kexatd >>"$commands" 2>&1 || { cat "$commands" >&2; exit 1; }
# The build scripts leave the commands of the C compiler in the target folder.
grep -rhI '^running: ' target/release/build >>"$commands"
for program in kexat kexatd; do echo "$program=$(shasum -a 256 "target/release/$program" | cut -d ' ' -f 1)"; done

#!/usr/bin/env bash
# Start a command that uses Cargo with nothing of the machine in it (ADR 0054, amendment of 2026-12-30, the package check, item 9, "Outside the repository: the job").
#
# Usage, in a CI job: start_cargo.sh COMMAND [ARGUMENT ...]
#
# The command gets the variables listed below and no other. Two of them have an input: CARGO_NET_OFFLINE, and KEXAT_CARGO_HOME, the name of the folder, for a step that needs a Cargo home of its own. Every Cargo home is a folder of this job. The script stops when Cargo would read a settings file from that home or from a folder above the current one. A settings file inside the checkout is the matter of check_allowlist.py.
set -euo pipefail

if [ "${1:-}" = env ]; then
  echo "::error::A command sets no variable of its own."
  exit 1
fi

cargo_home=$RUNNER_TEMP/${KEXAT_CARGO_HOME:-cargo-home}
places=("$cargo_home")
folder=$PWD
while [ "$folder" != / ]; do
  folder=$(dirname "$folder")
  places+=("${folder%/}/.cargo")
done
for place in "${places[@]}"; do
  for file in "$place/config" "$place/config.toml"; do
    if [ -e "$file" ] || [ -L "$file" ]; then
      echo "::error::Cargo settings file outside the checkout: $file"
      exit 1
    fi
  done
done

toolchain=$(sed -n 's/^channel = "\([0-9][0-9.]*\)"$/\1/p' "$GITHUB_WORKSPACE/rust-toolchain.toml")
if [ -z "$toolchain" ]; then
  echo "::error::rust-toolchain.toml names no version"
  exit 1
fi

# The folder of the pinned toolchain itself: the images do not agree on where the programs of rustup are.
programs=("$HOME/.rustup/toolchains/$toolchain"-*/bin)
if [ "${#programs[@]}" -ne 1 ] || [ ! -x "${programs[0]}/cargo" ]; then
  echo "::error::The pinned toolchain is not installed, or for more than one kind of machine."
  exit 1
fi

exec env -i \
  PATH="${programs[0]}:/usr/bin:/bin" \
  HOME="$HOME" \
  RUSTUP_HOME="$HOME/.rustup" \
  RUSTUP_TOOLCHAIN="$toolchain" \
  CARGO_HOME="$cargo_home" \
  CARGO="${programs[0]}/cargo" \
  CARGO_NET_OFFLINE="${CARGO_NET_OFFLINE:-false}" \
  "$@"

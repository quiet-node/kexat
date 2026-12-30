#!/usr/bin/env bash
# Start a command that uses Cargo with nothing of the machine in it (ADR 0054, amendment of 2026-12-30, the package check, item 9, "Outside the repository: the job").
#
# Usage, in a CI job: start_cargo.sh COMMAND [ARGUMENT ...]
#
# The command gets the variables listed below and no other. Its Cargo home is a folder of this job. The script stops when Cargo would read a settings file from that home or from a folder above the current one. A settings file inside the checkout is the matter of check_allowlist.py.
set -euo pipefail

cargo_home=$RUNNER_TEMP/cargo-home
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

printf '#!/bin/bash\necho "$*" >> /tmp/rustc.log\nexec rustc "$@"\n' > /tmp/rustc-proof; chmod +x /tmp/rustc-proof
exec env -i \
  PATH="$HOME/.cargo/bin:/usr/bin:/bin" \
  HOME="$HOME" \
  RUSTUP_HOME="$HOME/.rustup" \
  RUSTUP_TOOLCHAIN="$toolchain" \
  CARGO_HOME="$cargo_home" \
  RUSTC=/tmp/rustc-proof \
  CARGO_NET_OFFLINE="${CARGO_NET_OFFLINE:-false}" \
  "$@"

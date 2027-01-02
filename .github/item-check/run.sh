#!/usr/bin/env bash
# The item check (ADR 0045, amendment of 2026-12-27, item 3): builds the reader, driver.rs, with the pinned nightly compiler, reads code with it and compares every use of an outside package with list.toml. It compiles for reading only: nothing that it writes ships (ADR 0054, amendment "a nightly compiler for the item check").
#
# Usage, on a GitHub-hosted runner:
#   run.sh workspace FOLDER    read every library and program of the workspace in the current folder; the packages have been fetched into the folder that CARGO_HOME names
#   run.sh unpack PROOF        write the test programs under .github/item-check/proof in the current folder into the new folder PROOF as a workspace that Cargo can read, with the list of packages of the current folder beside it; this runs nothing of the current folder
#   run.sh proof FOLDER PROOF  read the test programs in PROOF and require that each is refused or allowed as it says; their packages have been fetched into the folder that CARGO_HOME names
# FOLDER is new and gets the reader, the records and the build.
set -euo pipefail
mode=$1
here=$(cd "$(dirname "$0")" && pwd)
if [ "$mode" = unpack ]; then
  # The two files have other names in the repository, where every package is a member of the workspace.
  cp -R .github/item-check/proof "$2"
  for folder in "$2" "$2"/stand-ins/*; do mv "$folder/manifest.toml" "$folder/Cargo.toml"; done
  mv "$2/lock.toml" "$2/Cargo.lock"
  mkdir "$2/third_party"
  cp third_party/ALLOWLIST.md "$2/third_party/"
  exit
fi
read -r nightly version < "$here/nightly.txt"
target=aarch64-apple-darwin
mkdir "$2" # Stops when it is there: records of an earlier run could stand in for missing ones.
out=$(cd "$2" && pwd)
mkdir "$out/records"

rustup toolchain install "$nightly" --profile minimal --component rustc-dev,llvm-tools --target "$target" --no-self-update
root=$(rustc "+$nightly" --print sysroot)
# The mode `workspace` compares the version in the file with the one that ships, so the file has to be right (ADR 0054, the same amendment, item 4).
if [[ $("$root/bin/rustc" --version) != "rustc $version-nightly "* ]]; then
  echo "::error::$nightly calls itself another version than nightly.txt says."
  exit 1
fi
"$root/bin/rustc" --edition 2024 -O "$here/driver.rs" -o "$out/driver" -C link-arg=-Wl,-rpath,"$root/lib"

# Cargo gets these variables and no other, so nothing of the machine changes what is read.
start_cargo() {
  env -i PATH="$root/bin:/usr/bin:/bin" HOME="$HOME" CARGO_HOME="$CARGO_HOME" CARGO_NET_OFFLINE=true CARGO_TARGET_DIR="$out/target" \
    RUSTC="$root/bin/rustc" RUSTC_WORKSPACE_WRAPPER="$out/driver" ITEM_CHECK_OUT="$out/records" ITEM_CHECK_OWN="${own:-}" "$root/bin/cargo" "$@"
}

case "$mode" in
  proof)
    own=item_check_proof
    cd "$3"
    start_cargo check --release --locked --target "$target"
    python3 -I "$here/check_proof.py" "$here/list.toml" "$out/records" src
    ;;
  workspace)
    # The check reads with the same minor version that ships (ADR 0054, the same amendment, item 4). A new toolchain comes first and the pin after it, so a pull request gets a warning. No release is built from a commit on main whose run is red.
    stable=$(sed -n 's/^channel = "\([0-9]*\.[0-9]*\)\.[0-9]*"$/\1/p' rust-toolchain.toml)
    if [ "$stable" != "${version%.*}" ]; then
      if [ "${GITHUB_EVENT_NAME:-}" = pull_request ]; then level=warning; else level=error; fi
      echo "::$level::The item check reads with the compiler $version, and rust-toolchain.toml names ${stable:-no version}.x. Move the pin in nightly.txt."
      if [ "$level" = error ]; then exit 1; fi
    fi
    start_cargo metadata --filter-platform "$target" --format-version 1 --locked > "$out/metadata.json"
    python3 -I "$here/targets.py" "$out"
    own=$(cat "$out/own")
    # Cargo merges the features of all that it builds together. So each package is read alone, as a release builds its programs, and its libraries of Kexat with it.
    for package in $(cat "$out/packages"); do
      start_cargo check --release --package "$package" --locked --target "$target"
    done
    # shellcheck disable=SC2046 # One word for each target.
    python3 -I "$here/check_items.py" "$here/list.toml" "$out/records" $(cat "$out/targets")
    ;;
  *)
    echo "::error::The first word is workspace, unpack or proof."
    exit 2
    ;;
esac

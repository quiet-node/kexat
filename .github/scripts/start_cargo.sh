#!/usr/bin/env bash
# Start a command that uses Cargo with nothing of the machine in it (ADR 0054, amendment of 2026-12-30, the package check, item 9, "Outside the repository: the job").
#
# Usage, in a CI job: start_cargo.sh COMMAND [ARGUMENT ...]
#
# COMMAND is `cargo`, or the full path of cargo-deny or cargo-vet in the folder "tools" of the job. Any other word stops the script: `env`, or a word like NAME=value, would set variables past the list. The script also stops when its own environment holds a variable that could change the build. The command gets the variables listed below and no other. One of them has an input: CARGO_NET_OFFLINE. The Cargo home is a folder of this job. The script stops when Cargo would read a settings file from that home, from the current folder or from one above it. The one place that passes is the checkout itself: its settings file is the matter of check_allowlist.py.
set -euo pipefail

# Standard output belongs to the command, and a job may write it to a file.
stop() {
  echo "::error::$1" >&2
  exit 1
}

case "${1:-}" in
  cargo | "$RUNNER_TEMP/tools/cargo-deny" | "$RUNNER_TEMP/tools/cargo-vet") ;;
  *) stop "This script starts Cargo, cargo-deny and cargo-vet and nothing else." ;;
esac

# ADR 0013 wants a build to stop when a variable could change it, not only to go on without that variable (amendment of 2026-12-24, item 3, closed inputs). An empty value counts too. A name for one target holds the name of the target, for some programs with hyphens, which the shell cannot look up, so awk reads the names, each apart from its value. The message leaves the value out, since it could be private, and shows an odd character of a name as a question mark.
forbidden=$(LC_ALL=C /usr/bin/awk '
  BEGIN {
    for (name in ENVIRON) {
      if (name == "CARGO_NET_OFFLINE") continue
      if (name ~ /^((HOST|TARGET)_)?(CC|CXX|CXXSTDLIB|AR|RANLIB|(AR|RANLIB|C|CPP|CXX)FLAGS|PKG_CONFIG)(_|$)/ ||
          name ~ /^(CARGO|RUSTC|RUSTFLAGS|RUSTUP|CLANG|LD|RC|(LIB)?SQLITE3?|SQLCIPHER|(RUST_)?LIBC)(_|$)/ ||
          name ~ /(^|_)OPENSSL_/ ||
          name ~ /^(CPATH|(C|CPLUS|OBJC|OBJCPLUS)_INCLUDE_PATH|(LIBRARY|COMPILER|RUST_TARGET)_PATH|GCC_EXEC_PREFIX|CROSS_COMPILE)$/ ||
          name ~ /^(DEVELOPER_DIR|TOOLCHAINS|SDKROOT|SYSROOT|[A-Z]+_DEPLOYMENT_TARGET)$/ ||
          name ~ /^(CRATE_CC_NO_DEFAULTS|CCC_OVERRIDE_OPTIONS|SOURCE_DATE_EPOCH)$/) {
        gsub(/[^A-Za-z0-9_-]/, "?", name)
        printf " %s", name
      }
    }
  }')
if [ -n "$forbidden" ]; then
  stop "Cargo does not start, because these variables could change the build:$forbidden"
fi

cargo_home=$RUNNER_TEMP/cargo-home
places=("$cargo_home")
folder=$(pwd -P) # Cargo reads the folders above the real one, not above a link to it.
if [ "$folder" = "$(cd "$GITHUB_WORKSPACE" && pwd -P)" ]; then folder=$(dirname "$folder"); fi
until [ "$folder" = / ]; do
  places+=("$folder/.cargo")
  folder=$(dirname "$folder")
done
places+=("/.cargo")
for place in "${places[@]}"; do
  for file in "$place/config" "$place/config.toml"; do
    if [ -e "$file" ] || [ -L "$file" ]; then
      stop "Cargo would read a settings file: $file"
    fi
  done
done

toolchain=$(sed -n 's/^channel = "\([0-9][0-9.]*\)"$/\1/p' "$GITHUB_WORKSPACE/rust-toolchain.toml")
if [ -z "$toolchain" ]; then
  stop "rust-toolchain.toml names no version"
fi

# The folder of the pinned toolchain itself: the images do not agree on where the programs of rustup are.
programs=("$HOME/.rustup/toolchains/$toolchain"-*/bin)
if [ "${#programs[@]}" -ne 1 ] || [ ! -x "${programs[0]}/cargo" ]; then
  stop "The pinned toolchain is not installed, or for more than one kind of machine."
fi

# The one value that ADR 0013 records for the build of SQLCipher: item 5 of its amendment on the SQLCipher pin, the amendment that leaves out `dbstat`, the one that keeps the log of SQLCipher off, and the one on the two limits.
sqlite_flags="-USQLITE_TEMP_STORE -DSQLITE_TEMP_STORE=3 -DSQLITE_EXTRA_INIT_MUTEXED=sqlcipher_extra_init -USQLITE_ENABLE_LOAD_EXTENSION -DSQLITE_OMIT_LOAD_EXTENSION -USQLITE_ENABLE_FTS3 -USQLITE_ENABLE_FTS3_PARENTHESIS -USQLITE_ENABLE_FTS5 -USQLITE_ENABLE_RTREE -USQLITE_ENABLE_DBSTAT_VTAB -DSQLCIPHER_OMIT_DEFAULT_LOGGING -DSQLITE_MAX_COLUMN=16 -DSQLITE_MAX_EXPR_DEPTH=16"

# The crate `cc` then prints each command of the C compiler, and changes none. ADR 0013 asks for that command in the output of the build (amendment of 2026-12-24, item 3, Proof).
# CC names the C compiler in full, so the folder order of PATH does not choose it. The value 1 keeps a compiler of the Clang family, such as the one of macOS, from loading a default configuration file, which could add flags to every command without a trace in the command itself (item 3, closed inputs).
# SOURCE_DATE_EPOCH is 2027-01-01 at 00:00 UTC, for a tool that writes a time into what it makes: ADR 0045 (amendment of 2026-12-26, item 5) asks for a whole number of seconds.
exec env -i \
  PATH="${programs[0]}:/usr/bin:/bin" \
  HOME="$HOME" \
  RUSTUP_HOME="$HOME/.rustup" \
  RUSTUP_TOOLCHAIN="$toolchain" \
  CARGO_HOME="$cargo_home" \
  CARGO="${programs[0]}/cargo" \
  LIBSQLITE3_FLAGS="$sqlite_flags" \
  CC_ENABLE_DEBUG_OUTPUT=1 \
  CC=/usr/bin/cc \
  CLANG_NO_DEFAULT_CONFIG=1 \
  SOURCE_DATE_EPOCH=1798761600 \
  CARGO_NET_OFFLINE="${CARGO_NET_OFFLINE:-false}" \
  "$@"

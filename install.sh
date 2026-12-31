#!/bin/sh
# Installs or updates the first trial version of Kexat. It is for made-up passwords only: some protections are still missing.
#
# This file is the source. The build of a release fills in VERSION and SHA256 and puts the result into the release, and the text of the release holds the
# line that downloads that file, checks it and runs it. Without the two values this script stops.
#
# It needs no administrator rights. It downloads the programs of its release and compares their checksum. Then it tries them with an empty vault in a
# folder of their own. Only if they work does it stop an installed kexatd and replace the programs in ~/kexat-app. If the new programs cannot open your
# vault, the earlier ones come back. It writes nothing into ~/kexat-demo, the folder with your vault.
#
# To remove Kexat: run `~/kexat-app/kexat stop`, then delete the folders ~/kexat-app and ~/kexat-demo. That deletes the saved logins too.

set -u
PATH=/usr/bin:/bin:/usr/sbin:/sbin

REPO=quiet-node/kexat
# The release that this script installs, and the SHA-256 of its archive.
VERSION=
SHA256=

# Ends with the reason $1 and what is left on this Mac, $2.
fail() {
  printf '\nKexat was NOT installed: %s\n%s\n' "$1" "$2" >&2
  exit 1
}

# Writes what is at the address $1 into the file $2.
fetch() {
  curl -fsSL --proto '=https' --proto-redir '=https' --connect-timeout 20 --output "$2" "$1"
}

is_running() { pgrep -x -f "$app/kexatd" >/dev/null; }

# Puts the earlier programs back, starts them again if they ran, and ends with the reason $1.
back() {
  if [ -d "$old" ]; then
    # A kexatd that could not open the vault still runs, and only a kexat of the same build can stop it.
    "$app/kexat" stop >/dev/null || pkill -x -f "$app/kexatd"
    rm -rf "$HOME/kexat-app"
    mv "$old" "$app" || fail "$1" "The programs that were installed before are in $old."
  fi
  if [ "$was_running" = yes ] && ! is_running; then "$app/kexat" start >/dev/null; fi
  fail "$1" "$unchanged"
}

# Runs the new kexat with an empty home folder of its own.
try() { HOME=$new/try "$new/kexat" "$@" >/dev/null </dev/null; }

# Everything runs from here, so a script that arrives only in part does nothing.
main() {
  unchanged="Nothing was changed."
  { [ -n "${HOME:-}" ] && [ -d "$HOME" ]; } || fail "HOME does not name your home folder." "$unchanged"
  app=$HOME/kexat-app
  new=$HOME/kexat-app.new
  old=$HOME/kexat-app.old
  vault=$HOME/kexat-demo/data

  [ -n "$VERSION" ] || fail "this is only the source of the installer. Use the line in the text of a release." "$unchanged"
  [ "$(id -u)" -ne 0 ] || fail "run it as your own user, without sudo." "$unchanged"
  [ "$(uname -s)" = Darwin ] || fail "Kexat runs on a Mac only." "$unchanged"
  # A shell under Rosetta calls the machine x86_64.
  [ "$(sysctl -n hw.optional.arm64 2>/dev/null)" = 1 ] || fail "Kexat needs a Mac with an Apple chip." "$unchanged"
  macos=$(sw_vers -productVersion)
  [ "${macos%%.*}" -ge 15 ] || fail "Kexat needs macOS 15 or later, and this is $macos." "$unchanged"

  cat <<'END'
This is a trial version of Kexat, for trying it out with made-up passwords only. Do not save a real one. These protections are missing:
  - Every program in your macOS account can read all saved values.
  - The key lies in a file beside the vault. A Time Machine backup, or a stolen Mac without FileVault, gives away both.
  - Kexat does not check whether FileVault is on or automatic login is off.
  - There is no recovery key and no backup. A lost or damaged key file ends the vault.
  - There is no log, and Kexat does not notice an older or a changed vault.
  - Nothing limits how much a program saves, changes or deletes.
  - Another program in your macOS account can replace Kexat itself, now or later.
  - macOS does not check these programs by itself, and they carry no signature of a known developer.
  - Version 0.1 and later do not open this vault.

END

  # An earlier run was cut off between its two renames.
  if [ -d "$old" ] && [ ! -e "$app" ]; then mv "$old" "$app" || fail "the earlier programs could not be put back." "They are in $old."; fi
  if [ -d "$app" ]; then unchanged="The programs that were installed before are still there and unchanged."; fi

  work=$(mktemp -d) || fail "macOS gave no temporary folder." "$unchanged"
  trap 'rm -rf "$work"' EXIT

  name=kexat-$VERSION-aarch64-apple-darwin
  echo "Downloading $name ..."
  fetch "https://github.com/$REPO/releases/download/$VERSION/$name.tar.gz" "$work/$name.tar.gz" || fail "the download failed." "$unchanged"
  echo "$SHA256  $work/$name.tar.gz" | shasum -a 256 -c >/dev/null 2>&1 || fail "the file does not match its checksum. Try again later." "$unchanged"

  rm -rf "$HOME/kexat-app.new" "$HOME/kexat-app.old"
  { tar -xzf "$work/$name.tar.gz" -C "$work" && mv "$work/$name" "$new" && mkdir "$new/try"; } || fail "the file could not be unpacked." "$unchanged"

  # A whole vault of its own shows that macOS lets both programs start and that they work.
  echo "Trying the new programs ..."
  if ! { try setup && try list && try stop; }; then
    pkill -x -f "$new/kexatd"
    rm -rf "$HOME/kexat-app.new"
    fail "the new programs do not work on this Mac. If a window says Not Opened, click Done: macOS blocked them." "$unchanged"
  fi
  rm -rf "$HOME/kexat-app.new/try"

  was_running=no
  if is_running; then
    was_running=yes
    "$app/kexat" stop >/dev/null || back "the running kexatd could not be stopped."
  fi
  if [ -d "$app" ]; then mv "$app" "$old" || back "the installed programs could not be moved."; fi
  mv "$new" "$app" || back "the new programs could not be put in place."

  if [ ! -d "$vault" ]; then
    rm -rf "$HOME/kexat-app.old"
    printf 'Kexat %s is installed. Now make your vault with this command:\n  ~/kexat-app/kexat setup\n' "$VERSION"
  elif "$app/kexat" start >/dev/null </dev/null && "$app/kexat" list >/dev/null </dev/null; then
    rm -rf "$HOME/kexat-app.old"
    echo "Kexat $VERSION is installed and running. Your vault opens."
  elif [ -d "$old" ]; then
    back "the new programs could not open your vault. The line above says why."
  else
    fail "your vault could not be opened. The line above says why." "The new programs are in $app, and the vault is unchanged."
  fi
}

main

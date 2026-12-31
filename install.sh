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
# While ~/kexat-app.old exists, an update is not finished, and that folder holds the last programs that worked. The next run puts them back first, also
# when this one was cut off. ~/kexat-app.new holds nothing that is still needed.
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

# Removes the folder $1.
remove() {
  rm -rf "$1"
  [ ! -e "$1" ]
}

# The path of the kexatd in the folder $1 as a pattern that fits only itself.
pattern() { printf '%s' "$1/kexatd" | sed 's/[].[*^$+?(){}|\\]/\\&/g'; }

# pgrep answers 1 when there is none. Any other failure, such as a Ctrl-C, does not say so.
is_running() {
  pgrep -x -f "$(pattern "$1")" >/dev/null
  [ $? -ne 1 ]
}

# Ends the kexatd that runs from the folder $1, and succeeds when none does any more.
end() {
  tries=0
  while is_running "$1"; do
    pkill -x -f "$(pattern "$1")"
    tries=$((tries + 1))
    [ "$tries" -le 50 ] || return 1
    sleep 0.1
  done
}

# Stops the installed kexatd. One that does not answer, or that is of another build, is ended by its path.
stop() {
  "$app/kexat" stop >/dev/null 2>&1
  end "$app"
}

# Puts the last programs that worked back, if an update was not finished.
restore() {
  [ -d "$old" ] || return 0
  if [ -d "$app" ]; then
    stop && remove "$new" && mv "$app" "$new" || return 1
  fi
  mv "$old" "$app" && remove "$new"
}

# Ends with the reason $1 after everything is as it was before.
back() {
  # Not ignored but caught: the kexatd that starts below would take over an ignored signal and could not be ended.
  trap : HUP INT TERM
  end "$new"
  restore || fail "$1" "The last programs that worked are in $old. The next installation puts them back."
  remove "$new"
  if [ "$had_programs" = no ]; then
    [ ! -d "$app" ] || { stop && remove "$app"; } || fail "$1" "The folder $app could not be removed."
    fail "$1" "No Kexat is installed."
  fi
  if [ "$was_running" = yes ] && [ -d "$vault" ] && ! "$app/kexat" start >/dev/null </dev/null; then
    fail "$1" "The programs that were installed before are in $app, but kexatd did not start. Try: ~/kexat-app/kexat start"
  fi
  fail "$1" "The programs that were installed before are still in $app."
}

# The build in the folder $1, as v1.2.3, or nothing.
build_of() { head -n 1 "$1/version.txt" 2>/dev/null | grep -E -x 'v[0-9]{1,9}(\.[0-9]{1,9}){2}'; }

# Runs the new kexat with an empty home folder of its own.
try() { HOME=$new/try "$new/kexat" "$@" >/dev/null </dev/null; }

# Everything runs from here, so a script that arrives only in part does nothing.
main() {
  unchanged="Nothing was changed."
  # The real path of the home folder, without links: kexatd runs under it.
  HOME=$(cd "${HOME:-/nowhere}" 2>/dev/null && pwd -P) || fail "HOME does not name your home folder." "$unchanged"
  export HOME
  app=$HOME/kexat-app
  new=$HOME/kexat-app.new
  old=$HOME/kexat-app.old
  lock=$HOME/kexat-app.lock
  vault=$HOME/kexat-demo/data

  [ -n "$VERSION" ] || fail "this is only the source of the installer. Use the line in the text of a release." "$unchanged"
  [ "$(id -u)" -ne 0 ] || fail "run it as your own user, without sudo." "$unchanged"
  [ "$(uname -s)" = Darwin ] || fail "Kexat runs on a Mac only." "$unchanged"
  # A shell under Rosetta calls the machine x86_64.
  [ "$(sysctl -n hw.optional.arm64 2>/dev/null)" = 1 ] || fail "Kexat needs a Mac with an Apple chip." "$unchanged"
  macos=$(sw_vers -productVersion)
  [ "${macos%%.*}" -ge 15 ] || fail "Kexat needs macOS 15 or later, and this is $macos." "$unchanged"
  # The trial of the new programs needs 18 more bytes, and Kexat takes at most 77.
  [ "$(printf '%s' "$HOME" | wc -c)" -le 59 ] || fail "the path of your home folder is longer than 59 bytes." "$unchanged"

  cat <<'END'
This is a trial version of Kexat, for trying it out with made-up passwords only. Do not save a real one. These protections are missing:
  - Every program in your macOS account can read all saved values.
  - The key lies in a file beside the vault. A Time Machine backup, or a stolen Mac without FileVault, gives away both.
  - Kexat does not check whether FileVault is on or automatic login is off.
  - There is no recovery key and no backup. A lost or damaged key file ends the vault.
  - There is no log, and Kexat does not notice an older or a changed vault.
  - Nothing limits how much a program saves, changes or deletes.
  - Another program in your macOS account can replace Kexat itself, now or later.
  - Do not rely on a check by macOS: the programs carry no signature of a known developer.
  - The review of how Kexat encrypts is not finished, and nobody from outside the project has checked Kexat.
  - Version 0.1 and later do not open this vault.

END

  # shlock takes over the file of a process that is gone, but not in the second in which that process made it.
  shlock -f "$lock" -p $$ || { sleep 1 && shlock -f "$lock" -p $$; } || {
    [ -e "$lock" ] || fail "the file $lock could not be made. Can you write into your home folder?" "$unchanged"
    fail "another installation is running. If you are sure that none is, delete the file $lock and try again." "This run changed nothing."
  }
  was_running=no
  had_programs=no
  if [ -d "$app" ] || [ -d "$old" ]; then had_programs=yes; fi
  work=
  trap 'rm -rf "$work"; rm -f "$lock"' EXIT
  trap 'back "it was interrupted."' HUP INT TERM
  # A cut-off installation leaves this folder. It may have stopped kexatd already.
  if [ -d "$new" ]; then was_running=yes; fi
  if [ -d "$old" ]; then
    restore || back "an earlier installation was cut off, and its programs could not be moved away."
    was_running=yes
    echo "An earlier installation was cut off. The programs from before it are back."
  fi

  # The line of an older release stays valid. Pasted by mistake, it would put a build with a known fault back.
  if [ -d "$app" ]; then
    free=1
    while [ -e "$app.broken$free" ]; do free=$((free + 1)); done
    installed=$(build_of "$app") || back "it is not clear which version is installed. To install $VERSION all the same, rename the folder of the programs with this command and use the line again:
  mv ~/kexat-app ~/kexat-app.broken$free
Do not touch the folder kexat-demo: it holds your vault."
    [ "$(printf '%s\n' "$installed" "$VERSION" | sort -V | tail -n 1)" = "$VERSION" ] ||
      back "$installed is installed, and this line is for the older $VERSION. The line of the newest version is on https://github.com/$REPO/releases"
  fi

  work=$(mktemp -d) || back "macOS gave no temporary folder."
  name=kexat-$VERSION-aarch64-apple-darwin
  echo "Downloading $name ..."
  fetch "https://github.com/$REPO/releases/download/$VERSION/$name.tar.gz" "$work/$name.tar.gz" || back "the download failed."
  echo "$SHA256  $work/$name.tar.gz" | shasum -a 256 -c >/dev/null 2>&1 || back "the file does not match its checksum. Try again later."

  { end "$new" && remove "$new"; } || back "the folder $new could not be removed."
  { tar -xzf "$work/$name.tar.gz" -C "$work" && mv "$work/$name" "$new" && echo "$VERSION" >"$new/version.txt" && mkdir "$new/try"; } || back "the file could not be unpacked."

  # A whole vault of its own shows that macOS lets both programs start and that they work.
  echo "Trying the new programs ..."
  { try setup && try list && try stop && end "$new" && remove "$new/try"; } ||
    back "the new programs do not work on this Mac. If a window says Not Opened, click Done: macOS blocked them."

  if [ -d "$app" ]; then
    if is_running "$app"; then was_running=yes; fi
    stop || back "the running kexatd could not be stopped."
    mv "$app" "$old" || back "the installed programs could not be moved."
  else
    # Its folder can be deleted while it runs.
    end "$app" || back "the running kexatd could not be stopped."
  fi
  mv "$new" "$app" || back "the new programs could not be put in place."

  if [ -d "$vault" ] && ! { "$app/kexat" start >/dev/null </dev/null && "$app/kexat" list >/dev/null </dev/null; }; then
    back "the new programs could not open your vault. The line above says why."
  fi

  # From here on the new programs are the ones that work.
  trap : HUP INT TERM
  # Twice, because a Ctrl-C ends the mv that runs.
  for _ in 1 2; do [ ! -d "$old" ] || mv "$old" "$new"; done
  [ ! -d "$old" ] || echo "The folder $old could not be moved. The next installation puts the earlier programs in it back." >&2
  remove "$new" || echo "The folder $new could not be removed. It is not needed any more." >&2
  if [ -d "$vault" ]; then
    echo "Kexat $VERSION is installed and running. Your vault opens."
  else
    printf 'Kexat %s is installed. Now make your vault with this command:\n  ~/kexat-app/kexat setup\n' "$VERSION"
  fi
}

main

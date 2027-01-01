#!/bin/sh
# Installs Kexat, a trial version for made-up secrets only, for the current user of a Mac:
#
#   curl -fsSL https://raw.githubusercontent.com/quiet-node/kexat/main/install.sh | sh
#
# It downloads the programs of VERSION from GitHub Releases, compares them with the SHA-256
# published beside them, and puts kexat and kexatd into ~/.local/bin. It asks no question and
# needs no password. Running it again replaces both programs.

set -u

VERSION=v0.0.1
ARCHIVE=kexat-$VERSION-aarch64-apple-darwin.tar.gz
RELEASE=https://github.com/quiet-node/kexat/releases/download/$VERSION
RELEASE_PAGE=https://github.com/quiet-node/kexat/releases/tag/$VERSION

# Prints the reason $1 on stderr and ends the script.
fail() {
  printf 'Kexat installer: %s\n' "$1" >&2
  exit 1
}

# Ends the script unless this is a supported Mac and a normal user with a home folder.
check_mac() {
  [ "$(uname -s)" = Darwin ] || fail "Kexat runs on macOS only."
  # A shell under Rosetta reports x86_64 on Apple silicon.
  [ "$(uname -m)" = arm64 ] || [ "$(sysctl -n hw.optional.arm64 2>/dev/null)" = 1 ] ||
    fail "Kexat needs a Mac with Apple silicon."
  macos=$(sw_vers -productVersion 2>/dev/null)
  [ "${macos%%.*}" -ge 15 ] 2>/dev/null || fail "Kexat needs macOS 15 or later."
  [ "$(id -u)" -ne 0 ] || fail "run this as your own user, without sudo."
  [ -d "${HOME:-}" ] || fail "HOME does not name your home folder."
}

# Downloads the file $1 of the release into the folder $work.
download() {
  curl -fsL --proto '=https' --proto-redir '=https' --connect-timeout 20 --max-time 300 \
    -o "$work/$1" "$RELEASE/$1" || fail "could not download $RELEASE/$1."
}

# Puts both programs into $bin. Each is copied beside its place and then renamed, so a run that
# is cut off leaves no half-written program.
place_programs() {
  mkdir -p "$bin" 2>/dev/null || fail "could not create the folder $bin."
  # cp and mv put a file into a folder of its name, or into one that a link names, and succeed.
  for place in "$bin/kexat" "$bin/kexatd" "$bin/.kexat.new" "$bin/.kexatd.new"; do
    [ ! -d "$place" ] || fail "nothing was installed, because $place is a folder."
  done
  for program in kexat kexatd; do
    cp "$work/$program" "$bin/.$program.new" 2>/dev/null || fail "could not write into $bin."
  done
  for program in kexat kexatd; do
    mv -f "$bin/.$program.new" "$bin/$program" 2>/dev/null || fail "could not replace $bin/$program."
  done
}

# Adds $bin to the PATH of new Terminal windows of zsh, once.
add_to_path() {
  zshrc=${ZDOTDIR:-$HOME}/.zshrc
  # Written as it is: the shell that reads the file fills in the variables.
  line='export PATH="$HOME/.local/bin:$PATH"'
  if grep -qxF "$line" "$zshrc" 2>/dev/null; then return; fi
  # The leading newline keeps the line apart from a last line that has no end.
  { printf '\n%s\n' "$line" >>"$zshrc"; } 2>/dev/null ||
    fail "the programs are in $bin, but $zshrc could not be changed to add that folder to your PATH."
  echo "Added ~/.local/bin to your PATH in $zshrc."
}

# Runs the whole installation. Its only call ends this file: sh starts nothing of a partial script.
main() {
  check_mac
  echo "Kexat $VERSION is a trial version for made-up secrets only. It has no recovery key and no backup,"
  echo "and every program in your account can read what you save. Full list: $RELEASE_PAGE"
  bin=$HOME/.local/bin
  work=$(mktemp -d 2>/dev/null) || fail "could not create a temporary folder."
  trap 'rm -rf "$work"' EXIT
  download "$ARCHIVE"
  download "$ARCHIVE.sha256"
  # The whole file is compared, so it cannot name another file to check.
  (cd "$work" && shasum -a 256 "$ARCHIVE" >sum && cmp -s sum "$ARCHIVE.sha256") 2>/dev/null ||
    fail "nothing was installed, because the download does not match its checksum."
  tar -xzf "$work/$ARCHIVE" -C "$work" kexat kexatd 2>/dev/null ||
    fail "nothing was installed, because the download could not be unpacked."
  place_programs
  # The full path works in every shell. The short name needs the PATH line, in a file that zsh reads.
  kexat='~/.local/bin/kexat'
  case "${SHELL:-}" in */zsh)
    # Settings of zsh that name ZDOTDIR without exporting it hide the folder of .zshrc from this script.
    if [ -n "${ZDOTDIR:-}" ] || ! grep -qs ZDOTDIR /etc/zshenv "$HOME/.zshenv"; then
      add_to_path
      kexat=kexat
    fi
  esac
  echo "Kexat $VERSION is installed. Made-up secrets only."
  echo "Open a new Terminal window and type: $kexat setup"
}

main

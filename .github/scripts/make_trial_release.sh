#!/bin/bash
# Makes the files of a trial release in the folder OUT, which must be empty: the archive of the programs, and the installer that knows the tag and the
# SHA-256 of that archive. Prints the line that downloads the installer of the release, compares its SHA-256 and only then runs it.
#
# Usage: make_trial_release.sh INSTALLER PARENT TAG OUT, PARENT holds the folder kexat-TAG-aarch64-apple-darwin.
set -euo pipefail

installer=$1
parent=$2
tag=$3
out=$4
name=kexat-$tag-aarch64-apple-darwin

for empty in VERSION= SHA256=; do
  [ "$(grep -cx "$empty" "$installer")" -eq 1 ] || { echo "The installer has no line $empty" >&2; exit 1; }
done
tar -czf "$out/$name.tar.gz" -C "$parent" "$name"
archive=$(shasum -a 256 "$out/$name.tar.gz" | cut -d ' ' -f 1)
sed -e "s/^VERSION=\$/VERSION=$tag/" -e "s/^SHA256=\$/SHA256=$archive/" "$installer" >"$out/install.sh"
hash=$(shasum -a 256 "$out/install.sh" | cut -d ' ' -f 1)
address=https://github.com/quiet-node/kexat/releases/download/$tag/install.sh
echo "d=\$(mktemp -d) && curl -fsSL --proto '=https' --proto-redir '=https' -o \"\$d/install.sh\" $address && echo \"$hash  \$d/install.sh\" | shasum -a 256 -c && sh \"\$d/install.sh\""

#!/bin/bash
# Prints the text of a release: the warning, the line that installs it, and what somebody needs to check or build the programs (ADR 0027).
#
# Usage: write_release_notes.sh FOLDER TESTED. FOLDER holds the files of the release, and TESTED holds one file for each Mac that tried them, with its
# version of macOS. The variables TAG, COMMIT, LINE, KEXAT and KEXATD (the SHA-256 of the unsigned programs), SIGNED_KEXAT and SIGNED_KEXATD (the CDHash of
# the signed ones) come from the build.
set -euo pipefail

folder=$1
tested=$2
name=kexat-$TAG-aarch64-apple-darwin
repository=https://github.com/quiet-node/kexat

versions=$(cat "$tested"/*/macos | sort -V | paste -sd, - | sed 's/,/, /g')
[ "$(wc -w <<<"$versions")" -eq 3 ] || { echo "Not three versions of macOS: $versions" >&2; exit 1; }
for value in "$KEXAT" "$KEXATD"; do [[ $value =~ ^[0-9a-f]{64}$ ]] || { echo "Not a SHA-256: $value" >&2; exit 1; }; done
for value in "$SIGNED_KEXAT" "$SIGNED_KEXATD"; do [[ $value =~ ^[0-9a-f]{40}$ ]] || { echo "Not a CDHash: $value" >&2; exit 1; }; done

tar -xzOf "$folder/$name.tar.gz" "$name/README.txt"
cat <<END

This line in Terminal installs or updates Kexat:

    $LINE

Tested on macOS $versions.

## Check and build

| Program | SHA-256 before signing | CDHash after signing |
| --- | --- | --- |
| \`kexat\` | \`$KEXAT\` | \`$SIGNED_KEXAT\` |
| \`kexatd\` | \`$KEXATD\` | \`$SIGNED_KEXATD\` |

\`codesign -dvvv ~/kexat-app/kexatd\` shows the CDHash of an installed program.

Two machines of GitHub built the programs from commit $COMMIT and got the same files. To build them yourself on a Mac with an Apple chip, Xcode and rustup:

    git clone $repository && cd kexat && git checkout $COMMIT
    rustup toolchain install --profile minimal
    export GITHUB_WORKSPACE="\$PWD" RUNNER_TEMP="\$(mktemp -d)" && mkdir "\$RUNNER_TEMP/cargo-home"
    bash .github/scripts/start_cargo.sh cargo fetch --locked
    bash .github/scripts/build_programs.sh "\$RUNNER_TEMP/log"

The last command prints the two hashes. They can differ from those above when the folders or the version of Xcode are not those of the run that built this release. \`.github/workflows/release.yml\` shows how it builds.
\`kexat-$TAG.spdx.json\` lists the components with their versions and licences. \`kexat-$TAG-packages.tar.gz\` holds the outside packages as published.
END

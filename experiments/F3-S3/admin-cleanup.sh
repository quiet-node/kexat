#!/bin/bash
# F3/S3 cleanup. Root, guest only, started by the owner in person.
# Removes the install root and the role account after checking both against the marker file.
set -euo pipefail
# shellcheck source=common.sh
. "$(dirname "$0")/common.sh"
require_guest
require_root

expected="/Library/Application Support/KexatSpike"
[ "$SPIKE_ROOT" = "$expected" ] || die "unexpected install root"
if [ -L "$expected" ] || [ ! -d "$expected" ]; then die "$expected is not a real folder"; fi
[ "$(realpath "$expected")" = "$expected" ] || die "$expected resolves elsewhere"
[ "$(stat -f %Su:%Sg "$expected")" = root:wheel ] || die "$expected is not owned by root:wheel"

read -r name guid number <"$MARKER" || die "cannot read $MARKER"
[ "$name" = "$ACCOUNT" ] || die "the marker names another account"
case $number in 4[5-9][0-9]) ;; *) die "id $number is outside 450 to 499" ;; esac
[ "$(dscl . -read "/Users/$ACCOUNT" UniqueID | awk '{print $2}')" = "$number" ] || die "UniqueID differs from the marker"
[ "$(dscl . -read "/Users/$ACCOUNT" GeneratedUID | awk '{print $2}')" = "$guid" ] || die "GeneratedUID differs from the marker"
[ "$(dscl . -read "/Groups/$ACCOUNT" PrimaryGroupID | awk '{print $2}')" = "$number" ] || die "group id differs from the marker"
if pgrep -U "$number" >/dev/null; then die "a process of $ACCOUNT is running"; fi

rm -R -- "/Library/Application Support/KexatSpike"
dscl . -delete "/Users/$ACCOUNT"
# Some macOS versions remove the group with the user, so its absence here is not an error.
if dscl . -read "/Groups/$ACCOUNT" >/dev/null 2>&1; then dseditgroup -o delete -n . "$ACCOUNT"; fi

failed=0
if [ -e "$expected" ]; then echo "STILL THERE: $expected"; failed=1; fi
if dscl . -read "/Users/$ACCOUNT" >/dev/null 2>&1; then echo "STILL THERE: user $ACCOUNT"; failed=1; fi
if dscl . -read "/Groups/$ACCOUNT" >/dev/null 2>&1; then echo "STILL THERE: group $ACCOUNT"; failed=1; fi
# macOS refuses parts of these folders even to root, so what find could not read is shown and fails the cleanup.
found=$(find /Library /private/var /private/tmp /Users -xdev -uid "$number" 2>&1 || true)
unread=$(grep '^find: ' <<<"$found" || true)
left=$(grep -v '^find: ' <<<"$found" || true)
if [ -n "$unread" ]; then echo "NOT SEARCHED for files of id $number, delete the guest instead of reusing it:"; echo "$unread"; failed=1; fi
if [ -n "$left" ]; then echo "FILES LEFT of id $number:"; echo "$left"; failed=1; fi
[ "$failed" = 0 ] || exit 1
echo "CLEANUP DONE. Local snapshots still hold the throwaway tree; deleting the guest removes them."

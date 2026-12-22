#!/bin/bash
# F3/S3 verify. Root, guest only, started by the owner in person, before and after every probe run.
# Shows that the closed tree exists, has the modes the row names and is unchanged since setup.
set -euo pipefail
# shellcheck source=common.sh
. "$(dirname "$0")/common.sh"
require_guest
require_root
umask 077

rm -f "$STAMP"
[ -s "$MANIFEST" ] || die "no manifest: run admin-setup.sh first"
[ -d "$DATA" ] || { echo "CHANGED: $DATA is missing"; exit 1; }

wrong=$(find "$DATA" \( ! -user "$ACCOUNT" -o -type d ! -perm 0700 -o -type f ! -perm 0600 \))
[ -z "$wrong" ] || { echo "CHANGED: wrong owner or mode:"; echo "$wrong"; exit 1; }

now=$(mktemp /private/var/root/kxspike-f3s3.XXXXXX)
trap 'rm -f "$now"' EXIT
manifest >"$now"
if ! cmp -s "$MANIFEST" "$now"; then
  echo "CHANGED: the closed tree differs from the one setup made (hashes left out):"
  diff "$MANIFEST" "$now" | grep -v ' -$' || true
  exit 1
fi
printf 'INTACT %s\n' "$(uuidgen)" >"$STAMP"
chmod 0644 "$STAMP"
echo "INTACT: $(find "$DATA" -type f | wc -l | tr -d ' ') files, owner $ACCOUNT, 0700 and 0600, unchanged since setup ($(date -u +%FT%TZ))"

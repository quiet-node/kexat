#!/bin/bash
# F3/S3 setup. Root, guest only, started by the owner in person.
# Creates the role account _kxspike, the closed tree data/ and the open control tree.
set -euo pipefail
# shellcheck source=common.sh
. "$(dirname "$0")/common.sh"
require_guest
require_root
umask 077

if [ -e "$SPIKE_ROOT" ] || [ -L "$SPIKE_ROOT" ]; then die "$SPIKE_ROOT already exists"; fi
if dscl . -read "/Users/$ACCOUNT" >/dev/null 2>&1; then die "user $ACCOUNT already exists"; fi
if dscl . -read "/Groups/$ACCOUNT" >/dev/null 2>&1; then die "group $ACCOUNT already exists"; fi

# First number from 450 to 499 that no user and no group holds (PD-99). A failed lookup never counts as free.
new_id=
used=$({ dscl . -list /Users UniqueID && dscl . -list /Groups PrimaryGroupID; } | awk '{ printf "%s ", $NF }') || die "cannot read the numbers in use"
[ -n "$used" ] || die "cannot read the numbers in use: the lookup returned nothing"
for candidate in $(seq 450 499); do
  case " $used" in *" $candidate "*) ;; *) new_id=$candidate; break ;; esac
done
[ -n "$new_id" ] || die "no free id from 450 to 499"

dseditgroup -o create -n . -i "$new_id" -r "Kexat spike F3-S3" "$ACCOUNT"
dscl . -create "/Users/$ACCOUNT"
dscl . -create "/Users/$ACCOUNT" UniqueID "$new_id"
dscl . -create "/Users/$ACCOUNT" PrimaryGroupID "$new_id"
dscl . -create "/Users/$ACCOUNT" RealName "Kexat spike F3-S3"
dscl . -create "/Users/$ACCOUNT" NFSHomeDirectory /var/empty
dscl . -create "/Users/$ACCOUNT" UserShell /usr/bin/false
dscl . -create "/Users/$ACCOUNT" IsHidden 1
dscl . -create "/Users/$ACCOUNT" Password '*'
guid=$(dscl . -read "/Users/$ACCOUNT" GeneratedUID | awk '{print $2}')
[ -n "$guid" ] || die "the new account has no GeneratedUID; delete this guest and start again"

# Closed to every other user until the last change below, so nobody can swap a file in open/ while root works in it.
mkdir -m 0700 "$SPIKE_ROOT"
chown root:wheel "$SPIKE_ROOT"
printf '%s %s %s\n' "$ACCOUNT" "$guid" "$new_id" >"$MARKER"
chmod 0644 "$MARKER"

# Throwaway content: a fixed marker word plus random bytes. Never printed.
canary() {
  printf 'THROWAWAY kxspikef3s3canary '
  od -An -N32 -tx1 /dev/urandom | tr -d ' \n'
  printf '\n'
}
# File names other than CURRENT, g<n>, state, tmp and reserve are stand-ins.
for tree in "$DATA" "$OPEN"; do
  mkdir -p "$tree/g1" "$tree/state" "$tree/tmp"
  for file in CURRENT g1/vault.db g1/vault.db-wal g1/vault.key state/note.txt reserve; do
    canary >"$tree/$file"
  done
  xattr -w invalid.kexat.spike.note throwaway "$tree/g1/vault.key"
  chown -R "$ACCOUNT:$ACCOUNT" "$tree"
done
# Throwaway entries for the controls that use one up: four files and two empty folders per run.
for i in $(seq 1 80); do canary >"$OPEN/victim.$i"; done
for i in $(seq 1 40); do mkdir "$OPEN/victim-folder.$i"; done
chown -R "$ACCOUNT:$ACCOUNT" "$OPEN"
find "$DATA" -type d -exec chmod 0700 {} +
find "$DATA" -type f -exec chmod 0600 {} +
find "$OPEN" -type d -exec chmod 0777 {} +
find "$OPEN" -type f -exec chmod 0666 {} +

# The probe is told every name and file number, so a denial never rests on a name it could not guess.
{
  printf 'dev %s\n' "$(stat -f %d "$DATA")"
  printf 'data %s\n' "$(stat -f %i "$DATA")"
  printf 'key %s\n' "$(stat -f %i "$DATA/g1/vault.key")"
  printf 'openkey %s\n' "$(stat -f %i "$OPEN/g1/vault.key")"
} >"$HINTS"
chmod 0644 "$HINTS"
manifest >"$MANIFEST"
chmod 0600 "$MANIFEST"
chmod 0755 "$SPIKE_ROOT"

ls -lde "/Library/Application Support" "$SPIKE_ROOT" "$DATA" "$OPEN"
echo "SETUP DONE: $ACCOUNT has id $new_id. Next: admin-verify.sh"

#!/bin/bash
# Spike F5/SP-1, administrator step. The owner starts it in person, in the guest:
#   sudo /bin/bash admin-install.sh PATH_OF_THE_BUILT_PROGRAM
# It creates the role account _kxspike, the spike install root and one LaunchDaemon.
set -u
export PATH=/usr/bin:/bin:/usr/sbin:/sbin

ROOT='/Library/Application Support/KexatSpike'
LABEL='invalid.kexat.spike.sqlcipher'
PLIST="/Library/LaunchDaemons/$LABEL.plist"
ACCOUNT='_kxspike'
NAME='kexat-spike-f5-sp-1'
SPIKE='F5/SP-1'
HERE=$(cd "$(dirname "$0")" && pwd -P) || exit 2

die() { echo "STOP: $*" >&2; exit 2; }

[ "$(sysctl -n kern.hv_vmm_present 2>/dev/null)" = 1 ] || die 'this is not a guest'
[ "$(id -u)" -eq 0 ] || die 'this step needs root'
[ "$#" -eq 1 ] || die 'give the path of the built program'
[ -f "$1" ] && [ ! -L "$1" ] || die 'the built program is not a regular file'
[ -f "$HERE/$LABEL.plist" ] || die 'the plist is missing from this folder'

# Nothing may exist already: this script never overwrites.
for path in "$ROOT" "$PLIST"; do
    [ ! -e "$path" ] && [ ! -L "$path" ] || die "exists already: $path"
done
if launchctl print "system/$LABEL" >/dev/null 2>&1; then die "loaded already: $LABEL"; fi
users=$(dscl . -list /Users UniqueID) || die 'cannot list the accounts'
echo "$users" | awk '$1 == "root" { found = 1 } END { exit !found }' || die 'the account list looks wrong'
if echo "$users" | awk -v name="$ACCOUNT" '$1 == name { found = 1 } END { exit !found }'; then
    die "exists already: $ACCOUNT"
fi

uid=450
while echo "$users" | awk -v uid="$uid" '$2 == uid { found = 1 } END { exit !found }'; do
    uid=$((uid + 1))
    [ "$uid" -le 499 ] || die 'no free UID from 450 to 499'
done

# Every spike uses this install root and this account name. The marker names this spike and
# the account made here, and admin-cleanup.sh deletes nothing without it.
mkdir -m 0755 "$ROOT" || die 'cannot create the install root'
dscl . -create "/Users/$ACCOUNT" || die 'cannot create the account'
guid=$(dscl . -read "/Users/$ACCOUNT" GeneratedUID | awk '{ print $2 }')
[ -n "$guid" ] || die 'the account has no GeneratedUID'
echo "$SPIKE $ACCOUNT $uid $guid" > "$ROOT/.accounts" || die 'cannot write the marker'
# Group 20 is the existing group staff, so no group has to be created.
dscl . -create "/Users/$ACCOUNT" UniqueID "$uid" || die 'UniqueID'
dscl . -create "/Users/$ACCOUNT" PrimaryGroupID 20 || die 'PrimaryGroupID'
dscl . -create "/Users/$ACCOUNT" UserShell /usr/bin/false || die 'UserShell'
dscl . -create "/Users/$ACCOUNT" NFSHomeDirectory /var/empty || die 'NFSHomeDirectory'
dscl . -create "/Users/$ACCOUNT" IsHidden 1 || die 'IsHidden'

mkdir -m 0755 "$ROOT/bin" "$ROOT/out" || die 'cannot create the folders'
mkdir -m 0700 "$ROOT/data" "$ROOT/tmp" || die 'cannot create the folders'
chown "$uid" "$ROOT/data" "$ROOT/tmp" "$ROOT/out" || die 'cannot set the owner'
install -o root -g wheel -m 0755 "$1" "$ROOT/bin/$NAME" || die 'cannot install the program'
install -o root -g wheel -m 0644 "$HERE/$LABEL.plist" "$PLIST" || die 'cannot install the plist'
launchctl bootstrap system "$PLIST" || die 'launchd refused the plist'
echo "INSTALLED: $LABEL runs as $ACCOUNT, UID $uid, GeneratedUID $guid"

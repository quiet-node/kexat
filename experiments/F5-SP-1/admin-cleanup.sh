#!/bin/bash
# Spike F5/SP-1, administrator step. The owner starts it in person, in the guest:
#   sudo /bin/bash admin-cleanup.sh
# It removes only what admin-install.sh created. Deleting the guest does the same.
set -u
export PATH=/usr/bin:/bin:/usr/sbin:/sbin

ROOT='/Library/Application Support/KexatSpike'
LABEL='invalid.kexat.spike.sqlcipher'
PLIST="/Library/LaunchDaemons/$LABEL.plist"
ACCOUNT='_kxspike'

die() { echo "STOP: $*" >&2; exit 2; }

[ "$(sysctl -n kern.hv_vmm_present 2>/dev/null)" = 1 ] || die 'this is not a guest'
[ "$(id -u)" -eq 0 ] || die 'this step needs root'
[ "$#" -eq 0 ] || die 'this script takes no argument'
[ ! -L "$ROOT" ] && [ ! -L "$PLIST" ] || die 'a spike path is a symbolic link'

# Prove the account before anything is removed.
if dscl . -read "/Users/$ACCOUNT" >/dev/null 2>&1; then
    uid=$(dscl . -read "/Users/$ACCOUNT" UniqueID | awk '{ print $2 }')
    guid=$(dscl . -read "/Users/$ACCOUNT" GeneratedUID | awk '{ print $2 }')
    [ "$(cat "$ROOT/.accounts" 2>/dev/null)" = "$ACCOUNT $uid $guid" ] ||
        die "$ACCOUNT does not match the marker; delete the guest instead"
fi

if launchctl print "system/$LABEL" >/dev/null 2>&1; then
    launchctl bootout "system/$LABEL" || die 'cannot stop the daemon'
fi
if [ -f "$PLIST" ]; then rm -- "$PLIST" || die 'cannot remove the plist'; fi
if dscl . -read "/Users/$ACCOUNT" >/dev/null 2>&1; then
    dscl . -delete "/Users/$ACCOUNT" || die 'cannot delete the account'
fi
if [ -d "$ROOT" ]; then
    [ "$(cd "$ROOT" && pwd -P)" = '/Library/Application Support/KexatSpike' ] ||
        die 'the install root resolves to another path'
    rm -R -- "$ROOT" || die 'cannot remove the install root'
fi

left=0
if launchctl print "system/$LABEL" >/dev/null 2>&1; then echo "LEFT: $LABEL"; left=1; fi
if dscl . -read "/Users/$ACCOUNT" >/dev/null 2>&1; then echo "LEFT: $ACCOUNT"; left=1; fi
for path in "$ROOT" "$PLIST"; do
    if [ -e "$path" ]; then echo "LEFT: $path"; left=1; fi
done
[ "$left" -eq 0 ] && echo 'CLEAN: no label, account, install root or plist of this spike is left'
exit "$left"

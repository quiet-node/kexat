#!/bin/bash
# QA/S-1, administrator part: accounts, one package, one LaunchDaemon.
# The owner starts it in person, as root, only inside a disposable guest.
# Usage: admin-setup.sh <signed package of another maker, for example the Go installer>
set -u
umask 022
export PATH=/usr/bin:/bin:/usr/sbin:/sbin LC_ALL=C

HERE=$(cd "$(dirname "$0")" && pwd) || exit 2
ROOT="/Library/Application Support/KexatSpike"
LABEL=invalid.kexat.spike.qa-s-1
PLIST="/Library/LaunchDaemons/$LABEL.plist"
STARTS="$ROOT/qa-s-1-log/starts.log"
LOGIN_USER=kxspikeu
ROLES="_kxspike _kxspike-parse _kxspike-courier"
PKG=${1:-}

stop() { echo "INCONCLUSIVE | setup | $1"; exit 2; }
user_exists() { dscl . -read "/Users/$1" UniqueID >/dev/null 2>&1; }

[ "$(sysctl -n kern.hv_vmm_present 2>/dev/null)" = 1 ] || stop "not a guest: refusing to start"
[ "$(id -u)" = 0 ] || stop "needs root: the owner starts it in person in the guest"
[ -f "$PKG" ] || stop "give the path of a signed package as the only argument"
if [ -e "$ROOT" ] || [ -e "$PLIST" ]; then stop "spike files exist: use a restored clean guest"; fi
for name in $ROLES "$LOGIN_USER"; do
  if user_exists "$name"; then stop "account $name exists: use a restored clean guest"; fi
done

install -d -m 755 -o root -g wheel "$ROOT" || stop "cannot create the install root"
LOG="$ROOT/qa-s-1-admin.txt"
say() { echo "$*" | tee -a "$LOG"; }
result() { say "$1 | $2 | $3"; }
say "$(date) $(sw_vers | tr '\n' ' ') $(csrutil status)"

# Prints the first number from 450 to 499 that no user and no group has.
free_id() {
  local used n
  used=$(set -o pipefail; { dscl . -list /Users UniqueID && dscl . -list /Groups PrimaryGroupID; } | awk '{print $NF}') || return 1
  [ -n "$used" ] || return 1
  n=450
  while [ "$n" -le 499 ]; do
    if ! echo "$used" | grep -qx "$n"; then echo "$n"; return 0; fi
    n=$((n + 1))
  done
  return 1
}

# 1. Role accounts.
for name in $ROLES; do
  if ! uid=$(free_id); then
    result INCONCLUSIVE "role account $name" "no free number found in 450 to 499"
    continue
  fi
  say "$(sysadminctl -addUser "$name" -fullName "Kexat spike role" -UID "$uid" -roleAccount \
    -shell /usr/bin/false -home /var/empty 2>&1)"
  if [ "$(id -u "$name" 2>/dev/null)" = "$uid" ]; then
    result PASS "role account $name" "$(id "$name")"
  else
    result FAIL "role account $name" "asked for UID $uid, the account is not there"
  fi
done

# 2. An ordinary account. The person types a throwaway password at the prompt; it is not logged.
echo "Type a throwaway password for the new account $LOGIN_USER."
sysadminctl -addUser "$LOGIN_USER" -fullName "Kexat spike user" -password -
if user_exists "$LOGIN_USER"; then
  result PASS "ordinary account" "$(id "$LOGIN_USER")"
else
  result FAIL "ordinary account" "$LOGIN_USER is not there"
fi

# 3. A package that its own maker signed and identified (the spike receipt identifier is open, PRD OQ-103).
say "$(shasum -a 256 "$PKG")"
if ! signature=$(pkgutil --check-signature "$PKG" 2>&1); then
  result INCONCLUSIVE "package" "not installed, the signature check failed: $signature"
else
  say "$signature"
  before=$(pkgutil --pkgs | sort)
  output=$(installer -pkg "$PKG" -target / 2>&1)
  status=$?
  say "$output"
  new=$(comm -13 <(echo "$before") <(pkgutil --pkgs | sort) | head -1)
  if [ "$status" != 0 ]; then
    result FAIL "package" "installer ended with $status"
  elif [ -z "$new" ]; then
    result INCONCLUSIVE "package" "no new receipt: was it installed already?"
  else
    place=$(pkgutil --pkg-info "$new" | sed -n 's/^location: *//p')
    file=$(pkgutil --only-files --files "$new" | head -1)
    if [ -n "$file" ] && [ -f "/$place/$file" ]; then
      result PASS "package" "receipt $new, file /$place/$file is on disk"
    else
      result FAIL "package" "receipt $new, but file /$place/$file is not on disk"
    fi
  fi
fi

# 4. A LaunchDaemon that runs as the role account.
if install -m 755 -o root -g wheel "$HERE/qa-s-1-daemon.sh" "$ROOT/qa-s-1-daemon.sh" &&
  install -d -m 755 -o _kxspike -g wheel "$ROOT/qa-s-1-log" &&
  install -m 644 -o root -g wheel "$HERE/$LABEL.plist" "$PLIST"; then
  say "$(launchctl bootstrap system "$PLIST" 2>&1)"
  boot=$(sysctl -n kern.bootsessionuuid)
  line=""
  for _ in 1 2 3 4 5 6 7 8 9 10; do
    line=$(grep "^$boot _kxspike " "$STARTS" 2>/dev/null | tail -1)
    [ -z "$line" ] || break
    sleep 1
  done
  if [ -n "$boot" ] && [ -n "$line" ]; then
    result PASS "launch daemon loads" "$line"
  else
    result FAIL "launch daemon loads" "no start line after 10 s; $(launchctl print "system/$LABEL" 2>&1 | grep -E 'state|last exit' | tr '\n' ' ')"
  fi
else
  result INCONCLUSIVE "launch daemon loads" "could not copy the files"
fi
say "Log: $LOG"

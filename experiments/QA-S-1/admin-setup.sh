#!/bin/bash
# QA/S-1, administrator part: accounts, one package, one LaunchDaemon.
# The owner starts it in person, as root, only inside a disposable guest.
# Usage: admin-setup.sh <signed package of another maker, for example the Go installer> <its published SHA-256>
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
SUM=${2:-}
COPY="$ROOT/qa-s-1-package.pkg"

stop() { echo "INCONCLUSIVE | setup | $1"; exit 2; }
user_exists() { dscl . -read "/Users/$1" UniqueID >/dev/null 2>&1; }
# Copies a file of the person's folder for root alone, read with the rights of the person who started sudo, so that a link
# or a swapped file there cannot make root copy what only root may read. The caller widens the mode after its checks.
copy_as_person() { # source, target
  rm -f "$2" &&
    (umask 077 && perl -e 'my ($group, $user, $file) = @ARGV; $) = "$group $group"; $> = $user;
      exit 1 unless $> == $user && (split " ", $))[0] == $group;
      open(my $in, "<:raw", $file) or exit 1; local $/; my $data = <$in>;
      exit 1 unless defined $data; print $data or exit 1; close STDOUT or exit 1' "$SUDO_GID" "$SUDO_UID" "$1" >"$2") &&
    chown root:wheel "$2"
}

[ "$(sysctl -n kern.hv_vmm_present 2>/dev/null)" = 1 ] || stop "not a guest: refusing to start"
[ "$(id -u)" = 0 ] || stop "needs root: the owner starts it in person in the guest"
[[ ${SUDO_UID:-} =~ ^[1-9][0-9]*$ && ${SUDO_GID:-} =~ ^[1-9][0-9]*$ ]] || stop "start it with sudo from the account that holds the package, as step 9 of the report says"
[ -t 0 ] && [ -t 1 ] || stop "a person has to read and type a password: run it in a Terminal window, with no redirection"
[ -f "$PKG" ] || stop "give the path of a signed package as the first argument"
[[ $SUM =~ ^[0-9a-f]{64}$ ]] || stop "give the published SHA-256 of the package as the second argument, 64 lowercase hex digits"
if [ -e "$ROOT" ] || [ -e "$PLIST" ]; then stop "spike files exist: use a restored clean guest"; fi
for name in $ROLES "$LOGIN_USER"; do
  if user_exists "$name"; then stop "account $name exists: use a restored clean guest"; fi
done

install -d -m 755 -o root -g wheel "$ROOT" || stop "cannot create the install root"
# The person's folder is writable without root, so only this root-owned copy is checked and installed.
if ! copy_as_person "$PKG" "$COPY" || [ "$(shasum -a 256 "$COPY" | cut -d ' ' -f 1)" != "$SUM" ]; then
  rm -f "$COPY"
  rmdir "$ROOT"
  stop "the package could not be copied or does not have the given SHA-256: nothing was installed"
fi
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

# 2. An ordinary account. The password is random and only shown here, never logged; the person types it at the prompt.
if ! random=$(openssl rand -hex 6); then
  result INCONCLUSIVE "ordinary account" "not made: no password could be generated"
else
  echo "Password for the new account $LOGIN_USER: throwaway-$random"
  echo "Copy it to paper, then type it at the prompt. Never use a password of your own."
  sysadminctl -addUser "$LOGIN_USER" -fullName "Kexat spike user" -password -
  if user_exists "$LOGIN_USER"; then
    result PASS "ordinary account" "$(id "$LOGIN_USER")"
  else
    result FAIL "ordinary account" "$LOGIN_USER is not there"
  fi
fi

# 3. A package that its own maker signed and identified (the spike receipt identifier is in plan 2.1 "Identity values").
say "$SUM  $PKG, copied to $COPY"
if ! signature=$(pkgutil --check-signature "$COPY" 2>&1); then
  result INCONCLUSIVE "package" "not installed, the signature check failed: $signature"
else
  say "$signature"
  before=$(pkgutil --pkgs | sort)
  output=$(installer -pkg "$COPY" -target / 2>&1)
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
if copy_as_person "$HERE/qa-s-1-daemon.sh" "$ROOT/qa-s-1-daemon.sh" && chmod 755 "$ROOT/qa-s-1-daemon.sh" &&
  install -d -m 755 -o _kxspike -g wheel "$ROOT/qa-s-1-log" &&
  copy_as_person "$HERE/$LABEL.plist" "$PLIST" && chmod 644 "$PLIST"; then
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

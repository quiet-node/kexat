#!/bin/bash
# SA/S-12: installs the spike core and the couriers in the guest, under the spike identity (PD-99).
# The owner starts it in person with sudo, in a disposable guest, after build.sh. It starts nothing:
# admin-run.sh does. Deleting the guest removes all of it (experiments/CLEANUP.md row 5).
# Usage: admin-setup.sh
set -u
umask 022
export PATH=/usr/bin:/bin:/usr/sbin:/sbin LC_ALL=C
HERE=$(cd "$(dirname "$0")" && pwd) || exit 2
BUILT="$HERE/target/built"
ROOT="/Library/Application Support/KexatSpike"
DAEMONS=/Library/LaunchDaemons
CORE=_kxspike
COURIER=_kxspike-courier

NEXT="nothing was changed: correct this and start again"
stop() { echo "INCONCLUSIVE | setup | $1"; echo "NEXT | setup | $NEXT"; exit 2; }
# Names what the script does next.
step() { echo "STEP | setup | $1"; }
user_exists() { dscl . -read "/Users/$1" UniqueID >/dev/null 2>&1; }
# Copies a file of the person's folder for root alone, read with the rights of the person who started
# sudo, so that a link or a swapped file there cannot make root copy what only root may read. The
# caller widens the mode after its checks.
copy_as_person() { # source, target
  rm -f "$2" &&
    (umask 077 && perl -e 'my ($group, $user, $file) = @ARGV; $) = "$group $group"; $> = $user;
      exit 1 unless $> == $user && (split " ", $))[0] == $group;
      open(my $in, "<:raw", $file) or exit 1; local $/; my $data = <$in>;
      exit 1 unless defined $data; print $data or exit 1; close STDOUT or exit 1' "$SUDO_GID" "$SUDO_UID" "$1" >"$2") &&
    chown root:wheel "$2"
}

[ "$(sysctl -n kern.hv_vmm_present 2>/dev/null)" = 1 ] || stop "not a guest: refusing to start; it runs only in the disposable guest"
[ "$(id -u)" = 0 ] || stop "needs root: the owner starts it in person in the guest"
[[ ${SUDO_UID:-} =~ ^[1-9][0-9]*$ && ${SUDO_GID:-} =~ ^[1-9][0-9]*$ ]] || stop "start it with sudo from the account that ran build.sh"
if [ -e "$ROOT" ] || ls "$DAEMONS"/invalid.kexat.spike.* >/dev/null 2>&1; then
  stop "spike files exist: use a restored clean guest"
fi
for name in "$CORE" "$COURIER"; do
  if user_exists "$name"; then stop "account $name exists: use a restored clean guest"; fi
done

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

# 1. The programs. Only the root-owned copies are checked and used.
[[ -f $BUILT/programs.sha256 ]] || stop "no $BUILT/programs.sha256: run build.sh first"
NEXT="delete this guest (experiments/CLEANUP.md row 5), make a new one, run build.sh and start again"
step "copy and check the programs in $ROOT"
install -d -m 755 -o root -g wheel "$ROOT" "$ROOT/builds" "$ROOT/bin" "$ROOT/jobs" "$ROOT/courier" \
  "$ROOT/test" "$ROOT/results" || stop "cannot create the install root"
copy_as_person "$BUILT/programs.sha256" "$ROOT/builds/programs.sha256" ||
  stop "no $BUILT/programs.sha256: run build.sh first"
for program in tcp tcp-hostile spike-core spike-agent test-server; do
  copy_as_person "$BUILT/$program" "$ROOT/builds/$program" || stop "cannot copy $program"
done
sums=$(cd "$ROOT/builds" && shasum -a 256 tcp tcp-hostile spike-core spike-agent test-server) &&
  [ "$sums" = "$(cat "$ROOT/builds/programs.sha256")" ] || stop "a program differs from programs.sha256"
for program in spike-core spike-agent test-server; do
  chmod 755 "$ROOT/builds/$program" && mv "$ROOT/builds/$program" "$ROOT/bin/" || stop "cannot install $program"
done

# 2. The role accounts.
step "add the role accounts $CORE and $COURIER"
accounts=
for role in core courier; do
  if [ "$role" = core ]; then name=$CORE; else name=$COURIER; fi
  uid=$(free_id) || stop "no free number found in 450 to 499"
  sysadminctl -addUser "$name" -fullName "Kexat spike role" -UID "$uid" -roleAccount \
    -shell /usr/bin/false -home /var/empty 2>&1
  [ "$(id -u "$name" 2>/dev/null)" = "$uid" ] || stop "asked for account $name with UID $uid, it is not there"
  guid=$(dscl . -read "/Users/$name" GeneratedUID | awk '{print $2}')
  [[ $guid =~ ^[0-9A-F-]{36}$ ]] || stop "account $name has no GeneratedUID"
  accounts="$accounts$role $name $guid $uid"$'\n'
  if [ "$role" = core ]; then core_uid=$uid; fi
done

# 3. What each account may write.
step "make the folders that each account may write"
install -d -m 755 -o "$CORE" -g wheel "$ROOT/run" &&
  install -d -m 700 -o "$CORE" -g wheel "$ROOT/data" "$ROOT/backup" &&
  install -m 644 -o "$CORE" -g wheel /dev/null "$ROOT/test/core.log" &&
  install -m 644 -o "$COURIER" -g wheel /dev/null "$ROOT/test/courier.log" ||
  stop "cannot create the folders of the accounts"

# 4. The launchd jobs. admin-run.sh copies them to the folder of launchd for each check.
step "prepare the two launchd jobs in $ROOT/builds"
for label in core courier; do
  plist="invalid.kexat.spike.$label.plist"
  copy_as_person "$HERE/launchd/$plist" "$ROOT/builds/$plist" &&
    sed "s/@CORE_UID@/$core_uid/" "$ROOT/builds/$plist" >"$ROOT/builds/partial" &&
    mv "$ROOT/builds/partial" "$ROOT/builds/$plist" &&
    plutil -lint "$ROOT/builds/$plist" || stop "cannot prepare $plist"
done

# 5. The file that names the accounts (ADR 0036, Proposed amendment of 2026-12-22). It comes last, because
# admin-run.sh starts only when it is there, so a setup that was cut off lets no check start.
step "write .accounts"
printf %s "$accounts" >"$ROOT/partial" && mv "$ROOT/partial" "$ROOT/.accounts" || stop "cannot write .accounts"
echo "DONE | setup | installed on $(sw_vers | tr '\n' ' ') $(csrutil status)"
echo "NEXT | setup | start a check: admin-run.sh CHECK"

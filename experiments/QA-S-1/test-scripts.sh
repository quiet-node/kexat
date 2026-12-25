#!/bin/bash
# Checks parts of run.sh and admin-setup.sh with stub programs, as an ordinary user, in a temporary folder.
# It makes no account, asks for no permission and needs no guest: ./test-scripts.sh
# Where it may run: experiments/README.md (PRD PD-98 and PD-152).
# shellcheck disable=SC2016,SC2319 # quoted text is literal; $? is the status of the test just above
set -u
cd "$(dirname "$0")" || exit 2
tmp=$(mktemp -d) || exit 2
trap 'rm -rf "$tmp"' EXIT
failures=0

check() { # description, status of the test
  if [ "$2" = 0 ]; then
    echo "ok: $1"
  else
    echo "FAILED: $1"
    failures=$((failures + 1))
  fi
}

# The opening refusals of both scripts. Each copy ends where the real work of its script would start.
opening() { # script, pattern of the first line that is left out
  cat <<'EOF'
function [ {
  case "$1" in
    -t) [[ " $TERMINALS " == *" $2 "* ]] ;;
    -e) [[ $2 == "$EXISTS" ]] ;;
    *) builtin [ "$@" ;;
  esac
}
id() { if [[ $1 == -u ]]; then echo "$MY_ID"; else echo stub; fi; }
csrutil() { echo "System Integrity Protection status: $SIP."; }
dscl() { [[ $3 == "/Users/$ACCOUNT" ]]; }
sw_vers() { echo stub; }
sysctl() {
  case "$2" in
    kern.hv_vmm_present) echo "$GUEST" ;;
    kern.bootsessionuuid) echo "$SESSION" ;;
    kern.boottime) echo "$BOOTED" ;;
    *) echo stub ;;
  esac
}
install() { exit 3; }
installer() { exit 3; }
launchctl() { exit 3; }
pkgutil() { exit 3; }
sudo() { exit 3; }
sysadminctl() { exit 3; }
EOF
  awk -v end="$2" '$0 ~ end { found = 1; exit } { text = text $0 "\n" } END { if (!found) exit 1; printf "%s", text }' "$1" || return 1
  echo 'echo STARTED; exit 0'
}
if ! opening run.sh '^ask[(]' >"$tmp/open-run.sh" || ! opening admin-setup.sh '^install ' >"$tmp/open-admin-setup.sh"; then
  echo "FAILED: the end of the opening lines was not found, so nothing was run"
  exit 2
fi
touch "$tmp/package"
sum=$(printf '%064d' 0)

open_script() { # script, the one thing that differs from an allowed start (NAME=value), arguments
  local script=$1 differs=$2 my_id=501
  shift 2
  if [ "$script" = admin-setup.sh ]; then my_id=0; fi
  env -u SSH_CONNECTION HOME="$tmp" GUEST=1 MY_ID="$my_id" TERMINALS="0 1" SIP=enabled SESSION=stub BOOTED='{ sec = 1, usec = 0 }' \
    EXISTS=none ACCOUNT=none SUDO_UID=501 SUDO_GID=20 "$differs" /bin/bash "$tmp/open-$script" "$@" </dev/null 2>&1
}
starts() { # description, script, arguments
  local about=$1 script=$2
  shift 2
  open_script "$script" NONE= "$@" | grep -qx STARTED
  check "$script starts $about" $?
}
refuses() { # description, script, what differs, arguments
  local about=$1 script=$2 answer
  shift 2
  answer=$(open_script "$script" "$@")
  echo "$answer" | grep -q '^INCONCLUSIVE | ' && ! echo "$answer" | grep -qx STARTED
  check "$script refuses to start $about" $?
}

starts "in the allowed environment" run.sh control
refuses "outside a virtual machine" run.sh GUEST=0 control
refuses "when it cannot tell whether this is a virtual machine" run.sh GUEST= control
refuses "as root" run.sh MY_ID=0 control
refuses "over SSH" run.sh SSH_CONNECTION=stub control
refuses "when standard input is not a terminal" run.sh TERMINALS=1 control
refuses "without a phase" run.sh NONE=
refuses "with an unknown phase" run.sh NONE= other
refuses "without an output folder" run.sh HOME="$tmp/package" control
refuses "with SIP off" run.sh SIP=disabled control
refuses "with SIP partly on" run.sh SIP="enabled (Custom Configuration)" control
refuses "without a boot session" run.sh SESSION= control
refuses "without a boot time" run.sh BOOTED= control

starts "in the allowed environment" admin-setup.sh "$tmp/package" "$sum"
refuses "outside a virtual machine" admin-setup.sh GUEST=0 "$tmp/package" "$sum"
refuses "when it cannot tell whether this is a virtual machine" admin-setup.sh GUEST= "$tmp/package" "$sum"
refuses "without root" admin-setup.sh MY_ID=501 "$tmp/package" "$sum"
refuses "when it was not started with sudo" admin-setup.sh SUDO_UID= "$tmp/package" "$sum"
refuses "when sudo was started by root" admin-setup.sh SUDO_UID=0 "$tmp/package" "$sum"
refuses "when sudo was started with group 0" admin-setup.sh SUDO_GID=0 "$tmp/package" "$sum"
refuses "when standard input is not a terminal" admin-setup.sh TERMINALS=1 "$tmp/package" "$sum"
refuses "when standard output is not a terminal" admin-setup.sh TERMINALS=0 "$tmp/package" "$sum"
refuses "without a package" admin-setup.sh NONE= "$tmp/no-package" "$sum"
refuses "without a SHA-256" admin-setup.sh NONE= "$tmp/package"
refuses "with a SHA-256 that is too short" admin-setup.sh NONE= "$tmp/package" "${sum%0}"
refuses "when the install root exists" admin-setup.sh EXISTS="/Library/Application Support/KexatSpike" "$tmp/package" "$sum"
refuses "when the LaunchDaemon file exists" admin-setup.sh EXISTS=/Library/LaunchDaemons/invalid.kexat.spike.qa-s-1.plist "$tmp/package" "$sum"
for name in _kxspike _kxspike-parse _kxspike-courier kxspikeu; do
  refuses "when the account $name exists" admin-setup.sh ACCOUNT="$name" "$tmp/package" "$sum"
done

# All phases of run.sh, with stubs for the programs that they call. Each test sets what differs from a good guest.
{
  cat <<'EOF'
set -u
PHASE=$1
HERE=$OUT ME=stub LOGIN_USER=kxspikeu PROTECTED=protected LOG=/dev/null
STARTS="$OUT/starts" BOOT=${SESSION:-B1} BOOT_TIME=${BOOTED:-1}
say() { echo "$*"; }
result() { say "$1 | $2 | $3"; }
halt() { result INCONCLUSIVE "$PHASE" "$1"; exit 2; }
ls() {
  case "$1:${ACCESS:-granted}" in
    protected:granted) echo stub ;;
    protected:denied) echo 'ls: protected: Operation not permitted' >&2; return 1 ;;
    *) echo 'ls: protected: No such file or directory' >&2; return 1 ;;
  esac
}
last() { if [ $# = 0 ]; then cat "$OUT/last"; else grep "^$1 " "$OUT/last"; fi; }
# The clock moves only in sleep: by 1 s, and once by GAP.
date() { cat "$OUT/clock"; }
sleep() {
  local now
  now=$(cat "$OUT/clock")
  if [ "$now" = 60 ]; then echo $((now + ${GAP:-1})); else echo $((now + $1)); fi >"$OUT/clock"
}
ioreg() { :; }
ifconfig() { :; }
xcode-select() { [ "${BROKEN:-}" != tools ]; }
swiftc() {
  [ "${BROKEN:-}" != compiler ] || return 1
  printf '#!/bin/bash\necho "PASS | stub | stub"\nexit %s\n' "${PROBE:-0}" >"$2"
  chmod +x "$2"
}
# Only ad hoc signing under the spike identity is accepted (PD-99).
codesign() { [ "${BROKEN:-}" != signature ] && [ "$*" = "-f -s - -i invalid.kexat.spike.qa-s-1.hw-probe $OUT/hw-probe" ]; }
EOF
  sed -n '/^# Prints yes, no or none/,$p' run.sh
} >"$tmp/phases.sh"

new_image() { # name: the output folder as the snapshot holds it
  OUT="$tmp/$1"
  export OUT
  mkdir "$OUT"
  uuidgen >"$OUT/base-marker"
}
phase() { # phase, typed answer
  echo "${2:-}" | /bin/bash "$tmp/phases.sh" "$1" 2>/dev/null
}
only() { # expected verdicts in their order, output
  [ "$(echo "$2" | sed -n 's/ | .*//p' | xargs)" = "$1" ]
}
plant() { /bin/bash "$tmp/phases.sh" plant "$@"; }
code_of() { awk '/^Planted/ { print $NF }'; }
receipt_of() { grep -Eo 'r[0-9]+-[0-9a-f]{8}' | head -1; }
restore() { rm -f "$OUT/planted-marker"; }
restored() { # code, number of passed jobs in the report
  echo "$2" | /bin/bash "$tmp/phases.sh" restored "$1" 2>/dev/null
}
passes() { grep -q '^PASS | clean-image restore'; }

new_image jobs
first=$(plant | code_of)
restore
answer=$(restored "$first" 0)
echo "$answer" | passes
check "restored accepts the code of the first job" $?
! restored "$first" 1 | passes
check "restored refuses the code of the first job in a second job where nothing was planted" $?
! restored "p1-00000000" 0 | passes && ! restored "" 0 | passes
check "restored refuses a code that plant did not print" $?
! restored "$first" "" | passes
check "restored refuses a code when the person does not say how many jobs have passed" $?
second=$(plant "$(echo "$answer" | receipt_of)" | code_of)
restore
restored "$second" 1 | passes
check "restored accepts the code of a second job that was planted after the first one passed" $?

new_image one-restore
first=$(plant | code_of)
second=$(plant | code_of)
restore
restored "$first" 0 | passes && ! restored "$second" 1 | passes
check "two codes planted before one restore do not pass as two jobs" $?
! plant r1-00000000 | grep -q '^Planted'
check "plant refuses a receipt that restored did not print" $?

new_image no-restore
first=$(plant | code_of)
answer=$(restored "$first" 0)
echo "$answer" | grep -q '^FAIL | clean-image restore' && ! echo "$answer" | grep -q '^PASS'
check "restored passes nothing when the planted marker is still there" $?

for access in denied "unknown: stub"; do
  new_image "access-${access%%:*}"
  first=$(plant | code_of)
  restore
  answer=$(ACCESS="$access" restored "$first" 0)
  echo "$answer" | passes && [ -z "$(echo "$answer" | receipt_of)" ]
  check "restored prints no receipt when Full Disk Access after the restore is ${access%%:*}" $?
done
new_image access-verdicts
first=$(plant | code_of)
restore
only "PASS PASS" "$(ACCESS=granted restored "$first" 0)" && only "PASS FAIL" "$(ACCESS=denied restored "$first" 0)" &&
  only "PASS INCONCLUSIVE" "$(ACCESS=unknown restored "$first" 0)"
check "restored judges the privacy permission by the read of the protected folder" $?
rm "$OUT/base-marker"
only INCONCLUSIVE "$(restored "$first" 0)" && only INCONCLUSIVE "$(plant)"
check "plant and restored stop without a base marker" $?

# The phases control and base.
new_image control
rm "$OUT/base-marker"
only INCONCLUSIVE "$(ACCESS=granted phase control)" && only INCONCLUSIVE "$(ACCESS=unknown phase control)" &&
  only INCONCLUSIVE "$(phase base)" && [ ! -e "$OUT/base-marker" ]
check "base refuses when the control was not denied" $?
only PASS "$(ACCESS=denied phase control)"
check "control passes when the protected folder is denied" $?
only INCONCLUSIVE "$(ACCESS=denied phase base)" && only INCONCLUSIVE "$(ACCESS=unknown phase base)" && [ ! -e "$OUT/base-marker" ]
check "base refuses without Full Disk Access" $?
only "" "$(phase base)" && [ -s "$OUT/base-marker" ]
check "base makes the marker after the grant" $?

# The phases before-reboot, after-reboot and after-login.
new_image reboot
printf 'stub console Mon still logged in\n' >"$OUT/last"
only INCONCLUSIVE "$(phase before-reboot)" && only INCONCLUSIVE "$(SESSION=B2 BOOTED=2 phase after-reboot y)"
check "after-reboot stops when before-reboot has not passed" $?
echo 'B1 _kxspike stub' >"$OUT/starts"
only "" "$(phase before-reboot)" && only INCONCLUSIVE "$(phase after-login y)"
check "after-login stops when after-reboot has not run" $?
only INCONCLUSIVE "$(SESSION=B1 BOOTED=2 phase after-reboot y)" && only INCONCLUSIVE "$(SESSION=B2 BOOTED=1 phase after-reboot y)"
check "after-reboot stops when the boot session or the boot time is unchanged" $?
only "PASS FAIL" "$(SESSION=B2 BOOTED=2 phase after-reboot y)"
check "after-reboot fails the daemon when its only start line is of the old boot session" $?
echo 'B2 root stub' >>"$OUT/starts"
only "PASS FAIL" "$(SESSION=B2 BOOTED=2 phase after-reboot y)"
check "after-reboot fails the daemon when another account wrote the start line" $?
echo 'B2 _kxspike stub' >>"$OUT/starts"
only "FAIL PASS" "$(SESSION=B2 BOOTED=2 phase after-reboot n)" && only "INCONCLUSIVE PASS" "$(SESSION=B2 BOOTED=2 phase after-reboot)"
check "after-reboot passes the reboot only on a typed y" $?
only "PASS PASS" "$(SESSION=B2 BOOTED=2 phase after-reboot y)"
check "after-reboot passes a reboot and a daemon start" $?

only INCONCLUSIVE "$(SESSION=B3 BOOTED=3 phase after-login y)"
check "after-login stops after another reboot" $?
while IFS=';' read -r answer expected what; do
  echo "${what#*:}" | tr , '\n' | sed 's/ / console Mon /' >"$OUT/last"
  only "$expected" "$(SESSION=B2 BOOTED=2 phase after-login "$answer")"
  check "after-login, answer '$answer', gives $expected: ${what%%:*}" $?
done <<'CASES'
y;PASS PASS;both logged in and one session is open:stub still logged in,kxspikeu ended,stub ended
n;FAIL PASS;the login window was not seen:stub still logged in,kxspikeu ended,stub ended
;INCONCLUSIVE PASS;nothing was typed:stub still logged in,kxspikeu ended,stub ended
y;PASS INCONCLUSIVE;two sessions are open:stub still logged in,kxspikeu still logged in,stub ended
y;PASS INCONCLUSIVE;no session is open:stub ended,kxspikeu ended,stub ended
y;PASS INCONCLUSIVE;the first user did not log in again:kxspikeu still logged in,stub ended
y;PASS INCONCLUSIVE;the second user did not log in:stub still logged in,stub ended
CASES

# The phase hardware. The verdicts of the probe itself are not tested here.
new_image hardware
only PASS "$(phase hardware)"
check "hardware shows the lines of the probe" $?
for broken in tools compiler signature; do # the probe of the run before is still there
  only INCONCLUSIVE "$(BROKEN=$broken phase hardware)"
  check "hardware runs no probe without $broken" $?
done
only "PASS INCONCLUSIVE" "$(PROBE=1 phase hardware)"
check "hardware reports a probe that ended with an error" $?

# The phase pair.
new_image pair
while IFS=';' read -r answer gap expected; do
  echo 0 >"$OUT/clock"
  output=$(GAP=$gap phase pair "$answer")
  only "$expected" "$output" && [[ $output == *"window 0 to 180, longest gap $gap s"* ]]
  check "pair, answer '$answer', longest gap $gap s, gives $expected" $?
done <<'CASES'
y;1;PASS
y;5;PASS
y;6;INCONCLUSIVE
n;1;FAIL
;1;INCONCLUSIVE
CASES

# The parts of admin-setup.sh, each from its first line to the line before the next part, with stubs for what needs root.
part() { # name, pattern of the first line, pattern of the line after the part
  {
    cat <<'EOF'
set -u
HERE="$DIR/here" LABEL=stub LOGIN_USER=kxspikeu ROLES="_kxspike _kxspike-parse _kxspike-courier"
ROOT="$DIR/root" PLIST="$DIR/plist" LOG="$DIR/log" PKG="$DIR/package"
COPY="$ROOT/copy" STARTS="$DIR/starts"
stop() { echo "INCONCLUSIVE | setup | $1"; exit 2; }
say() { echo "$*" | tee -a "$LOG"; }
result() { say "$1 | $2 | $3"; }
called() { echo "$*" >>"$DIR/calls"; }
user_exists() { grep -q "^$1 " "$DIR/made"; }
id() { if [ "$1" = -u ]; then awk -v name="$2" '$1 == name { print $2 }' "$DIR/made"; else echo stub; fi; }
dscl() { [ "$3" != "${UNREADABLE:-}" ] && { [ "${BROKEN:-}" = numbers ] || cat "$DIR/${3#/}"; }; }
sysadminctl() {
  called sysadminctl "$2" "${6:-}"
  [ "${BROKEN:-}" = accounts ] || echo "$2 ${6:-}" | tee -a "$DIR/made" >>"$DIR/Users"
}
install() {
  if [ "${BROKEN:-}" = install ]; then return 1; fi
  if [ "$1" = -d ]; then mkdir "${!#}"; else called install "$@"; echo installed >"${!#}"; fi
}
chown() { :; }
pkgutil() {
  case "$1" in
    --check-signature) [ "${BROKEN:-}" != signature ] && [ "$2" = "$COPY" ] ;;
    --pkgs) echo old; if [ -e "$DIR/installed" ]; then echo new; fi ;;
    --pkg-info) echo "location: $DIR" ;;
    --only-files) echo "${CONTENT-file}" ;;
  esac
}
installer() {
  called installer "$2"
  if [ "${BROKEN:-}" != receipt ]; then touch "$DIR/installed"; fi
  [ "${BROKEN:-}" != installer ]
}
sysctl() { [ "${BROKEN:-}" = session ] || echo B1; }
launchctl() { if [ "$1" = bootstrap ]; then echo "${LINE:-}" >"$STARTS"; fi; }
sleep() { :; }
EOF
    awk '/^copy_as_person[(][)] /, /^}/' admin-setup.sh
    awk -v first="$2" -v after="$3" '$0 ~ first { on = 1 } on && $0 ~ after { ended = 1; exit } on { print } END { exit !ended }' admin-setup.sh
  } >"$tmp/$1.sh"
  check "the part $1 of admin-setup.sh is found" $?
}
part package-copy '^install -d ' '^LOG='
part roles '^# Prints the first number' '^# 2[.] '
part account '^# 2[.] ' '^# 3[.] '
part package '^# 3[.] ' '^# 4[.] '
part daemon '^# 4[.] ' '^say "Log: '
run_part() { # part; what differs is in the environment
  DIR=$(mktemp -d "$tmp/part.XXXXXX")
  export DIR
  touch "$DIR/calls" "$DIR/made"
  if [ "$1" != package-copy ]; then mkdir "$DIR/root"; fi
  mkdir "$DIR/here"
  echo "${SPOILED:-package}" >"$DIR/package"
  echo daemon >"$DIR/here/qa-s-1-daemon.sh"
  echo plist >"$DIR/here/stub.plist"
  local closed=${CLOSED:-}
  if [ -n "${LINKED:-}" ]; then mv "$DIR/package" "$DIR/secret" && ln -s "$DIR/secret" "$DIR/package"; closed=secret; fi
  if [ -n "$closed" ]; then chmod 000 "$DIR/$closed"; fi
  echo "stub ${USERS:-501}" | tr ' ' '\n' >"$DIR/Users"
  echo "stub ${GROUPS_USED:-20}" | tr ' ' '\n' >"$DIR/Groups"
  answer=$(SUDO_UID=${AS_UID:-$(id -u)} SUDO_GID=${AS_GID:-$(id -g)} SUM=$(echo package | shasum -a 256 | cut -d ' ' -f 1) /bin/bash "$tmp/$1.sh" 2>/dev/null; echo ENDED)
}

mode() { ls -l "$1" | cut -c 1-10; }
run_part package-copy
[ "$answer" = ENDED ] && [ "$(cat "$DIR/root/copy")" = package ] && [ "$(mode "$DIR/root/copy")" = -rw------- ]
check "admin-setup.sh goes on with a package that has the given SHA-256, in a copy that only root may read" $?
SPOILED=other run_part package-copy
only INCONCLUSIVE "${answer%ENDED}" && [ ! -e "$DIR/root" ]
check "admin-setup.sh stops and leaves nothing when the copy has another SHA-256" $?
BROKEN=install run_part package-copy
only INCONCLUSIVE "${answer%ENDED}"
check "admin-setup.sh stops when the install root cannot be made" $?
CLOSED=package run_part package-copy
only INCONCLUSIVE "${answer%ENDED}" && [ ! -e "$DIR/root" ]
check "admin-setup.sh stops and leaves nothing when the person who started sudo cannot read the package" $?
LINKED=yes run_part package-copy
only INCONCLUSIVE "${answer%ENDED}" && [ ! -e "$DIR/root" ]
check "admin-setup.sh stops and leaves nothing when the package is a link to a file that the person cannot read" $?

numbers() { awk '{ print $3 }' "$DIR/calls" | xargs; }
USERS="501 450 1451" GROUPS_USED="20 452" run_part roles
only "PASS PASS PASS" "${answer%ENDED}" && [ "$(numbers)" = "451 453 454" ]
check "admin-setup.sh gives each role account a number that no user and no group has" $?
USERS=$(seq 450 498 | xargs) run_part roles
only "PASS INCONCLUSIVE INCONCLUSIVE" "${answer%ENDED}" && [ "$(numbers)" = 499 ]
check "admin-setup.sh makes no role account outside 450 to 499" $?
for list in /Users /Groups; do
  UNREADABLE=$list run_part roles
  only "INCONCLUSIVE INCONCLUSIVE INCONCLUSIVE" "${answer%ENDED}" && [ ! -s "$DIR/calls" ]
  check "admin-setup.sh makes no role account when the numbers in $list cannot be read" $?
done
BROKEN=numbers run_part roles
only "INCONCLUSIVE INCONCLUSIVE INCONCLUSIVE" "${answer%ENDED}" && [ ! -s "$DIR/calls" ]
check "admin-setup.sh makes no role account when the lists of numbers are empty" $?
BROKEN=accounts run_part roles
only "FAIL FAIL FAIL" "${answer%ENDED}"
check "admin-setup.sh fails a role account that is not there afterwards" $?

while IFS=';' read -r broken expected called what; do
  BROKEN=$broken run_part package
  only "$expected" "${answer%ENDED}" && [ "$(sed "s#$DIR#DIR#" "$DIR/calls")" = "$called" ]
  check "admin-setup.sh gives $expected for a package: $what" $?
done <<'CASES'
signature;INCONCLUSIVE;;its signature check failed, so it is not installed
installer;FAIL;installer DIR/root/copy;the installer ended with an error
receipt;INCONCLUSIVE;installer DIR/root/copy;no new receipt
none;FAIL;installer DIR/root/copy;its first file is not on disk
CASES
CONTENT=log run_part package
only PASS "${answer%ENDED}"
check "admin-setup.sh gives PASS for a package: a new receipt and its first file on disk" $?
CONTENT=log BROKEN=installer run_part package
only FAIL "${answer%ENDED}"
check "admin-setup.sh gives FAIL for a package: a file is on disk, but the installer ended with an error" $?
CONTENT='' run_part package
only FAIL "${answer%ENDED}"
check "admin-setup.sh gives FAIL for a package: its receipt names no file" $?

while IFS=';' read -r line broken expected what; do
  LINE=$line BROKEN=$broken run_part daemon
  only "$expected" "${answer%ENDED}"
  check "admin-setup.sh gives $expected for the launch daemon: $what" $?
done <<'CASES'
B1 _kxspike stub;;PASS;its start line is there
B0 _kxspike stub;;FAIL;the start line is of another boot session
B1 root stub;;FAIL;another account wrote the start line
 _kxspike stub;session;FAIL;the boot session cannot be read
;;FAIL;no start line
;install;INCONCLUSIVE;its files cannot be copied
CASES
LINE="B1 _kxspike stub" run_part daemon
only PASS "${answer%ENDED}" && [ "$(cat "$DIR/plist")" = plist ] && [ "$(mode "$DIR/plist")" = -rw-r--r-- ] &&
  [ "$(cat "$DIR/root/qa-s-1-daemon.sh")" = daemon ] && [ "$(mode "$DIR/root/qa-s-1-daemon.sh")" = -rwxr-xr-x ]
check "admin-setup.sh installs the daemon files from the person's folder with their modes" $?
for part in package-copy daemon; do
  LINE="B1 _kxspike stub" run_part $part
  ! grep -q "^install .*$DIR/\(package\|here/\)" "$DIR/calls"
  check "the part $part of admin-setup.sh copies no file of the person's folder with the rights of root" $?
done
for closed in here/qa-s-1-daemon.sh here/stub.plist; do
  LINE="B1 _kxspike stub" CLOSED=$closed run_part daemon
  only INCONCLUSIVE "${answer%ENDED}"
  check "admin-setup.sh copies no daemon file that the person who started sudo cannot read: $closed" $?
done

# Rights that this test cannot take, as with a person other than the one who runs it.
for as in "AS_UID=$(($(id -u) + 1))" "AS_GID=$(($(id -g) + 1))"; do
  for part in package-copy daemon; do
    eval "LINE='B1 _kxspike stub' $as run_part $part"
    only INCONCLUSIVE "${answer%ENDED}" && [ ! -s "$DIR/root/copy" ] && [ ! -s "$DIR/plist" ] && [ ! -s "$DIR/root/qa-s-1-daemon.sh" ]
    check "the part $part of admin-setup.sh copies nothing when it cannot take the rights of the person who started sudo (${as%%=*})" $?
  done
done

password_of() { grep -Eo 'throwaway-[0-9a-f]{12}' | head -1; }

run_part account
first=$answer first_log=$DIR/log
run_part account
[ -n "$(echo "$first" | password_of)" ] && [ "$(echo "$first" | password_of)" != "$(echo "$answer" | password_of)" ]
check "admin-setup.sh shows a new random password on each run" $?
only PASS "$(cat "$first_log")" && ! grep -q throwaway- "$first_log"
check "admin-setup.sh keeps the password out of its log" $?
BROKEN=accounts run_part account
only FAIL "$(cat "$DIR/log")"
check "admin-setup.sh fails an ordinary account that is not there afterwards" $?
{ echo 'openssl() { return 1; }'; cat "$tmp/account.sh"; } >"$tmp/no-random.sh"
run_part no-random
[ ! -s "$DIR/calls" ] && only INCONCLUSIVE "$(cat "$DIR/log")"
check "admin-setup.sh makes no account when no password can be generated" $?

# The launch daemon runs the copied daemon script as the role account of the spike identity, and nothing else (PD-99).
diff - invalid.kexat.spike.qa-s-1.plist >/dev/null <<'EOF'
<?xml version="1.0" encoding="UTF-8"?>
<!DOCTYPE plist PUBLIC "-//Apple//DTD PLIST 1.0//EN" "http://www.apple.com/DTDs/PropertyList-1.0.dtd">
<plist version="1.0">
<dict>
	<key>Label</key>
	<string>invalid.kexat.spike.qa-s-1</string>
	<key>UserName</key>
	<string>_kxspike</string>
	<key>ProgramArguments</key>
	<array>
		<string>/bin/bash</string>
		<string>/Library/Application Support/KexatSpike/qa-s-1-daemon.sh</string>
	</array>
	<key>RunAtLoad</key>
	<true/>
</dict>
</plist>
EOF
check "the launch daemon file names only the spike identity, its role account and its install root" $?

# No script of this folder calls sudo: the word stands only in comments and in the one message allowed below.
calls=$(for file in *; do
  if [ "$file" != test-scripts.sh ] && [ "$file" != README.md ]; then grep -w sudo "$file" | sed "s#^#$file:#"; fi
done | grep -v '^[^:]*:[[:space:]]*#' |
  grep -vxF 'admin-setup.sh:[[ ${SUDO_UID:-} =~ ^[1-9][0-9]*$ && ${SUDO_GID:-} =~ ^[1-9][0-9]*$ ]] || stop "start it with sudo from the account that holds the package, as step 9 of the report says"')
[ -z "$calls" ]
check "no script of this folder calls sudo" $?

[ "$failures" = 0 ]

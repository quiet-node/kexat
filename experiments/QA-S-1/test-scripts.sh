#!/bin/bash
# Checks parts of run.sh and admin-setup.sh with stub programs, as an ordinary user, in a temporary folder.
# It makes no account, asks for no permission and needs no guest: ./test-scripts.sh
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
    EXISTS=none ACCOUNT=none "$differs" /bin/bash "$tmp/open-$script" "$@" </dev/null 2>&1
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

# The phases plant and restored of run.sh, with a stub for the read that shows Full Disk Access.
{
  cat <<'EOF'
set -u
PHASE=$1
say() { echo "$*"; }
result() { say "$1 | $2 | $3"; }
halt() { result INCONCLUSIVE "$PHASE" "$1"; exit 2; }
fda_read() { echo "${ACCESS:-granted}"; }
EOF
  grep '^marker_code()' run.sh
  echo 'case "$PHASE" in'
  sed -n '/^  plant)$/,/^    ;;$/p;/^  restored)$/,/^    ;;$/p' run.sh
  echo 'esac'
} >"$tmp/phases.sh"

new_image() { # name: the output folder as the snapshot holds it
  OUT="$tmp/$1"
  export OUT
  mkdir "$OUT"
  uuidgen >"$OUT/base-marker"
}
plant() { /bin/bash "$tmp/phases.sh" plant "$@"; }
code_of() { awk '{ word = $NF } END { print word }'; }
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

# The part of admin-setup.sh that makes the ordinary account.
{
  cat <<'EOF'
set -u
LOGIN_USER=kxspikeu
say() { echo "$*" | tee -a "$LOG"; }
result() { say "$1 | $2 | $3"; }
sysadminctl() { touch "$LOG.account"; }
user_exists() { [ -e "$LOG.account" ]; }
id() { echo "stub"; }
EOF
  sed -n '/^# 2\. /,/^# 3\. /p' admin-setup.sh
} >"$tmp/account.sh"
password_of() { grep -Eo 'throwaway-[0-9a-f]{12}' "$1" | head -1; }

for run in 1 2; do LOG="$tmp/log$run" /bin/bash "$tmp/account.sh" >"$tmp/screen$run"; done
[ -n "$(password_of "$tmp/screen1")" ] && [ "$(password_of "$tmp/screen1")" != "$(password_of "$tmp/screen2")" ]
check "admin-setup.sh shows a new random password on each run" $?
[ -n "$(password_of "$tmp/screen1")" ] && [ -s "$tmp/log1" ] && ! grep -q throwaway- "$tmp/log1"
check "admin-setup.sh keeps the password out of its log" $?
{ echo 'openssl() { return 1; }'; cat "$tmp/account.sh"; } >"$tmp/no-random.sh"
LOG="$tmp/log3" /bin/bash "$tmp/no-random.sh" >"$tmp/screen3"
[ ! -e "$tmp/log3.account" ] && grep -q '^INCONCLUSIVE | ordinary account' "$tmp/log3"
check "admin-setup.sh makes no account when no password can be generated" $?

[ "$failures" = 0 ]

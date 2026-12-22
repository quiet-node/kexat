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

# The phases plant and restored of run.sh, with a stub for the read that shows Full Disk Access.
{
  cat <<'EOF'
set -u
PHASE=$1
say() { echo "$*"; }
result() { say "$1 | $2 | $3"; }
halt() { result INCONCLUSIVE "$PHASE" "$1"; exit 2; }
fda_read() { echo granted; }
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

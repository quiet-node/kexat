#!/bin/bash
# Checks the opening refusals of build.sh, admin-setup.sh and admin-run.sh, and the job files and plans
# that admin-run.sh writes, with stub programs, as an ordinary user, in a temporary folder.
# It installs nothing and needs no guest: ./test-scripts.sh
# shellcheck disable=SC2016,SC2319 # quoted text is literal; $? is the status of the test just above
set -u
cd "$(dirname "$0")" || exit 2
tmp=$(mktemp -d) || exit 2
trap 'rm -rf "${tmp:?}"' EXIT
failures=0

check() { # description, status of the test
  if [ "$2" = 0 ]; then
    echo "ok: $1"
  else
    echo "FAILED: $1"
    failures=$((failures + 1))
  fi
}

# Each copy ends where the real work of its script would start.
opening() { # script, pattern of the first line that is left out, what runs in its place
  cat <<'EOF'
function [ {
  if [[ $1 == -e ]]; then [[ $2 == "$EXISTS" ]]; else builtin [ "$@"; fi
}
id() { echo "$MY_ID"; }
sysctl() { echo "$GUEST"; }
rustc() { echo "$RUST"; }
dscl() { [[ $3 == "/Users/$ACCOUNT" ]]; }
ls() { [[ $PLISTS == yes ]]; }
cargo() { exit 3; }
chown() { exit 3; }
install() { exit 3; }
launchctl() { exit 3; }
sudo() { exit 3; }
sysadminctl() { exit 3; }
EOF
  awk -v end="$2" '$0 ~ end { found = 1; exit } { text = text $0 "\n" } END { if (!found) exit 1; printf "%s", text }' "$1" || return 1
  printf '%s\n' "$3"
}
if ! opening build.sh '^build_in genuine ' 'echo STARTED; exit 0' >"$tmp/build.sh" ||
  ! opening admin-setup.sh '^install ' 'echo STARTED; exit 0' >"$tmp/admin-setup.sh" ||
  ! opening admin-run.sh '^# The run starts here[.]$' 'echo "STARTED $BUILD $JUDGED $SETTING"; exit 0' >"$tmp/admin-run.sh" ||
  ! opening admin-run.sh '^# The run starts here[.]$' 'ROOT=$FILES; $CALL; exit 0' >"$tmp/part.sh"; then
  echo "FAILED: the end of the opening lines was not found, so nothing was run"
  exit 2
fi

root="/Library/Application Support/KexatSpike"
open_script() { # script, the one thing that differs from an allowed start (NAME=value), arguments
  local script=$1 differs=$2 my_id=0 exists=none
  shift 2
  if [ "$script" = build.sh ]; then my_id=501; fi
  if [ "$script" = admin-run.sh ] || [ "$script" = part.sh ]; then exists="$root/.accounts"; fi
  env HOME="$tmp" GUEST=1 MY_ID="$my_id" EXISTS="$exists" RUST="rustc 1.100.1 (stub)" ACCOUNT=none PLISTS=no \
    FILES="$tmp" SUDO_UID=501 SUDO_GID=20 "$differs" /bin/bash "$tmp/$script" "$@" </dev/null 2>&1
}
starts() { # description, script, the whole answer, arguments
  local about=$1 script=$2 answer=$3
  shift 3
  [ "$(open_script "$script" NONE= "$@")" = "$answer" ]
  check "$script starts $about" $?
}
refuses() { # description, script, what differs, arguments
  local about=$1 script=$2 answer
  shift 2
  answer=$(open_script "$script" "$@")
  echo "$answer" | grep -q '^INCONCLUSIVE | ' && ! echo "$answer" | grep -q STARTED
  check "$script refuses to start $about" $?
}

starts "in the allowed environment" build.sh STARTED
refuses "as root" build.sh MY_ID=0
refuses "with another Rust" build.sh "RUST=rustc 1.100.10 (stub)"
refuses "without Rust" build.sh RUST=

starts "in the allowed environment" admin-setup.sh STARTED
refuses "when the spike is installed" admin-setup.sh "EXISTS=$root"
refuses "when a launchd job of the spike exists" admin-setup.sh PLISTS=yes
refuses "when the core's account exists" admin-setup.sh ACCOUNT=_kxspike
refuses "when the courier's account exists" admin-setup.sh ACCOUNT=_kxspike-courier

starts "a check of the genuine courier" admin-run.sh "STARTED tcp killed 8 4 10000" killed
starts "a check of the hostile courier" admin-run.sh "STARTED tcp-hostile deaf 8 4 10000" deaf
starts "the check of a reused process id" admin-run.sh "STARTED tcp reused 8 4 10000" reused
starts "a check that another one judges" admin-run.sh "STARTED tcp squatted 8 4 10000" planted-thousand
starts "with another setting" admin-run.sh "STARTED tcp fair 16 6 5000" fair 16 6 5000
refuses "without a check" admin-run.sh NONE=
refuses "with an unknown check" admin-run.sh NONE= other
refuses "with half a setting" admin-run.sh NONE= fair 16 6
refuses "with a setting that is no number" admin-run.sh NONE= fair 16 6 '5000; id'
refuses "when nothing is installed" admin-run.sh EXISTS=none genuine

for script in build.sh admin-setup.sh admin-run.sh; do
  refuses "outside a virtual machine" "$script" GUEST=0 genuine
  refuses "when it cannot tell whether this is a virtual machine" "$script" GUEST= genuine
  ! grep -v '^ *#' "$script" | grep -qE '(^|[;&|(] *)sudo '
  check "$script does not call sudo" $?
done
for script in admin-setup.sh admin-run.sh; do
  refuses "without root" "$script" MY_ID=501 genuine
  refuses "when it was not started with sudo" "$script" SUDO_UID= genuine
  refuses "when root itself started sudo" "$script" SUDO_UID=0 genuine
done

# The job files, in the format of crates/job-file.
mkdir "$tmp/jobs" || exit 2
open_script part.sh "CALL=send_job one a.test b.test 443 01" genuine
# Each space is shown as =, because two of the lines end with one.
[ "$(tr ' ' = <"$tmp/jobs/one")" = "0010=612e74657374
0011=622e74657374
0012=01bb
0013=01
0014=474554
0015=2f
0016=
0017=582d5370696b652d4b6579
0018=
0019=@VALUE
001b=0000d6d8
001c=00004e20" ]
check "admin-run.sh writes a job with a value" $?
open_script part.sh "CALL=update_job two a.test 18083" genuine
[ "$(cat "$tmp/jobs/two")" = "0011 612e74657374
0012 46a3
0015 2f76657273696f6e
001b 0000d6d8
001c 00004e20" ]
check "admin-run.sh writes a job of the update check" $?

# The plan of the spike agent: start, socket and command of each request.
[ "$(open_script part.sh "CALL=plan 4 5 3 basic 100 20" genuine)" = "100 agent.sock 5 basic
120 agent.sock 6 basic
140 agent.sock 7 basic
160 agent.sock 5 basic" ]
check "admin-run.sh spreads the requests of a plan over its sessions" $?

# The starter of the check of a reused process id. No process has an id below 1, so only a limit ends it.
status_of() { # function and its arguments
  open_script part.sh "CALL=eval $*; echo status=\$?" genuine
}
[ "$(status_of near_id 1 3 600)" = status=1 ]
check "admin-run.sh starts no more processes than the limit" $?
[ "$(status_of near_id 1 100000000 0)" = status=1 ]
check "admin-run.sh starts no more processes after the time limit" $?
[ "$(status_of take_id 1 100000000 600 "$(id -u)" "$(id -g)")" = status=1 ]
check "admin-run.sh starts no more processes once the id has passed" $?
# Another program of this machine can take the id first, so the check tries it again.
taken=no
for ((n = 0; n < 10; n++)); do
  next=$(($(sh -c 'echo $$') + 100))
  answer=$(status_of "take_id $next 2000 20 $(id -u) $(id -g) && ps -o uid= -p $next && kill $next")
  if [ "$(tr -d ' \n' <<<"$answer")" = "$(id -u)status=0" ]; then
    taken=yes
    break
  fi
done
[ "$taken" = yes ]
check "admin-run.sh gives the wanted process id to a new process" $?

# The settings that the ruling on the courier's socket rests on.
python3 - <<'EOF'
import plistlib

with open("launchd/invalid.kexat.spike.courier.plist", "rb") as file:
    # The placeholder stands where a number goes.
    job = plistlib.loads(file.read().replace(b"@CORE_UID@", b"450"))
socket = job["Sockets"]["Job"]
assert job["UserName"] == "_kxspike-courier"
assert job["inetdCompatibility"] == {"Wait": False}
assert socket["SockPathOwner"] == 450
assert socket["SockPathMode"] == 0o600
assert len(socket["SockPathName"]) <= 103
with open("launchd/invalid.kexat.spike.core.plist", "rb") as file:
    assert plistlib.load(file)["UserName"] == "_kxspike"
EOF
check "launchd gives the courier's socket to the core alone" $?

if [ "$failures" -gt 0 ]; then
  echo "$failures checks failed"
  exit 1
fi
echo "All checks passed."

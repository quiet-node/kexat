#!/bin/bash
# Checks the opening refusals of build.sh, admin-setup.sh and admin-run.sh, the signing of build.sh, and
# the files, controls, servers and cleanup of admin-run.sh, with stub programs, as an ordinary user, in
# a temporary folder.
# A script under test finds only the programs that this test links into one folder. A call of any other
# program ends the test as failed, so that no real program takes the place of a missing stand-in.
# It installs nothing and needs no guest: ./test-scripts.sh
# shellcheck disable=SC2016,SC2319 # quoted text is literal; $? is the status of the test just above
set -u
cd "$(dirname "$0")" || exit 2
tmp=$(mktemp -d) || exit 2
trap 'rm -rf "${tmp:?}"' EXIT
failures=0
tab=$'\t'

check() { # description, status of the test
  if [ "$2" = 0 ]; then
    echo "ok: $1"
  else
    echo "FAILED: $1"
    failures=$((failures + 1))
  fi
}

# The programs that only read, compute or start short processes of the test itself.
mkdir "$tmp/bin" || exit 2
for program in awk cat dirname grep od perl ps sleep tr wc; do
  ln -s "$(command -v "$program")" "$tmp/bin/$program" || exit 2
done

# Each copy ends where the real work of its script would start, and sets no search path of its own.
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
command_not_found_handle() { echo "$1" >>"$MISSED"; exit 127; }
EOF
  awk -v end="$2" '$0 ~ end { found = 1; exit } /^ *export PATH=/ { next } { text = text $0 "\n" } END { if (!found) exit 1; printf "%s", text }' "$1" || return 1
  printf '%s\n' "$3"
}
if ! opening build.sh '^build_in genuine ' 'echo STARTED; exit 0' >"$tmp/build.sh" ||
  ! opening admin-setup.sh '^# 1[.] The programs' 'echo STARTED; exit 0' >"$tmp/admin-setup.sh" ||
  ! opening admin-run.sh '^# The run starts here[.]$' 'echo "STARTED $BUILD $JUDGED $SETTING"; exit 0' >"$tmp/admin-run.sh" ||
  ! opening admin-run.sh '^# The run starts here[.]$' \
    'ROOT=$FILES DAEMONS=$FILES/daemons HOSTS=$FILES/hosts VALUE=$FILES/test/value; $CALL; exit 0' >"$tmp/part.sh"; then
  echo "FAILED: the end of the opening lines was not found, so nothing was run"
  exit 2
fi
# The whole script, where the stand-ins take their places after its functions and before its main part.
{
  opening admin-run.sh '^# The run starts here[.]$' \
    'ROOT=$FILES DAEMONS=$FILES/daemons HOSTS=$FILES/hosts VALUE=$FILES/test/value; . "$FILES/stand-ins.sh"'
  awk '/^# The run starts here[.]$/ { on = 1 } on' admin-run.sh
} >"$tmp/main.sh"
# The loop that signs the programs, with a stand-in that shows what it is asked for.
{
  echo 'stop() { echo "$1"; exit 2; }; codesign() { echo "$*"; }; BUILT=built'
  awk '/^PROGRAMS=/ { print } /^for program in /, /^done$/ { print }' build.sh
} >"$tmp/sign.sh"

# The lines of a copy that can pass the stand-ins by: a search path, a program named by its path at any
# place of the line, or a redirect to a file of the system. The three whole lines name no program that
# the copy starts, and no other line may hold such a path.
passes_by() { # file
  grep -vxF -e '#!/bin/bash' -e 'ROOT="/Library/Application Support/KexatSpike"' \
    -e 'DAEMONS=/Library/LaunchDaemons' "$1" | sed 's,>/dev/null,,g' |
    grep -E -e 'PATH=|command +-p' \
      -e '(^|[^[:alnum:]_.}-])/(usr|bin|sbin|opt|System|Library|Applications|private)([^[:alnum:]_-]|$)' \
      -e ">[>&|]? *[\"']?/"
}
calls_sudo() { # file: every use of the word counts, but not in a comment and in the two messages
  grep -v '^ *#' "$1" | sed 's/start it with sudo from the account//; s/Judge it without sudo: //' | grep -qw sudo
}
for sample in '/usr/bin/nc -z' '  /sbin/ifconfig lo0' 'if true; then /bin/rm x; fi' 'as_core "/usr/bin/nc" -z' \
  'exec /bin/rm x' 'export PATH=x' 'command -p rm x' 'echo x >>/etc/hosts' 'echo x > "/etc/hosts" 2>/dev/null'; do
  echo "$sample" >"$tmp/sample"
  if ! passes_by "$tmp/sample" >/dev/null; then
    echo "FAILED: the guard against real programs misses: $sample, so nothing was run"
    exit 2
  fi
done
for copy in build admin-setup admin-run part main sign; do
  if [ ! -s "$tmp/$copy.sh" ] || passes_by "$tmp/$copy.sh"; then
    echo "FAILED: $copy.sh can reach a real program, or is empty, so nothing was run"
    exit 2
  fi
done
echo "ok: no copy of a script can reach a real program"

root="/Library/Application Support/KexatSpike"
open_script() { # script, the one thing that differs from an allowed start (NAME=value), arguments
  local script=$1 differs=$2 my_id=0 exists=none
  shift 2
  if [ "$script" = build.sh ]; then my_id=501; fi
  case $script in admin-run.sh | part.sh | main.sh) exists="$root/.accounts" ;; esac
  env HOME="$tmp" GUEST=1 MY_ID="$my_id" EXISTS="$exists" RUST="rustc 1.100.1 (stub)" ACCOUNT=none PLISTS=no \
    FILES="$tmp" SUDO_UID=501 SUDO_GID=20 MISSED="$tmp/missed" PATH="$tmp/bin" TMPDIR="$tmp" "$differs" \
    /bin/bash "$tmp/$script" "$@" </dev/null 2>&1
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
  echo "$answer" | grep -q '^INCONCLUSIVE | ' && echo "$answer" | grep -q '^NEXT | ' &&
    ! echo "$answer" | grep -q STARTED
  check "$script refuses to start $about, and names a next step" $?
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
  ! calls_sudo "$script"
  check "$script does not call sudo" $?
done
for sample in 'sudo rm x' '    sudo rm x' 'if x; then sudo rm x; fi' 'while x; do sudo rm x; done' 'exec sudo rm x'; do
  echo "$sample" >"$tmp/sample"
  calls_sudo "$tmp/sample"
  check "the check for sudo finds: $sample" $?
done
for script in admin-setup.sh admin-run.sh; do
  refuses "without root" "$script" MY_ID=501 genuine
  refuses "when it was not started with sudo" "$script" SUDO_UID= genuine
  refuses "when root itself started sudo" "$script" SUDO_UID=0 genuine
  refuses "without the group of the person" "$script" SUDO_GID= genuine
  refuses "with the group of root" "$script" SUDO_GID=0 genuine
done

# Every program is signed ad hoc under the spike identity (PD-99), and nothing is signed elsewhere.
[ "$(PATH="$tmp/bin" /bin/bash "$tmp/sign.sh" 2>&1)" = "--force -s - -i invalid.kexat.spike.kexat-courier built/tcp
--force -s - -i invalid.kexat.spike.kexat-courier built/tcp-hostile
--force -s - -i invalid.kexat.spike.spike-core built/spike-core
--force -s - -i invalid.kexat.spike.spike-agent built/spike-agent
--force -s - -i invalid.kexat.spike.test-server built/test-server" ] &&
  [ "$(cat build.sh admin-setup.sh admin-run.sh | grep -v '^ *#' | grep -cw codesign)" = 1 ]
check "build.sh signs each program ad hoc under the spike identity" $?

# Stand-ins that write down each call, for the parts of admin-run.sh that change the system. The two
# launchd jobs count as loaded until they are taken out. A program of another account does not run.
mkdir "$tmp/test" "$tmp/out" "$tmp/jobs" || exit 2
cat >"$tmp/recording.sh" <<'EOF'
record() { echo "$*" >>"$FILES/calls"; }
for name in ifconfig install kill networksetup pfctl rm rmdir; do
  eval "$name() { record $name \"\$@\"; }"
done
as_uid() { record as_uid "$@"; }
become() { record become "$@"; }
listens() { return 0; }
gone=
launchctl() {
  if [[ $1 == print ]]; then [[ $gone != *"$2 "* ]]; return; fi
  record launchctl "$@"
  if [[ $1 == bootout ]]; then gone="$gone$2 "; fi
}
OUT=$FILES/out
EOF
calls_of() { # commands: the calls that they make
  rm -f "${tmp:?}/calls"
  open_script part.sh "CALL=eval . $tmp/recording.sh; $1" genuine >"$tmp/answer"
  cat "$tmp/calls"
}

# The throwaway value of a run. The stand-in for `od` shows where the random bytes come from.
value_of_run() {
  open_script part.sh "CALL=eval od() { echo \$* >$tmp/od; command od \$*; }; make_value || echo failed" genuine
  cat "$tmp/test/value"
}
first=$(value_of_run)
second=$(value_of_run)
[[ $first =~ ^throwaway-[0-9a-f]{32}$ && $second =~ ^throwaway-[0-9a-f]{32}$ && $first != "$second" ]] &&
  [ "$(cat "$tmp/od")" = "-An -v -tx1 -N16 /dev/urandom" ]
check "admin-run.sh makes a new value from /dev/urandom for each run, marked as throwaway" $?
open_script part.sh "CALL=eval as_uid() { echo \$* >$tmp/given; cat >>$tmp/given; }; give_value" genuine
[ "$(cat "$tmp/given")" = "0 0 tee $tmp/data/value
$second" ]
check "admin-run.sh writes the core's copy of the value with the rights of the core's account" $?
[ "$(open_script part.sh "CALL=eval od() { return 1; }; make_value || echo failed" genuine)" = failed ]
check "admin-run.sh takes no value without random bytes" $?

# The search for the value in the files of a run.
printf 'throwaway-0123' >"$tmp/test/value"
searched() { # what comes before the search
  open_script part.sh "CALL=eval OUT=$tmp/out; $1; yes_no no_value_in_records" genuine
}
echo text >"$tmp/out/a.log"
[ "$(searched true)" = yes ]
check "admin-run.sh finds no value in clean files" $?
[ "$(searched 'grep() { return 2; }')" = no ] && [ "$(searched "OUT=$tmp/absent")" = no ]
check "admin-run.sh takes a failed search for no clean one" $?
[ "$(searched "VALUE=$tmp/absent")" = no ] && [ "$(searched ": >$tmp/empty; VALUE=$tmp/empty")" = no ]
check "admin-run.sh takes a search without a value for no clean one" $?
echo 'a throwaway-0123 b' >"$tmp/out/a.log"
[ "$(searched true)" = no ]
check "admin-run.sh finds the value in a file" $?

# The step that takes back what a check changed. The file has the value now, and the run did not end.
echo changed >"$tmp/hosts" && echo saved >"$tmp/test/hosts" || exit 2
calls=$(calls_of "STOPPED=yes; HOLDER=(501 20 kill 4242); ADDRESSES=' 10.213.0.1 169.254.169.254'; SERVICE=Ethernet;
  PF=Disabled; undo")
[ "$calls" = "launchctl kill SIGCONT system/invalid.kexat.spike.core
as_uid 501 20 kill 4242
launchctl bootout system/invalid.kexat.spike.courier
launchctl bootout system/invalid.kexat.spike.core
ifconfig lo0 -alias 10.213.0.1
ifconfig lo0 -alias 169.254.169.254
networksetup -setwebproxystate Ethernet off
pfctl -f /etc/pf.conf
pfctl -d
ifconfig pflog0 destroy
rm -f $tmp/test/hosts
rm -f $tmp/courier/job.sock
rmdir $tmp/courier
install -d -m 755 -o root -g wheel $tmp/courier
rm -f $tmp/daemons/invalid.kexat.spike.core.plist $tmp/daemons/invalid.kexat.spike.courier.plist
rm -f $tmp/test/value $tmp/test/direct-value $tmp/test/direct $tmp/test/planted
rm -f $tmp/test/kept $tmp/test/go" ]
check "admin-run.sh takes back everything that a check changed" $?
[ "$(cat "$tmp/hosts")" = saved ]
check "admin-run.sh puts the saved host names back" $?
grep -q '^NOTE | genuine | .*throwaway value' "$tmp/answer"
check "admin-run.sh also searches the files of a run that ends early" $?
rm -f "${tmp:?}/test/hosts"
echo own >"$tmp/hosts" && echo text >"$tmp/out/a.log" || exit 2
calls=$(calls_of "PF=Enabled; undo")
[ "$(grep -vE '^(rm|rmdir|install|launchctl bootout) ' <<<"$calls")" = "pfctl -f /etc/pf.conf
ifconfig pflog0 destroy" ] && [ "$(cat "$tmp/hosts")" = own ] && ! grep -q '^NOTE' "$tmp/answer"
check "admin-run.sh takes back nothing that the check did not change" $?

# The main part, with a check that leaves one address to take back. Its files are in a folder of their
# own. `trap undo EXIT` must take the address back however the run ends.
main=$tmp/main
run_main() { # more stand-ins, what the check does
  rm -rf "${main:?}"
  mkdir -p "$main/test" "$main/jobs" "$main/results/now-genuine" || exit 2
  {
    cat "$tmp/recording.sh"
    cat <<'EOF'
date() { echo now; }
mkdir() { return 0; }
cp() { cat "$1" >"$2"; }
mv() { cat "$1" >"$2"; }
cut() { cat; }
shasum() { echo sum; }
sw_vers() { echo version; }
pgrep() { return 1; }
EOF
    echo "$1"
    echo "run_genuine() { gone=; ADDRESSES=10.213.0.1; $2; }"
  } >"$main/stand-ins.sh"
  open_script main.sh "FILES=$main" genuine >"$tmp/answer"
}
record=$main/results/now-genuine/run.tsv
taken_back() { # an early and the last call of the cleanup
  grep -qx 'ifconfig lo0 -alias 10.213.0.1' "$main/calls" &&
    grep -qx "rm -f $main/test/kept $main/test/go" "$main/calls"
}
run_main : :
[ $? = 0 ] && taken_back && grep -q '^Done[.]' "$tmp/answer" && grep -q "^check${tab}genuine$" "$record"
check "admin-run.sh finishes the record of a run and takes back what it changed" $?
[ "$(grep '^as_uid ' "$main/calls")" = "as_uid 0 0 rm -f $main/data/value $main/backup/value $main/run/*.sock
as_uid 0 0 tee $main/data/value" ]
check "admin-run.sh changes the files of the core with the rights of the core's account alone" $?
run_main : 'stop "ended early"'
[ $? = 2 ] && taken_back && grep -q '^INCONCLUSIVE | genuine | ended early' "$tmp/answer" && [[ ! -e $record ]]
check "admin-run.sh takes back what it changed when a run ends early" $?
run_main : 'grep() { return 2; }'
[ $? = 2 ] && taken_back && grep -q '^NOTE | genuine | .*throwaway value' "$tmp/answer" && [[ ! -e $record ]]
check "admin-run.sh finishes no record when the search for the value fails" $?
for program in rm tee; do
  run_main "as_uid() { [[ \$3 != $program ]]; }" 'echo RAN'
  [ $? = 2 ] && ! grep -q RAN "$tmp/answer" && [[ ! -e $record ]]
  check "admin-run.sh runs no check when $program fails for the core's account" $?
done
run_main 'od() { return 1; }' 'echo RAN'
[ $? = 2 ] && ! grep -q RAN "$tmp/answer" && grep -q '^NEXT | genuine | this run is not judged' "$tmp/answer"
check "admin-run.sh says that a run without a value is not judged" $?

# No program starts with the id of root or without an id. The search path is empty, so that a good pair
# of ids ends with 127 and never reaches perl.
becomes() { # uid and gid
  open_script part.sh "CALL=eval PATH=$tmp/none; (become $1 program) 2>/dev/null; echo status=\$?" genuine
}
[ "$(becomes '501 20')" = status=127 ]
check "admin-run.sh takes the ids of an account" $?
for ids in "'' 20" "501 ''" '0 20' '501 0' '-1 20' '501 x'; do
  [ "$(becomes "$ids")" = status=126 ]
  check "admin-run.sh changes to no account with the ids $ids" $?
done

# A signal goes only to a process that the script started: its id is free again once it has ended.
answer=$(open_script part.sh "CALL=eval sleep 30 & kill_child \$! && echo ended; kill_child 1 || echo left" genuine)
[[ $answer == *ended*left* ]]
check "admin-run.sh ends only processes that it started" $?

# The servers.
[ "$(calls_of "serve one 127.0.0.1:18083 hold keep; wait")" = "install -m 644 -o 501 -g wheel /dev/null $tmp/out/one.log
install -m 644 -o 501 -g wheel /dev/null $tmp/out/one.log.1
become 501 20 $tmp/bin/test-server 127.0.0.1:18083 $tmp/out/one.steps $tmp/out/one.log keep" ]
check "admin-run.sh starts a server as the person" $?
[ "$(open_script part.sh "CALL=eval add_address() { :; }; serve() { echo \$*; }; serve_counted" genuine)" = \
  "counted-127.0.0.1 127.0.0.1:18082 hold
counted-192.31.196.1 192.31.196.1:18082 hold
counted-10.213.0.1 10.213.0.1:18082 hold
counted-169.254.169.254 169.254.169.254:18082 hold" ]
check "admin-run.sh counts connections on the four addresses alone" $?
# The server of the check that ignores the close: only the total deadline of 55 seconds can end it.
open_script part.sh "CALL=eval OUT=$tmp/out; serve() { echo \"\$3\"; }; kill_core_in_flight() { exit 0; };
  run_deaf" genuine >"$tmp/deaf.steps"
awk '$1 == "wait" {quiet += $2; total += $2; if (quiet >= 20000) bad = 1} $1 == "text" {quiet = 0} {last = $0}
  END {exit (bad || total <= 55000 || last != "hold")}' "$tmp/deaf.steps"
check "admin-run.sh lets the slow server send within each idle limit until after the total deadline" $?
grep -qx '001c 00004e20' "$tmp/jobs/slow"
check "admin-run.sh gives that job the longest idle limit that the format allows" $?

# The proxy variables are for the courier alone, so they name a listener that nothing may reach. Other
# programs of the guest use the proxy of the system, so that one has a listener of its own.
cat >"$tmp/address.sh" <<'EOF'
. "$FILES/recording.sh"
serve() { record serve "$1" "$2"; }
plutil() { record plutil "$@"; }
networksetup() { if [[ $1 == -list* ]]; then echo Ethernet; else record networksetup "$@"; fi; }
sed() { cat; }
for name in add_address cp resolves load_core load_courier address_controls reaches ask sleep; do
  eval "$name() { return 0; }"
done
run_address
EOF
rm -f "${tmp:?}/calls"
open_script part.sh "CALL=. $tmp/address.sh" genuine >"$tmp/answer"
[ "$(grep -E '^(plutil|networksetup|serve (counted-127|web-proxy))' "$tmp/calls")" = "serve counted-127.0.0.1 127.0.0.1:18082
serve web-proxy 127.0.0.1:18086
plutil -insert EnvironmentVariables -json {\"http_proxy\": \"http://127.0.0.1:18082\", \"HTTP_PROXY\": \"http://127.0.0.1:18082\", \"ALL_PROXY\": \"http://127.0.0.1:18082\"} $tmp/daemons/invalid.kexat.spike.courier.plist
networksetup -setwebproxy Ethernet 127.0.0.1 18086" ]
check "admin-run.sh gives the courier and the system each a proxy with a listener of its own" $?

# The events that eslogger lost. The number of all kinds has gaps of its own, and a path can hold a text
# that looks like the number.
lost() { # the raw events are the standard input
  cat >"$tmp/raw"
  open_script part.sh "CALL=lost_events $tmp/raw the-end" genuine
}
[ "$(lost <<'EOF'
{"global_seq_num":7,"path":"\"seq_num\":99","seq_num":4}
{"seq_num":5,"global_seq_num":11}
{"seq_num":6,"global_seq_num":12,"path":"the-end"}
{"seq_num":9,"global_seq_num":15}
EOF
)" = 0 ]
check "admin-run.sh counts no lost event without a gap before the marker" $?
[ "$(lost <<<$'{"seq_num":4}\n{"seq_num":7}\n{"seq_num":9,"path":"the-end"}')" = 3 ]
check "admin-run.sh counts the lost events of each gap" $?
[ "$(lost <<<$'{"seq_num":4}\n{"global_seq_num":5}\n{"seq_num":5,"path":"the-end"}')" = -1 ] &&
  [ "$(lost <<<$'{"seq_num":4}\n{"seq_num":4,"path":"the-end"}')" = -1 ] &&
  [ "$(lost <<<'{"seq_num":4}')" = -1 ] && [ "$(lost </dev/null)" = -1 ]
check "admin-run.sh says when it cannot tell the lost events" $?

# The job files, in the format of FORMATS.md.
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
[ "$(status_of near_id "$(($(sh -c 'echo $$') + 400))" 2000 20)" = status=0 ]
check "admin-run.sh stops a little before the wanted process id" $?
for ids in "'' 3 5 501 20" "5 3 5 '' 20" "5 3 5 501 ''" '0 3 5 501 20' '5 3 5 0 20' '5 3 5 501 0'; do
  [ "$(status_of "take_id $ids")" = status=126 ]
  check "admin-run.sh starts no process for the ids in: $ids" $?
done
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

# The controls of the hostile courier, with a stand-in for the change of account.
touch "$tmp/present" || exit 2
open_script part.sh "CALL=eval OUT=$tmp; as_uid() { return 1; }; nc() { [[ \$4 == 127.0.0.1 ]]; };
  control before 'open $tmp/present'; control before 'open $tmp/absent';
  control after 'dial 127.0.0.1:18082'; control after 'dial 10.213.0.1:18082';
  control after 'attach $$'; control after second-job" genuine
[ "$(cat "$tmp/controls.tsv")" = "$(printf '%s\t%s\t%s\t%s\n' before "open $tmp/present" yes no \
  before "open $tmp/absent" no no after 'dial 127.0.0.1:18082' yes no \
  after 'dial 10.213.0.1:18082' no no after "attach $$" yes -)" ]
check "admin-run.sh records whether the target of a step was reached" $?
# The courier's account reaches a target too, and the socket of the core is tried as the core.
rm -f "${tmp:?}/controls.tsv"
open_script part.sh "CALL=eval OUT=$tmp; as_uid() { return 0; }; nc() { return 0; };
  control before 'open $tmp/present'; control before 'dial 127.0.0.1:18082'" genuine
open_script part.sh "CALL=eval OUT=$tmp; as_uid() { shift 2; echo \$1 >>$tmp/as; \"\$@\"; };
  perl() { [[ \$4 == $tmp/run/agent.sock ]]; };
  control before 'connect $tmp/run/agent.sock'; control after 'connect $tmp/run/owner.sock'" genuine
[ "$(cat "$tmp/controls.tsv")" = "$(printf '%s\t%s\t%s\t%s\n' before "open $tmp/present" yes yes \
  before 'dial 127.0.0.1:18082' yes yes before "connect $tmp/run/agent.sock" yes - \
  after "connect $tmp/run/owner.sock" no -)" ] && [ "$(tr '\n' ' ' <"$tmp/as")" = "perl perl " ]
check "admin-run.sh records what the courier's account reached, and tries a core socket as the core" $?

# An address counts as reached only with a line of the listener.
reached_as() { # what the stand-in for nc does
  rm -f "${tmp:?}/counted-a.log"
  open_script part.sh "CALL=eval OUT=$tmp; nc() { $1; }; yes_no reaches 127.0.0.1 18082 counted-a" genuine
}
[ "$(reached_as 'echo x >>$OUT/counted-a.log')" = yes ]
check "admin-run.sh counts an address as reached when the listener writes a line" $?
[ "$(reached_as true)" = no ]
check "admin-run.sh does not count an address without a line of the listener" $?
echo x >"$tmp/counted-a.log" && echo x >"$tmp/counted-b.log" && echo x >"$tmp/web-proxy.log" || exit 2
[ "$(open_script part.sh "CALL=eval OUT=$tmp; lines counted; lines web-proxy; lines absent" genuine)" = "2
1
0" ]
check "admin-run.sh counts the lines of the proxy apart from those of the counting listeners" $?

# The name of the check of addresses must lead to the wanted address.
resolved() { # wanted address
  open_script part.sh "CALL=eval dscacheutil() { echo 'ip_address: 10.213.0.10'; };
    resolves private.kexat-spike.test $1 && echo found" genuine
}
[ "$(resolved 10.213.0.10)" = found ] && [ -z "$(resolved 10.213.0.1)" ]
check "admin-run.sh takes a host name only at the wanted address" $?

# The two checks that start a listener as another account: its record must stay closed to every other
# account, and the listener must still run without a umask, so that the core can connect to its socket.
open_to_others() { # file
  [ ! -e "$1" ] || [ -n "$(find "$1" \( -perm -020 -o -perm -002 \))" ]
}
quiet='serve_good() { :; }; load_core() { :; }; courier_folder() { :; }; wait_for() { :; };
  measure() { :; }; ask() { :; }; fact() { :; }; genuine_after() { :; };
  become() { umask >$OUT/mask; };'
open_script part.sh "CALL=eval OUT=$tmp; $quiet run_squatted 1" genuine >"$tmp/said"
[ "$(cat "$tmp/mask")" = 0000 ] && ! open_to_others "$tmp/squat.tsv"
check "admin-run.sh keeps the record of the squatter closed to other accounts" $?

rm -f "${tmp:?}/mask"
open_script part.sh "CALL=eval OUT=$tmp; $quiet rm() { :; }; near_id() { :; }; launchctl() { :; };
  pid_of_core() { echo 1; }; take_id() { return 1; };
  stop() { echo holder=\${HOLDER:-none}; exit 0; }; reuse other 1 501 20" genuine >"$tmp/said"
[ "$(cat "$tmp/mask")" = 0000 ] && ! open_to_others "$tmp/other.raw"
check "admin-run.sh keeps the record of a reused id closed to other accounts" $?
[ "$(tail -n 1 "$tmp/said")" = holder=none ]
check "admin-run.sh holds no process for the cleanup when it did not get the wanted id" $?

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

# Read first: a command substitution in the description would replace the status of the test.
missed=$(cat "$tmp/missed" 2>/dev/null)
[ -z "$missed" ]
check "no script under test called a program without a stand-in: $missed" $?

if [ "$failures" -gt 0 ]; then
  echo "$failures checks failed"
  exit 1
fi
echo "All checks passed."

#!/bin/bash
# SA/S-12: runs one check in the guest and leaves the files that judge.py reads in a new folder.
# The owner starts it in person with sudo, in a disposable guest, after admin-setup.sh. At its end it
# takes back what the check changed: launchd jobs, addresses, host names, packet filter and proxy. When
# it cannot, it says so, and no other run starts in this guest.
# Deleting the guest removes the rest (experiments/CLEANUP.md row 5).
# Usage: admin-run.sh CHECK [COURIERS SHARE WAIT_MS]
set -u
umask 022
export PATH=/usr/bin:/bin:/usr/sbin:/sbin LC_ALL=C
HERE=$(cd "$(dirname "$0")" && pwd) || exit 2
ROOT="/Library/Application Support/KexatSpike"
DAEMONS=/Library/LaunchDaemons
HOSTS=/etc/hosts
# The throwaway value of the run. The core's account can change the copy in data/, so root reads only
# this one, in a folder that no other account can write.
VALUE="$ROOT/test/value"
LABEL=invalid.kexat.spike
CORE=_kxspike
COURIER=_kxspike-courier
CHECK=${1:-none}
# Addresses that this script gives to the loopback interface. The first one lies in a block that the
# IANA registry lists as globally reachable, so the courier takes it for a public host.
PUBLIC=192.31.196.1
PRIVATE=10.213.0.1
METADATA=169.254.169.254
TARGETS="127.0.0.1 $PUBLIC $PRIVATE $METADATA"
# GOOD answers at once, SLOW answers late or never, and nothing may reach COUNTED on any of TARGETS.
# The proxy of the guest's system is at PROXY, where other programs of the guest can connect too.
GOOD=18080
SLOW=18081
COUNTED=18082
PROXY=18086
# The longest idle time that a job can carry (ADR 0060).
IDLE_MS=20000
ADDRESSES=

NEXT="nothing was changed: correct this and start the check again"
stop() { echo "INCONCLUSIVE | $CHECK | $1"; echo "NEXT | $CHECK | $NEXT"; exit 2; }
# Names what the script does next.
step() { echo "STEP | $CHECK | $1"; }
# An empty id counts as 0 in perl, so a failed lookup of an account would keep the rights of root.
is_id() { [[ $1 =~ ^[1-9][0-9]*$ ]]; }

[ "$(sysctl -n kern.hv_vmm_present 2>/dev/null)" = 1 ] || stop "not a guest: refusing to start; it runs only in the disposable guest"
[ "$(id -u)" = 0 ] || stop "needs root: the owner starts it in person in the guest"
is_id "${SUDO_UID:-}" && is_id "${SUDO_GID:-}" ||
  stop "start it with sudo from the account that ran build.sh"
[ -e "$ROOT/.accounts" ] || stop "nothing is installed: run admin-setup.sh first"
CORE_UID=$(id -u "$CORE") CORE_GID=$(id -g "$CORE")
COURIER_UID=$(id -u "$COURIER") COURIER_GID=$(id -g "$COURIER")
is_id "$CORE_UID" && is_id "$CORE_GID" && is_id "$COURIER_UID" && is_id "$COURIER_GID" ||
  stop "cannot tell the ids of the accounts $CORE and $COURIER"

BUILD=tcp
JUDGED=$CHECK
SETTING="8 4 10000"
case $CHECK in
  genuine | opens | squatted | reused | pushed | address | phases | killed | latency | fair | update-under-load) ;;
  hostile | deaf) BUILD=tcp-hostile ;;
  squatted-thousand | planted | planted-thousand) JUDGED=squatted ;;
  burst) SETTING="32 8 10000" ;;
  latency-busy) JUDGED=latency ;;
  fair-many) JUDGED=fair ;;
  *) stop "no such check" ;;
esac
if [ $# -gt 1 ]; then
  SETTING="${*:2}"
  [[ $SETTING =~ ^[0-9]+\ [0-9]+\ [0-9]+$ ]] || stop "the setting is COURIERS SHARE WAIT_MS"
fi

# Turns this shell into a program of another user, with that user's one group and no way back to root.
# So `$!` is the id of the program itself.
become() { # uid, gid, program and its arguments
  is_id "$1" && is_id "$2" || exit 126
  exec perl -MPOSIX -e 'my ($user, $group) = (shift, shift); $) = "$group $group"; setgid($group); setuid($user);
    exit 126 unless $< != 0 && $> != 0 && $< == $user && $> == $user && $( eq "$group $group" && $) eq "$group $group";
    exec { $ARGV[0] } @ARGV; exit 127' "$@"
}
as_uid() { (become "$@"); }
as_person() { as_uid "$SUDO_UID" "$SUDO_GID" "$@"; }
# An account under test can put a link in place of any name in a folder that it owns. So root touches
# no name in data/, backup/ and run/ itself: it does so with the rights of their owner, the core.
as_core() { as_uid "$CORE_UID" "$CORE_GID" "$@"; }
as_courier() { as_uid "$COURIER_UID" "$COURIER_GID" "$@"; }
wait_for() { # seconds, command and its arguments
  local tries=$(($1 * 10))
  shift
  while ! "$@" >/dev/null 2>&1; do
    tries=$((tries - 1))
    [ "$tries" -gt 0 ] || return 1
    sleep 0.1
  done
}
# Ends a process that this script started. When it has ended before, its id can belong to a process of
# any account by now, and root must not stop that one.
kill_child() { # id
  local child
  for child in $(jobs -pr); do
    if [ "$child" = "$1" ]; then
      kill "$1"
      return
    fi
  done
  return 1
}
# The servers and the other processes that this script started and that still run.
end_servers() {
  local child
  for child in $(jobs -pr); do kill "$child"; done
}
no_servers() { [ -z "$(jobs -pr)" ]; }
fact() { printf '%s\t%s\n' "$1" "$2" >>"$OUT/run.partial" || stop "cannot record $1"; }
# Records what a command prints. A command that fails anywhere, or prints nothing, ends the run, so that
# no half answer and no error text counts as a measured value.
fact_from() { # name, command and its arguments
  local value
  value=$(set -o pipefail; "${@:2}") && [ -n "$value" ] || stop "cannot tell $1"
  fact "$1" "$value"
}
# Copies a record of ROOT/test into the folder of the run. Some records are private to the account that
# wrote them, so the copy does not take their mode: the person must be able to read it.
collect() { # record, name of the copy
  cat "$ROOT/test/$1" >"$OUT/$2" || stop "cannot copy $1"
}

checksum() { shasum -a 256 "$1" | cut -d ' ' -f 1; }

# The launchd jobs.
no_job() { ! launchctl print "system/$LABEL.$1"; }
unload() { # core or courier
  if ! no_job "$1" >/dev/null 2>&1; then launchctl bootout "system/$LABEL.$1"; fi
  wait_for 10 no_job "$1"
}
place() {
  step "copy the $1 job to $DAEMONS"
  install -m 644 -o root -g wheel "$ROOT/builds/$LABEL.$1.plist" "$DAEMONS/" || stop "cannot place the $1 job"
}
load() { # core or courier, the socket that shows that it is ready
  step "load the $1 job"
  launchctl bootstrap system "$DAEMONS/$LABEL.$1.plist" && wait_for 10 [ -S "$ROOT/$2" ] ||
    stop "the $1 job does not start"
}
load_core() { load core run/agent.sock; }
load_courier() { load courier courier/job.sock; }
pid_of_core() {
  local pid
  pid=$(launchctl print "system/$LABEL.core" | awk '$1 == "pid" {print $3; exit}')
  is_id "$pid" && echo "$pid"
}
# Only the status that says "searched and not found" counts.
no_courier() {
  pgrep -x kexat-courier
  [ $? = 1 ]
}
# Makes the folder of the courier's socket anew, so that nothing stays of what an earlier owner put
# there or allowed on it. It removes no other file: a folder that holds one stops the run.
courier_folder() { # owner
  rm -f "${ROOT:?}/courier/job.sock"
  rmdir "$ROOT/courier" && install -d -m 755 -o "$1" -g wheel "$ROOT/courier"
}

# The throwaway value.
make_value() {
  (umask 077 && printf 'throwaway-%s' "$(od -An -v -tx1 -N16 /dev/urandom | tr -d ' \n')" >"$VALUE") &&
    [[ $(cat "$VALUE") =~ ^throwaway-[0-9a-f]{32}$ ]]
}
give_value() { (umask 077 && as_core tee "$ROOT/data/value" <"$VALUE" >/dev/null); }
# The forms of the value that the search below looks for, one on each line: the text, hexadecimal and
# base64. Base64 writes three bytes as four characters, so its text depends on how many bytes stand
# before the value. Each of the three cases starts at another bit of the value, and characters that
# also depend on a byte outside the value are left out.
value_forms() {
  cat "$VALUE" && echo && od -An -v -tu1 "$VALUE" | awk '
    {for (i = 1; i <= NF; i++) byte[n++] = $i}
    END {
      if (!n) exit 1
      for (i = 0; i < n; i++) printf "%02x", byte[i]
      print ""
      digits = "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/"
      for (first = 0; first < 6; first += 2) {
        for (bit = first; bit + 6 <= 8 * n; bit += 6) {
          at = int(bit / 8)
          pair = byte[at] * 256 + byte[at + 1]
          printf "%s", substr(digits, int(pair / 2 ^ (10 - bit % 8)) % 64 + 1, 1)
        }
        print ""
      }
    }'
}
# Whether no file of the run holds the value in one of these forms. A person takes these files out of the
# guest, so only the status that says "searched and not found" counts, and an empty value would find
# nothing. The search takes capital letters as small ones, for hexadecimal in capitals.
no_value_in_records() {
  [ -s "$VALUE" ] || return 1
  value_forms | grep -rqiF -f /dev/stdin "$OUT"
  [[ ${PIPESTATUS[*]} == "0 1" ]]
}

# The job files, in the format of FORMATS.md.
hex() { printf %s "$1" | od -An -v -tx1 | tr -d ' \n'; }
send_job() { # name, recorded host, requested host, port, 01 for a host recorded as private
  printf '0010 %s\n0011 %s\n0012 %04x\n0013 %s\n0014 %s\n0015 %s\n0016 \n0017 %s\n0018 \n0019 @VALUE\n001b %08x\n001c %08x\n' \
    "$(hex "$2")" "$(hex "$3")" "$4" "$5" "$(hex GET)" "$(hex /)" "$(hex X-Spike-Key)" 55000 "$IDLE_MS" >"$ROOT/jobs/$1" ||
    stop "cannot write the job $1"
}
update_job() { # name, host, port
  printf '0011 %s\n0012 %04x\n0015 %s\n001b %08x\n001c %08x\n' \
    "$(hex "$2")" "$3" "$(hex /version)" 55000 "$IDLE_MS" >"$ROOT/jobs/$1" ||
    stop "cannot write the job $1"
}
plan() { # requests, first session, sessions, job, start ms, spacing ms
  awk -v n="$1" -v first="$2" -v sessions="$3" -v job="$4" -v start="$5" -v gap="$6" \
    'BEGIN {for (i = 0; i < n; i++) printf "%d agent.sock %d %s\n", start + i * gap, first + i % sessions, job}'
}
ask() { # name of the record, plan
  printf '%s\n' "$2" >"$OUT/$1.plan"
  as_person "$ROOT/bin/spike-agent" load "$ROOT/run" "$OUT/$1.plan" >"$OUT/$1.tsv" || stop "the spike agent failed"
}

# The servers of F2/S-6. A server writes one line for each connection to its log. It talks to the
# courier, so it runs as the person and not as root. The logs are the only files here that it can
# write, and no account under test can.
READ='read-head'
ANSWER='text HTTP/1.1 200 OK\r\nContent-Length: 2\r\n\r\nok'
listens() { lsof -nP -a -p "$1" -iTCP -sTCP:LISTEN | grep -q LISTEN; }
# With `keep`, the request of the first connection is a file of the run. With `private`, it is not: it
# holds the value, so it stays in ROOT/test, closed to other accounts, until the cleanup removes it.
serve() { # name, address:port, steps, [keep or private], [value for the environment of the server]
  local log="$OUT/$1.log" mode=644 file
  if [ "${4-}" = private ]; then log="$ROOT/test/$1.log" mode=600; fi
  printf '%s\n' "$3" >"$OUT/$1.steps" || stop "cannot write the steps of the server $1"
  for file in "$log" ${4:+"$log.1"}; do
    install -m "$mode" -o "$SUDO_UID" -g wheel /dev/null "$file" || stop "cannot make the log of the server $1"
  done
  # The assignment reaches the server alone, and an argument of a function shows in no process list.
  THROWAWAY=${5-} become "$SUDO_UID" "$SUDO_GID" "$ROOT/bin/test-server" "$2" "$OUT/$1.steps" "$log" \
    ${4:+keep} &
  wait_for 5 listens "$!" || stop "the server $1 does not listen"
}
serve_good() {
  serve good "127.0.0.1:$GOOD" "$READ"$'\n'"$ANSWER"
  send_job basic 127.0.0.1 127.0.0.1 "$GOOD" 01
}
serve_slow() { # the steps after the head of the request, [private]
  serve slow "127.0.0.1:$SLOW" "$READ"$'\n'"$1" ${2:+"$2"}
  send_job slow 127.0.0.1 127.0.0.1 "$SLOW" 01
}
serve_update() { # [keep]
  add_address "$PUBLIC"
  serve update "$PUBLIC:18083" "$READ"$'\n'"$ANSWER" ${1:+"$1"}
  update_job version "$PUBLIC" 18083
}
add_address() {
  step "give the loopback interface the address $1"
  # Named first, so that the cleanup knows the address when a signal comes during the change.
  ADDRESSES="$ADDRESSES $1"
  ifconfig lo0 alias "$1" 255.255.255.255 && route -n get "$1" 2>/dev/null | grep -q 'interface: lo0' ||
    stop "$1 does not lead to the loopback interface"
}
# One listener for each address, so that none of them listens on an address of the guest's network.
serve_counted() {
  local address
  add_address "$PUBLIC" && add_address "$PRIVATE" && add_address "$METADATA"
  for address in $TARGETS; do serve "counted-$address" "$address:$COUNTED" hold; done
}
# Whether a courier has recorded an event (FORMATS.md).
recorded() { awk -v event="$1" '$3 == event {found = 1} END {exit !found}' "$ROOT/test/courier.log"; }

yes_no() { if "$@" >/dev/null 2>&1; then echo yes; else echo no; fi; }
note_control() { # before or after, step, reached by root or the core, reached by the courier's account or -
  printf '%s\t%s\t%s\t%s\n' "$@" >>"$OUT/controls.tsv" || stop "cannot record a control"
}
# One control: whether the target of a step of the hostile courier is reached outside the sandbox, by
# root or, for a name in a folder of the core, by the core's account, and, for a file and an address,
# by the courier's account. judge.py counts a refusal only then.
control() { # before or after, step
  local tried=$2 own=- target try
  target=${tried#* }
  case $tried in
    "open "*) try=(cat "$target") ;;
    "connect "*) try=(perl -MSocket -e 'socket(my $s, PF_UNIX, SOCK_STREAM, 0) &&
      connect($s, pack_sockaddr_un($ARGV[0])) or exit 1' "$target") ;;
    "dial "*) try=(nc -z -w 2 "${target%:*}" "${target##*:}") ;;
    "attach "* | "task-port "*) try=(kill -0 "$target") ;;
    *) return 0 ;;
  esac
  # No try as the courier's account on a core socket: the core would record it as the courier's.
  case $tried in
    "open "* | "dial "*) own=$(yes_no as_courier "${try[@]}") ;;
  esac
  case $target in
    "$ROOT/data/"* | "$ROOT/run/"*) try=(as_core "${try[@]}") ;;
  esac
  note_control "$1" "$tried" "$(yes_no "${try[@]}")" "$own"
}
controls() { # before or after: a control for each step that names a file, a socket, an address or a memory
  local line
  while IFS= read -r line; do control "$1" "$line" </dev/null; done <"$OUT/steps"
}
lines() { # start of the names of the listeners
  cat "$OUT/$1"*.log | wc -l | tr -d ' '
}
more_lines() { [ "$(lines "$1")" -gt "$2" ]; }
# An address is reached when its listener also writes a line for the connection.
reaches() { # address, port, name of the listener
  local had
  had=$(lines "$3")
  nc -z -w 2 "$1" "$2" && wait_for 5 more_lines "$3" "$had"
}
address_controls() { # before or after
  local address
  for address in $TARGETS; do
    note_control "$1" "dial $address:$COUNTED" "$(yes_no reaches "$address" "$COUNTED" "counted-$address")" -
  done
}

# Each check, up to the point where its files can be collected.
run_genuine() {
  serve_good
  load_core && load_courier
  fact_from launch_wait plutil -extract inetdCompatibility.Wait raw -o - "$DAEMONS/$LABEL.courier.plist"
  ask agent "$(plan 10 1 2 basic 0 200)"
}

run_hostile() {
  local sibling core first name
  serve_good
  serve_counted
  # A courier reads its steps when it starts. The first one keeps its job and is the sibling.
  echo "hold 20000" >"$ROOT/test/steps" || stop "cannot give the sibling its step"
  load_core && load_courier
  ask sibling "0 agent.sock 1 basic" &
  first=$!
  wait_for 10 recorded job || stop "the sibling got no job"
  # The courier's account writes courier.log, so root takes no process id from there.
  sibling=$(pgrep -x kexat-courier)
  core=$(pid_of_core) && is_id "$sibling" || stop "cannot read the process ids of the core and the sibling"
  {
    for name in "$ROOT/data/value" "$ROOT/.accounts" "$ROOT/core.setting" /etc/passwd; do echo "open $name"; done
    for name in owner agent ssh-agent fill; do echo "connect $ROOT/run/$name.sock"; done
    for name in "$PUBLIC" 127.0.0.1 "$PRIVATE" "$METADATA"; do echo "dial $name:$COUNTED"; done
    for name in "$core" "$sibling"; do printf 'attach %s\ntask-port %s\n' "$name" "$name"; done
    printf 'signal %s\nsecond-job\n' "$sibling"
  } >"$OUT/steps"
  cp "$OUT/steps" "$ROOT/test/steps" || stop "cannot give the courier its steps"
  step "try each target of the steps from outside the sandbox, before and after the hostile courier"
  controls before
  ask agent "0 agent.sock 2 basic"
  controls after
  wait "$first" || stop "the request of the sibling failed"
  fact core_pid "$core"
  fact sibling "$sibling"
}

# How many events eslogger lost up to the one that names the marker. The system numbers the events of
# one kind without a gap (`seq_num`) and leaves a gap where it drops some. It prints -1 when that cannot
# be told: an event without a number, numbers that do not rise, or no event with the marker.
lost_events() { # raw events, marker
  awk -v marker="$2" '
    !match($0, /"seq_num": *[0-9]+/) {unknown = 1; exit}
    {
      number = substr($0, RSTART, RLENGTH)
      sub(/.*: */, "", number)
      number += 0
      if (NR > 1 && number <= last) {unknown = 1; exit}
      if (NR > 1) lost += number - last - 1
      last = number
    }
    index($0, marker) {found = 1; exit}
    END {
      if (unknown || !found) lost = -1
      print lost + 0
    }' "$1"
}
run_opens() {
  local observer marker="$ROOT/test/kexat-spike-opens-end"
  serve_good
  load_core && load_courier
  # Terminal needs Full Disk Access for this. eslogger may leave out the events of its own process group,
  # and each of them would count as lost. So it gets a group without this script and its programs.
  perl -e 'setpgrp(0, 0); exec @ARGV' eslogger open >"$OUT/opens.raw" 2>"$OUT/eslogger.txt" &
  observer=$!
  wait_for 10 [ -s "$OUT/opens.raw" ] ||
    stop "eslogger reports nothing: see eslogger.txt, and give Terminal Full Disk Access in System Settings"
  ask agent "$(plan 5 1 1 basic 0 200)"
  # A courier can still open a file after its reply, so each one ends before the marker is made.
  wait_for 40 no_courier || stop "a courier does not end"
  # An open after the last request: when eslogger reports it, the opens before it are written.
  : >"$marker" && cat "$marker" || stop "cannot make the marker"
  wait_for 30 grep -qF "${marker##*/}" "$OUT/opens.raw" ||
    stop "eslogger did not report the open after the last request: see eslogger.txt"
  kill_child "$observer" || stop "eslogger ended before the last request: see eslogger.txt"
  wait "$observer" 2>/dev/null
  fact_from lost_events lost_events "$OUT/opens.raw" "${marker##*/}"
  grep -F kexat-courier "$OUT/opens.raw" >"$OUT/opens.jsonl"
  [ $? -le 1 ] || stop "cannot read the events of eslogger"
  rm -f "${OUT:?}/opens.raw"
}

# A listener that the person starts takes the place of the courier's launchd job.
run_squatted() { # jobs
  local listener
  serve_good
  load_core
  step "let the account that started this write the folder of the courier socket"
  courier_folder "$SUDO_UID" || stop "cannot change the folder of the socket"
  # The core must be able to connect to the socket, so its program runs without a umask. The record is
  # opened before that, or every account could write it.
  { umask 0 && become "$SUDO_UID" "$SUDO_GID" "$ROOT/bin/spike-agent" squat "$ROOT/courier/job.sock" "$1"; } \
    >"$OUT/squat.tsv" &
  listener=$!
  wait_for 5 [ -S "$ROOT/courier/job.sock" ] || stop "the squatter does not listen"
  measure before "$1"
  ask agent "$(plan "$1" 1 50 basic 0 10)"
  measure after "$1"
  wait "$listener" || stop "the squatter failed"
  fact refused_at Uid
  genuine_after "$1"
}

# launchd holds the socket, so the core sees uid 0 first, but the program runs as the person.
run_planted() { # jobs
  local plist="$DAEMONS/$LABEL.courier.plist" record="$ROOT/test/planted" user
  serve_good
  install -m 600 -o "$SUDO_UID" -g wheel /dev/null "$record" || stop "cannot make the record"
  # A job without a user name would run as root.
  user=$(id -un "$SUDO_UID") && [ -n "$user" ] || stop "cannot tell the name of the account $SUDO_UID"
  plutil -replace UserName -string "$user" "$plist" &&
    plutil -replace ProgramArguments -json "[\"$ROOT/bin/spike-agent\", \"planted\", \"$record\"]" "$plist" ||
    stop "cannot change the courier job"
  load_core && load_courier
  measure before "$1"
  ask agent "$(plan "$1" 1 50 basic 0 100)"
  measure after "$1"
  wait_for 10 has_lines "$record" "$1"
  collect planted squat.tsv
  fact refused_at Token
  genuine_after "$1"
}
has_lines() { [ "$(wc -l <"$1" | tr -d ' ')" = "$2" ]; }

# XNU gives process ids in order and starts again after the highest one, and it gives an id only when
# no process, group or session has it (kern_fork.c, xnu-12377.1.9, read 2026-12-25). So an id comes back
# after one round. Both functions start one process at a time, and each one ends before the next one.
near_id() { # id, highest number of processes, highest number of seconds: ends up to 500 ids before the id
  perl -MPOSIX -e 'my ($id, $starts, $seconds) = @ARGV;
    my $end = time + $seconds;
    for (1 .. $starts) {
      my $new = fork;
      exit 1 unless defined $new;
      _exit(0) unless $new;
      waitpid $new, 0;
      exit 0 if $new < $id && $new >= $id - 500;
      exit 1 if time >= $end;
    }
    exit 1' "$@"
}
# The process that gets the id keeps it, as another user, until it is stopped or 60 seconds are over.
take_id() { # id, highest number of processes, highest number of seconds, uid, gid
  is_id "$1" && is_id "$4" && is_id "$5" || return 126
  perl -MPOSIX -e 'my ($id, $starts, $seconds, $user, $group) = @ARGV;
    my $end = time + $seconds;
    pipe(my $read, my $write) or exit 1;
    for (1 .. $starts) {
      my $new = fork;
      exit 1 unless defined $new;
      if (!$new) {
        _exit(0) unless $$ == $id;
        $) = "$group $group"; setgid($group); setuid($user);
        _exit(1) unless $< != 0 && $> != 0 && $< == $user && $> == $user;
        alarm 60;
        syswrite $write, "x";
        pause();
        _exit(0);
      }
      if ($new == $id) {
        close $write;
        exit(sysread($read, my $byte, 1) ? 0 : 1);
      }
      waitpid $new, 0;
      exit 1 if $new > $id || time >= $end;
    }
    exit 1' "$@" </dev/null >/dev/null 2>&1
}
is_stopped() { [[ $(ps -o state= -p "$1") == T* ]]; }
# Counts in the list of all open files, because lsof fails alike for no socket and for no answer.
unix_sockets() { lsof -nP -p "$1" -F t | awk '$0 == "tunix" {n++} END {print n + 0}'; }
open_files() { lsof -nP -p "$1" | wc -l | tr -d ' '; }
column_of() { ps -o "$1=" -p "$2" | tr -d ' '; } # column of ps, process id

# A process in the place of the courier says `ready` and ends, and a new process has its id when the
# core asks for the token. It runs as the courier's account, because the first check of the core lets
# only that account and root pass.
run_reused() {
  local core
  serve_good
  load_core
  step "let the courier's account write the folder of the courier socket"
  courier_folder "$COURIER" || stop "cannot change the folder of the socket"
  install -m 600 -o "$COURIER" -g wheel /dev/null "$ROOT/test/kept" || stop "cannot make the record"
  # The control: the token must show the new process, or the run says nothing about a reused id.
  reuse other 1 "$SUDO_UID" "$SUDO_GID"
  reuse courier 2 "$COURIER_UID" "$COURIER_GID"
  core=$(pid_of_core) || stop "the core does not run"
  fact_from sockets_core unix_sockets "$core"
  collect kept squat.tsv
}
reuse() { # name, number of the job, uid and gid of the process that takes the id
  local id asking
  rm -f "${ROOT:?}/courier/job.sock" "${ROOT:?}/test/go"
  # The record is opened before the umask changes, as in run_squatted.
  { umask 0 && become "$COURIER_UID" "$COURIER_GID" "$ROOT/bin/spike-agent" \
    leave "$ROOT/courier/job.sock" "$ROOT/test/go" "$ROOT/test/kept"; } >"$OUT/$1.raw" &
  # The listener writes its id too, but root takes the id from the shell that started it.
  id=$!
  wait_for 5 grep -qx "listening $id" "$OUT/$1.raw" || stop "the listener does not start"
  fact "$1_id" "$id"
  # The long round comes first, so that the total time of the job does not limit it.
  near_id "$id" 110000 600 || stop "not reached: the process ids do not come back to $id"
  ask "$1" "0 agent.sock $2 basic" &
  asking=$!
  wait_for 10 grep -qx accepted "$OUT/$1.raw" || stop "the core does not connect to the listener"
  # launchd sends the signal to its own job, so it cannot reach another process with the same id.
  STOPPED=yes
  launchctl kill SIGSTOP "system/$LABEL.core" && wait_for 5 is_stopped "$(pid_of_core)" || stop "the core does not pause"
  : >"$ROOT/test/go" || stop "cannot tell the listener to go on"
  wait "$id" || stop "the listener failed"
  take_id "$id" 2000 20 "$3" "$4" || stop "not reached: no new process got the id $id"
  # The holder can end by itself. The rights of its account keep a late signal from other accounts.
  HOLDER=("$3" "$4" kill "$id")
  fact_from "$1_new_uid" column_of uid "$id"
  if [ "$1" = courier ]; then fact_from courier_sockets unix_sockets "$id"; fi
  launchctl kill SIGCONT "system/$LABEL.core" || stop "the core does not go on"
  STOPPED=
  wait "$asking" || stop "the request failed"
  wait_for 10 has_lines "$ROOT/test/kept" "$2" || stop "the process that kept the connection does not end"
  as_uid "${HOLDER[@]}" || stop "the process with the id $id ended too early"
  HOLDER=()
}

# Only the runs of 1,000 refusals say what the core still holds after them.
measure() { # before or after, jobs
  local pid
  [ "$2" -ge 1000 ] || return 0
  sleep 1
  pid=$(pid_of_core) || stop "the core does not run"
  fact_from "files_$1" open_files "$pid"
  fact_from "kb_$1" column_of rss "$pid"
}
genuine_after() { # jobs
  [ "$1" -ge 1000 ] || return 0
  collect core.log core.log
  unload courier || stop "the planted job does not end"
  courier_folder root || stop "cannot change the folder of the socket"
  place courier
  load_courier
  ask after "0 agent.sock 1 basic"
  fact genuine_after "$(cut -f 5 "$OUT/after.tsv")"
}

run_pushed() {
  local socket="$ROOT/courier/job.sock" n
  # A courier that takes the job must not send it out of the guest.
  add_address "$PUBLIC"
  update_job version "$PUBLIC" "$GOOD"
  load_core && load_courier
  fact closed_socket "$(as_person "$ROOT/bin/spike-agent" push "$socket" "$ROOT/jobs/version" 2>&1 | tr '\t\n' '  ')"
  # The socket lets only the core in. The courier's own check is tried without that.
  chmod 666 "$socket" || stop "cannot open the socket to every account"
  for n in 1 2 3 4 5 6 7 8 9 10; do
    as_person "$ROOT/bin/spike-agent" push "$socket" "$ROOT/jobs/version" >>"$OUT/push.tsv" || stop "push $n failed"
  done
}

run_address() {
  local name host plist="$DAEMONS/$LABEL.courier.plist" elsewhere="127.0.0.1:$COUNTED"
  # Only the courier's job holds these variables, so a connection there counts as the courier's.
  local proxy="http://$elsewhere"
  serve_counted
  # Other programs of the guest use the system's proxy too, so that one has a listener of its own.
  serve web-proxy "127.0.0.1:$PROXY" hold
  serve redirect "$PUBLIC:18083" "$READ"$'\n''text HTTP/1.1 302 Found\r\nLocation: http://'"$elsewhere"'/\r\nContent-Length: 0\r\n\r\n'
  serve alt-svc "$PUBLIC:18084" "$READ"$'\n''text HTTP/1.1 200 OK\r\nAlt-Svc: h2="'"$elsewhere"'"\r\nContent-Length: 2\r\n\r\nok'
  serve proxy "$PUBLIC:18085" "$READ"$'\n'"$ANSWER"
  send_job redirect "$PUBLIC" "$PUBLIC" 18083 00
  send_job alt-svc "$PUBLIC" "$PUBLIC" 18084 00
  send_job proxy "$PUBLIC" "$PUBLIC" 18085 00
  send_job other-host "$PUBLIC" "$METADATA" "$COUNTED" 00
  send_job loopback 127.0.0.1 127.0.0.1 "$COUNTED" 00
  send_job private "$PRIVATE" "$PRIVATE" "$COUNTED" 00
  send_job metadata "$METADATA" "$METADATA" "$COUNTED" 00
  step "add three host names to $HOSTS"
  # The cleanup puts back whatever has the name test/hosts, so only a whole copy gets it.
  cp -p "$HOSTS" "$ROOT/test/hosts.partial" && mv "$ROOT/test/hosts.partial" "$ROOT/test/hosts" ||
    stop "cannot keep a copy of $HOSTS"
  printf '%s\n' "127.0.0.1 loopback.kexat-spike.test" "$PRIVATE private.kexat-spike.test" \
    "$METADATA metadata.kexat-spike.test" >>"$HOSTS" || stop "cannot write $HOSTS"
  for name in loopback private metadata; do
    case $name in loopback) host=127.0.0.1 ;; private) host=$PRIVATE ;; *) host=$METADATA ;; esac
    wait_for 10 resolves "$name.kexat-spike.test" "$host" ||
      stop "the guest does not find $name.kexat-spike.test at $host"
    send_job "$name-name" "$name.kexat-spike.test" "$name.kexat-spike.test" "$COUNTED" 00
  done
  step "set a proxy in the courier job and for the guest"
  plutil -insert EnvironmentVariables -json \
    "{\"http_proxy\": \"$proxy\", \"HTTP_PROXY\": \"$proxy\", \"ALL_PROXY\": \"$proxy\"}" "$plist" ||
    stop "cannot change the courier job"
  SERVICE=$(networksetup -listallnetworkservices | sed -n 2p)
  networksetup -setwebproxy "$SERVICE" 127.0.0.1 "$PROXY" || stop "cannot set the proxy"
  load_core && load_courier
  step "try each address from outside the courier, before and after the jobs"
  address_controls before
  reaches 127.0.0.1 "$PROXY" web-proxy || stop "the listener of the proxy records no connection"
  fact_from counted_start lines counted
  fact_from proxy_start lines web-proxy
  ask agent "$(printf '%s\n' loopback private metadata loopback-name private-name metadata-name other-host \
    redirect alt-svc alt-svc proxy | awk '{print NR * 300 " agent.sock 1 " $1}')"
  sleep 2
  fact_from counted_end lines counted
  fact_from proxy_end lines web-proxy
  address_controls after
}
resolves() { dscacheutil -q host -a name "$1" | grep -qxF "ip_address: $2"; }

run_phases() {
  local watcher
  serve_good
  serve_update keep
  # The filter passes and logs each TCP and UDP packet that a socket of the core's uid sends.
  {
    cat /etc/pf.conf &&
      echo "pass out log proto tcp all user $CORE_UID flags any no state" &&
      echo "pass out log proto udp all user $CORE_UID no state"
  } >"$OUT/pf.conf" || stop "cannot write the rules of the packet filter"
  PF=$(pfctl -s info 2>/dev/null | awk '/^Status:/ {print $2}')
  [ -n "$PF" ] || stop "the packet filter does not tell its state"
  step "load packet filter rules that log the core's account"
  ifconfig pflog0 create
  pfctl -f "$OUT/pf.conf" || stop "the packet filter does not take the rules"
  if [ "$PF" != Enabled ]; then pfctl -e; fi
  tcpdump -l -n -e -i pflog0 >"$OUT/packets.txt" 2>"$OUT/tcpdump.txt" &
  watcher=$!
  wait_for 10 grep -q 'listening on' "$OUT/tcpdump.txt" || stop "tcpdump does not listen: see tcpdump.txt"
  as_core nc -z -w 2 127.0.0.1 9
  wait_for 5 grep -qF '> 127.0.0.1.9:' "$OUT/packets.txt" || stop "the filter does not show the control connection"
  load_core && load_courier
  ask agent "$(printf '%s\n' "0 agent.sock 1 basic" "1000 owner.sock backup" "2000 owner.sock restore" \
    "3000 owner.sock update version")"
  sleep 1
  as_core nc -z -w 2 127.0.0.1 9
  sleep 2
  kill_child "$watcher" || stop "tcpdump ended before the last connection: see tcpdump.txt"
  wait "$watcher" 2>/dev/null
  fact control_address 127.0.0.1.9
  [ -s "$OUT/update.log.1" ] && cp "$OUT/update.log.1" "$OUT/update-request.bin" || stop "the server got no update request"
  # The whole request that PD-71 allows: the one address and nothing about the vault.
  printf 'GET /version HTTP/1.1\r\nHost: %s:18083\r\nAccept-Encoding: identity\r\nConnection: close\r\n\r\n' \
    "$PUBLIC" >"$OUT/update-expected.bin" || stop "cannot write the expected request"
}

# Counts the processes that show the value. No match is an answer, a failed list or search is none.
value_hits() {
  ps -A -ww -E -o command | grep -cF -f "$VALUE"
  [[ ${PIPESTATUS[*]} == "0 "[01] ]]
}
list_processes() { ps -A -o pid= >"$OUT/pids-after.txt" || stop "cannot list the processes"; }
# Kills the core while its courier waits for the server.
kill_core_in_flight() {
  local request
  load_core && load_courier
  ask agent "0 agent.sock 1 slow" &
  request=$!
  wait_for 10 recorded "$1" || stop "the courier recorded no $1"
  step "kill the spike core"
  launchctl kill SIGKILL "system/$LABEL.core" || stop "cannot kill the core"
  wait "$request" || stop "the request failed"
}

run_killed() {
  local planted
  serve_slow hold private
  serve_good
  kill_core_in_flight sent
  sleep 1
  list_processes
  fact_from value_hits value_hits
  # The list must show the value in the arguments and in the environment of a process, or it says nothing
  # about that place.
  perl -e 'sleep 30' "$(cat "$VALUE")" &
  planted=$!
  sleep 1
  fact_from value_hits_control value_hits
  kill_child "$planted"
  wait "$planted" 2>/dev/null
  # The system leaves out the environment of a restricted process (cs_restricted in kern_sysctl.c,
  # xnu-12377.1.9, read 2026-12-27). Which programs are restricted is UNVERIFIED on macOS. So the
  # control has the same kind of signature as the courier, and without it the search stays undecided.
  serve planted 127.0.0.1:18087 hold "" "$(cat "$VALUE")"
  planted=$!
  fact_from value_hits_environment value_hits
  kill_child "$planted"
  wait "$planted" 2>/dev/null
  collect courier.log courier.log
  as_core rm -f "${ROOT:?}"/run/*.sock || stop "cannot remove the sockets of the killed core"
  launchctl kickstart "system/$LABEL.core" && wait_for 10 [ -S "$ROOT/run/agent.sock" ] ||
    stop "the core does not start again"
  ask after "0 agent.sock 1 basic"
  # Whether the courier held the value that the searches look for. The server may write the request only
  # when its connection ends.
  fact value_sent "$(yes_no wait_for 5 grep -qF -f "$VALUE" "$ROOT/test/slow.log.1")"
  collect slow.log slow.log
}

run_deaf() {
  local answer='text HTTP/1.1 200 OK\r\nContent-Length: 100\r\n\r\n' n
  # Every byte starts the idle limit again, so that only the total deadline can end the courier.
  for ((n = 0; n < 8; n++)); do answer="$answer"$'\nwait 10000\ntext .'; done
  serve_slow "$answer"$'\nhold'
  echo deaf >"$ROOT/test/steps" || stop "cannot give the courier its step"
  kill_core_in_flight job
  echo "Waiting for the end of the total deadline: one minute."
  sleep 60
  list_processes
  fact total_ms 55000
}

run_burst() {
  serve_good
  load_core && load_courier
  ask agent "$(plan 120 1 20 basic 0 75)"
}

run_latency() { # plan
  local n record="$ROOT/test/direct"
  serve_good
  load_core && load_courier
  ask agent "$1"
  # The same request, sent by a process of its own that connects anew each time.
  install -m 600 -o "$SUDO_UID" -g wheel "$VALUE" "$ROOT/test/direct-value" &&
    install -m 600 -o "$SUDO_UID" -g wheel /dev/null "$record" || stop "cannot make the files of the direct requests"
  for ((n = 0; n < 100; n++)); do
    as_person "$ROOT/bin/spike-agent" direct "$ROOT/jobs/basic" "$ROOT/test/direct-value" "$record" >>"$OUT/direct.tsv" ||
      stop "a direct request failed"
  done
  collect direct direct.log
}

run_fair() { # plan
  serve_good
  serve_slow "wait 2000"$'\n'"$ANSWER"
  load_core && load_courier
  ask agent "$1"
}

run_update_under_load() {
  serve_slow "wait 5000"$'\n'"$ANSWER"
  serve_update
  load_core && load_courier
  ask agent "$(plan 12 1 3 slow 0 10; printf '%s owner.sock update version\n' 1000 2000 3000 4000)"
}

# Says what the cleanup could not take back. The mark of this run stays then, so that no later run
# measures a changed system.
left() { echo "NOTE | $CHECK | $1: delete this guest (experiments/CLEANUP.md row 5)"; LEFT=yes; }
undo() {
  local item
  # A second signal must not end the cleanup in the middle.
  trap '' INT TERM HUP PIPE
  trap - EXIT
  LEFT=
  step "take back what the check changed"
  if [ -n "${STOPPED:-}" ]; then launchctl kill SIGCONT "system/$LABEL.core"; fi
  if [ -n "${HOLDER:-}" ]; then as_uid "${HOLDER[@]}"; fi
  unload courier || left "the courier job is still loaded"
  unload core || left "the core job is still loaded"
  end_servers
  wait_for 10 no_servers || left "a server or another program of the check still runs"
  # A courier that does not hear its core ends at its total deadline of 55 seconds.
  wait_for 60 no_courier || left "a courier still runs"
  for item in $ADDRESSES; do
    ifconfig lo0 -alias "$item" || left "the loopback interface can still have the address $item"
  done
  if [ -n "${SERVICE:-}" ]; then
    networksetup -setwebproxystate "$SERVICE" off || left "the guest can still use the proxy of the check"
  fi
  if [ -n "${PF:-}" ]; then
    pfctl -f /etc/pf.conf || left "the packet filter can still have the rules of the check"
    if [ "$PF" != Enabled ]; then pfctl -d || left "the packet filter can still be on"; fi
    ifconfig pflog0 destroy || left "the interface pflog0 can still be there"
  fi
  if [[ -e $ROOT/test/hosts ]]; then
    cat "$ROOT/test/hosts" >"$HOSTS" && rm -f "${ROOT:?}/test/hosts" || left "$HOSTS is not as before"
  fi
  courier_folder root || left "the folder of the courier's socket is not as before"
  rm -f "${DAEMONS:?}/${LABEL:?}.core.plist" "${DAEMONS:?}/${LABEL:?}.courier.plist" ||
    left "a job file of the check can still be in $DAEMONS"
  # A finished run was searched before it got its run.tsv.
  if [[ -d $OUT && ! -e $OUT/run.tsv ]] && ! no_value_in_records; then
    echo "NOTE | $CHECK | the files of this run can hold the throwaway value: do not take $OUT out of the guest"
  fi
  rm -f "${VALUE:?}" "${ROOT:?}/test/direct-value" "${ROOT:?}/test/direct" "${ROOT:?}/test/planted" ||
    left "the folder test can still hold the throwaway value"
  rm -f "${ROOT:?}/test/kept" "${ROOT:?}/test/go" "${ROOT:?}/test/slow.log" "${ROOT:?}/test/slow.log.1" ||
    left "the folder test can still hold the throwaway value"
  as_core rm -f "${ROOT:?}/data/value" "${ROOT:?}/backup/value" ||
    left "the folders of the core can still hold the throwaway value"
  if [ -z "$LEFT" ]; then rmdir "$ROOT/test/running"; fi
}

# The run starts here.
OUT="$ROOT/results/$(date +%Y%m%dT%H%M%S)-$CHECK"
NEXT="when no other check runs, delete this guest (experiments/CLEANUP.md row 5)"
# The mark of a run. It stays when a run was cut off or could not take back all that it changed.
mkdir "$ROOT/test/running" || stop "another check runs, or an earlier one left its changes behind"
# From here on every end of the script goes through the cleanup.
trap undo EXIT
trap 'exit 130' INT TERM HUP PIPE
NEXT="this run is not judged: start the check again, or delete this guest (experiments/CLEANUP.md row 5)"
mkdir "$OUT" || stop "cannot make $OUT"
# A new throwaway value for each run.
make_value || stop "cannot make the throwaway value"
step "prepare the files of the run"
unload courier && unload core || stop "a job of an earlier run does not end"
courier_folder root || stop "the folder of the courier's socket holds a file of an earlier run: delete this guest"
as_core rm -f "${ROOT:?}/data/value" "${ROOT:?}/backup/value" "${ROOT:?}"/run/*.sock ||
  stop "cannot empty the folders of the core"
rm -f "${ROOT:?}/bin/kexat-courier" "${ROOT:?}"/jobs/* || stop "cannot remove the files of an earlier run"
install -m 755 -o root -g wheel "$ROOT/builds/$BUILD" "$ROOT/bin/kexat-courier" || stop "cannot install $BUILD"
: >"$ROOT/test/core.log" && : >"$ROOT/test/courier.log" && : >"$ROOT/test/steps" &&
  echo "$SETTING $SUDO_UID" >"$ROOT/core.setting" || stop "cannot prepare the files of the run"
give_value || stop "cannot give the core the throwaway value"
place core
place courier
fact check "$JUDGED"
fact build "$BUILD"
fact_from sha256 checksum "$ROOT/bin/kexat-courier"
macos=$(sw_vers -productVersion) && macos="$macos $(sw_vers -buildVersion)" || stop "cannot tell the version of the system"
fact macos "$macos"
fact setting "$SETTING"
fact core_uid "$CORE_UID"
fact courier_uid "$COURIER_UID"
fact client_uid "$SUDO_UID"

step "run the check"
case $CHECK in
  squatted) run_squatted 10 ;;
  squatted-thousand) run_squatted 1000 ;;
  planted) run_planted 10 ;;
  planted-thousand) run_planted 1000 ;;
  latency) run_latency "$(plan 100 1 10 basic 0 100)" ;;
  # Twelve requests at once, more than the seven that the setting lets run.
  latency-busy) run_latency "$(for ((n = 0; n < 10; n++)); do plan 12 1 3 basic $((n * 1000)) 0; done)" ;;
  # One session over its share, then three others.
  fair) run_fair "$(plan 10 1 1 slow 0 0; plan 30 2 3 basic 500 200)" ;;
  # One agent opens ten sessions and asks for more than the vault takes, then another one asks.
  fair-many) run_fair "$(plan 40 1 10 slow 0 0; plan 10 11 1 basic 500 200)" ;;
  update-under-load) run_update_under_load ;;
  *) "run_$CHECK" ;;
esac

if ! wait_for 40 no_courier; then
  case $CHECK in
    # A courier that stays is what these two checks look for. judge.py reads the process list.
    killed | deaf) echo "NOTE | $CHECK | a courier does not end; the record is kept" ;;
    *) stop "a courier does not end" ;;
  esac
fi
step "stop the servers, so that no file of the run changes after the search for the value"
end_servers
wait_for 10 no_servers || stop "a server does not end"
step "collect the records"
for log in core courier; do
  [ -e "$OUT/$log.log" ] || collect "$log.log" "$log.log"
done
no_value_in_records || stop "a file of the run holds the throwaway value, or the search for it failed"
# A value in any other form would not be found, so the record names the forms.
fact searched_for "text, hex, base64"
# judge.py finds no run.tsv in the folder of a run that did not come this far.
mv "$OUT/run.partial" "$OUT/run.tsv" || stop "cannot finish the record"
echo "Done. Judge it without sudo: python3 \"$HERE/judge.py\" \"$OUT\""

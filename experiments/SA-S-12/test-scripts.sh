#!/bin/bash
# Checks the opening refusals of build.sh, admin-setup.sh and admin-run.sh, the signing of build.sh, what
# an unfinished build or setup leaves, and the files, records, controls, servers and cleanup of
# admin-run.sh, with stub programs, as an ordinary user, in a temporary folder.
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
# Each of the two accounts has a user and a group number of its own, so that a swap of any two shows.
# ROLE_ID puts one answer in the place of all four, and BAD_ID names one lookup that answers as root.
id() {
  case "$#,$*" in
    "2,${BAD_ID-}") echo 0 ;;
    1,*) echo "$MY_ID" ;;
    '2,-u _kxspike') echo "${ROLE_ID-450}" ;;
    '2,-g _kxspike') echo "${ROLE_ID-460}" ;;
    '2,-u _kxspike-courier') echo "${ROLE_ID-451}" ;;
    '2,-g _kxspike-courier') echo "${ROLE_ID-461}" ;;
    '2,-un 501') echo person ;;
    *) echo unknown ;;
  esac
}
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
if ! opening build.sh '^export CARGO_HOME=' 'echo STARTED; exit 0' >"$tmp/build.sh" ||
  ! opening admin-setup.sh '^# 1[.] The programs' 'echo STARTED; exit 0' >"$tmp/admin-setup.sh" ||
  ! opening admin-setup.sh '^# 1[.] The programs' 'ROOT=$FILES/root; $CALL; exit 0' >"$tmp/setup-part.sh" ||
  ! opening admin-run.sh '^# The run starts here[.]$' 'echo "STARTED $BUILD $JUDGED $SETTING"; exit 0' >"$tmp/admin-run.sh" ||
  ! opening admin-run.sh '^# The run starts here[.]$' \
    'ROOT=$FILES DAEMONS=$FILES/daemons HOSTS=$FILES/hosts VALUE=$FILES/test/value; $CALL; exit 0' >"$tmp/part.sh"; then
  echo "FAILED: the end of the opening lines was not found, so nothing was run"
  exit 2
fi
# The whole script, where the stand-ins take their places after its functions and before its main part.
whole() { # script, pattern of the first line of its main part, the folders of the test
  opening "$1" "$2" "$3; . \"\$FILES/stand-ins.sh\"" && awk -v start="$2" '$0 ~ start { on = 1 } on' "$1"
}
if ! whole build.sh '^export CARGO_HOME=' : >"$tmp/build-main.sh" ||
  ! whole admin-setup.sh '^# 1[.] The programs' 'ROOT=$FILES/root BUILT=$FILES/built' >"$tmp/setup-main.sh" ||
  ! whole admin-run.sh '^# The run starts here[.]$' \
    'ROOT=$FILES DAEMONS=$FILES/daemons HOSTS=$FILES/hosts VALUE=$FILES/test/value' >"$tmp/main.sh"; then
  echo "FAILED: the main part of a script was not found, so nothing was run"
  exit 2
fi
# The loop that signs the programs, with a stand-in that shows what it is asked for.
{
  echo 'stop() { echo "$1"; exit 2; }; codesign() { echo "$*"; }; BUILT=built'
  awk '/^PROGRAMS=/ { print } /^for program in /, /^done$/ { print }' build.sh
} >"$tmp/sign.sh"

# The lines of a copy that can pass the stand-ins by: a search path, a program named by its path at any
# place of the line, or a redirect to a file of the system. The four whole lines name no program that
# the copy starts, and no other line may hold such a path. The last one of them is an argument of the
# stand-in for sysadminctl.
passes_by() { # file
  grep -vxF -e '#!/bin/bash' -e 'ROOT="/Library/Application Support/KexatSpike"' \
    -e 'DAEMONS=/Library/LaunchDaemons' -e '    -shell /usr/bin/false -home /var/empty 2>&1' "$1" | sed 's,>/dev/null,,g' |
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
for copy in build admin-setup setup-part admin-run part main build-main setup-main sign; do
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
  case $script in build*) my_id=501 ;; esac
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
refuses "without the ids of the two accounts" admin-run.sh ROLE_ID= genuine
refuses "when an account under test is root" admin-run.sh ROLE_ID=0 genuine
for lookup in '-u _kxspike' '-g _kxspike' '-u _kxspike-courier' '-g _kxspike-courier'; do
  refuses "when id $lookup answers with root" admin-run.sh "BAD_ID=$lookup" genuine
done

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

# Every program is signed ad hoc under the spike identity (PD-99) with the hardened runtime (ADR 0050 and
# ADR 0043), and nothing is signed elsewhere.
[ "$(PATH="$tmp/bin" /bin/bash "$tmp/sign.sh" 2>&1)" = "--force -s - -o runtime -i invalid.kexat.spike.kexat-courier built/tcp
--force -s - -o runtime -i invalid.kexat.spike.kexat-courier built/tcp-hostile
--force -s - -o runtime -i invalid.kexat.spike.spike-core built/spike-core
--force -s - -o runtime -i invalid.kexat.spike.spike-agent built/spike-agent
--force -s - -o runtime -i invalid.kexat.spike.test-server built/test-server" ] &&
  [ "$(cat build.sh admin-setup.sh admin-run.sh | grep -v '^ *#' | grep -cw codesign)" = 1 ]
check "build.sh signs each program ad hoc under the spike identity, with the hardened runtime" $?

# A build that fails leaves no programs of an older one, which admin-setup.sh would take.
echo 'rm() { echo "rm $*"; }; mkdir() { echo "mkdir $*"; }; cargo() { echo cargo; return 1; }' >"$tmp/stand-ins.sh"
[ "$(open_script build-main.sh NONE= | head -n 4)" = "rm -rf $tmp/target/built
mkdir -p $tmp/target/built
cargo
INCONCLUSIVE | build | $tmp/target/genuine does not build" ]
check "build.sh removes the older programs before it builds" $?

# The main part of admin-setup.sh. admin-run.sh starts a check as soon as .accounts is there.
setup=$tmp/setup
run_setup() { # one more stand-in
  rm -rf "${setup:?}"
  mkdir -p "$setup/built" "$setup/root/builds" "$setup/root/bin" && echo text >"$setup/built/programs.sha256" || exit 2
  {
    cat <<'EOF'
for name in chmod chown plutil csrutil sw_vers; do eval "$name() { return 0; }"; done
copy_as_person() { echo text >"$2"; }
shasum() { echo text; }
mv() { if [[ $2 != */ ]]; then cat "$1" >"$2"; fi; }
sed() { echo "$1"; }
install() { echo "install $*" >>"$FILES/calls"; }
# A number is taken once an account has it, so the second account gets the next one. Each account has
# an identifier of its own, and `id` knows only the accounts that were added.
taken= grouped=
declare -A given
sysadminctl() { echo "sysadminctl $*" >>"$FILES/calls"; given[$2]=$6; taken="$taken $6"; }
id() { echo "${given[$2]-}"; }
dscl() {
  if [[ $2 == -list ]]; then
    echo "root 0"
    if [[ $3 == /Users ]]; then held=$taken; else held=$grouped; fi
    for number in $held; do echo "role $number"; done
  elif [[ $3 == /Users/_kxspike ]]; then
    echo "GeneratedUID: 11111111-1111-1111-1111-111111111111"
  elif [[ $3 == /Users/_kxspike-courier ]]; then
    echo "GeneratedUID: 22222222-2222-2222-2222-222222222222"
  fi
}
EOF
    echo "$1"
  } >"$setup/stand-ins.sh"
  open_script setup-main.sh "FILES=$setup" >"$tmp/answer"
}
run_setup :
[ $? = 0 ] && grep -q '^DONE | setup | ' "$tmp/answer" &&
  [ "$(cat "$setup/root/.accounts")" = "core _kxspike 11111111-1111-1111-1111-111111111111 450
courier _kxspike-courier 22222222-2222-2222-2222-222222222222 451" ] &&
  [ "$(cat "$setup/root/builds/invalid.kexat.spike.courier.plist")" = "s/@CORE_UID@/450/" ]
check "admin-setup.sh names the accounts and gives the courier's job the uid of the core" $?
role_account="-fullName Kexat spike role -UID"
role_shell="-roleAccount -shell /usr/bin/false -home /var/empty"
r=$setup/root
[ "$(cat "$setup/calls")" = "install -d -m 755 -o root -g wheel $r $r/builds $r/bin $r/jobs $r/courier $r/test $r/results
sysadminctl -addUser _kxspike $role_account 450 $role_shell
sysadminctl -addUser _kxspike-courier $role_account 451 $role_shell
install -d -m 755 -o _kxspike -g wheel $r/run
install -d -m 700 -o _kxspike -g wheel $r/data $r/backup
install -m 644 -o _kxspike -g wheel /dev/null $r/test/core.log
install -m 644 -o _kxspike-courier -g wheel /dev/null $r/test/courier.log" ]
check "admin-setup.sh gives each folder and file to its own account" $?
run_setup 'grouped="450 452"'
[ "$(awk '{print $1, $4}' "$setup/root/.accounts")" = "core 451
courier 453" ]
check "admin-setup.sh gives no account a number that a group has" $?
run_setup 'id() { echo 999; }'
[ $? = 2 ] && [[ ! -e $setup/root/.accounts ]]
check "admin-setup.sh lets no check start when an account has another number" $?
for program in install copy_as_person shasum chmod plutil; do
  run_setup "$program() { return 1; }"
  [ $? = 2 ] && grep -q '^INCONCLUSIVE | setup | ' "$tmp/answer" && [[ ! -e $setup/root/.accounts ]]
  check "admin-setup.sh lets no check start when $program fails" $?
done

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
pgrep() { return 1; }
gone=
launchctl() {
  # A bare `return` in a trap gives the status from before the trap.
  if [[ $1 == print ]]; then [[ $gone != *"$2 "* ]]; return $?; fi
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

# The copy that admin-setup.sh makes of a file of the person. No stand-in can change the user of a
# process, so the words that perl gets are what shows whose rights it takes.
cat >"$tmp/copy.sh" <<'EOF'
. "$FILES/recording.sh"
chown() { record chown "$@"; }
perl() { record perl "${@:3}"; printf '%s\n' "$2"; }
EOF
rm -f "${tmp:?}/calls"
open_script setup-part.sh "CALL=eval . $tmp/copy.sh; copy_as_person from $tmp/to" genuine >"$tmp/answer"
[ "$(cat "$tmp/calls")" = "rm -f $tmp/to
perl 20 501 from
chown root:wheel $tmp/to" ] &&
  grep -qF 'my ($group, $user, $file) = @ARGV; $) = "$group $group"; $> = $user;' "$tmp/to" &&
  grep -qF 'exit 1 unless $> == $user && (split " ", $))[0] == $group;' "$tmp/to"
check "admin-setup.sh reads a file of the person with the rights of the person, for root alone" $?

# The throwaway value of a run. The stand-in for `od` shows where the random bytes come from.
closed() { [[ $(ls -l "$1") == -rw-------* ]]; } # file: only its owner can read or write it
value_of_run() {
  open_script part.sh "CALL=eval od() { echo \$* >$tmp/od; command od \$*; }; make_value || echo failed" genuine
  cat "$tmp/test/value"
}
first=$(value_of_run)
second=$(value_of_run)
[[ $first =~ ^throwaway-[0-9a-f]{32}$ && $second =~ ^throwaway-[0-9a-f]{32}$ && $first != "$second" ]] &&
  [ "$(cat "$tmp/od")" = "-An -v -tx1 -N16 /dev/urandom" ]
check "admin-run.sh makes a new value from /dev/urandom for each run, marked as throwaway" $?
closed "$tmp/test/value"
check "admin-run.sh keeps root's copy of the value closed to other accounts" $?
open_script part.sh "CALL=eval as_uid() { echo \$* >$tmp/given; cat >>$tmp/given; }; give_value" genuine
[ "$(cat "$tmp/given")" = "450 460 tee $tmp/data/value
$second" ]
check "admin-run.sh writes the core's copy of the value with the rights of the core's account" $?
# The stand-in made its file in the place of the core's copy, so it has the mode that the copy would get.
closed "$tmp/given"
check "admin-run.sh keeps the core's copy of the value closed to other accounts" $?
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
for program in cat od awk; do
  [ "$(searched "$program() { return 1; }")" = no ]
  check "admin-run.sh takes a search without the forms of the value for no clean one: $program" $?
done
# The value in hexadecimal, and in base64 after no byte, one byte, two bytes and the name of its header.
for form in 7468726f77617761792d30313233 7468726F77617761792D30313233 dGhyb3dhd2F5LTAxMjM= \
  YXRocm93YXdheS0wMTIzDQo= YWJ0aHJvd2F3YXktMDEyMw0K WC1TcGlrZS1LZXk6IHRocm93YXdheS0wMTIzDQo=; do
  echo "a $form b" >"$tmp/out/a.log"
  [ "$(searched true)" = no ]
  check "admin-run.sh finds the value in the form $form" $?
done
# Another value with the same start: a search for too short a part would find it in every run.
echo '7468726f77617761792d30393233 dGhyb3dhd2F5LTA5MjM=' >"$tmp/out/a.log"
[ "$(searched true)" = yes ]
check "admin-run.sh takes no other value for the value of the run" $?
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
rm -f $tmp/test/kept $tmp/test/go $tmp/test/slow.log $tmp/test/slow.log.1
as_uid 450 460 rm -f $tmp/data/value $tmp/backup/value
rmdir $tmp/test/running" ]
check "admin-run.sh takes back everything that a check changed" $?
[ "$(cat "$tmp/hosts")" = saved ]
check "admin-run.sh puts the saved host names back" $?
grep -q '^NOTE | genuine | .*throwaway value' "$tmp/answer"
check "admin-run.sh also searches the files of a run that ends early" $?
rm -f "${tmp:?}/test/hosts"
echo own >"$tmp/hosts" && echo text >"$tmp/out/a.log" || exit 2
calls=$(calls_of "PF=Enabled; undo")
[ "$(grep -vE '^(rm|rmdir|install|launchctl bootout|as_uid 450 460 rm) ' <<<"$calls")" = "pfctl -f /etc/pf.conf
ifconfig pflog0 destroy" ] && [ "$(cat "$tmp/hosts")" = own ] && ! grep -q '^NOTE' "$tmp/answer"
check "admin-run.sh takes back nothing that the check did not change" $?

# Each part of the cleanup that fails is told, and the mark of the run stays, so that no later run starts.
fails_to_take_back() { # stand-ins that fail
  calls=$(calls_of "sleep() { :; }; $1; ADDRESSES=10.213.0.1; SERVICE=Ethernet; PF=Enabled; undo")
  grep -q '^NOTE | genuine | .*delete this guest' "$tmp/answer" && [[ $calls != *"rmdir $tmp/test/running"* ]]
}
fails_to_take_back 'launchctl() { :; }'
check "admin-run.sh lets no run start after one that left a job loaded" $?
fails_to_take_back 'pgrep() { return 0; }'
check "admin-run.sh lets no run start after one that left a courier" $?
for program in ifconfig networksetup pfctl; do
  fails_to_take_back "$program() { return 1; }"
  check "admin-run.sh lets no run start after one whose cleanup failed at $program" $?
done
for failing in 'pfctl() { [ "$1" != -d ]; }' 'ifconfig() { [ "$1" != pflog0 ]; }'; do
  calls_of "$failing; PF=Disabled; undo" >/dev/null
  grep -q '^NOTE | genuine | .*delete this guest' "$tmp/answer"
  check "admin-run.sh says that the packet filter is not as before: ${failing%%(*}" $?
done
fails_to_take_back 'rm() { [[ $* != *.plist* ]]; }'
check "admin-run.sh lets no run start after one that left a job file" $?
fails_to_take_back 'as_uid() { return 1; }' && grep -q '^NOTE | genuine | the folders of the core can still hold' "$tmp/answer"
check "admin-run.sh says when the core's copies of the value can still be there" $?
for file in test/value slow.log.1; do
  fails_to_take_back "rm() { [[ \$* != *$file* ]]; }"
  check "admin-run.sh lets no run start after one that left the value: $file" $?
done
echo saved >"$tmp/test/hosts" || exit 2
fails_to_take_back 'cat() { return 1; }'
check "admin-run.sh lets no run start after one that left the host names changed" $?
rm -f "${tmp:?}/test/hosts"

# The cleanup knows a change before it is made, so that a signal in the middle leaves nothing behind.
[ "$(open_script part.sh "CALL=eval ifconfig() { echo \"known:\$ADDRESSES\"; }; route() { echo 'interface: lo0'; };
  add_address 10.213.0.1" genuine | tail -n 1)" = "known: 10.213.0.1" ]
check "admin-run.sh knows an address for the cleanup before it adds it" $?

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
mv() { cat "$1" >"$2"; }
cut() { cat; }
shasum() { echo "sum of ${3##*/}"; }
sw_vers() { echo "$1"; }
EOF
    echo "$1"
    echo "run_genuine() { gone=; ADDRESSES=10.213.0.1; $2; }"
  } >"$main/stand-ins.sh"
  open_script main.sh "FILES=$main" genuine >"$tmp/answer"
}
record=$main/results/now-genuine/run.tsv
taken_back() { # an early and the last call of the cleanup
  grep -qx 'ifconfig lo0 -alias 10.213.0.1' "$main/calls" &&
    grep -qx "rmdir $main/test/running" "$main/calls"
}
run_main : :
[ $? = 0 ] && taken_back && grep -q '^Done[.]' "$tmp/answer" && grep -q "^check${tab}genuine$" "$record"
check "admin-run.sh finishes the record of a run and takes back what it changed" $?
grep -qx "core_uid${tab}450" "$record" && grep -qx "courier_uid${tab}451" "$record" &&
  grep -qx "client_uid${tab}501" "$record"
check "admin-run.sh records the user of each of the three accounts under its own name" $?
[ "$(grep -E "^(build|sha256|macos|setting|searched_for)${tab}" "$record")" = "build${tab}tcp
sha256${tab}sum of kexat-courier
macos${tab}-productVersion -buildVersion
setting${tab}8 4 10000
searched_for${tab}text, hex, base64" ]
check "admin-run.sh records the build, the system, the setting and the forms of the search under their names" $?
[ "$(grep '^install ' "$main/calls")" = "install -d -m 755 -o root -g wheel $main/courier
install -m 755 -o root -g wheel $main/builds/tcp $main/bin/kexat-courier
install -m 644 -o root -g wheel $main/builds/invalid.kexat.spike.core.plist $main/daemons/
install -m 644 -o root -g wheel $main/builds/invalid.kexat.spike.courier.plist $main/daemons/
install -d -m 755 -o root -g wheel $main/courier" ] && [ "$(cat "$main/core.setting")" = "8 4 10000 501" ]
check "admin-run.sh gives its programs and jobs to root, and the core the user of the person" $?
[ "$(grep '^as_uid ' "$main/calls")" = "as_uid 450 460 rm -f $main/data/value $main/backup/value $main/run/*.sock
as_uid 450 460 tee $main/data/value
as_uid 450 460 rm -f $main/data/value $main/backup/value" ]
check "admin-run.sh changes the files of the core with the rights of the core's account alone" $?
run_main : 'stop "ended early"'
[ $? = 2 ] && taken_back && grep -q '^INCONCLUSIVE | genuine | ended early' "$tmp/answer" && [[ ! -e $record ]]
check "admin-run.sh takes back what it changed when a run ends early" $?
run_main : 'builtin kill -s TERM $$'
[ $? = 130 ] && taken_back && [[ ! -e $record ]]
check "admin-run.sh takes back what it changed when a signal ends the run" $?
run_main 'ifconfig() { record ifconfig "$@"; builtin kill -s TERM $$; }' :
[ $? = 0 ] && taken_back
check "admin-run.sh ends its cleanup in spite of a signal" $?
run_main 'mkdir() { [[ $1 != */running ]]; }' 'echo RAN'
[ $? = 2 ] && ! grep -q RAN "$tmp/answer" && [[ ! -e $main/calls ]]
check "admin-run.sh changes nothing when another run is on or left its changes" $?
for program in shasum sw_vers; do
  run_main "$program() { echo text; return 1; }" 'echo RAN'
  [ $? = 2 ] && ! grep -q RAN "$tmp/answer" && [[ ! -e $record ]]
  check "admin-run.sh runs no check when $program fails" $?
done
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
run_main : 'cat "$VALUE" >"$ROOT/test/core.log"'
[ $? = 2 ] && grep -q '^INCONCLUSIVE | genuine | a file of the run holds' "$tmp/answer" && [[ ! -e $record ]]
check "admin-run.sh searches the records after it has collected them" $?
# A server that still runs can add to a file of the run after the search.
run_main 'kill() { builtin kill "$@"; }; no_value_in_records() { [[ -z $(jobs -pr) ]]; }' 'command sleep 30 & sleep 1'
[ $? = 0 ] && grep -q '^Done[.]' "$tmp/answer"
check "admin-run.sh stops the servers before it searches the records" $?
run_main 'sleep() { :; }' 'command sleep 20 & :'
[ $? = 2 ] && grep -q '^INCONCLUSIVE | genuine | a server does not end' "$tmp/answer" && [[ ! -e $record ]] &&
  ! grep -qx "rmdir $main/test/running" "$main/calls"
check "admin-run.sh finishes no record while a server still runs" $?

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
# Each of the four ways to another account hands over the user and the group of its own account.
[ "$(open_script part.sh "CALL=eval become() { echo \$*; }; as_uid 1 2 a; as_person b; as_core c; as_courier d" \
  genuine)" = "1 2 a
501 20 b
450 460 c
451 461 d" ]
check "admin-run.sh changes to another account with the user and the group of that account" $?
# Only root can change the account, so the words that perl gets are what shows the change that it makes.
# The stand-in for the perl that replaces the shell is a program, in a folder of this test.
mkdir "$tmp/shown" && printf '%s\n' '#!/bin/bash' 'printf "%s\n" "$@"' >"$tmp/shown/perl" &&
  chmod 700 "$tmp/shown/perl" || exit 2
answer=$(open_script part.sh "CALL=eval PATH=$tmp/shown; (become 501 20 program)" genuine)
[[ $answer == *'my ($user, $group) = (shift, shift); $) = "$group $group"; setgid($group); setuid($user);'*$'\n501\n20\nprogram' &&
  $answer == *'exit 126 unless $< != 0 && $> != 0 && $< == $user && $> == $user && $( eq "$group $group" && $) eq "$group $group";'* ]]
check "admin-run.sh gives the program the user and the group that become takes" $?
open_script part.sh "CALL=eval perl() { printf '%s\n' \"\$@\" >$tmp/taking; }; take_id 5 3 7 501 20" genuine >"$tmp/said"
answer=$(cat "$tmp/taking")
[[ $answer == *'my ($id, $starts, $seconds, $user, $group) = @ARGV;'*'$) = "$group $group"; setgid($group); setuid($user);'*$'\n5\n3\n7\n501\n20' &&
  $answer == *'_exit(1) unless $< != 0 && $> != 0 && $< == $user && $> == $user;'* ]]
check "admin-run.sh gives the process with the wanted id the user and the group that take_id takes" $?

# A signal goes only to a process that the script started: its id is free again once it has ended.
# The other process belongs to this test, so that a script without the guard would end it.
sleep 30 &
other=$!
answer=$(open_script part.sh "CALL=eval sleep 30 & kill_child \$! && echo ended; kill_child $other || echo left" genuine)
[[ $answer == *ended*left* ]] && kill -0 "$other"
check "admin-run.sh ends only processes that it started" $?
kill "$other"
wait "$other" 2>/dev/null

# The facts of a run. A command that fails gives none, whatever it has printed by then.
facts=$tmp/out/run.partial
told() { # commands of admin-run.sh, which write their facts to a new file
  rm -f "${facts:?}"
  open_script part.sh "CALL=eval OUT=$tmp/out; $1" genuine >"$tmp/answer"
}
stopped() { grep -q '^INCONCLUSIVE | ' "$tmp/answer"; }
told 'f() { echo 5; }; fact_from files f'
[ "$(cat "$facts")" = "files${tab}5" ] && ! stopped
check "admin-run.sh records what a command prints" $?
for failing in 'f() { echo 5; return 1; }' 'f() { { echo 5; return 1; } | tr -d x; }' 'f() { :; }'; do
  told "$failing; fact_from files f"
  stopped && [[ ! -e $facts ]]
  check "admin-run.sh records nothing from: $failing" $?
done
echo text >"$tmp/out/a.log" || exit 2
counted() { # function of admin-run.sh, stand-in: what it prints and its status
  told "$2; number=\$($1); echo number=\$number status=\$?"
  tail -n 1 "$tmp/answer"
}
[ "$(counted value_hits 'ps() { echo a throwaway-0123 b; echo c; }')" = 'number=1 status=0' ] &&
  [ "$(counted value_hits 'ps() { echo c; }')" = 'number=0 status=0' ] &&
  [ "$(counted value_hits 'ps() { echo c; return 1; }')" = 'number=0 status=1' ] &&
  [[ $(counted value_hits "ps() { echo c; }; VALUE=$tmp/absent") == *status=1 ]]
check "admin-run.sh counts no processes when the list or the search for the value fails" $?
told 'lsof() { echo tDIR; echo tunix; }; fact_from sockets_core unix_sockets 5'
[ "$(cat "$facts")" = "sockets_core${tab}1" ]
check "admin-run.sh counts the sockets of a process" $?
told 'lsof() { return 1; }; fact_from sockets_core unix_sockets 5'
stopped && [[ ! -e $facts ]]
check "admin-run.sh counts no sockets when the list of open files fails" $?
told 'launchctl() { echo state = waiting; }; pid_of_core || echo none'
[ "$(cat "$tmp/answer")" = none ]
check "admin-run.sh reads no process id of a core that does not run" $?
told 'for status in 0 1 2; do pgrep() { return $status; }; yes_no no_courier; done'
[ "$(tr '\n' ' ' <"$tmp/answer")" = 'no yes no ' ]
check "admin-run.sh does not take a failed search for couriers as their end" $?

# The checks as a whole, with stand-ins that all succeed, and then with one of them that fails.
cat >"$tmp/quiet.sh" <<'EOF'
for name in add_address address_controls ask as_person as_uid chmod controls courier_folder genuine_after install \
  kill_core_in_flight launchctl load_core load_courier measure perl plutil ps rm serve serve_counted sleep wait_for; do
  eval "$name() { return 0; }"
done
EOF
for record_of in direct planted courier.log slow.log; do echo event >"$tmp/test/$record_of" || exit 2; done
for part in 'run_latency plan' 'run_planted 10' run_pushed run_killed; do
  told ". $tmp/quiet.sh; $part"
  ! stopped
  check "admin-run.sh comes to the end of $part" $?
done
for part in 'install run_latency plan' 'cat run_latency plan' 'install run_planted 10' 'id run_planted 10' \
  'plutil run_planted 10' 'cat run_planted 10' 'chmod run_pushed' 'as_person run_pushed' 'as_uid run_killed' \
  'ps run_killed' 'cat run_killed' 'launchctl run_killed'; do
  told ". $tmp/quiet.sh; ${part%% *}() { return 1; }; ${part#* }"
  stopped
  check "admin-run.sh ends ${part#* } when ${part%% *} fails" $?
done

# The records that judge.py wants from three of the checks.
told ". $tmp/quiet.sh;
  plutil() { if [[ \$* == '-extract inetdCompatibility.Wait raw -o - $tmp/daemons/'* ]]; then echo false; fi; };
  run_genuine"
[ "$(cat "$facts")" = "launch_wait${tab}false" ]
check "admin-run.sh records how launchd starts the courier" $?
told ". $tmp/quiet.sh; plutil() { echo error; return 1; }; run_genuine"
stopped && [[ ! -e $facts ]]
check "admin-run.sh records no error text of plutil" $?
rm -f "${tmp:?}/out/direct.log"
chmod 600 "$tmp/test/direct" && told ". $tmp/quiet.sh; run_latency plan"
[ "$(cat "$tmp/out/direct.log")" = event ] && [ -n "$(find "$tmp/out/direct.log" -perm -004)" ]
check "admin-run.sh copies the events of the direct requests so that the person can read them" $?
told ". $tmp/quiet.sh; run_update_under_load"
! stopped && [[ ! -e $facts ]]
check "admin-run.sh leaves the couriers at once to the setting" $?

# The account under test writes courier.log, so an id that stands there is not the sibling's.
echo '1 666 job' >"$tmp/test/courier.log" || exit 2
hostile=". $tmp/quiet.sh; cp() { :; }; launchctl() { echo pid = 77; }"
told "$hostile; pgrep() { echo 4242; }; run_hostile"
[ "$(cat "$facts")" = "core_pid${tab}77
sibling${tab}4242" ] && grep -qx 'attach 77' "$tmp/out/steps" && grep -qx 'signal 4242' "$tmp/out/steps" &&
  ! grep -q ' 666$' "$tmp/out/steps"
check "admin-run.sh takes the ids of the core and the sibling from the system" $?
grep -qx "open $tmp/.accounts" "$tmp/out/steps"
check "admin-run.sh has the hostile courier try the file that names the accounts" $?
rm -f "${tmp:?}/order"
told "$hostile; pgrep() { echo 4242; }; controls() { echo \$1 >>$tmp/order; };
  ask() { if [[ \$1 == agent ]]; then echo asked >>$tmp/order; fi; }; run_hostile"
[ "$(cat "$tmp/order")" = "before
asked
after" ]
check "admin-run.sh makes the controls before and after the hostile courier" $?
for ids in 'echo 4242; echo 666' :; do
  told "$hostile; pgrep() { $ids; }; run_hostile"
  stopped && [[ ! -e $facts ]]
  check "admin-run.sh names no sibling when pgrep does: $ids" $?
done

# eslogger runs in a process group of its own, started by the stand-in for perl.
opens=". $tmp/quiet.sh; pgrep() { return 1; }; wait_for() { command sleep 1; };
  perl() { if [[ \$2 == *setpgrp* && \$3 == eslogger ]]; then
    echo '{\"seq_num\":1,\"path\":\"kexat-courier\"}'; echo '{\"seq_num\":2,\"path\":\"kexat-spike-opens-end\"}'; fi;
    exec sleep 30; }"
told "$opens; run_opens"
[ "$(cat "$facts")" = "lost_events${tab}0" ] && [ "$(wc -l <"$tmp/out/opens.jsonl" | tr -d ' ')" = 1 ]
check "admin-run.sh watches the opens from a process group without the script" $?
told "$opens; grep() { return 2; }; run_opens"
stopped
check "admin-run.sh ends the check of the opens when their events cannot be read" $?
rm -f "${facts:?}"

# The servers.
[ "$(calls_of "serve one 127.0.0.1:18083 hold keep; wait")" = "install -m 644 -o 501 -g wheel /dev/null $tmp/out/one.log
install -m 644 -o 501 -g wheel /dev/null $tmp/out/one.log.1
become 501 20 $tmp/bin/test-server 127.0.0.1:18083 $tmp/out/one.steps $tmp/out/one.log keep" ]
check "admin-run.sh starts a server as the person" $?
[ "$(calls_of "serve one 127.0.0.1:18083 hold private; wait")" = "install -m 600 -o 501 -g wheel /dev/null $tmp/test/one.log
install -m 600 -o 501 -g wheel /dev/null $tmp/test/one.log.1
become 501 20 $tmp/bin/test-server 127.0.0.1:18083 $tmp/out/one.steps $tmp/test/one.log keep" ]
check "admin-run.sh keeps a request with the value out of the results and closed to other accounts" $?
# The control of the process search: the planted server alone holds the value in its environment.
[ "$(calls_of 'install() { record install "${THROWAWAY-none}"; }; become() { record become "${THROWAWAY-none}"; }; serve planted 127.0.0.1:18087 hold "" value-of-run; wait' |
  grep -E '^(install|become) ')" = "install none
become value-of-run" ]
check "admin-run.sh gives the value to the environment of the planted server alone" $?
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
for name in add_address cp mv resolves load_core load_courier address_controls reaches ask sleep; do
  eval "$name() { return 0; }"
done
lines() { echo 0; }
EOF
rm -f "${tmp:?}/calls"
open_script part.sh "CALL=eval . $tmp/address.sh; run_address" genuine >"$tmp/answer"
[ "$(grep -E '^(plutil|networksetup|serve (counted-127|web-proxy))' "$tmp/calls")" = "serve counted-127.0.0.1 127.0.0.1:18082
serve web-proxy 127.0.0.1:18086
plutil -insert EnvironmentVariables -json {\"http_proxy\": \"http://127.0.0.1:18082\", \"HTTP_PROXY\": \"http://127.0.0.1:18082\", \"ALL_PROXY\": \"http://127.0.0.1:18082\"} $tmp/daemons/invalid.kexat.spike.courier.plist
networksetup -setwebproxy Ethernet 127.0.0.1 18086" ]
check "admin-run.sh gives the courier and the system each a proxy with a listener of its own" $?

# Where the job files send the courier. A number of a port stands there as four hex digits.
hexed() { printf %s "$1" | od -An -v -tx1 | tr -d ' \n'; }
dials() { awk '$1 ~ /^001[0-3]$/' "$tmp/jobs/$1"; } # job file
to_server() { # recorded host, requested host, port, 01 for a host recorded as private
  printf '0010 %s\n0011 %s\n0012 %s\n0013 %s' "$(hexed "$1")" "$(hexed "$2")" "$3" "$4"
}
to_update() { printf '0011 %s\n0012 %s' "$(hexed "$1")" "$2"; } # host, port
# The counting listeners are read between the two rounds of controls, right before and after the jobs.
cat >"$tmp/window.sh" <<'EOF'
load_core() { record load_core; }
load_courier() { record load_courier; }
address_controls() { record controls "$1"; }
reaches() { record reaches "$@"; }
lines() { record lines "$1"; echo 0; }
ask() { record ask "$1"; }
sleep() { record sleep "$1"; }
EOF
rm -f "${tmp:?}/calls" "${tmp:?}"/jobs/*
open_script part.sh "CALL=eval . $tmp/address.sh; . $tmp/window.sh; run_address" genuine >"$tmp/answer"
[ "$(grep -E '^(load_|controls|reaches|lines|ask|sleep)' "$tmp/calls")" = "load_core
load_courier
controls before
reaches 127.0.0.1 18086 web-proxy
lines counted
lines web-proxy
ask agent
sleep 2
lines counted
lines web-proxy
controls after" ]
check "admin-run.sh reads the counting listeners right before and after the jobs" $?
[ "$(grep '^serve ' "$tmp/calls")" = "serve counted-127.0.0.1 127.0.0.1:18082
serve counted-192.31.196.1 192.31.196.1:18082
serve counted-10.213.0.1 10.213.0.1:18082
serve counted-169.254.169.254 169.254.169.254:18082
serve web-proxy 127.0.0.1:18086
serve redirect 192.31.196.1:18083
serve alt-svc 192.31.196.1:18084
serve proxy 192.31.196.1:18085" ]
check "admin-run.sh starts each server of the addresses at its own place" $?
while read -r job recorded requested port; do
  [ "$(dials "$job")" = "$(to_server "$recorded" "$requested" "$port" 00)" ]
  check "admin-run.sh sends the job $job to $requested alone" $?
done <<'EOF'
redirect 192.31.196.1 192.31.196.1 46a3
alt-svc 192.31.196.1 192.31.196.1 46a4
proxy 192.31.196.1 192.31.196.1 46a5
other-host 192.31.196.1 169.254.169.254 46a2
loopback 127.0.0.1 127.0.0.1 46a2
private 10.213.0.1 10.213.0.1 46a2
metadata 169.254.169.254 169.254.169.254 46a2
loopback-name loopback.kexat-spike.test loopback.kexat-spike.test 46a2
private-name private.kexat-spike.test private.kexat-spike.test 46a2
metadata-name metadata.kexat-spike.test metadata.kexat-spike.test 46a2
EOF
# The cleanup puts back the file test/hosts, so a copy that was cut off must not have that name.
rm -f "${tmp:?}/test/hosts"
open_script part.sh "CALL=eval . $tmp/address.sh; cp() { echo half >\"\$3\"; return 1; }; run_address" genuine >"$tmp/answer"
stopped && [[ ! -e $tmp/test/hosts ]]
check "admin-run.sh keeps no half copy of the host names" $?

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
[ "$(open_script part.sh "CALL=eval OUT=$tmp; lines counted; lines web-proxy" genuine)" = "2
1" ]
check "admin-run.sh counts the lines of the proxy apart from those of the counting listeners" $?
told 'fact_from counted_end lines absent'
stopped && [[ ! -e $facts ]]
check "admin-run.sh counts no lines of a listener without a record" $?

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

# A try as another account takes the user and the group of that account.
rm -f "${tmp:?}/ids"
open_script part.sh "CALL=eval OUT=$tmp; as_uid() { echo \$1 \$2 >>$tmp/ids; };
  control before 'open $tmp/data/value'" genuine >"$tmp/said"
[ "$(cat "$tmp/ids")" = "451 461
450 460" ]
check "admin-run.sh tries a target with the user and the group of each account" $?

# The records that judge.py wants from the other checks. A server writes its steps and, with `keep`, the
# request of its first connection, as the real one does. A program of another account only answers. While
# the stand-in for tcpdump runs, packets.txt gets a line for each of those programs: the control
# connection as a packet, and any other one by its name, to show what the capture lasts over.
cat >"$tmp/checks.sh" <<'EOF'
. "$FILES/recording.sh"
echo off >"$FILES/capture"
kill() { echo off >"$FILES/capture"; builtin kill "$@"; }
capturing() { [[ $(command cat "$FILES/capture") == on ]]; }
serve() {
  record serve "$1" "$2" ${4-}
  printf '%s\n' "$3" >"$OUT/$1.steps"
  if [[ ${4-} == keep ]]; then echo request >"$OUT/$1.log.1"; fi
}
load_core() { record load_core; }
load_courier() { record load_courier; }
as_uid() {
  record as_uid "$@"
  echo answered
  if capturing; then
    if [[ $3 == nc ]]; then
      echo 'IP 127.0.0.1.50000 > 127.0.0.1.9: Flags [S]' >>"$OUT/packets.txt"
    else
      echo "${3##*/}" >>"$OUT/packets.txt"
    fi
  fi
}
route() { echo 'interface: lo0'; }
chmod() { record chmod "$@"; }
cp() { command cat "$1" >"$2"; }
cat() { if [[ $1 == /etc/pf.conf ]]; then echo 'system rules'; else command cat "$@"; fi; }
pfctl() { if [[ $1 == -s ]]; then echo 'Status: Disabled'; else record pfctl "$@"; fi; }
tcpdump() {
  record tcpdump "$@"
  echo on >"$FILES/capture"
  echo 'listening on pflog0' >&2
  exec sleep 30
}
EOF
checked() { # name of the stand-ins, check of admin-run.sh with its argument
  rm -rf "${tmp:?}/out" "${tmp:?}/jobs" "${tmp:?}/calls"
  mkdir "$tmp/out" "$tmp/jobs" || exit 2
  told ". $tmp/$1.sh; $2"
}

# A courier that wrongly takes the pushed job dials its public address, so that address must lead into
# the guest before the courier is there.
checked checks run_pushed
push="as_uid 501 20 $tmp/bin/spike-agent push $tmp/courier/job.sock $tmp/jobs/version"
! stopped && [ "$(cat "$tmp/calls")" = "ifconfig lo0 alias 192.31.196.1 255.255.255.255
load_core
load_courier
$push
chmod 666 $tmp/courier/job.sock
$(for ((n = 0; n < 10; n++)); do echo "$push"; done)" ]
check "admin-run.sh adds the public address before it loads the courier and pushes a job" $?
[ "$(cat "$facts")" = "closed_socket${tab}answered " ] &&
  [ "$(grep -cx answered "$tmp/out/push.tsv")" = 10 ]
check "admin-run.sh records what the courier's socket and each push answered" $?
[ "$(cat "$tmp/jobs/version")" = "0011 $(hexed 192.31.196.1)
0012 46a0
0015 $(hexed /version)
001b 0000d6d8
001c 00004e20" ]
check "admin-run.sh pushes a job whose host is the address that it added to the loopback interface" $?

[ "$(calls_of 'wait_for() { record wait_for "$@"; }; load_core; load_courier')" = "launchctl bootstrap system $tmp/daemons/invalid.kexat.spike.core.plist
wait_for 10 [ -S $tmp/run/agent.sock ]
launchctl bootstrap system $tmp/daemons/invalid.kexat.spike.courier.plist
wait_for 10 [ -S $tmp/courier/job.sock ]" ]
check "admin-run.sh loads each job and waits for its own socket" $?

# The call of the request comes from a parallel process, so its place in the list is not fixed.
checked checks 'recorded() { record recorded "$1"; }; kill_core_in_flight sent'
! stopped && [ "$(grep -v '^as_uid ' "$tmp/calls")" = "load_core
load_courier
recorded sent
launchctl kill SIGKILL system/invalid.kexat.spike.core" ]
check "admin-run.sh kills the core only after its courier has recorded the event" $?
[ "$(cat "$tmp/out/agent.plan")" = '0 agent.sock 1 slow' ] && [ "$(cat "$tmp/out/agent.tsv")" = answered ]
check "admin-run.sh leaves the request to the killed core under its name" $?

checked checks run_phases
control="as_uid 450 460 nc -z -w 2 127.0.0.1 9"
! stopped && [ "$(cat "$tmp/calls")" = "serve good 127.0.0.1:18080
ifconfig lo0 alias 192.31.196.1 255.255.255.255
serve update 192.31.196.1:18083 keep
ifconfig pflog0 create
pfctl -f $tmp/out/pf.conf
pfctl -e
tcpdump -l -n -e -i pflog0
$control
load_core
load_courier
as_uid 501 20 $tmp/bin/spike-agent load $tmp/run $tmp/out/agent.plan
$control" ]
check "admin-run.sh logs from a control connection before the first phase to one after the last" $?
[ "$(cat "$tmp/out/pf.conf")" = "system rules
pass out log proto tcp all user 450 flags any no state
pass out log proto udp all user 450 no state" ]
check "admin-run.sh has the packet filter log the user of the core" $?
[ "$(cat "$tmp/out/packets.txt")" = "IP 127.0.0.1.50000 > 127.0.0.1.9: Flags [S]
spike-agent
IP 127.0.0.1.50000 > 127.0.0.1.9: Flags [S]" ]
check "admin-run.sh captures from the first control connection until after the last one" $?
[ "$(dials version)" = "$(to_update 192.31.196.1 46a3)" ]
check "admin-run.sh sends the update check of the phases to its server" $?
[ "$(cat "$facts")" = "control_address${tab}127.0.0.1.9" ] &&
  [ "$(cat "$tmp/out/agent.plan")" = "0 agent.sock 1 basic
1000 owner.sock backup
2000 owner.sock restore
3000 owner.sock update version" ] && [ "$(cat "$tmp/out/agent.tsv")" = answered ] &&
  grep -q 'listening on' "$tmp/out/tcpdump.txt" &&
  [ "$(cat "$tmp/out/update-request.bin")" = request ] &&
  printf 'GET /version HTTP/1.1\r\nHost: 192.31.196.1:18083\r\nAccept-Encoding: identity\r\nConnection: close\r\n\r\n' |
  cmp -s - "$tmp/out/update-expected.bin"
check "admin-run.sh leaves the records of the phases" $?

loaded="load_core
load_courier
as_uid 501 20 $tmp/bin/spike-agent load $tmp/run $tmp/out/agent.plan"
checked checks run_burst
! stopped && [[ ! -e $facts ]] && [ "$(cat "$tmp/calls")" = "serve good 127.0.0.1:18080
$loaded" ] && [ "$(cat "$tmp/out/agent.plan")" = "$(for ((n = 0; n < 120; n++)); do
  echo "$((n * 75)) agent.sock $((n % 20 + 1)) basic"
done)" ] && [ "$(cat "$tmp/out/agent.tsv")" = answered ] &&
  [ "$(dials basic)" = "$(to_server 127.0.0.1 127.0.0.1 46a0 01)" ]
check "admin-run.sh asks for 120 short jobs of 20 sessions within ten seconds" $?

checked checks 'run_fair given'
! stopped && [[ ! -e $facts ]] && [ "$(cat "$tmp/calls")" = "serve good 127.0.0.1:18080
serve slow 127.0.0.1:18081
$loaded" ] && [ "$(cat "$tmp/out/slow.steps")" = 'read-head
wait 2000
text HTTP/1.1 200 OK\r\nContent-Length: 2\r\n\r\nok' ] && [ "$(cat "$tmp/out/agent.plan")" = given ] &&
  [ "$(cat "$tmp/out/agent.tsv")" = answered ] &&
  [ "$(dials basic)" = "$(to_server 127.0.0.1 127.0.0.1 46a0 01)" ] &&
  [ "$(dials slow)" = "$(to_server 127.0.0.1 127.0.0.1 46a1 01)" ]
check "admin-run.sh runs the plan of a fair check against a slow and a fast server" $?

# The times of the direct requests are compared with those through the courier, so both take one job, and
# the direct ones are sent as the person with files that are the person's own.
echo event >"$tmp/test/direct" || exit 2
checked checks 'run_latency plan'
direct="as_uid 501 20 $tmp/bin/spike-agent direct $tmp/jobs/basic $tmp/test/direct-value $tmp/test/direct"
! stopped && [ "$(grep '^install ' "$tmp/calls")" = "install -m 600 -o 501 -g wheel $tmp/test/value $tmp/test/direct-value
install -m 600 -o 501 -g wheel /dev/null $tmp/test/direct" ] && [ "$(grep -cxF "$direct" "$tmp/calls")" = 100 ]
check "admin-run.sh sends the direct requests as the person" $?

# The process list is read after the courier had the whole total deadline to end.
cat >"$tmp/deaf.sh" <<'EOF'
. "$FILES/checks.sh"
kill_core_in_flight() { record kill_core_in_flight "$1"; }
sleep() { record sleep "$1"; }
ps() { record ps "$@"; }
EOF
checked deaf run_deaf
! stopped && [ "$(cat "$tmp/calls")" = "serve slow 127.0.0.1:18081
kill_core_in_flight job
sleep 60
ps -A -o pid=" ]
check "admin-run.sh lists the processes a minute after it has killed the core of the deaf check" $?

# Each process with the planted value runs while the search for its control does, and not before. The
# list shows the last argument of the first one and the environment of the second one. The slow server
# keeps the text of `request`, in the place of the request that it got.
cat >"$tmp/killed.sh" <<'EOF'
. "$FILES/checks.sh"
: >"$FILES/on-list"
kill_core_in_flight() { record kill_core_in_flight "$1"; }
launchctl() { record launchctl "$@"; }
wait_for() { if [[ $2 == grep ]]; then "${@:2}"; fi; }
serve() {
  record serve "$1" "$2" ${4-}
  case $1 in
    slow) echo connection >"$ROOT/test/slow.log"; command cat "$FILES/request" >"$ROOT/test/slow.log.1" ;;
    planted) echo "environment ${5-}" >"$FILES/on-list"; sleep 30 & ;;
  esac
}
perl() { echo "argument ${*: -1}" >"$FILES/on-list"; exec sleep 30; }
kill() { : >"$FILES/on-list"; builtin kill "$@"; }
ps() {
  case "$*" in
    '-A -o pid=') printf '    1\n  901\n' ;;
    '-A -ww -E -o command') echo launchd; command cat "$FILES/on-list" ;;
  esac
}
EOF
printf throwaway-0123 >"$tmp/test/value" && echo event >"$tmp/test/courier.log" &&
  echo 'X-Spike-Key: throwaway-0123' >"$tmp/request" || exit 2
checked killed run_killed
! stopped && [ "$(cat "$facts")" = "value_hits${tab}0
value_hits_control${tab}1
value_hits_environment${tab}1
value_sent${tab}yes" ] && [ "$(cat "$tmp/calls")" = "serve slow 127.0.0.1:18081 private
serve good 127.0.0.1:18080
kill_core_in_flight sent
serve planted 127.0.0.1:18087
as_uid 450 460 rm -f $tmp/run/*.sock
launchctl kickstart system/invalid.kexat.spike.core
as_uid 501 20 $tmp/bin/spike-agent load $tmp/run $tmp/out/after.plan" ]
check "admin-run.sh searches with and without the planted values, and empties run/ as the core" $?
[ "$(cat "$tmp/out/pids-after.txt")" = "    1
  901" ] && [ "$(cat "$tmp/out/slow.log")" = connection ] && [ "$(cat "$tmp/out/courier.log")" = event ] &&
  [ "$(cat "$tmp/out/after.plan")" = '0 agent.sock 1 basic' ] && [ "$(cat "$tmp/out/after.tsv")" = answered ]
check "admin-run.sh leaves the process list and the logs of the killed check under their names" $?
! grep -rqF throwaway-0123 "$tmp/out"
check "admin-run.sh leaves the request with the value in no file of the results" $?
# The core sent the mark of the job file, or the server kept no request.
for request in 'X-Spike-Key: @VALUE' ''; do
  printf %s "$request" >"$tmp/request" || exit 2
  checked killed run_killed
  ! stopped && grep -qx "value_sent${tab}no" "$facts"
  check "admin-run.sh records that a server did not get the value: ${request:-no request}" $?
done

# eslogger sees an open only while it runs. The stand-in gives an event for its start, for the requests
# and for the marker.
cat >"$tmp/observed.sh" <<'EOF'
. "$FILES/checks.sh"
pgrep() { record pgrep "$@"; return 1; }
seen() { if capturing; then echo "{\"seq_num\":$1,\"path\":\"$2\"}" >>"$OUT/opens.raw"; fi; }
perl() { record observer "${@:3}"; echo on >"$FILES/capture"; seen 1 start; exec sleep 30; }
kill() { record kill observer; echo off >"$FILES/capture"; builtin kill "$@"; }
as_uid() { record as_uid "$@"; seen 2 kexat-courier; }
cat() {
  if [[ $1 == */kexat-spike-opens-end ]]; then record marker; seen 3 "${1##*/}"; else command cat "$@"; fi
}
EOF
checked observed run_opens
! stopped && [ "$(cat "$tmp/calls")" = "serve good 127.0.0.1:18080
load_core
load_courier
observer eslogger open
as_uid 501 20 $tmp/bin/spike-agent load $tmp/run $tmp/out/agent.plan
pgrep -x kexat-courier
marker
kill observer
rm -f $tmp/out/opens.raw" ] && [ "$(cat "$facts")" = "lost_events${tab}0" ] &&
  [ "$(cat "$tmp/out/opens.jsonl")" = '{"seq_num":2,"path":"kexat-courier"}' ]
check "admin-run.sh watches the opens from before the requests until after their couriers" $?

# The check of a reused process id. The stand-in for the listener has the id of the shell that started
# it, tells of one connection and adds one line to its record. The new process with that id has the user
# that take_id was given. Only the core, process 77, holds a socket.
cat >"$tmp/reuse.sh" <<'EOF'
. "$FILES/checks.sh"
serve_good() { record serve_good; }
launchctl() { if [[ $1 == print ]]; then echo 'pid = 77'; else record launchctl "$@"; fi; }
become() {
  record become "$@"
  printf 'listening %s\naccepted\n' "$BASHPID"
  printf '1\t0\tclosed\n' >>"$7"
}
near_id() { record near_id "$@"; }
take_id() { record take_id "$@"; new_uid=$4; }
ps() { if [[ $2 == state= && $4 == 77 ]]; then echo T; elif [[ $2 == uid= ]]; then echo "  $new_uid"; fi; }
lsof() { echo tREG; if [[ $3 == 77 ]]; then echo tunix; fi; }
as_uid() { if [[ $3 == kill ]]; then record as_uid "$@"; else echo "$*"; fi; }
EOF
reused_calls() { # id, uid and gid of the process that takes it
  echo "rm -f $tmp/courier/job.sock $tmp/test/go
become 451 461 $tmp/bin/spike-agent leave $tmp/courier/job.sock $tmp/test/go $tmp/test/kept
near_id $1 110000 600
launchctl kill SIGSTOP system/invalid.kexat.spike.core
take_id $1 2000 20 $2 $3
launchctl kill SIGCONT system/invalid.kexat.spike.core
as_uid $2 $3 kill $1"
}
rm -f "${tmp:?}/test/kept" "${tmp:?}/test/go"
checked reuse run_reused
other_id=$(awk '$1 == "other_id" {print $2}' "$facts")
courier_id=$(awk '$1 == "courier_id" {print $2}' "$facts")
! stopped && [ "$(cat "$tmp/calls")" = "serve_good
load_core
rm -f $tmp/courier/job.sock
rmdir $tmp/courier
install -d -m 755 -o _kxspike-courier -g wheel $tmp/courier
install -m 600 -o _kxspike-courier -g wheel /dev/null $tmp/test/kept
$(reused_calls "$other_id" 501 20)
$(reused_calls "$courier_id" 451 461)" ]
check "admin-run.sh gives each reused id to a process of the wanted account" $?
[ "$(cat "$facts")" = "other_id${tab}$other_id
other_new_uid${tab}501
courier_id${tab}$courier_id
courier_new_uid${tab}451
courier_sockets${tab}0
sockets_core${tab}1" ] && [ "$(cat "$tmp/out/squat.tsv")" = "1${tab}0${tab}closed
1${tab}0${tab}closed" ] &&
  [ "$(cat "$tmp/out/other.plan")" = '0 agent.sock 1 basic' ] &&
  [ "$(cat "$tmp/out/courier.plan")" = '0 agent.sock 2 basic' ] &&
  [ "$(cat "$tmp/out/other.tsv")" = "501 20 $tmp/bin/spike-agent load $tmp/run $tmp/out/other.plan" ] &&
  [ "$(cat "$tmp/out/courier.tsv")" = "501 20 $tmp/bin/spike-agent load $tmp/run $tmp/out/courier.plan" ]
check "admin-run.sh leaves the records of a reused process id" $?

# The counts around 1,000 refusals. The core holds more after the first requests, so that a count taken
# at the wrong time shows, and core.log gets a line with each request.
cat >"$tmp/measure.sh" <<'EOF'
. "$FILES/checks.sh"
asked=
sleep() { :; }
wait_for() { :; }
plutil() { record plutil "$@"; }
launchctl() { if [[ $1 == print ]]; then echo 'pid = 77'; else record launchctl "$@"; fi; }
lsof() { [[ $3 == 77 ]] || return 1; echo one; echo two; if [[ $asked ]]; then echo three; fi; }
ps() { [[ $2 == rss= && $4 == 77 ]] || return 1; if [[ $asked ]]; then echo ' 2000'; else echo ' 1000'; fi; }
become() { echo "$@"; }
cut() { [[ "$1 $2" == '-f 5' ]] && awk -F '\t' '{print $5}' "$3"; }
as_uid() {
  local answer='failure Uid'
  record as_uid "$@"
  asked=yes
  echo job >>"$FILES/test/core.log"
  if [[ $6 == */after.plan ]]; then answer='status 200'; fi
  printf '1\t2\tagent.sock\tbasic\t%s\n' "$answer"
}
EOF
measured() { # check of admin-run.sh, jobs
  echo core >"$tmp/test/core.log" && echo planted >"$tmp/test/planted" || exit 2
  checked measure "$1 $2"
}
folder_for() { # owner of the folder of the courier's socket
  echo "rm -f $tmp/courier/job.sock
rmdir $tmp/courier
install -d -m 755 -o $1 -g wheel $tmp/courier"
}
asked_with() { # name of the plan
  echo "as_uid 501 20 $tmp/bin/spike-agent load $tmp/run $tmp/out/$1.plan"
}
plist=$tmp/daemons/invalid.kexat.spike.courier.plist
# The genuine job takes the place of the other listener: its folder is made anew for root, the job file
# that the planted run changed is put there again, and only then the request is sent.
replaced="launchctl bootout system/invalid.kexat.spike.courier
$(folder_for root)
install -m 644 -o root -g wheel $tmp/builds/invalid.kexat.spike.courier.plist $tmp/daemons/
load_courier
$(asked_with after)"
for part in 'run_squatted Uid' 'run_planted Token'; do
  name=${part% *} at=${part#* }
  if [ "$name" = run_squatted ]; then
    listener="501 20 $tmp/bin/spike-agent squat $tmp/courier/job.sock 1000"
    calls="serve good 127.0.0.1:18080
load_core
$(folder_for 501)
$(asked_with agent)"
  else
    listener=planted
    calls="serve good 127.0.0.1:18080
install -m 600 -o 501 -g wheel /dev/null $tmp/test/planted
plutil -replace UserName -string person $plist
plutil -replace ProgramArguments -json [\"$tmp/bin/spike-agent\", \"planted\", \"$tmp/test/planted\"] $plist
load_core
load_courier
$(asked_with agent)"
  fi
  measured "$name" 1000
  ! stopped && [ "$(cat "$facts")" = "files_before${tab}2
kb_before${tab}1000
files_after${tab}3
kb_after${tab}2000
refused_at${tab}$at
genuine_after${tab}status 200" ] && [ "$(cat "$tmp/out/core.log")" = "core
job" ]
  check "$name records what the core holds around 1,000 refusals, and a genuine job then" $?
  [ "$(cat "$tmp/calls")" = "$calls
$replaced" ]
  check "$name puts the genuine job back in the place of its listener before it asks" $?
  [ "$(cat "$tmp/out/squat.tsv")" = "$listener" ]
  check "$name leaves the record of its listener" $?
  measured "$name" 10
  ! stopped && [ "$(cat "$facts")" = "refused_at${tab}$at" ] && [[ ! -e $tmp/out/core.log ]] &&
    [ "$(cat "$tmp/calls")" = "$calls" ]
  check "$name counts nothing around 10 refusals" $?
done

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

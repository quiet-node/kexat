#!/bin/bash
# Checks run.sh and the two administrator scripts, as an ordinary user, in a temporary folder. It runs copies of them that find only stub
# programs and a few harmless system tools, and whose folders lie in the temporary folder.
# It plants no canary, reads no disk, does not start canary.c and needs no guest: ./test-scripts.sh
# Where it may run: experiments/README.md (PRD PD-98 and PD-152).
# shellcheck disable=SC2016,SC2319 # quoted patterns are literal; $? is the status of the test just above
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

stub() { # path, body
    printf '#!/bin/sh\n%s\n' "$2" >"$1"
    chmod +x "$1"
}

export CALLS="$tmp/calls" CANARY="$tmp/canary" HOME="$tmp/home"
prepared="$HOME/kxspike-QA-S-5"
results="$tmp/db/kxspike-QA-S-5"
mkdir "$tmp/stubs" "$tmp/planted" "$tmp/copy" "$tmp/db" "$tmp/dev" "$HOME"

# The stubs describe a guest where nothing is wrong. A variable changes one answer.
# FAILS names the command of the program that fails.
stub "$CANARY" 'echo "canary $1" >>"$CALLS"
[ "$1" != "${FAILS:-}" ] || exit 2
case $1 in
keygen) echo masked >"$2" ;;
plant-log) echo "LOG_EVENTS 39" ;;
plant-swap) echo "SWAP_PROVEN ${PROVEN:-1}"; n=0; while [ -z "${SWAP_ENDS:-}" ] && [ -e "$CANARY" ] && [ "$n" -lt 60 ]; do /bin/sleep 1; n=$((n + 1)); done ;;
plant-files) printf "LIVE_OFFSET 1\nFREED_OFFSET 2\n" ;;
judge-*) /bin/cat; shift 2; echo "JUDGED $*" ;;
esac'
stub "$tmp/stubs/sysctl" 'echo "${GUEST:-1}"'
stub "$tmp/stubs/id" 'echo "${USER_ID:-0}"'
stub "$tmp/stubs/fdesetup" 'echo "FileVault is ${VAULT:-Off}."'
stub "$tmp/stubs/clang" 'echo clang >>"$CALLS"
for word; do [ "${before:-}" != -o ] || /bin/cp "$CANARY" "$word"; before=$word; done'
stub "$tmp/stubs/log" 'echo "log $1" >>"$CALLS"
if [ "$1" = show ]; then [ -n "${NO_EVENTS:-}" ] || echo "kxqa5 form raw"; exit; fi
[ -z "${NO_ARCHIVE:-}" ] || exit 1
for archive; do :; done
/bin/mkdir "$archive" && echo ARCHIVE >"$archive/part"
[ -z "${UNREADABLE:-}" ] || /bin/chmod 0 "$archive/part"
[ -z "${PLANT_LINK:-}" ] || for name in archive.bin log-scan.txt; do /bin/ln -s "$PLANT_LINK" "$HOME/kxspike-QA-S-5/$name"; done'
stub "$tmp/stubs/diskutil" '[ "${3:-}" != "${UNKNOWN_DISK:-none}" ] || exit 1
echo "$3"'
stub "$tmp/stubs/plutil" 'read -r disk || exit 1
case $2 in
WholeDisk) echo "${WHOLE:-true}" ;;
Content) echo "${CONTENT:-GUID_partition_scheme}" ;;
WritableMedia) echo "${WRITABLE:-false}" ;;
APFSPhysicalStores.*) echo disk0s2 ;;
ParentWholeDisk) echo "${BOOT:-disk0}" ;;
Snapshots) echo 0 ;;
esac'
for name in sw_vers csrutil codesign df sleep; do
    stub "$tmp/stubs/$name" :
done
for tool in /bin/cat /bin/mkdir /usr/bin/cksum /usr/bin/cut /usr/bin/dirname /usr/bin/find /usr/bin/grep /usr/bin/nohup /usr/bin/sed /usr/bin/tee; do
    ln -s "$tool" "$tmp/stubs/"
done
echo IMAGE >"$tmp/dev/rdisk4"

for script in run.sh admin-log.sh admin-scan-image.sh; do
    sed -e "s|^export PATH=/usr/bin:/bin:/usr/sbin:/sbin\$|export PATH='$tmp/stubs'|" -e 's|/usr/bin/log |log |' \
        -e "s|/private/var/db/|$tmp/db/|" -e "s|/dev/r|$tmp/dev/r|g" "$script" >"$tmp/copy/$script"
done

run() { # settings NAME=VALUE, script, arguments. Sets shown and status.
    local settings=()
    while [[ $1 == *=* ]]; do
        settings+=("$1")
        shift
    done
    local script=$1
    shift
    : >"$CALLS"
    shown=$(env PATH="$tmp/stubs" ${settings[@]+"${settings[@]}"} /bin/bash "$tmp/copy/$script" "$@" 2>&1 </dev/null)
    status=$?
}

refuses() { # description, whole output expected, then as for run. Nothing may be written or started before the refusal.
    local what=$1 text=$2 before
    shift 2
    before=$(find "$HOME" "$tmp/db" -ls)
    run "$@"
    [ "$status" = 1 ] && [ "$shown" = "$text" ] && [ ! -s "$CALLS" ] && [ "$(find "$HOME" "$tmp/db" -ls)" = "$before" ]
    check "$what" $?
}

# run.sh

for command in prepare plant-log plant-disk; do
    refuses "run.sh $command refuses to start outside a virtual machine" "REFUSED: this is not a virtual machine guest" GUEST=0 USER_ID=501 run.sh "$command"
    refuses "run.sh $command refuses to start as root" "REFUSED: run this as the guest user, not as root" USER_ID=0 run.sh "$command"
done
refuses "run.sh refuses an unknown command" "usage: run.sh prepare | plant-log | plant-disk" USER_ID=501 run.sh other

run USER_ID=501 VAULT=On run.sh prepare
[ "$status" = 2 ] && [[ $shown == *"INCONCLUSIVE: FileVault must be off"* ]] && [ ! -s "$CALLS" ]
check "run.sh prepare stops before it builds anything when FileVault is on" $?
rm -r "$prepared"
run USER_ID=501 FAILS=selftest run.sh prepare
[ "$status" = 2 ] && [[ $shown != *PREPARED* ]] && [ ! -e "$prepared/values.masked" ]
check "run.sh prepare stops when the self-test fails" $?
rm -r "$prepared"
run USER_ID=501 run.sh prepare
[ "$status" = 0 ] && [[ $shown == *"PREPARED in $prepared:"* ]] && [ -x "$prepared/canary" ] && [ -f "$prepared/values.masked" ]
check "run.sh prepare builds the program and the values" $?
refuses "run.sh prepare refuses a folder that exists" "mkdir: $prepared: File exists" USER_ID=501 run.sh prepare

tried="REFUSED: a log planting was already tried in this guest, and a scan cannot tell two tries apart; start again from a fresh guest"
run USER_ID=501 FAILS=plant-log run.sh plant-log
[ "$status" = 2 ]
check "run.sh plant-log fails when the program fails" $?
refuses "run.sh refuses a second log planting after a failed one, and does not say that the log was planted" "$tried" USER_ID=501 run.sh plant-log
rm "$prepared/plant-log.txt"
run USER_ID=501 run.sh plant-log
[ "$status" = 0 ] && [ "$(cat "$prepared/plant-log.txt")" = "LOG_EVENTS 39" ]
check "run.sh plants the log canaries once" $?
refuses "run.sh refuses to plant them a second time" "$tried" USER_ID=501 run.sh plant-log

hand_over() { # the first four numbers. Prints the line of five that admin-scan-image.sh accepts.
    local sum
    sum=$(cksum <"$prepared/values.masked" | cut -d ' ' -f 1)
    echo "$* $(printf '%s %s' "$*" "$sum" | cksum | cut -d ' ' -f 1)"
}

run USER_ID=501 run.sh plant-disk
[ "$status" = 0 ] && [[ $shown == *"HAND-OVER: $(hand_over 1 2 1 0)"$'\n'* ]]
check "run.sh plants the disk canaries and prints the hand-over line" $?
refuses "run.sh refuses a second disk planting" "REFUSED: a disk planting was already tried in this guest; start again from a fresh guest" USER_ID=501 run.sh plant-disk
rm "$prepared/swap.txt"
run USER_ID=501 UNKNOWN_DISK=-plist run.sh plant-disk # the third argument of the snapshot listing
[ "$status" = 0 ] && [[ $shown == *"HAND-OVER: $(hand_over 1 2 1 1)"$'\n'* ]]
check "run.sh counts a failed snapshot listing as one snapshot" $?
rm "$prepared/swap.txt"
run USER_ID=501 SWAP_ENDS=1 run.sh plant-disk
[ "$status" = 0 ] && [[ $shown == *"HAND-OVER: $(hand_over 1 2 0 0)"$'\n'* ]]
check "run.sh takes swap as not proven when the swap process has ended" $?
rm "$prepared/swap.txt"
run USER_ID=501 PROVEN=0 run.sh plant-disk
[ "$status" = 0 ] && [[ $shown == *"HAND-OVER: $(hand_over 1 2 0 0)"$'\n'* && $shown != *"has ended"* ]]
check "run.sh hands over that swap was not proven while the swap process still runs" $?
rm "$prepared/swap.txt"
run USER_ID=501 FAILS=plant-files run.sh plant-disk
[ "$status" = 2 ] && [[ $shown != *HAND-OVER* ]]
check "run.sh prints no hand-over line when the files could not be planted" $?

# The two administrator scripts

mkdir "$tmp/no-canary" "$tmp/no-values"
echo masked >"$tmp/no-canary/values.masked"
cp "$CANARY" "$tmp/no-values/canary"
line=$(hand_over 1 2 0 3)
sum=${line##* }
image=(admin-scan-image.sh "$prepared" disk4 1 2 0 3 "$sum")

root_check="REFUSED: this needs root inside a virtual machine guest"
folder="REFUSED: give the folder that run.sh prepare made"
for script in admin-log.sh admin-scan-image.sh; do
    arguments=("$script" "$prepared")
    [ "$script" = admin-log.sh ] || arguments=("${image[@]}")
    refuses "$script refuses to start outside a virtual machine" "$root_check" GUEST=0 "${arguments[@]}"
    refuses "$script refuses to start without root" "$root_check" USER_ID=501 "${arguments[@]}"
    refuses "$script refuses a folder without the program" "$folder" "$script" "$tmp/no-canary" "${arguments[@]:2}"
    refuses "$script refuses a folder without the values" "$folder" "$script" "$tmp/no-values" "${arguments[@]:2}"
    for name in sysctl id; do
        stub "$tmp/planted/$name" 'echo planted >>"$CALLS"'
    done
    run GUEST=0 PATH="$tmp/planted" "${arguments[@]}"
    [ "$shown" = "$root_check" ] && [ ! -s "$CALLS" ]
    check "$script ignores programs planted in the caller's PATH" $?
done
refuses "admin-log.sh refuses to start without a folder" "$folder" admin-log.sh

seven="REFUSED: seven arguments are needed, see the head of this script"
handover="REFUSED: the hand-over line was mistyped, or this guest is not a clone of the target guest"
refuses "admin-scan-image.sh refuses a missing argument" "$seven" "${image[@]:0:7}"
refuses "admin-scan-image.sh refuses an extra argument" "$seven" "${image[@]}" 1
refuses "admin-scan-image.sh refuses a mistyped number" "$handover" admin-scan-image.sh "$prepared" disk4 1 3 0 3 "$sum"
refuses "admin-scan-image.sh refuses a partition" "REFUSED: the disk must look like disk4" admin-scan-image.sh "$prepared" disk4s1 1 2 0 3 "$sum"
refuses "admin-scan-image.sh refuses a disk that is not whole" "REFUSED: disk4 is not a whole disk" WHOLE=false "${image[@]}"
refuses "admin-scan-image.sh refuses an APFS container" "REFUSED: disk4 is not a partitioned disk (an APFS container is not enough)" CONTENT=other "${image[@]}"
refuses "admin-scan-image.sh refuses a writable disk" "REFUSED: disk4 is writable: attach the image as a read-only removable drive" WRITABLE=true "${image[@]}"
refuses "admin-scan-image.sh refuses the disk the guest runs from" "REFUSED: disk4 is the disk this guest runs from" BOOT=disk4 "${image[@]}"

readable() { # file. True if group and others can enter the results folder and read the file, as the guest user must without root.
    [ -n "$(find "$results" -maxdepth 0 -perm -055)" ] && [ -n "$(find "$1" -perm -044)" ]
}

umask 077 # a strict caller: the administrator scripts must open their results themselves
before=$(find "$prepared" -ls)
run admin-log.sh "$prepared"
[ "$status" = 0 ] && [[ $shown == *$'ARCHIVE\nJUDGED 1'* ]] && [ "$(cat "$results/log-scan.txt")" = "$shown" ] && [ "$(cat "$results/archive.bin")" = ARCHIVE ]
check "admin-log.sh scans the archive and keeps the output in the results folder" $?
readable "$results/log-scan.txt"
check "admin-log.sh lets the guest user read its results" $?
[ "$(find "$prepared" -ls)" = "$before" ]
check "admin-log.sh writes nothing in the guest user's folder" $?
refuses "admin-log.sh refuses a second scan" "REFUSED: cannot make a new $results; each guest is scanned once" admin-log.sh "$prepared"
rm -r "$results"
run "${image[@]}"
[ "$status" = 0 ] && [[ $shown == *$'IMAGE\nJUDGED 1 2 0 3' ]] && [ "$(cat "$results/image-scan.txt")" = "$shown" ]
check "admin-scan-image.sh scans the image and keeps the output in the results folder" $?
readable "$results/image-scan.txt"
check "admin-scan-image.sh lets the guest user read its results" $?
[ "$(find "$prepared" -ls)" = "$before" ]
check "admin-scan-image.sh writes nothing in the guest user's folder" $?
refuses "admin-scan-image.sh refuses a second scan" "REFUSED: cannot make a new $results; before a second scan see step 13 in README.md" "${image[@]}"
refuses "admin-scan-image.sh refuses a scan of another image and does not blame the image" "REFUSED: cannot make a new $results; before a second scan see step 13 in README.md" \
    admin-scan-image.sh "$prepared" disk5 "${image[@]:3}"
rm -r "$results"
ln -s "$tmp/victim" "$results"
refuses "admin-log.sh refuses a results folder that is a link" "REFUSED: cannot make a new $results; each guest is scanned once" admin-log.sh "$prepared"
refuses "admin-scan-image.sh refuses a results folder that is a link" "REFUSED: cannot make a new $results; before a second scan see step 13 in README.md" "${image[@]}"
rm "$results"

# A program of the guest user plants links to a pipe while the log is collected. Descriptor 9 keeps the pipe open, so no writer waits.
mkfifo "$tmp/pipe"
exec 9<>"$tmp/pipe"
run PLANT_LINK="$tmp/pipe" admin-log.sh "$prepared"
[ -L "$prepared/archive.bin" ] && ! read -r -t 1 -u 9 _
check "admin-log.sh writes nothing through a link planted while it runs" $?
exec 9>&-
rm -rf "$prepared/archive.bin" "$prepared/log-scan.txt" "$results"

run UNKNOWN_DISK=/ admin-log.sh "$prepared"
[[ $shown == *"INFO not tested: the boot disk could not be identified"* ]] && ! grep -Eq ': (not )?readable' <<<"$shown"
check "admin-log.sh records no reading of a disk it could not identify" $?
rm -rf "$results"
run NO_ARCHIVE=1 admin-log.sh "$prepared"
[ "$status" = 2 ] && [[ $shown == *"INCONCLUSIVE log: log collect failed" ]]
check "admin-log.sh reports a failed log collection as INCONCLUSIVE" $?
rm -rf "$results"
run NO_EVENTS=1 admin-log.sh "$prepared"
[ "$status" = 2 ] && [[ $shown == *"INCONCLUSIVE log: the archive shows no planted event" ]]
check "admin-log.sh reports an archive without planted events as INCONCLUSIVE" $?
rm -rf "$results"
run UNREADABLE=1 admin-log.sh "$prepared"
[ "$status" = 2 ] && [[ $shown == *"INCONCLUSIVE log: the archive cannot be read" ]]
check "admin-log.sh reports an archive it cannot read as INCONCLUSIVE" $?
rm -rf "$results"
run FAILS=judge-log admin-log.sh "$prepared"
[ "$status" = 2 ] && [[ $shown == *"INCONCLUSIVE log: the scan did not finish" ]]
check "admin-log.sh reports a failed scan as INCONCLUSIVE" $?
rm -rf "$results"
run FAILS=judge-image "${image[@]}"
[ "$status" = 2 ] && [[ $shown == *$'INCONCLUSIVE freed: the scan did not finish\nINCONCLUSIVE swap: the scan did not finish' ]]
check "admin-scan-image.sh reports a failed scan as INCONCLUSIVE" $?

# canary.c is not started here, so these two checks read its text.

part=$(sed -n '/^static uint64_t parse_number/,/^}/p' canary.c)
[[ $part == *"exit(1);"* && $part != *"die("* ]]
check "canary.c ends with status 1, bad usage, on a bad number" $?
sed -n '/sysctlbyname("kern.hv_vmm_present"/,/^    }/p' canary.c | tr -d '\n' | grep -q ' != 0 || guest != 1) {.*REFUSED.*return 1;'
check "canary.c refuses to start outside a virtual machine" $?

[ "$failures" = 0 ]

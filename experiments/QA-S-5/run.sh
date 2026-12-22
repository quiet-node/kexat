#!/bin/bash
# QA/S-5, the steps that need no administrator. Order of use: README.md, Steps. Guest only.
#   run.sh prepare     build, generate the masked canaries, self-test the scanner (before the guest is cloned)
#   run.sh plant-log   write the canaries to the unified log
#   run.sh plant-disk  push canaries into swap, then plant the live and the freed file, then print the hand-over line
set -euo pipefail

here=$(cd "$(dirname "$0")" && pwd)
out="$HOME/kxspike-QA-S-5"
canary="$out/canary"
masked="$out/values.masked"

if [ "$(sysctl -n kern.hv_vmm_present)" != 1 ]; then
    echo "REFUSED: this is not a virtual machine guest" >&2
    exit 1
fi
if [ "$(id -u)" = 0 ]; then
    echo "REFUSED: run this as the guest user, not as root" >&2
    exit 1
fi

print_system() {
    sw_vers
    csrutil status
    fdesetup status
    sysctl hw.memsize hw.model vm.swapusage
    df -h /System/Volumes/Data
    diskutil list
}

prepare() {
    print_system
    if ! fdesetup status | grep -q '^FileVault is Off'; then
        echo "INCONCLUSIVE: FileVault must be off in the guest, or its disk image holds ciphertext only"
        return 2
    fi
    clang --version
    clang -std=c11 -O2 -Wall -Wextra -Werror -o "$canary" "$here/canary.c"
    codesign --force -s - -i invalid.kexat.spike.canary "$canary"
    "$canary" selftest
    "$canary" keygen "$masked"
    echo "PREPARED in $out: shut the guest down and clone it now"
}

plant_disk() {
    local pid state proven=0 plants live freed snapshots sum line

    nohup "$canary" plant-swap "$masked" >"$out/swap.txt" 2>&1 </dev/null &
    pid=$!
    echo "Filling memory (process $pid). The guest will be slow for some minutes."
    while kill -0 "$pid" 2>/dev/null && ! grep -q '^SWAP_PROVEN' "$out/swap.txt"; do
        sleep 5
    done
    cat "$out/swap.txt"
    state=$(sed -n 's/^SWAP_PROVEN //p' "$out/swap.txt")
    if [ "$state" = 1 ]; then
        proven=1
    fi

    # From here on only the two planted files are written: any other new file could reuse the freed blocks.
    plants=$("$canary" plant-files "$masked" "$out")
    live=$(printf '%s\n' "$plants" | sed -n 's/^LIVE_OFFSET //p')
    freed=$(printf '%s\n' "$plants" | sed -n 's/^FREED_OFFSET //p')
    # A failed listing counts as one snapshot, so the freed blocks are then not taken as free.
    snapshots=$(diskutil apfs listSnapshots -plist /System/Volumes/Data | plutil -extract Snapshots raw -o - -) || snapshots=1
    if ! kill -0 "$pid" 2>/dev/null; then
        echo "The swap process has ended: swap counts as not proven"
        proven=0
    fi
    sum=$(cksum <"$masked" | cut -d ' ' -f 1)
    line="$live $freed $proven $snapshots"
    echo "HAND-OVER: $line $(printf '%s %s' "$line" "$sum" | cksum | cut -d ' ' -f 1)"
    echo "Write the five numbers down and take the screenshot of step 9 in README.md, then force the virtual machine off now. Do not shut it down normally."
}

case "${1:-}" in
prepare)
    mkdir "$out" # fails if it exists: every run starts from a fresh guest
    prepare 2>&1 | tee "$out/prepare.txt"
    ;;
plant-log)
    if [ -e "$out/plant-log.txt" ]; then
        echo "REFUSED: a log planting was already tried in this guest, and a scan cannot tell two tries apart; start again from a fresh guest" >&2
        exit 1
    fi
    "$canary" plant-log "$masked" 2>&1 | tee "$out/plant-log.txt"
    ;;
plant-disk)
    if [ -e "$out/swap.txt" ]; then
        echo "REFUSED: a disk planting was already tried in this guest; start again from a fresh guest" >&2
        exit 1
    fi
    plant_disk
    ;;
*)
    echo "usage: run.sh prepare | plant-log | plant-disk" >&2
    exit 1
    ;;
esac

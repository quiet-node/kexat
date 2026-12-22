#!/bin/bash
# QA/S-5, scanner guest: reads every raw byte of the target guest's disk image, attached here as a read-only drive, and judges it.
# Started in person with administrator rights inside the guest:
#   sudo ./admin-scan-image.sh "$HOME/kxspike-QA-S-5" diskN LIVE FREED SWAP SNAPSHOTS CHECK
# The last five arguments are the hand-over line of the target guest.
# Root writes only in the results folder, a new folder that only root can change and everyone can read, never in the guest user's folder.
set -euo pipefail
umask 022
export PATH=/usr/bin:/bin:/usr/sbin:/sbin

refuse() {
    echo "REFUSED: $1" >&2
    exit 1
}

if [ "$(sysctl -n kern.hv_vmm_present)" != 1 ] || [ "$(id -u)" != 0 ]; then
    refuse "this needs root inside a virtual machine guest"
fi
[ $# = 7 ] || refuse "seven arguments are needed, see the head of this script"
out=$1
disk=$2
line="$3 $4 $5 $6"
check=$7

if [ ! -x "$out/canary" ] || [ ! -f "$out/values.masked" ]; then
    refuse "give the folder that run.sh prepare made"
fi
sum=$(cksum <"$out/values.masked" | cut -d ' ' -f 1)
if [ "$(printf '%s %s' "$line" "$sum" | cksum | cut -d ' ' -f 1)" != "$check" ]; then
    refuse "the hand-over line was mistyped, or this guest is not a clone of the target guest"
fi

field() {
    diskutil info -plist "$1" | plutil -extract "$2" raw -o - -
}

[[ $disk =~ ^disk[0-9]+$ ]] || refuse "the disk must look like disk4"
[ "$(field "$disk" WholeDisk)" = true ] || refuse "$disk is not a whole disk"
[ "$(field "$disk" Content)" = GUID_partition_scheme ] || refuse "$disk is not a partitioned disk (an APFS container is not enough)"
[ "$(field "$disk" WritableMedia)" = false ] || refuse "$disk is writable: attach the image as a read-only removable drive"
boot=$(field "$(field / APFSPhysicalStores.0.APFSPhysicalStore)" ParentWholeDisk)
[ "$disk" != "$boot" ] || refuse "$disk is the disk this guest runs from"

results=/private/var/db/kxspike-QA-S-5
# mkdir fails if the name exists, also as a link.
mkdir "$results" 2>/dev/null || refuse "cannot make a new $results; before a second scan see step 13 in README.md"

scan_image() {
    sw_vers
    csrutil status
    diskutil list "$disk"
    echo "INFO hand-over line: $line $check"
    if ! "$out/canary" judge-image "$out/values.masked" "$3" "$4" "$5" "$6" <"/dev/r$disk"; then
        echo "INCONCLUSIVE freed: the scan did not finish"
        echo "INCONCLUSIVE swap: the scan did not finish"
        return 2
    fi
}

scan_image "$@" 2>&1 | tee "$results/image-scan.txt"

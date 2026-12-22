#!/bin/bash
# QA/S-5, target guest: collects the unified log archive and scans its raw bytes for the planted canaries.
# Started in person with administrator rights inside the guest: sudo ./admin-log.sh "$HOME/kxspike-QA-S-5"
set -euo pipefail

if [ "$(sysctl -n kern.hv_vmm_present)" != 1 ] || [ "$(id -u)" != 0 ]; then
    echo "REFUSED: this needs root inside a virtual machine guest" >&2
    exit 1
fi
out=${1:-}
if [ ! -x "$out/canary" ] || [ ! -f "$out/values.masked" ] || [ -e "$out/log-scan.txt" ]; then
    echo "REFUSED: give the folder that run.sh prepare made; each guest is scanned once" >&2
    exit 1
fi
archive="$out/canary.logarchive"

inconclusive() {
    echo "INCONCLUSIVE log: $1"
    exit 2
}

show_events() {
    /usr/bin/log show --archive "$archive" --style compact --predicate 'subsystem == "invalid.kexat.spike"'
}

scan_log() {
    local events store

    sw_vers
    csrutil status
    /usr/bin/log collect --last 15m --output "$archive" || inconclusive "log collect failed"
    events=$(show_events | grep -c 'kxqa5 form ') || inconclusive "the archive shows no planted event"
    find "$archive" -type f -exec cat {} + >"$out/archive.bin" || inconclusive "the archive cannot be read"
    "$out/canary" judge-log "$out/values.masked" "$events" <"$out/archive.bin" || inconclusive "the scan did not finish"

    echo "INFO the same search over the text that log show prints (not part of the verdict):"
    show_events | "$out/canary" count-log "$out/values.masked" || echo "INFO the text could not be scanned"

    echo "INFO can root read the raw boot disk from inside this guest (not part of the verdict)?"
    store=$(diskutil info -plist / | plutil -extract APFSPhysicalStores.0.APFSPhysicalStore raw -o - -) || store=unknown
    if dd if="/dev/r$store" of=/dev/null bs=4096 count=1; then
        echo "INFO /dev/r$store: readable"
    else
        echo "INFO /dev/r$store: not readable"
    fi
}

scan_log 2>&1 | tee "$out/log-scan.txt"

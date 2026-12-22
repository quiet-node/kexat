#!/bin/bash
# TM/SP-27, other-user part. A person starts this as root, in the guest only, while run.sh waits.
# Root is needed only to read the files of run.sh, to read each object once as a control and then to
# become the existing account "nobody". It creates no account, changes no setting and writes no file.
set -u
set +a +x
export PATH=/usr/bin:/bin:/usr/sbin:/sbin

[ "$(sysctl -n kern.hv_vmm_present 2>/dev/null)" = 1 ] || { echo "INCONCLUSIVE | not a guest: refusing to start"; exit 2; }
[ "$(id -u)" = 0 ] || { echo "INCONCLUSIVE | needs root"; exit 2; }
[ "$#" = 1 ] || { echo "usage: admin-other-user.sh <output directory printed by run.sh>"; exit 64; }
OUT=$(cd "$1" && pwd -P)
[[ $OUT =~ ^/Users/[^/]+/invalid\.kexat\.spike\.tm-sp-27\.[^/]+$ ]] || { echo "INCONCLUSIVE | not an output directory of this spike"; exit 2; }
[ -s "$OUT/session" ] && [ -x "$OUT/bin/probe" ] || { echo "INCONCLUSIVE | run.sh has not prepared this directory"; exit 2; }

id nobody
echo "info | who else the report directories admit:"
dscl . -read /Groups/_analyticsusers GroupMembership NestedGroups 2>&1

while read -r kind name object control values path; do
    # live: case pid control value-case. file: case process-name value-case path.
    if [ "$kind" = file ]; then
        path="$values${path:+ $path}"
        values=$control
        control=$object
        object=$path
    fi
    files=("env=$OUT/$values.env")
    [ -e "$OUT/$values.stdin" ] && files+=("stdin=$OUT/$values.stdin")
    KXSPIKE_PROBE_CONTROL=probe-control-text "$OUT/bin/probe" --as-nobody "$kind" "$name" "$object" "$control" \
        "${files[@]}" </dev/null ||
        echo "INCONCLUSIVE | case=$name reader=nobody | the probe ended with an error"
done <"$OUT/session"
echo "other-user part complete"

# shellcheck shell=bash
# The scripts of this folder, probe.pl among them, that a test starts, whole or in parts, as they were when their commands were last read
# against the stand-ins of the tests (PRD PD-152; ADR 0042, the condition on stand-ins). Sourced by test-guest.sh and
# test-scripts.sh, which give stop().
#
# cksum finds a change, not an intent to deceive: the check is the reading. When a script changes, both tests end
# before they start one. Read every command of the change and see that each has a stand-in where it could change the
# machine, then update the line of the script below, in the same pull request.

# One line for each script, as cksum prints it.
CHECKED='1658093912 9010 guest.sh
3603790317 1154 common.sh
2846779667 18807 run.sh
1305195802 3306 admin-setup.sh
1007453153 1131 admin-verify.sh
3837785228 2680 probe.pl'

changed_scripts() { # folder of the scripts, the lines. Prints what to do and returns 1 unless they are the same.
    local now names
    now=$(cd "$1" && cksum guest.sh common.sh run.sh admin-setup.sh admin-verify.sh probe.pl) && [ "$now" = "$2" ] && return 0
    names=$(printf '%s\n%s\n' "$2" "$now" | sort | uniq -u | awk '{ print $3 }' | sort -u | tr '\n' ' ')
    echo "checked.sh does not fit the scripts (${names:-a line stands twice or out of order}): a script changed since its commands were read, or a line is missing or one too many. Read every command of the change, then update the line in experiments/F3-S3/checked.sh, in the same pull request."
    return 1
}

pinned() { # folder of the scripts, the lines. Ends the test unless they are the same.
    local said
    said=$(changed_scripts "$@") || stop "$said"
}

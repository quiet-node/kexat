# shellcheck shell=bash
# The scripts that a test starts, whole or in parts, as they were when their commands were last read against the
# stand-ins of the test (PRD PD-152; ADR 0042, the condition on stand-ins): those of this folder, probe.pl among them,
# and ../host.sh. Sourced by test-guest.sh, test-scripts.sh, test-parts.sh and ../test-host.sh, which give stop().
#
# cksum finds a change, not an intent to deceive: the check is the reading. When one of these files changes, each test
# that starts it ends before it does. Read every command of the change and see that each has a stand-in where it could
# change the machine, then update the line of the file below, in the same pull request.

# One line for each file, as cksum prints it.
CHECKED='1658093912 9010 guest.sh
3603790317 1154 common.sh
2846779667 18807 run.sh
1305195802 3306 admin-setup.sh
1007453153 1131 admin-verify.sh
3837785228 2680 probe.pl'
CHECKED_HOST='3345323446 39025 host.sh'

# A second net behind the lines above: each test lists the lines of a script that name PATH, command -p, an assignment
# of SPIKE_ROOT or a folder of programs, and a form that this pattern misses rests on cksum and the reading.
NAMES_A_PATH='(^|[^A-Za-z0-9_])PATH([^A-Za-z0-9_]|$)|PATH\+?=|command -p|SPIKE_ROOT\+?=|/(usr|bin|sbin|opt)([^A-Za-z0-9_.-]|$)'
named_lines() { # files. Their lines that the pattern names, comment lines left out.
    grep -hv '^[[:space:]]*#' "$@" | grep -E "$NAMES_A_PATH"
}

changed_scripts() { # folder, lines, then the files, by default those of this folder. Prints what to do and returns 1
    # unless the lines are those of the files.
    local now names folder="$1" lines="$2"
    shift 2
    [ $# -gt 0 ] || set -- guest.sh common.sh run.sh admin-setup.sh admin-verify.sh probe.pl
    now=$(cd "$folder" && cksum "$@") && [ "$now" = "$lines" ] && return 0
    names=$(printf '%s\n%s\n' "$lines" "$now" | sort | uniq -u | awk '{ print $3 }' | sort -u | tr '\n' ' ')
    names=${names% }
    echo "checked.sh does not fit the scripts (${names:-a line stands twice or out of order}): a script changed since its commands were read, or a line is missing or one too many. Read every command of the change, then update the line in experiments/F3-S3/checked.sh, in the same pull request."
    return 1
}

pinned() { # the arguments of changed_scripts. Ends the test unless the lines are those of the files.
    local said
    said=$(changed_scripts "$@") || stop "$said"
}

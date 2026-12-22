#!/bin/bash
# Checks parts of run.sh and the two administrator scripts with stub programs, as an ordinary user, in a temporary folder.
# It plants no canary, reads no disk and needs no guest: ./test-scripts.sh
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

new_folder() { # name: a folder like the one run.sh prepare makes
    mkdir "$tmp/$1"
    stub "$tmp/$1/canary" 'cat >/dev/null'
    : >"$tmp/$1/values.masked"
}

mkdir "$tmp/bin"
stub "$tmp/bin/sysctl" 'echo 1'
stub "$tmp/bin/id" 'echo 0'
for script in admin-log.sh admin-scan-image.sh; do
    PATH="$tmp/bin:$PATH" /bin/bash "$script" 2>&1 | grep -q 'needs root inside a virtual machine guest'
    check "$script ignores programs planted in the caller's PATH" $?
done

folder_check() { # script, folder: runs only the script's check of the folder
    { echo 'refuse() { exit 1; }'; sed -n '/^if \[ ! -x "\$out\/canary"/,/^fi$/p;/^for name in/,/^done$/p' "$1"; } >"$tmp/part.sh"
    out="$tmp/$2" /bin/bash "$tmp/part.sh" 2>/dev/null
}

new_folder clean
for case in admin-log.sh:log-scan.txt admin-log.sh:archive.bin admin-log.sh:canary.logarchive admin-scan-image.sh:image-scan.txt; do
    script=${case%%:*} name=${case#*:}
    folder_check "$script" clean
    check "$script accepts a folder without $name" $?
    new_folder "link-$name"
    ln -s "$tmp/victim" "$tmp/link-$name/$name"
    ! folder_check "$script" "link-$name"
    check "$script refuses a folder where $name is a dangling link" $?
done

for case in admin-log.sh:log-scan.txt:scan_log admin-scan-image.sh:image-scan.txt:scan_image; do
    IFS=: read -r script name function <<<"$case"
    { echo "set -euo pipefail"; echo "$function() { echo line; }"; grep '^set -o noclobber' "$script"; tail -1 "$script"; } >"$tmp/part.sh"
    out="$tmp/link-$name" /bin/bash "$tmp/part.sh" >/dev/null 2>&1
    [ ! -e "$tmp/victim" ]
    check "$script writes no result through a link" $?
    out="$tmp/clean" /bin/bash "$tmp/part.sh" >/dev/null 2>&1
    [ "$(cat "$tmp/clean/$name")" = line ]
    check "$script writes its result to a new file" $?
done

stub "$tmp/bin/diskutil" 'exit 1'
{ echo 'set -euo pipefail'; sed -En '/^    (if ! )?store=/,/^    fi$/p' admin-log.sh; } >"$tmp/part.sh"
[ "$(wc -l <"$tmp/part.sh")" -gt 1 ] && ! PATH="$tmp/bin:$PATH" /bin/bash "$tmp/part.sh" 2>&1 | grep -Eq ': (not )?readable'
check "admin-log.sh records no reading of a disk it could not identify" $?

new_folder log
stub "$tmp/log/canary" 'echo "$RUN"'
{ echo 'set -euo pipefail'; sed -n '/^case "\${1:-}" in/,/^esac$/p' run.sh; } >"$tmp/part.sh"
plant_log() { # name of this run
    RUN=$1 out="$tmp/log" canary="$tmp/log/canary" masked="$tmp/log/values.masked" /bin/bash "$tmp/part.sh" plant-log >/dev/null 2>&1
}
plant_log first && [ "$(cat "$tmp/log/plant-log.txt")" = first ]
check "run.sh plants the log canaries once" $?
! plant_log second && [ "$(cat "$tmp/log/plant-log.txt")" = first ]
check "run.sh refuses to plant them a second time" $?

[ "$failures" = 0 ]

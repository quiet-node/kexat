#!/bin/bash
# Checks run.sh, admin-install.sh and admin-cleanup.sh with stub commands: /bin/bash test-scripts.sh
# It runs as an ordinary user in a temporary folder and needs no guest, root, network or build.
# shellcheck disable=SC2016,SC2030,SC2031 # the text of a stub is literal; a setting before a call is for that call only
set -u
cd "$(dirname "$0")" || exit 2
tmp=$(mktemp -d) || exit 2
trap 'rm -rf "${tmp:?}"' EXIT
tmp=$(cd "$tmp" && pwd -P) || exit 2
export HOME="$tmp/home" USER=spike TMP="$tmp"
root="$tmp/Library/Application Support/KexatSpike"
plist="$tmp/Library/LaunchDaemons/invalid.kexat.spike.sqlcipher.plist"
here="$tmp/clone/experiments/F5-SP-1"
failures=0

check() { # DESCRIPTION STATUS_OF_THE_TEST
    if [ "$2" -eq 0 ]; then
        echo "ok: $1"
    else
        echo "FAILED: $1"
        failures=$((failures + 1))
    fi
}

# ---- Copies of the scripts whose fixed paths lie in the temporary folder ----
mkdir -p "$here" "$tmp/bin" "$HOME/.cargo/bin" || exit 2
cp ./*.plist "$here/" || exit 2
for script in run.sh admin-install.sh admin-cleanup.sh; do
    sed -e "s#/Library/#$tmp/Library/#g" -e "s#^export PATH=.*#export PATH='$tmp/bin'#" \
        -e "s#PATH=\"\$HOME/.cargo/bin:.*\"#PATH=\"\$HOME/.cargo/bin:$tmp/bin\"#" \
        -e 's#^WAIT_SECONDS=.*#WAIT_SECONDS=8#' "$script" > "$here/$script" || exit 2
    # A copy that still names a path in the real /Library/, or that sets a PATH with any folder
    # but the two of the stubs, never runs.
    if grep -F /Library/ "$here/$script" | grep -qvF "$tmp/Library/"; then exit 2; fi
    paths=$(grep -o 'PATH=.*' "$here/$script") || exit 2
    case "$script" in
        run.sh) [ "$paths" = "PATH=\"\$HOME/.cargo/bin:$tmp/bin\" \\" ] || exit 2 ;;
        *) [ "$paths" = "PATH='$tmp/bin'" ] || exit 2 ;;
    esac
done

# ---- Commands: a few real ones, and stubs for all that would read or change the system ----
for tool in awk cat chmod cmp date dirname env grep head ls mkdir tail tee; do
    ln -s "$(command -v "$tool")" "$tmp/bin/$tool" || exit 2
done
stub() { # PATH BODY
    printf '#!/bin/sh\n%s\n' "$2" > "$1" && chmod +x "$1"
}
for name in sw_vers csrutil git shasum; do stub "$tmp/bin/$name" ':'; done
for name in codesign chown; do stub "$tmp/bin/$name" 'echo "$0 $*" >> "$TMP/calls.txt"'; done
stub "$tmp/bin/sysctl" 'if [ "$2" = kern.hv_vmm_present ]; then echo "${GUEST-1}"; fi'
stub "$tmp/bin/id" 'if [ "$#" -eq 2 ]; then [ "${BREAKS:-}" != id ] && echo 450; else echo "${USER_ID:-501}"; fi'
stub "$tmp/bin/rm" '[ "${BREAKS:-}" = rm ] || exec /bin/rm "$@"'
stub "$tmp/bin/cp" 'case "${BREAKS:-} $2" in "findings "*/findings-daemon.txt) exit 1 ;; esac; exec /bin/cp "$@"'
stub "$tmp/bin/install" 'while [ "$#" -gt 2 ]; do shift; done; cp "$1" "$2"'
stub "$tmp/bin/launchctl" 'case "$1" in
    print) [ -e "$TMP/state/loaded" ] && printf "\tstate = ${STATE:-running}\n\tpid = ${PID-77}\n" ;;
    bootstrap) [ "${BREAKS:-}" != bootstrap ] && : > "$TMP/state/loaded" ;;
    bootout) [ "${BREAKS:-}" = bootout ] || /bin/rm "${TMP:?}/state/loaded" ;;
esac'
# An account is a folder with one file for each attribute.
stub "$tmp/bin/dscl" 'account="$TMP/state${3#/Users}"
case "$2" in
    -list) printf "%b" "${ACCOUNTS-root 0\nspike 501\n}"; [ "${BREAKS:-}" != list ] ;;
    -read) [ -d "$account" ] && if [ "$#" -eq 4 ] && [ "${BREAKS:-}" != "$4" ]; then echo "$4: $(cat "$account/$4")"; fi ;;
    -create) if [ "${BREAKS:-}" = "${4:-account}" ]; then exit 1; fi
        if [ "$#" -eq 3 ]; then mkdir "$account" && echo GUID-1 > "$account/GeneratedUID"; else echo "$5" > "$account/$4"; fi ;;
    -delete) [ "${BREAKS:-}" = delete ] || /bin/rm -R "${TMP:?}/state/_kxspike" ;;
esac'
stub "$tmp/bin/otool" 'echo "$2:"; for name in ${LINKED-libSystem}; do printf "\t/usr/lib/$name.dylib\n"; done'
stub "$tmp/bin/nm" 'if [ "$1" = -u ]; then for name in ${IMPORTED-dladdr}; do echo "   U _$name"; done; else
    for name in ${DEFINED-open_v2 prepare_v2 step}; do echo "0001 T _sqlite3_$name"; done; fi'
# Each wait of run.sh gives the daemon time: it writes findings that stop inside the last line, then all of it.
stub "$tmp/bin/sleep" 'root="$TMP/Library/Application Support/KexatSpike"
if [ ! -d "$root" ]; then
    mkdir -p "$root/out" "$root/bin"
    [ "${STAYS:-}" = none ] || : > "$TMP/state/loaded"
    cp "$HOME"/kexat-spike-*/build-spike/release/kexat-spike-f5-sp-1 "$root/bin/"
    if [ "${BREAKS:-}" = program ]; then echo : >> "$root/bin/kexat-spike-f5-sp-1"; fi
    if [ "${STAYS:-}" != none ]; then
        echo "a last word" > "$root/out/stderr.txt"
        awk "{ if (NR > 1) print last; last = \$0 } END { printf \"%s\", substr(last, 1, length(last) - 3) }" "$TMP/daemon.txt" > "$root/out/findings.txt"
    fi
elif [ -z "${STAYS:-}" ]; then
    cp "$TMP/daemon.txt" "$root/out/findings.txt"
fi'
# The next stubs run without the variables of the test, so ends() keeps the name of what breaks in a file.
for name in rustc cc; do stub "$HOME/.cargo/bin/$name" '[ "$(cat "$HOME/cargo-breaks.txt")" != "${0##*/}" ] || exit 1
env >> "$HOME/cargo-versions-env.txt"; echo "a stub"'; done
cp "$HOME/.cargo/bin/cc" "$tmp/bin/cc"
# The stub build notes its environment and gives a program that copies the findings of the control.
stub "$HOME/.cargo/bin/cargo" '[ "$(cat "$HOME/cargo-breaks.txt")" != "${CARGO_TARGET_DIR##*/}" ] || exit 1
env >> "$HOME/cargo-env.txt"; echo "$*" >> "$HOME/cargo-args.txt"
case "${CARGO_HOME:-}" in "$HOME"/kexat-spike-*) if [ -d "$CARGO_HOME" ]; then ls -A "$CARGO_HOME" >> "$HOME/cargo-home.txt"; fi ;; esac
mkdir -p "$CARGO_TARGET_DIR/release"
printf "#!/bin/sh\ncp \"\$TMP/control.txt\" \"\$4\"\n" > "$CARGO_TARGET_DIR/release/kexat-spike-f5-sp-1"
chmod +x "$CARGO_TARGET_DIR/release/kexat-spike-f5-sp-1"'

fresh() { # a guest that no spike has touched
    rm -rf "${tmp:?}/Library" "${tmp:?}/state" "${tmp:?}"/home/kexat-spike-* "${tmp:?}"/home/cargo-*.txt
    mkdir -p "$tmp/Library/Application Support" "$tmp/Library/LaunchDaemons" "$tmp/state"
}
start() { # SCRIPT [ARGUMENT]
    local script=$1
    shift
    PATH="$tmp/bin" /bin/bash "$here/$script" "$@" > "$tmp/said.txt" 2>&1
}
said() { grep -qF -- "$1" "$tmp/said.txt"; }
# All that a script could change: the name, type, mode, owner, link target and content of every
# file in the temporary folder, except the output that start() keeps.
state() { find "$tmp" ! -name said.txt -ls | sort; find "$tmp" -type f ! -name said.txt -exec cksum {} + | sort; }
refuses() { # WHAT_IS_WRONG WORDS_OF_THE_MESSAGE SCRIPT [ARGUMENT]
    local what=$1 words=$2 before status
    shift 2
    before=$(state)
    start "$@"
    status=$?
    [ "$status" -eq 2 ] && grep -q "^STOP: .*$words" "$tmp/said.txt" && [ "$(state)" = "$before" ]
    check "$1 stops and changes nothing: $what" $?
}

# ---- run.sh: the findings of a good run ----
{
    printf '%s\n' pid=77 ppid=1 uid=450 sqlite_tmpdir_set=yes image.own=program
    for name in sqlite3_open_v2 sqlite3_prepare_v2 sqlite3_step; do printf '%s\n' "image.$name.own=yes" "image.$name=program"; done
    printf '%s\n' image.control_write.own=no image.control_write=system observer.open_file_seen=yes observer.tmp_change_seen=yes \
        cipher_version='4.21.0 community' cipher_provider=commoncrypto compile_option=EXTRA_INIT_MUTEXED=sqlcipher_extra_init \
        compile_option=OMIT_LOAD_EXTENSION compile_option=TEMP_STORE=3 \
        sort.complete=yes sort.files_opened=0 sort.tmp_changed=no table.complete=yes table.files_opened=0 table.tmp_changed=no \
        encrypted.size=26000000 encrypted.header_texts=0 encrypted.markers=0 encrypted.chi_square=255 encrypted.worst_page=340 \
        plain.header_texts=1 plain.markers=60000 plain.chi_square=90000000 plain.worst_page=20000 \
        open.right_key=rows:60000 open.no_key=sqlite:26 open.wrong_key=sqlite:26 open.plain_no_key=rows:60000 'done=yes'
} > "$tmp/good.txt"
sed -e 's/TEMP_STORE=3/TEMP_STORE=2/' -e 's/files_opened=0/files_opened=1/' -e 's/tmp_changed=no/tmp_changed=yes/' "$tmp/good.txt" > "$tmp/good-control.txt"

ends() { # DESCRIPTION EXIT_STATUS WORDS [EDIT_OF_THE_GOOD_FINDINGS] [EDIT_OF_THE_GOOD_CONTROL]
    local status
    sed "${4:-}" "$tmp/good.txt" > "$tmp/daemon.txt"
    sed "${5:-}" "$tmp/good-control.txt" > "$tmp/control.txt"
    fresh
    echo "${BREAKS:-}" > "$HOME/cargo-breaks.txt"
    start run.sh
    status=$?
    [ "$status" -eq "$2" ] && said "$3" && said "Raw output: $HOME/kexat-spike-F5-SP-1-"
    check "run.sh, $1: status $2, \"$3\" and the output folder" $?
}

# run.log leaves the guest beside the output of step 6. It holds the daemon findings, its error output
# and the launchd state of a STOP when they exist; otherwise the reason is in the output of step 6.
logged() { grep -qxF -- "$1" "$HOME"/kexat-spike-*/run.log; }
# The control findings share some lines with the daemon findings, such as pid=77, so a finding of the daemon counts only below its header.
copied() {
    awk -v head="== $root/out/findings.txt" -v want="$1" '$0 == head { on = 1; next } /^== / { on = 0 }
        on && $0 == want { found = 1 } END { exit !found }' "$HOME"/kexat-spike-*/run.log
}
explains() { # DESCRIPTION LAST_LINE [FINDING]
    logged 'a last word' && logged "$(printf '\tpid = 77')" && copied "${3:-pid=77}" &&
        [ "$(tail -n 1 "$HOME"/kexat-spike-*/run.log)" = "STOP: $2" ]
    check "run.log holds the findings, the error output and the launchd state before the STOP: $1" $?
}

# ---- run.sh: the build reads no setting from outside this folder ----
OPENSSL_DIR=/nonexistent ends 'good findings whose last line comes in two parts' 0 'Raw output: '
[ "$(grep -c '^PASS: ' "$tmp/said.txt")" -eq 5 ] && ! grep -q -e '^FAIL: ' -e '^INCONCLUSIVE: ' "$tmp/said.txt"
check 'run.sh, good findings: five PASS lines and no other verdict' $?
cmp -s "$tmp/said.txt" "$HOME"/kexat-spike-*/run.log
check 'run.sh writes all that it prints to run.log' $?
said 'compile_option=TEMP_STORE=3' && said 'compile_option=TEMP_STORE=2'
check 'run.sh prints the findings of the daemon and of the control' $?
said "$(printf '\t/usr/lib/libSystem.dylib')" && said 'launchd: state=running pid=77; findings: pid=77 ppid=1 uid=450; _kxspike: uid=450'
check 'run.sh prints the linked libraries and the launchd state beside the findings' $?
[ "$(grep -c '^build ' "$HOME/cargo-args.txt")" -eq 2 ] && ! grep -qvw -e --locked "$HOME/cargo-args.txt"
check 'run.sh passes --locked to its two builds' $?
for name in spike control; do
    grep -q "/codesign --force -s - -i invalid.kexat.spike.sqlcipher $HOME/.*/build-$name/release/" "$tmp/calls.txt"
    check "run.sh signs the $name build ad hoc with the spike identifier" $?
done
[ "$(grep -c '^CARGO_TARGET_DIR=' "$HOME/cargo-env.txt")" -eq 2 ] && ! grep -q OPENSSL "$HOME/cargo-env.txt"
check 'run.sh passes no OpenSSL variable of the shell to its two builds' $?
flags='-USQLITE_ENABLE_LOAD_EXTENSION -DSQLITE_OMIT_LOAD_EXTENSION -USQLITE_ENABLE_FTS3 -USQLITE_ENABLE_FTS3_PARENTHESIS -USQLITE_ENABLE_FTS5 -USQLITE_ENABLE_RTREE -DSQLITE_EXTRA_INIT_MUTEXED=sqlcipher_extra_init'
printf '%s\n' "LIBSQLITE3_FLAGS=-USQLITE_TEMP_STORE -DSQLITE_TEMP_STORE=3 $flags" "LIBSQLITE3_FLAGS=$flags" > "$tmp/flags.txt"
grep '^LIBSQLITE3_FLAGS=' "$HOME/cargo-env.txt" | cmp -s - "$tmp/flags.txt"
check 'run.sh gives the spike build the flags of ADR 0013, and the control build the same without TEMP_STORE' $?
logged "$(head -n 1 "$tmp/flags.txt")"
check 'run.sh records the flags of the spike build' $?
[ "$(grep -c "^CARGO_HOME=$HOME/kexat-spike-F5-SP-1-[^/]*/cargo-home\$" "$HOME/cargo-env.txt")" -eq 2 ] && cmp -s "$HOME/cargo-home.txt" /dev/null
check 'run.sh builds with a new, empty CARGO_HOME in its output folder' $?
[ "$(grep -c "^CARGO_HOME=$HOME/kexat-spike-F5-SP-1-[^/]*/cargo-home\$" "$HOME/cargo-versions-env.txt")" -eq 2 ] && ! grep -q -e OPENSSL -e '^TMP=' "$HOME/cargo-versions-env.txt"
check 'run.sh asks rustc and cc for their versions in the environment of the build' $?
for folder in "$here" "$tmp/clone/experiments" "$tmp/clone" "$tmp"; do
    for name in config.toml config; do
        fresh
        mkdir "$folder/.cargo" && : > "$folder/.cargo/$name"
        refuses "${folder#"$tmp"}/.cargo/$name exists" 'Cargo configuration file' run.sh
        rm "${folder:?}/.cargo/$name" && rmdir "${folder:?}/.cargo"
    done
done

# ---- run.sh: the other refusals at its start ----
fresh
GUEST=0 refuses 'not a guest' 'not a guest' run.sh
GUEST='' refuses 'no answer whether this is a guest' 'not a guest' run.sh
USER_ID=0 refuses 'root' 'as root' run.sh
HOME="$tmp/good.txt" refuses 'no output folder can be made' 'cannot create the output folder' run.sh
mkdir "$root"
refuses 'the install root exists' 'exists already' run.sh
fresh
unset USER
refuses 'USER is not set' 'USER is not set' run.sh
export USER=spike
unset HOME
refuses 'HOME is not set' 'HOME is not set' run.sh
export HOME="$tmp/home"

# ---- run.sh: the wait, and the verdicts ----
eval "$(grep '^ended() ' run.sh)"
for last in 'done=' 'done=yes' error. error.sort=sqlite; do
    printf 'pid=77\n%s' "$last" > "$tmp/part.txt"
    ! ended "$tmp/part.txt"
    check "run.sh waits on while the unfinished last line is \"$last\"" $?
done
for last in 'done=yes' error.sort=sqlite:1; do
    printf 'pid=77\n%s\n' "$last" > "$tmp/part.txt"
    ended "$tmp/part.txt"
    check "run.sh takes the whole last line \"$last\"" $?
done
! ended "$tmp/none.txt"
check 'run.sh waits on while there are no findings' $?
STAYS=half ends 'a last line that is never finished' 2 'STOP: the daemon wrote no complete findings in time'
explains 'a last line that is never finished' 'the daemon wrote no complete findings in time' 'done='
STAYS=none ends 'a daemon that launchd never loaded' 2 'STOP: the daemon wrote no complete findings in time'
! logged "$(printf '\tpid = 77')" && [ "$(tail -n 1 "$HOME"/kexat-spike-*/run.log)" = 'STOP: the daemon wrote no complete findings in time' ]
check 'run.log ends with the STOP when launchctl fails: a daemon that launchd never loaded' $?
BREAKS=findings ends 'findings that cannot be copied' 2 'STOP: cannot copy the findings'
explains 'findings that cannot be copied' 'cannot copy the findings'
ends 'an error line' 2 'STOP: INCONCLUSIVE: the daemon stopped at an error' 's/^done=yes/error.sort=sqlite:1/'
explains 'an error line' 'INCONCLUSIVE: the daemon stopped at an error, see the findings' 'error.sort=sqlite:1'
ends 'another process' 2 'STOP: INCONCLUSIVE: the findings are not from the running daemon' 's/^pid=77/pid=78/'
explains 'another process' 'INCONCLUSIVE: the findings are not from the running daemon' 'pid=78'
ends 'another version' 1 'FAIL: version:' 's/4\.21\.0/4.14.0/'
ends 'another provider' 1 'FAIL: provider:' 's/commoncrypto/openssl/'
for value in 1 2; do
    ends "TEMP_STORE=$value" 1 'FAIL: temp_store:' "s/TEMP_STORE=3/TEMP_STORE=$value/"
done
ends 'a file opened by the sort' 1 'FAIL: temp_store:' 's/^sort.files_opened=0/sort.files_opened=1/'
ends 'a function of another library' 1 'FAIL: symbols:' 's/^image.sqlite3_step.own=yes/image.sqlite3_step.own=no/'
ends 'a file that opens without the key' 1 'FAIL: random_data:' 's/^open.no_key=.*/open.no_key=rows:60000/'
ends 'readable text in the file' 1 'FAIL: random_data:' 's/^encrypted.markers=0/encrypted.markers=1/'
ends 'no version' 2 'INCONCLUSIVE: version:' '/^cipher_version=/d'
ends 'no provider' 2 'INCONCLUSIVE: provider:' '/^cipher_provider=/d'
ends 'no self-test' 2 'INCONCLUSIVE: temp_store:' '/^observer.open_file_seen=/d'
ends 'no image' 2 'INCONCLUSIVE: symbols:' '/^image.sqlite3_step.own=/d'
ends 'no byte statistic' 2 'INCONCLUSIVE: random_data:' '/^encrypted.chi_square=/d'
ends 'no image of the control function' 2 'INCONCLUSIVE: symbols:' '/^image.control_write=/d'
ends 'a control that opens no file' 2 'INCONCLUSIVE: temp_store:' '' 's/files_opened=1/files_opened=0/'
ends 'a file opened by the sort beside a control that opens none' 1 'FAIL: temp_store:' 's/^sort.files_opened=0/sort.files_opened=1/' 's/files_opened=1/files_opened=0/'

# ---- run.sh: one case for each other fact that a verdict needs ----
ends 'another parent process' 2 'STOP: INCONCLUSIVE: the findings are not from' 's/^ppid=1/ppid=2/'
ends 'another account' 2 'STOP: INCONCLUSIVE: the findings are not from' 's/^uid=450/uid=451/'
BREAKS=id ends 'no user ID in the findings or for the account' 2 'STOP: INCONCLUSIVE: the findings are not from' '/^uid=/d'
BREAKS=id ends 'no user ID for the account' 2 'STOP: INCONCLUSIVE: the findings are not from'
ends 'no user ID in the findings' 2 'STOP: INCONCLUSIVE: the findings are not from' '/^uid=/d'
PID='' ends 'no process ID in the findings or from launchd' 2 'STOP: INCONCLUSIVE: the findings are not from' '/^pid=/d'
STATE=waiting ends 'a daemon that does not run' 2 'STOP: INCONCLUSIVE: the findings are not from'
BREAKS=program ends 'another installed program' 2 'STOP: INCONCLUSIVE: the installed program is not'
explains 'another installed program' 'INCONCLUSIVE: the installed program is not this build'
LINKED='' ends 'no library list' 2 'INCONCLUSIVE: provider:'
LINKED='libSystem libcrypto' ends 'libcrypto linked' 1 'FAIL: provider:'
LINKED='libSystem libssl' ends 'libssl linked' 1 'FAIL: provider:'
# A build without the flags of ADR 0013 is not judged, whichever of the two builds it is.
for edit in '/^compile_option=EXTRA_INIT_MUTEXED/d' 's/^\(compile_option=EXTRA_INIT_MUTEXED\)=.*/\1=other/' '/^compile_option=OMIT_LOAD_EXTENSION/d' \
    's/^compile_option=OMIT_LOAD_EXTENSION/&_NOT/' 's/^image.own=.*/compile_option=ENABLE_LOAD_EXTENSION/' \
    's/^image.own=.*/compile_option=ENABLE_FTS3/' 's/^image.own=.*/compile_option=ENABLE_FTS3_PARENTHESIS/' \
    's/^image.own=.*/compile_option=ENABLE_FTS5/' 's/^image.own=.*/compile_option=ENABLE_RTREE/'; do
    ends "the spike build changed by $edit" 2 'STOP: INCONCLUSIVE: a build does not have the flags of ADR 0013' "$edit"
    ends "the control build changed by $edit" 2 'STOP: INCONCLUSIVE: a build does not have the flags of ADR 0013' '' "$edit"
done
ends 'no TEMP_STORE option' 2 'INCONCLUSIVE: temp_store:' '/^compile_option=TEMP_STORE/d'
ends 'a temporary folder changed by the table' 1 'FAIL: temp_store:' 's/^table.tmp_changed=no/table.tmp_changed=yes/'
ends 'a file opened by the sort beside a failed self-test' 1 'FAIL: temp_store:' 's/^sort.files_opened=0/sort.files_opened=1/; s/^observer.open_file_seen=yes/observer.open_file_seen=no/'
ends 'no file count' 2 'INCONCLUSIVE: temp_store:' '/^table.files_opened=/d'
ends 'no answer about the temporary folder' 2 'INCONCLUSIVE: temp_store:' '/^table.tmp_changed=/d'
ends 'an incomplete workload' 2 'INCONCLUSIVE: temp_store:' 's/^table.complete=yes/table.complete=no/'
ends 'a failed self-test of the temporary folder' 2 'INCONCLUSIVE: temp_store:' 's/^observer.tmp_change_seen=yes/observer.tmp_change_seen=no/'
ends 'another temporary folder' 2 'INCONCLUSIVE: temp_store:' 's/^sqlite_tmpdir_set=yes/sqlite_tmpdir_set=no/'
ends 'a control that leaves its temporary folder unchanged' 2 'INCONCLUSIVE: temp_store:' '' 's/^table.tmp_changed=yes/table.tmp_changed=no/'
ends 'an incomplete control workload' 2 'INCONCLUSIVE: temp_store:' '' 's/^table.complete=yes/table.complete=no/'
ends 'another temporary folder of the control' 2 'INCONCLUSIVE: temp_store:' '' 's/^sqlite_tmpdir_set=yes/sqlite_tmpdir_set=no/'
ends 'a control with another TEMP_STORE' 2 'INCONCLUSIVE: temp_store:' '' 's/TEMP_STORE=2/TEMP_STORE=1/'
LINKED=libother ends 'no libSystem in the library list' 2 'INCONCLUSIVE: symbols:'
IMPORTED=other ends 'no dladdr among the imports' 2 'INCONCLUSIVE: symbols:'
ends 'a control function in an unknown image' 2 'INCONCLUSIVE: symbols:' 's/^image.control_write=.*/image.control_write=unknown/'
ends 'a control function in the program itself' 2 'INCONCLUSIVE: symbols:' 's/^image.control_write.own=no/image.control_write.own=yes/'
ends 'no image of the program' 2 'INCONCLUSIVE: symbols:' '/^image.own=/d'
ends 'an unknown image of the program' 2 'INCONCLUSIVE: symbols:' 's/^image.own=.*/image.own=unknown/; s/^\(image.*\.own\)=yes/\1=no/'
LINKED='libSystem libsqlite3' ends 'libsqlite3 linked' 1 'FAIL: symbols:'
IMPORTED='dladdr sqlite3_step' ends 'an imported SQLite function' 1 'FAIL: symbols:'
DEFINED='open_v2 prepare_v2' ends 'a function that the program does not define' 2 'INCONCLUSIVE: symbols:'
ends 'a function in an unknown image' 2 'INCONCLUSIVE: symbols:' 's/^image.sqlite3_step.own=yes/image.sqlite3_step.own=no/; s/^image.sqlite3_step=.*/image.sqlite3_step=unknown/'
ends 'a function in an image with no name' 2 'INCONCLUSIVE: symbols:' 's/^image.sqlite3_step.own=yes/image.sqlite3_step.own=no/; /^image.sqlite3_step=/d'
ends 'the right key refused' 2 'INCONCLUSIVE: random_data:' 's/^open.right_key=.*/open.right_key=sqlite:26/'
ends 'a plain database that does not open' 2 'INCONCLUSIVE: random_data:' 's/^open.plain_no_key=.*/open.plain_no_key=sqlite:14/'
ends 'a small file' 2 'INCONCLUSIVE: random_data:' 's/^encrypted.size=.*/encrypted.size=4096/'
for name in header_texts markers chi_square worst_page; do
    ends "a plain database with $name 0" 2 'INCONCLUSIVE: random_data:' "s/^plain.$name=.*/plain.$name=0/"
done
for name in header_texts markers worst_page; do
    ends "no $name" 2 'INCONCLUSIVE: random_data:' "/^encrypted.$name=/d"
done
ends 'a file that does not open for another reason' 2 'INCONCLUSIVE: random_data:' 's/^open.wrong_key=.*/open.wrong_key=sqlite:14/'
ends 'a file that opens with the wrong key' 1 'FAIL: random_data:' 's/^open.wrong_key=.*/open.wrong_key=rows:60000/'
ends 'a header text in the file' 1 'FAIL: random_data:' 's/^encrypted.header_texts=0/encrypted.header_texts=1/'
ends 'a byte statistic that is too high' 1 'FAIL: random_data:' 's/^encrypted.chi_square=.*/encrypted.chi_square=401/'
ends 'a page that is not random' 1 'FAIL: random_data:' 's/^encrypted.worst_page=.*/encrypted.worst_page=501/'

# ---- run.sh: the build, the other half of each loop, and the exact limits ----
BREAKS=rustc ends 'no toolchain' 2 'STOP: the pinned Rust toolchain is missing'
BREAKS=build-spike ends 'a failed spike build' 2 'STOP: the spike build failed'
BREAKS=build-control ends 'a failed control build' 2 'STOP: the control build failed'
ends 'a provider that is neither of the two' 1 'FAIL: provider:' 's/commoncrypto/other/'
ends 'one FAIL beside an INCONCLUSIVE' 1 'INCONCLUSIVE: version:' 's/commoncrypto/other/; /^cipher_version=/d'
ends 'an incomplete sort' 2 'INCONCLUSIVE: temp_store:' 's/^sort.complete=yes/sort.complete=no/'
for name in sqlite3_open_v2 sqlite3_prepare_v2; do
    ends "$name of another library" 1 "FAIL: symbols: $name" "s/^image.$name.own=yes/image.$name.own=no/"
done
ends 'no key and another error than 26' 2 'INCONCLUSIVE: random_data:' 's/^open.no_key=.*/open.no_key=sqlite:14/'
ends 'a byte statistic that is too low' 1 'FAIL: random_data:' 's/^encrypted.chi_square=.*/encrypted.chi_square=149/'
for fact in encrypted.size=19999999 encrypted.size=1000000001 plain.markers=59999 plain.markers=1000001 plain.chi_square=9999 plain.worst_page=999; do
    ends "$fact, one outside its limit" 2 'INCONCLUSIVE: random_data:' "s/^${fact%=*}=.*/$fact/"
done
ends 'each of these values at its limit' 0 'Raw output: ' 's/^encrypted.size=.*/encrypted.size=20000000/; s/^plain.chi_square=.*/plain.chi_square=10000/; s/^plain.worst_page=.*/plain.worst_page=1000/; s/^encrypted.chi_square=.*/encrypted.chi_square=150/; s/^encrypted.worst_page=.*/encrypted.worst_page=500/'

ends 'the highest byte statistic' 0 'Raw output: ' 's/^encrypted.chi_square=.*/encrypted.chi_square=400/'

# ---- admin-install.sh ----
program="$tmp/program"
echo program > "$program"
ln -s "$program" "$tmp/link"
export USER_ID=0
fresh
GUEST=0 refuses 'not a guest' 'not a guest' admin-install.sh "$program"
USER_ID=501 refuses 'not root' 'needs root' admin-install.sh "$program"
refuses 'no argument' 'give the path' admin-install.sh
refuses 'two arguments' 'give the path' admin-install.sh "$program" "$program"
refuses 'no program' 'not a regular file' admin-install.sh "$tmp/none"
refuses 'a link to a program' 'not a regular file' admin-install.sh "$tmp/link"
mv "$here/${plist##*/}" "$tmp/away.plist"
refuses 'no plist beside the script' 'plist is missing' admin-install.sh "$program"
mv "$tmp/away.plist" "$here/${plist##*/}"
for path in "$root" "$plist"; do
    fresh
    : > "$path"
    refuses "${path##*/} exists" 'exists already' admin-install.sh "$program"
    fresh
    ln -s "$tmp/none" "$path"
    refuses "${path##*/} is a link to nothing" 'exists already' admin-install.sh "$program"
done
fresh
: > "$tmp/state/loaded"
refuses 'the daemon is loaded' 'loaded already' admin-install.sh "$program"
fresh
BREAKS=list refuses 'the accounts cannot be listed' 'cannot list the accounts' admin-install.sh "$program"
ACCOUNTS='' refuses 'an empty account list' 'account list looks wrong' admin-install.sh "$program"
ACCOUNTS='root 0\n_kxspike 460\n' refuses 'the account exists' 'exists already: _kxspike' admin-install.sh "$program"
ACCOUNTS="root 0\n$(printf 'user %s\\n' {450..499})" refuses 'no free number' 'no free UID' admin-install.sh "$program"
ACCOUNTS='root 0\none 450\n' start admin-install.sh "$program" &&
    said 'INSTALLED: ' && [ "$(cat "$tmp/state/_kxspike/UniqueID")" = 451 ] && cmp -s "$program" "$root/bin/kexat-spike-f5-sp-1" && [ -f "$plist" ] && [ -e "$tmp/state/loaded" ]
check 'admin-install.sh installs, with the first free number' $?
[ "$(cat "$root/.accounts")" = 'F5/SP-1 _kxspike 451 GUID-1' ]
check 'admin-install.sh writes a marker that names this spike and its account' $?
fresh
BREAKS=GeneratedUID start admin-install.sh "$program"
[ "$?" -eq 2 ] && said 'STOP: the account has no GeneratedUID' && [ ! -e "$root/.accounts" ]
check 'admin-install.sh stops when the account has no GeneratedUID' $?

# ---- admin-cleanup.sh ----
installed() { fresh && start admin-install.sh "$program"; }
cleans() { # DESCRIPTION
    start admin-cleanup.sh && said 'CLEAN: ' && [ ! -e "$root" ] && [ ! -e "$plist" ] && [ -z "$(ls -A "$tmp/state")" ]
    check "admin-cleanup.sh removes everything: $1" $?
}
installed
GUEST=0 refuses 'not a guest' 'not a guest' admin-cleanup.sh
USER_ID=501 refuses 'not root' 'needs root' admin-cleanup.sh
refuses 'an argument' 'takes no argument' admin-cleanup.sh "$root"
cleans 'after an install'
installed
rm -R "${tmp:?}/state/_kxspike"
cleans 'after a cleanup that stopped once the account was gone'
fresh
BREAKS=bootstrap start admin-install.sh "$program"
said 'STOP: launchd refused the plist'
check 'admin-install.sh stops when launchd refuses the plist' $?
cleans 'after an install that stopped at its last step'
fresh
BREAKS=account start admin-install.sh "$program"
refuses 'an install that stopped before its marker' 'delete the guest' admin-cleanup.sh
fresh
BREAKS=UniqueID start admin-install.sh "$program"
refuses 'an install that stopped before the account had its number' 'delete the guest' admin-cleanup.sh
for left in 'bootout invalid.kexat.spike.sqlcipher' 'delete _kxspike' "rm $root" "rm $plist"; do
    installed
    BREAKS=${left%% *} start admin-cleanup.sh
    [ "$?" -eq 1 ] && said "LEFT: ${left#* }" && ! said 'CLEAN: '
    check "admin-cleanup.sh names what is left: ${left##*/}" $?
done
for path in "$root" "$plist"; do
    installed
    mv "$path" "$tmp/moved" && ln -s "$tmp/moved" "$path"
    refuses "${path##*/} is a link" 'symbolic link' admin-cleanup.sh
    rm -r "${tmp:?}/moved"
done
installed
mv "${root%/*}" "$tmp/moved" && ln -s "$tmp/moved" "${root%/*}"
refuses 'the folder above the install root is a link' 'resolves to another path' admin-cleanup.sh
rm -r "${tmp:?}/moved"
fresh
refuses 'nothing is installed' 'no marker of F5/SP-1' admin-cleanup.sh
mkdir -p "$root/bin"
refuses 'an install root with no marker and no account' 'no marker of F5/SP-1' admin-cleanup.sh
for marker in '' '_kxspike 450 GUID-1' 'F3/S3 _kxspike 450 GUID-1' 'F5/SP-1 _kxspike-parse 450 GUID-1' 'F5/SP-1 _kxspike'; do
    installed
    echo "$marker" > "$root/.accounts"
    refuses "the marker is \"$marker\"" 'no marker of F5/SP-1' admin-cleanup.sh
done
for attribute in UniqueID GeneratedUID; do
    installed
    echo other > "$tmp/state/_kxspike/$attribute"
    refuses "another $attribute than in the marker" 'does not match the marker' admin-cleanup.sh
done

if [ "$failures" -gt 0 ]; then
    echo "$failures checks failed"
    exit 1
fi
echo 'all checks passed'

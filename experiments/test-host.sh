#!/bin/sh
# Test of host.sh. CI starts it on a GitHub-hosted runner: sh experiments/test-host.sh
# It is not run on a development machine (ADR 0042, amendment of 2026-12-25).
# It runs a copy of host.sh whose PATH holds only stand-ins for the macOS commands and a
# fixed list of ordinary tools, with a home in a temporary folder. It reaches no network,
# no guest and no real account, needs no root and changes nothing outside that folder.
# What the real macOS commands print is not tested here: the stand-ins print what host.sh
# expects of them, and the faults that the cases name.
set -u
unset CDPATH
here="$(cd "$(dirname "$0")" && pwd)" || exit 1
work="$(mktemp -d)" || exit 1
second=
trap '[ -z "$second" ] || kill "$second" 2> /dev/null; rm -rf "$work"' EXIT
# The cases run under the sh of the machine. Where that sh cannot name a program that is missing, they run a second
# time beside it, with the copy under bash, in a process with its own temporary folder.
copy_shell="${1:-sh}"
if [ "$copy_shell" = sh ] && [ "$(uname)" != Darwin ]; then
    sh "$here/test-host.sh" bash > "$work/second" 2>&1 &
    second=$!
fi
cd "$work" || exit 1
mkdir -p bin scripts Applications Volumes/UTM/UTM.app/Contents/Resources/qemu
echo app > Volumes/UTM/UTM.app/Contents/Info.plist
echo firmware > Volumes/UTM/UTM.app/Contents/Resources/qemu/hppa-firmware.img
export WORK="$work" CALLS="$work/calls"

failures=0
check() { # description, status of the test
    if [ "$2" -eq 0 ]; then
        printf 'ok: %s\n' "$1"
    else
        printf 'FAILED: %s\n' "$1"
        failures=$((failures + 1))
    fi
}

# ---- The stops before a script starts (PRD PD-152). Each ends the test with exit 1. ----
stop() { # what is wrong
    printf 'FAILED: %s\n' "$1"
    exit 1
}
stood() { # path, the whole text that it must hold
    [ -n "$2" ] && printf '%s\n' "$2" | cmp -s - "$1" && [ -x "$1" ] ||
        stop "not the stand-in that the test wrote: $1"
}
written() { # path, text. Writes a program, and ends the test unless the file holds just that.
    printf '%s\n' "$2" > "$1" && chmod +x "$1" || stop "cannot write the stand-in: $1"
    stood "$1" "$2"
}
filed() { # path; the text is the input
    body="$(cat)" && [ -n "$body" ] || stop "no text for the stand-in: $1"
    written "$1" "$body"
}
temporary() { # the TMPDIR of a shell
    case $1 in "$work"/?*) [ -d "$1" ] && return ;; esac
    stop "a shell would keep temporary files outside the folder of the test: $1"
}
# Every shell that the test starts gets this TMPDIR. bash 3.2 of macOS does not use it for here-documents:
# those go to the temporary folder of the system.
mkdir "$work/tmpdir" && TMPDIR="$work/tmpdir" && export TMPDIR || stop 'no folder for temporary files'
temporary "$(/bin/sh -c 'printf %s "${TMPDIR-}"')"

# ---- The copy ----
# Three lines differ: the PATH, where a disk image is mounted, and where an installed UTM lies.
sed -e "s#^PATH=.*#PATH=$work/bin#" -e 's#/\^\\/Volumes\\//#/\\/Volumes\\//#' \
    -e "s# /Applications/UTM.app; do\$# $work/Applications/UTM.app; do#" "$here/host.sh" > scripts/host.sh
[ "$(diff "$here/host.sh" scripts/host.sh | grep -c '^>')" = 3 ] &&
    [ "$(diff "$here/host.sh" scripts/host.sh | grep -c '^<')" = 3 ] && [ "$(grep -c 'PATH=' scripts/host.sh)" = 1 ] &&
    grep -qx "PATH=$work/bin" scripts/host.sh && ! grep -q 'command -p' scripts/host.sh &&
    [ "$(grep -v '^ *#' scripts/host.sh | grep -oE '/(usr|bin|sbin|opt)/[^ "]*')" = /bin/sh ] &&
    [ "$(grep -cF "$work/Applications/UTM.app; do" scripts/host.sh)" = 1 ] && [ "$(grep -cF '/\/Volumes\//' scripts/host.sh)" = 1 ]
check "the copy differs from host.sh in the three lines for the test, and finds commands only in bin/" $?
# Otherwise the copy could reach the real commands of the machine.
[ "$failures" -eq 0 ] || exit 1

# ---- Ordinary tools, by name ----
# Beside these the copy finds only the stand-ins below. Each is the real one. If NTH_FAILS is
# "<tool> <n>", the calls of that tool are counted in the file "count", and call n does its work
# and then fails: only its exit status tells. At its end it notes this among the calls, and puts
# the names in the home into the file "then", so that a case can tell what came later. The shell
# itself counts, so that it adds no call.
filed counted <<'EOF'
if [ "${NTH_FAILS%% *}" = "$tool" ]; then
    calls=0
    [ ! -s "$WORK/count" ] || read -r calls < "$WORK/count"
    calls=$((calls + 1))
    echo "$calls" > "$WORK/count"
    if [ "$calls" -eq "${NTH_FAILS#* }" ]; then
        trap 'PATH=/usr/bin:/bin; echo "$tool failed" >> "$CALLS"; find "$HOME" | LC_ALL=C sort > "$WORK/then"' 0
        { "$real" "$@"; exit 2; }
    fi
fi
EOF
[ -x counted ] || stop 'the lines that count the calls are missing'
for tool in awk cat dirname grep head mkdir sed sort tail tr wc; do
    real="$(command -v "$tool")"
    case $real in /*) ;; *) stop "no program behind the stand-in of $tool" ;; esac
    written "bin/$tool" "$(printf '#!/bin/sh\ntool=%s real="%s"\n. "$WORK/counted"\nexec "$real" "$@"\n' "$tool" "$real")"
done

# ---- Stand-ins. Each notes its call. ----
# It fails without a word if FAILS is a pattern of the call, and after its work if FAILS_LATE is.
macos=pbcopy
stub() { # the name; the body is the input
    macos="$macos|$1"
    body="$(cat)" && [ -n "$body" ] || stop "no body for the stand-in of $1"
    header="$(printf '#!/bin/sh\nPATH=/usr/bin:/bin\necho "%s $*" >> "$CALLS"\n[ -z "${FAILS-}" ] || case "%s $*" in $FAILS) exit 1 ;; esac\n[ -z "${FAILS_LATE-}" ] || case "%s $*" in $FAILS_LATE) trap "exit 1" 0 ;; esac\n' "$1" "$1" "$1")"
    written "$work/bin/$1" "$header
$body"
}
# Two of them are the real tools.
stub cmp <<'EOF'
[ -z "${CMP-}" ] || exit "$CMP"
exec cmp "$@"
EOF
stub ls <<'EOF'
exec ls "$@"
EOF
stub sysctl <<'EOF'
echo "${GUEST-0}"
EOF
stub id <<'EOF'
case "$1" in
    -u) echo "${USER_ID-502}" ;;
    -un) echo "${ACCOUNT-tester}" ;;
    -Gn) echo "${GROUPS_OF_USER-staff everyone}" ;;
    -F) echo "${FULL_NAME-Spike Tester}" ;;
esac
EOF
stub hostname <<'EOF'
echo test-mac.local
EOF
stub scutil <<'EOF'
case "$2" in ComputerName) echo "Bench Computer" ;; LocalHostName) echo test-mac ;; *) exit 1 ;; esac
EOF
stub dscl <<'EOF'
case "$2" in
    -list) printf '_spotlight 89\nroot 0\nresident 501\n%s' "${LISTED-tester 502
}" ;;
    -read) printf 'RealName:\n Daily Resident\n' ;;
esac
EOF
# The state, the apps and the files outside the home come from fixed lists beside what is
# in the home of the test. FIND is "<kind>;<path>;<message>": one more path that a search of that
# kind lists, and its message, or 137 when it ends early without a word. \n is a line break.
stub find <<'EOF'
all="$*"
case "$all" in *-maxdepth*) kind=state ;; *'-name *.app'*) kind=apps ;; *-user*) kind=outside ;; *) kind=other ;; esac
inside=""
while [ $# -gt 0 ]; do
    case "$1" in
        "$HOME") inside=yes; shift ;;
        /*) if [ "$kind" = state ]; then printf '%s\0' "$1"; fi; shift ;;
        *) break ;;
    esac
done
if [ -n "$inside" ]; then find "$HOME" "$@"; fi
case "$kind" in
    state | apps) printf '%s\0' /Applications/Safari.app ;;
    outside) printf '%s\0' /private/var/folders/zz/tester ;;
esac
case "${FIND-}" in "$kind;"*) more="${FIND#*;}" ;; *) exit 0 ;; esac
[ -z "${more%%;*}" ] || printf '%b\0' "${more%%;*}"
case "${more#*;}" in '') ;; 137) exit 137 ;; *) printf 'find: %b\n' "${more#*;}" >&2; exit 1 ;; esac
EOF
stub pkgutil <<'EOF'
printf '%b\n' "${RECEIPTS-com.apple.pkg.Core}"
exit "${PKGUTIL-0}"
EOF
stub security <<'EOF'
[ "${SILENT-}" != "$1" ] || exit 0
case "$1" in
    dump-trust-settings)
        if [ "${2-}" = -s ]; then echo "Number of trusted certs = 1"; exit 0; fi
        if [ -n "${TRUST-}" ]; then echo "$TRUST"; exit 0; fi
        if [ -n "${TRUST_SAYS-}" ]; then echo "$TRUST_SAYS" >&2; exit 1; fi
        echo "SecTrustSettingsCopyCertificates: No Trust Settings were found." >&2
        exit 1
        ;;
    find-identity)
        printf 'Policy: Code Signing\n  Matching identities\n%s     %s identities found\n\n' "${IDENTITY-}" "${IDENTITIES-0}"
        printf '  Valid identities only\n     %s valid identities found\n' "${IDENTITIES-0}"
        ;;
    find-generic-password | find-internet-password) exit "${KEYCHAIN-44}" ;;
    *) exit 1 ;;
esac
EOF
stub bioutil <<'EOF'
[ "${SILENT-}" != "$1" ] || exit 0
case "$1" in -c) echo "User 502: ${FINGERPRINTS-1} biometric template(s)" ;; -r) echo "Biometrics functionality: 1" ;; esac
exit "${BIOUTIL-0}"
EOF
stub pmset <<'EOF'
if [ "$*" != '-g custom' ] && [ -n "${PMSET_SAYS+set}" ]; then echo "$PMSET_SAYS"
elif [ "$*" != '-g custom' ]; then
    printf 'System-wide power settings:\n SleepDisabled\t\t%s\n' "${SLEEP_DISABLED-0}"
    printf 'Currently in use:\n displaysleep         %s\n' "${IN_USE-10}"
    printf ' sleep                1 (sleep prevented by %s)\n' "${AWAKE-coreaudiod}"
elif [ -z "${NO_SOURCES-}" ]; then
    printf 'Battery Power:\n displaysleep         2\nAC Power:\n displaysleep         %s\n' "${DISPLAY_SLEEP-10}"
fi
exit "${PMSET-0}"
EOF
stub DevToolsSecurity <<'EOF'
[ "${SILENT-}" != "$1" ] || exit 0
echo "Developer mode is currently disabled."
EOF
stub curl <<'EOF'
while [ $# -gt 0 ] && [ "$1" != -o ]; do shift; done
[ $# -gt 1 ] || exit 2
echo image > "$2"
exit "${CURL-0}"
EOF
stub shasum <<'EOF'
cat > /dev/null
echo "${SUM-1a76ddcf61ab424a5ae1d1b68a16a9b2e84b748716afce905ee77740d8e86127}  -"
EOF
stub hdiutil <<'EOF'
case "$1" in
    attach) printf '/dev/disk4\tGUID_partition_scheme\t\n/dev/disk4s1\tApple_HFS\t%s\n' "${VOLUME-$WORK/Volumes/UTM}"; exit "${ATTACH-0}" ;;
    detach) exit "${DETACH-0}" ;;
esac
EOF
stub ditto <<'EOF'
cp -R "$1" "$2"
EOF
stub codesign <<'EOF'
exit "${CODESIGN-0}"
EOF
stub spctl <<'EOF'
for app; do :; done
echo "$app: accepted" >&2
exit "${SPCTL-0}"
EOF
stub openssl <<'EOF'
echo "${RANDOM_HEX-0123456789ab}"
EOF
stub ssh <<'EOF'
printf '%b' "${SSH_SAYS-}" >&2
[ -z "${PACKAGE-}" ] || cat "$PACKAGE"
exit "${SSH-0}"
EOF
stub pbpaste <<'EOF'
printf '%s' "${CLIPBOARD-}"
exit "${PBPASTE-0}"
EOF
# The shell that asks is a subshell of host.sh, so the listing holds its parents too.
stub ps <<'EOF'
echo "  PID USER COMMAND"
echo "    1 root /sbin/launchd"
echo "  300 root /usr/libexec/logd"
[ -z "${PS_EMPTY-}" ] || exit 0
p=$PPID
while [ "${p:-1}" -gt 1 ]; do
    echo "$p tester /bin/sh host.sh after"
    p="$(ps -o ppid= -p "$p" | tr -d ' ')"
done
EOF
stub ssh-keygen <<'EOF'
case "${KNOWN-absent}" in
    known) echo "# Host $2 found: line 1" ;;
    absent) exit 1 ;;
    complaint) echo "unreadable" >&2; exit 1 ;;
    none) echo "do_known_hosts: hostkeys_foreach failed: No such file or directory" >&2; exit 255 ;;
    *) echo "unreadable" >&2; exit 255 ;;
esac
EOF
stub defaults <<'EOF'
echo "${UTM_VERSION-5.0.9}"
exit "${DEFAULTS-0}"
EOF
filed scripts/verify-clean.sh <<'EOF'
echo "verify-clean.sh $*" >> "$CALLS"
echo "summary of the stand-in"
[ -z "${REVIEW-}" ] || echo "REVIEW: $REVIEW"
exit "${VERIFY-3}"
EOF
[ -x scripts/verify-clean.sh ] || stop 'the stand-in of verify-clean.sh is missing'
copies() { # a folder. It gets the copy of host.sh and the stand-in that lies beside it.
    cp scripts/host.sh scripts/verify-clean.sh "$1" && cmp -s scripts/host.sh "$1/host.sh" &&
        cmp -s scripts/verify-clean.sh "$1/verify-clean.sh" || stop "the copies in $1 are not whole"
}
set -- "$work"/bin/*
[ $# -eq 36 ] || stop 'bin/ does not hold the 36 stand-ins of the test'

# The hostile package with an absolute path names one inside the folder of the test, so that a
# host.sh that writes it all the same writes there.
absolute="s#^FILE .*/05-fda#FILE $work/kexat-screen/05-fda#"
redirect_stays() { # the edit of that case
    case "$(echo 'FILE kexat-screen/05-fda-probe.txt' | sed "$1")" in
        "FILE $work/kexat-screen/05-fda-probe.txt") ;;
        *) stop "the path of the hostile case leaves the folder of the test: $1" ;;
    esac
}
redirect_stays "$absolute"

# Each stop, shown on a case that must end the test.
stops() { # what is shown, then the command
    what="$1"
    shift
    answer="$("$@")"
    [ $? = 1 ] && case $answer in FAILED:*) true ;; *) false ;; esac
    check "$what" $?
}
mkdir cases && : > cases/empty && printf '#!/bin/sh\nexit' > cases/cut && chmod +x cases/empty cases/cut ||
    stop 'cannot write the failing cases'
whole="$(printf '#!/bin/sh\nexit 0')"
stops 'a missing stand-in ends the test' stood cases/missing "$whole"
stops 'an empty stand-in ends the test' stood cases/empty "$whole"
stops 'a stand-in that is cut short ends the test' stood cases/cut "$whole"
stops 'an absolute path outside the folder of the test ends it' redirect_stays 's#^FILE .*/05-fda#FILE /kexat-screen/05-fda#'
stops 'a folder for temporary files outside that of the test ends it' temporary /tmp
# host.sh is the one whose commands were read against the stand-ins (F3-S3/checked.sh).
. "$here/F3-S3/checked.sh" || exit 1
pinned "$here" "$CHECKED_HOST" host.sh
mkdir changed && cp "$here/host.sh" changed/ && echo 'kexat-new-call 2> /dev/null' >> changed/host.sh ||
    stop 'cannot write the failing cases'
stops 'a changed host.sh ends the test' pinned changed "$CHECKED_HOST" host.sh
# A second net behind it: the lines of host.sh that name PATH or a folder of programs.
filed named <<'NAMED'
PATH=/usr/bin:/bin:/usr/sbin:/sbin
export PATH LC_ALL
    checked="$(/bin/sh "$here/verify-clean.sh" -p invalid.kexat.spike -r '/Library/Application Support/KexatSpike' -a _kxspike -a _kxspike-parse -a _kxspike-courier 2>&1)"
NAMED
named_lines "$here/host.sh" | cmp -s - named
check 'the lines of host.sh that name a path are the listed ones' $?
{ cat "$here/host.sh" && echo 'PATH+=:/bin'; } > changed/path || stop 'cannot write the failing cases'
! named_lines changed/path | cmp -s - named
check 'a further line that adds to the PATH of host.sh is refused' $?
[ "$failures" -eq 0 ] || exit 1

# ---- How a case runs ----
number=0
new_home() {
    number=$((number + 1))
    home="$work/home$number"
    mkdir -p "$home/Library/Keychains" "$home/Library/Logs/DiagnosticReports"
    echo x > "$home/Library/Keychains/login.keychain-db"
}
usual="kxguest
Guest Computer
"
typed="$usual"
script="$work/scripts/host.sh"
# A name for which there is no stand-in: in the pass under bash, bash 4 or newer calls command_not_found_handle also
# where the call discards its error text, and the run then ends the test. The function does not see a name that holds
# a slash, that exec starts or that a program other than bash starts. bash 3.2 of macOS has no such function: there
# the pinned file and the reading stand.
export MISSING="$work/missing"
caught='command_not_found_handle() {
    printf "%s\n" "$1" >> "$MISSING"
    printf "%s: command not found\n" "$1" >&2
    return 127
}
export -f command_not_found_handle
exec /bin/bash --posix "$0" "$@"'
run() { # the arguments of host.sh. The caller sets the variables of the stand-ins.
    : > "$CALLS"
    rm -f "$MISSING"
    status=0
    if [ "$copy_shell" = bash ]; then
        printf '%s' "$typed" | env HOME="$home" /bin/bash --posix -c "$caught" "$script" "$@" > "$work/said" 2>&1 || status=$?
    else
        printf '%s' "$typed" | env HOME="$home" /bin/sh "$script" "$@" > "$work/said" 2>&1 || status=$?
    fi
    [ ! -e "$MISSING" ] || stop "host.sh $* calls a program that has no stand-in: $(head -n 1 "$MISSING")"
    # A command that is not in bin/ was called: a fault of host.sh, whatever the case expects.
    if grep -qi 'not found$' "$work/said"; then
        stop "host.sh $* calls only the commands that the test knows: $(grep -i 'not found$' "$work/said" | head -n 1)"
    fi
}
with() { # one variable for a stand-in, then the command
    export "${1?}"
    given="${1%%=*}"
    shift
    "$@"
    unset "$given"
}
if [ "$copy_shell" = bash ]; then
    new_home
    awk '{ print } $0 == "export PATH LC_ALL" { print "kexat-new-call 2> /dev/null" }' "$script" > cases/new-call.sh &&
        [ "$(grep -c '^kexat-new-call' cases/new-call.sh)" = 1 ] || stop 'cannot write the failing cases'
    answer="$(script="$work/cases/new-call.sh" && run)"
    [ $? = 1 ] && case $answer in 'FAILED: '*'no stand-in: kexat-new-call') true ;; *) false ;; esac
    check 'a call with no stand-in ends the test, also when it discards its error text' $?
fi
# The calls of curl, hdiutil, ditto and ssh, in order, with the folders of the test cut out.
changes() {
    grep -E '^(curl|hdiutil|ditto|ssh) ' "$CALLS" | sed -e "s#$home#HOME#g" -e "s#$work#WORK#g"
}
# After a question the refusal is on the same line, because the answer comes from a pipe and
# not from a terminal, which would show it and its line end.
stopped() { # words of the refusal: one STOP line, the last one, and exit status 1
    [ "$status" -eq 1 ] && [ "$(grep -c 'STOP: ' "$work/said")" -eq 1 ] && tail -n 1 "$work/said" | grep -q "STOP: .*$1"
}
# The exact calls of a good run: b, r and a stand for before, results and after.
cat > known-calls <<'EOF'
bra|sysctl -n kern.hv_vmm_present
bra|id -u
bra|id -un
bra|id -Gn
b|id -F
b|hostname
b|scutil --get ComputerName
b|scutil --get LocalHostName
b|dscl . -list /Users UniqueID
b|dscl . -read /Users/resident RealName
ba|bioutil -c
ba|bioutil -r
ba|pmset -g
ba|pmset -g custom
ba|DevToolsSecurity -status
ba|ls -Aq HOME/Library/Keychains
ba|ls -Aq HOME/Library/Logs/DiagnosticReports
ba|security find-identity -p codesigning
ba|security dump-trust-settings
ba|security dump-trust-settings -d
ba|security dump-trust-settings -s
ba|pkgutil --pkgs
ba|find HOME /Applications /Library /Users/Shared -maxdepth 3 -print0
ba|find HOME /Applications /Users/Shared -name *.app -prune -print0
ba|find /Applications /Library /Users/Shared /private/tmp /private/var -user tester -print0
b|curl --proto =https --proto-redir =https -fL -o HOME/UTM.dmg https://github.com/utmapp/UTM/releases/download/v5.0.9-2/UTM.dmg
b|shasum -a 256
b|hdiutil attach -nobrowse -readonly HOME/UTM.dmg
b|ditto WORK/Volumes/UTM/UTM.app HOME/Applications/UTM.app
b|hdiutil detach WORK/Volumes/UTM
b|codesign --verify --deep --strict --verbose=2 HOME/Applications/UTM.app
b|spctl --assess --type execute --verbose=2 HOME/Applications/UTM.app
b|openssl rand -hex 6
r|ssh kxguest@192.168.64.5 cat F3-S3-output.txt
r|cmp -s - F3-S3-output.txt
a|pbpaste
a|find HOME /Users/Shared -size +1G -print0
a|find HOME /Users/Shared -path HOME/Applications/UTM.app -prune -o ( -iname *.utm -o -iname *.dmg -o -iname *.img -o -iname *.iso -o -iname *.raw -o -iname *.qcow2 -o -iname *.vmdk -o -iname *.asif -o -iname *.sparseimage -o -iname *.sparsebundle ) -print0
a|security find-generic-password -s invalid.kexat.spike.keychain
a|security find-internet-password -s invalid.kexat.spike.keychain
a|verify-clean.sh -p invalid.kexat.spike -r /Library/Application Support/KexatSpike -a _kxspike -a _kxspike-parse -a _kxspike-courier
a|ps -axwwo pid,user,command
a|find HOME -mindepth 1 -path WORK/scripts -o ( -path WORK/scripts/* -o -iname *kexat* ) -print0 -prune
a|ssh-keygen -F 192.168.64.5
a|defaults read HOME/Applications/UTM.app/Contents/Info CFBundleShortVersionString
a|find HOME /Users/Shared -iname *.ipsw -print0
EOF
listed() { sed -n "s/^[a-z]*$1[a-z]*|//p" known-calls | sort; }
made() { sed -e "s#$home#HOME#g" -e "s#$work#WORK#g" -e 's/ $//' "$CALLS" | sort -u; }
never() { # start of a call that must not have been made
    ! grep -q "^$1" "$CALLS"
}
prepared() { # a home in which "before" has run and the disk image is deleted
    new_home
    run before
    [ "$status" -eq 0 ] || check "the preparation of a case" 1
    rm -f "$home/UTM.dmg"
}
# Call 1 of a tool fails after its work, then call 2, and so on, until a run makes no such call.
# Each of these runs has to stop with a refusal that belongs to the tool, and to do nothing after
# the failure: no call of the same tool or of macOS, no new or lost file, no answer sheet. Two
# things run beside a tool that fails, and may come later: cmp, and the start of the package. The
# refusal says how to start again if, and only if, this run has made what a second start refuses.
# The last run, in which nothing failed, ends with the status $good. Sets "used" to the tools that
# were called.
# On macOS a run of host.sh takes several times as long as on Linux, and one run for each call does not fit the time
# limit of the job (ADR 0054). There a tool fails at its calls 1, 11, 21 and so on. Linux fails each call.
step=1 left=0 # left counts the calls that no run made to fail
[ "$(uname)" != Darwin ] || step=10
tools_fail() { # the command that makes the home ready again, then the arguments of host.sh
    ready="$1"; shift; used=""
    case "$1" in
        before) trace=private-names.txt way='To start again, first delete by hand .*hdiutil detach' ;;
        results) trace=kexat-results/F3-S3-output.txt way='To fetch the results again, first rename the folder' ;;
        after) trace=none way=none ;;
    esac
    while IFS='|' read -r tool words; do
        n=1 wrong="" runs=0
        while :; do
            "$ready"
            : > "$work/count"
            with "NTH_FAILS=$tool $n" run "$@"
            read -r count < "$work/count" || count=0
            [ "$count" -ge "$n" ] || break
            runs=$((runs + 1))
            again=no
            ! grep -qE 'STOP: .* again, first ' "$work/said" || again=yes
            stopped '' && tail -n 1 "$work/said" | grep -qE "STOP: .*($words)" &&
                [ "$count" -eq "$n" ] && [ "$(grep -v '^cmp ' "$CALLS" | tail -n 1)" = "$tool failed" ] &&
                [ "$(find "$home" | LC_ALL=C sort | grep -v '/F3-S3-output.txt$')" = "$(grep -v '/F3-S3-output.txt$' "$work/then")" ] &&
                ! ls "$home" | grep -q '^answers' &&
                if [ -e "$home/$trace" ]; then stopped "$way"; else [ "$again" = no ]; fi || wrong="$wrong $n"
            n=$((n + step))
        done
        [ "$n" -gt 1 ] || continue
        used="$used $tool"
        # The last run failed nothing, so "count" holds all the calls that a run makes of the tool.
        left=$((left + count - runs))
        tried="each of its $((n - 1)) calls of $tool"
        [ "$step" -eq 1 ] || tried="$runs of its $count calls of $tool (1, 11, 21 and so on; Linux fails each)"
        [ -z "$wrong" ] && [ "$status" -eq "$good" ] && ! grep -q 'STOP: ' "$work/said"
        check "$1 stops at $tried when that call fails, and does nothing after it${wrong:+, but not at call$wrong}" $?
    done << 'EOF'
awk|cannot be (read|checked|noted|compared)|cannot read |not every file arrived whole|table of the answer sheet cannot be made
cat|cannot read |cannot be shown|something else than the results|table of the answer sheet cannot be made
dirname|the folder of this script cannot be opened
grep|a search failed
head|cannot write .*/F3-S3-output.txt
mkdir|(Applications|kexat-results) cannot be made|not every file arrived whole
sed|cannot be (listed|read|made into a text)|cannot read
sort|cannot be sorted
tail|cannot read
tr|cannot be (listed|read|checked|made into a text)|was not read whole
wc|cannot read .*/F3-S3-output.txt
EOF
}

# ---- The text of host.sh and guest.sh ----
# For the lines that no case runs. Prints each word of a script that stands where a command can
# stand and that the file $1 does not hold, and each line that lets find or awk run or delete
# something, or that reads in another script. It finds a new command in a script; it is no proof
# against someone who hides one.
# Limit: text between two apostrophes, such as an awk program, is searched only for those lines.
# Limit: a word that the lists below name as text is not found where it is a command.
unknown_words() { # reads the script
    {
        code="$(grep -v '^[[:space:]]*#')"
        printf '%s\n' "$code" | grep -E ' -(exec|ok)(dir)?( |$)| -delete( |$)|system *\(|getline|\| *"|(^|[;&|({!]|if|then|else|while|until|do)[[:space:]]*\. '
        words="$(printf '%s\n' "$code" |
            sed -E -e "/<< 'EOF'\$/,/^EOF\$/{/<< 'EOF'\$/!d;}" -e "/awk ([^']*'[^']*')*[^']*'[^']*\$/,/'/{/'/!d;}" -e "s/'[^']*'/'/g" \
                -e 's/=\(\)?/=/g' -e 's/[0-9]*[<>]&[0-9-]//g' -e 's/ do( |$)/;/g' |
            tr ';&|()`' '[\n*]' |
            sed -E -e :a -e 's/^[[:space:]]+//' -e 's/^(if|then|elif|else|do|while|until|time|[!{])( |$)//' -e ta \
                -e 's/^([A-Za-z_][A-Za-z0-9_]*[+]?=|[0-9]*[<>]+ *)("[^"]*("|$)|[^ "]*)( +|$)//' -e ta -e 's/ .*//' |
            grep '[A-Za-z0-9@*]' | sort -u)"
        [ -n "$words" ] || echo "no word was read"
        printf '%s\n' "$words" | grep -vxF -f "$1"
    } 2>&1
}
# Words of texts, patterns and arguments, none of them a command of macOS.
tr ' ' '\n' > texts <<'EOF'
"$here/"* $tab" %s '* '*'* * *" *' *'* *-check.txt -$mode-$kind.txt" -iname -path
-print0 0 0:* 1 1: 1:baseline 1:fda 1:override 1:package 3 44 Add CLEANUP.md EOF
Extensions FAILED FOUND Password: READ README.md, Record Saved: Security, The \.txt$
after" answer:\n", apps apps:* baseline baseline: baseline:baseline by check
commands: count crash-reports debugging debugging:exit* each fda fda:baseline fda:fda
fingerprints fingerprints:exit* identities identities:exit* its keychain-files n of outside-home outside-home:* override
override:fda override:override package" places print probe receipts results setup touch-id
touch-id:exit* trust trust*:*'* trust*:exit* trust-admin trust-system
EOF
# Lines that call a command in another way, or that hold a text with the name of a command.
cat > exact <<'EOF'
        name="$($command)" || stop "$command failed"
    checked="$(/bin/sh "$here/verify-clean.sh" -p invalid.kexat.spike -r '/Library/Application Support/KexatSpike' -a _kxspike -a _kxspike-parse -a _kxspike-courier 2>&1)"
        sleep)
. ./common.sh || exit 1
step() {
    "$@" 2>&1 | tee -a "$file"
step probe /bin/bash ./run.sh "$mode"
EOF
functions() { sed -n 's/^\([a-z_]*\)() .*/\1/p' "$1"; }
{ cat texts; ls bin; functions "$here/host.sh"; printf '%s\n' '[' case cd do done echo esac exit export false fi for printf pwd read return set shift umask; } > known-host
{ cat texts; functions "$here/F3-S3/guest.sh" | grep -vx step; printf '%s\n' '[' '[[' awk case cd continue die dirname do done echo esac exit fi for grep id local printf require_guest return set shift sysctl tail tee umask; } > known-guest
new="$(grep -vxFf exact "$here/host.sh" | unknown_words known-host)"
[ -z "$new" ]
check "host.sh calls only the commands that the test knows, in every line: $new" $?
# test-scripts.sh lists the lines of guest.sh that need the administrator's right.
sed -n 's/^guest\.sh://p' "$here/F3-S3/test-scripts.sh" >> exact
new="$(grep -vxFf exact "$here/F3-S3/guest.sh" | unknown_words known-guest)"
[ -z "$new" ]
check "guest.sh calls only the commands that the test knows, in every line: $new" $?
[ -n "$(unknown_words known-host < /dev/null)" ] && [ -n "$(unknown_words no-list < "$here/host.sh")" ]
check "an empty text, or a list that is missing, is no proof" $?
echo 'step cleanup rm -rf x' | unknown_words known-guest | grep -qx step
check "a new line of guest.sh that starts a command through step is found" $?
# The word that must be found, or = for the whole line, then the text, with @ for a new line.
while read -r word line; do
    [ "$word" != = ] || word="$line"
    printf '%s\n' "$line" | tr '@' '\n' | unknown_words known-host | grep -qxF -e "$word"
    check "a command that is not known is found: $line" $?
done <<'EOF'
rm [ -e x ] || rm y
rm [ -e x ] && rm y
rm echo x |@    rm y
rm echo x; rm y
rm x="$(rm y)"
rm echo "a ${x:-$(rm y)} b"
rm x=`rm y`
rm if echo x; then rm y; fi
rm if echo x; then echo y; else rm y; fi
rm for x in a b; do rm "$x"; done
rm for x do rm "$x"; done
rm if ! rm y; then echo x; fi
rm case x in a | b) rm y ;; esac
rm f() { rm y; }
rm ( rm y )
rm X=1 rm y
rm X="$a" rm "$b"
rm > x rm y
"r"m "r"m y
rm [[ a =~ ^(b|c)$ ]] && rm y
rm echo a # it's@rm y # it's
/bin/rm /bin/rm y
$x $x y
eval eval "rm y"
xargs echo y | xargs rm
env env rm y
command command rm y
sudo sudo rm y
rm cat <<A@$(rm y)@A
rm cat <<A@`rm y`@A
rm cat <<'A' <<B@A@`rm y`@B
rm [[ -s "$f" ]]; rm y; [[ -s "$f" ]] || die x
tr' tr'uncate' -s 0 x
rm X=1 case x in; rm y; (echo x)
reboot grep -q x <(id); reboot
rm echo $$'\'; rm y #'
rm x=(a b); rm y
osascript osascript << 'EOF'@x@EOF
rm rm y; cat << 'EOF'@x@EOF
= . "$here/extra.sh"
= echo x && . ./extra.sh
= if x; then . ./extra.sh; fi
= { . ./extra.sh; }
= find x -exec rm {} \;
= find x -execdir rm {} \;
= find x -ok rm {} \;
= find x -delete
= awk '{ system("rm y") }'
= awk '{ print | "rm y" }'
EOF
code="$(grep -v '^ *#' "$here/host.sh")"
# The lines, without the comments, that hold the name of one of these commands, so that an argument
# cannot change unseen, also where no case runs the line.
printf '%s\n' "$code" | grep -wE "$macos" > found
diff - found <<'EOF'
        said="$({ { find "$@"; echo "exit status $?" >&2; } | tr '\n\000' '?\n' >&3 || echo "exit status 99"; } 2>&1)"
    printf '%s\n' "$said" | sed -e '$d' -e 's/^find: //' -e 's/^/find: /' || return 99
        pkgutil --pkgs
        security dump-trust-settings
        security dump-trust-settings -d
        security dump-trust-settings -s
readings='fingerprints touch-id sleep debugging keychain-files identities trust trust-admin trust-system receipts apps crash-reports outside-home'
        fingerprints) bioutil -c ;;
        touch-id) bioutil -r ;;
            whole_mac="$(pmset -g)" && sources="$(pmset -g custom)" && [ -n "$sources" ] &&
                    'System-wide power settings:'*) echo 'pmset -g does not print the heading "Currently in use:"'; false ;;
                    *) echo 'pmset -g does not start with the heading "System-wide power settings:"'; false ;;
        debugging) DevToolsSecurity -status ;;
        keychain-files) ls -Aq "$HOME/Library/Keychains" ;;
        identities) security find-identity -p codesigning ;;
        trust) security dump-trust-settings ;;
        trust-admin) security dump-trust-settings -d ;;
        trust-system) security dump-trust-settings -s ;;
        receipts) pkgutil --pkgs ;;
            [ ! -e "$HOME/Library/Logs/DiagnosticReports" ] || ls -Aq "$HOME/Library/Logs/DiagnosticReports"
        fingerprints:exit* | touch-id:exit* | debugging:exit* | identities:exit* | trust*:exit*) return 1 ;;
[ "$(sysctl -n kern.hv_vmm_present 2>&1)" = 0 ] || stop "this is not plainly a real Mac: host.sh runs on the host, never in a guest"
[ "$(id -u)" -ge 501 ] || stop "this is not an ordinary account"
account="$(id -un)" && [ -n "$account" ] || stop "the account has no name"
groups="$(id -Gn)" && [ -n "$groups" ] || stop "the groups of $account cannot be read"
    again="To start again, first delete by hand what this start made, as far as it is there: $state_before, $settings_before, $names, $utm_dmg and $utm_app. An empty folder Applications may stay. If a disk image of UTM is still open, close it before that: hdiutil info shows its place under /Volumes, and hdiutil detach with that place in quotes closes it"
    full_name="$(id -F)" || stop "id -F failed"
    for command in hostname 'scutil --get ComputerName' 'scutil --get LocalHostName'; do
    users="$(dscl . -list /Users UniqueID)" || stop "the accounts of this Mac cannot be listed"
        full_name="$(dscl . -read "/Users/$other" RealName)" &&
    curl --proto '=https' --proto-redir '=https' -fL -o "$utm_dmg" "$utm_url" || stop "the download of UTM failed"
    sum="$(shasum -a 256 < "$utm_dmg")" || stop "the SHA-256 of $utm_dmg cannot be made"
    mounted="$(hdiutil attach -nobrowse -readonly "$utm_dmg" < /dev/null)" || stop "$utm_dmg cannot be opened"
    ditto "$volume/UTM.app" "$utm_app" || stop "UTM cannot be copied"
    hdiutil detach "$volume" > /dev/null || stop "the disk image at $volume cannot be closed"
    codesign --verify --deep --strict --verbose=2 "$utm_app" || stop "the signature of $utm_app is not valid. Do not start it"
    assessed="$(spctl --assess --type execute --verbose=2 "$utm_app" 2>&1)" || stop "macOS does not accept $utm_app: $assessed. Do not start it"
    password="throwaway-$(openssl rand -hex 6)"
    printf 'Short account name of the guest (the guest prints it with: id -un): '
    printf 'Computer name of the guest (the guest prints it with: scutil --get ComputerName): '
    echo "Type the password of the guest when ssh asks for it."
    { ssh "$guest_account@$1" 'cat F3-S3-output.txt' < /dev/null 2>&1 >&3 | cat -v >&2 || echo "cat failed"; } 3>&1 |
        { awk 'FNR == 1 { print "FILE " FILENAME } { print ":" $0 }' $list && echo END; } | cmp -s - F3-S3-output.txt
closed='^find: .*: (Permission denied|Operation not permitted|No such file or directory)$'
    pick "$2" '^find: '
    pick "$3" -v -e '^find: ' -e '^$'
    [ "$status" -ne 99 ] || stop "what find printed cannot be read"
    [ "$status" -le 1 ] || note "$row" FAILED "find ended early"
    if clipboard="$(pbpaste 2>&1)"; then
        else note 4 FOUND "the clipboard holds text. To empty it: pbcopy < /dev/null"; fi
    else note 4 FAILED "pbpaste failed"; fi
        security "find-$kind-password" -s "$keychain_id" > /dev/null 2>&1
            0) note 6 FOUND "a $kind password of a spike. To delete it: security delete-$kind-password -s $keychain_id" ;;
            *) note 6 FAILED "security find-$kind-password failed" ;;
    if running="$(ps -axwwo pid,user,command 2>&1)" && pick "$running" -qE "^ *$$ "; then
    else note 9 FAILED "ps does not list this script"; fi
        note 12 FOUND "there are signing identities: read security find-identity -p codesigning"
        note 12 READ "the administrator has trust settings: read security dump-trust-settings -d"
    for name in fingerprints touch-id sleep debugging; do same_as_before 13 "$name"; done
        said="$(ssh-keygen -F "$address" 2>&1)"
            0:*) note 14 FOUND "the guest is in the list of known SSH hosts. To take it out: ssh-keygen -R $address" ;;
            *) note 14 FAILED "ssh-keygen -F failed" ;;
        if version="$(defaults read "$utm_app/Contents/Info" CFBundleShortVersionString 2>&1)" && [ -n "$version" ]; then
EOF
check "each line of host.sh with a command of macOS is one that the test knows" $?
[ "$(printf '%s\n' "$code" | grep -c 'https\{0,1\}://')" = 1 ] && printf '%s\n' "$code" | grep -qx 'utm_url=https://github.com/utmapp/UTM/releases/download/v5.0.9-2/UTM.dmg'
check "host.sh knows one address" $?
# A script with an unknown command is not started.
[ "$failures" -eq 0 ] || exit 1

# ---- Usage, and where it runs ----
new_home
for arguments in '' 'other' 'before now' 'results' 'results 192.168.64.5 x' 'after x' '--force'; do
    # shellcheck disable=SC2086 # the words are the arguments
    run $arguments
    [ "$status" -eq 2 ] && [ ! -s "$CALLS" ]
    check "wrong usage ends with status 2 and calls nothing: \"$arguments\"" $?
done
for mode in before 'results 192.168.64.5' after; do
    for wrong in 'GUEST=1:real Mac' 'GUEST=:real Mac' 'USER_ID=0:ordinary account' 'ACCOUNT=:no name' 'GROUPS_OF_USER=staff admin:administrator' 'GROUPS_OF_USER=:groups'; do
        new_home
        assignment="${wrong%%:*}"
        # shellcheck disable=SC2086 # the words are the arguments
        with "$assignment" run $mode
        stopped "${wrong#*:}" && ! grep -q ' again, first ' "$work/said" && [ -z "$(ls "$home" | grep -v '^Library$')" ] && [ -z "$(changes)" ]
        check "$mode stops, and writes nothing: $assignment" $?
    done
done

home="$work/none"
run before
stopped 'does not exist' && [ ! -e "$home" ]
check "before stops when the account has no home folder" $?
mkdir 'scripts [1]' || stop 'no folder with brackets in its name'
copies 'scripts [1]'
mkdir 'home [1]'
new_home
script="$work/scripts [1]/host.sh"
run before
stopped 'no plain letter' && never id && [ -z "$(ls "$home" | grep -v '^Library$')" ]
check "before stops when the path of the scripts could be read as a pattern" $?
script="$work/scripts/host.sh"
home="$work/home [1]"
run before
stopped 'no plain letter' && never id && [ -z "$(ls "$home")" ]
check "before stops when the path of the home folder could be read as a pattern" $?

# ---- before ----
new_home
run before
[ "$status" -eq 0 ]
check "before ends with status 0 on a prepared account" $?
[ "$(made)" = "$(listed b)" ]
check "before makes exactly the calls that the test lists" $?
[ "$(changes)" = "curl --proto =https --proto-redir =https -fL -o HOME/UTM.dmg https://github.com/utmapp/UTM/releases/download/v5.0.9-2/UTM.dmg
hdiutil attach -nobrowse -readonly HOME/UTM.dmg
ditto WORK/Volumes/UTM/UTM.app HOME/Applications/UTM.app
hdiutil detach WORK/Volumes/UTM" ]
check "before changes only what it says, in this order" $?
[ "$(LC_ALL=C ls "$home" | tr '\n' ' ')" = 'Applications Library UTM.dmg private-names.txt settings-before.txt state-before.txt ' ]
check "before writes only its files" $?
[ "$(cat "$home/private-names.txt")" = "tester
Spike Tester
Tester
test-mac.local
Bench Computer
Computer
test-mac
resident
Daily Resident
Resident" ]
check "the names file holds the account first, then each name, and the longest part of a name of several words" $?
grep -q 'throwaway-0123456789ab' "$work/said" && ! grep -rq '0123456789ab' "$home" "$CALLS"
check "the password of the guest is shown and is in no file and no argument list" $?
[ "$(grep -E '[$][{]?password|password=' "$here/host.sh")" = "$(cat <<'EOF'
    password="throwaway-$(openssl rand -hex 6)"
    pick "$password" -qE '^throwaway-[0-9a-f]{12}$' || stop "no password could be made"
    printf '    %s\n\n' "$password" || stop "the password cannot be shown"
EOF
)" ]
check "the password is only made, checked and shown, each time by the shell itself" $?
for word in 'Privacy & Security' 'Login Items & Extensions' 'Apple Watch' Bluetooth 'Remote Login' 'login keychain' 'names of your devices'; do
    grep -q "$word" "$work/said"
    check "before names what the owner records by hand: $word" $?
done
grep -qx /Applications/Safari.app "$home/state-before.txt" && grep -qx 'receipt or trust setting: com.apple.pkg.Core' "$home/state-before.txt" && grep -qx "$home/Library/Keychains" "$home/state-before.txt"
check "the saved state holds files and receipts" $?
! grep -q 'prevented by' "$home/settings-before.txt" && grep -q 'displaysleep' "$home/settings-before.txt"
check "the saved settings leave out who keeps the Mac awake" $?
before_files="$(cat "$home/state-before.txt" "$home/settings-before.txt" "$home/private-names.txt")"
run before
stopped 'exists already.* CLEANUP.md section 2 says how to go on$' && [ "$before_files" = "$(cat "$home/state-before.txt" "$home/settings-before.txt" "$home/private-names.txt")" ] && [ -z "$(changes)" ]
check "a second start of before stops and leaves the note as it is" $?

for file in state-before.txt settings-before.txt private-names.txt state-after.txt answers.txt kexat-results UTM.dmg Applications/UTM.app ../Applications/UTM.app; do
    new_home
    mkdir -p "$home/Applications"
    ln -s /nowhere "$home/$file"
    run before
    stopped 'exists already.* CLEANUP.md section 2 says how to go on$' && [ -z "$(changes)" ] && [ -L "$home/$file" ]
    check "before stops when ~/$file exists, as a dead link too" $?
    rm "$home/$file"
done

new_home
with "FULL_NAME=Jos$(printf '\303\251') Tester" run before
[ "$status" -eq 0 ] && [ -z "$(LC_ALL=C tr -d '\n\40-\176' < "$home/private-names.txt")" ] && grep -qx Tester "$home/private-names.txt" && grep -q 'spelled in plain letters' "$work/said"
check "a name with an accent leaves its longest plain part, and is named for the owner to add" $?

# Each fault, the words of the refusal, and a call that must not follow it. Each refusal also says
# how to start again.
while IFS='|' read -r assignment words later; do
    new_home
    words="$(printf '%s\n' "$words" | sed "s#HOME#$home#g")"
    with "$assignment" run before
    stopped "$words" && stopped 'To start again, first delete by hand .*hdiutil detach' && never "$later" && ! grep -q 'throwaway-' "$work/said"
    check "before stops, and does not go on to \"$later\": $assignment" $?
done << 'EOF'
FULL_NAME=|no full name|curl
FAILS=id -F|id -F failed|curl
FAILS=hostname*|hostname failed|curl
FAILS=scutil * ComputerName|scutil --get ComputerName failed|curl
FAILS=scutil * LocalHostName|scutil --get LocalHostName failed|curl
FAILS=dscl . -list*|cannot be listed|curl
LISTED=|does not hold tester|curl
FAILS=dscl . -read*|full name of the account resident cannot be read|curl
BIOUTIL=1|"fingerprints" failed|curl
SILENT=-c|"fingerprints" failed|curl
SILENT=-r|"touch-id" failed|curl
SILENT=-status|"debugging" failed|curl
FAILS=ls *Keychains|"keychain-files" failed|curl
FAILS=ls *DiagnosticReports|"crash-reports" failed|curl
SILENT=find-identity|"identities" failed|curl
SILENT=dump-trust-settings|"trust" failed|curl
FAILS=security dump-trust-settings -d|"trust-admin" failed|curl
FAILS=security dump-trust-settings -s|"trust-system" failed|curl
FAILS=pkgutil*|"receipts" failed|curl
NO_SOURCES=1|"sleep" failed|curl
PMSET=1|"sleep" failed|curl
FAILS_LATE=pmset -g|"sleep" failed|curl
FAILS_LATE=pmset -g custom|"sleep" failed|curl
PMSET_SAYS=|"sleep" failed: pmset -g does not start with the heading "System-wide power settings:"|curl
PMSET_SAYS=Currently in use:|does not start with the heading "System-wide power settings:"|curl
PMSET_SAYS=System-wide power settings:|does not print the heading "Currently in use:"|curl
TRUST_SAYS=The trust settings cannot be read.|"trust" failed|curl
RECEIPTS=other|not whole|curl
FIND=state;;137|not whole|curl
FIND=apps;;137|"apps" failed|curl
FIND=outside;;137|"outside-home" failed|curl
CURL=22|download of UTM failed|hdiutil
SUM=0000|SHA-256 of HOME/UTM.dmg is not .* Do not open this file.* first delete by hand .* HOME/UTM.dmg and|hdiutil
SUM=|SHA-256 of HOME/UTM.dmg is not .* Do not open this file.* first delete by hand .* HOME/UTM.dmg and|hdiutil
ATTACH=1|cannot be opened|ditto
VOLUME=/Volumes/Other|holds no UTM.app|ditto
VOLUME=|holds no UTM.app|ditto
FAILS=ditto*|UTM cannot be copied|hdiutil detach
DETACH=1|cannot be closed|codesign
CODESIGN=1|signature of .* is not valid|spctl
SPCTL=3|does not accept|openssl
RANDOM_HEX=|no password|nothing
EOF
# Each call of a tool fails once.
good=0
tools_fail new_home before
[ "$used" = ' awk cat dirname grep mkdir sed sort tail tr' ]
check "before was tried with a failure of each tool that it calls:$used" $?
new_home
echo x > "$home/Applications"
run before
stopped 'Applications cannot be made.*hdiutil detach' && never ditto
check "before stops when the folder for UTM cannot be made" $?

# ---- results ----
stamp=20270102T030405Z
files() { # a whole set of results in the folder $1
    mkdir -p "$1/kexat-screen"
    count=0
    for part in baseline-setup baseline-check baseline-probe baseline-check fda-probe fda-check override-probe override-check; do
        count=$((count + 1))
        echo text > "$1/kexat-screen/0$count-$part.txt"
    done
    for mode in baseline fda override; do
        mkdir -p "$1/kexat-spike-F3-S3/$stamp-$mode"
        for part in environment checks summary; do echo text > "$1/kexat-spike-F3-S3/$stamp-$mode/$part.txt"; done
    done
    echo text > "$1/kexat-spike-F3-S3/$stamp-baseline/targets.txt"
    # Lines that look like those of the package itself, a tab and an empty last line.
    printf 'FILE x\nEND\n:\ty\n\n' > "$1/kexat-spike-F3-S3/$stamp-fda/checks.txt"
}
pack() { # folder, package, as guest.sh packs it
    (cd "$1" && find kexat-screen kexat-spike-F3-S3 -type f | sort | while read -r file; do
        echo "FILE $file"
        sed 's/^/:/' "$file"
    done && echo END) > "$2"
}
files "$work/whole"
pack "$work/whole" "$work/whole.txt"

prepared
with "PACKAGE=$work/whole.txt" run results 192.168.64.5
[ "$status" -eq 0 ] && [ "$(find "$home/kexat-results" -type f | wc -l)" -eq 19 ] && diff -r -x F3-S3-output.txt "$work/whole" "$home/kexat-results" > /dev/null
check "results fetches a whole package and writes each file of it, byte for byte" $?
! grep -q '^No override run' "$work/said"
check "results says nothing of a missing override run when the package holds one" $?
[ "$(made)" = "$(listed r)" ]
check "results makes exactly the calls that the test lists, one of them to the guest" $?
prepared
export SSH_SAYS='\033[2Jfalse text\n'
with "PACKAGE=$work/whole.txt" run results 192.168.64.5
unset SSH_SAYS
[ "$status" -eq 0 ] && grep -qF '^[[2Jfalse text' "$work/said" && ! grep -q "$(printf '\033')" "$work/said"
check "results shows an escape character in the messages of ssh as plain text" $?
for name in kxguest 'Guest Computer' 192.168.64.5; do
    grep -qxF "$name" "$home/private-names.txt"
    check "results adds the guest to the names: $name" $?
done
prepared
printf 'My Phone' >> "$home/private-names.txt"
with "PACKAGE=$work/whole.txt" run results 192.168.64.5
[ "$status" -eq 0 ] && grep -qx 'My Phone' "$home/private-names.txt" && grep -qx kxguest "$home/private-names.txt"
check "results keeps a name apart that was added by hand with no line end" $?
with "PACKAGE=$work/whole.txt" run results 192.168.64.5
stopped 'exists already. To fetch the results again, first rename that folder$' && never 'ssh '
check "a second start of results stops" $?

mkdir "$work/twice"
files "$work/twice"
cp -R "$work/twice/kexat-spike-F3-S3/$stamp-fda" "$work/twice/kexat-spike-F3-S3/20270102T040405Z-fda"
pack "$work/twice" "$work/twice.txt"
prepared
with "PACKAGE=$work/twice.txt" run results 192.168.64.5
[ "$status" -eq 0 ]
check "results accepts a run that was repeated" $?

for address in '' 192.168.64 192.168.64.5.6 192.168.64.256 192.168.064.5 'x@192.168.64.5' -oProxyCommand=x guest.local fe80::1 '192.168.64.5 -r' '192.168.64.5
192.168.64.6'; do
    prepared
    with "PACKAGE=$work/whole.txt" run results "$address"
    stopped 'IPv4' && never 'ssh ' && [ ! -e "$home/kexat-results" ]
    check "results refuses the address \"$(printf '%s' "$address" | tr '\n' ' ')\"" $?
done

new_home
with "PACKAGE=$work/whole.txt" run results 192.168.64.5
stopped 'did not finish.* stop and raise it (CLEANUP.md rule 8)$' && never 'ssh '
check "results stops without the note of before" $?

# Each fault, the guest account that is typed, the words of the refusal, and a call that must
# not follow it.
echo text > "$work/broken.txt"
while IFS='|' read -r assignment guest words later; do
    prepared
    typed="$guest
Guest Computer
"
    with "$assignment" run results 192.168.64.5
    stopped "$words" && never "$later"
    check "results stops, and does not go on to \"$later\": $assignment, guest account \"$guest\"" $?
done << EOF
ACCOUNT=other|kxguest|does not start with the name.* Put that name back on the first line, or log in to the account in which "host.sh before" ran$|ssh .*@
PACKAGE=$work/whole.txt|-oProxyCommand=x|not a short account name$|ssh .*@
PACKAGE=$work/whole.txt|two words|not a short account name$|ssh .*@
PACKAGE=$work/whole.txt||not a short account name$|ssh .*@
SSH=1|kxguest|did not arrive.*rename the folder|cmp
PACKAGE=|kxguest|did not arrive.*first rename the folder|cmp
PACKAGE=$work/broken.txt|kxguest|something else than the results.*first rename the folder|cmp
EOF
prepared
typed="kxguest
Tester$(printf '\342\200\231')s Computer
"
with SSH=1 run results 192.168.64.5
stopped 'did not arrive' && grep -q 'the computer name of the guest, spelled in plain letters' "$work/said"
check "results names what the owner adds by hand, also when it stops later" $?
for typed in '' 'kxguest
'; do
    prepared
    run results 192.168.64.5
    stopped 'no [a-z]* name was typed' && never ssh
    check "results stops when the typing ends after \"$(printf '%s' "$typed" | tr '\n' ' ')\"" $?
done
typed="$usual"
prepared
chmod 400 "$home/private-names.txt"
run results 192.168.64.5
stopped 'cannot write' && never ssh
check "results stops when a name cannot be written into the note" $?
# Each call of a tool fails once, with a whole package.
export PACKAGE="$work/whole.txt"
prepared
cat "$home/private-names.txt" > "$work/names"
fresh_results() {
    rm -rf "$home/kexat-results"
    cat "$work/names" > "$home/private-names.txt"
}
tools_fail fresh_results results 192.168.64.5
[ "$used" = ' awk cat dirname grep head mkdir sed tail tr wc' ]
check "results was tried with a failure of each tool that it calls:$used" $?
unset PACKAGE

# Hostile packages, each refused before a file of it is written: what is wrong, words of the
# output, and the commands that change the package of a whole run.
edit() { sed "$1" hostile.txt > edited && mv edited hostile.txt; } # sed -i differs between GNU and BSD
while IFS='|' read -r wrong words commands; do
    cat "$work/whole.txt" > "$work/hostile.txt"
    (cd "$work" && eval "$commands")
    prepared
    with "PACKAGE=$work/hostile.txt" run results 192.168.64.5
    stopped 'Nothing was unpacked.*first rename the folder' && grep -q "^$words" "$work/said" && [ "$(ls "$home/kexat-results")" = F3-S3-output.txt ] &&
        [ "$(wc -c < "$home/kexat-results/F3-S3-output.txt")" -le 20000001 ]
    check "results refuses a package with $wrong, before it unpacks" $?
done << 'EOF'
an unexpected name|unexpected name: kexat-screen/notes.txt|edit 's#^FILE .*/05-fda-probe.txt#FILE kexat-screen/notes.txt#'
a "._" file|unexpected name: |edit 's#/05-fda#/._05-fda#'
a path with ".."|unexpected name: |edit 's#^FILE .*/05-fda#FILE kexat-screen/../05-fda#'
an absolute path|unexpected name: /|edit "$absolute"
more behind a name|unexpected name: |edit 's#/05-fda-probe.txt$#& x#'
a name twice|twice: kexat-screen/06-fda-check.txt|edit 's#/05-fda-probe#/06-fda-check#'
an empty file|empty: kexat-screen/05-fda-probe.txt|edit '/05-fda-probe/{n;d;}'
an empty last file|empty: .*-override/summary.txt|edit 'N;$!P;$!D;s/.*\n//'
a line before the first name|unexpected line: :x|{ echo :x; cat hostile.txt; } > edited && mv edited hostile.txt
a line without its mark|unexpected line: text|edit '2s/^://'
no END|the last line is not END|edit '$d'
no file|.* no file is in it|echo END > hostile.txt
an END without a line end|the last line does not end|head -c $(($(wc -c < hostile.txt) - 1)) hostile.txt > edited && mv edited hostile.txt
a line after END|after END: :x|echo :x >> hostile.txt
an escape character|STOP: .* no plain text|printf ':\033[2J\n' >> hostile.txt
a NUL|STOP: .* no plain text|printf ':\000\n' >> hostile.txt
a carriage return|STOP: .* no plain text|printf ':\r\n' >> hostile.txt
a byte beyond ASCII|STOP: .* no plain text|printf ':\303\251\n' >> hostile.txt
too many files|more than 200 files|awk 'BEGIN { for (n = 100; n < 300; n++) printf "FILE kexat-spike-F3-S3/20270101T000%dZ-fda/checks.txt\n:x\n", n } 1' whole.txt > hostile.txt
far too much in it|STOP: .* more than 20 MB|head -c 21000000 /dev/zero | tr '\0' x >> hostile.txt
EOF
prepared
export CMP=1
with "PACKAGE=$work/whole.txt" run results 192.168.64.5
unset CMP
stopped 'not every file arrived whole.*first rename the folder'
check "results stops when the files that it wrote are not those of the package" $?

# 0.1 ends after the fda run, so a package with no override file is whole.
awk '/^(FILE |END$)/ { skip = /-override[-\/]/ } !skip' "$work/whole.txt" > "$work/short.txt"
prepared
with "PACKAGE=$work/short.txt" run results 192.168.64.5
[ "$status" -eq 0 ] && grep -q 'every expected file is there' "$work/said" && grep -q '^No override run is in them' "$work/said" &&
    [ ! -e "$home/kexat-results/kexat-spike-F3-S3/$stamp-override" ]
check "results accepts a package with no override file, and says so" $?
# Any file of an override run asks for all of them: its screen texts alone, or its run folder alone.
for part in '-override-|missing: the screen text of the override probe' '-override[/]|missing: environment.txt of the override run'; do
    awk -v part="${part%%|*}" '/^(FILE |END$)/ { skip = ($0 ~ part) } !skip' "$work/whole.txt" > "$work/less.txt"
    prepared
    with "PACKAGE=$work/less.txt" run results 192.168.64.5
    stopped 'Keep the guest' && grep -qx "${part#*|}" "$work/said"
    check "results names what an override run lacks when the package holds only a part: ${part%%|*} left out" $?
done

# Each file of a package with and without an override run, left out in turn: it is named, and no other.
for package in whole.txt short.txt; do
    sed -n 's/^FILE //p' "$work/$package" > "$work/expected"
    while read -r file; do
        part="${file##*[-/]}"
        case "$file" in *baseline*) mode=baseline ;; *fda*) mode=fda ;; *) mode=override ;; esac
        case "$file" in
            */01-*) text="the screen text of the setup" ;;
            *-baseline-check.txt) text="a second screen text of the baseline check" ;;
            kexat-screen/*) text="the screen text of the $mode ${part%.txt}" ;;
            *) text="$part of the $mode run" ;;
        esac
        awk -v out="FILE $file" '/^(FILE |END$)/ { skip = ($0 == out) } !skip' "$work/$package" > "$work/less.txt"
        prepared
        with "PACKAGE=$work/less.txt" run results 192.168.64.5
        stopped 'Keep the guest' && [ "$(grep '^missing: ' "$work/said")" = "missing: $text" ]
        check "results names a missing file of $package: $file" $?
    done < "$work/expected"
done

# ---- after ----
fetched() { # a home as after a run whose results were taken away again
    prepared
    with "PACKAGE=$work/whole.txt" run results 192.168.64.5
    [ "$status" -eq 0 ] || check "the preparation of a case" 1
    rm -rf "$home/kexat-results"
}
row() { # row, result of its commands
    grep -q "^$1 | .* | commands: $2 | by eye: ..* | answer:\$" "${3:-$home/answers.txt}"
}
fetched
run after
[ "$status" -eq 0 ] && [ -s "$home/state-after.txt" ] && [ -z "$(changes)" ]
check "after ends with status 0 when all is as before" $?
[ "$(made)" = "$(listed a)" ]
check "after makes exactly the calls that the test lists" $?
for text in '/usr/libexec/logd$' 'summary of the stand-in$'; do
    grep -q "$text" "$home/answers.txt"
    check "the sheet holds every process, and the text of the end check: $text" $?
done
[ "$(grep -c ' | answer:$' "$home/answers.txt")" -eq 21 ]
check "the answer sheet has one line for each of the 21 rows" $?
for n in 4 5 6 9 10 11 12 13 14 15 16 18; do
    row "$n" clean
    check "row $n is clean when all is as before" $?
done
for n in 1 2 3 7 8 17 19 20 21; do
    row "$n" none
    check "row $n stays open: no command checks it" $?
done
grep -q 'by eye.* remain' "$work/said" && ! grep -q 'answer: .' "$home/answers.txt"
check "after says that the rows for a person remain, and answers none" $?
# The table of CLEANUP.md and the sheet have the same rows. Each list is read into a variable first: bash 3.2 of macOS
# expands the braces of a "$( )" that stands inside quotes in the arguments of a command.
table="$(sed -n 's/^| \([0-9][0-9]*\) | \([^|]*\) |.*/\1|\2/p' "$here/CLEANUP.md" | sed 's/ *$//' | head -n 21)"
sheet="$(sed -n "/^rows() {/,/^}/p" "$here/host.sh" | sed -n 's/^\([0-9]*|[^|]*\)|.*/\1/p')"
[ -n "$table" ] && [ "$table" = "$sheet" ]
check "the rows of the sheet are those of CLEANUP.md section 3" $?
first="$(cat "$home/state-after.txt" "$home/answers.txt")"
run after
[ "$status" -eq 0 ] && [ -s "$home/state-after-2.txt" ] && row 14 clean "$home/answers-2.txt" && [ "$first" = "$(cat "$home/state-after.txt" "$home/answers.txt")" ]
check "a second start of after writes a second pair and keeps the first" $?
for assignment in AWAKE=other IN_USE=2; do
    with "$assignment" run after
    [ "$status" -eq 0 ]
    check "who keeps the Mac awake, and its power source, are no difference: $assignment" $?
done

# One change each. "now" and "both" set a variable for a stand-in, only for "after" or for
# "before" too; "file" puts a file into the home, with HOME for its path and a line break as \n.
# Then the row, its result, the exit status, and words that the sheet shows for that row.
while IFS='|' read -r since change n result code words; do
    [ "$since" = both ] || fetched
    if [ "$since" = file ]; then
        file="$home/$(printf '%b' "$change" | sed "s#HOME#$home#")"
        mkdir -p "${file%/*}"
        echo x > "$file"
    else
        export "${change?}"
    fi
    [ "$since" != both ] || fetched
    run after
    [ "$since" = file ] || unset "${change%%=*}"
    [ "$status" -eq "$code" ] && row "$n" "$result" && grep -q "^row $n, .*$words" "$home/answers.txt" &&
        ! grep -q '^row .*: $' "$home/answers.txt" &&
        { [ "$code" -ne 1 ] || grep -q '^NOT CLEAN: .* row in CLEANUP.md section 4.*only if the Remove and the Check of its step both allow that.*FOUND.* rule 8' "$work/said"; } &&
        [ -z "$(made | grep -vxF -e "$(listed a)")" ]
    check "after calls row $n $result, with \"$words\", has no line without a text and makes no other call: $since, $change" $?
done << 'EOF'
now|CLIPBOARD=x|4|FOUND|1|To empty it: pbcopy < /dev/null$
now|PBPASTE=1|4|FAILED|1|pbpaste failed
now|KEYCHAIN=0|6|FOUND|1|To delete it: security delete-generic-password -s invalid.kexat.spike.keychain$
now|KEYCHAIN=0|6|FOUND|1|To delete it: security delete-internet-password -s invalid.kexat.spike.keychain$
now|KEYCHAIN=36|6|FAILED|1|find-generic-password failed
now|KEYCHAIN=36|6|FAILED|1|find-internet-password failed
now|FAILS=ls *Keychains|6|FAILED|1|"keychain-files" did not work
now|VERIFY=1|9|FOUND|1|ended with status 1
now|REVIEW=accounts|9|READ|3|accounts that must be explained
now|VERIFY=0|9|FAILED|1|did not end with status 1 or 3
now|VERIFY=2|9|FAILED|1|did not end with status 1 or 3
now|VERIFY=4|9|FAILED|1|did not end with status 1 or 3
now|PS_EMPTY=1|9|FAILED|1|ps does not list this script
now|FAILS=ps *|9|FAILED|1|ps does not list this script
now|FAILS_LATE=ps *|9|FAILED|1|ps does not list this script
now|RECEIPTS=com.apple.pkg.Core\ninvalid.kexat.spike.pkg|11|FOUND|1|new installer receipt: invalid.kexat.spike.pkg$
now|RECEIPTS=com.apple.pkg.Core\ninvalid.kexat.spike.pkg|14|READ|1|: receipt or trust setting: invalid.kexat.spike.pkg$
now|RECEIPTS=other|11|FAILED|1|is not whole
now|PKGUTIL=1|11|FAILED|1|"receipts" did not work
now|TRUST=Cert 0: Test Root|12|FOUND|1|trust, now: Cert 0: Test Root$
now|TRUST=Cert 0: Test Root|14|READ|1|: receipt or trust setting: Cert 0: Test Root$
both|TRUST=Cert 0: Test Root|12|READ|3|the administrator has trust settings
now|TRUST_SAYS=The trust settings cannot be read.|12|FAILED|1|"trust-admin" did not work
now|SILENT=dump-trust-settings|12|FAILED|1|"trust-system" did not work
now|SILENT=find-identity|12|FAILED|1|"identities" did not work
now|IDENTITY=  1) ABCDEF "Test"|12|FOUND|1|identities, now:   1) ABCDEF "Test"
now|IDENTITIES=1|12|FOUND|1|there are signing identities
both|IDENTITIES=10|12|FOUND|1|there are signing identities
now|FINGERPRINTS=2|13|FOUND|1|fingerprints is not as before
now|BIOUTIL=1|13|FAILED|1|"touch-id" did not work
now|SILENT=-c|13|FAILED|1|"fingerprints" did not work
now|SILENT=-r|13|FAILED|1|"touch-id" did not work
now|SILENT=-status|13|FAILED|1|"debugging" did not work
now|PMSET=1|13|FAILED|1|"sleep" did not work
now|PMSET_SAYS=|13|FAILED|1|"sleep" did not work
now|PMSET_SAYS=Currently in use:|13|FAILED|1|"sleep" did not work
now|NO_SOURCES=1|13|FAILED|1|"sleep" did not work
now|DISPLAY_SLEEP=0|13|FOUND|1|sleep is not as before
now|SLEEP_DISABLED=1|13|FOUND|1|sleep is not as before
now|KNOWN=known|14|FOUND|1|To take it out: ssh-keygen -R 192.168.64.5$
now|KNOWN=none|14|clean|0|there is no list of known SSH hosts
now|KNOWN=broken|14|FAILED|1|ssh-keygen -F failed
now|KNOWN=complaint|14|FAILED|1|ssh-keygen -F failed
now|UTM_VERSION=5.0.9|16|clean|0|stays, for the report: UTM 5.0.9 at
now|UTM_VERSION=|16|FAILED|1|cannot be read
now|DEFAULTS=1|16|FAILED|1|cannot be read
now|FAILS=ls *DiagnosticReports|18|FAILED|1|"crash-reports" did not work
now|FIND=apps;/Applications/Spike.app;|10|FOUND|1|new app: /Applications/Spike.app$
now|FIND=outside;/Users/Shared/left;|15|FOUND|1|FOUND: new outside the home: /Users/Shared/left$
now|FIND=outside;/private/tmp/left;|15|FOUND|1|FOUND: new outside the home: /private/tmp/left$
now|FIND=outside;/private/tmp/com.apple.launchd.x/Listeners;|15|READ|3|: /private/tmp/com.apple.launchd.x/Listeners$
now|FIND=outside;/private/var/folders/zz/new;|15|READ|3|: /private/var/folders/zz/new$
now|FIND=state;/Library/LaunchDaemons/x.plist;|11|FOUND|1|new since the run began: /Library/LaunchDaemons/x.plist$
now|FIND=state;/Library/Preferences/x.plist;|14|READ|3|new since the run began: /Library/Preferences/x.plist$
now|FIND=state;/Users/Shared/left;|14|FOUND|1|step 4.14 says: /Users/Shared/left$
now|FIND=state;;137|11|FAILED|1|is not whole
now|FIND=state;;137|14|FAILED|1|is not whole
now|FIND=apps;;137|10|FAILED|1|"apps" did not work
now|FIND=outside;;137|15|FAILED|1|"outside-home" did not work
now|FIND=other;;137|5|FAILED|1|find ended early
now|FIND=other;;137|14|FAILED|1|find ended early
now|FIND=other;;137|16|FAILED|1|find ended early
now|FIND=other;;/a/b: Operation not permitted|5|READ|3|open it in Finder and look: find: /a/b: Operation not permitted$
now|FIND=other;;/a/b: Permission denied|14|READ|3|open it in Finder and look: find: /a/b: Permission denied$
now|FIND=other;;/a/b: No such file or directory|5|READ|3|look: find: /a/b: No such file or directory$
now|FIND=other;;/a/b: Input/output error|5|FAILED|1|no known message: find: /a/b: Input/output error$
now|FIND=other;;/a\n/b: Permission denied|5|FAILED|1|no known message: find: /a$
now|FIND=outside;;fts_read: Input/output error|15|FAILED|1|no known message: find: fts_read: Input/output error$
now|FIND=state;;/a/b: Permission denied|14|READ|3|look: find: /a/b: Permission denied$
now|FIND=outside;;/a/b: Permission denied|15|READ|3|look: find: /a/b: Permission denied$
both|FIND=apps;;/a/b: Operation not permitted|10|READ|3|look: find: /a/b: Operation not permitted$
both|FIND=apps;;/a/b: Input/output error|10|FAILED|1|no known message: find: /a/b: Input/output error$
both|FIND=state;;/a/b: Permission denied|14|READ|3|look: find: /a/b: Permission denied$
both|FIND=state;;/a/b: Input/output error|14|FAILED|1|no known message: find: /a/b: Input/output error$
both|FIND=outside;;/a/b: Permission denied|15|clean|0|1 places are closed
both|FIND=outside;;/a/b: Input/output error|15|FAILED|1|no known message: find: /a/b: Input/output error$
now|FIND=state;/Library/LaunchDaemons/a\nb;|11|FOUND|1|: /Library/LaunchDaemons/a?b$
now|FIND=outside;/Users/Shared/a\nb;|15|FOUND|1|: /Users/Shared/a?b$
now|FIND=other;/Users/Shared/a\nb;|5|FOUND|1|: /Users/Shared/a?b$
now|FIND=other;/Users/Shared/a\nb;|16|READ|1|: /Users/Shared/a?b$
file|UTM.dmg|5|FOUND|1|guest or disk image: .*/UTM.dmg$
file|Documents/a/b/c/guest.utm|5|FOUND|1|guest or disk image: .*/a/b/c/guest.utm$
file|aHOME/Applications/UTM.app/guest.img|5|FOUND|1|guest or disk image: .*/Applications/UTM.app/guest.img$
file|Library/Keychains/spike.keychain-db|6|FOUND|1|: spike.keychain-db$
file|Library/Keychains/a\nb|6|FOUND|1|: a?b$
file|Applications/a\nb.app|10|FOUND|1|new app: .*/Applications/a?b.app$
file|Library/LaunchAgents/x.plist|11|FOUND|1|: .*/Library/LaunchAgents/x.plist$
file|kexat-results/x.txt|14|FOUND|1|name of the run; .*: .*/kexat-results$
file|a/b/c/d/Kexat.txt|14|FOUND|1|name of the run; .*: .*/a/b/c/d/Kexat.txt$
file|kexat/.git/config|14|FOUND|1|name of the run; of these, only a clone .* step 4.14 says: .*/kexat$
file|src/clone/.git/kexat.txt|14|FOUND|1|name of the run; .*: .*/src/clone/.git/kexat.txt$
file|Documents/clone/.git/config|14|FOUND|1|began; of what the run made, only a clone .* step 4.14 says: .*/Documents/clone$
file|Downloads/notes.txt|14|FOUND|1|began; .*: .*/Downloads/notes.txt$
file|.Trash/notes.txt|14|FOUND|1|began; .*: .*/.Trash/notes.txt$
file|Library/Caches/x|14|READ|3|began: .*/Library/Caches/x$
file|.ssh/known_hosts.old|14|READ|3|began: .*known_hosts.old$
file|Documents/a\nexit status 0|14|FOUND|1|began; .*: .*/Documents/a?exit status 0$
file|Documents/a\nfind: b: Permission denied|14|FOUND|1|began; .*: .*/Documents/a?find: b: Permission denied$
file|Downloads/restore.ipsw|16|READ|1|restore image: .*/Downloads/restore.ipsw$
file|Library/Logs/DiagnosticReports/UTM.ips|18|READ|3|: UTM.ips$
file|Library/Logs/DiagnosticReports/a\nb|18|READ|3|: a?b$
EOF
# Each call of a tool fails once: on a Mac that is as before, then on one with findings.
fresh_after() { rm -f "$home"/state-after*.txt "$home"/answers*.txt; }
fetched
tools_fail fresh_after after
[ "$used" = ' awk cat dirname grep sed sort tr' ]
check "after was tried with a failure of each tool that it calls:$used" $?
fetched
mkdir -p "$home/kexat" "$home/Downloads" "$home/Documents" "$home/Applications/new.app"
for file in kexat/x Downloads/restore.ipsw Documents/x.dmg; do echo x > "$home/$file"; done
export KNOWN=known KEYCHAIN=0 IDENTITIES=1 'RECEIPTS=com.apple.pkg.Core\ninvalid.kexat.spike.pkg' \
    'FIND=state;/Library/LaunchDaemons/x.plist;/a/b: Permission denied\nfind: /c/d: Input/output error'
good=1
tools_fail fresh_after after
[ "$used" = ' awk cat dirname grep sed sort tr' ]
check "after with findings was tried with a failure of each tool that it calls:$used" $?
unset KNOWN KEYCHAIN IDENTITIES RECEIPTS FIND
fetched
with 'TRUST_SAYS=The trust settings cannot be read.' run after
! grep -q 'the administrator has trust settings' "$home/answers.txt"
check "after states nothing about trust settings that it could not read" $?
fetched
with 'FIND=outside;;fts_read: Input/output error' run after
[ "$(grep -c 'no known message' "$home/answers.txt")" -eq 1 ]
check "a new message that is not known is on the sheet once" $?
fetched
with CLIPBOARD=clipboard-text run after
! grep -rq clipboard-text "$home" "$work/said"
check "after never shows what the clipboard holds" $?

# The scripts in a folder of the home, as CLEANUP.md section 2 fetches them.
fetched
mkdir "$home/kexat-scripts.abc123"
copies "$home/kexat-scripts.abc123"
echo x > "$home/kexat-scripts.abc123/check-report.sh"
script="$home/kexat-scripts.abc123/host.sh"
run after
[ "$status" -eq 0 ] && row 14 clean
check "after leaves the folder of its own scripts out of row 14" $?
echo x > "$home/kexat-scripts.abc123/notes.txt"
left_out='Applications Applications/UTM.app Applications/UTM.app/Contents state-before.txt settings-before.txt private-names.txt state-after.txt answers.txt kexat-scripts.abc123 kexat-scripts.abc123/host.sh kexat-scripts.abc123/verify-clean.sh kexat-scripts.abc123/check-report.sh'
for file in $left_out; do
    [ -e "$home/$file" ] && echo x > "$home/$file
b"
done
run after
[ "$status" -eq 1 ] && grep -q '^row 14, FOUND: .*/kexat-scripts.abc123/notes.txt$' "$home/answers-2.txt"
check "after names every other file in the folder of its scripts" $?
for file in $left_out; do
    grep -qE "^row 1[14], (FOUND|READ): .*: $home/$file\?b\$" "$home/answers-2.txt"
    check "after names a file whose name goes on with a line break after $file" $?
done
fetched
copies "$home"
script="$home/host.sh"
run after
stopped 'folder of their own' && never find
check "after stops when its scripts lie in the home itself" $?
script="$work/scripts/host.sh"

fetched
dd if=/dev/zero of="$home/large" bs=1 count=1 seek=1074790399 2> /dev/null # a sparse file of 1025 MiB
run after
[ "$status" -eq 1 ] && row 5 FOUND
check "after calls row 5 FOUND for a file larger than 1 GB" $?

prepared
run after
[ "$status" -eq 3 ] && row 14 READ
check "after says so when no address of a guest was noted" $?
new_home
run after
stopped 'did not finish.* stop and raise it (CLEANUP.md rule 8)$' && never find
check "after stops without the note of before" $?
for file in state-before.txt settings-before.txt private-names.txt; do
    fetched
    : > "$home/$file"
    run after
    stopped "$file is missing or empty" && never find
    check "after stops when a file of the note of before is empty: $file" $?
done
fetched
echo x > "$home/state-before.txt"
run after
stopped 'is not whole, so nothing can be compared with it: stop and raise it (CLEANUP.md rule 8)$' && [ ! -e "$home/answers.txt" ]
check "after stops when the note of before is not whole" $?
fetched
sed '/^== touch-id/,/^== sleep/d' "$home/settings-before.txt" > "$work/cut" && cat "$work/cut" > "$home/settings-before.txt"
run after
[ "$status" -eq 1 ] && row 13 FAILED
check "a reading that the note does not hold is never clean" $?
fetched
mv scripts/verify-clean.sh scripts/kept
run after
stopped 'verify-clean.sh is missing'
check "after stops when verify-clean.sh is missing" $?
mv scripts/kept scripts/verify-clean.sh

if [ "$(uname)" = Darwin ]; then
    echo "not on macOS: $left calls of tools were not made to fail here; Linux fails every one of them. Reason: the time limit of the job (ADR 0054)."
else
    [ "$left" -eq 0 ]
    check 'every call of a tool was made to fail: the sampling of macOS is off here' $?
fi
if [ -n "$second" ]; then
    wait "$second"
    second_status=$?
    second=
    echo '---- the second pass, the copy under bash ----'
    cat "$work/second"
    [ "$second_status" -eq 0 ]
    check 'the second pass, the copy under bash, passed' $?
fi
if [ "$failures" -ne 0 ]; then
    echo "$failures checks failed"
    exit 1
fi
echo "all checks passed"

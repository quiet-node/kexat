#!/bin/sh
# Test of host.sh. CI starts it on a GitHub-hosted runner: sh experiments/test-host.sh
# It is not run on a development machine (ADR 0042, amendment of 2026-12-25).
# It runs a copy of host.sh whose PATH holds only stand-ins for the macOS commands and a
# fixed list of ordinary tools, with a home in a temporary folder. It reaches no network,
# no guest and no real account, needs no root and changes nothing outside that folder.
# What the real macOS commands print is not tested here: the stand-ins print what their
# manual pages and earlier runs show, and host.sh stops on anything else.
set -u
unset CDPATH
here="$(cd "$(dirname "$0")" && pwd)" || exit 2
work="$(mktemp -d)" || exit 2
trap 'rm -rf "$work"' EXIT
cd "$work" || exit 2
mkdir -p bin scripts Volumes/UTM/UTM.app/Contents/Resources/qemu
echo app > Volumes/UTM/UTM.app/Contents/Info.plist
echo firmware > Volumes/UTM/UTM.app/Contents/Resources/qemu/hppa-firmware.img
export WORK="$work" CALLS="$work/calls"

failures=0
check() { # description, status of the test
    if [ "$2" -eq 0 ]; then
        echo "ok: $1"
    else
        echo "FAILED: $1"
        failures=$((failures + 1))
    fi
}

# ---- The copy ----
# Two lines differ: the PATH, and where a disk image is mounted.
sed -e "s#^PATH=.*#PATH=$work/bin#" -e 's#/\^\\/Volumes\\//#/\\/Volumes\\//#' "$here/host.sh" > scripts/host.sh
[ "$(diff "$here/host.sh" scripts/host.sh | grep -c '^>')" = 2 ] && [ "$(grep -c 'PATH=' scripts/host.sh)" = 1 ] &&
    grep -qx "PATH=$work/bin" scripts/host.sh && ! grep -q 'command -p' scripts/host.sh
check "the copy differs from host.sh in the two lines for the test, and finds commands only in bin/" $?
# Otherwise the copy could reach the real commands of the machine.
[ "$failures" -eq 0 ] || exit 1

# ---- Ordinary tools, by name. host.sh finds no other command. ----
for tool in cat cut dirname grep head mkdir sed sort tail tr wc; do
    ln -s "$(command -v "$tool")" "bin/$tool"
done
# One more, which can fail for the programs that start with the text of AWK_FAILS.
printf '#!/bin/sh\n[ -z "${AWK_FAILS-}" ] || case "$1" in "$AWK_FAILS"*) exit 2 ;; esac\nexec "%s" "$@"\n' "$(command -v awk)" > bin/awk
chmod +x bin/awk

# ---- Stand-ins. Each notes its call. ----
stub() {
    { printf '#!/bin/sh\nPATH=/usr/bin:/bin\necho "%s $*" >> "$CALLS"\n' "$1"; cat; } > "$work/bin/$1"
    chmod +x "$work/bin/$1"
}
# Two of them are the real tools, which can fail.
stub cmp <<'EOF'
[ -z "${CMP-}" ] || exit "$CMP"
exec cmp "$@"
EOF
stub ls <<'EOF'
for path; do :; done
[ -z "${LS_FAILS-}" ] || case "$path" in *"$LS_FAILS") echo "ls: $path: Operation not permitted" >&2; exit 1 ;; esac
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
# in the home of the test. FIND_NEW is one more path that a search of FIND_KIND lists, and
# FIND_SAYS its message, or 137 when it ends early without a word.
stub find <<'EOF'
all="$*"
case "$all" in *-maxdepth*) kind=state ;; *-prune*) kind=apps ;; *-user*) kind=outside ;; *) kind=other ;; esac
inside=""
while [ $# -gt 0 ]; do
    case "$1" in
        "$HOME") inside=yes; shift ;;
        /*) if [ "$kind" = state ]; then echo "$1"; fi; shift ;;
        *) break ;;
    esac
done
if [ -n "$inside" ]; then find "$HOME" "$@"; fi
case "$kind" in
    state) echo /Applications/Safari.app ;;
    apps) echo /Applications/Safari.app ;;
    outside) echo /private/var/folders/zz/tester ;;
esac
if [ "$kind" = "${FIND_KIND-none}" ]; then
    [ -z "${FIND_NEW-}" ] || echo "$FIND_NEW"
    case "${FIND_SAYS-}" in '') ;; 137) exit 137 ;; *) echo "find: $FIND_SAYS" >&2; exit 1 ;; esac
fi
EOF
stub pkgutil <<'EOF'
echo "${RECEIPTS-com.apple.pkg.Core}"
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
    find-identity) printf '%s     %s valid identities found\n' "${IDENTITY-}" "${IDENTITIES-0}" ;;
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
cat > scripts/verify-clean.sh <<'EOF'
echo "verify-clean.sh $*" >> "$CALLS"
echo "summary of the stand-in"
[ -z "${REVIEW-}" ] || echo "REVIEW: $REVIEW"
exit "${VERIFY-3}"
EOF

# ---- How a case runs ----
number=0
new_home() {
    number=$((number + 1))
    home="$work/home$number"
    mkdir -p "$home/Library/Keychains" "$home/Library/Logs/DiagnosticReports"
    echo x > "$home/Library/Keychains/login.keychain-db"
}
typed="kxguest
Guest Computer"
script="$work/scripts/host.sh"
run() { # the arguments of host.sh. The caller sets the variables of the stand-ins.
    : > "$CALLS"
    status=0
    printf '%s\n' "$typed" | env HOME="$home" /bin/sh "$script" "$@" > "$work/said" 2>&1 || status=$?
    # A command that is not in bin/ was called: a fault of host.sh, whatever the case expects.
    if grep -qi 'not found$' "$work/said"; then
        check "host.sh $* calls only the commands that the test knows: $(grep -i 'not found$' "$work/said" | head -n 1)" 1
    fi
}
with() { # one variable for a stand-in, then the command
    export "${1?}"
    given="${1%%=*}"
    shift
    "$@"
    unset "$given"
}
# The calls that can change something, in order, with the folders of the test cut out.
changes() {
    grep -E '^(curl|hdiutil|ditto|ssh) ' "$CALLS" | sed -e "s#$home#HOME#g" -e "s#$work#WORK#g"
}
# After a question the refusal is on the same line, because the answer comes from a pipe and
# not from a terminal, which would show it and its line end.
stopped() { # words of the refusal: one STOP line, the last one, and exit status 1
    [ "$status" -eq 1 ] && [ "$(grep -c 'STOP: ' "$work/said")" -eq 1 ] && tail -n 1 "$work/said" | grep -q "STOP: .*$1"
}
never() { # start of a call that must not have been made
    ! grep -q "^$1" "$CALLS"
}
prepared() { # a home in which "before" has run and the disk image is deleted
    new_home
    run before
    [ "$status" -eq 0 ] || check "the preparation of a case" 1
    rm -f "$home/UTM.dmg"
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
"$here/"* $tab" %s '* '*'* * *" *'* *-check.txt -$mode-$kind.txt" -iname
-print 0 0:* 1 1: 1:baseline 1:fda 1:override 1:package 3 44 Add CLEANUP.md Desktop Documents Downloads EOF
Extensions FAILED FOUND Password: README.md, Record Saved: Security, The \.Trash \.txt$
^/Users/Shared/" after" answer:\n", apps apps:* baseline baseline: baseline:baseline by check
commands: count crash-reports debugging debugging:exit* fda fda:baseline fda:fda
fingerprints fingerprints:exit* identities its keychain-files n outside-home outside-home:* override
override:fda override:override package" print probe receipts results setup touch-id
touch-id:exit* trust trust*:*'* trust*:exit* trust-admin trust-system
EOF
# Lines that call a command in another way, or that hold a text with the name of a command.
cat > exact <<'EOF'
    for command in hostname 'scutil --get ComputerName' 'scutil --get LocalHostName'; do
        name="$($command)" || stop "$command failed"
    checked="$(/bin/sh "$here/verify-clean.sh" -p invalid.kexat.spike -r '/Library/Application Support/KexatSpike' -a _kxspike -a _kxspike-parse -a _kxspike-courier 2>&1)"
        sleep)
$2
        $0 != ENVIRON["HERE"] && index($0, ENVIRON["HERE"] "/") != 1 && index($0, ENVIRON["REPORTS"]) != 1')"
. ./common.sh || exit 1
step() {
    "$@" 2>&1 | tee -a "$file"
step probe /bin/bash ./run.sh "$mode"
EOF
functions() { sed -n 's/^\([a-z_]*\)() .*/\1/p' "$1"; }
{ cat texts; ls bin; functions "$here/host.sh"; printf '%s\n' '[' case cd do done echo esac exit export false fi for printf pwd read return set umask; } > known-host
{ cat texts; functions "$here/F3-S3/guest.sh" | grep -vx step; printf '%s\n' '[' '[[' awk case cd continue die dirname do done echo esac exit fi for grep id local printf require_guest return set shift sysctl tee umask; } > known-guest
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
code="$(grep -v '^[[:space:]]*#' "$here/host.sh")"
# Limit: of the arguments that change something, only those named here and in unknown_words are found.
! printf '%s\n' "$code" | grep -qE -- '--insecure|defaults (write|delete)|scutil --set|pmset -[^g]|DevToolsSecurity -[^s]|bioutil -[^cr]'
check "host.sh gives no command an argument that is known to change a setting" $?
# These words may stand only in a text for the owner.
[ -z "$(printf '%s\n' "$code" | grep -E 'pbcopy|ssh-keygen -R|security delete-' | grep -vE '^[^"]*(stop|note [0-9]+ FOUND) "')" ]
check "host.sh only prints the commands that remove something" $?
[ "$(printf '%s\n' "$code" | grep -c 'https\{0,1\}://')" = 1 ] && printf '%s\n' "$code" | grep -qx 'utm_url=https://github.com/utmapp/UTM/releases/download/v5.0.9-2/UTM.dmg'
check "host.sh knows one address" $?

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
        stopped "${wrong#*:}" && [ -z "$(ls "$home" | grep -v '^Library$')" ] && [ -z "$(changes)" ]
        check "$mode stops, and writes nothing: $assignment" $?
    done
done

# ---- before ----
new_home
run before
[ "$status" -eq 0 ]
check "before ends with status 0 on a prepared account" $?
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
    printf '%s\n' "$password" | grep -qE '^throwaway-[0-9a-f]{12}$' || stop "no password could be made"
    printf '    %s\n\n' "$password"
EOF
)" ]
check "the password is only made, checked and shown, each time by the shell itself" $?
for word in 'Privacy & Security' 'Login Items & Extensions' 'Apple Watch' Bluetooth 'Remote Login' 'login keychain' 'names of your devices'; do
    grep -q "$word" "$work/said"
    check "before names what the owner records by hand: $word" $?
done
grep -qx /Applications/Safari.app "$home/state-before.txt" && grep -qx com.apple.pkg.Core "$home/state-before.txt" && grep -qx "$home/Library/Keychains" "$home/state-before.txt"
check "the saved state holds files and receipts" $?
! grep -q 'prevented by' "$home/settings-before.txt" && grep -q 'displaysleep' "$home/settings-before.txt"
check "the saved settings leave out who keeps the Mac awake" $?
before_files="$(cat "$home/state-before.txt" "$home/settings-before.txt" "$home/private-names.txt")"
run before
stopped 'exists already' && [ "$before_files" = "$(cat "$home/state-before.txt" "$home/settings-before.txt" "$home/private-names.txt")" ] && [ -z "$(changes)" ]
check "a second start of before stops and leaves the note as it is" $?

for file in state-before.txt settings-before.txt private-names.txt state-after.txt answers.txt kexat-results UTM.dmg Applications/UTM.app; do
    new_home
    mkdir -p "$home/Applications"
    ln -s /nowhere "$home/$file"
    run before
    stopped 'exists already' && [ -z "$(changes)" ] && [ -L "$home/$file" ]
    check "before stops when $file exists, as a dead link too" $?
done

new_home
with "FULL_NAME=Jos$(printf '\303\251') Tester" run before
[ "$status" -eq 0 ] && [ -z "$(LC_ALL=C tr -d '\n\40-\176' < "$home/private-names.txt")" ] && grep -qx Tester "$home/private-names.txt" && grep -q 'spelled in plain letters' "$work/said"
check "a name with an accent leaves its longest plain part, and is named for the owner to add" $?

# Each fault, the words of the refusal, and a call that must not follow it.
while IFS='|' read -r assignment words later; do
    new_home
    with "$assignment" run before
    stopped "$words" && never "$later" && ! grep -q 'throwaway-' "$work/said"
    check "before stops, and does not go on to \"$later\": $assignment" $?
done << 'EOF'
FULL_NAME=|no full name|curl
LISTED=|does not hold tester|curl
BIOUTIL=1|"fingerprints" failed|curl
SILENT=-c|"fingerprints" failed|curl
SILENT=-r|"touch-id" failed|curl
SILENT=-status|"debugging" failed|curl
SILENT=dump-trust-settings|"trust" failed|curl
PMSET=1|"sleep" failed|curl
PMSET_SAYS=|"sleep" failed: pmset -g does not start with the heading "System-wide power settings:"|curl
PMSET_SAYS=Currently in use:|does not start with the heading "System-wide power settings:"|curl
PMSET_SAYS=System-wide power settings:|does not print the heading "Currently in use:"|curl
TRUST_SAYS=The trust settings cannot be read.|"trust" failed|curl
RECEIPTS=other|not whole|curl
CURL=22|download of UTM failed|hdiutil
SUM=0000|Do not open this file|hdiutil
SUM=|Do not open this file|hdiutil
ATTACH=1|cannot be opened|ditto
VOLUME=/Volumes/Other|holds no UTM.app|ditto
VOLUME=|holds no UTM.app|ditto
DETACH=1|cannot be closed|codesign
CODESIGN=1|signature of .* is not valid|spctl
SPCTL=3|does not accept|openssl
RANDOM_HEX=|no password|nothing
EOF
new_home
export FIND_KIND=state FIND_SAYS=137
run before
unset FIND_KIND FIND_SAYS
stopped 'not whole' && never curl
check "before stops when find dies while it lists the files" $?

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
[ "$(changes | head -n 1)" = 'ssh kxguest@192.168.64.5 cat F3-S3-output.txt' ]
check "results asks the guest for its one package" $?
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
stopped 'exists already' && never 'ssh '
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
stopped 'did not finish' && never 'ssh '
check "results stops without the note of before" $?

# Each fault, the guest account that is typed, the words of the refusal, and a call that must
# not follow it.
echo text > "$work/broken.txt"
while IFS='|' read -r assignment guest words later; do
    prepared
    typed="$guest
Guest Computer"
    with "$assignment" run results 192.168.64.5
    stopped "$words" && never "$later"
    check "results stops, and does not go on to \"$later\": $assignment, guest account \"$guest\"" $?
done << EOF
ACCOUNT=other|kxguest|does not start with the name|ssh .*@
PACKAGE=$work/whole.txt|-oProxyCommand=x|short account name|ssh .*@
PACKAGE=$work/whole.txt|two words|short account name|ssh .*@
PACKAGE=$work/whole.txt||short account name|ssh .*@
SSH=1|kxguest|did not arrive.*rename the folder|cmp
PACKAGE=|kxguest|did not arrive|cmp
PACKAGE=$work/broken.txt|kxguest|something else than the results|cmp
EOF
prepared
typed="kxguest
Tester$(printf '\342\200\231')s Computer"
with SSH=1 run results 192.168.64.5
stopped 'did not arrive' && grep -q 'the computer name of the guest, spelled in plain letters' "$work/said"
check "results names what the owner adds by hand, also when it stops later" $?
typed="kxguest
Guest Computer"

# Hostile packages, each refused before a file of it is written: what is wrong, words of the
# output, and the commands that change the package of a whole run.
while IFS='|' read -r wrong words commands; do
    cat "$work/whole.txt" > "$work/hostile.txt"
    (cd "$work" && eval "$commands")
    prepared
    with "PACKAGE=$work/hostile.txt" run results 192.168.64.5
    stopped 'Nothing was unpacked' && grep -q "^$words" "$work/said" && [ "$(ls "$home/kexat-results")" = F3-S3-output.txt ] &&
        [ "$(wc -c < "$home/kexat-results/F3-S3-output.txt")" -le 20000001 ]
    check "results refuses a package with $wrong, before it unpacks" $?
done << 'EOF'
an unexpected name|unexpected name: kexat-screen/notes.txt|sed -i 's#^FILE .*/05-fda-probe.txt#FILE kexat-screen/notes.txt#' hostile.txt
a "._" file|unexpected name: |sed -i 's#/05-fda#/._05-fda#' hostile.txt
a path with ".."|unexpected name: |sed -i 's#^FILE .*/05-fda#FILE kexat-screen/../05-fda#' hostile.txt
an absolute path|unexpected name: /|sed -i 's#^FILE .*/05-fda#FILE /kexat-screen/05-fda#' hostile.txt
more behind a name|unexpected name: |sed -i 's#/05-fda-probe.txt$#& x#' hostile.txt
a name twice|twice: kexat-screen/06-fda-check.txt|sed -i 's#/05-fda-probe#/06-fda-check#' hostile.txt
an empty file|empty: kexat-screen/05-fda-probe.txt|sed -i '/05-fda-probe/{n;d;}' hostile.txt
an empty last file|empty: .*-override/summary.txt|sed -i 'N;$!P;$!D;s/.*\n//' hostile.txt
a line before the first name|unexpected line: :x|sed -i '1i :x' hostile.txt
a line without its mark|unexpected line: text|sed -i '2s/^://' hostile.txt
no END|the last line is not END|sed -i '$d' hostile.txt
an END without a line end|the last line does not end|truncate -s -1 hostile.txt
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
stopped 'not every file arrived whole'
check "results stops when the files that it wrote are not those of the package" $?

# Each file of a whole run, left out in turn: it is named, and no other.
sed -n 's/^FILE //p' "$work/whole.txt" > "$work/expected"
while read -r file; do
    part="${file##*[-/]}"
    case "$file" in *baseline*) mode=baseline ;; *fda*) mode=fda ;; *) mode=override ;; esac
    case "$file" in
        */01-*) text="the screen text of the setup" ;;
        *-baseline-check.txt) text="a second screen text of the baseline check" ;;
        kexat-screen/*) text="the screen text of the $mode ${part%.txt}" ;;
        *) text="$part of the $mode run" ;;
    esac
    awk -v out="FILE $file" '/^(FILE |END$)/ { skip = ($0 == out) } !skip' "$work/whole.txt" > "$work/less.txt"
    prepared
    with "PACKAGE=$work/less.txt" run results 192.168.64.5
    stopped 'Keep the guest' && [ "$(grep '^missing: ' "$work/said")" = "missing: $text" ]
    check "results names a missing file: $file" $?
done < "$work/expected"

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
grep -qx "verify-clean.sh -p invalid.kexat.spike -r /Library/Application Support/KexatSpike -a _kxspike -a _kxspike-parse -a _kxspike-courier" "$CALLS"
check "after runs the end check with the values of the spike identity" $?
! grep -qE '^security .*-[gw]( |$)' "$CALLS"
check "after never asks for the value of a keychain item" $?
# The table of CLEANUP.md and the sheet have the same rows.
[ "$(sed -n 's/^| \([0-9][0-9]*\) | \([^|]*\) |.*/\1|\2/p' "$here/CLEANUP.md" | sed 's/ *$//' | head -n 21)" = "$(sed -n "/^rows() {/,/^}/p" "$here/host.sh" | sed -n 's/^\([0-9]*|[^|]*\)|.*/\1/p')" ]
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

# One change each: the variable for a stand-in, the row, its result, and the exit status.
while IFS='|' read -r assignment n result code; do
    fetched
    with "$assignment" run after
    [ "$status" -eq "$code" ] && row "$n" "$result"
    check "after calls row $n $result: $assignment" $?
done << 'EOF'
CLIPBOARD=x|4|FOUND|1
PBPASTE=1|4|FAILED|1
KEYCHAIN=0|6|FOUND|1
KEYCHAIN=36|6|FAILED|1
LS_FAILS=Keychains|6|FAILED|1
VERIFY=1|9|FOUND|1
REVIEW=accounts|9|READ|3
VERIFY=0|9|FAILED|1
VERIFY=2|9|FAILED|1
VERIFY=4|9|FAILED|1
PS_EMPTY=1|9|FAILED|1
RECEIPTS=other|11|FAILED|1
PKGUTIL=1|11|FAILED|1
TRUST=Cert 0: Test Root|12|FOUND|1
TRUST_SAYS=The trust settings cannot be read.|12|FAILED|1
SILENT=dump-trust-settings|12|FAILED|1
SILENT=find-identity|12|FAILED|1
IDENTITY=  1) ABCDEF "Test"|12|FOUND|1
IDENTITIES=1|12|FOUND|1
IDENTITIES=10|12|FOUND|1
FINGERPRINTS=2|13|FOUND|1
BIOUTIL=1|13|FAILED|1
SILENT=-c|13|FAILED|1
SILENT=-r|13|FAILED|1
SILENT=-status|13|FAILED|1
PMSET=1|13|FAILED|1
PMSET_SAYS=|13|FAILED|1
PMSET_SAYS=Currently in use:|13|FAILED|1
NO_SOURCES=1|13|FAILED|1
DISPLAY_SLEEP=0|13|FOUND|1
SLEEP_DISABLED=1|13|FOUND|1
KNOWN=known|14|FOUND|1
KNOWN=none|14|clean|0
KNOWN=broken|14|FAILED|1
KNOWN=complaint|14|FAILED|1
UTM_VERSION=|16|FAILED|1
DEFAULTS=1|16|FAILED|1
LS_FAILS=DiagnosticReports|18|FAILED|1
EOF
fetched
with 'AWK_FAILS=new {' run after
for n in 6 10 11 14 15 18; do
    row "$n" FAILED
    check "row $n is never clean when the comparison fails" $?
done
fetched
with CLIPBOARD=clipboard-text run after
! grep -rq clipboard-text "$home" "$work/said"
check "after never shows what the clipboard holds" $?
fetched
with 'RECEIPTS=com.apple.pkg.Core
invalid.kexat.spike.pkg' run after
[ "$status" -eq 1 ] && row 11 FOUND
check "after calls row 11 FOUND for a new installer receipt" $?

# What find lists or says: only now, or before the run too; the kind of search, the new path,
# the message, row, result, status. A folder that nobody could search is never clean, except a
# closed folder outside the home that was closed before too (CLEANUP.md step 4.15).
while IFS='|' read -r since kind new says n result code; do
    [ "$since" = before ] || fetched
    export FIND_KIND="$kind" FIND_NEW="$new" FIND_SAYS="$says"
    [ "$since" = now ] || fetched
    run after
    unset FIND_KIND FIND_NEW FIND_SAYS
    [ "$status" -eq "$code" ] && row "$n" "$result"
    check "after calls row $n $result: $kind, \"$new$says\", $since" $?
done << 'EOF'
now|apps|/Applications/Spike.app||10|FOUND|1
now|outside|/Users/Shared/left||15|FOUND|1
now|outside|/private/tmp/left||15|FOUND|1
now|outside|/private/tmp/com.apple.launchd.x/Listeners||15|READ|3
now|outside|/private/var/folders/zz/new||15|READ|3
now|state|/Library/LaunchDaemons/x.plist||11|FOUND|1
now|state|/Library/Preferences/x.plist||14|READ|3
now|state|/Users/Shared/left||14|FOUND|1
now|state||137|11|FAILED|1
now|state||137|14|FAILED|1
now|apps||137|10|FAILED|1
now|outside||137|15|FAILED|1
now|other||/a/b: Operation not permitted|5|READ|3
now|other||/a/b: Permission denied|14|READ|3
now|other||/a/b: No such file or directory|5|clean|0
now|other||/a/b: Input/output error|5|FAILED|1
now|other||137|5|FAILED|1
now|other||137|14|FAILED|1
now|other||137|16|FAILED|1
now|outside||fts_read: Input/output error|15|FAILED|1
before|apps||/a/b: Operation not permitted|10|READ|3
before|apps||/a/b: Input/output error|10|FAILED|1
before|state||/a/b: Permission denied|14|READ|3
before|state||/a/b: Input/output error|14|FAILED|1
before|outside||/a/b: Permission denied|15|clean|0
before|outside||/a/b: Input/output error|15|FAILED|1
EOF

# The scripts in a folder of the home, as CLEANUP.md section 2 fetches them.
fetched
mkdir "$home/kexat-scripts.abc123"
cp scripts/host.sh scripts/verify-clean.sh "$home/kexat-scripts.abc123"
script="$home/kexat-scripts.abc123/host.sh"
run after
[ "$status" -eq 0 ] && row 14 clean
check "after leaves the folder of its own scripts out of row 14" $?
mkdir -p "$home/a/b/c/d"
echo x > "$home/a/b/c/d/kexat.txt"
run after
[ "$status" -eq 1 ] && grep -q 'name of the run: .*/a/b/c/d/kexat.txt' "$home/answers-2.txt"
check "after finds a name of the run elsewhere in the home" $?
fetched
cp scripts/host.sh scripts/verify-clean.sh "$home"
script="$home/host.sh"
run after
stopped 'folder of their own' && never find
check "after stops when its scripts lie in the home itself" $?
script="$work/scripts/host.sh"

# A clone may stay, and is for the owner to check (CLEANUP.md step 4.14).
fetched
mkdir -p "$home/src/clone/.git" "$home/src/clone/docs"
echo x > "$home/src/clone/docs/kexat.md"
run after
[ "$status" -eq 3 ] && row 14 READ && grep -q "clone, to be checked with git status --short --ignored: $home/src/clone\$" "$home/answers.txt" && ! grep -q 'name of the run' "$home/answers.txt"
check "after names a clone for the owner to check, and not each file of it" $?
echo x > "$home/src/kexat.txt"
run after
[ "$status" -eq 1 ] && row 14 FOUND "$home/answers-2.txt" && grep -q 'name of the run: .*/src/kexat.txt' "$home/answers-2.txt"
check "after finds a name of the run beside a clone" $?
fetched
mkdir -p "$home/Documents/clone/.git"
run after
[ "$status" -eq 3 ] && row 14 READ && grep -q "clone, to be checked with git status --short --ignored: $home/Documents/clone\$" "$home/answers.txt"
check "after names a new clone in Documents for the owner to check" $?
echo x > "$home/Documents/notes.txt"
run after
[ "$status" -eq 1 ] && row 14 FOUND "$home/answers-2.txt" && grep -q 'new since the run began: .*/Documents/notes.txt' "$home/answers-2.txt"
check "after finds a new file beside a clone in Documents" $?
fetched
mkdir -p "$home/.Trash/clone/.git"
run after
[ "$status" -eq 1 ] && row 14 FOUND
check "after calls row 14 FOUND for a clone in the Trash" $?

# A file that a run left in the home.
while IFS='|' read -r file n result code; do
    fetched
    mkdir -p "$home/$(dirname "$file")"
    echo x > "$home/$file"
    run after
    [ "$status" -eq "$code" ] && row "$n" "$result"
    check "after calls row $n $result: ~/$file" $?
done << 'EOF'
UTM.dmg|5|FOUND|1
Documents/a/b/c/guest.utm|5|FOUND|1
kexat-results/x.txt|14|FOUND|1
Downloads/notes.txt|14|FOUND|1
.Trash/notes.txt|14|FOUND|1
Library/Caches/x|14|READ|3
Library/Keychains/spike.keychain-db|6|FOUND|1
Library/LaunchAgents/x.plist|11|FOUND|1
Library/Logs/DiagnosticReports/UTM.ips|18|READ|3
Downloads/restore.ipsw|16|READ|1
.ssh/known_hosts.old|14|READ|3
EOF
fetched
truncate -s 1025M "$home/large"
run after
[ "$status" -eq 1 ] && row 5 FOUND
check "after calls row 5 FOUND for a file larger than 1 GB" $?

prepared
run after
[ "$status" -eq 3 ] && row 14 READ
check "after says so when no address of a guest was noted" $?
new_home
run after
stopped 'did not finish' && never find
check "after stops without the note of before" $?
fetched
echo x > "$home/state-before.txt"
run after
stopped 'not whole' && [ ! -e "$home/answers.txt" ]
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

if [ "$failures" -ne 0 ]; then
    echo "$failures checks failed"
    exit 1
fi
echo "all checks passed"

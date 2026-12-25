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
mkdir bin scripts Volumes Volumes/UTM Volumes/UTM/UTM.app Volumes/UTM/UTM.app/Contents
echo app > Volumes/UTM/UTM.app/Contents/Info.plist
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
for tool in awk cat cut dirname env grep gzip head ls mkdir sed sort tail tr uniq wc; do
    ln -s "$(command -v "$tool")" "bin/$tool"
done

# ---- Stand-ins. Each notes its call. ----
stub() {
    { printf '#!/bin/sh\nPATH=/usr/bin:/bin\necho "%s $*" >> "$CALLS"\n' "$1"; cat; } > "$work/bin/$1"
    chmod +x "$work/bin/$1"
}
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
# in the home of the test. FIND_SAYS is a message of find, FIND_NEW a path it lists.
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
    [ -z "${FIND_STATUS-}" ] || exit "$FIND_STATUS"
    [ -z "${FIND_SAYS-}" ] || { echo "find: $FIND_SAYS" >&2; exit 1; }
fi
EOF
stub pkgutil <<'EOF'
echo "${RECEIPTS-com.apple.pkg.Core}"
EOF
stub security <<'EOF'
case "$1" in
    dump-trust-settings)
        if [ "${2-}" = -s ]; then echo "Number of trusted certs = 1"; exit 0; fi
        if [ -n "${TRUST-}" ]; then echo "$TRUST"; exit 0; fi
        if [ -n "${TRUST_SAYS-}" ]; then echo "$TRUST_SAYS" >&2; exit 1; fi
        echo "SecTrustSettingsCopyCertificates: No Trust Settings were found." >&2
        exit 1
        ;;
    find-identity) printf '%s     0 valid identities found\n' "${IDENTITY-}" ;;
    find-generic-password | find-internet-password) exit "${KEYCHAIN-44}" ;;
    *) exit 1 ;;
esac
EOF
stub bioutil <<'EOF'
case "$1" in -c) echo "User 502: ${FINGERPRINTS-1} biometric template(s)" ;; -r) echo "Biometrics functionality: 1" ;; esac
exit "${BIOUTIL-0}"
EOF
stub pmset <<'EOF'
echo " sleep                1 (sleep prevented by ${AWAKE-coreaudiod})"
echo " displaysleep         ${DISPLAY_SLEEP-10}"
exit "${PMSET-0}"
EOF
stub DevToolsSecurity <<'EOF'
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
echo "$app: ${ASSESSED-accepted}" >&2
exit "${SPCTL-0}"
EOF
stub openssl <<'EOF'
echo "${RANDOM_HEX-0123456789ab}"
EOF
stub scp <<'EOF'
for to; do :; done
[ -z "${PACKAGE-}" ] || cp "$PACKAGE" "$to"
exit "${SCP-0}"
EOF
stub tar <<'EOF'
exec tar "$@"
EOF
stub pbpaste <<'EOF'
printf '%s' "${CLIPBOARD-}"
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
    none) echo "do_known_hosts: hostkeys_foreach failed: No such file or directory" >&2; exit 255 ;;
    *) echo "unreadable" >&2; exit 255 ;;
esac
EOF
stub defaults <<'EOF'
echo 5.0.9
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
    grep -E '^(curl|hdiutil|ditto|scp|tar) ' "$CALLS" | sed -e "s#$home#HOME#g" -e "s#$work#WORK#g"
}
stopped() { # words of the refusal: one STOP line, the last one, and exit status 1
    [ "$status" -eq 1 ] && [ "$(grep -c '^STOP: ' "$work/said")" -eq 1 ] && tail -n 1 "$work/said" | grep -q "^STOP: .*$1"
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

# ---- The text of host.sh ----
code="$(grep -v '^[[:space:]]*#' "$here/host.sh")"
! printf '%s\n' "$code" | grep -qwE 'sudo|rm|unlink|mv|cp|dd|chmod|chown|chflags|xattr|kill|pkill|killall|osascript|tccutil|launchctl|eval|exec|xargs|-delete|-exec|--insecure'
check "host.sh holds no command that deletes, moves, ends or takes over anything" $?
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
[ "$(ls "$home" | tr '\n' ' ')" = 'Applications Library UTM.dmg private-names.txt settings-before.txt state-before.txt ' ]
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
PMSET=1|"sleep" failed|curl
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
ASSESSED=rejected|does not plainly accept|openssl
RANDOM_HEX=|no password|nothing
EOF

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
}
pack() { # folder, package. Only files are in it, as guest.sh packs them.
    (cd "$1" && find kexat-screen kexat-spike-F3-S3 ! -type d | sort | tar -czPf "$2" -T -)
}
files "$work/whole"
pack "$work/whole" "$work/whole.tar.gz"

prepared
with "PACKAGE=$work/whole.tar.gz" run results 192.168.64.5
[ "$status" -eq 0 ] && [ "$(find "$home/kexat-results" -type f | wc -l)" -eq 19 ]
check "results fetches and unpacks a whole package" $?
[ "$(changes | head -n 1)" = 'scp kxguest@192.168.64.5:F3-S3-output.tar.gz HOME/kexat-results/F3-S3-output.tar.gz' ]
check "results asks the guest for its one package" $?
for name in kxguest 'Guest Computer' 192.168.64.5; do
    grep -qxF "$name" "$home/private-names.txt"
    check "results adds the guest to the names: $name" $?
done
prepared
printf 'My Phone' >> "$home/private-names.txt"
with "PACKAGE=$work/whole.tar.gz" run results 192.168.64.5
[ "$status" -eq 0 ] && grep -qx 'My Phone' "$home/private-names.txt" && grep -qx kxguest "$home/private-names.txt"
check "results keeps a name apart that was added by hand with no line end" $?
with "PACKAGE=$work/whole.tar.gz" run results 192.168.64.5
stopped 'exists already' && never scp
check "a second start of results stops" $?

mkdir "$work/twice"
files "$work/twice"
cp -R "$work/twice/kexat-spike-F3-S3/$stamp-fda" "$work/twice/kexat-spike-F3-S3/20270102T040405Z-fda"
pack "$work/twice" "$work/twice.tar.gz"
prepared
with "PACKAGE=$work/twice.tar.gz" run results 192.168.64.5
[ "$status" -eq 0 ]
check "results accepts a run that was repeated" $?

for address in '' 192.168.64 192.168.64.5.6 192.168.64.256 192.168.064.5 'x@192.168.64.5' -oProxyCommand=x guest.local fe80::1 '192.168.64.5 -r' '192.168.64.5
192.168.64.6'; do
    prepared
    with "PACKAGE=$work/whole.tar.gz" run results "$address"
    stopped 'IPv4' && never scp && [ ! -e "$home/kexat-results" ]
    check "results refuses the address \"$(printf '%s' "$address" | tr '\n' ' ')\"" $?
done

new_home
with "PACKAGE=$work/whole.tar.gz" run results 192.168.64.5
stopped 'did not finish' && never scp
check "results stops without the note of before" $?
prepared
with ACCOUNT=other run results 192.168.64.5
stopped 'does not start with the name' && never scp
check "results stops in another account than before" $?
for wrong in '-oProxyCommand=x' 'two words' ''; do
    prepared
    typed="$wrong
Guest Computer"
    with "PACKAGE=$work/whole.tar.gz" run results 192.168.64.5
    stopped 'short account name' && never scp
    check "results refuses the guest account \"$wrong\"" $?
done
typed="kxguest
Guest Computer"
prepared
with SCP=1 run results 192.168.64.5
stopped 'did not arrive.*rename the folder' && never tar
check "results stops when scp fails, and says how to try again" $?
prepared
typed="kxguest
Tester$(printf '\342\200\231')s Computer"
with SCP=1 run results 192.168.64.5
stopped 'did not arrive' && grep -q 'the computer name of the guest, spelled in plain letters' "$work/said"
check "results names what the owner adds by hand, also when it stops later" $?
typed="kxguest
Guest Computer"
prepared
with PACKAGE= run results 192.168.64.5
stopped 'did not arrive' && never tar
check "results stops when scp brings nothing" $?
echo text > "$work/broken.tar.gz"
prepared
with "PACKAGE=$work/broken.tar.gz" run results 192.168.64.5
stopped 'cannot be listed' && never 'tar -x'
check "results stops on a file that is no package" $?

# Hostile packages: refused by name, before anything is unpacked.
hostile() { # what is wrong, words before the refusal
    pack "$work/hostile" "$work/hostile.tar.gz"
    refused "$1" "$2"
}
refused() {
    prepared
    with "PACKAGE=$work/hostile.tar.gz" run results 192.168.64.5
    stopped 'Nothing was unpacked' && never 'tar -x' && grep -q "^$2" "$work/said" &&
        [ "$(ls "$home/kexat-results")" = F3-S3-output.tar.gz ]
    check "results refuses a package with $1, before it unpacks" $?
}
start_hostile() {
    rm -rf "$work/hostile" "$work/hostile.tar.gz"
    files "$work/hostile"
}
start_hostile
echo x > "$work/hostile/kexat-screen/notes.txt"
hostile 'an unexpected name' 'unexpected name: kexat-screen/notes.txt'
start_hostile
echo x > "$work/hostile/kexat-screen/._01-baseline-setup.txt"
hostile 'a "._" file' 'unexpected name: '
start_hostile
rm "$work/hostile/kexat-screen/05-fda-probe.txt"
ln -s /etc/hosts "$work/hostile/kexat-screen/05-fda-probe.txt"
hostile 'a link' 'not an ordinary file: '
start_hostile
rm "$work/hostile/kexat-screen/05-fda-probe.txt"
ln "$work/hostile/kexat-screen/01-baseline-setup.txt" "$work/hostile/kexat-screen/05-fda-probe.txt"
hostile 'a hard link' 'not an ordinary file: '
start_hostile
(cd "$work/hostile" && tar -czf "$work/hostile.tar.gz" kexat-screen kexat-spike-F3-S3)
refused 'folders' 'unexpected name: kexat-screen/'
start_hostile
echo x > "$work/outside.txt"
(cd "$work/hostile" && tar -czPf "$work/hostile.tar.gz" ../outside.txt)
refused 'a path with ".."' 'unexpected name: '
(cd "$work/hostile" && tar -czPf "$work/hostile.tar.gz" "$work/outside.txt")
refused 'an absolute path' 'unexpected name: /'
(cd "$work/hostile" && tar -czPf "$work/hostile.tar.gz" --transform='s#.*#kexat-screen/../../01-fda-check.txt#' kexat-screen/06-fda-check.txt)
refused 'a path that leaves by an expected folder' 'unexpected name: '
(cd "$work/hostile" && tar -czPf "$work/hostile.tar.gz" --transform='s#.*#kexat-screen/06-fda-check.txt#' kexat-screen/06-fda-check.txt kexat-screen/05-fda-probe.txt)
refused 'one name twice' 'twice in the package: '

start_hostile
head -c 21000000 /dev/zero > "$work/hostile/kexat-screen/05-fda-probe.txt"
hostile 'far too much in one file' ''

# Each file of a whole run, left out in turn.
(cd "$work/whole" && find . -type f | sort) > "$work/expected"
while read -r file; do
    start_hostile
    rm "$work/hostile/$file"
    pack "$work/hostile" "$work/hostile.tar.gz"
    prepared
    with "PACKAGE=$work/hostile.tar.gz" run results 192.168.64.5
    stopped 'Keep the guest' && grep -q '^missing: ' "$work/said"
    check "results names a missing file: $file" $?
done < "$work/expected"
start_hostile
: > "$work/hostile/kexat-spike-F3-S3/$stamp-fda/checks.txt"
pack "$work/hostile" "$work/hostile.tar.gz"
prepared
with "PACKAGE=$work/hostile.tar.gz" run results 192.168.64.5
stopped 'arrived whole' && grep -q '^empty or not unpacked: .*-fda/checks.txt' "$work/said"
check "results names an empty file" $?

# ---- after ----
fetched() { # a home as after a run whose results were taken away again
    prepared
    with "PACKAGE=$work/whole.tar.gz" run results 192.168.64.5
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
with AWAKE=other run after
[ "$status" -eq 0 ]
check "who keeps the Mac awake is no difference" $?

# One change each: the variable for a stand-in, the row, its result, and the exit status.
while IFS='|' read -r assignment n result code; do
    fetched
    with "$assignment" run after
    [ "$status" -eq "$code" ] && row "$n" "$result"
    check "after calls row $n $result: $assignment" $?
done << 'EOF'
CLIPBOARD=x|4|FOUND|1
KEYCHAIN=0|6|FOUND|1
KEYCHAIN=36|6|FAILED|1
VERIFY=1|9|FOUND|1
REVIEW=accounts|9|READ|3
VERIFY=0|9|FAILED|1
VERIFY=2|9|FAILED|1
VERIFY=4|9|FAILED|1
PS_EMPTY=1|9|FAILED|1
RECEIPTS=other|11|FAILED|1
TRUST=Cert 0: Test Root|12|FOUND|1
TRUST_SAYS=The trust settings cannot be read.|12|FAILED|1
IDENTITY=  1) ABCDEF "Test"|12|FOUND|1
FINGERPRINTS=2|13|FOUND|1
BIOUTIL=1|13|FAILED|1
PMSET=1|13|FAILED|1
DISPLAY_SLEEP=0|13|FOUND|1
KNOWN=known|14|FOUND|1
KNOWN=none|14|clean|0
KNOWN=broken|14|FAILED|1
EOF
fetched
with CLIPBOARD=clipboard-text run after
! grep -rq clipboard-text "$home" "$work/said"
check "after never shows what the clipboard holds" $?
fetched
with 'RECEIPTS=com.apple.pkg.Core
invalid.kexat.spike.pkg' run after
[ "$status" -eq 1 ] && row 11 FOUND
check "after calls row 11 FOUND for a new installer receipt" $?

# A new path, or a message of find: the kind of search, the path, the message, row, result, status.
while IFS='|' read -r kind new says n result code; do
    fetched
    export FIND_KIND="$kind" FIND_NEW="$new" FIND_SAYS="$says"
    run after
    unset FIND_KIND FIND_NEW FIND_SAYS
    [ "$status" -eq "$code" ] && row "$n" "$result"
    check "after calls row $n $result: $kind, \"$new$says\"" $?
done << 'EOF'
apps|/Applications/Spike.app||10|FOUND|1
outside|/Users/Shared/left||15|FOUND|1
outside|/private/var/folders/zz/new||15|READ|3
state|/Library/LaunchDaemons/x.plist||11|FOUND|1
state|/Library/Preferences/x.plist||14|READ|3
state|/Users/Shared/left||14|FOUND|1
other||/a/b: Operation not permitted|5|READ|3
other||/a/b: Permission denied|14|READ|3
other||/a/b: No such file or directory|5|clean|0
other||/a/b: Input/output error|5|FAILED|1
outside||fts_read: Input/output error|15|FAILED|1
EOF

# A message that find printed before the run too: a folder that nobody could search is never
# clean, except a closed folder outside the home (CLEANUP.md step 4.15).
while IFS='|' read -r kind says n result code; do
    export FIND_KIND="$kind" FIND_SAYS="$says"
    fetched
    run after
    unset FIND_KIND FIND_SAYS
    [ "$status" -eq "$code" ] && row "$n" "$result"
    check "after calls row $n $result when find said it before too: $kind, \"$says\"" $?
done << 'EOF'
apps|/a/b: Operation not permitted|10|READ|3
state|/a/b: Permission denied|14|READ|3
outside|/a/b: Permission denied|15|clean|0
apps|/a/b: Input/output error|10|FAILED|1
state|/a/b: Input/output error|14|FAILED|1
outside|/a/b: Input/output error|15|FAILED|1
EOF
for n in 5 14 16; do
    fetched
    export FIND_KIND=other FIND_STATUS=137
    run after
    unset FIND_KIND FIND_STATUS
    [ "$status" -eq 1 ] && row "$n" FAILED
    check "after calls row $n FAILED when find ends early without a word" $?
done

# The scripts in a folder of the home, as CLEANUP.md section 2 fetches them.
fetched
mkdir -p "$home/kexat-scripts.abc123" "$home/a/b/c/d"
cp scripts/host.sh scripts/verify-clean.sh "$home/kexat-scripts.abc123"
script="$home/kexat-scripts.abc123/host.sh"
run after
! grep -q 'name of the run: ' "$home/answers.txt"
check "after leaves the folder of its own scripts out of the names of the run" $?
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
.config/known_hosts.old|14|FOUND|1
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

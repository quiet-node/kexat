#!/bin/sh
# Test of verify-clean.sh with stand-ins for the macOS commands it calls. It needs
# only a POSIX shell with mktemp, no root, and changes nothing outside its temporary
# folder. On a Mac verify-clean.sh still lists the names in the real /Library
# folders, so a spike file that was left there makes the first case fail.
set -eu
here="$(cd "$(dirname "$0")" && pwd)"
work="$(mktemp -d)"
trap 'rm -rf "$work"' EXIT
mkdir "$work/bin" "$work/home"

stub() {
    { echo '#!/bin/sh'; cat; } > "$work/bin/$1"
    chmod +x "$work/bin/$1"
}
stub launchctl <<'EOF'
echo "nothing here"
EOF
stub pkgutil <<'EOF'
echo "com.apple.pkg.Core"
EOF
stub dscl <<'EOF'
case "$*" in *-list*) echo "root 0" ;; *) exit 1 ;; esac
EOF
# Like the real ps, cuts each line at the width of the terminal unless it gets -ww.
stub ps <<'EOF'
width=80
case "$1" in *ww*) width=4096 ;; esac
cut -c "1-$width" "$PS_LISTING"
EOF

failures=0
# $1 is a label, $2 the listing of ps, $3 the exit status that must follow.
expect() {
    printf '%s\n' "$2" > "$work/ps.txt"
    status=0
    PS_LISTING="$work/ps.txt" HOME="$work/home" PATH="$work/bin:$PATH" \
        "$here/verify-clean.sh" -p invalid.kexat.spike -r "$work/KexatSpike" \
        -a _kxspike -a _kxspike-parse -a _kxspike-courier > "$work/out.txt" 2>&1 || status=$?
    if [ "$status" -eq "$3" ]; then
        echo "ok: $1"
    else
        echo "FAILED: $1: exit status $status, expected $3"
        sed 's/^/    /' "$work/out.txt"
        failures=1
    fi
}

long='/Users/someone/Library/Developer/Xcode/DerivedData/Build-abcdefghijklmnop/Build/Products/Debug'
expect "nothing left" "1 root /sbin/launchd" 3
expect "a running program with the prefix" "7 someone /tmp/invalid.kexat.spike.app" 1
expect "the prefix far to the right in a long command line" "7 someone $long/invalid.kexat.spike.app" 1
exit "$failures"

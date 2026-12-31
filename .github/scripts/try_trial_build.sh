#!/bin/bash
# Shows what macOS does with the packed trial build after a download: which way of unpacking passes the quarantine mark on, whether the signature holds
# on another Mac, and whether the programs start with the mark. It changes no setting of the machine. A GitHub Mac runs with SIP off, so a start here
# does not prove a start on an owner's Mac.
# Usage: try_trial_build.sh FOLDER_WITH_ARCHIVE NEW_WORK_FOLDER
set -uo pipefail

packed=$1
work=$2
archive=kexat-0.0.1.tar.gz
# The form that Safari writes: flags, time in hex, program, id.
mark="0083;$(printf %x "$(date +%s)");Safari;$(uuidgen)"
mkdir "$work" || exit 1

title() { printf '\n== %s\n' "$1"; }
show_mark() { printf '%s: ' "${1#"$work/"}"; xattr -p com.apple.quarantine "$1" 2>/dev/null || echo "no mark"; }

# What a warning window of macOS says, if one is open.
window() {
  osascript -e 'with timeout of 10 seconds' -e 'tell application "System Events" to get {name of every static text, name of every button} of every window of (every process whose name is "CoreServicesUIAgent")' -e 'end timeout' 2>&1 | sed 's/^/  window: /'
}

# Runs a command for at most 15 seconds, since a dialog on the screen would hold it for good.
limited() {
  "$@" >"$work/out" 2>&1 &
  local pid=$! tick
  for tick in $(seq 30); do kill -0 "$pid" 2>/dev/null || break; sleep 0.5; done
  if kill -0 "$pid" 2>/dev/null; then window; fi
  if kill -9 "$pid" 2>/dev/null; then wait "$pid" 2>/dev/null; echo "held for 15 seconds, then stopped"; else wait "$pid"; echo "exit code $?"; fi
  sed 's/^/  | /' "$work/out"
}

# Starts the program in the Terminal app, as an owner does. Terminal opens the small script, which carries no mark.
in_terminal() {
  local script="$work/$1.command" answer="$work/$1.answer" tick
  printf '#!/bin/bash\n"%s" >"%s" 2>&1\necho "exit code $?" >>"%s"\n' "$2" "$answer" "$answer" >"$script"
  chmod +x "$script"
  open -a Terminal "$script" || echo "Terminal did not open"
  for tick in $(seq 40); do grep -q '^exit code' "$answer" 2>/dev/null && break; sleep 0.5; done
  grep -q '^exit code' "$answer" 2>/dev/null || { echo "no end within 20 seconds"; window; }
  sed 's/^/  | /' "$answer" 2>/dev/null
}

title "The machine"
sw_vers
csrutil status
spctl --status
/usr/bin/python3 --version

title "The checksum"
(cd "$packed" && shasum -a 256 -c "$archive.sha256") || exit 1

title "Which tools set the mark on a download"
curl -s -o "$work/by-curl.tar.gz" "file://$packed/$archive"
show_mark "$work/by-curl.tar.gz"
show_mark "$packed/$archive"

title "Which way of unpacking passes the mark on"
mkdir "$work/tar" "$work/finder" "$work/plain"
cp "$packed/$archive" "$work/tar/"
cp "$packed/$archive" "$work/finder/"
cp "$packed/$archive" "$work/plain/"
xattr -w com.apple.quarantine "$mark" "$work/tar/$archive"
xattr -w com.apple.quarantine "$mark" "$work/finder/$archive"
show_mark "$work/tar/$archive"
(cd "$work/tar" && tar -xzf "$archive")
(cd "$work/plain" && tar -xzf "$archive")
open -g -a "Archive Utility" "$work/finder/$archive"
for tick in $(seq 60); do [ -e "$work/finder/kexat-0.0.1/kexatd" ] && break; sleep 0.5; done
sleep 2
for way in tar finder plain; do for name in kexat kexatd; do show_mark "$work/$way/kexat-0.0.1/$name"; done; done

title "The signature on this Mac"
for name in kexat kexatd; do codesign --verify --strict --verbose=2 "$work/plain/kexat-0.0.1/$name" 2>&1; done
codesign --display --verbose=2 "$work/plain/kexat-0.0.1/kexat" 2>&1 | grep -E '^(Identifier|CodeDirectory|Signature)'

# Copies with a known state, whatever the ways of unpacking did. macOS remembers a program that it has let through, so each copy is signed under a name
# of its own and counts as a new program, and the marked ones start first.
for state in both second none; do
  cp -R "$work/plain/kexat-0.0.1" "$work/$state"
  for name in kexat kexatd; do codesign --force --sign - --options runtime --identifier "trial-$state-$name" "$work/$state/$name" 2>/dev/null || exit 1; done
done
for file in both/kexat both/kexatd second/kexatd; do xattr -w com.apple.quarantine "$mark" "$work/$file"; done

title "What Gatekeeper says, without a start"
for state in both none; do echo "$state:"; spctl --assess --type execute --verbose=4 "$work/$state/kexat" 2>&1 | sed 's/^/  | /'; done

for state in both second none; do
  title "Start from a script, mark on: $state"
  limited "$work/$state/kexat"
  title "Start in Terminal, mark on: $state"
  in_terminal "$state" "$work/$state/kexat"
done
show_mark "$work/both/kexat"
show_mark "$work/both/kexatd"

# Without a refusal here, this Mac refuses nothing, and the starts above show nothing.
title "Control: an app with the mark, opened as from Finder"
app="$work/Control.app"
mkdir -p "$app/Contents/MacOS"
cp "$work/plain/kexat-0.0.1/kexatd" "$app/Contents/MacOS/control"
printf '%s\n' '<?xml version="1.0" encoding="UTF-8"?>' '<plist version="1.0"><dict><key>CFBundleExecutable</key><string>control</string><key>CFBundleIdentifier</key><string>test.control</string><key>CFBundlePackageType</key><string>APPL</string></dict></plist>' >"$app/Contents/Info.plist"
codesign --force --sign - "$app" 2>&1
xattr -w -r com.apple.quarantine "$mark" "$app"
limited open -W --stdout "$work/control.answer" "$app"
sed 's/^/  | /' "$work/control.answer" 2>/dev/null
spctl --assess --type execute --verbose=4 "$app" 2>&1 | sed 's/^/  | /'

title "What the system logged"
log show --last 5m --info --style compact --predicate 'process == "syspolicyd"' 2>/dev/null | grep -i -E 'trial|kexat|control|prompt|denied|not allowed|quarantine' | cut -c1-240 | tail -40
ps -axo comm | grep -E 'CoreServicesUIAgent|Terminal.app|Archive Utility' | sort -u
exit 0

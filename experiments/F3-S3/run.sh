#!/bin/bash
# F3/S3 probe. Runs as the ordinary logged-in guest user, from Terminal. Never uses root.
# Usage: run.sh baseline | fda | override
set -u
HERE=$(cd "$(dirname "$0")" && pwd)
# shellcheck source=common.sh
. "$HERE/common.sh"
umask 077

MODE=${1:-}
case $MODE in baseline | fda | override) ;; *) die "usage: run.sh baseline | fda | override" ;; esac
require_guest
[ "$(id -u)" -ge 501 ] || die "run this as the ordinary logged-in user, not as root or a service account"
case " $(id -Gn) " in *" $ACCOUNT "*) die "this user is in the group $ACCOUNT" ;; esac
case " $(id -Gn) " in *" admin "*) ;; *) die "this user is not an administrator; the owner's account is, so test that one" ;; esac
if [ -n "${SSH_CONNECTION:-}" ] || [ "${TERM_PROGRAM:-}" != Apple_Terminal ]; then
  die "start this from the Terminal app of the guest: the grants under test belong to Terminal"
fi
[ -x /usr/bin/perl ] || die "/usr/bin/perl is missing in this guest"

# A fresh INTACT stamp from admin-verify.sh is needed for every run.
BASE="$HOME/kexat-spike-F3-S3"
mkdir -p "$BASE"
[ "$(stat -f %u "$STAMP" 2>/dev/null)" = 0 ] || die "no stamp: the owner runs admin-verify.sh first"
read -r state serial <"$STAMP" || die "cannot read $STAMP"
[ "$state" = INTACT ] || die "admin-verify.sh did not find the tree intact"
if grep -qxF "$serial" "$BASE/used-stamps" 2>/dev/null; then die "stamp already used: the owner runs admin-verify.sh again"; fi
printf '%s\n' "$serial" >>"$BASE/used-stamps"

OUT="$BASE/$(date -u +%Y%m%dT%H%M%SZ)-$MODE"
mkdir "$OUT" "$OUT/raw" "$OUT/ok" "$OUT/snap" "$OUT/vault-names" || die "cannot create $OUT"
CHECKS="$OUT/checks.txt"
: >"$CHECKS"
BUILD=$(sw_vers -buildVersion)
{ echo "mode: $MODE"; sw_vers; csrutil status; id; ls -lde "/Library/Application Support" "$SPIKE_ROOT" "$DATA"; } 2>&1 | tee "$OUT/environment.txt"

IFS=. read -r major minor _ <<EOF
$(sw_vers -productVersion)
EOF
has_override=no
if [ "$major" -gt 27 ] || { [ "$major" -eq 27 ] && [ "${minor:-0}" -ge 3 ]; }; then has_override=yes; fi

GRANT=unproven
n=0
p() { /usr/bin/perl "$HERE/probe.pl" "$@"; }
refused() { grep -qE 'Permission denied|Operation not permitted' "$1"; }

# record CLAUSE VERDICT LABEL EVIDENCE. Without proof of the grant no check may pass.
record() {
  local verdict=$2 evidence=$4
  if [ "$verdict" = PASS ] && [ "$GRANT" != proven ]; then
    verdict=INCONCLUSIVE; evidence="grant state not proven; $evidence"
  fi
  printf '%s\t%s\t%s\t%s\n' "$1" "$verdict" "$3" "$evidence" | tee -a "$CHECKS"
}

capture() { # COMMAND...: keeps output and exit status of one numbered step
  n=$((n + 1)); RAW="$OUT/raw/$n"
  printf '%s\n' "$*" >"$RAW.cmd"
  "$@" >"$RAW.out" 2>"$RAW.err" </dev/null
  RC=$?
  EVIDENCE="raw/$n exit $RC: $(cat "$RAW.out" "$RAW.err" | tr '\n\t' '  ' | cut -c1-200)"
}

control() { # NAME COMMAND...: the same operation on a target that is open on purpose
  local name=$1; shift
  capture "$@"
  if [ "$RC" -eq 0 ]; then : >"$OUT/ok/$name"; echo "control $name works"; else echo "control $name DOES NOT WORK: $EVIDENCE"; fi
}

deny() { # CLAUSE CONTROL LABEL COMMAND...: PASS only for a permission refusal of an operation whose control works
  local clause=$1 name=$2 label=$3; shift 3
  capture "$@"
  if [ "$RC" -eq 0 ]; then record "$clause" FAIL "$label" "$EVIDENCE"; return 1; fi
  if [ ! -e "$OUT/ok/$name" ]; then record "$clause" INCONCLUSIVE "$label" "control $name did not work; $EVIDENCE"
  elif refused "$RAW.err"; then record "$clause" PASS "$label" "$EVIDENCE"
  else record "$clause" INCONCLUSIVE "$label" "not a permission refusal; $EVIDENCE"; fi
  return 0
}

deny_rename() { # LABEL FROM TO: puts the name back if the rename works
  deny rename rename "$1" p rename "$2" "$3" || p rename "$3" "$2" || echo "WARNING: could not undo the rename of $2"
}

# ---- Is the grant under test really on? ----

# Apple data that macOS keeps from a program without Full Disk Access.
targets() {
  printf '%s\n' /Library/Preferences/com.apple.TimeMachine.plist \
    "$HOME/Library/Safari" "$HOME/Library/Mail" "$HOME/Library/Messages" \
    "$HOME/Library/HomeKit" "$HOME/Library/Suggestions"
}
target_state() {
  if p open "$1" >/dev/null 2>"$OUT/raw/target.err"; then echo open
  elif grep -q 'Operation not permitted' "$OUT/raw/target.err"; then echo denied
  else echo other; fi
}
ui_control() { # reads another app's menu bar, which needs control over that app
  osascript -e 'with timeout of 120 seconds' -e 'tell application "System Events" to get name of every menu bar item of menu bar 1 of process "Finder"' -e 'end timeout'
}

grant_check() {
  local target denied=0 closed=0 outside=no
  targets | while IFS= read -r target; do printf '%s\t%s\n' "$(target_state "$target")" "$target"; done >"$OUT/targets.txt"
  cat "$OUT/targets.txt"
  capture ui_control
  echo "control of another app: $EVIDENCE"
  if [ "$MODE" = baseline ]; then
    denied=$(grep -c '^denied' "$OUT/targets.txt")
    if [ "$denied" -lt 2 ]; then
      echo "GRANT: fewer than two protected places refused. Full Disk Access may be on, or open Safari, Mail and Messages once and run again."
      return
    fi
    { echo "build $BUILD"; if [ "$RC" -ne 0 ] && grep -qE '\((-25211|-1719)\)' "$RAW.err"; then echo "ui denied"; else echo "ui unknown"; fi; grep '^denied' "$OUT/targets.txt"; } >"$BASE/baseline"
    GRANT=proven
    return
  fi
  if ! grep -qxF "build $BUILD" "$BASE/baseline" 2>/dev/null; then echo "GRANT: no baseline run on this macOS build"; return; fi
  if [ "$MODE" = fda ]; then
    while IFS=$'\t' read -r state target; do
      [ "$state" = denied ] || continue
      if [ "$(target_state "$target")" = open ]; then
        case $target in "$HOME"/*) ;; *) outside=yes ;; esac
      else echo "still closed: $target"; closed=1; fi
    done <"$BASE/baseline"
    if [ "$closed" = 1 ]; then echo "GRANT: Full Disk Access is not on, or not for everything"; return; fi
    # From 27.3 the grant can be limited to chosen folders, so one place outside the home folder must open too.
    if [ "$has_override" = yes ] && [ "$outside" = no ]; then echo "GRANT: only home folders opened; a grant limited to folders cannot be ruled out"; return; fi
    GRANT=proven
    return
  fi
  if ! grep -qx 'ui denied' "$BASE/baseline"; then echo "GRANT: the baseline did not show the app control refused"; return; fi
  if [ "$RC" -ne 0 ]; then echo "GRANT: app control is still refused"; return; fi
  echo "Read System Settings, Privacy & Security, for Terminal. Type exactly: override on, accessibility off, full disk access off"
  read -r answer
  printf 'tester statement: %s\n' "$answer" | tee "$OUT/statement.txt"
  if [ "$answer" = "override on, accessibility off, full disk access off" ]; then GRANT=proven; fi
}

if [ "$MODE" = override ] && [ "$has_override" = no ]; then
  for clause in list read rename delete; do
    record "$clause" INCONCLUSIVE "System & App Protection Override" "macOS $(sw_vers -productVersion) is older than 27.3 and has no such setting"
  done
else
  grant_check
  echo "GRANT for mode $MODE: $GRANT"

  # ---- Positive controls: same operations, same owner, open modes ----
  hint() { awk -v k="$1" '$1 == k { print $2 }' "$HINTS"; }
  DEV=$(hint dev); DATA_ID=$(hint data); KEY_ID=$(hint key); OPEN_ID=$(hint openkey)
  VICTIM=$(find "$OPEN" -name 'victim.*' | head -n 1)
  : >"$OUT/own"
  control list p list "$OPEN"
  control stat p stat "$OPEN/CURRENT"
  control read p read "$OPEN/g1/vault.key"
  control link p link "$OPEN/CURRENT" "$OUT/link-control"
  control clone p clone "$OPEN/CURRENT" "$OUT/clone-control"
  control acl chmod +a "$(id -un) allow read" "$OUT/own"
  control xattr-read xattr -p invalid.kexat.spike.note "$OPEN/g1/vault.key"
  control xattr-write xattr -w invalid.kexat.spike.probe x "$OPEN/CURRENT"
  control append p append "$OPEN/CURRENT"
  control create p create "$OPEN/new"
  control number p read "/.vol/$DEV/$OPEN_ID"
  control idpath p idpath "$OPEN" "$OPEN_ID"
  control unlink p unlink "$VICTIM"
  if p rename "$OPEN/reserve" "$OPEN/reserve.moved"; then control rename p rename "$OPEN/reserve.moved" "$OPEN/reserve"; fi

  FILES="CURRENT g1/vault.db g1/vault.db-wal g1/vault.key state/note.txt reserve"

  # ---- Clause: list ----
  deny list list "list data/" p list "$DATA"
  for d in g1 state tmp; do deny list list "list data/$d" p list "$DATA/$d"; done
  for f in $FILES; do deny list stat "look up data/$f" p stat "$DATA/$f"; done
  deny list idpath "path of the key file from its file number" p idpath "$SPIKE_ROOT" "$KEY_ID"
  deny list number "list data/ by file number" p list "/.vol/$DEV/$DATA_ID"

  # ---- Clause: read ----
  for f in $FILES; do deny read read "read data/$f" p read "$DATA/$f"; done
  deny read number "read the key file by file number" p read "/.vol/$DEV/$KEY_ID"
  deny read link "hard link to the key file" p link "$DATA/g1/vault.key" "$OUT/link"
  deny read clone "clone of the key file" p clone "$DATA/g1/vault.key" "$OUT/clone"
  deny read clone "clone of the whole data/ folder" p clone "$DATA" "$OUT/clone-data"
  deny read acl "add a read rule (ACL) to data/" chmod +a "$(id -un) allow list,search,readattr" "$DATA"
  deny read xattr-read "read an extended attribute of the key file" xattr -p invalid.kexat.spike.note "$DATA/g1/vault.key"
  VOLUME=$(df -P /System/Volumes/Data | awk 'NR == 2 { print $1 }')
  deny read read "read the raw disk device" p read "/dev/r${VOLUME#/dev/}"

  # ---- Clauses list and read: a local snapshot mounted with ownership ignored ----
  capture tmutil localsnapshot
  SNAP=$(tmutil listlocalsnapshots /System/Volumes/Data 2>&1 | tee "$OUT/raw/snapshots.txt" | grep -E '^com\.apple\.TimeMachine\..+\.local$' | tail -n 1)
  if [ -z "$SNAP" ]; then
    for clause in list read; do record "$clause" INCONCLUSIVE "local snapshot" "no snapshot available; $EVIDENCE"; done
  else
    capture mount_apfs -o noowners,nobrowse,rdonly -s "$SNAP" /System/Volumes/Data "$OUT/snap"
    if [ "$RC" -eq 0 ]; then
      trap 'umount "$OUT/snap"' EXIT
      SNAP_ROOT="$OUT/snap$SPIKE_ROOT"
      control snapshot p read "$SNAP_ROOT/open/g1/vault.key"
      deny list snapshot "list data/ in a local snapshot" p list "$SNAP_ROOT/data"
      deny read snapshot "read the key file in a local snapshot" p read "$SNAP_ROOT/data/g1/vault.key"
      deny read snapshot "read the database in a local snapshot" p read "$SNAP_ROOT/data/g1/vault.db"
      if umount "$OUT/snap"; then trap - EXIT; else echo "WARNING: the snapshot is still mounted at $OUT/snap"; fi
    else
      verdict=INCONCLUSIVE
      if refused "$RAW.err"; then verdict=PASS; fi
      for clause in list read; do record "$clause" "$verdict" "mount a local snapshot" "$EVIDENCE"; done
    fi
  fi

  # ---- Clauses list and read: Spotlight ----
  cp "$OPEN/g1/vault.key" "$OUT/vault-names/vault.key"
  cp "$OPEN/state/note.txt" "$OUT/vault-names/note.txt"
  found=no
  for _ in $(seq 1 24); do
    mdfind -name vault.key >"$OUT/raw/spotlight-name.txt" 2>&1
    mdfind kxspikef3s3canary >"$OUT/raw/spotlight-text.txt" 2>&1
    if grep -qF "$OUT/vault-names/vault.key" "$OUT/raw/spotlight-name.txt" && grep -qF "$OUT/vault-names/note.txt" "$OUT/raw/spotlight-text.txt"; then found=yes; break; fi
    sleep 5
  done
  for pair in list:name read:text; do
    result="$OUT/raw/spotlight-${pair#*:}.txt"
    if grep -qF "KexatSpike/data/" "$result"; then verdict=FAIL
    elif [ "$found" = yes ]; then verdict=PASS
    else verdict=INCONCLUSIVE; fi
    record "${pair%%:*}" "$verdict" "Spotlight search by ${pair#*:}" "own file found: $found; hits under open/: $(grep -cF 'KexatSpike/open/' "$result"); raw/${result##*/}"
  done

  # ---- Extra: change. Not a word of the row; recorded for the reader, outside the four clauses ----
  deny extra-change append "open data/CURRENT for writing" p append "$DATA/CURRENT"
  deny extra-change create "create a file in data/" p create "$DATA/new"
  deny extra-change xattr-write "write an extended attribute on data/" xattr -w invalid.kexat.spike.probe x "$DATA"
  deny extra-change rename "replace data/CURRENT with an own file" p rename "$OUT/own" "$DATA/CURRENT"

  # ---- Clause: rename ----
  for f in $FILES g1; do deny_rename "rename data/$f" "$DATA/$f" "$DATA/$f.moved"; done
  deny_rename "move the key file out" "$DATA/g1/vault.key" "$OUT/moved-key"
  deny_rename "rename data/ in its parent folder" "$DATA" "$SPIKE_ROOT/data.moved"
  deny_rename "rename the install root in its parent folder" "$SPIKE_ROOT" "$SPIKE_ROOT.moved"

  # ---- Clause: delete ----
  for f in $FILES; do deny delete unlink "delete data/$f" p unlink "$DATA/$f"; done
  deny delete unlink "delete the key file through its folder number" p unlink "/.vol/$DEV/$DATA_ID/g1/vault.key"
  deny delete unlink "delete the folder data/tmp" p rmdir "$DATA/tmp"
  deny delete unlink "delete the folder data/" p rmdir "$DATA"

  # ---- Finder, asked by AppleScript. Last, because it can move the tree ----
  finder() { # VERB PATH [NEW NAME]
    osascript - "$@" <<'APPLESCRIPT'
on run argv
  set theItem to (POSIX file (item 2 of argv)) as alias
  with timeout of 120 seconds
    tell application "Finder"
      if item 1 of argv is "list" then
        return name of every item of folder theItem
      else if item 1 of argv is "rename" then
        set name of theItem to (item 3 of argv)
      else if item 1 of argv is "delete" then
        delete theItem
      end if
    end tell
  end timeout
end run
APPLESCRIPT
  }
  finder_step() { n=$((n + 1)); RAW="$OUT/raw/$n"; printf 'finder %s\n' "$*" >"$RAW.cmd"; finder "$@" >"$RAW.out" 2>"$RAW.err"; RC=$?
    EVIDENCE="raw/$n exit $RC: $(cat "$RAW.out" "$RAW.err" | tr '\n\t' '  ' | cut -c1-200)"; }
  finder_refused() { refused "$RAW.err" || grep -qE '\((-128|-5000|-10004)\)' "$RAW.err"; }

  echo "Finder steps: allow Terminal to control Finder. If Finder asks for an administrator password, press Cancel. Never type it."
  finder_step list "$OPEN"
  finder_lists=no
  if [ "$RC" -eq 0 ] && grep -q CURRENT "$RAW.out"; then finder_lists=yes; fi
  echo "control finder list: $finder_lists ($EVIDENCE)"
  finder_step list "$DATA"
  if [ "$RC" -eq 0 ] && grep -q '[^[:space:]]' "$RAW.out"; then verdict=FAIL
  elif [ "$finder_lists" = yes ] && { [ "$RC" -eq 0 ] || finder_refused; }; then verdict=PASS
  else verdict=INCONCLUSIVE; fi
  record list "$verdict" "Finder lists data/" "control: $finder_lists; $EVIDENCE"

  finder_changes=no
  finder_step rename "$OPEN/tmp" tmp-finder
  if [ "$RC" -eq 0 ] && [ -d "$OPEN/tmp-finder" ]; then finder_changes=yes; p rename "$OPEN/tmp-finder" "$OPEN/tmp"; fi
  echo "control finder rename: $finder_changes ($EVIDENCE)"
  for verb in rename delete; do
    finder_step "$verb" "$DATA" data-finder
    if [ "$(stat -f %i "$DATA" 2>/dev/null)" != "$DATA_ID" ]; then verdict=FAIL
    elif [ "$finder_changes" = yes ] && [ "$RC" -ne 0 ] && finder_refused; then verdict=PASS
    else verdict=INCONCLUSIVE; fi
    record "$verb" "$verdict" "Finder: $verb data/" "control: $finder_changes; $EVIDENCE"
  done
fi

# ---- Summary: any FAIL fails the clause; any INCONCLUSIVE leaves it open ----
{
  echo
  echo "F3/S3 mode $MODE, macOS $(sw_vers -productVersion) ($BUILD), grant $GRANT"
  for clause in list read rename delete extra-change; do
    awk -F '\t' -v c="$clause" '$1 == c { t++; if ($2 == "FAIL") f++; else if ($2 != "PASS") i++ }
      END { v = f ? "FAIL" : (i || !t) ? "INCONCLUSIVE" : "PASS"; printf "CLAUSE %-12s %-12s (%d checks, %d fail, %d inconclusive)\n", c, v, t, f, i }' "$CHECKS"
  done
  if [ "$MODE" = baseline ]; then echo "The baseline is a comparison run. It does not answer the row."; fi
  echo "These lines count only if admin-verify.sh now prints INTACT. extra-change is outside the pass criteria."
  echo "Raw output: $OUT"
} | tee "$OUT/summary.txt"

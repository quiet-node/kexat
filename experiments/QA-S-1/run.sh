#!/bin/bash
# QA/S-1: what can a disposable macOS guest do?
# Runs only in a guest, in its Terminal, as the ordinary guest user. It never asks for root.
# Each phase follows a step that a person does; README.md gives the order.
set -u
umask 077
export PATH=/usr/bin:/bin:/usr/sbin:/sbin LC_ALL=C

HERE=$(cd "$(dirname "$0")" && pwd) || exit 2
PHASE=${1:-}
ME=$(id -un)
LOGIN_USER=kxspikeu
STARTS="/Library/Application Support/KexatSpike/qa-s-1-log/starts.log"
PROTECTED="$HOME/Library/Safari"

stop() { echo "INCONCLUSIVE | setup | $1"; exit 2; }

[ "$(sysctl -n kern.hv_vmm_present 2>/dev/null)" = 1 ] || stop "not a guest: refusing to start"
[ "$(id -u)" != 0 ] || stop "run as the ordinary guest user, not as root"
[ -z "${SSH_CONNECTION:-}" ] || stop "run in the Terminal window of the guest, not over SSH"
[ -t 0 ] || stop "a person has to answer questions: run it in a Terminal window"
case "$PHASE" in
  control | base | plant | restored | before-reboot | after-reboot | after-login | hardware | pair) ;;
  *) stop "usage: run.sh control|base|plant [RECEIPT]|restored CODE|before-reboot|after-reboot|after-login|hardware|pair" ;;
esac

OUT="$HOME/invalid.kexat.spike.qa-s-1"
mkdir -p "$OUT" || stop "cannot create the output directory"
LOG="$OUT/$PHASE-$(date +%Y%m%d-%H%M%S).txt"
say() { echo "$*" | tee -a "$LOG"; }
result() { say "$1 | $2 | $3"; }
halt() { result INCONCLUSIVE "$PHASE" "$1"; exit 2; }
say "$(sw_vers)"
say "$(csrutil status)"
say "model $(sysctl -n hw.model)"
# With SIP off the privacy permissions are not enforced as on a user's Mac.
[ "$(csrutil status)" = "System Integrity Protection status: enabled." ] || halt "SIP is not plainly enabled"

BOOT=$(sysctl -n kern.bootsessionuuid)
BOOT_TIME=$(sysctl -n kern.boottime | sed 's/^{ sec = \([0-9]*\),.*/\1/')
[ -n "$BOOT" ] && [ -n "$BOOT_TIME" ] || halt "cannot read the boot session"
say "boot session $BOOT, boot time $BOOT_TIME"

# Prints yes, no or none. Only a typed y or n counts.
ask() {
  local answer=""
  printf '%s [y/n] ' "$1" >&2
  read -r answer
  case "$answer" in y | Y) echo yes ;; n | N) echo no ;; *) echo none ;; esac
}

# Full Disk Access of this Terminal: the guest user owns the Safari folder, so only the
# privacy system can answer "Operation not permitted". A missing folder is "unknown".
fda_read() {
  local error
  if error=$( { ls "$PROTECTED" >/dev/null; } 2>&1); then
    echo granted
  else
    case "$error" in *"Operation not permitted"*) echo denied ;; *) echo "unknown: $error" ;; esac
  fi
}

console_sessions() { last "$1" | grep -c ' console '; }
marker_code() { printf '%s' "$1$(cat "$OUT/base-marker")" | shasum -a 256 | cut -c1-8; }

# Saves what the next phase compares with: boot session, boot time, console sessions of both users.
save_state() { echo "$BOOT $BOOT_TIME $(console_sessions "$ME") $(console_sessions "$LOGIN_USER")" >"$OUT/$1.state"; }
load_state() {
  [ -f "$OUT/$1.state" ] || halt "phase $1 has not run"
  read -r OLD_BOOT OLD_BOOT_TIME OLD_ME OLD_USER <"$OUT/$1.state"
}

case "$PHASE" in
  control)
    access=$(fda_read)
    if [ "$access" = denied ]; then
      touch "$OUT/control-denied"
      result PASS "control: no Full Disk Access before the grant" "read of $PROTECTED: $access"
    else
      result INCONCLUSIVE "control: no Full Disk Access before the grant" "read of $PROTECTED: $access"
    fi
    ;;

  base)
    [ -f "$OUT/control-denied" ] || halt "the control was not denied, so a grant would show nothing"
    access=$(fda_read)
    [ "$access" = granted ] || halt "Terminal has no Full Disk Access yet: $access"
    uuidgen >"$OUT/base-marker"
    say "Base image is ready: shut down the guest and take the snapshot."
    ;;

  plant)
    [ -s "$OUT/base-marker" ] || halt "phase base has not run"
    # Job 1 needs no receipt. A later job needs the one that restored printed for the job before it, so
    # its marker is planted after that job passed, and one restore cannot serve two jobs.
    receipt=${2:-}
    job=1
    if [ -n "$receipt" ]; then
      job=${receipt%%-*}
      job=${job#r}
      [[ $receipt =~ ^r[0-9]+-[0-9a-f]{8}$ ]] && [ "$receipt" = "r$job-$(marker_code "receipt $job")" ] || halt "the receipt is not one that restored printed"
      job=$((job + 1))
    fi
    touch "$OUT/planted-marker" || halt "cannot plant the marker"
    say "Planted for job $job. Write down this code, then shut down and restore the snapshot: p$job-$(marker_code "plant $job")"
    ;;

  restored)
    code=${2:-}
    [ -s "$OUT/base-marker" ] || halt "no base marker: this is not the prepared image"
    # The code shows that a marker was planted in this image, which the restored disk cannot remember.
    job=${code%%-*}
    job=${job#p}
    [[ $code =~ ^p[0-9]+-[0-9a-f]{8}$ ]] && [ "$code" = "p$job-$(marker_code "plant $job")" ] || halt "the code is not one that plant printed"
    # Nor can the disk remember which codes were accepted: only the report knows, so the person reads it there.
    passed=""
    printf 'How many restore jobs does the report already hold as PASS? Type the number: ' >&2
    read -r passed
    [ "$passed" = "$((job - 1))" ] || halt "the code is for job $job, but the report holds '$passed' passed jobs: the code is used, or a job is missing"
    if [ -e "$OUT/planted-marker" ]; then
      result FAIL "clean-image restore" "job $job: the marker planted before the restore is still there"
      halt "without a restore the privacy permission cannot be judged"
    fi
    result PASS "clean-image restore" "job $job, code $code: planted marker gone, base marker present"
    access=$(fda_read)
    case "$access" in
      granted)
        result PASS "privacy permission preloaded in the image" "Full Disk Access of Terminal after the restore: $access"
        # Only a job that passed both checks has a receipt, so no later job can follow one that did not.
        say "Receipt of job $job, for the plant phase of the next job: r$job-$(marker_code "receipt $job")"
        ;;
      denied) result FAIL "privacy permission preloaded in the image" "Full Disk Access of Terminal after the restore: $access" ;;
      *) result INCONCLUSIVE "privacy permission preloaded in the image" "$access" ;;
    esac
    ;;

  before-reboot)
    [ -s "$STARTS" ] || halt "the daemon has no start line: run admin-setup.sh first"
    save_state before-reboot
    say "Saved. Now choose Apple menu, Restart."
    ;;

  after-reboot)
    load_state before-reboot
    if [ "$BOOT" = "$OLD_BOOT" ] || [ "$BOOT_TIME" = "$OLD_BOOT_TIME" ]; then
      halt "the boot session or the boot time is unchanged: no reboot happened"
    fi
    case "$(ask "Did the guest come back to its login window by itself, with no click on Start in UTM?")" in
      yes) result PASS "reboot and come back" "boot session $OLD_BOOT to $BOOT, boot time $OLD_BOOT_TIME to $BOOT_TIME" ;;
      no) result FAIL "reboot and come back" "the person had to start the guest again" ;;
      *) result INCONCLUSIVE "reboot and come back" "no answer" ;;
    esac
    line=$(grep "^$BOOT _kxspike " "$STARTS" | head -1)
    if [ -n "$line" ]; then
      result PASS "launch daemon starts after the reboot" "$line"
    else
      result FAIL "launch daemon starts after the reboot" "no start line for this boot session"
    fi
    save_state after-reboot
    ;;

  after-login)
    load_state after-reboot
    [ "$BOOT" = "$OLD_BOOT" ] || halt "the guest rebooted since the last phase: this is not a logout"
    say "$(last | grep ' console ' | head -8)"
    case "$(ask "After Log Out, did the login window appear and offer the account Kexat spike user?")" in
      yes) result PASS "login window" "seen by the person" ;;
      no) result FAIL "login window" "not seen by the person" ;;
      *) result INCONCLUSIVE "login window" "no answer" ;;
    esac
    now_me=$(console_sessions "$ME")
    now_user=$(console_sessions "$LOGIN_USER")
    open=$(last | grep ' console ' | grep -c 'still logged in')
    evidence="same boot session; console sessions of $ME $OLD_ME to $now_me, of $LOGIN_USER $OLD_USER to $now_user; open now: $open"
    # More than one open session means fast user switching, not a logout.
    if [ "$now_me" -gt "$OLD_ME" ] && [ "$now_user" -gt "$OLD_USER" ] && [ "$open" = 1 ]; then
      result PASS "log out and in" "$evidence"
    else
      result INCONCLUSIVE "log out and in" "$evidence"
    fi
    ;;

  hardware)
    xcode-select -p >/dev/null 2>&1 || halt "Command Line Tools are missing (swiftc)"
    rm -f "$OUT/hw-probe"
    swiftc -o "$OUT/hw-probe" "$HERE/hw-probe.swift" 2>&1 | tee -a "$LOG"
    [ -x "$OUT/hw-probe" ] || halt "the probe did not compile"
    codesign -f -s - -i invalid.kexat.spike.qa-s-1.hw-probe "$OUT/hw-probe" 2>&1 | tee -a "$LOG"
    [ "${PIPESTATUS[0]}" = 0 ] || halt "the probe could not be signed"
    "$OUT/hw-probe" 2>&1 | tee -a "$LOG"
    [ "${PIPESTATUS[0]}" = 0 ] || halt "the probe ended with an error"
    ;;

  pair)
    # A paused or starved guest shows as a gap between two samples taken one second apart.
    say "machine $(ioreg -rd1 -c IOPlatformExpertDevice | sed -n 's/.*"IOPlatformUUID" = //p') $(ifconfig en0 | sed -n 's/^[[:space:]]*ether //p')"
    first=$(date +%s)
    previous=$first
    worst=0
    say "Sampling for 180 s. Start the same phase in the other guest now, and click in both windows."
    while [ $((previous - first)) -lt 180 ]; do
      sleep 1
      now=$(date +%s)
      gap=$((now - previous))
      [ "$gap" -le "$worst" ] || worst=$gap
      previous=$now
    done
    evidence="window $first to $previous, longest gap $worst s"
    case "$(ask "Did both guest windows sample at the same time and react to clicks?")" in
      yes) if [ "$worst" -le 5 ]; then
        result PASS "two guests at once" "$evidence"
      else
        result INCONCLUSIVE "two guests at once" "$evidence: the guest was held up"
      fi ;;
      no) result FAIL "two guests at once" "$evidence" ;;
      *) result INCONCLUSIVE "two guests at once" "$evidence: no answer" ;;
    esac
    ;;
esac
echo "Raw output: $LOG"

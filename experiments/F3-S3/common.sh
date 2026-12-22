# shellcheck shell=bash
# Shared constants and refusals for the F3/S3 spike. Sourced, never run.
# shellcheck disable=SC2034 # the constants are used by the scripts that source this file

PATH=/usr/bin:/bin:/usr/sbin:/sbin
export PATH LC_ALL=C

ACCOUNT=_kxspike
SPIKE_ROOT="/Library/Application Support/KexatSpike"
DATA="$SPIKE_ROOT/data"   # the closed tree: role account, 0700 and 0600
OPEN="$SPIKE_ROOT/open"   # the control tree: same owner, deliberately open modes
MARKER="$SPIKE_ROOT/.accounts"
MANIFEST="$SPIKE_ROOT/.manifest"
HINTS="$SPIKE_ROOT/hints"
STAMP="$SPIKE_ROOT/verified"

die() { printf 'REFUSED: %s\n' "$*" >&2; exit 1; }

require_guest() {
  [ "$(sysctl -n kern.hv_vmm_present 2>/dev/null)" = 1 ] ||
    die "this is not a virtual machine. This spike runs only in a disposable macOS guest."
}

require_root() {
  [ "$(id -u)" = 0 ] || die "this step needs root. The owner starts it in person, in the guest."
}

# Every entry of the closed tree: inode, mode, owner, size, time, ACL, attribute names and hash.
manifest() {
  find "$DATA" | sort | while IFS= read -r entry; do
    ls -ldeinT@ "$entry"
    if [ -f "$entry" ]; then shasum -a 256 <"$entry"; fi
  done
}

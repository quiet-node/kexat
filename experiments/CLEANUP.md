# Cleanup of spike-installed system state

This procedure undoes what a spike leaves on the owner's Mac, outside the separate test account and, for spike state and test software, inside it, and proves it is undone, before the next spike starts. It exists because spikes run on the project's only Mac, which is also the owner's daily machine (PD-46; RISK_REGISTER R-54), and because no record gives a cleanup step for spike state: the product uninstall tool `kexat-uninstall` (SA 6.19, ADR 0034) is built much later and removes the product identity, not the spike identity. The rules in [README.md](README.md) and [AGENTS.md](../AGENTS.md) sections 3, 6 and 9 apply in full; this file adds no rule that loosens them.

**This procedure is not usable yet.** Every command below uses shell variables for the spike identity (section 3.1). PD-99 fixes the prefix `invalid.kexat.spike`, the role accounts `_kxspike`, `_kxspike-parse` and `_kxspike-courier` and the install root `/Library/Application Support/KexatSpike/`; the account names and the install root do not carry the prefix, so the checks of section 3.1 that require it change through review before the steps that use them are run (rule 3). The socket paths, the keychain identifier and the receipt identifier are fixed in IMPLEMENTATION_PLAN 2.1 "Identity values" (PRD OQ-103, ruled 2026-12-23). Until the checks are reviewed and each spike report gives the values of its run, the variables have no value and no command below may be run.

## 1. Principle

- Every spike report records what the spike created outside the test account: each launchd job, account, group, file and directory path, package receipt, keychain item, key, setting and permission, with its exact name. The table in section 2 is a floor taken from the records, not the full list; the report of each run is the authority for what that run created.
- The report also records all test software (IMPLEMENTATION_PLAN 2.2 item 5) that was installed on the host for the spike, the test account included: its name and version, where it was installed, where its data lives and which test accounts it was signed in to. It is removed with its data when the result of the spike is recorded and does not stay installed between spikes (PRD PD-133).
- Cleanup runs after every spike that touched system state, left spike state in the test account or installed test software on the host, and the clean state (section 6) is verified and recorded in the spike report before the next spike starts.
- Settings that carry no spike name (section 5) are recorded as "value before" when the spike starts and restored to that value at cleanup.
- No backup exists, and none is required before a spike (PD-98). When cleanup cannot reach the clean state on the host, the next spike does not start and the matter goes to maintainers (rule 8).
- **Host and guest (PD-98).** Every spike row that needs root or any state outside the test account's home runs only in a disposable local macOS guest, created fresh, run and deleted only from the test account (nothing of a spike runs in the owner's daily account), and deleting the guest is that guest's cleanup. On the host only non-root state in the test account remains, installed test software included, so on the host only the test-account steps apply: 4.1, 4.3, 4.10, the user trust settings of 4.13, 4.14, the per-user readings of section 5 and the items of section 6 that cover them. The steps that need root or an administrator (4.2, 4.4 to 4.9, 4.11, 4.12, the system keychain and admin trust settings of 4.13, the system-wide settings of section 5 and the items of section 6 that cover them) cover state that now exists only in a guest, where deleting the guest replaces them; they are kept for any row that a ruling under PRD OQ-106 runs otherwise.

## 2. What the records say spikes create

Rows are from IMPLEMENTATION_PLAN sections 2.3 (Wave 1) and 2.4 (Wave 2); section 2.5 (Wave 3) holds production gates, not Phase 0 prototypes (plan 2.5). Every spike runs under the spike identity: a spike-only reverse-DNS prefix, spike role-account names, a spike install root, spike socket paths and a spike-only keychain identifier (plan 2.1 "Identity"). Where a row installs the product shape, the kinds and places follow the product layout of SA section 11 with the spike identity in place of the product one (SA 3.13 item 2, ADR 0036 amendment of 2026-12-08). "Not stated" means no record and no manual page read for this procedure says it. Under PD-98, every part of a row below that needs root or lies outside the test account's home happens only in a guest (IMPLEMENTATION_PLAN 2.3 and 2.4 mark each row host, guest or blocked). Rows whose Method cell was not found to name state outside the test account, or that name the virtual machine or T2 as where they run (QA/S-1, QA/S-3, QA/S-4, QA/S-7, SA/S-8), are left out; the report of each run still records what it created.

| Spike row | What it creates (kind, name or path as the records give it) | Owner | Survives reboot | Survives deletion of the test account |
|---|---|---|---|---|
| F3/S1 | Spike `.pkg` install: core, helper and courier role accounts in UID 450 to 499, hidden from the login window (plan 2.3 row F3/S1); LaunchDaemon plists for core, helper and courier in `/Library/LaunchDaemons/` and the app LaunchAgent plist in `/Library/LaunchAgents/` (SA 11, SA 3.11); the install root with `bin/`, the app bundle, `data/`, `run/`, `helper/`, the courier socket and the `.accounts` marker (SA 11); the bridge host and its native messaging manifest root-owned in the system-wide location `/Library/Google/Chrome/NativeMessagingHosts/` (plan row F3/S1, SA 11, PD-78 (a)); a package receipt (SA 6.19 step 4 and ADR 0034 name `pkgutil --forget`); Login Items entries, which the row records (plan row F3/S1) | Accounts and plists root; `data/` and `run/` the core role account (SA 11) | Yes: the row's pass criterion is that daemons run after reboot (plan row F3/S1) | Yes: all of it is outside the test account |
| F3/S5 | Same install as F3/S1; root also places a re-signed foreign binary and an ad hoc signed foreign binary at the core's path (plan 2.3 row F3/S5) | root | Yes | Yes |
| F3/S3 | Role-account 0700 directory and 0600 files under `data/`; a terminal granted Full Disk Access, and separately System and App Protection Override (plan 2.3 row F3/S3) | Core role account; the grants are system privacy settings | Files yes; grants not stated | Files yes; grants not stated |
| SA/S-5 | App started by the LaunchAgent from inside the install root; TCC prompts for iCloud Drive and Dropbox recorded (plan 2.3 row SA/S-5); Secure Enclave keys under the confinement of F1/SP-14 | root (bundle); test user (TCC answers, keys) | Not stated for TCC answers | Not stated |
| F1/SP-14, F1/SP-1, F1/SP-3 | Touch ID bound Secure Enclave keys created by the ad hoc spike app; copied key blobs used in the attacks; a second ad hoc app, a second ad hoc app reusing the genuine bundle identifier, an unsigned binary, older retained app builds (plan 2.3 rows F1/SP-14, F1/SP-1); F1/SP-3 runs the core under the spike role account (plan row F1/SP-3). Where the keys are stored without a Team ID access group is decided by F1/SP-14 (ADR 0009 amendment, ADR 0043) | Test user (keys, copies); role account (F1/SP-3) | Not stated | Not stated (PRD OQ-104) |
| F1/SP-7 | `lldb` attach, `task_for_pid` and DYLD injection against the app as the owner, with the root result recorded (plan 2.3 row F1/SP-7). Whether this leaves persistent state, such as Developer Tools access (`DevToolsSecurity`, membership of the `_developer` group, `man DevToolsSecurity`), is UNVERIFIED; reading `DevToolsSecurity -status` and the group before and after the run would verify it | Test user; system authorization settings | Not stated | Not stated |
| F1/SP-2 | Removes every enrolled finger, which invalidates the keys (plan 2.3 row F1/SP-2) | Test user's Touch ID enrolment | Yes (a setting) | Not stated |
| F1/SP-16 | Spike package install and update (as F3/S1); copies of genuine binaries at owner-writable paths; a user LaunchAgent and a Remote Login (SSH) session for the audit session case (plan 2.3 row F1/SP-16) | Test user (copies, user LaunchAgent); Remote Login is a system setting | User LaunchAgent and Remote Login yes | Remote Login yes; user LaunchAgent goes with the account's files |
| SA/S-10 | Spike core and spike courier under its own spike role account; a socket-activated LaunchDaemon for the courier (plan 2.3 row SA/S-10) | root and the courier role account | Yes | Yes |
| SA/S-2 (with F2/S-3), TM/SP-28 | Helper under the helper role account with `inetdCompatibility`; if the sandbox does not deny network, the DP-9 packet-filter rule for the helper uid (plan 2.3 row SA/S-2; SA 3.2; ADR 0004 DP-9). The records do not name the anchor or the file of that rule | root (rule); helper role account | Not stated for the rule | Yes |
| F2/S-6 | Courier TLS client test against system trust with no added certificate (plan 2.3 row F2/S-6); a local TLS test server with a test CA is test software, "never in system trust on a production Mac" (plan 2.2 item 5) | Test user | Not applicable | Not applicable |
| F4/S5, F3/S10, SA/S-11 | Spike extension loaded unpacked in Chrome; spike bridge host and manifest root-owned in the system-wide location; a user-level manifest written by an owner process; a root-installed Chrome policy `NativeMessagingUserLevelHosts` false (plan 2.3 rows F4/S5, F3/S10, SA/S-11 items 7 and 10). The records do not say how the policy is installed | root (system manifest, policy); test user (extension, user-level manifest) | Yes | System manifest and policy yes |
| F3/S7, F3/S15, TR/SP-36 | Installs of builds N and N+1 and replays of older packages; a package copy written by the core into a directory owned by its role account, with the quarantine attribute set (plan 2.3 rows F3/S7, F3/S15); browser-downloaded packages opened through Open Anyway (plan row TR/SP-36) | root and core role account; test user (downloads) | Yes | Installed state yes |
| SA/S-1 | `launchctl bootout` of the app; copies of the binary started suspended and double-forked (plan 2.3 row SA/S-1) | Test user | No for processes | Not applicable |
| F3/S13, F3/S12 | `launchctl bootout` and `disable` of the LaunchAgent without admin (plan 2.4 row F3/S13); Background Items toggled (plan row F3/S12) | Test user's launchd domain; Login Items setting | Yes: a disabled state "persists across boots" (`man launchctl`, `enable`/`disable`) | Not stated |
| F1/SP-13 | Unpair or forget a Magic Keyboard with Touch ID, disable Touch ID for unlock (plan 2.4 row F1/SP-13) | Touch ID and Bluetooth settings | Yes (settings) | Not stated |
| F1/SP-8 | An owner-uid process deletes or corrupts keychain files (plan 2.4 row F1/SP-8). The records do not say which keychain files | Test user | Yes | Goes with the account's files |
| TM/SP-26 | As root, edits `owner.hint` and `floor.hint` and corrupts anchor rows (plan 2.4 row TM/SP-26) | Core role account files | Yes | Yes |
| F3/S9, F2/S-1 | Sockets under `run/`; `/usr/bin/ssh` with `IdentityAgent`; a stock `sshd` test server (plan 2.4 rows F3/S9, F2/S-1; plan 2.2 item 5). The records do not say whether that server is the system's Remote Login service | Core role account; the test server not stated | Sockets go with the install root | Yes |
| F3/S9, F3/S4 | A second local account, refused by the uid check (plan 2.4 rows F3/S9, F3/S4) | Local directory | Yes | Yes |
| F1/SP-9 | Reboot, logout and login, app update, a macOS minor update and a login password change (plan 2.4 row F1/SP-9). A macOS update is not undone by this procedure; the password change is recorded in the report | System; test account password | Yes | Not applicable |
| F4/S1, F3/S11 | MCP client registrations for Claude Code, Codex, LM Studio and OpenCode in the test account (plan 2.4 rows F4/S1, F3/S11; SA 6.19 step 3) | Test user | Yes | Goes with the account's files |
| F2/S-2 | Memory dumps of the core, helper, courier and bridge host taken as root and searched for the canary (plan 2.4 row F2/S-2). Dumps stay inside the disposable guest, with throwaway secrets only, and are never copied out of it (PRD PD-133); the records name no path in the guest | root | Yes | Not stated |
| F5/SP-2, F5/SP-1 | Spike core with SQLCipher; the core account's temporary directories and `/private/var/folders` are searched for the canary (plan 2.4 rows F5/SP-1, F5/SP-2) | Core role account | Not stated | Yes |
| F5/SP-4, F5/SP-8, TM/SP-29 | Writes to iCloud Drive, Dropbox and an external drive with TCC prompts (plan 2.4 row F5/SP-4); Bitwarden Desktop exports (plan row F5/SP-8); age child started by a launchd daemon (plan row TM/SP-29) | Test user (cloud files, TCC answers) | Yes | Cloud copies yes (they sync off the Mac) |
| F5/SP-9 | Time Machine exclusion of the core directory checked with `tmutil isexcluded` after install, update and rewrite (plan 2.4 row F5/SP-9). The records do not say which kind of exclusion is set | root | Yes | Yes |

## 3. Safety rules for the cleanup itself

### 3.1 Shell, variables and checks

Every command below works in the owner's Terminal shell (`zsh`) and in `/bin/sh`; the functions of this section, except the two for test software, were tested in both on macOS 27.0.1. In each Terminal session used for cleanup, set the variables and paste the functions once; each account's session sets them for itself. Every command expands a variable as `"${NAME:?}"`, so the shell refuses to run it if the variable is empty or unset.

Identity variables, set once per session from the fixed values (PD-99; plan 2.1 "Identity values") and the spike report:

```sh
SPIKE_PREFIX=''        # spike-only reverse-DNS prefix (plan 2.1 "Identity")
SPIKE_ROOT=''          # spike install root, absolute path, from the spike report
SPIKE_KEYCHAIN_ID=''   # spike-only keychain identifier (plan 2.1 "Identity values")
TEST_ACCOUNT=''        # short name of the separate test account, from the spike report
```

Per-item variables, each set by hand to one value copied from the spike report and from the listing just before the command, never from a pattern: `LABEL` (a launchd label), `USER_UID` (the UID of a logged-in user), `PID` (a process number), `ACCOUNT` and `ACCOUNT_GUID` (a role account's name and the `GeneratedUID` that the report and the `.accounts` marker record for it), `GROUP` and `GROUP_GID` (a group's name and the group ID the report records), `PKG_ID` (a package receipt identifier), `TARGET` (one absolute file or directory path), `ANCHOR` (a packet-filter anchor), `TOKEN` (a packet-filter enable token), `PF_REFS_BEFORE` and `PF_CONF_BEFORE` (the files that hold the packet-filter references and the copy of `/etc/pf.conf` saved before the spike, 4.12), `CA_NAME`, `CERT_FILE` and `SHA1` (the test certificate authority's common name, certificate file and SHA-1 hash), `CA_KEYCHAIN` (the keychain the report says holds the test certificate authority), `REMOTE_LOGIN_BEFORE` (the output of `sudo systemsetup -getremotelogin` recorded before the spike), `BUNDLE_ID` (a spike app's bundle identifier), and `SOFTWARE_PLACE` (one place of test software, exactly as `spike_software_list` prints it).

Output variables, set only by the functions below and only on success: `SPIKE_PREFIX_OK` and `SPIKE_RE` (by `spike_prefix_check`), `SPIKE_ID_OK`, `SPIKE_TARGET_OK`, `SPIKE_ROOT_REAL`, `SPIKE_ACCOUNT_OK` and `SPIKE_ACCOUNT_UID`, `SPIKE_GROUP_OK`, `SPIKE_PID_OK`, `SPIKE_TOKEN_OK`, `SPIKE_CERT_OK` and `SPIKE_CERT_KEYCHAIN`, `SPIKE_CERT_FILE_OK`, and `SPIKE_SOFTWARE_OK`. Each function clears its outputs first, so a refusal never leaves an older value behind.

Functions, pasted once per session:

```sh
_spike_lc() {
    printf '%s' "$1" | tr '[:upper:]' '[:lower:]'
}

_spike_ready() {
    if [ -n "${SPIKE_RE:-}" ] && [ -n "${SPIKE_PREFIX_OK:-}" ] && [ "${SPIKE_PREFIX:-}" = "$SPIKE_PREFIX_OK" ]; then
        return 0
    fi
    echo "REFUSE: run spike_prefix_check first"
    return 1
}

_spike_lexical() {
    case "$1" in
        /*) ;;
        *) return 1 ;;
    esac
    case "$1" in
        / | */./* | */../* | */. | */.. | *//* | */) return 1 ;;
    esac
    return 0
}

_spike_refused() {
    _r="$(_spike_lc "$1")"
    _depth="$(printf '%s' "$_r" | tr -cd / | wc -c | tr -d ' ')"
    _prod='/library/application support/kexat'
    [ "$_depth" -ge 3 ] || return 0
    case "$_r" in
        /system | /system/* | /usr/* | /bin/* | /sbin/* | /applications/* | /library/keychains/* | /private/var/db/* | /private/var/root/*) return 0 ;;
        "$_prod" | "$_prod"/*) return 0 ;;
        /private/etc/pf.anchors/?*) ;;
        /private/etc/*) return 0 ;;
    esac
    case "$_prod" in
        "$_r"/*) return 0 ;;
    esac
    if [ "$_depth" -eq 3 ]; then
        case "$_r" in
            /users/* | /private/var/* | "/library/application support"/*) return 0 ;;
        esac
    fi
    case "$_r" in
        /private/var/folders/*)
            [ "$_depth" -ge 5 ] || return 0 ;;
    esac
    return 1
}

spike_prefix_check() {
    unset SPIKE_RE SPIKE_PREFIX_OK
    case "${SPIKE_PREFIX:-}" in
        '' | *[!A-Za-z0-9.-]* | .* | *. | *..* | -*) echo "REFUSE: prefix"; return 1 ;;
        *.*) ;;
        *) echo "REFUSE: prefix"; return 1 ;;
    esac
    case "$(_spike_lc "$SPIKE_PREFIX")" in
        com.apple | com.apple.*) echo "REFUSE: prefix"; return 1 ;;
    esac
    if [ "${#SPIKE_PREFIX}" -lt 5 ]; then echo "REFUSE: prefix"; return 1; fi
    SPIKE_RE="(^|[^A-Za-z0-9.-])$(printf '%s' "$SPIKE_PREFIX" | sed 's/[.]/\\./g')(\$|[^A-Za-z0-9-])"
    SPIKE_PREFIX_OK="$SPIKE_PREFIX"
    echo prefix-ok
}

spike_list() {
    _spike_ready || return 2
    _out="$("$@")" || { echo "LISTING FAILED: $*"; return 2; }
    _hits="$(printf '%s\n' "$_out" | grep -E -- "$SPIKE_RE")"
    case "$?" in
        0 | 1) ;;
        *) echo "LISTING FAILED: bad pattern"; return 2 ;;
    esac
    _hits="$(printf '%s\n' "$_hits" | grep -v -E -- '=>[[:space:]]*enabled[[:space:]]*$')"
    if [ -n "$_hits" ]; then printf '%s\n' "$_hits"; return 1; fi
    echo "none: $*"
}

spike_id_check() {
    unset SPIKE_ID_OK
    _spike_ready || return 1
    case "${1:-}" in
        '' | *[!A-Za-z0-9._-]*) echo "REFUSE: identifier"; return 1 ;;
        "$SPIKE_PREFIX_OK" | "$SPIKE_PREFIX_OK".*) ;;
        *) echo "REFUSE: $1 does not carry the spike prefix"; return 1 ;;
    esac
    SPIKE_ID_OK="$1"
    echo "id-ok: $SPIKE_ID_OK"
}

spike_target_check() {
    unset SPIKE_TARGET_OK
    _spike_lexical "${1:-}" || { echo "REFUSE: ${1:-}"; return 1; }
    _dir="${1%/*}"
    [ -n "$_dir" ] || _dir=/
    if [ ! -d "$_dir" ] || [ ! -x "$_dir" ]; then echo "CANNOT READ: $_dir"; return 2; fi
    if [ ! -e "$1" ] && [ ! -L "$1" ]; then echo "ABSENT: $1"; return 3; fi
    _rdir="$(/bin/realpath "$_dir")" || { echo "CANNOT READ: $_dir"; return 2; }
    _real="${_rdir%/}/${1##*/}"
    if _spike_refused "$_real"; then echo "REFUSE: $_real"; return 1; fi
    SPIKE_TARGET_OK="$_real"
    echo "target-ok: $SPIKE_TARGET_OK"
}

spike_owned_check() {
    unset SPIKE_TARGET_OK
    [ -n "${SPIKE_ACCOUNT_OK:-}" ] && [ "${ACCOUNT:-}" = "$SPIKE_ACCOUNT_OK" ] || { echo "REFUSE: run spike_account_check first"; return 1; }
    _spike_lexical "${1:-}" || { echo "REFUSE: ${1:-}"; return 1; }
    _real="$(sudo /bin/realpath "$1")" || { echo "CANNOT READ or ABSENT: $1"; return 2; }
    if _spike_refused "$_real"; then echo "REFUSE: $_real"; return 1; fi
    _owner="$(sudo /usr/bin/stat -f '%Su' "$_real")" || { echo "CANNOT READ: $_real"; return 2; }
    [ "$_owner" = "$SPIKE_ACCOUNT_OK" ] || { echo "REFUSE: $_real is owned by $_owner"; return 1; }
    printf 'Type the exact path to remove, then Return: %s\n' "$_real"
    read -r _typed
    [ "$_typed" = "$_real" ] || { echo "REFUSE: the typed path differs"; return 1; }
    SPIKE_TARGET_OK="$_real"
    echo "owned-ok: $SPIKE_TARGET_OK"
}

spike_root_check() {
    unset SPIKE_ROOT_REAL
    _allow='/library/application support'
    _want='root:wheel'
    _spike_ready || return 1
    _spike_lexical "${SPIKE_ROOT:-}" || { echo "REFUSE: ${SPIKE_ROOT:-}"; return 1; }
    _lp="$(_spike_lc "$SPIKE_PREFIX_OK")"
    [ "$(_spike_lc "${SPIKE_ROOT%/*}")" = "$_allow" ] || { echo "REFUSE: parent not allowed"; return 1; }
    case "$(_spike_lc "${SPIKE_ROOT##*/}")" in
        "$_lp" | "$_lp".*) ;;
        *) echo "REFUSE: name does not carry the spike prefix"; return 1 ;;
    esac
    if [ ! -d "${SPIKE_ROOT%/*}" ] || [ ! -x "${SPIKE_ROOT%/*}" ]; then echo "CANNOT READ: ${SPIKE_ROOT%/*}"; return 2; fi
    if [ ! -e "$SPIKE_ROOT" ] && [ ! -L "$SPIKE_ROOT" ]; then echo "ABSENT: $SPIKE_ROOT"; return 3; fi
    _real="$(/bin/realpath "$SPIKE_ROOT")" || { echo "CANNOT READ: $SPIKE_ROOT"; return 2; }
    [ "$(_spike_lc "${_real%/*}")" = "$_allow" ] || { echo "REFUSE: resolved parent not allowed"; return 1; }
    case "$(_spike_lc "${_real##*/}")" in
        "$_lp" | "$_lp".*) ;;
        *) echo "REFUSE: resolved name does not carry the spike prefix"; return 1 ;;
    esac
    [ -d "$_real" ] || { echo "REFUSE: not a directory"; return 1; }
    _owner="$(/usr/bin/stat -f '%Su:%Sg' "$_real")" || { echo "CANNOT READ: $_real"; return 2; }
    [ "$_owner" = "$_want" ] || { echo "REFUSE: owner $_owner"; return 1; }
    SPIKE_ROOT_REAL="$_real"
    echo "root-ok: $SPIKE_ROOT_REAL"
}

spike_account_check() {
    unset SPIKE_ACCOUNT_OK SPIKE_ACCOUNT_UID
    [ -n "${ACCOUNT:-}" ] && [ -n "${ACCOUNT_GUID:-}" ] || { echo "REFUSE: set ACCOUNT and ACCOUNT_GUID"; return 1; }
    _rec="$(dscl . -read "/Users/$ACCOUNT" GeneratedUID UniqueID)" || { echo "CANNOT READ or ABSENT: $ACCOUNT"; return 2; }
    _guid="$(printf '%s\n' "$_rec" | awk '$1 == "GeneratedUID:" { print $2 }')"
    _uid="$(printf '%s\n' "$_rec" | awk '$1 == "UniqueID:" { print $2 }')"
    [ "$_guid" = "$ACCOUNT_GUID" ] || { echo "REFUSE: GeneratedUID differs"; return 1; }
    case "$_uid" in
        '' | *[!0-9]*) echo "REFUSE: UID"; return 1 ;;
    esac
    if [ "$_uid" -lt 450 ] || [ "$_uid" -gt 499 ]; then echo "REFUSE: UID $_uid"; return 1; fi
    SPIKE_ACCOUNT_OK="$ACCOUNT"
    SPIKE_ACCOUNT_UID="$_uid"
    echo "account-ok: $SPIKE_ACCOUNT_OK $SPIKE_ACCOUNT_UID"
}

spike_group_check() {
    unset SPIKE_GROUP_OK
    [ -n "${GROUP:-}" ] && [ -n "${GROUP_GID:-}" ] || { echo "REFUSE: set GROUP and GROUP_GID"; return 1; }
    _rec="$(dscl . -read "/Groups/$GROUP")" || { echo "CANNOT READ or ABSENT: $GROUP"; return 2; }
    _gid="$(printf '%s\n' "$_rec" | awk '$1 == "PrimaryGroupID:" { print $2 }')"
    [ "$_gid" = "$GROUP_GID" ] || { echo "REFUSE: PrimaryGroupID differs"; return 1; }
    if printf '%s\n' "$_rec" | grep -q '^GroupMembership:'; then echo "REFUSE: the group still has members"; return 1; fi
    SPIKE_GROUP_OK="$GROUP"
    echo "group-ok: $SPIKE_GROUP_OK"
}

spike_pid_check() {
    unset SPIKE_PID_OK
    case "${PID:-}" in
        '' | *[!0-9]*) echo "REFUSE: PID"; return 1 ;;
    esac
    _info="$(ps -o user=,comm= -p "$PID")" || { echo "ABSENT or CANNOT READ: process $PID"; return 2; }
    _user="$(printf '%s\n' "$_info" | awk '{ print $1 }')"
    _comm="$(printf '%s\n' "$_info" | sed 's/^[[:space:]]*[^[:space:]]*[[:space:]]*//')"
    _ok=no
    if [ -n "${SPIKE_ACCOUNT_OK:-}" ] && [ "$_user" = "$SPIKE_ACCOUNT_OK" ]; then _ok=yes; fi
    if [ -n "${SPIKE_ROOT_REAL:-}" ]; then
        case "$_comm" in
            "$SPIKE_ROOT_REAL"/*) _ok=yes ;;
        esac
    fi
    [ "$_ok" = yes ] || { echo "REFUSE: process $PID is $_user $_comm"; return 1; }
    SPIKE_PID_OK="$PID"
    echo "pid-ok: $SPIKE_PID_OK $_user $_comm"
}

spike_token_check() {
    unset SPIKE_TOKEN_OK
    case "${TOKEN:-}" in
        '' | *[!0-9]*) echo "REFUSE: TOKEN"; return 1 ;;
    esac
    [ -n "${PF_REFS_BEFORE:-}" ] && [ -r "$PF_REFS_BEFORE" ] || { echo "REFUSE: set PF_REFS_BEFORE to the saved before-state"; return 1; }
    _re="(^|[^0-9])$TOKEN([^0-9]|\$)"
    grep -E -q -- "$_re" "$PF_REFS_BEFORE"
    case "$?" in
        0) echo "REFUSE: token $TOKEN existed before the spike"; return 1 ;;
        1) ;;
        *) echo "CANNOT READ: $PF_REFS_BEFORE"; return 2 ;;
    esac
    _now="$(sudo pfctl -s References)" || { echo "LISTING FAILED: pfctl -s References"; return 2; }
    printf '%s\n' "$_now" | grep -E -q -- "$_re" || { echo "REFUSE: token $TOKEN is not a current reference"; return 1; }
    SPIKE_TOKEN_OK="$TOKEN"
    echo "token-ok: $SPIKE_TOKEN_OK"
}

spike_cert_check() {
    unset SPIKE_CERT_OK SPIKE_CERT_KEYCHAIN
    _spike_ready || return 1
    [ -n "${1:-}" ] && [ -n "${CA_NAME:-}" ] && [ -n "${SHA1:-}" ] || { echo "REFUSE: set CA_NAME and SHA1, and name the keychain"; return 1; }
    case "$CA_NAME" in
        "$SPIKE_PREFIX_OK" | "$SPIKE_PREFIX_OK".* | "$SPIKE_PREFIX_OK "*) ;;
        *) echo "REFUSE: $CA_NAME does not carry the spike prefix"; return 1 ;;
    esac
    _sha="$(printf '%s' "$SHA1" | tr '[:lower:]' '[:upper:]')"
    case "$_sha" in
        *[!0-9A-F]*) echo "REFUSE: SHA1"; return 1 ;;
    esac
    [ "${#_sha}" -eq 40 ] || { echo "REFUSE: SHA1"; return 1; }
    _out="$(security find-certificate -a -Z "$1")" || { echo "LISTING FAILED: security find-certificate -a -Z $1"; return 2; }
    _n="$(printf '%s\n' "$_out" | awk -v h="SHA-1 hash: $_sha" '$0 == h { n++ } END { print n + 0 }')"
    [ "$_n" = 1 ] || { echo "REFUSE: $_n certificates in $1 have SHA-1 $_sha"; return 1; }
    _name="$(printf '%s\n' "$_out" | awk -v h="SHA-1 hash: $_sha" '$0 == h { f = 1; next } /^SHA-256 hash:/ { f = 0 } f && /^[[:space:]]*"alis"<blob>="/ { sub(/^[[:space:]]*"alis"<blob>="/, ""); sub(/"$/, ""); print; exit }')"
    [ "$_name" = "$CA_NAME" ] || { echo "REFUSE: the certificate with SHA-1 $_sha is named $_name"; return 1; }
    _same="$(printf '%s\n' "$_out" | awk -v c="$CA_NAME" '/^[[:space:]]*"alis"<blob>="/ { v = $0; sub(/^[[:space:]]*"alis"<blob>="/, "", v); sub(/"$/, "", v); if (v == c) n++ } END { print n + 0 }')"
    [ "$_same" = 1 ] || { echo "REFUSE: $_same certificates in $1 are named $CA_NAME"; return 1; }
    SPIKE_CERT_OK="$_sha"
    SPIKE_CERT_KEYCHAIN="$1"
    echo "cert-ok: $_name $SPIKE_CERT_OK in $SPIKE_CERT_KEYCHAIN"
}

spike_cert_file_check() {
    unset SPIKE_CERT_FILE_OK
    [ -n "${SPIKE_CERT_OK:-}" ] || { echo "REFUSE: run spike_cert_check first"; return 1; }
    case "${1:-}" in
        /*) ;;
        *) echo "REFUSE: the certificate file must be an absolute path"; return 1 ;;
    esac
    [ -f "$1" ] && [ -r "$1" ] || { echo "CANNOT READ: $1"; return 2; }
    if grep -q -- '-----BEGIN CERTIFICATE-----' "$1"; then
        [ "$(grep -c -- '-----BEGIN CERTIFICATE-----' "$1")" = 1 ] || { echo "REFUSE: $1 holds more than one certificate"; return 1; }
        _fsha="$(sed -n '/-----BEGIN CERTIFICATE-----/,/-----END CERTIFICATE-----/p' "$1" | sed '/-----/d' | /usr/bin/base64 -d | /usr/bin/shasum -a 1)" || { echo "CANNOT READ: $1"; return 2; }
    else
        _fsha="$(/usr/bin/shasum -a 1 "$1")" || { echo "CANNOT READ: $1"; return 2; }
    fi
    _fsha="$(printf '%s' "${_fsha%% *}" | tr '[:lower:]' '[:upper:]')"
    [ "$_fsha" = "$SPIKE_CERT_OK" ] || { echo "REFUSE: $1 has SHA-1 $_fsha"; return 1; }
    SPIKE_CERT_FILE_OK="$1"
    echo "cert-file-ok: $SPIKE_CERT_FILE_OK"
}

_spike_software_places() {
    cat <<'PLACES'
Applications/Bitwarden.app
Applications/Google Chrome.app
Applications/LM Studio.app
.local/bin/claude
.local/share/claude
.claude
.claude.json
.local/bin/codex
.local/bin/codex-code-mode-host
.codex
.lmstudio
.opencode
.config/opencode
.local/share/opencode
.local/state/opencode
Library/Application Support/Google/Chrome
Library/Caches/Google/Chrome
Library/Application Support/Bitwarden
Library/Application Support/Bitwarden CLI
Library/Containers/com.bitwarden.desktop
PLACES
}

_spike_software_home() {
    [ -n "${TEST_ACCOUNT:-}" ] || { echo "REFUSE: set TEST_ACCOUNT"; return 1; }
    _me="$(id -un)" && _myuid="$(id -u)" && _mygroups="$(id -Gn)" || { echo "CANNOT READ: id"; return 2; }
    [ "$_me" = "$TEST_ACCOUNT" ] || { echo "REFUSE: this is the account $_me"; return 1; }
    [ "$_myuid" != 0 ] || { echo "REFUSE: root"; return 1; }
    case " $_mygroups " in
        *' admin '*) echo "REFUSE: $_me is an administrator, the test account is not"; return 1 ;;
    esac
    _home="$(/bin/realpath "/Users/$TEST_ACCOUNT")" || { echo "CANNOT READ: /Users/$TEST_ACCOUNT"; return 2; }
    [ "$_home" = "/Users/$TEST_ACCOUNT" ] || { echo "REFUSE: $_home"; return 1; }
}

_spike_software_launcher() {
    case "$1" in
        .local/bin/claude) _data="$_home/.local/share/claude" ;;
        .local/bin/codex | .local/bin/codex-code-mode-host) _data="$_home/.codex" ;;
        *) echo "REFUSE: $_home/$1 is a symbolic link"; return 1 ;;
    esac
    _to="$(readlink "$_home/$1")" || { echo "CANNOT READ: $_home/$1"; return 2; }
    case "$_to/" in
        */../*) echo "REFUSE: $_home/$1 points to $_to"; return 1 ;;
        "$_data"/?*) return 0 ;;
        *) echo "REFUSE: $_home/$1 points to $_to"; return 1 ;;
    esac
}

_spike_software_state() {
    _sdir="$_home"
    _rest="$1"
    while :; do
        [ -x "$_sdir" ] && [ -r "$_sdir" ] || { echo "CANNOT READ: $_sdir"; return 2; }
        _part="${_rest%%/*}"
        [ -e "$_sdir/$_part" ] || [ -L "$_sdir/$_part" ] || return 3
        if [ "$_part" = "$_rest" ]; then
            [ -L "$_sdir/$_part" ] || return 0
            _spike_software_launcher "$1"
            return
        fi
        [ ! -L "$_sdir/$_part" ] || { echo "REFUSE: $_sdir/$_part is a symbolic link"; return 1; }
        [ -d "$_sdir/$_part" ] || { echo "REFUSE: $_sdir/$_part is not a directory"; return 1; }
        _sdir="$_sdir/$_part"
        _rest="${_rest#*/}"
    done
}

spike_software_list() {
    _spike_ready && _spike_software_home || { echo "LISTING FAILED: test software"; return 2; }
    _spike_software_places | {
        _res=0
        while IFS= read -r _place; do
            _spike_software_state "$_place"
            case $? in
                0) echo "$_place"; [ "$_res" -eq 2 ] || _res=1 ;;
                3) ;;
                *) _res=2 ;;
            esac
        done
        case "$_res" in
            0) echo "none: test software" ;;
            2) echo "LISTING FAILED: test software" ;;
        esac
        return "$_res"
    }
}

spike_software_check() {
    unset SPIKE_SOFTWARE_OK
    _spike_ready || return
    _hit="$(_spike_software_places | while IFS= read -r _place; do
        if [ "$_place" = "${1:-}" ]; then echo yes; fi
    done)"
    [ "$_hit" = yes ] || { echo "REFUSE: not a listed place: ${1:-}"; return 1; }
    _spike_software_home || return
    _spike_software_state "$1"
    case $? in
        0) ;;
        1) return 1 ;;
        3) echo "ABSENT: $_home/$1"; return 3 ;;
        *) return 2 ;;
    esac
    SPIKE_SOFTWARE_OK="$_home/$1"
    echo "software-ok: $SPIKE_SOFTWARE_OK"
}
```

What they do. Each check prints a line that starts with `REFUSE`, `CANNOT READ`, `ABSENT` or an `-ok` word, and returns 0 only on success. The two listing functions, `spike_list` and `spike_software_list`, print what they found and return 1, or print a `none:` line and return 0, or print `LISTING FAILED` and return 2, with a `REFUSE` or `CANNOT READ` line before it where one gives the reason; a return of 2 never means that nothing was found.

- `spike_prefix_check` accepts only a prefix of at least five letters, digits, dots and hyphens that contains a dot, does not start or end with a dot or start with a hyphen, has no empty label, and is not `com.apple` or under it in any letter case. Only then it sets `SPIKE_PREFIX_OK` and `SPIKE_RE`, a pattern that matches the prefix only as a whole identifier or followed by a dot, so `com.example` never matches `com.example2`, `com.example-x` or `org.com.example`. `experiments/verify-clean.sh` applies the same rule. Every other function refuses to run until `spike_prefix_check` has succeeded for the current `SPIKE_PREFIX`.
- `spike_list COMMAND ...` runs one listing command and checks its own exit status, and the status of the filter, before reading the output. If either fails it prints `LISTING FAILED` and returns 2; otherwise it prints the lines that hold the prefix (return 1) or `none:` with the command (return 0). It drops launchd override lines that end `=> enabled`, which are not spike state (4.3).
- `spike_id_check ID` accepts a launchd label, receipt identifier, bundle identifier, anchor name or keychain identifier only if it is the spike prefix or begins with the prefix and a dot, and sets `SPIKE_ID_OK`.
- `spike_target_check PATH` accepts only an existing absolute path with no `.` or `..` component, no `//` and no trailing slash. It resolves the directory that holds it with `realpath` (`man realpath`) and refuses the resolved path if it has fewer than three components; lies under `/System` (which includes the `/System/Volumes/Data` firmlink paths), `/usr`, `/bin`, `/sbin`, `/Applications`, `/Library/Keychains`, `/private/var/db`, `/private/var/root`, or `/private/etc` other than `/private/etc/pf.anchors`; is a direct child of `/Users/NAME`, `/private/var` or `/Library/Application Support`; lies under `/private/var/folders` with fewer than five components; or is the product install root of SA 11, inside it, or one of its parents. Names are compared in lower case because the volume compares names without regard to case. It sets `SPIKE_TARGET_OK` to the resolved path; it prints `CANNOT READ` (return 2) when the holding directory cannot be searched and `ABSENT` (return 3) when the path does not exist.
- `spike_owned_check PATH` is for the `sudo rm -R` of 4.6, where the records do not say where a role account writes. It needs a successful `spike_account_check` for the current `ACCOUNT`, resolves the path with `sudo realpath`, applies the refusals of `spike_target_check`, requires `stat -f %Su` (`man stat`) to name the verified role account, then shows the resolved path and accepts only if the owner types it back exactly. It sets `SPIKE_TARGET_OK`.
- `spike_root_check` accepts `SPIKE_ROOT` only if its parent is on the procedure's allowlist, which holds one entry, `/Library/Application Support` (the parent of the product root in SA 11 and of the spike root of PD-99), and its last component is the spike prefix or begins with the prefix and a dot, compared in lower case, both as written and after `realpath`; the path exists and is a directory; and its owner and group are `root:wheel`, which SA 11 gives the product install root and which the spike root follows where a row installs the product shape (SA 3.13 item 2). It prints `CANNOT READ` (return 2) when the parent cannot be searched and `ABSENT` (return 3) when the root does not exist. It sets `SPIKE_ROOT_REAL`; every listing and removal of the install root uses `SPIKE_ROOT_REAL`. If maintainers fix a spike root that these rules refuse, the rules change through review before the procedure is used; the root of PD-99, `KexatSpike`, is such a root.
- `spike_account_check` accepts `ACCOUNT` only if its `GeneratedUID` equals `ACCOUNT_GUID` and its UID is from 450 to 499, and sets `SPIKE_ACCOUNT_OK` and `SPIKE_ACCOUNT_UID`. `spike_group_check` accepts `GROUP` only if its `PrimaryGroupID` equals `GROUP_GID` and it has no members, and sets `SPIKE_GROUP_OK`.
- `spike_pid_check` accepts `PID` only if `ps -o user=,comm= -p` (`man ps`) shows it owned by the role account that `spike_account_check` verified, or shows its command under `SPIKE_ROOT_REAL`, and sets `SPIKE_PID_OK`. Whether `comm` always shows the full executable path is UNVERIFIED (a shell started as `sh` showed `sh` on 2026-12-13), so the account match is the main test.
- `spike_token_check` accepts `TOKEN` only if it is a number that does not appear in the references saved before the spike (`PF_REFS_BEFORE`) and does appear in the current `sudo pfctl -s References` (`man pfctl`: "pid/name of enabler, token, timestamp"), so it never releases an enable reference that existed before the spike. It sets `SPIKE_TOKEN_OK`. The exact text of the references listing is UNVERIFIED until it is recorded.
- `spike_cert_check KEYCHAIN` requires a `CA_NAME` that is the spike prefix or begins with the prefix and a dot or a space, and a 40-digit hexadecimal `SHA1`. It lists every certificate in the keychain with `security find-certificate -a -Z` (`man security`: `-a` finds all, `-Z` prints the SHA-256 and SHA-1 hashes; `find-certificate` has no option that searches by hash), requires that exactly one certificate has that SHA-1, that its `alis` attribute (the common name in the output observed on 2026-12-13) equals `CA_NAME`, and that no other certificate in the keychain has that name, prints what it found, and sets `SPIKE_CERT_OK` and `SPIKE_CERT_KEYCHAIN`.
- `spike_cert_file_check FILE` needs a successful `spike_cert_check` and accepts the certificate file only if it holds one certificate whose SHA-1 (computed with `base64 -d` and `shasum -a 1`, `man base64`, `man shasum`, over the DER bytes) equals `SPIKE_CERT_OK`. It sets `SPIKE_CERT_FILE_OK`.
- `spike_software_list` and `spike_software_check PLACE` are for test software of IMPLEMENTATION_PLAN 2.2 item 5, which does not carry the spike prefix (rule 3). Both work only in the account that `TEST_ACCOUNT` names, never as root and never in an administrator account, so the owner's own copy of a program in the daily account is out of their reach. Both read one fixed list, `_spike_software_places`, of places below the home folder of the test account, and refuse a place that is reached through a symbolic link or is itself one, because removing a link leaves the data it points to. The only links they accept are the launchers `.local/bin/claude`, `.local/bin/codex` and `.local/bin/codex-code-mode-host`, and only when the link text is an absolute path, without a `..` part, below the listed data folder of the same program (`.local/share/claude` or `.codex`). The first prints each listed place that exists (return 1), or `none:` (return 0), or `LISTING FAILED` when the prefix check or the account is refused, a folder cannot be read or a place is refused (return 2). The second accepts only a place that is on the list, letter for letter, and exists, and sets `SPIKE_SOFTWARE_OK`; it returns 3 with `ABSENT` when the place does not exist. The list changes only through review. These two functions were tested in `bash` and `dash` on Linux on 2026-12-24 with a stand-in home folder, with a link in place of each listed place among the cases; their behaviour in `zsh` and on macOS is UNVERIFIED until a run there records it.

**Run `spike_prefix_check` first in every session, and do not continue unless it prints `prefix-ok`.**

**Never paste a removal without its guard.** Every destructive command in this file is written as one line, `CHECK && REMOVAL`, and the removal uses the output variable that the check set (for example `spike_target_check "${TARGET:?}" && sudo rm -- "${SPIKE_TARGET_OK:?}"`). If the check refuses, the removal on the same line does not run, and a removal pasted alone stops at `"${SPIKE_TARGET_OK:?}"` because the refused check cleared it. Never split such a line, and never replace the output variable with the input variable. Exceptions, each with its reason: the by-hand steps in System Settings and in Chrome, and the spike app's own key deletion (4.1), are not shell commands; `sysadminctl -deleteUser` (4.8) is named only to say it is not used; and the restore of `/etc/pf.conf` (4.12) copies the owner's own saved file to a fixed system path that `spike_target_check` refuses by design, so it is guarded by the saved file's variable and by the `cmp` check that must pass before the reload.

**An empty result counts only when the listing command itself succeeded.** Every listing in this file goes through `spike_list`, or its success is checked as the step says. A `LISTING FAILED` or `CANNOT READ` line, or a command that reports an error, is never read as clean: fix the cause (often a missing `sudo` or the wrong account, section 3.3) or stop (rule 8).

### 3.2 Rules

1. **The owner runs every command that needs root, in person, typed or pasted by them.** No agent runs a cleanup command. Run cleanup in a Terminal window where no agent program is running, because RISK_REGISTER R-73 (open) records that agents may watch or inject keystrokes in Terminal, where `sudo` asks for the administrator password. On the host no step needs root: the test account is a Standard account and no spike uses `sudo` there (PD-98).
2. **List, read, then remove.** Every destructive command is preceded by the listing command of the same step, and removes only items that the listing printed and the spike report names. Copy each value into its per-item variable by hand; never pipe a listing into a removal command.
3. **Anchor to the spike identity.** Match labels, receipts and identifiers with `spike_list` and `spike_id_check`, accounts with `spike_account_check`, groups with `spike_group_check`, and paths with `spike_target_check`, `spike_owned_check` or `spike_root_check`. No pattern may be able to match the product identity, another product, or an Apple or system account. Remove files by explicit path, never with a glob. This procedure removes only identifiers that carry the spike prefix; if maintainers fix an identity value without it, the checks change through review first. PD-99 fixes the role-account names and the install root without it. The one exception is test software in the test account (4.14, PRD PD-133), which carries its vendor's names: it is matched only with `spike_software_check`, against a fixed list of places, and never by a pattern.
4. **Never select by UID range alone.** UID 450 to 499 is used for listing and verification only. An account is deleted only by its exact name, after its UID and `GeneratedUID` match the spike report and the `.accounts` marker (SA 3.11).
5. **Never touch a production vault** (AGENTS.md section 6). No cleanup command names the product install root, a product label, a product role account or a production vault path. Once a real vault exists, spikes still run in the test account (plan 2.2 item 1), so product state may show in a listing: leave it untouched; this procedure never removes it.
6. **No global resets.** These commands reach state that is not the spike's and are never used in cleanup: `sfltool resetbtm`, `tccutil reset` without a bundle identifier, `spctl --reset-default` and any command that turns Gatekeeper off (SA 6.1 tells the owner never to turn it off), `pfctl -F all` or a flush without `-a`, `pfctl -d` when packet filtering was on before the spike, `bioutil -p` and `bioutil -d`, `launchctl bootout` of a whole domain, and `dscl` or `sysadminctl` deletion of any account the spike report does not name.
7. **No secrets.** Never use `security ... -g` or `-w`, which print secret values, and never paste a secret into a report, a commit or chat (AGENTS.md section 3 rule 4).
8. **Stop and escalate** if a listing shows anything unexpected: an item the spike report does not name, a name close to the product identity, an account in UID 450 to 499 the report does not explain, a `LISTING FAILED` line that a correct account and `sudo` do not clear, or a command that fails. Stop, record what was seen, and raise it to maintainers (AGENTS.md section 9). Do not guess and do not start the next spike.

### 3.3 Which account runs each step

Paths with `~`, the `gui/$(id -u)` domain, the `security` keychain commands and the user trust settings act on whichever account types them, so a step run in the wrong account shows nothing and looks clean.

- **In the test account, as that user:** 4.1 (keys and keychain items, first), 4.3, 4.10 (its downloads), 4.13 (user trust settings), 4.14, and the per-user readings of section 5 (`bioutil -r`, `bioutil -c`, the per-user privacy answers).
- **In an administrator account, with `sudo`, in a Terminal with no agent running (rule 1):** 4.2, 4.4 to 4.9, 4.11, 4.12, 4.13 (system keychain and admin trust settings) and the system-wide settings of section 5. The test account is a Standard account (PD-98); these steps cover state that exists only in a guest (section 1).
- **`experiments/verify-clean.sh`:** run once in the test account and once in the account used for the root steps.

### 3.4 Order

The steps run in the order of section 4, because later steps need what earlier ones leave: delete the Secure Enclave keys with the spike app while its bundle is still in the install root (4.1); stop launchd jobs (4.2, 4.3); stop remaining processes (4.4); record accounts, groups and the `.accounts` marker (4.5); list and remove files owned by the role accounts (4.6); remove the install root and system-wide files (4.7); remove group memberships, then delete accounts and groups (4.8); forget receipts (4.9); then the downloads, Gatekeeper, sandbox, packet-filter, trust and owner-account steps (4.10 to 4.14) and the settings of section 5; then the clean-state check of section 6.

## 4. Removal and verification per kind of state

Commands and flags are checked against the manual pages of macOS 27.0.1 (build 26A434) on 2026-12-13 (`launchctl`, `dscl`, `dseditgroup`, `pkgutil`, `security`, `tccutil`, `pfctl`, `spctl`, `xattr`, `tmutil`, `systemsetup`, `bioutil`, `profiles`, `ps`, `pgrep`, `find`, `codesign`, `DevToolsSecurity`), and `sysadminctl` and `sfltool` against their usage text, which is all they ship; anything else is marked UNVERIFIED. Commands are checked for syntax and documented effect, not run against spike state. `launchctl print` output "is NOT API" (`man launchctl`), so it is read by a person.

### 4.1 Secure Enclave keys and keychain items (test account, first)

- Secure Enclave keys: delete them with the spike app's own delete operation (the `DeviceKeys` protocol includes "delete keys", ADR 0036) while the app bundle still exists, and verify with the spike app's own lookup returning no key. Also delete every copied key blob the report lists (F1/SP-14 and F1/SP-1 use copied blobs), one at a time: `spike_target_check "${TARGET:?}" && rm -- "${SPIKE_TARGET_OK:?}"`.
- Items the spike wrote under its keychain identifier in the file-based keychains: list with `security find-generic-password -s "${SPIKE_KEYCHAIN_ID:?}"` and `security find-internet-password -s "${SPIKE_KEYCHAIN_ID:?}"` (attributes only, no `-g`), and delete with `spike_id_check "${SPIKE_KEYCHAIN_ID:?}" && security delete-generic-password -s "${SPIKE_ID_OK:?}"` or `spike_id_check "${SPIKE_KEYCHAIN_ID:?}" && security delete-internet-password -s "${SPIKE_ID_OK:?}"`, repeated until each find command exits with status 44 and reports that the item could not be found (`man security`; status 44 for a missing item was observed on 2026-12-13). Any other non-zero status is a failed listing, not a clean result.
- Data protection keychain: `man security` does not say that the `security` tool reads the data protection keychain, so whether these commands see items there is UNVERIFIED. A `security` result of "not found" is therefore not proof that no spike key remains; the spike app's own lookup is the check.
- What deleting the keychain item does and does not remove is UNVERIFIED: whether a copied key blob stays usable on this Mac after the item is deleted, and whether the Secure Enclave keeps any per-key state, are not stated by the records (PRD OQ-104), and no primary Apple source checked on 2026-12-13 describes key deletion. F1/SP-14 records copied-blob behaviour; a cleanup check that tries a copied blob after deletion, or Apple's developer documentation on Secure Enclave keys, would verify it.
- The keychain files F1/SP-8 deletes or corrupts are the test account's own; restoring them is recorded in the report. The records do not say which files the row targets.

### 4.2 LaunchDaemons and the global LaunchAgent (administrator)

- List jobs in the system domain: `spike_list launchctl print system`.
- Inspect one job: `sudo launchctl print "system/${LABEL:?}"`. Shows its plist path, program and state.
- Stop and unload it: `spike_id_check "${LABEL:?}" && sudo launchctl bootout "system/${SPIKE_ID_OK:?}"`. Removes the service from the system domain (`man launchctl`, `bootout`).
- The global LaunchAgent in `/Library/LaunchAgents/` loads in every GUI session (SA 3.4), including the owner's daily account. `who` lists logged-in users and `id -u NAME` gives each `USER_UID`. For each one, list with `spike_list sudo launchctl print "gui/${USER_UID:?}"` and remove with `spike_id_check "${LABEL:?}" && sudo launchctl bootout "gui/${USER_UID:?}/${SPIKE_ID_OK:?}"`. Reading another user's GUI domain without `sudo` fails ("Could not find domain"), which `spike_list` reports as `LISTING FAILED`.
- List plist files, one directory at a time so the folder of each plist is visible: `spike_list ls -l /Library/LaunchDaemons` and `spike_list ls -l /Library/LaunchAgents`.
- Remove one plist by its full listed path: set `TARGET`, then `spike_target_check "${TARGET:?}" && sudo rm -- "${SPIKE_TARGET_OK:?}"`.
- Verify: every listing of this step prints `none:`.

### 4.3 User LaunchAgents and disabled overrides (test account)

- A user LaunchAgent written in the test account (F1/SP-16): list with `spike_list ls -l "$HOME/Library/LaunchAgents"` and `spike_list launchctl print "gui/$(id -u)"`; remove with `spike_id_check "${LABEL:?}" && launchctl bootout "gui/$(id -u)/${SPIKE_ID_OK:?}"`, then `spike_target_check "${TARGET:?}" && rm -- "${SPIKE_TARGET_OK:?}"`. No root needed.
- Disabled overrides (F3/S13): list with `spike_list launchctl print-disabled "gui/$(id -u)"` and `spike_list launchctl print-disabled system`. Each entry reads `"LABEL" => disabled` or `"LABEL" => enabled` (output observed on 2026-12-13). Only a `=> disabled` line for a spike label is a finding; `=> enabled` lines stay recorded after `enable`, here and in the disabled-services section of `launchctl print system`, and `spike_list` drops them. A disabled state persists across boots (`man launchctl`). Undo with `spike_id_check "${LABEL:?}" && launchctl enable "gui/$(id -u)/${SPIKE_ID_OK:?}"` or, in the administrator account, `spike_id_check "${LABEL:?}" && sudo launchctl enable "system/${SPIKE_ID_OK:?}"`.

### 4.4 Processes (administrator)

- List, after `spike_root_check` printed `root-ok`: `pgrep -lf -- "${SPIKE_ROOT_REAL:?}"` (`man pgrep`: `-f` matches full argument lists, and pgrep never matches itself) and `ps -u "${ACCOUNT:?}" -o pid,user,command` for each spike role account (`man ps`: `-u` takes user names). `pgrep` exits 1 when nothing matches; any other non-zero status is a failed listing.
- Stop one listed process, by its listed number only: `spike_pid_check && sudo kill -TERM "${SPIKE_PID_OK:?}"`. For a process of a role account, run `spike_account_check` (4.5) first.
- Verify: `pgrep` exits 1, and `ps -u` lists no process under the role account.

### 4.5 Role accounts and groups: record before removal (administrator)

- List local accounts in the role range for review: `dscl . -list /Users UniqueID`, then read the lines with a UID from 450 to 499. Every such line must be a spike account named in the report or explained; otherwise stop (rule 8).
- Read one account: `dscl . -read "/Users/${ACCOUNT:?}" UniqueID GeneratedUID PrimaryGroupID NFSHomeDirectory UserShell IsHidden`. Record `UniqueID` as `ACCOUNT_UID`, and set `ACCOUNT_GUID` to the `GeneratedUID` that the report records.
- Read the marker: `cat "${SPIKE_ROOT_REAL:?}/.accounts"`. The marker records each role account's `GeneratedUID` and UID (SA 3.11). Name, UID and `GeneratedUID` must match the spike report and the marker; on any mismatch stop. Then `spike_account_check` must print `account-ok`; the later steps of this account need it. A spike that did not install through the package may have no marker: then the `GeneratedUID` recorded in the report when the account was created is used, and with neither record the account is not deleted and the step stops (rule 8).
- Groups: the records do not say whether a role account gets its own group. List groups whose name or ID the report records with `dscl . -read "/Groups/${GROUP:?}" PrimaryGroupID GroupMembership`, and the groups that list the account as a member with `dscl . -search /Groups GroupMembership "${ACCOUNT:?}"`. Record each result.
- A second local account created for F3/S4 or F3/S9 is not a role account: delete it by its exact name from the report through System Settings, Users and Groups, after checking it holds nothing the owner needs.

### 4.6 Files owned by the role accounts outside the install root (administrator)

- List: `sudo find /Library /private/var /private/tmp /Users/Shared -user "${ACCOUNT:?}" -print`. Covers the core account's temporary directories under `/private/var/folders`, which F5/SP-2 names, and any container or file the account wrote elsewhere. A `find` that exits non-zero (for example on an unreadable directory) is a failed listing; record the error.
- Remove each listed path that the spike created and the install root does not hold, one at a time: `spike_owned_check "${TARGET:?}" && sudo rm -R -- "${SPIKE_TARGET_OK:?}"`. The check asks for the resolved path to be typed back. A listed path the report does not explain is a stop (rule 8).
- After the account is deleted (4.8), repeat the listing with `-uid "${ACCOUNT_UID:?}"` in place of `-user`; it must print nothing and exit 0.

### 4.7 Install root, runtime directories, sockets and system-wide files (administrator)

- Check and resolve the root: `spike_root_check` must print `root-ok` with the resolved path.
- List the install root: `sudo ls -laR "${SPIKE_ROOT_REAL:?}"`. It holds `bin/`, the app bundle, `data/`, `run/` with the sockets, `helper/`, the courier socket and `.accounts` (SA 11), plus the package copies of F3/S15 if the report places them there.
- List what the package installed: `pkgutil --files "${PKG_ID:?}"`. Lists every path the receipt records; each must be covered by this step or 4.2.
- Remove the install root: `spike_root_check && sudo rm -R -- "${SPIKE_ROOT_REAL:?}"`.
- System-wide files outside the root that the report names, for example the spike native messaging manifest in `/Library/Google/Chrome/NativeMessagingHosts/` (SA 11, PD-78 (a)): list with `spike_list ls -l /Library/Google/Chrome/NativeMessagingHosts`, then for each: `spike_target_check "${TARGET:?}" && sudo rm -- "${SPIKE_TARGET_OK:?}"`.
- Sockets: launchd creates the helper and courier socket nodes (`SockPathOwner`, `SockPathMode`, SA 11) and the core's sockets are under `run/` (SA 11). They go with the install root. Verify: `sudo find "/Library/Application Support" -type s -print` exits 0 and shows no spike path.
- Memory dumps: they stay inside the disposable guest and are deleted with it once the report is written, and the report never holds memory content (PRD PD-133).
- Any file the report names elsewhere: remove each by its recorded path with `spike_target_check "${TARGET:?}" && sudo rm -- "${SPIKE_TARGET_OK:?}"`.
- Verify: `spike_root_check` prints `ABSENT` and returns 3. `CANNOT READ` is not a clean result.

### 4.8 Group memberships, role accounts and groups (administrator)

- For each group that 4.5 found listing the account as a member, remove the membership first: `spike_account_check && sudo dseditgroup -o edit -d "${SPIKE_ACCOUNT_OK:?}" -t user "${GROUP:?}"` (`man dseditgroup`: `-d` names the record to delete from the group, `-t` its type).
- Delete one account, by the exact name checked in 4.5: `spike_account_check && sudo dscl . -delete "/Users/${SPIKE_ACCOUNT_OK:?}"`. `dscl -delete` removes the record (`man dscl`).
- Delete one group the spike created, by its exact name and group ID from the report, once it has no members: `spike_group_check && sudo dseditgroup -o delete "${SPIKE_GROUP_OK:?}"` (`man dseditgroup`, `-o delete`).
- Verify: `dscl . -read "/Users/${ACCOUNT:?}"` and `id "${ACCOUNT:?}"` fail, `dscl . -read "/Groups/${GROUP:?}"` fails for each deleted group, `dscl . -search /Groups GroupMembership "${ACCOUNT:?}"` exits 0 and prints nothing, and the UID listing of 4.5 no longer shows the account.
- `sysadminctl -deleteUser` also exists; its usage text says role accounts need a name starting with `_` and a UID in 450 to 499, but no manual page exists on macOS 27.0.1 and whether it deletes a role account with home `/var/empty` cleanly is UNVERIFIED. Use `dscl` unless a spike result verifies it.

### 4.9 Installer receipts (administrator)

- List: `spike_list pkgutil --pkgs`, then `pkgutil --pkg-info "${PKG_ID:?}"`. The receipt identifier is fixed in plan 2.1 "Identity values"; the spike report confirms it.
- Remove: `spike_id_check "${PKG_ID:?}" && sudo pkgutil --forget "${SPIKE_ID_OK:?}"`. "Discard all receipt data about package-id, but do not touch the installed files" (`man pkgutil`), so it runs after 4.7.
- Verify: `spike_list pkgutil --pkgs` prints `none:`.

### 4.10 Downloaded packages, quarantine and Gatekeeper (test account)

- List the spike packages the test account downloaded and their quarantine attribute: `xattr -p com.apple.quarantine "${TARGET:?}"` (`man xattr`, `-p`).
- Remove each downloaded package and spike build copy by explicit path: `spike_target_check "${TARGET:?}" && rm -- "${SPIKE_TARGET_OK:?}"`.
- Open Anyway approvals (F3/S1, TR/SP-36): since macOS 15, "operations that modify the rule database or the global state of the assessment subsystem will no longer be supported" (`man spctl`). How an Open Anyway approval is stored, whether it survives removal of the file, and how to remove it are UNVERIFIED (F3/S1 and TR/SP-36 run only in a guest, PD-98); a spike that records `spctl --assess` of a fresh copy of the same file after cleanup would verify it. Never turn Gatekeeper off (SA 6.1).

### 4.11 Sandbox profiles

- No record names a sandbox profile file on disk: the helper enters its sandbox at start through the App Sandbox entitlement or `sandbox_init` (SA 3.2). Any file a sandboxed spike process wrote is found by the owner-file listing of 4.6. If a spike report records a profile file, remove it with `spike_target_check "${TARGET:?}" && sudo rm -- "${SPIKE_TARGET_OK:?}"` and list its directory to verify.

### 4.12 Packet-filter rule (administrator; only if SA/S-2 installed the DP-9 rule)

- The records say the postinstall "adds a packet-filter rule that blocks all network traffic for the helper account's uid" (SA 3.2, ADR 0004 DP-9) and name no anchor or file (SA/S-2 runs only in a guest, PD-98). Reading packet-filter state needs root: `pfctl -s Anchors` fails without it (checked 2026-12-13).
- Before the spike, record: a copy of `/etc/pf.conf` in the file named by `PF_CONF_BEFORE`; `sudo pfctl -s References` in the file named by `PF_REFS_BEFORE`; the token that `pfctl -E` reports if the spike enables packet filtering, as `TOKEN` in the report (that `-E` prints a token is UNVERIFIED until it is recorded); `sudo pfctl -v -s Anchors`, which shows every anchor recursively (`man pfctl`: with `-v`, "all anchors attached under the target anchor will be displayed recursively"); `sudo pfctl -s rules`, the rules of the main ruleset; `sudo pfctl -a "${ANCHOR:?}" -s rules` for every anchor that the recursive list shows, because a rule added inside an existing anchor changes neither the anchor list nor the main rules; and the `Status:` line of `sudo pfctl -s info`, compared only on its enabled or disabled word, because the rest of `-s info` holds counters. The exact text of the `Status:` line is not in `man pfctl` and is UNVERIFIED until it is recorded.
- List: the same three commands, `sudo pfctl -a "${ANCHOR:?}" -s rules`, `ls -l /etc/pf.anchors` and `grep -n -F -- "${SPIKE_PREFIX:?}" /etc/pf.conf`. Each command must exit 0; `grep` exits 1 when nothing matches.
- Remove: `spike_id_check "${ANCHOR:?}" && sudo pfctl -a "${SPIKE_ID_OK:?}" -F rules` flushes the filter rules of that anchor only (`man pfctl`, `-a` applies `-F` to the named anchor); `spike_id_check` refuses Apple's own anchors, such as `com.apple`. Restore `/etc/pf.conf` from the saved copy with `cmp -s "${PF_CONF_BEFORE:?}" /etc/pf.conf || sudo cp -- "${PF_CONF_BEFORE:?}" /etc/pf.conf` (a named exception, section 3.1), delete any anchor file the spike added with `spike_target_check "${TARGET:?}" && sudo rm -- "${SPIKE_TARGET_OK:?}"`, and reload with `cmp -s "${PF_CONF_BEFORE:?}" /etc/pf.conf && sudo pfctl -f /etc/pf.conf`. If the spike enabled packet filtering with `-E`, release its token with `spike_token_check && sudo pfctl -X "${SPIKE_TOKEN_OK:?}"` (`man pfctl`).
- Verify: `sudo pfctl -v -s Anchors`, `sudo pfctl -s rules` and `sudo pfctl -a "${ANCHOR:?}" -s rules` for every anchor of the before-state and of the current list equal their recorded before-state, and the `Status:` word equals the recorded one.

### 4.13 Test certificate authority and trust settings

- The local TLS test CA is never in system trust on a production Mac (plan 2.2 item 5). After any spike that used it, in the administrator account: `security find-certificate -a -c "${CA_NAME:?}" /Library/Keychains/System.keychain` exits 44 with "could not be found", and `security dump-trust-settings -d` shows no entry for it (`man security`, `-d` shows admin trust settings). In the test account: `security dump-trust-settings`, which shows the current user's trust settings, shows no entry for it. Any other failure is a failed listing.
- If it is found, stop first and record it (rule 8), because the plan forbids it there. Removal, once maintainers are told, in this order, because trust removal reads the certificate the last step deletes: admin trust, in the administrator account, `spike_cert_check "${CA_KEYCHAIN:?}" && spike_cert_file_check "${CERT_FILE:?}" && sudo security remove-trusted-cert -d "${SPIKE_CERT_FILE_OK:?}"` ("the process must be running as root, or admin authentication is required", `man security`); user trust, in the test account, `spike_cert_check "${CA_KEYCHAIN:?}" && spike_cert_file_check "${CERT_FILE:?}" && security remove-trusted-cert "${SPIKE_CERT_FILE_OK:?}"`; then the certificate, in the administrator account, `spike_cert_check /Library/Keychains/System.keychain && sudo security delete-certificate -Z "${SPIKE_CERT_OK:?}" "${SPIKE_CERT_KEYCHAIN:?}"` (`man security`: `-Z` names the certificate by its SHA-256 or SHA-1 hash). The acceptance path of `spike_cert_check` was not tested, because no spike certificate exists to test it on.

### 4.14 Owner-account state in the test account

- MCP client registrations of the spike (F4/S1, F3/S11; SA 6.19 step 3): remove each with the client's own remove command and record it. The records do not give each client's configuration path.
- The unpacked spike extension (F4/S5, SA/S-11): remove it by hand in Chrome, as the product does (SA 6.19 step 3). A user-level native messaging manifest written by SA/S-11 item 7: remove it with `spike_target_check "${TARGET:?}" && rm -- "${SPIKE_TARGET_OK:?}"` (the path is open, PRD OQ-105).
- Backup files written to iCloud Drive, Dropbox or an external drive (F5/SP-4): delete the spike folders by their recorded paths; cloud copies sync off the Mac, so check the cloud service's own deleted-items view.
- Test software installed on the host for the spike (section 1, PRD PD-133), one program at a time, in the test account:
  - Before the installation: the list covers Claude Code and Codex from the vendor's own install script, OpenCode from its install script, LM Studio, the stable channel of Chrome, and Bitwarden's desktop app. Another channel or build (Chrome Beta, Dev, Canary or for Testing, Chromium), another program, or an installation through a package manager such as Homebrew or npm needs its places added to the list, through review, before it is installed.
  - Before the removal: sign it out of its test accounts and quit it, with its background services. Where the report records a launchd job, a login item or a keychain item that the program itself created, remove it with the program's own command or by hand in System Settings or Keychain Access, and record it; no command of this file removes it.
  - List: `spike_software_list`. Compare what it prints with the places the report records. A place that is printed and is not in the report, or that is in the report and is not on the list of `_spike_software_places`, stops the cleanup (rule 8); a missing place is added to the list through review, never removed by another command. A place refused as a symbolic link stops the cleanup too: the data it points to is still there. `rm -R` removes a link inside a listed place and not what it points to, so data that the report records outside the listed places is a missing place as well.
  - Remove, for each place that the listing printed and the report names: `spike_software_check "${SOFTWARE_PLACE:?}" && rm -R -- "${SPIKE_SOFTWARE_OK:?}"`. A line that an installer added to a shell start-up file, such as `~/.zshrc`, is removed by hand to the state the report recorded before the installation.
  - Verify: `spike_software_list` prints `none: test software` and returns 0, and no process, launchd job, login item or keychain item that the report records for the program is left.
  - Where the list comes from (read on 2026-12-24): the setup page of Claude Code for its launcher, versions and settings; the install script and the configuration page of Codex; the install script, the configuration page and the troubleshooting page of OpenCode; the model import page of LM Studio for `.lmstudio`; Chromium's `docs/user_data_dir.md` for Chrome's profile and cache; and Bitwarden's data storage page, which names one macOS folder for the direct download, one for the Mac App Store build and one for its command-line program; all three are listed. Whether macOS lets a terminal remove a folder below `Library/Containers` is UNVERIFIED; if it refuses, the cleanup is not done until the folder is gone. The names of the three app bundles, that each app can be installed in the test account's own `Applications` folder, and that a program writes nowhere else are UNVERIFIED until a run records them. OpenCode's documentation names a cache folder without its path, and no place is listed for the iCloud and Dropbox accounts, whose folders the backup item above covers; a Dropbox app needs its places added to the list first.

## 5. Settings that carry no spike name

These changes carry no spike identifier, so no prefix match finds them. Before the spike, record each value the spike may change; at cleanup, restore that value and record the value after.

| Setting | Spike rows | Read before and after | Restore |
|---|---|---|---|
| Remote Login (SSH) | F1/SP-16; F2/S-1 and F3/S9 if their `sshd` test server is the system service | `sudo systemsetup -getremotelogin` (`man systemsetup`) | Only if it was off before: `case "${REMOTE_LOGIN_BEFORE:?}" in *[Oo]ff) sudo systemsetup -setremotelogin off ;; *) echo "REFUSE: Remote Login was on before the spike" ;; esac`; the manual page says it "Requires Full Disk Access privileges", and the exact text of the `-getremotelogin` output is UNVERIFIED until it is recorded. Or System Settings, General, Sharing |
| Full Disk Access and System and App Protection Override for a terminal | F3/S3 | System Settings, Privacy and Security | Switch off by hand |
| TCC answers for spike apps (iCloud Drive, Dropbox, files and folders, Accessibility) | SA/S-5, F5/SP-4, F1/SP-13 | System Settings, Privacy and Security | `spike_id_check "${BUNDLE_ID:?}" && tccutil reset All "${SPIKE_ID_OK:?}"` for each spike bundle identifier (`man tccutil`); it resets every decision for that identifier, so see the rule below the table |
| Developer Tools access | F1/SP-7 | `DevToolsSecurity -status` and `dscl . -read /Groups/_developer GroupMembership` (`man DevToolsSecurity`) | Set back by hand to the recorded value; whether `lldb` attach changes either is UNVERIFIED |
| Login Items and background items | F3/S1, F3/S12 | System Settings, General, Login Items and Extensions; `sudo sfltool dumpbtm` | Removing the plists (4.2) and switching back any toggled item by hand. `sfltool dumpbtm` appears only in the tool's usage text and not in `man sfltool`, so its output and whether it needs root are UNVERIFIED; whether entries clear when the plists are removed is UNVERIFIED |
| Touch ID enrolment and Touch ID for unlock | F1/SP-2, F1/SP-13 | `bioutil -r` and `bioutil -c` for the current user; `bioutil -r -s` for system-wide settings (`man bioutil`) | Re-enrol fingers and switch settings back by hand in System Settings, Touch ID and Password |
| Magic Keyboard with Touch ID pairing | F1/SP-13 | System Settings, Bluetooth | Pair again by hand |
| Chrome policy `NativeMessagingUserLevelHosts` | SA/S-11 item 10 | The records do not say how the policy is installed (PRD OQ-105). `defaults read /Library/Preferences/com.google.Chrome` and `sudo profiles list` (as root it lists the device's configuration profiles, `man profiles`) are candidate places; that Chrome reads policy there is UNVERIFIED | Remove the policy the way the spike report says it was installed |
| Time Machine exclusions | F5/SP-9 | `tmutil isexcluded "${TARGET:?}"` (`man tmutil`) | A sticky exclusion goes with the item. Fixed-path exclusions "are not automatically cleaned up when items are moved or deleted" (`man tmutil`): remove one with `spike_target_check "${TARGET:?}" && sudo tmutil removeexclusion -p "${SPIKE_TARGET_OK:?}"`, which needs root and Full Disk Access. Run it before 4.7 removes the item, while the path still exists for the check |
| `launchctl disable` overrides | F3/S13 | Section 4.3 | Section 4.3 |
| Packet filter | SA/S-2 | Section 4.12 | Section 4.12 |

**`tccutil reset` only for spike bundle identifiers.** A `BUNDLE_ID` is reset only if `spike_id_check` accepts it and the report names it. F1/SP-14 runs a second ad hoc app that reuses the genuine spike app's bundle identifier, so one reset covers both; it never reaches the product, whose identifiers carry the product prefix `<id>` (SA conventions), not the spike prefix. Once a production install exists, check before each reset that the app at the report's path carries the spike identifier: `codesign -d --verbose=2 "${TARGET:?}"` shows its `Identifier` (`man codesign`, `-d`).

## 6. Clean-state checklist

Run in this order after the steps above, each in the account section 3.3 names. Every item must hold before the next spike starts, and every listing must have succeeded (section 3.1).

1. `experiments/verify-clean.sh -p "${SPIKE_PREFIX:?}" -r "${SPIKE_ROOT:?}" -a ACCOUNT ...` (one `-a` per spike role account), run in the test account and in the administrator account, prints no `FOUND` line and no `NOT CHECKED (failed)` line and exits 3 in both. The script needs no root and changes nothing. Its exit codes:

   | Code | Meaning | Accepted |
   |---|---|---|
   | 1 | Spike state found | No |
   | 2 | Usage error, including a refused prefix | No |
   | 3 | Nothing found; only the static checks the script never runs remain, each named on a `NOT CHECKED (manual)` line with the checklist item below that covers it | Yes |
   | 4 | Nothing found, but a listing command failed or `-r` or `-a` was not given, shown on a `NOT CHECKED (failed)` line | No |

   The script has no exit 0, because it alone never proves the clean state. Each account it lists as `REVIEW` (UID 450 to 499) is covered by item 3.
2. In the administrator account: `sudo find /Library /private/var /private/tmp /Users/Shared -uid "${ACCOUNT_UID:?}" -print` exits 0 and prints nothing for each deleted account (4.6); `sudo pfctl -v -s Anchors`, `sudo pfctl -s rules`, the rules of every anchor (`sudo pfctl -a "${ANCHOR:?}" -s rules`) and the `Status:` word of `sudo pfctl -s info` equal their before-state (4.12).
3. Accounts and groups (4.8): `dscl . -list /Users UniqueID` shows no spike account, and every other line with a UID from 450 to 499 is explained in the report; `dscl . -read "/Users/${ACCOUNT:?}"` fails for each deleted account; `dscl . -read "/Groups/${GROUP:?}"` fails for each group the report says the spike created, whether or not it is named after an account; `dscl . -search /Groups GroupMembership "${ACCOUNT:?}"` exits 0 and prints nothing.
4. The global LaunchAgent is gone from every GUI session that was logged in: `spike_list sudo launchctl print "gui/${USER_UID:?}"` prints `none:` for each logged-in user (4.2).
5. Keychain items (test account, 4.1): `security find-generic-password -s "${SPIKE_KEYCHAIN_ID:?}"` and `security find-internet-password -s "${SPIKE_KEYCHAIN_ID:?}"` exit 44. This does not cover the data protection keychain (4.1, UNVERIFIED).
6. Secure Enclave keys (test account, 4.1): the spike app's own lookup finds no key, and no copied key blob listed in the report exists.
7. No test CA is in system or admin trust (administrator account) or in user trust (test account) (4.13).
8. Every setting of section 5 equals its value before the spike.
9. The test account's MCP registrations, extension and cloud folders from the spike are removed (4.14).
10. No test software that the report lists, and none of its data, is left on the host (test account, 4.14, PRD PD-133): `spike_software_list` prints `none: test software` and returns 0, and every other item that the report records for the program is gone.

Record in the spike report, in the field "Cleanup done and verified": yes or no, the date, and the evidence: the exact commands run with their output (no secret values, rule 7), the exit status of each `experiments/verify-clean.sh` run, each section 5 value before and after, and any item that could not be removed with the reason. If the answer is no, the next spike does not start; the item is raised to maintainers (rule 8), and no backup exists to restore from (PD-98).

## 7. Limits of this procedure

- It cannot be used until the checks are reviewed for the role-account names and the install root of PD-99, which do not carry the prefix, so the prefix alone cannot find them.
- It cannot prove that Secure Enclave keys, keychain items or copied key blobs are unusable after deletion, that the hidden role accounts were never reachable from other accounts, or that the global LaunchAgent did not run in the owner's daily account during a spike (PRD OQ-104; the role accounts and the global LaunchAgent exist only in a guest, PD-98).
- It names no exact step for state whose place the records do not give: the DP-9 packet-filter rule, the Chrome policy and the user-level manifest, the Time Machine exclusion kind, and Open Anyway approvals. PRD OQ-105 holds the open question for the Chrome policy and the user-level manifest only; for the packet-filter rule, the Time Machine exclusion and the Open Anyway approvals the records name no step, and they exist only in a guest (PD-98). For these, the spike report's record of what was created is the only source.
- For test software it removes only the places on the list of `_spike_software_places` (4.14); it cannot find a place that neither the list nor the report names.
- On the host it needs no administrator account: the test account is a Standard account and no spike uses `sudo` there (PD-98). Its root steps are kept for any row that a ruling under PRD OQ-106 runs otherwise, and then need a Terminal with no agent running (RISK_REGISTER R-73).
- It covers spikes run in the test account on the owner's Mac. A spike run in a guest is undone by deleting the guest (PD-98, RISK_REGISTER R-54), which this procedure does not cover.
- It does not undo a macOS update (F1/SP-9) or remove unified log entries that spike processes wrote.
- It is manual. No record makes it a T2 case.

# Cleanup of spike-installed system state

This procedure undoes what a spike leaves on the owner's Mac outside the separate test account, and proves it is undone, before the next spike starts. It exists because spikes run on the project's only Mac, which is also the owner's daily machine (PD-46; RISK_REGISTER R-54), and because no record gives a cleanup step for spike state: the product uninstall tool `kexat-uninstall` (SA 6.19, ADR 0034) is built much later and removes the product identity, not the spike identity. The rules in [README.md](README.md) and [AGENTS.md](../AGENTS.md) sections 3, 6 and 9 apply in full; this file adds no rule that loosens them.

**This procedure is not usable yet.** Every command below uses shell variables for the spike identity (section 3.1). The spike-only reverse-DNS prefix is not fixed, and no spike runs until maintainers fix it ([README.md](README.md), "Not decided yet"). Until maintainers fix the prefix, and each spike report gives the other identity values, the variables have no value and no command below may be run.

## 1. Principle

- Every spike report records what the spike created outside the test account: each launchd job, account, group, file and directory path, package receipt, keychain item, key, setting and permission, with its exact name. The table in section 2 is a floor taken from the records, not the full list; the report of each run is the authority for what that run created.
- Cleanup runs after every spike that touched system state, and the clean state (section 6) is verified and recorded in the spike report before the next spike starts.
- Settings that carry no spike name (section 5) are recorded as "value before" when the spike starts and restored to that value at cleanup.
- Restoring from the Time Machine backup (PD-42 as amended by PD-46) is the last resort, used when cleanup cannot reach the clean state, not the plan.

## 2. What the records say spikes create

Rows are from IMPLEMENTATION_PLAN sections 2.3 (Wave 1) and 2.4 (Wave 2); section 2.5 (Wave 3) holds production gates, not Phase 0 prototypes (plan 2.5). Every spike runs under the spike identity: a spike-only reverse-DNS prefix, spike role-account names, a spike install root, spike socket paths and a spike-only keychain identifier (plan 2.1 "Identity"). Where a row installs the product shape, the kinds and places follow the product layout of SA section 11 with the spike identity in place of the product one (SA 3.13 item 2, ADR 0036 amendment of 2026-12-08). "Not stated" means no record and no manual page read for this procedure says it. Rows whose Method cell was not found to name state outside the test account, or that name the virtual machine or T2 as where they run (QA/S-1, QA/S-3, QA/S-4, QA/S-7, SA/S-8), are left out; the report of each run still records what it created.

| Spike row | What it creates (kind, name or path as the records give it) | Owner | Survives reboot | Survives deletion of the test account |
|---|---|---|---|---|
| F3/S1 | Spike `.pkg` install: core, helper and courier role accounts in UID 450 to 499, hidden from the login window (plan 2.3 row F3/S1); LaunchDaemon plists for core, helper and courier in `/Library/LaunchDaemons/` and the app LaunchAgent plist in `/Library/LaunchAgents/` (SA 11, SA 3.11); the install root with `bin/`, the app bundle, `data/`, `run/`, `helper/`, the courier socket and the `.accounts` marker (SA 11); the bridge host and its native messaging manifest root-owned in the system-wide location `/Library/Google/Chrome/NativeMessagingHosts/` (plan row F3/S1, SA 11, PD-78 (a)); a package receipt (SA 6.19 step 4 and ADR 0034 name `pkgutil --forget`); Login Items entries, which the row records (plan row F3/S1) | Accounts and plists root; `data/` and `run/` the core role account (SA 11) | Yes: the row's pass criterion is that daemons run after reboot (plan row F3/S1) | Yes: all of it is outside the test account |
| F3/S5 | Same install as F3/S1; root also places a re-signed foreign binary and an ad hoc signed foreign binary at the core's path (plan 2.3 row F3/S5) | root | Yes | Yes |
| F3/S3 | Role-account 0700 directory and 0600 files under `data/`; a terminal granted Full Disk Access, and separately System and App Protection Override (plan 2.3 row F3/S3) | Core role account; the grants are system privacy settings | Files yes; grants not stated | Files yes; grants not stated |
| SA/S-5 | App started by the LaunchAgent from inside the install root; TCC prompts for iCloud Drive and Dropbox recorded (plan 2.3 row SA/S-5); Secure Enclave keys under the confinement of F1/SP-14 | root (bundle); test user (TCC answers, keys) | Not stated for TCC answers | Not stated |
| F1/SP-14, F1/SP-1, F1/SP-3 | Touch ID bound Secure Enclave keys created by the ad hoc spike app; copied key blobs used in the attacks; a second ad hoc app, a second ad hoc app reusing the genuine bundle identifier, an unsigned binary, older retained app builds (plan 2.3 rows F1/SP-14, F1/SP-1); F1/SP-3 runs the core under the spike role account (plan row F1/SP-3). Where the keys are stored without a Team ID access group is decided by F1/SP-14 (ADR 0009 amendment, ADR 0043) | Test user (keys, copies); role account (F1/SP-3) | Not stated | Not stated (section 7) |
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
| F2/S-2 | Memory dumps of the core, helper, courier and bridge host taken as root and searched for the canary (plan 2.4 row F2/S-2). The records do not say where the dumps are written | root | Yes | Not stated |
| F5/SP-2, F5/SP-1 | Spike core with SQLCipher; the core account's temporary directories and `/private/var/folders` are searched for the canary (plan 2.4 rows F5/SP-1, F5/SP-2) | Core role account | Not stated | Yes |
| F5/SP-4, F5/SP-8, TM/SP-29 | Writes to iCloud Drive, Dropbox and an external drive with TCC prompts (plan 2.4 row F5/SP-4); Bitwarden Desktop exports (plan row F5/SP-8); age child started by a launchd daemon (plan row TM/SP-29) | Test user (cloud files, TCC answers) | Yes | Cloud copies yes (they sync off the Mac) |
| F5/SP-9 | Time Machine exclusion of the core directory checked with `tmutil isexcluded` after install, update and rewrite (plan 2.4 row F5/SP-9). The records do not say which kind of exclusion is set | root | Yes | Yes |

## 3. Safety rules for the cleanup itself

### 3.1 Identity variables

Every command uses these variables, set once in the owner's Terminal session from the spike report. Each command expands them as `"${NAME:?}"`, so the shell refuses to run the command if the variable is empty or unset.

```sh
SPIKE_PREFIX=''        # spike-only reverse-DNS prefix fixed by maintainers (plan 2.1 "Identity")
SPIKE_ROOT=''          # spike install root, absolute path, from the spike report
SPIKE_KEYCHAIN_ID=''   # spike-only keychain identifier, from the spike report
```

Per-item values (`LABEL`, `ACCOUNT`, `ACCOUNT_UID`, `PKG_ID`, `TARGET`) are set one at a time from the spike report and the listing that precedes the command, never from a pattern.

Before any other step, check the values:

```sh
case "${SPIKE_PREFIX:?}" in *[!A-Za-z0-9.-]* | .* | *. ) echo REFUSE ;; *.*) echo prefix-ok ;; *) echo REFUSE ;; esac
case "${SPIKE_ROOT:?}" in *..* | *//* | */ | "/Library/Application Support/Kexat" | "/Library/Application Support/Kexat/"*) echo REFUSE ;; /?*/?*/?*) echo root-ok ;; *) echo REFUSE ;; esac
```

The first line accepts only a prefix of letters, digits, dots and hyphens that contains a dot and does not start or end with one. The second accepts only an absolute path of at least three components with no `..`, no `//` and no trailing slash, and refuses the product install root of SA 11 and everything under it. No record fixes where the spike install root lives (section 7); the owner also checks by eye that the value equals the path in the spike report. Do not continue unless the two lines print `prefix-ok` and `root-ok`. `spikes/verify-clean.sh` applies the same prefix rule and a minimum length of five characters.

### 3.2 Rules

1. **The owner runs every command that needs root, in person, typed or pasted by them.** No agent runs a cleanup command. Run cleanup in a Terminal window where no agent program is running, because RISK_REGISTER R-73 (open) records that agents may watch or inject keystrokes in Terminal, where `sudo` asks for the administrator password.
2. **List, read, then remove.** Every destructive command is preceded by the listing command of the same step, and removes only items that the listing printed and the spike report names. Copy each value into its per-item variable by hand; never pipe a listing into a removal command.
3. **Anchor to the spike identity.** Match labels, receipts and keychain items with fixed-string matches on `SPIKE_PREFIX` (`grep -F`), and accounts, paths and receipts by their exact names from the spike report. No pattern may be able to match the product identity, another product, or an Apple or system account. Remove files by explicit path, never with a glob.
4. **Never select by UID range alone.** UID 450 to 499 is used for listing and verification only. An account is deleted only by its exact name, after its UID and `GeneratedUID` match the spike report and the `.accounts` marker (SA 3.11).
5. **Never touch a production vault** (AGENTS.md section 6). No cleanup command names the product install root, a product label, a product role account or a production vault path. Once a real vault exists, spikes still run in the test account (plan 2.2 item 1), so product state may show in a listing: leave it untouched; this procedure never removes it.
6. **No global resets.** These commands reach state that is not the spike's and are never used in cleanup: `sfltool resetbtm`, `tccutil reset` without a bundle identifier, `spctl --reset-default` and any command that turns Gatekeeper off (SA 6.1 tells the owner never to turn it off), `pfctl -F all` or a flush without `-a`, `pfctl -d` when packet filtering was on before the spike, `bioutil -p` and `bioutil -d`, `launchctl bootout` of a whole domain, and `dscl` or `sysadminctl` deletion of any account the spike report does not name.
7. **No secrets.** Never use `security ... -g` or `-w`, which print secret values, and never paste a secret into a report, a commit or chat (AGENTS.md section 3 rule 4).
8. **Stop and escalate** if a listing shows anything unexpected: an item the spike report does not name, a name close to the product identity, an account in UID 450 to 499 the report does not explain, or a command that fails. Stop, record what was seen, and raise it to maintainers (AGENTS.md section 9). Do not guess and do not start the next spike.

### 3.3 Which account runs each step

Paths with `~`, the `gui/$(id -u)` domain and the `security` keychain commands act on whichever account types them, so a step run in the wrong account shows nothing and looks clean.

- **In the test account, as that user:** 4.2, 4.12, 4.14, and the per-user readings of section 5 (`bioutil -r`, `bioutil -c`, the per-user privacy answers).
- **In an administrator account, with `sudo`, in a Terminal with no agent running (rule 1):** 4.1, 4.3 to 4.11, 4.13 and the system-wide settings of section 5. Whether the test account is an administrator is not stated (section 7).
- **`spikes/verify-clean.sh`:** run once in the test account and once in the account used for the root steps.

### 3.4 Order

The steps of section 4 run in this order, because later steps need what earlier ones read: stop launchd jobs, stop remaining processes, record accounts and the `.accounts` marker, list files owned by the role accounts, remove files, delete accounts and groups, forget receipts, then the owner-account and settings steps of sections 4.8 to 5, then the clean-state check of section 6.

## 4. Removal and verification per kind of state

Commands and flags are checked against the manual pages of macOS 27.0.1 (build 26A434) on 2026-12-13 (`launchctl`, `dscl`, `dseditgroup`, `pkgutil`, `security`, `tccutil`, `pfctl`, `spctl`, `xattr`, `tmutil`, `systemsetup`, `bioutil`, `profiles`, `ps`, `find`), and `sysadminctl` and `sfltool` against their usage text, which is all they ship; anything else is marked UNVERIFIED. Commands are checked for syntax and documented effect, not run: none has been run against spike state. `launchctl print` output "is NOT API" (`man launchctl`), so it is read by a person, never parsed.

### 4.1 LaunchDaemons and the global LaunchAgent

- List jobs in the system domain: `launchctl print system | grep -F -- "${SPIKE_PREFIX:?}"`. Shows every loaded system job whose label carries the prefix.
- Inspect one job: `sudo launchctl print "system/${LABEL:?}"`. Shows its plist path, program and state.
- Stop and unload it: `sudo launchctl bootout "system/${LABEL:?}"`. Removes the service from the system domain (`man launchctl`, `bootout`).
- The global LaunchAgent in `/Library/LaunchAgents/` loads in every GUI session (SA 3.4), including the owner's daily account. For each logged-in user, list with `launchctl print "gui/${USER_UID:?}" | grep -F -- "${SPIKE_PREFIX:?}"` and remove with `sudo launchctl bootout "gui/${USER_UID:?}/${LABEL:?}"`. `who` lists logged-in users and `id -u NAME` gives a UID.
- List plist files: `ls -l /Library/LaunchDaemons /Library/LaunchAgents | grep -F -- "${SPIKE_PREFIX:?}"`.
- Remove one plist by its listed path: `sudo rm -- "${TARGET:?}"`.
- Verify: both list commands print nothing.

### 4.2 User LaunchAgents and disabled overrides in the test account

- A user LaunchAgent written in the test account (F1/SP-16): list with `ls -l ~/Library/LaunchAgents | grep -F -- "${SPIKE_PREFIX:?}"` and `launchctl print "gui/$(id -u)" | grep -F -- "${SPIKE_PREFIX:?}"`; remove with `launchctl bootout "gui/$(id -u)/${LABEL:?}"` and `rm -- "${TARGET:?}"`. No root needed.
- Disabled overrides (F3/S13): list with `launchctl print-disabled "gui/$(id -u)" | grep -F -- "${SPIKE_PREFIX:?}"` and `launchctl print-disabled system | grep -F -- "${SPIKE_PREFIX:?}"`. A disabled state persists across boots (`man launchctl`). Undo with `launchctl enable "gui/$(id -u)/${LABEL:?}"` (or `sudo launchctl enable "system/${LABEL:?}"`). Whether `enable` removes the override entry or leaves it recorded as enabled is UNVERIFIED; running `print-disabled` after `enable` and recording the output verifies it.

### 4.3 Processes

- List: `ps -axo pid,user,command | grep -F -- "${SPIKE_ROOT:?}"` and `ps -U "${ACCOUNT_UID:?}" -o pid,user,command` for each spike role account (`man ps`: `-U` takes real user IDs). Shows processes still running from the install root or under a role account after bootout.
- Stop one listed process: `sudo kill -TERM "${PID:?}"`, by its listed number only.
- Verify: both listings print no process.

### 4.4 Role accounts and groups: record before removal

- List local accounts in the role range for review: `dscl . -list /Users UniqueID | awk '$2 >= 450 && $2 <= 499'`. Every line must be a spike account named in the report or explained; otherwise stop (rule 8).
- Read one account: `dscl . -read "/Users/${ACCOUNT:?}" UniqueID GeneratedUID PrimaryGroupID NFSHomeDirectory UserShell IsHidden`. Record `UniqueID` as `ACCOUNT_UID`.
- Read the marker: `cat "${SPIKE_ROOT:?}/.accounts"`. The marker records each role account's `GeneratedUID` and UID (SA 3.11). Name, UID and `GeneratedUID` must match the spike report and the marker; on any mismatch stop. A spike that did not install through the package may have no marker: then the `GeneratedUID` recorded in the report when the account was created is used, and with neither record the account is not deleted and the step stops (rule 8).
- A second local account created for F3/S4 or F3/S9 is not a role account: delete it by its exact name from the report through System Settings, Users and Groups, after checking it holds nothing the owner needs.
- Groups: the records do not say whether a role account gets its own group. List with `dscl . -list /Groups PrimaryGroupID | grep -F -- "${ACCOUNT:?}"` and `dscl . -search /Groups GroupMembership "${ACCOUNT:?}"`, and record what appears.

### 4.5 Files owned by the role accounts outside the install root

- List: `sudo find /Library /private/var /private/tmp /Users/Shared -user "${ACCOUNT:?}" -print`. Covers the core account's temporary directories under `/private/var/folders`, which F5/SP-2 names, and any container or file the account wrote elsewhere.
- Remove each listed path that the spike created: `sudo rm -R -- "${TARGET:?}"`. A listed path the report does not explain is a stop (rule 8).
- After the account is deleted (4.7), repeat the listing with `-uid "${ACCOUNT_UID:?}"` in place of `-user`; it must print nothing.

### 4.6 Install root, runtime directories, sockets and system-wide files

- List the install root: `sudo ls -laR "${SPIKE_ROOT:?}"`. It holds `bin/`, the app bundle, `data/`, `run/` with the sockets, `helper/`, the courier socket and `.accounts` (SA 11), plus the package copies of F3/S15 if the report places them there.
- List what the package installed: `pkgutil --files "${PKG_ID:?}"`. Lists every path the receipt records; each must be covered by this step or 4.1.
- Remove the install root: `sudo rm -R -- "${SPIKE_ROOT:?}"`. Run only after the check of 3.1 printed `root-ok`.
- System-wide files outside the root that the report names, for example the spike native messaging manifest in `/Library/Google/Chrome/NativeMessagingHosts/` (SA 11, PD-78 (a)): list with `ls -l /Library/Google/Chrome/NativeMessagingHosts/` and remove each by explicit path with `sudo rm -- "${TARGET:?}"`.
- Sockets: launchd creates the helper and courier socket nodes (`SockPathOwner`, `SockPathMode`, SA 11) and the core's sockets are under `run/` (SA 11). They go with the install root. Verify none is left: `sudo find "/Library/Application Support" -type s -print` must show no spike path.
- Memory dumps of F2/S-2 and any file the report names elsewhere: remove each by its recorded path.
- Verify: `ls -ld "${SPIKE_ROOT:?}"` fails with "No such file or directory".

### 4.7 Delete role accounts and groups

- Delete one account, by the exact name checked in 4.4: `sudo dscl . -delete "/Users/${ACCOUNT:?}"`. `dscl -delete` removes the record (`man dscl`).
- Delete one group the spike created, by exact name: `sudo dseditgroup -o delete "${GROUP:?}"` (`man dseditgroup`, `-o delete`).
- Verify: `dscl . -read "/Users/${ACCOUNT:?}"` fails, `id "${ACCOUNT:?}"` fails, and the UID listing of 4.4 no longer shows the account.
- `sysadminctl -deleteUser` also exists; its usage text says role accounts need a name starting with `_` and a UID in 450 to 499, but no manual page exists on macOS 27.0.1 and whether it deletes a role account with home `/var/empty` cleanly is UNVERIFIED. Use `dscl` unless a spike result verifies it.

### 4.8 Installer receipts

- List: `pkgutil --pkgs | grep -F -- "${SPIKE_PREFIX:?}"`, then `pkgutil --pkg-info "${PKG_ID:?}"`. The records do not give the receipt identifier; it comes from the spike report.
- Remove: `sudo pkgutil --forget "${PKG_ID:?}"`. "Discard all receipt data about package-id, but do not touch the installed files" (`man pkgutil`), so it runs after 4.6.
- Verify: the listing prints nothing.

### 4.9 Downloaded packages, quarantine and Gatekeeper

- List the spike packages the test account downloaded and their quarantine attribute: `xattr -p com.apple.quarantine "${TARGET:?}"` (`man xattr`, `-p`).
- Remove each downloaded package and spike build copy by explicit path: `rm -- "${TARGET:?}"`.
- Open Anyway approvals (F3/S1, TR/SP-36): since macOS 15, "operations that modify the rule database or the global state of the assessment subsystem will no longer be supported" (`man spctl`). How an Open Anyway approval is stored, whether it survives removal of the file, and how to remove it are UNVERIFIED; a spike that records `spctl --assess` of a fresh copy of the same file after cleanup would verify it. Never turn Gatekeeper off (SA 6.1).

### 4.10 Sandbox profiles

- No record names a sandbox profile file on disk: the helper enters its sandbox at start through the App Sandbox entitlement or `sandbox_init` (SA 3.2). Any file a sandboxed spike process wrote is found by the owner-file listing of 4.5. If a spike report records a profile file, remove it by its recorded path and list its directory to verify.

### 4.11 Packet-filter rule (only if SA/S-2 installed the DP-9 rule)

- The records say the postinstall "adds a packet-filter rule that blocks all network traffic for the helper account's uid" (SA 3.2, ADR 0004 DP-9) and name no anchor or file. Before the spike, save a copy of `/etc/pf.conf` and record `sudo pfctl -s info` (enabled or not) and `sudo pfctl -s Anchors`. Reading packet-filter state needs root: `pfctl -s Anchors` fails without it (checked 2026-12-13).
- List: `sudo pfctl -s Anchors`, `sudo pfctl -a "${ANCHOR:?}" -s rules`, `ls -l /etc/pf.anchors`, and `grep -n -F -- "${SPIKE_PREFIX:?}" /etc/pf.conf`.
- Remove: `sudo pfctl -a "${ANCHOR:?}" -F rules` flushes the filter rules of that anchor only (`man pfctl`, `-a` applies `-F` to the named anchor). Restore `/etc/pf.conf` from the saved copy, delete any anchor file the spike added by explicit path, and reload with `sudo pfctl -f /etc/pf.conf`. If the spike enabled packet filtering with `-E`, release its token with `sudo pfctl -X "${TOKEN:?}"` (`man pfctl`).
- Verify: `sudo pfctl -s Anchors` and `sudo pfctl -s info` match the values recorded before the spike.

### 4.12 Keychain items and Secure Enclave keys in the test account

- Items the spike wrote under its keychain identifier, in the file-based keychains: list with `security find-generic-password -s "${SPIKE_KEYCHAIN_ID:?}"` (attributes only, no `-g`) and delete with `security delete-generic-password -s "${SPIKE_KEYCHAIN_ID:?}"`, repeated until the find command reports that the item could not be found (`man security`).
- Data protection keychain: `man security` does not say that the `security` tool reads the data protection keychain, so whether these commands see items there is UNVERIFIED. A `security` listing that prints nothing is therefore not proof that no spike key remains.
- Secure Enclave keys: delete them with the spike app's own delete operation (the `DeviceKeys` protocol includes "delete keys", ADR 0036), and verify with the spike app's own lookup returning no key. Also delete by explicit path every copied key blob the report lists (F1/SP-14, F1/SP-1 use copied blobs).
- What deleting the keychain item does and does not remove is UNVERIFIED: whether a copied key blob stays usable on this Mac after the item is deleted, and whether the Secure Enclave keeps any per-key state, are not stated by the records, and no primary Apple source checked on 2026-12-13 describes key deletion. F1/SP-14 records copied-blob behaviour; a cleanup check that tries a copied blob after deletion, or Apple's developer documentation on Secure Enclave keys, would verify it.
- The keychain files F1/SP-8 deletes or corrupts are the test account's own; restoring them is recorded in the report. The records do not say which files the row targets.

### 4.13 Test certificate authority and trust settings

- The local TLS test CA is never in system trust on a production Mac (plan 2.2 item 5). Verify after any spike that used it: `security find-certificate -a -c "${CA_NAME:?}" /Library/Keychains/System.keychain` finds nothing, and `security dump-trust-settings -d` and `security dump-trust-settings` show no entry for it (`man security`, `-d` shows admin trust settings).
- If it is found, stop first and record it (rule 8), because the plan forbids it there. Removal, once maintainers are told: `sudo security remove-trusted-cert -d "${CERT_FILE:?}"` for admin trust ("the process must be running as root, or admin authentication is required", `man security`), `security remove-trusted-cert "${CERT_FILE:?}"` for user trust, and `sudo security delete-certificate -Z "${SHA1:?}" /Library/Keychains/System.keychain` for the certificate.

### 4.14 Owner-account state in the test account

- MCP client registrations of the spike (F4/S1, F3/S11; SA 6.19 step 3): remove each with the client's own remove command and record it. The records do not give each client's configuration path.
- The unpacked spike extension (F4/S5, SA/S-11): remove it by hand in Chrome, as the product does (SA 6.19 step 3). A user-level native messaging manifest written by SA/S-11 item 7: remove it by its recorded path. The records do not give the user-level path.
- Backup files written to iCloud Drive, Dropbox or an external drive (F5/SP-4): delete the spike folders by their recorded paths; cloud copies sync off the Mac, so check the cloud service's own deleted-items view.

## 5. Settings that carry no spike name

These changes carry no spike identifier, so no prefix match finds them. Before the spike, record each value the spike may change; at cleanup, restore that value and record the value after.

| Setting | Spike rows | Read before and after | Restore |
|---|---|---|---|
| Remote Login (SSH) | F1/SP-16; F2/S-1 and F3/S9 if their `sshd` test server is the system service | `sudo systemsetup -getremotelogin` (`man systemsetup`) | `sudo systemsetup -setremotelogin off` only if it was off before; the manual page says it "Requires Full Disk Access privileges". Or System Settings, General, Sharing |
| Full Disk Access and System and App Protection Override for a terminal | F3/S3 | System Settings, Privacy and Security | Switch off by hand. `tccutil reset All "${BUNDLE_ID:?}"` resets one bundle identifier (`man tccutil` example `tccutil reset All com.apple.Terminal`), but it resets every decision for that app, so use it only for spike bundles |
| TCC answers for spike apps (iCloud Drive, Dropbox, files and folders, Accessibility) | SA/S-5, F5/SP-4, F1/SP-13 | System Settings, Privacy and Security | `tccutil reset All "${BUNDLE_ID:?}"` for each spike bundle identifier |
| Login Items and background items | F3/S1, F3/S12 | System Settings, General, Login Items and Extensions; `sudo sfltool dumpbtm` | Removing the plists (4.1) and switching back any toggled item by hand. `sfltool dumpbtm` appears only in the tool's usage text and not in `man sfltool`, so its output and whether it needs root are UNVERIFIED; whether entries clear when the plists are removed is UNVERIFIED |
| Touch ID enrolment and Touch ID for unlock | F1/SP-2, F1/SP-13 | `bioutil -r` and `bioutil -c` for the current user; `bioutil -r -s` for system-wide settings (`man bioutil`) | Re-enrol fingers and switch settings back by hand in System Settings, Touch ID and Password |
| Magic Keyboard with Touch ID pairing | F1/SP-13 | System Settings, Bluetooth | Pair again by hand |
| Chrome policy `NativeMessagingUserLevelHosts` | SA/S-11 item 10 | The records do not say how the policy is installed. `defaults read /Library/Preferences/com.google.Chrome` and `sudo profiles list` (as root it lists the device's configuration profiles, `man profiles`) are candidate places; that Chrome reads policy there is UNVERIFIED | Remove the policy the way the spike report says it was installed |
| Time Machine exclusions | F5/SP-9 | `tmutil isexcluded "${TARGET:?}"` (`man tmutil`) | A sticky exclusion goes with the item. A fixed-path exclusion "is not automatically cleaned up when items are moved or deleted" (`man tmutil`): remove it with `sudo tmutil removeexclusion -p "${TARGET:?}"`, which needs root and Full Disk Access |
| `launchctl disable` overrides | F3/S13 | Section 4.2 | Section 4.2 |
| Packet filter | SA/S-2 | Section 4.11 | Section 4.11 |

## 6. Clean-state checklist

Run in this order after the steps above, each in the account section 3.3 names. Every item must hold before the next spike starts.

1. `spikes/verify-clean.sh -p "${SPIKE_PREFIX:?}" -r "${SPIKE_ROOT:?}" -a ACCOUNT ...` (one `-a` per spike role account) prints no `FOUND` line and exits 3. It needs no root and changes nothing. It exits 1 when it finds spike state and 2 on a usage error, and it has no exit 0: it lists each check it cannot run as `NOT CHECKED`, and each account in UID 450 to 499 as `REVIEW`, and items 2 to 8 below cover those.
2. The root-only checks the script cannot run show nothing from the spike: `sudo find /Library /private/var /private/tmp /Users/Shared -uid "${ACCOUNT_UID:?}" -print` for each deleted account, and `sudo pfctl -s Anchors` and `sudo pfctl -s info` match their values before the spike.
3. `dscl . -list /Users UniqueID | awk '$2 >= 450 && $2 <= 499'` shows no spike account, and every other line is explained in the report.
4. The global LaunchAgent is gone from every GUI session that was logged in (4.1).
5. The spike app's own lookup finds no Secure Enclave key, and no copied key blob listed in the report exists (4.12).
6. No test CA is in system or admin trust (4.13).
7. Every setting of section 5 equals its value before the spike.
8. The test account's MCP registrations, extension and cloud folders from the spike are removed (4.14).

Record in the spike report, in the field "Cleanup done and verified": yes or no, the date, and the evidence: the exact commands run with their output (no secret values, rule 7), the exit status of `spikes/verify-clean.sh`, each section 5 value before and after, and any item that could not be removed with the reason. If the answer is no, the next spike does not start; the item is raised to maintainers (rule 8), and a restore from the Time Machine backup is considered only then.

## 7. What the records do not say

The records do not settle the points below. This file decides none of them; maintainers raise each through PRD section 21, the only register of open questions (AGENTS.md section 5).

1. **The spike identity values.** Only the prefix must be fixed before a spike runs ([README.md](README.md)); the role-account names, the install root, the socket paths, the keychain identifier and the package receipt identifier of the spike identity are not fixed either, and no record says that the role-account names or the install root contain the prefix. Until they are fixed, prefix matching alone cannot find the accounts or the root.
2. **Whether Secure Enclave keys, keychain items or copied key blobs survive deletion of the test account,** and what deleting a keychain item removes (4.12). Where the keys live without a Team ID access group is open until F1/SP-14 (ADR 0009 amendment, ADR 0043).
3. **Whether the role accounts, hidden from the login window, are visible to or usable by other users of the Mac,** including the owner's daily account, while a spike runs.
4. **Whether the global LaunchAgent starts the spike app in the owner's daily account** when that account logs in during a spike, since it loads in every GUI session (SA 3.4), and whether that is acceptable for spikes.
5. **Where the DP-9 packet-filter rule is installed** (anchor name, file, enable token), if SA/S-2 needs it (4.11).
6. **How the Chrome policy of SA/S-11 item 10 is installed and removed,** and the path of the user-level manifest (section 5, 4.14).
7. **Where F2/S-2 writes memory dumps,** which may hold canary values, and how they are destroyed.
8. **Which Time Machine exclusion kind F5/SP-9 sets** (sticky or fixed-path), since a fixed-path exclusion outlives the item (section 5).
9. **How an Open Anyway approval is stored and removed** (4.9).
10. **Whether the test account is an administrator,** and so whether root steps run from the test account or from another account; RISK_REGISTER R-73 (open) covers the password typed in Terminal where agents run.
11. **Where the spike install root lives.** SA 11 places the product root under `/Library/Application Support/`; no record places the spike root (plan 2.1 "Identity" names only "a spike install root").
12. **Which install rows may run on the Mac at all.** RISK_REGISTER R-54 says "T2 and install tests run in the virtual machine, not on the Mac", while Wave 1 rows such as F3/S1, F3/S5 and F1/SP-16 install the spike package, and [README.md](README.md) runs every row in the test account until maintainers rule on the virtual machine.
13. **Test software installed system-wide** for spikes (Chrome, Bitwarden Desktop, the `sshd` test server, the agent programs; plan 2.2 item 5): whether it stays installed between spikes or is removed, and by whom.
14. **Whether this procedure becomes a T2 case** or is replaced by the spike build script of plan 2.2 item 6 once it exists.

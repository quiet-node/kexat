# ADR 0059: Agent-first 0.1 scope: an agents' own password manager with no Mac app, one guard level and automatic unlock

## Status

Accepted 2026-12-21, by the owner's decision in chat on that date, on every item of this ADR and every row OQ-115 to OQ-132. Splits the first release into a 0.1 release, with no Mac app, no Touch ID and no Secure Enclave, and a 0.2 release that brings them back. The decision rows it changes were raised to maintainers as PRD section 21 rows OQ-115 to OQ-132, which are closed in PRD section 21 ("Closed on 2026-12-21") with PD-108 to PD-111. The dated amendments of 2026-12-21 in the accepted ADRs, the SA, SEC, TM, risk register and plan updates, and the PRD notes that call this ADR proposed or pending now read as accepted. Code that depends on 0.1 is built under the milestones of IMPLEMENTATION_PLAN, after the gates of item 18, and the ADR 0045 amendment for TOTP lands first, as its own pull request (item 11). Amended 2026-12-22 (see the amendments of that date; each Proposed, pending the PRD question it names: OQ-143 to OQ-150, OQ-152, OQ-153, OQ-157 to OQ-168, OQ-170 and OQ-172 to OQ-174): how 0.1 backs up, imports, restores, logs, serves agents and is tested. Amended 2026-12-22 (see Amendment, the install identity files in 0.1; Proposed with the ADR 0036 amendment of 2026-12-22 and accepted only with it): FZ-11 also covers `.identity` in 0.1, and `kexat` checks `.accounts` and its folders as that amendment sets. Amended 2026-12-23 (see the amendment "the injected header rule is checked at save and at send"; Proposed, for maintainers with PRD OQ-143): the injected header rule is checked at save and at send. Amended 2026-12-23 (see the amendment "two stricter checks in SA/S-21 and SA/S-30"; Proposed, pending PRD OQ-146): SA/S-21 also searches the `kexat` process, and SA/S-30 also tests header names in mixed and lower case. Amended 2026-12-23 (see the amendment "the Swift app build of F2/S-5 waits for 0.2"; Accepted 2026-12-23 by the owner's decision in chat on that date): the Swift app build of the F2/S-5 production part waits for 0.2, and the Rust part of that production part still gates 0.1 in full. Amended 2026-12-23 (see the amendment "the import set hash"; Proposed, pending PRD OQ-142 (a)): the hash that binds a 0.1 import to the set shown is SHA-256 under the label `import-set/v1` over a fixed layout of the rows sent. Amended 2026-12-23 (see the amendment "how clients check the core in 0.1, accepted"; accepted 2026-12-23 by the CTO session's ruling under PRD PD-112, PRD PD-126): the amendment of 2026-12-22 on how clients check the core in 0.1 (PRD OQ-155) is accepted with its text unchanged. Amended 2026-12-24 (see the amendment "what 0.1 may leave untested, and where its long and timed tests run"; accepted by the maintainers, PRD PD-130 to PD-132 and PD-134): a 0.1 candidate may ship with a published list of hardware checks that could not be done; the 24-hour fuzz gate and T2 on macOS 27 run on GitHub-hosted runners; building may start while a timing part of a row that PRD PD-134 (b) lists is open, and nothing ships until it is measured on the owner's Mac. Amended 2026-12-24 (see the amendment "what old keys can still do after a restore"; accepted by the maintainers on 2026-12-25): the ruling on restore of 2026-12-21 (PRD PD-110) keeps its decision, and its stated effect on a forged backup holds only for a restore done with the new recovery key. Amended 2026-12-24 (see the amendment "the 0.1 versions of the spike gates are accepted, and two bounds count in a guest"; accepted by the maintainers, PRD PD-144): the amendment of 2026-12-22 on the 0.1 versions of the gates and the amendment of 2026-12-23 on two stricter checks are accepted with their text unchanged; a guest result counts for the bounds of `F2/S-6` (55 seconds plus 1 second) and `SA/S-23` (one minute). Where an earlier entry calls either amendment Proposed or pending PRD OQ-146, read: accepted. Amended 2026-12-25 (see the amendment "four rows beside the 0.1 spike rows"; accepted by the CTO session): names how F5/SP-11, TM/SP-23, F5/SP-6 and TM/SP-29 stand for 0.1 under the text accepted by PRD PD-144; changes no decision. Amended 2026-12-24 (see the amendment "what an open spike row blocks, a version check for `edit_item`, and the gate for the Time Machine exclusion"; accepted 2026-12-24 by the CTO session, PRD PD-147 to PD-149): an open gate row blocks the work it gates, the release and every claim that depends on it; `edit_item` is refused with `version_conflict` on a wrong expected version; SA/S-31 gates 0.1 with no fallback. The rest of the three amendments of 2026-12-22 stays Proposed, pending PRD OQ-145 and OQ-161, and so do the cells of SA/S-31 on the core-owned backup directory, pending PRD OQ-165. Amended 2026-12-25 (see the amendment "the full list of path refusals"; Proposed with ADR 0057 and accepted only with its amendment of the same date): the path grammar of item 27 takes the longer list of that amendment; it is hygiene, not a path limit. Amended 2026-12-27 (see the amendment "a new recovery key while the Mac still works"; by the owner's decision in chat on 2026-12-27, PRD PD-162; its form Proposed, pending PRD OQ-195): 0.1 has a root step with which the owner makes a new recovery key while the vault works; it rotates every key, deletes no earlier backup, and reports success only after the new key has opened a new backup. Amended 2026-12-27 (see the amendment "a restore whose commit cannot be made durable"; Proposed, pending PRD OQ-173): after the rename of `CURRENT` in a restore, the core serves nothing and deletes nothing, except what a restore that ends before its own rename did not finish (its build, its first backup and its last snapshots), until the directory fsync of `data/` and the flush of `CURRENT` have succeeded. Amended 2026-12-28 (see the amendment "website names are never converted"; PRD PD-164; the CTO session accepted its technical form that day, and the limits on what can be saved are the owner's): Kexat translates no host name; one written with letters outside ASCII gets a fixed refusal, while `xn--` labels count as ordinary labels; the characters and spellings of a stored host are defined, bracketed IPv6 among them; what item 26 planned as a Unicode rendering and a mixed-script check is not built in 0.1. Amended 2026-12-28 (see Amendment, the import set hash joins the reduced list for RG-05; Proposed). Amended 2026-12-28 (see the amendment "a failed SQLCipher runtime guard while a new recovery key is made or a restore runs"; Proposed with the form of the amendment of 2026-12-27): one more row for its table of outcomes and one rule for a restore. Amended 2026-12-28 (see the amendment "the host bytes of an import row, and how a long host is shown"; Proposed, points 1 and 2 decided with PRD OQ-142 (a)): field 4 of the set hash holds the stored form, letter case of a host does not count in a fingerprint, a stored or accepted host is shown whole, and the courier uses an IPv6 address without its brackets for the TLS name and the dial. Amended 2026-12-27 (see the amendment "an import replaces only what the owner ticks"; its point 1, that a stored authenticator seed stays when the file has none, and that only the row of a record that changed meanwhile is left out, are the owner's decisions, PRD PD-163 and PD-168, and the rest is Proposed): a row whose value differs from the saved one has no tick at first, and parts missing from the file stay as they are. Amended 2026-12-28 (see Amendment, the core restarts at the end of the two root steps that replace every key; Proposed with ADR 0061 and accepted only with it): the core process ends after `restore` and `new-recovery-key`; 0.1 only.

## Date

2026-12-21

## Context and problem

The first release as designed (PRD section 18, IMPLEMENTATION_PLAN section 1.1) is a vault the owner guards with Touch ID: three guard levels (Free, Ask, Never, PD-09), a Swift app that holds the Secure Enclave keys and shows the approval popups (ADR 0044, ADR 0009, ADR 0011), a lock at every start that only Touch ID opens (PD-04, PD-52), owner-only powers behind Touch ID (PD-06, ADR 0037), owner review of agent changes (PD-86), the Seal (PD-64, ADR 0048), and the website login, signup and passkey work through a Chrome extension (ADR 0052). Its design-changing gate spikes include F1/SP-1, F1/SP-14 and F1/SP-16 and the Touch ID rows that run only on the project's one Mac in the separate test account (PD-98), several of them blocked on PRD OQ-106; F1/SP-14 also carries the question of key confinement without a paid Apple account (ADR 0043).

The product the owner wants first is narrower: the agents' own password manager. Agents create, use and change the accounts and keys they need for their own work; the owner keeps their existing password manager for daily use (PD-49). For that product the Touch ID guard is the part that costs the most to prove and gives the agent the least, and it is the part that keeps the first build behind the host-only spikes.

The problem: define a 0.1 release that ships the agent vault without the Mac app, Touch ID and the Secure Enclave, keeps every guard that does not depend on them, states plainly what it gives up, and moves the rest to a 0.2 release without deleting it from the design.

## Requirements and constraints

- PD-49 stands: Kexat is the agent vault only.
- Section 3 rule 3 of AGENTS.md stands for everything 0.1 keeps, except the guards this ADR loosens in 0.1, each raised for the maintainers' ruling: the lock on restart, logout, crash and update, replaced by automatic unlock (item 2, OQ-116); the Seal, the containment control, which 0.1 does not ship (item 2, OQ-116); Touch ID binding, since 0.1 has no Touch ID and one guard level, Free (item 3, OQ-117); owner-only powers and the rule that agents cannot delete, since agents change and delete any record at once (items 4 and 19, OQ-118); the write limit of PD-38, raised well above 200 writes in any 24 hours (item 6, OQ-120); hand-over, since the mark "visible to agent" that lets an agent read a value is set without Touch ID (item 10, OQ-122); the header checks, since the dropped-header list and the header allowlist are checked by the courier writer alone, not also by the core (item 27, OQ-124); and peer admission, by uid only in place of audit token and code identity, with the peer floor checked against the build the peer declares (item 12, OQ-132). The source of the courier's destination also changes (next constraint, OQ-121). No other guard is weakened inside 0.1; a guard that 0.1 does not ship is moved to 0.2 by this ADR and the PRD rows, not stubbed, flagged off or bypassed in code. No "test mode", "trust anything" or "skip Touch ID" path exists in any binary (ADR 0036): a 0.1 binary has no Touch ID path at all, and a 0.2 binary has no path that skips it.
- The courier rules of section 3 rule 3 stay (ADR 0050, PD-59, PD-71), except the source of a record's destination, which item 9 sets: in 0.1 it is the host fixed when the record is saved, which extends the host frozen at creation of PD-88 to every record (OQ-121). Every other courier rule is unchanged: destination only from the record, never from the request, the update check only at its one compiled-in address (PD-71), the secret only in its one recorded header, no redirects, the reply scrubbed, one fresh process per job, no reach into the vault.
- No custom cryptography; storage and backup formats unchanged (ADR 0010, ADR 0015, ADR 0045).
- Hostile input: the export file and every agent request are hostile (AGENTS.md section 7.3). Hand-written parsers of agent- or upstream-supplied structured data never run in the core.
- SEC 11 is the only claims list. 0.1 may only narrow claims and add stated limits; no new claim.
- Spike pass criteria are not widened or softened (AGENTS.md section 6).
- Zero budget and one Mac (PD-46, ADR 0042).

## Options considered

1. **Keep the first release as designed.** Ship nothing until the Touch ID gates, the app and the browser work pass.
2. **0.1 with no app and one level, Free, with automatic unlock (this decision).** Agents own their records; history is kept; the destination is fixed at save; blind courier use is kept; the parser helper is cut; import is a terminal checklist; the Touch ID design moves to 0.2.
3. **0.1 with no app but keep Ask, approved in the terminal.** Rejected: a terminal prompt is answered by whatever drives the terminal, so an agent could approve its own Ask request; that is the exact claim SEC 11.1 makes for Ask and it would not hold.
4. **0.1 with a localhost web app for owner actions.** Rejected: a browser page on localhost is reachable by DNS rebinding and cross-site requests from any page the owner or an agent opens, and it adds an HTTP server to a process that holds the vault key.
5. **Keep lock on restart in 0.1, unlocked by a passphrase typed in the terminal.** Rejected for 0.1: the agent vault must serve agents after an unattended restart, and a terminal passphrase prompt is visible to an agent that drives the terminal.

## Trade-off analysis

| Concern | Option 1 | Option 2 | Option 3 | Option 4 |
|---|---|---|---|---|
| Time to a usable release | Longest: host-only Touch ID gates and the app first | Shortest: its gates run in a guest | Short | Medium |
| What an agent can get | Only what the owner allows per secret | Every Free secret, and every visible website password | Ask is self-approvable | Same as 2 plus a new web surface |
| Honest claims | Full SEC 11.1 | Narrower SEC 11.1 with stated limits | A false Ask claim | Narrower claims plus web risks |
| Design kept for later | n/a | Kept, moved to 0.2 | Partly | Partly |

Option 2 gives up per-secret owner approval, Touch ID owner actions and the lock on restart, which are the guards that need the app. It keeps the guards that protect the owner's other data from agents: the separate vault role account (TM/SP-01), blind courier use of API keys at a host fixed at save, the write limit, full history and the log.

## Security and operational implications

Stated limits of 0.1 (SEC 11 carries them in a new section 11.3 added with this ADR's dependents, and they are never softened):

- One tricked agent can read every secret marked visible to agent, every website password among them, and the current code of every saved TOTP seed, and can use every blind API key at its recorded host. In 0.1 every secret is Free and the agent space is shared.
- A program of the owner account that is not an agent can do the same, because without Touch ID the core cannot tell the owner, an agent and any other owner-account program apart.
- After a restart the vault opens with no owner step. A copy of the vault's files together with the key held by the vault role account opens the vault on any Mac; root defeats it; the claim that a copy of the files is useless without this Mac's Secure Enclave is not made for 0.1.
- No Seal and no lock in 0.1, and no containment control is claimed: stopping the vault service as administrator, or uninstalling, is an available action, not a claimed control (SEC 11.3).
- Agents can change and delete any record. Deleted records and every earlier version are kept and restorable, and no command erases history; the vault grows until the write limit and the storage limits refuse further agent writes.
- CAPTCHA and email or SMS signup verification are not solved; TOTP codes are, and only for seeds saved in Kexat.
- A lost paper recovery key makes every backup unopenable. There is no recovery key re-issue in 0.1 (item 19).
- A shell already altered by an agent (for example a `script -k` logger in `~/.zshrc`) can capture the recovery key at setup (item 20).
- Off-Mac backup copies can be deleted by any program running as the owner; only an unplugged drive survives that (PD-18's limit; item 21).
- Anyone who obtains the administrator password, or gets the owner to install a package they altered, reads every secret at once; there is no Touch ID barrier in 0.1. A package swapped before the first install is not detected (item 23).
- An agent can replace a secret's value with its own. The host stays fixed; the account behind the key does not (T-055; item 24).
- An export file the owner saves can be read by any program running as the owner until it is deleted (item 26).
- A value the owner enters passes through the owner's account first; blind starts once it is in Kexat. A key that can create keys gives the agent a working key (item 28).
- On restore, the age header parse and decryption, and the ustar framing read before the file's `.hmac` member verifies, run in the core on unauthenticated bytes; open OQ-53 recommends decrypting outside the process that holds the vault master key (item 12).
- sudo caches the administrator credential per terminal, so a program in the same terminal can pass a root step within the cache timeout without the password (item 19).
- Over Remote Login, the off-by-default rule of PD-35 (d) rests on the audit session id read from the peer's audit token, which is unproven until F1/SP-16 in 0.2; it is a default, not a claim (item 10).
- Until the crash-reporting opt-out of the core and the courier is recorded (M3 in Consequences), a crash report of either can be read by programs of the owner account.

Operational: the install, the setup and every update run in the owner's terminal, with the administrator password typed by the owner in person (AGENTS.md section 4: no agent enters an administrator password; item 23). The recovery key is shown once, at setup, in that terminal (item 20); an agent that reads that terminal while it is shown sees it, which is why the owner, not an agent, runs the setup.

## Evidence

- VERIFIED (repository, 2026-12-21): PD-04, PD-06, PD-08, PD-09, PD-10, PD-14, PD-16, PD-18, PD-20, PD-21, PD-22, PD-33, PD-38, PD-49, PD-52, PD-64, PD-67, PD-68, PD-70, PD-86, PD-87 to PD-89 and PD-91 exist in PRD section 3 with the meanings this ADR changes; the M1 entry criteria in IMPLEMENTATION_PLAN section 7.1 require F1/SP-14, F1/SP-16 and SA/S-10; SA/S-10 is marked blocked in IMPLEMENTATION_PLAN section 2.3 Group C; no spike has run: `experiments/` holds no spike folder, only `README.md`, `TEMPLATE.md`, `CLEANUP.md` and `verify-clean.sh` (`git ls-tree -r --name-only HEAD experiments`).
- VERIFIED (repository, 2026-12-21): SEC 11.1 rows for Ask approval, the restart lock, Secure Enclave binding, Never, "Agents cannot delete secrets", website login and passkeys each depend on the app, Touch ID or the extension, so 0.1 cannot carry them.
- UNVERIFIED: that a key file readable only by the vault role account is out of reach of owner-account programs that hold Full Disk Access; TM/SP-01 and F3/S3 decide it, as they already do for the vault files (SEC 11.1, the "program running as you" row).
- VERIFIED (the project's Mac, macOS 27.0.1, 2026-12-21): `/var/log/install.log`, where installer output goes, is mode `-rw-r--r--`, owner `root`, group `admin`, so a package script that printed a secret would leave it readable by every account (item 20).
- VERIFIED (the project's Mac, macOS 27.0.1, 2026-12-21): `/Library/Logs/DiagnosticReports` is mode `drwxrwx---`, owner `root`, group `_analyticsusers`, and the owner account is a member of `_analyticsusers`, so crash reports there are readable by programs of the owner account (M3).
- UNVERIFIED: the mechanism by which the core and the courier opt out of crash reporting (M3), and how a binary outside an app bundle posts a macOS notification (item 21); TM/SP-01 or SA/S-12 records the first and SA/S-14 the second.
- UNVERIFIED: whether macOS turns off automatic login while FileVault is on; item 20 does not rely on it.
- VERIFIED (local `man sudo`, the project's Mac, macOS 27.0.1, 2026-12-21): by default the sudoers policy caches credentials on a per-terminal basis for 5 minutes, and `sudo -k` invalidates the cached credentials for the current session (item 19).
- UNVERIFIED: the Credential Exchange Protocol (CXP) import named for 0.2 is reported, as of 2026-12-21, to be offered by a macOS 26 API and shipped by Bitwarden; it is not checked against a primary source and needs a paid Apple account to test, so it is a 0.2 item only.
- UNVERIFIED: the export formats of Bitwarden (JSON) and 1Password (CSV) as of 2026-12-21; the new import spike SA/S-13 (item 18) fixes them against real exports before the parser is written. The `bw export --format json --raw` flags of item 26 are UNVERIFIED for the same reason.

## Decision

Adopt option 2 as the 0.1 release. Each item below is adopted; the PRD section 21 row that raised it is named, and the rulings of 2026-12-21 that settle what the items left open follow item 28.

1. **Scope and product (OQ-115).** 0.1 is the agents' own password manager. Storage, the key hierarchy below the vault key, the log and the backup format are unchanged.
2. **Automatic unlock (OQ-116).** The core opens the vault on its own once macOS has unlocked the disk at boot, and after every restart, crash and update. The key that opens the vault is held in a key file of mode 0600, owned by the vault role account (`_kexat`). The key file replaces `slot_d.bin` inside the generation directory `g<n>/`, and is written and flushed with the rest of the generation before the `CURRENT` rename, so the one commit point of SA 5.3.1 stays one. The Time Machine exclusion of `data/`, set by the root install step, covers it. The install checks `fdesetup status` and refuses when FileVault is off (fail closed). The key file is not in the owner's login keychain (a daemon has no data protection keychain, AGENTS.md section 3 rule 9) and needs no crate beyond the standard library. No further wrap is added around it, since a wrap whose key sits beside it would be a construction with no gain (AGENTS.md section 3 rule 1). This replaces the lock at every start (PD-04, PD-52) for 0.1. There is no logout lock in 0.1: the vault is a system daemon that runs independently of the owner's login, so ADR 0012 does not apply until 0.2. The Seal (PD-64, ADR 0048) is not in 0.1, because only Touch ID unseals; it returns in 0.2. Stated limit: root, and a local APFS snapshot (SEC 11.2), obtain the key file and the database together. The key hierarchy is otherwise unchanged; the Secure Enclave wraps of ADR 0008 and ADR 0009 return in 0.2.
3. **One guard level, Free (OQ-117).** Ask and Never move to 0.2. Every record is Free. PD-09, PD-10 (Never indistinguishability), PD-52 (the approval popup), PD-68 and PD-72 (the starting-level setting) and PD-87 to PD-89 do not apply in 0.1, because there is no other level to start at.
4. **Agents own records (OQ-118).** Create, change and delete by an agent take effect at once. There is no owner review step (PD-86) and no owner-only power (PD-06, PD-08, PD-33): without Touch ID the core cannot tell the owner from an agent, so 0.1 does not pretend to.
5. **History kept (OQ-119).** Every earlier version and every deleted record is kept and can be restored. No command clears or erases history in 0.1 (PD-21's clear with Touch ID moves to 0.2).
6. **Write limit kept, raised (OQ-120).** The write limits of PD-38 stay as a runaway guard; the 200 writes in any 24 hours limit is raised well above 200, the number set during the build from measured agent use, and recorded by an amendment of this ADR. The per-value limit stays; the kept-storage limit (L-3) is replaced in 0.1 by the storage budget of item 22, and the write-limit behaviour is item 25.
7. **One shared agent space (OQ-118).** Every agent sees and uses every record. The creator recorded on a record is a label, not a lock.
8. **Blind courier use kept.** API keys are used through the courier under the courier rules of AGENTS.md section 3 rule 3, unchanged except the source of the destination, which item 9 sets.
9. **Destination fixed at save (OQ-121).** A record's host is fixed when the record is saved and never changes: there is no change command and no "copy to a new host" command in 0.1. Changing a destination returns in 0.2 as an owner action with Touch ID.
10. **Generated passwords; blind and visible (OQ-122).** Kexat generates passwords (PD-67). A website password is returned to the agent and is visible to it. An API key stays blind: it is always saved with the mark "blind". Each secret carries a mark, "blind" or "visible to agent", fixed at save and never changed; a blind secret is never returned to an agent. **Hand-over.** The mark "visible to agent" also covers tools that need the value in an environment variable: environment-variable hand-over (`kexat run`) and `reveal` exist in 0.1 for records marked visible to agent only, and are refused for blind records with no switch (item 28). **Remote Login (PD-35 (d)).** The PD-35 (d) rule is kept as written where it does not depend on Touch ID: over Remote Login, Free hand-over is off by default, so `kexat run`, `reveal` and the return of a visible website password are refused to a request whose audit session is not the console session, while blind courier uses still work and are logged with the audit session id (ADR 0030). The setting that turns hand-over on for such sessions is the owner action `enable_nonconsole_free`, which needs Touch ID and is absent from 0.1 (item 19), so in 0.1 it stays off. Recommended: a TOTP code (item 11) follows the same rule as a visible value. The audit session id is read from the peer's audit token, which stays unproven until F1/SP-16 in 0.2 (ADR 0030, amendment of 2026-12-11), so the rule is a default, not a claim. OQ-122 raises both the hand-over and the PD-35 (d) outcome.
11. **TOTP (OQ-123).** TOTP is in 0.1. The seed stays in Kexat and an agent receives only the current code. An agent sees the seed once, at 2FA setup, when it saves it. Email and SMS codes are not covered. This changes PD-70 and the closed item "authenticator code fill" of AGENTS.md section 3 rule 10. It depends on a separate amendment of ADR 0045, written and reviewed under the ADR 0042 gate in its own pull request before any TOTP code: it confirms `hmac` as its own allowlist entry, adds `sha1`, names HOTP and TOTP (RFC 4226, RFC 6238) as constructions, and checks them against the RFC 6238 Appendix B vectors and an independent implementation. This ADR does not admit any crate. The time step reads wall-clock time through the one clock interface (AGENTS.md section 7.1, SA 12).
12. **Two role accounts; parser helper cut (OQ-124, OQ-131, OQ-132).** 0.1 has two role accounts: the vault (`_kexat`) and the courier (`_kexat-courier`). The parser helper (`kexat-parse`, ADR 0004) is not in 0.1; on acceptance this ADR supersedes ADR 0004 for 0.1, and ADR 0004 returns with the helper in 0.2. Each helper job gets a home:
    - Agent-shaped data (the `fields` job for URLs and headers, the `names` job, the signup password rules, and the new TOTP seed intake of an `otpauth` URI and base32) is parsed in the `kexat` process under the owner's user, which holds no vault key, as MCP JSON already is (SA 3).
    - The core reads only flat, length-prefixed, fixed-field frames, through one decoder with a size cap, a depth cap and a typed error (AGENTS.md section 7.1). This places the socket frame decoder in the core and closes IND-06 for 0.1.
    - The `import` job moves to `kexat` (item 15).
    - The `restore` job is parsed in the core under one rule. Age encryption to a public recipient does not authenticate the sender, and in 0.1 backups sit in a folder the owner account can write, so a backup file is hostile bytes until its `.hmac` member verifies. The authentication is the `.hmac` member of each file (`manifest.hmac`, `segment.hmac`, `delta.hmac`), HMAC-SHA256 under K_auth (ADR 0015, SA 5.4), a member found only after the ustar framing is read. The 0.1 core therefore holds a capped, fuzzed ustar framing reader that reads only the framing up to the HMAC check, then verifies that file's `.hmac` member under K_auth before any other parse of the file. After the HMAC verifies, the hand-written decoder in the core that parses `manifest.json`, `segment.json` and `delta.json` joins the F2/S-1 24-hour fuzz gate. Unauthenticated residual: the age header parse and decryption (ADR 0015, amendment of 2026-12-09) and the framing read before that check run in the core on unauthenticated bytes; the header parse and the framing read are capped and join the F2/S-1 fuzz gate. Open OQ-53 recommends decrypting outside the process that holds the vault master key; 0.1 decrypts in the core, and OQ-131 raises it. The `manifest` job, an update manifest, is parsed in the core only after its Ed25519 signature verifies. This narrows the DP-1 rule of the ADR 0004 amendment and is raised on its own as OQ-131.
    - The update check stays as PD-69 and PD-71 set it, a courier job with no secret.
    - The courier handles web data.
   **Peer admission (OQ-132).** In 0.1 the core admits a peer on its sockets by the peer's uid (`getpeereid`). The peer floor and the protocol version are then checked against the build and protocol version the peer declares: they refuse an honest older client with `client_outdated`, and they are not an admission control, since a client that declares a false build or version, older or newer, is not stopped by them. Admission by audit token and code identity (SA-D5), with the floor read from the peer's signed code, is not removed: it applies again from 0.2, gated by F1/SP-16. The courier channel keeps its peer checks on both sides by uid. Stated limit: this equals the 0.1 limit that any program of the owner account counts as an agent.
   The administrator password is typed by the owner in person at install and at every update (item 23), and for every other root step (item 19).
13. **No Mac app and no web app (OQ-125).** 0.1 has no Swift app (ADR 0044's app side) and no localhost web app. The owner uses the `kexat` command in a terminal. `kexat` therefore holds secret values in 0.1 (import plaintext, a revealed visible password, a TOTP code), only in the secret buffer type (AGENTS.md section 7.2) and only for the one call; this amends ADR 0018's "the shim holds no secrets" for 0.1. The terminal checklist needs raw mode: the termios calls through `libc` sit in the one reviewed `unsafe` crate behind a safe wrapper that restores the terminal on every exit path, as ADR 0044 allows for an OS call without a safe binding and as ADR 0057 recorded for `_exit`; it is not a second `unsafe` site. Output goes through `std::io::Write`, never the print macros (AGENTS.md section 3 rule 4). **JSON.** No JSON crate is admitted. `kexat` has one hand-written JSON decoder with caps on size, depth, element count and string length that rejects duplicate keys, trailing bytes and invalid UTF-8; MCP and the import share it, it joins the F2/S-1 fuzz gate, and it follows the precedent of ADR 0056 (CBOR without a library). Only the unencrypted Bitwarden JSON export is read; the password-protected export needs a key derivation outside the ADR 0045 set and stays with the helper in 0.2 (F5/SP-8).
14. **Terminal import (OQ-126).** Import is a checklist in `kexat`. Formats: Bitwarden JSON, 1Password CSV, and a generic CSV with automatic column matching; no `.1pux`. Accounts the checklist judges risky start unchecked: email, banks, Apple ID, crypto and government accounts; the owner may check any of them on purpose. The screen shows how many passwords agents will be able to read. Nothing is written until the owner chooses Import; the import is all or nothing and idempotent; Kexat then offers to delete the export file. This changes PD-16, which accepts only Bitwarden's password-protected export and refuses plain JSON and CSV; OQ-126 raises it.
15. **Where the import parser runs (OQ-127).** The export file is hostile input. Its parser runs in the `kexat` process that the owner starts in the terminal, under the owner's user, never in the core and never in the courier. It is a total function with caps on file size, record count, field length and nesting depth, it rejects rather than repairs (AGENTS.md section 7.3), and it joins the F2/S-1 fuzz gate. It hands the core only the records the owner checked, each sent as an ordinary create request through the core's one strict capped decoder, so the core parses nothing of the export format. Reason: the file is already readable by every program of the owner account, so a parser exploited by a hostile export gains only what an owner-account program already has (the second stated limit above); running it in the core would put a hand-written parser in the process that holds the vault key, and running it in the courier would give the courier a job that reaches into the vault, against ADR 0050. Stated limit: the plaintext of the export passes through an owner-account process, as it already sits in an owner-account file.
16. **Backups and recovery key (OQ-128).** Backups stay as PD-18 and ADR 0015 set them in format; their copier, retention set and cadence in 0.1 are set by item 21. The recovery key, in the PD-20 format, is shown once, at setup, by the root `kexat setup` step of item 20 and is never stored; it is written to the controlling terminal (`/dev/tty`), not to standard output, on the terminal's alternate screen, and the screen is cleared once the owner types it back to prove it. No claim is made about terminal scrollback. **Who holds the recovery key.** At setup and at restore, the typed recovery key is received only by the `kexat` process the owner starts as `/usr/bin/sudo "/Library/Application Support/Kexat/bin/kexat"` (setup, or restore from the root install tool, item 19), a peer with euid 0. It reaches the core only over the owner socket (`run/owner.sock`), which the core serves for these steps only to a peer with euid 0 (item 20). That `kexat` process holds the recovery key in the secret buffer type only until it has sent it, and derives nothing from it. The core holds the recovery key, and the backup identity and the K_auth it derives from it, only for that one operation, each in the secret buffer type, wiped on drop (AGENTS.md section 7.2); the vault's own K_auth stays where SA 5.2 keeps it. This changes PD-20 and the wording of AGENTS.md section 3 rule 4 for 0.1. With no app, the step that ADR 0015 gives the app, copying the finished ciphertext to copy 1 and copy 2, is done by the copier of item 21: the `kexat` binary run as a LaunchAgent in the owner's session from a root-owned plist in `/Library/LaunchAgents`; it handles ciphertext only. The owner, not an agent, runs the setup. PD-14's five hand steps become: install with the administrator password, write down the recovery key and type it back, pick the backup folder in the root install step, and run the import.
17. **0.2 and later.** 0.2 brings the Mac app, Touch ID and the Secure Enclave, Ask and Never, owner-only records, destination change with Touch ID, the Seal (PD-64, ADR 0048), the lock on restart, and CXP import. Later: the Chrome extension and bridge, passkeys (PD-89 to PD-91), SSH signing (ADR 0022). Their design stays in the records as written, marked 0.2 or later.
18. **Spike gating (OQ-129, OQ-130).** No pass criterion changes. New rows get new IDs (AGENTS.md section 6).
    - Design-changing gates for 0.1, all in a disposable guest: TM/SP-01 (alias F3/S3; same-user reach of the vault files, now also the vault key file), a new row SA/S-12 (0.1 courier isolation and launch: the pass criteria of SA/S-10 less only its cells that need Touch ID, an approval or a grant), and F2/S-6 (the courier's HTTP client; SA/S-3 if F2/S-6 fails or under ADR 0057). SA/S-10 is not split or softened: it stays as written and gates 0.2, because its cells that name Touch ID or an approval wait on PRD OQ-106.
    - Added 0.1 gates, all in the guest, with their rows unchanged: F5/SP-3 (the limit numbers of item 22), SA/S-7 (staged-operation faults, items 22 and 26) and a new row SA/S-14 (the 0.1 CLI backup copier of item 21: SA/S-5 re-scoped to the LaunchAgent copier, recording the TCC prompts and the notification mechanism). SA/S-5 stays as written and gates 0.2. A new row SA/S-15 (0.1 update, floors and manifest: the cells of F3/S7 that need neither the app, an Ask grant nor Touch ID, with the `kexat` CLI and MCP client as the peer and the automatic unlock of item 2 in place of the Touch ID unlock, same wording and bar) gates the update path of item 23, the peer floor and `client_outdated`, and the core's signed-manifest parse of item 12.
    - Gates only for 0.2: F1/SP-1, F1/SP-14, F1/SP-16, F3/S4 (its method is the F1/SP-16 admission rule, which 0.1 does not use) and every row marked host (the Touch ID and Secure Enclave rows); SA/S-1 (logout lock).
    - Not gating 0.1 because their work is cut or later: SA/S-2, TM/SP-28 and F2/S-3 (parser helper; F2/S-3 tests the helper's launch shape and sandbox, while the courier's sandbox is covered by the isolation criteria and the recorded sandbox allowances of SA/S-10, which SA/S-12 copies); SA/S-11 and the browser rows (later); F4/S4 (SSH, later).
    - Every other Wave 2 and Wave 3 gate that guards work 0.1 still builds (for example F3/S1 installer, F5/SP-1 to F5/SP-4, F5/SP-6, F5/SP-10, the F5/SP-11 design pass, F2/S-1, F2/S-4, F2/S-5, F4/S1, F4/S2, F4/S3, the QA/S rows) stays a gate before that work, unchanged. F3/S7 (update, floors and `client_outdated`) stays as written and gates 0.2: its method and pass criteria need the app, a shim that holds an Ask grant and a locked core opened by Touch ID, none of which 0.1 has, and the row is marked blocked on PRD OQ-106; it is not split or softened. The 0.1 update, floor and manifest work is gated by SA/S-15 instead. F5/SP-8 (password-protected Bitwarden export decrypted in the helper) stays as written and gates 0.2; a new row SA/S-13 (0.1 terminal import parse) gates the import of items 14 and 15. F4/S7 (the Never claim) moves with Never to 0.2.
    - The M1 entry criteria for 0.1 drop F1/SP-14, F1/SP-16 and SA/S-10 and take SA/S-12 instead; the 0.2 milestones carry them. The F3/S4 matrix that M2 runs as a T2 regression applies from 0.2, with F1/SP-16.
    - Guest macOS versions: some rows name a guest macOS version newer than the project's Mac can run today (for example F3/S3 names 27.3, and SA/S-10 names 15, 26 and 27). The criteria are not changed; OQ-130 raises how such a row is run.
19. **Owner actions in 0.1 (OQ-118, OQ-125).** Without Touch ID the one owner discriminator in 0.1 is the **root install step**: a step the owner runs as `/usr/bin/sudo "/Library/Application Support/Kexat/bin/kexat" ...`, typing the administrator password. Only it runs setup, restore, update, `verify_backup`, uninstall and remove-everything, sets the backup place and sets the write-limit values; the values it sets are stored root-owned. sudo caches the administrator credential per terminal (Evidence), so every documented root step tells the owner to run `/usr/bin/sudo -k` right after it; the sudoers policy is not changed. Stated limit: a program in the same terminal can pass a root step within the cache timeout without the password. An agent command runs under the Free level and needs no owner step. A kind marked absent has no command, no socket message and no code path in the 0.1 binary, so what it would approve does not happen in 0.1; it returns in 0.2 with Touch ID as SEC 4.4 sets it. Every SEC 4.4 kind, and the owner item flow of SA 6.20, has this 0.1 outcome:

    | SEC 4.4 kind | 0.1 outcome |
    |---|---|
    | `lower_guard_level` | Absent: one level, Free (item 3) |
    | `enable_handover` | Absent: hand-over follows the mark fixed at save (item 10) |
    | `confirm_place` | Absent: the host is fixed at save with no confirmation (item 9) |
    | `record_host_key` | Absent: SSH is later (item 17) |
    | `set_fill_hosts`, `enable_base_domain_fill` | Absent: website login is later (item 17) |
    | `enable_nonconsole_free` | Absent: the PD-35 (d) default stays off (item 10) |
    | `set_agent_start_level` | Absent: there is no other level to start at (item 3) |
    | `clear_versions`, `clear_log_archive` | Absent: history is kept (item 5) |
    | `change_backup_place` | Root install step only; the place is stored root-owned (item 19) |
    | `reissue_recovery_key` | Absent. Stated limit: losing the paper recovery key makes the backups unopenable |
    | `reissue_device_code` | Absent (not in the first release, PD-45) |
    | `rotate_device_keys` | Absent: no Secure Enclave keys (item 2) |
    | `accept_older_vault` | Absent |
    | `restore_backup` | Root install tool only, with the recovery key taken as item 16 sets it |
    | `resume_popups` | Absent: there are no popups in 0.1 |
    | `raise_write_limit` | Absent: the write-limit values are set only by the root install step and stored root-owned (items 19, 22 and 25) |
    | `view_value`, `copy_value` | Absent: a visible value is read through the agent commands of item 10; a blind value is never returned (item 28) |
    | `acknowledge_biometry_change` | Absent: no Touch ID |
    | `set_place`, `set_injection` | Absent: the host and the injected header are fixed at save (item 9) |
    | `delete_item` | Agent command under Free: sets status `deleted` and keeps every version payload (item 24) |
    | `owner_set_value` | Agent command `set_value` under Free, with an expected version (item 24); there is no owner-only form |
    | `restore_version` | Agent command under Free: appends a copy of the earlier version as a new version, with an expected version (item 24) |
    | `add_item`, `edit_item` (SA 6.20) | Agent commands under Free (items 4 and 24) |
    | `uninstall_remove_all` | Root uninstall tool only, with the administrator password (OQ-125) |
    | `seal`, `end_grants_and_sessions` | Absent: no Seal and no grants in 0.1 (item 2); the stop of M7 in Consequences is an available action, not a claimed control |
    | `verify_backup` | Root install step only, since it takes the recovery key (item 16) |

    There is no recovery key re-issue in 0.1. Stated limit: losing the paper recovery key makes the backups unopenable.
20. **Setup and the recovery key (OQ-128).** No package script prints the recovery key, a key or a value: installer output reaches `/var/log/install.log`, which every account can read (Evidence). Setup is a root install step after the package: the owner runs `/usr/bin/sudo "/Library/Application Support/Kexat/bin/kexat" setup` by absolute path, so a shell function or alias named `sudo` or `kexat` is skipped, and the install guide runs it from `zsh -f` (item 23). The core serves setup only to a peer with euid 0 on the owner socket (`run/owner.sock`). `kexat setup` shows the recovery key on the terminal's alternate screen, only when standard input and standard output are both a TTY, and clears it after the owner types it back; `kexat` warns when `$TMUX` or `$STY` is set, since a terminal multiplexer can keep what the screen showed. **Automatic login (SA 6.2 step 3).** The conditional hand step stays for 0.1 with a new reason: if automatic login is on, setup stops until the owner turns it off, because anyone who starts the Mac would then hold an owner session, and every program in it can use every secret (item 3). Stated limit: a shell already altered by an agent (for example a `script -k` logger in `~/.zshrc`) can capture the recovery key. Item 16 follows this.
21. **Backups in 0.1 (OQ-128).**
    - The copier is the `kexat` binary run as a LaunchAgent in the owner's session. Its plist is root-owned in `/Library/LaunchAgents`, so an agent cannot edit it. It handles ciphertext only.
    - The core keeps the full current retention set in a core-owned directory that agents cannot touch. The copier checks each acknowledged copy in copy 1 and copy 2 against the ciphertext SHA-256 the core records (SA 5.1) and rewrites any copy that is missing or does not match. Deleting or altering backup files then costs an agent only the time to copy them again.
    - Owner-visible alarm: every `kexat` CLI and MCP reply carries a fixed staleness banner when copy 1 is older than 24 hours, and the copier also posts a macOS notification (the mechanism from a binary outside an app bundle is UNVERIFIED; SA/S-14 records it).
    - A change delta always starts at the high-water mark kept in `state/`, the newest acknowledged file. At start, if the committed log count is above the mark, a delta is written at once. Restore stops at the first gap in the chain and names the records whose latest changes are lost, as lost values.
    - Cadence: in 0.1 every change follows the agent cadence of ADR 0015 (a change delta within 60 seconds, a full snapshot at most once a day), so every change is backed up within 60 seconds; an import makes one snapshot after it commits.
    - Stated limit: off-Mac copies can be deleted by any program running as the owner; only an unplugged drive survives that (PD-18's limit).
    - Gate: SA/S-14 (item 18).
22. **Storage budget (OQ-120).** In 0.1, L-3 is replaced by a byte budget per day, counting every byte agents write, history included, and a retained ceiling C. At C, new writes are refused with a fixed code; nothing is pruned, and uses keep working. The numbers make C divided by the daily budget at least 365 days, and make 32 snapshots of C fit the stated cloud footprint, which the install screen states. Use-log merging drops the session from the merge key in 0.1: rows merge by (secret, place, kind, minute) across the vault, and a log byte cap per day collapses the rest into one counted row. A free-disk floor refuses new writes before `ENOSPC`; the `reserve` file is kept for restore only. Counters and buckets are durable across restart. The numbers are gated on F5/SP-3 and the staged-operation faults on SA/S-7. This changes L-3 of PD-38; OQ-120 raises it, and it is not decided here.
23. **Root steps and updates (OQ-125).** `kexat update <file>`, a root step (item 19): the CLI streams the package bytes to the core over the owner socket (item 20); the core hashes them against the signed manifest and writes them to a core-owned directory of mode 0755; the owner opens only that copy. The core never parses the package. This is the shape of ADR 0049 without the app (ADR 0049 amendment of 2026-12-21). The install guide runs every root step by absolute path (`/usr/bin/sudo "/Library/Application Support/Kexat/bin/kexat" ...`) from `zsh -f`, followed by `/usr/bin/sudo -k` (item 19). The administrator password is needed at install and at every update, not once at install. Stated limit: anyone who obtains the administrator password, or gets the owner to install a package they altered, reads every secret at once; there is no Touch ID barrier in 0.1. A package swapped before the first install stays a stated limit. Gate: SA/S-15 (item 18).
24. **Record integrity (OQ-119, OQ-118).**
    - Delete sets the status `deleted` and keeps every version payload; this amends the tombstone rule of SA 5.1 for 0.1. Restore is in place: the same item id, the same host and the same mark, appended as a new version.
    - `set_value{ref, value, expected_version}` is refused with the fixed code `version_conflict` when the expected version does not match. Delete and restore take an expected version in the same way.
    - A generated (signup) password version is current at once, and is committed with a full fsync before the value is returned to the agent; the pending state of PD-67 has no exit in 0.1.
    - A ref resolves to an immutable record id, never reused after a delete. A match by host alone is refused when more than one record covers the host. `kexat list` and each session's first reply show "value changed <time> by <label>".
    - Stated limit: an agent can replace a secret's value with its own. The host stays fixed; the account behind the key does not (T-055).
25. **Write-limit behaviour (OQ-120).** A read call, `write_headroom`, lets an agent check its headroom before an outside step. Restore and undelete of rows from the last 24 hours use a separate undo budget. A per-minute cap (starting value 30) and a per-session share below the vault-wide cap make a looping session reach its own limit first.
26. **Import safety (OQ-126, OQ-127).**
    - Staged import: `kexat` sends the rows in capped chunks under one import id; the core holds them in a staging area and commits them all in one transaction on the final message; an unfinished stage is dropped at restart.
    - Import counts against its own cap, rows and bytes per import and per day, checked before anything is written; the whole import is refused with a clear count when it is over.
    - Import never writes into a record it did not create. Dedupe uses an import fingerprint (the export's item id when present, else the type plus the exact host plus the username), stored only on records the import created. The same fingerprint with the same value is skipped; the same fingerprint with a new value becomes a new version. A collision with a record not made by an import, or two rows with one fingerprint, is shown as a conflict, unchecked.
    - The file is opened with `O_NOFOLLOW`, as a regular file only, size-capped and read once. `kexat` keeps the file open and checks with `fstat` that the open file is a regular file with one link before it reads it. The commit is exactly the parsed set shown, bound by its hash. "Offer to delete" unlinks the path, then checks with `fstat` that the link count of the open file dropped to 0, so the path it removed was the file it read; if it did not drop to 0, `kexat` stops, removes nothing more and reports "not deleted". Standard input is accepted (`-`), so `bw export --format json --raw | "/Library/Application Support/Kexat/bin/kexat" import --format bitwarden-json -` keeps the plaintext off disk (the `bw` flags are UNVERIFIED). With `-`, `kexat` reads standard input only when `fstat` shows it is a pipe, keeps the size cap and the read-once rule, skips the regular-file and link checks, and makes no offer to delete.
    - C0 and C1 controls, DEL and bidirectional controls are stripped from every displayed field, and display widths are capped.
    - One strict host parser serves create, import and display. It refuses userinfo, a backslash, a percent-encoded host, a fragment before the authority and mixed-script labels, and shows the stored punycode beside the Unicode form. Rows with no exact `https` host, or only pattern matches, start unchecked with the reason shown.
    - The column mapping is shown; an ambiguous mapping is refused; a column whose header matches password, secret, key or token is never mapped into the name field.
    - The checklist shows a blind or visible mark per row. Rows that look like API keys (host `api.*`, a note or secure-note type, or a field named key or token) are always saved blind, with no per-row override, as item 10 sets for every API key.
    - After the commit, the summary is printed from what the core committed. The guide runs `"/Library/Application Support/Kexat/bin/kexat" import` by absolute path, and runs the export, the import and the delete in one sitting with agents stopped.
    - Stated limit: an export file the owner saves can be read by any program running as the owner until it is deleted.
27. **Courier request checks (OQ-124).** The `kexat` process parses the agent's URL and headers (item 12). The core parses no header bytes and does not parse the path and query, since 0.1 has no parser helper and no parser of agent-supplied structured data runs in the core (AGENTS.md section 7.3): its one strict decoder carries the headers as one length-capped opaque field and the path and query as another, and checks only fixed fields, the method against the allowlist, the field lengths and the body cap, each with a typed error. The courier's request writer (ADR 0057) alone checks the path and query grammar and the headers, since an agent can reach the core without `kexat`. For 0.1 this ADR adds three checks to the writer's refusal list, run at send time only, once per job, on the job's parts before the writer opens a connection or writes any byte, each refusing with a typed error and never repairing: a request-target that breaks the path grammar of the `fields` job in SA 4.3 (a `\`, a `#`, a raw `@` before the first `/`, a `/../`, or `%2f` in either case in the first segment) is refused, beside the writer's own origin-form and character rules; a job that carries an agent header named on the dropped-header list of SA 4.9.1 is refused; and a job whose injected header name or prefix breaks the injected header rule of SA 4.9.1 is refused. Header names are compared without regard to ASCII case. None of these is checked at record save, since the courier never reads the vault. In 0.1 each of these checks runs once, in the courier. 0.1 adopts the writer of ADR 0057, which is still Proposed, with these three checks added by the amendment of 2026-12-21 to ADR 0057 proposed with this ADR, so 0.1 depends on the acceptance of both. The host, port, scheme and the private flag are fixed together at save, and agents cannot set the private flag in 0.1: the core's request decoder refuses an agent request that carries the field, with `invalid_request`.
28. **Blind values (OQ-122).** Hand-over (`kexat run`, `reveal`, environment injection) is refused for blind records, with no switch. Secret values are never accepted in argv, only from a no-echo prompt or from standard input. The SEC 11 API-key claim is narrowed for 0.1 to "the stored value is never returned". The add and import guidance flags keys with administrator scope. Stated limits: a value the owner enters passes through the owner's account first, and blind starts once it is in Kexat; a key that can create keys gives the agent a working key.

### Rulings of 2026-12-21

By the owner's decision in chat on 2026-12-21, every item above is adopted as written, and the points the items left open are settled as follows.

- **TOTP seed and `reveal` (item 11, PD-109).** `reveal` never shows a TOTP seed, to an agent or to the owner. It shows the current code. The seed is seen once, when the agent saves it at 2FA setup, and is never returned afterwards.
- **TOTP ahead of its code (item 11, OQ-123).** No TOTP code is written until a separate pull request has amended ADR 0045 for the HMAC and SHA-1 construction of RFC 6238 and the ADR 0042 internal cryptography review has recorded its result. That amendment is not part of the acceptance of this ADR.
- **Restore in 0.1 (items 20 and 21, PD-110).** A restore rotates the recovery key and the backup check key K_auth, as SA 6.14 step 5 sets out, and shows the new recovery key once in the owner's terminal under the rules of item 20. An old copy of the key file can then no longer forge a backup that passes the check.
- **Update path without a fallback (items 18 and 23, PD-111).** SA/S-15 has no fallback. If it fails, 0.1 does not ship until the update path is fixed.
- **Risk ratings (PD-111).** The ratings of R-107 to R-114 stay as written and are revisited at M1.
- **Open check on the key file (item 2).** TM/SP-01 and F3/S3 still decide whether an owner-account program can read the key file. If one can, 0.1 does not ship as written.
- **Guest version (item 18, OQ-130).** A spike that names a macOS newer than the project's Mac can run is run on the newest guest the Mac can make, the version is recorded, and the row stays open until it is rerun on the named version.
- **Build gate (item 18, OQ-129).** For 0.1 the build gate of AGENTS.md section 1 is the re-cut gate set of item 18, with no pass criterion changed. The Touch ID spikes gate 0.2 only.

## Consequences and accepted compromises

- The 0.1 SEC 11.1 is narrower: the Ask, restart-lock, Secure Enclave, Never, agent-deletion, website-login and passkey claims are not made for 0.1. The API-key claim keeps its courier conditions, loses the hand-over switch wording because 0.1 has no Touch ID switch (a blind secret is never handed over), and is narrowed to "the stored value is never returned" (item 28).
- The stated limits in Security and operational implications are accepted for 0.1.
- The Touch ID design is kept and moved, not deleted; 0.2 needs its own milestone plan and its gates as written today.
- New work: the key file under the vault role account, the blind and visible mark, TOTP code generation (RFC 6238 is HMAC over the stored seed, usually with SHA-1, which the ADR 0045 set does not name; the crate choice is an ADR 0045 amendment with test vectors and the ADR 0042 review, raised with OQ-123), the terminal import checklist and parser, and the `kexat` backup copier LaunchAgent (item 21).
- The parser helper's protocol, sandbox profile and role account stay designed and unbuilt.
- The platform floor of ADR 0031 (Apple silicon, macOS 15 or later) stays; 0.1 does not use Touch ID, so a Mac without working Touch ID can run 0.1, and the floor's Touch ID part applies from 0.2.
- Uninstall in 0.1 (ADR 0034): remove-everything runs only from the root uninstall tool, with the administrator password the owner types in person (item 19); the Touch ID confirmation returns in 0.2. Raised with OQ-125.
- Peer admission on the app socket (ADR 0007, `run/owner.sock`) has no app peer in 0.1; the core serves that socket only to a peer with euid 0 (uid check only; the peer's program is not checked in 0.1), and only for these root steps: setup and restore (items 16 and 20), `kexat update` (item 23), `verify_backup`, setting the backup place, and setting the write-limit values (item 19). In 0.1 the socket peer checks for `kexat` and the courier are the uid checks of item 12 (OQ-132); the audit token and code identity checks of SA-D5 return in 0.2.
- M2: TOTP (item 11) reads wall time through a named second method of the clock interface, used for that one purpose; expiry logic keeps `mach_continuous_time` and never uses the wall-clock method (SA 12). The TOTP call takes no caller time or counter, and each code costs a bucket token.
- M3: the core and the courier opt out of crash reporting (the mechanism is UNVERIFIED; TM/SP-01 or SA/S-12 records it), and the crash-loop counter of ADR 0035 applies (3 starts in 10 minutes that fail before `unlocked` put the core in the `degraded` state). Crash reports in `/Library/Logs/DiagnosticReports` are readable by the owner uid through the `_analyticsusers` group (Evidence).
- M4: a carry-over of the reply scrubber that is not a full match is flushed unchanged; a test vector covers it.
- M5: item 2 carries the wording "opens on its own once macOS has unlocked the disk", and item 20 sets the automatic-login rule for 0.1 (SA 6.2 step 3).
- M6: the migration from 0.1 to 0.2 is a full master-key rotation in a staged generation.
- M7: the 0.1 stop is `/usr/bin/sudo /bin/launchctl disable system/<label>` plus `/usr/bin/sudo /bin/launchctl bootout system/<label>`, run by absolute path and followed by `/usr/bin/sudo -k` (item 19). It needs no new code.

## Revisit conditions

- TM/SP-01 or F3/S3 shows that an owner-account program can read the vault key file: 0.1 does not ship as written; maintainers decide.
- SA/S-12 or F2/S-6 fails: its named fallback, or a new ADR.
- SA/S-14, F5/SP-3 or SA/S-7 fails: the dependent item (21, 22, 25 or 26) is not built as written; its named fallback, or a new ADR.
- SA/S-15 fails: 0.1 does not ship until the update path is fixed (Rulings of 2026-12-21).
- Measured agent use shows the raised write limit is too low or too high: an amendment sets the number.
- Maintainers later reverse any ruling of 2026-12-21: this ADR is amended or superseded.
- 0.2 planning starts: a new ADR or an amendment sets its milestones.

## Amendment (2026-12-22): how the 0.1 backup copier gets files and reports copies, and no size stop (Proposed)

Proposed, pending PRD OQ-165; it takes effect only when maintainers accept it. It applies to 0.1 only. It completes item 21 and changes it in four places: agents can read, but not change, the directory that holds the core's retention set; the copier acts on the core's answer and not on acknowledged files; a third import within 24 hours is backed up by a change delta instead of a snapshot; and a copy whose bytes the sync service moved to the cloud is checked by name and size only. It also sets the free-disk floor of item 22 and adds a reading of item 18 for F5/SP-4. Where the text above differs from this section, this section holds.

**Context.** Item 21 has the copier compare each copy with a hash that the core records and act on acknowledged files, but names no way for the copier to get either. The owner socket serves only a peer with euid 0, and `data/` is closed to the owner account. The core admits peers by uid (item 12), so any program of the owner account can send whatever the copier can send, a false acknowledgement included. The queue bound of ADR 0015 (REL-11, amendment of 2026-12-07) stops new backup files at 256 MiB or after 2 hours without an acknowledgement, and SA 8 stops change deltas at 500 MiB of free disk. Both were written for a queue that the Mac app empties, and 0.1 has no app.

**Decision.** In 0.1:

*The directory and the messages*

- **Backup directory.** The core keeps the full retention set of item 21 in one directory beside `data/`, `/Library/Application Support/Kexat/backups/`. It holds finished ciphertext and supersession markers, and a marker is written there only after the commit it belongs to. It replaces `tmp/` and the `backup_write` message of SA 5.4 and SA 4.2, and "cannot touch" in item 21 reads "can read but cannot change".
- **Access.** The root install step creates the directory, owned by the core account with mode 0700, and excludes it from Time Machine. Setup and restore add one access control entry that lets the enrolled owner uid list and read it and that new files and subdirectories inherit. Only the core account and root can write it, and no other account can read it, except that the account confirmed for an unfinished setup or restore can read the check file of that operation (amendment pending PRD OQ-170). A change of the owner account moves the entry as the amendment pending PRD OQ-170 sets. Remove-everything deletes the directory.
- **Writing a file.** The core creates each file inside this directory under a temporary name, then does `F_FULLFSYNC`, the rename and a directory fsync.
- **Copier messages.** The copier uses `run/agent.sock` for four messages: ask for the backup place, send the names in a copy, receive the core's answer to them, and report. They are not agent requests, not MCP tools and not owner actions. They carry the backup place, the names, sizes and hashes of backup files, and the bytes of each supersession marker, at most 96 for each marker, and never the name or value of a record. Every message has a size cap, and anything malformed gets a typed error.
- **When they are served.** The core serves them in every state, `held` (PRD OQ-169) and an unfinished setup or restore included, except that it answers "nothing to do" while it cannot read the place. While a setup or restore is unfinished, an account that is not yet bound on this Mac is answered only for the check file of that operation, as the amendment pending PRD OQ-170 sets; the account already bound is answered as before.

*What the copier does*

- **When a pass runs.** The copier starts a pass at login, within 60 seconds of a change in the backup directory, and at least once an hour. Copy 2 gets a pass when its drive is mounted.
- **A pass.** The copier sends the parsed fields of the backup file names it finds in the copy (item 12), with the file sizes and the bytes of each supersession marker, because the tag of a marker covers them (ADR 0017, byte-layout amendment of 2026-12-22). The core recomputes every name tag and answers with two lists: the files to hold, in copy order, each with its size and ciphertext SHA-256, and the names to delete. The copy order is the newest snapshot, the segments and change deltas that belong to it, then the rest. The last snapshot that a restore takes of the vault it replaces is not in the list (PRD OQ-173).
- **Copying.** The copier copies each file that is missing or differs from the backup directory to a temporary name in the copy, flushes it and renames it.
- **Comparing.** A file whose bytes are not on this Mac because the sync service moved them to the cloud counts as present when its name and size match; it is neither read nor downloaded. Any other file is hashed when its size or modification time has changed since the copier last hashed it, and at least once a day.
- **Deleting in a copy.** The core puts a name on the delete list only when its tag verifies under the current or a retired K_name, the retention rules of SA 5.4 no longer keep it, and the names of the same pass gave no reason to hold the vault. Names of an earlier epoch are kept for the time that the amendment pending PRD OQ-173 sets, and are listed after it only once the new backup has passed its restore test. The core counts the cap of 3 clock-sensitive deletions per copy per day. The copier deletes only after the newest snapshot and everything that belongs to it are present in that copy. Apart from the check file `kexat-setup-check.age`, a name that verifies under no known K_name is never deleted.
- **While the vault is held.** The delete list is empty. The copier still puts back a copy that is missing or differs, because that restores an existing backup and creates none.
- **Unfinished setup or restore.** The first backup of a setup or restore is written to `backups/staged/` and moved up, by rename, only after the commit. In a copy it has the one fixed name `kexat-setup-check.age`, which the next attempt overwrites and the copier removes once a pass has found the committed backup present. What a cancel, a start and a commit delete in `staged/`, and when a file there moves up, is decided by rule 3 of the amendment of 2026-12-27 on a restore whose commit cannot be made durable: only what was never finished, and the build of a setup that was provably never committed with its first backup, goes without a question. The core deletes nothing else in `backups/` for the reason that the database does not list it.

*The report and the two fixed lines*

- **Report.** After each pass the copier reports which copy it was and the newest file for which that file, its snapshot and everything between them are present. The core accepts only copy 1 or copy 2 and a name in its own backup record.
- **The report is untrusted.** It drives the staleness banner and the copy status text, which says "reported", and nothing else. It never deletes a file or a generation, never moves the high-water mark, never sets where a delta starts, and never stops, delays or skips a backup.
- **Where the report is kept.** The core keeps the last report of each copy in memory only, with the time of the clock interface of SA 3.13. A restart of the core or a change of the backup place clears it.
- **Staleness banner for copy 1.** While the vault is `unlocked`, every `kexat` CLI and MCP reply carries it when any of these is true:
  - no report has arrived since the core started or the place was set;
  - the last report is more than 24 hours old;
  - a change to a record that is more than 24 hours old is in no file that the last report covers.
- **Failed-backup line.** Every `kexat` CLI and MCP reply carries a second line, beside the banner where both apply, while any of these is true:
  - the core's last attempt to write a backup file failed, was paused or was postponed;
  - free space is below the floor;
  - an accepted change has had no finished backup file for more than 10 minutes.
- **Text.** Both are fixed texts. The failed-backup line says that backups on this Mac need the owner's attention and names the reason from a fixed list.
- **Copy 2.** When copy 2 is set up, its status is shown in the same way after 7 days.
- **"Acknowledged" in 0.1.** Where item 21, SA 5.3, SA 5.3.1 step 5, SA 5.6, SA 5.7 and the ADR 0017 amendment of 2026-12-11 make the high-water mark, the start of a delta or the deletion of a pre-migration generation depend on an acknowledged backup file, 0.1 reads "finished in the backup directory, read back from there and equal to its recorded SHA-256". The other conditions there stand. A pre-migration generation can therefore go before the new backup has left this Mac; until a pass has run, a loss of the Mac then costs the changes since the last copied file.

*Space*

- **No size or time stop.** The 256 MiB cap and the 2-hour stop of REL-11 do not apply. The state of the copier or of a copy never stops, delays or skips a backup file. The size of the retention set is bounded by the retention rules of SA 5.4, with the 30 days for earlier epochs of the amendment pending PRD OQ-173, and by the ceiling C, the daily byte budget and the daily log byte cap of item 22.
- **Free-disk floor.** The floor of item 22 is 2 GiB of free space, or the size of the last two full snapshots together when that is larger. Below it the core refuses every new write, an import included, with a fixed code. Uses keep working until SA 8 refuses them on a full disk.
- **Backups below the floor.** The core still writes the change delta for every change it has accepted; the low-disk pauses of SA 8 do not apply to change deltas. A full snapshot that would leave less than 500 MiB free is postponed until space returns, and deltas keep extending the last snapshot. The `reserve` file stays for restore only.
- **No deletion to make room.** Low disk space never deletes a backup file. A file is removed only under the retention rules and deletion guards of SA 5.4, and only after the file that replaces it is finished and flushed to disk.
- **When a file cannot be written.** The core keeps the files it has, tries again and shows the failed-backup line.
- **Import snapshots.** An import makes a full snapshot after it commits at most twice in any 24 hours. A further import is backed up by a change delta within 60 seconds, as any other change. An import that writes nothing makes no backup file.
- **Stated size.** The backup directory uses the space of the full retention set on this Mac: 32 snapshots, one more while it is written, the change deltas, and the closed log segments, which are kept for the life of the vault. For 30 days after a restore it also holds every backup of earlier epochs (amendment pending PRD OQ-173), and the install screen says so. Each snapshot also carries the open log segment. The install screen of item 22 states the size for the cloud folder and for this Mac.

*Root steps*

- **`verify_backup` and restore.** The root `kexat` process, which the owner started, opens the chosen files in the backup place for reading only, with `O_NOFOLLOW | O_NONBLOCK`, requires regular files within the size cap, uses their names only to rank them (ADR 0015, byte-layout amendment of 2026-12-22), and streams them to the core over `run/owner.sock` in capped frames, in the shape of item 23. It writes nothing in the folder and takes no file from the copier.
- **Source of `verify_backup`.** It never reads the backup directory, so it proves what the backup place holds. It shows the date of the newest backup it verified and whether the core has finished a newer one. A restore may also read the backup directory, as the amendment pending PRD OQ-169 sets.

**Gates.**

- F5/SP-4 is not split or softened: it stays as written and gates 0.2. The 100 MB copy to each cloud folder and the external drive, its read-back and its restore verification, and the check that the core cannot write either cloud folder, are cases of SA/S-22, the 0.1 row for F5/SP-4 (amendment pending PRD OQ-146).
- F5/SP-3, through its 0.1 row SA/S-23, sets C, the daily byte budget and the daily log byte cap for this directory as well as for the cloud footprint, and confirms or raises the floor.
- SA/S-14 gains these cases and loses none:
  - every folder prompt, those of the root `kexat` process started from a terminal included, and what a process of the owner account can do to the copier and the files, are recorded;
  - the owner uid can read but not change the backup directory, and another account can do neither;
  - a false report changes only the banner and the status text;
  - a killed or disabled copier does not stop new backup files, and the copier catches up when it runs again;
  - the copier completes the check of a restore that starts from `held`;
  - a file moved to the cloud is not downloaded by a pass;
  - a failed local backup shows the failed-backup line while the copier keeps reporting;
  - with the copier stopped and more than 256 MiB of finished backup files, new changes still get a delta within 60 seconds;
  - with free space below the floor, a new write is refused, accepted changes have their delta, no backup file is deleted and the failed-backup line shows.

**Stated limits.**

- A program of the owner account can stop the copier and send a false report, so the banner shows an honest failure, not an attack. A copy off this Mac can then be old, altered or missing with no warning, and a copy altered at the same size and then moved to the cloud is not noticed by a pass. The core still holds the full retention set, so data is lost only if this Mac is lost too.
- Only `verify_backup` proves what the backup place held, and only for the moment it ran.
- Any program of the owner account can read the backup ciphertext on this Mac at any time, with its file names, sizes and dates, also when the owner's only other copy is on an unplugged drive; the recovery key protects the contents.
- A program of the owner account can fill the disk and so make Kexat refuse new writes (T-084). It cannot by that make Kexat accept a change and leave it out of the backups without the failed-backup line.
- If the disk fills completely after a change is accepted and before its delta is written, that change has no backup until space returns.

**Options considered.**

- Passing open descriptors over the agent socket: rejected, because it adds messages and FFI to the core, and any program of the owner account could request the same descriptors.
- The core hashing a copy that the copier hands back: rejected as a control on staleness, because the copy can be deleted right after the check.
- A copier that runs as root: rejected, because it would write into a folder that programs of the owner account control.
- No copier in 0.1: rejected, because losing the Mac would then lose the vault unless the owner copied files by hand.
- A larger size cap: rejected, because it still stops backups when reached.
- Refusing writes at 256 MiB: rejected, because honest use reaches it within days.
- Deleting older backups to stay under a cap: rejected, because an agent could push out the good copies that PD-18 keeps for 30 days.

**Evidence.**

- VERIFIED 2026-12-22: `getpeereid` returns only the effective uid and gid of the peer (macOS 27 manual page getpeereid(3)).
- VERIFIED 2026-12-22: a process may signal another process of the same uid (macOS 27 manual page kill(2)).
- VERIFIED 2026-12-22: in a directory of mode 0700 with one inheritable read entry, a file created there carries the entry while its mode stays 0600, and a file created elsewhere and renamed in does not (chmod(1), and a test on macOS 27).
- VERIFIED 2026-12-22: the Rust standard library has no stable interface for descriptor passing (standard library documentation, `unix_socket_ancillary_data`).
- VERIFIED 2026-12-22: macOS defines the flag `SF_DATALESS` for a file whose bytes are not local (`sys/stat.h`). That iCloud Drive and Dropbox both set it is UNVERIFIED.
- UNVERIFIED until SA/S-14: what the copier and a root process started from a terminal can read and write in iCloud Drive and Dropbox folders, and with which prompts.
- UNVERIFIED until SA/S-22: that the core account cannot write either cloud folder.
- UNVERIFIED until F5/SP-3: the size of the retention set, which SA 9.3 estimates at about 1.5 to 2.5 GiB plus closed segments.

**Revisit conditions.** SA/S-14 fails one of these cases; F5/SP-3 shows a retention set too large for a consumer Mac or cloud folder; 0.2 brings back the app as the copier.

## Amendment (2026-12-22): where the backup place and the write-limit values are kept (Proposed)

Proposed, pending PRD OQ-166; it takes effect only when maintainers accept it. It applies to 0.1 only. It replaces the words "stored root-owned" in item 19 and in its `change_backup_place` and `raise_write_limit` rows; the sentences that repeat them in the amendments of ADR 0028 and ADR 0037 are read the same way. Who may set the values does not change: only the root install step.

**Context.** The root install step sets both values through the core on `run/owner.sock` (Consequences), item 1 leaves storage unchanged, and SA 5.1 keeps both in the Vault row of the core's database. The core does not run as root and cannot write a root-owned file, and no record names one.

**Decision.** In 0.1 the backup place (copy 1 and, where set, copy 2) and the write-limit values, the import limits of the amendment pending PRD OQ-168 included, are kept in the Vault row of the core's encrypted database (SA 5.1), and nowhere else.

- **Writer.** Only the core writes them, and only on a request from a peer with euid 0 on `run/owner.sock`. No message on any other socket sets them.
- **Checks before storing.** A place is an absolute path in valid UTF-8 under a length cap, which the core stores as text and never opens. The limits must satisfy item 22. A value that fails gets a typed error and changes nothing. A change and its log entry are committed in one transaction.
  - *Note (2026-12-24, Proposed).* **Path cap.** The length cap is 1,024 bytes, the cap of the policy digest layout (ADR 0016, amendment of 2026-12-23, "Path cap"). The two change only together: a stored path over the cap of the layout gives no digest, and the vault then does not unlock.
  - *Note (2026-12-24, Proposed).* **Range of a limit.** Each limit is kept as a SQLite INTEGER, a signed 64-bit integer. A limit below 0 or above 2^63 minus 1 fails this check. It is refused with a typed error and is never clamped or wrapped.
  - *Note (2026-12-24, Proposed).* **Per-session share.** The share of item 25 is stored as a number of writes, not as a fraction or a percentage of the vault-wide cap (ADR 0016, amendment of 2026-12-23, limit kind 9). Item 25 puts it below the vault-wide cap, so the share must be lower than the limit on writes in any 24 hours (item 6). This is part of the check above: the core checks the full set of limits that a change would leave, whichever of the two values changes, and refuses a set that fails. The rules below for limits that fail the check, at restore and in the stored row, cover it too.
- **Readers.** The core reads the row. The backup copier never opens the database: it asks the core for the place before each pass, with the copier message of the amendment pending PRD OQ-165. It takes the place from no file, argument or environment variable. If the core does not answer, it copies nothing.
- **At setup.** Setup does not finish until both are stored. The write limits start at the values built into the release.
- **Limits missing or malformed.** If a write-limit value is absent, cannot be decoded or fails the check above, the core refuses every agent write with `agent_write_limit`, restores of a version, undeletes and imports included. It never falls back to a built-in value or to no limit. Reads and uses keep working.
- **Place missing or malformed.** If the place of copy 1 is absent or fails the check, nothing is copied, the core keeps its own retention set (item 21), and the staleness banner shows.
- **Repair.** In both cases the owner sets the value again with the root install step. A database that fails its integrity check does not open, as before.
- **Restore, the place.** The place in a backup is not used, because the folder may not exist on the new Mac: the root restore step asks the owner for it.
- **Restore, the limits.** The write-limit values come from the backup only after it passes the check under K_auth (SA 6.14 step 4). They pass the check above and are shown to the owner with the date, log count and epoch before the owner confirms. If they fail, the restore uses the values built into the release and says so. Both settings are written into the new generation before its one commit point (SA 5.3.1), as the amendment pending PRD OQ-173 sets.
- **Rollback of single pages.** Both count as policy rows for the anchor MAC of ADR 0016, so a replay of older database pages that hold them fails closed at the next start. The ADR 0016 amendment of 2026-12-22 (Decision 4) leaves them out of the policy digest because it reads them as stored root-owned, and the ADR 0014 amendment of the same date does not class their event type, 32, as a policy change. This amendment changes both: the two values join the policy digest, and type 32 is a policy change. The byte layout of the added fields is not written yet. It is added to ADR 0016 as a dated amendment, with the review of ADR 0042, before any part of this amendment is built. No new label or construction is added. A rollback of the whole `data/` directory is not caught by this MAC: the core then reads the earlier place and limits (ADR 0017 amendment of 2026-12-22, stated limits).

**Security implications.** A program of the owner account can change neither value: it is not a peer with euid 0, and it cannot write `data/`. The limits stated for the root install step in item 19 apply unchanged.

**Stated limits.**

- Any program of the owner account can learn the path of the backup folder.
- Settings travel in full snapshots and not in change deltas, so restored limits can be older than the restored records.
- Root or the core account can change the values or roll back the whole database. In 0.1 the anchor MAC detects only a writer that cannot read the key file (SEC 5.8, T-025).

**Options considered.**

- A root-owned file read by the core and the copier: rejected, because it adds a file format, a second decoder and a second source of truth, is not in the backups, and protects only against a compromised core account, which enforces the limits in any case.
- The limits in the database and the place in a root-owned file: rejected, because it needs two sets of failure rules.

**Evidence.**

- VERIFIED 2026-12-22: `getpeereid` returns the effective user id that the peer had when it called `connect` (macOS 27.0.1 manual page getpeereid(3)).
- UNVERIFIED until TM/SP-01 passes: that a program of the owner account cannot read or write the core's data directory.

**Revisit conditions.** TM/SP-01 fails; the copier stops using `run/agent.sock`; 0.2 gives the owner a way to set these values with Touch ID.

## Amendment (2026-12-22): the first backup check at setup (Proposed)

Proposed, pending PRD OQ-167; it takes effect only when maintainers accept it. It applies to 0.1 only. It completes items 16, 20 and 21 and removes no check: setup still finishes only when the first backup restores (PD-53 (c), FR-36, AC-31, ADR 0015).

**Context.** SA 6.2 step 8 has the app write the first backup and read it back while the core holds the typed recovery key. 0.1 has no app, and item 16 has the owner type the recovery key back before picking the backup folder.

**Decision.**

- **First half: the key opens the backup.** When the owner types the recovery key back, the core writes the first backup into the `staged/` part of its backup directory (item 21 and its amendment pending PRD OQ-165), opens that file again, decrypts it with the typed key and runs every check of SA 6.2 step 8, the canary item included. It then wipes the recovery key and everything derived from it for this check, before the owner is asked for the folder.
- **Second half: the folder holds that backup.** The owner then picks the backup folder. The copier, running in the owner's session, writes the file there under the fixed name `kexat-setup-check.age`. The root `kexat setup` process then opens that one file for reading only, with `O_NOFOLLOW | O_NONBLOCK`, requires a regular file of the expected size, and streams its bytes to the core over `run/owner.sock`; it never creates or writes anything in that folder.
- **The comparison.** The core computes the SHA-256 of those bytes and requires it to equal the SHA-256 of the file that passed the first half. It accepts no hash and no success message from the copier in place of the bytes, and does not decrypt them.
- **Commit.** The core commits the vault (SA 5.3.1) only after both halves pass.
- **A folder that fails.** If the second half fails, for example because the folder is unavailable or macOS denies access, setup stays unfinished and says so. The owner can pick another folder without typing the recovery key again.
- **Setup that ends before the commit.** Nothing is kept in force. `kexat setup` tells the owner that the recovery key they wrote down is void and that the next setup shows a new one. When the process is killed and cannot say so, the next `kexat setup` says it before it shows a new key.
- **Restore.** The amendment pending PRD OQ-173 sets how a 0.1 restore checks the first backup under its new recovery key.

**Stated limits.** The second half shows that the file was readable in the chosen folder at that moment, not that a sync service uploaded it (PD-53 (a)). A program running as the owner can delete or replace the file right after the check.

**Options considered.**

- The folder first and the recovery key last, with the core decrypting the bytes read back: rejected, because the key would stay in memory while a macOS prompt waits, and the core would decrypt a file that any program of the owner account can change.
- The core keeping the recovery key until a folder works: rejected, for the same two reasons.
- A root process that writes the file: rejected, because a symbolic link can lead a root writer elsewhere, and its success would not show that the copier can write there.
- Checking only the core's own copy: rejected, because setup would then finish with an unusable backup folder, against AC-31.

**Evidence.**

- VERIFIED 2026-12-22: `O_NOFOLLOW` fails only when the last part of the path is a symbolic link (macOS 27.0.1 manual page open(2)).
- UNVERIFIED until SA/S-14: which macOS folder prompts appear, for the copier and for a root process started from a terminal, and what happens after a deny. If macOS refuses the root process that read, this check needs another reader and a further amendment.

**Revisit conditions.** SA/S-14 shows that the copier cannot write, or the root process cannot read, the chosen folder; 0.2 brings back the app.

## Amendment (2026-12-22): import limits (Proposed)

Proposed, pending PRD OQ-168; it takes effect only when maintainers accept it. It applies to 0.1 only. It gives the import cap of item 26 its values and clears two phrases of item 15 and one of item 14; no value of items 6, 22 and 25 changes.

**Decision.**

- **Item 15, wording.** "Each sent as an ordinary create request" describes the form of a row, not a separate write. Each row the owner checked is a flat record frame read by the core's one strict capped decoder, under the same field checks as a create request. The rows travel and commit as item 26 sets out: one opening message, capped chunks of rows, and one final message that commits every row in one transaction or none. Where the fingerprint rule of item 26 applies, a row is skipped or becomes a new version instead of a new record. The sentence in ADR 0044 that repeats item 15 is read the same way.
- **Item 15, rows for the checklist.** "Only the records the owner checked" holds for the commit. To show matches and conflicts, `kexat` first sends the core every row that import can save, through the same decoder and under the same field checks, with one difference: an API-key row may still lack its exact host, its header name and prefix, or the field that holds the key, because the owner confirms these only in the checklist, and a login row may lack its exact host, because item 26 shows such a row. The core compares each row, answers, and keeps none of them. The rule on what a blind record needs (amendment pending PRD OQ-143) applies in full at the commit.
- **Item 14, before the owner chooses.** "Nothing is written until the owner chooses Import" means that nothing from the file is stored: no record, name, username or value. The counter of rows compared and its log entry, both below, are written earlier and hold no name, host, username or value. AC-80 says the same, and the criterion of SA/S-13 that nothing is written to the core until the owner chooses Import is read the same way, as is every other text that repeats item 14 or the words "before anything is written" of item 26.
- **Which limit applies.** An import counts only against the import limits below and the retained ceiling C of item 22. It does not count against the 24-hour write limit of item 6, the daily byte budget of item 22, or the per-minute cap and per-session share of item 25. No other write uses the import limits. The limit of 64 KiB per value (L-1, ADR 0028) and the free-disk floor of item 22 apply to an import as to any write.
- **ADR 0028.** Its sentence that imports never count holds as written only for 0.2.
- **Starting values.**

| Limit, vault-wide | Rows | Bytes |
|---|---|---|
| Per import | 2,000 | 4 MiB |
| In any 24 hours | 4,000 | 8 MiB |
| Kept in total from imports | none | 16 MiB |

- **Counting.** For the limits of this table, bytes are counted as item 22 counts them. The limits of this table for any 24 hours and for the total count only rows that are written, so repeating the same import uses neither. Rows compared have the separate limit below, which a repeated import does use.
- **Rows compared.** In any 24 hours the core compares at most 12,000 import rows with its records, vault-wide. The rows are compared twice: every row of the file that import can save, for the checklist, and then the rows the owner checked, at the commit. The first comparison keeps no row in the core and is not bound by the limits of the table. It has its own limit of 16 MiB, the size of the largest file the parser accepts, counted over the contents of the fields of its rows. So 12,000 allows one full import from the largest file the parser accepts (10,000 rows for the checklist and 2,000 at the commit), or two full imports from a file of 4,000 rows; a second import from a larger file may have to wait up to 24 hours. A row counts each time the core compares it, whether it is then written, skipped, shown as a conflict or dropped. The first message of each comparison states its number of rows, at least one, and its bytes. If the bytes would pass 16 MiB in the first comparison, or the rows or bytes would pass a per-import limit of the table in the second, the core refuses the comparison before it compares or counts a row. Otherwise the core adds the number of rows to a durable counter before it compares the first row, so a closed connection or a restart gives nothing back. An opening refused with `vault_busy` adds nothing to the counter and gets no entry of type 40, below; like every refusal of an import, it is logged as event type 20, "Refused: import", with its reason code. A row beyond the stated number, or one that takes the comparison past its stated bytes, is refused without being compared, and the comparison ends. If the number of rows would pass the limit, none of the rows is compared, and the reply says nothing about a match.
- **Log.** Each comparison is logged as event type 40, "Import rows compared", in the transaction that adds its rows to the counter. The entry is therefore written before the core compares a row, whether or not a commit follows. Its item, version, place and reason fields are empty, and it does not state the number of rows. Identical entries within one minute merge into one counted log row, and these rows count toward the daily log byte cap of item 22. The entries of types 6 and 7 for what an import writes are unchanged. This amendment adds type 40 to the table of the ADR 0014 amendment of 2026-12-22; it is not a policy change.
- **Total from imports.** The 16 MiB is set aside inside C, and the 365-day rule of item 22 is computed on C less that amount, so imports cannot use the space kept for other writes.
- **Refusal.** An import over any limit is refused whole before anything from the file is stored, with the limit reached, the count sent and the count allowed. The offer to delete the export file comes only after the commit (amendment pending PRD OQ-143).
- **Staging.** The core holds one unfinished import at a time, in memory only, with values in the secret buffer type. It drops the import when the connection closes, 60 seconds after the opening message, when the vault becomes `held` (amendment pending PRD OQ-169), or at restart. A second import meanwhile gets `vault_busy`. The comparison for the checklist takes the same single place and ends on the same conditions, but the core drops each of its rows as soon as it has compared it, and the place is free again once the core has answered the last of the stated rows.
- **File caps of item 15.** The parser in `kexat` accepts at most 16 MiB, 10,000 records, 64 KiB per field and a nesting depth of 16. A file may hold more rows than one import allows; the owner checks which rows to import.
- **Changing the values.** The import limits are set only by the root install step and kept as the amendment pending PRD OQ-166 sets. Their counters are durable across restart. The numbers are provisional until F5/SP-3 has run through its 0.1 row SA/S-23 (amendment pending PRD OQ-146); an amendment of this ADR records any change.

**Stated limit.** The core cannot tell an import the owner started from import messages an agent sends (item 4). An agent can therefore add up to these limits on top of the 24-hour write limit, bounded in total by the 16 MiB. It can also block the owner's import: for as long as it keeps opening imports of its own, for up to 24 hours after it has used up the 24-hour limit, or, once the total is used up, until the owner raises the total by the root step. Deleting the records frees nothing. Using up the limit on rows compared blocks the owner's import in the same way, for up to 24 hours. An agent can also use import rows to test guesses: whether a login exists for a host and username, and whether a record holds a value, an API key included (amendment pending PRD OQ-143). A guess that is not committed uses no write, so only the limit on rows compared bounds it, at 12,000 guesses in any 24 hours. The log shows that rows were compared, not how many or which; past the daily log byte cap only the counted row of item 22 is left, which does not name comparisons.

**Options considered.**

- Counting an import against the ordinary write limits: rejected, because a normal import would need those limits raised to thousands for every agent, every day.
- Counting a compared row as a written row: rejected, because one import of 2,000 rows would then use up the 4,000 rows of a day on its checklist and its commit.
- Limits per import and per day with no total: rejected, because repeated imports could fill the vault for good.
- Import as a root step: rejected, because the parser of a hostile file would then run as root or need a second process.

**Evidence.**

- SA 9.3 assumes a vault of 2,000 items and 1.5 KiB per version, which gives about 3 MiB. Both figures are UNVERIFIED until F5/SP-3.
- VERIFIED 2026-12-22: Bitwarden accepts up to 40,000 items in one import file and adds nothing to the vault when an import is rejected (https://bitwarden.com/help/import-data/).

**Revisit conditions.** F5/SP-3 measures sizes that do not fit these values; SA/S-13 shows that a genuine export exceeds a file cap.

## Amendment (2026-12-22): where the owner uid comes from (Proposed)

Proposed, pending PRD OQ-170; it takes effect only when maintainers accept it. It applies to 0.1 only and adds to items 12, 16, 19 and 20; the binding at Touch ID enrolment (SA 6.2 step 5) stays as written for 0.2.

**Context.** Item 12 admits a peer by its uid alone, so the core must know the owner uid. The design binds it at Touch ID enrolment, which 0.1 does not have, and the peer of setup and restore has euid 0, so the socket does not show the owner's uid.

**Decision.**

1. **Source.** `kexat setup` and restore take the owner uid only from `SUDO_UID`, which `/usr/bin/sudo` sets to the uid of the account that ran it. There is no fallback to the console user, the owner of the terminal, `getlogin()`, `SUDO_USER`, an argument of `kexat` or a value in a backup. When the account that will use the vault is a Standard account (the layout that ADR 0001 recommends as an option), an administrator account runs the step and names that account's uid on the sudo command line: `/usr/bin/sudo -k SUDO_UID=<uid> "/Library/Application Support/Kexat/bin/kexat" setup`, where `<uid>` is what `/usr/bin/id -u <account name>` prints; restore takes the same form. `kexat` cannot tell such a value from the one sudo sets, so points 2 and 3 apply to it unchanged. The daily account is never given administrator rights for this step.
2. **Refusals.** The step stops, with nothing written, if `SUDO_UID` is missing, is not a plain decimal uid, is 0, belongs to no account on this Mac, or is the uid of a Kexat role account. The core itself also refuses 0 and the uid of a Kexat role account.
3. **Confirmation by the owner.** Before anything is written, the step shows the account's short name and uid on `/dev/tty`, says that every program of that account will be able to use the vault, and continues only after the owner types yes there. Any other answer, or no terminal, stops it. No flag skips this step.
4. **Binding.** `kexat` sends the uid to the core in the setup or restore request on `run/owner.sock`. The core writes it to the trust anchor (ADR 0016) and to `owner.hint` when that operation commits. Before the first binding the core admits no peer other than euid 0, and that only on `run/owner.sock`, with the one exception of point 5.
5. **The copier before the commit.** The first backup is copied to the owner's folder before a setup or restore commits (PRD OQ-167, OQ-173), so the copier must reach the core before the uid is bound. From the owner's yes until the commit or the end of the operation, the core admits the confirmed uid on `run/agent.sock` for the copier's messages only (PRD OQ-165), answers them only for the check file of that operation, and lets that uid read that file. Every other request of that uid is refused, unless it is also the uid bound on this Mac, whose requests are answered as the state of the vault and the write hold require. If the operation ends without a commit, the core removes this access and closes the connections it admitted under it.
6. **Change.** Setup is served only while the core is `uninitialized` (SA 5.3). On a Mac that already has a vault, damaged or not, `kexat setup` stops, writes nothing and leaves the owner uid as it is. Only a restore can change the owner uid of an existing vault, by the same rules. Before the question of point 3, the core gives `kexat` the uid bound on this Mac: from the trust anchor when the vault is open, otherwise from `owner.hint` of the generation that `CURRENT` names. That value is only shown; it is never used as the new owner uid. If it differs from the new uid, the step shows both accounts, the old one by its number alone if no account has that number. If a vault exists but its owner uid cannot be read, the step says that the earlier account is unknown. In each case it then asks.
7. **A different account at the commit.** When a restore commits a different uid, the core closes every connection admitted under the old uid, sets the socket ACLs to the new uid, and replaces the old uid's read entry on the backup directory and on every file in it, before it admits anyone. No other root step changes the owner uid, so any administrator account may run those.
8. **Account lookup.** The short name comes from one `getpwuid_r` call in the reviewed FFI crate of AGENTS.md section 7.1. No crate is added.

**Options considered.** The console user is absent or wrong in a remote session or with fast user switching. The owner of the terminal is root, because sudo runs the command in a new terminal. `getlogin()` returns the login name of the session, which can be another account than the one that ran sudo. An account name that the owner always types is as safe, because it would be shown and confirmed in the same way, but it adds a step for every owner and an input to parse, and the sudo command line already covers a Standard daily account.

**Security and operational implications.** No guard is loosened: item 12 and the check against the trust anchor stay as they are, and a missing or unusable value fails closed. Stated limits: a program that can pass a root step (item 19) can choose the uid and answer the question. A sudo policy that does not let the administrator set a variable on the command line refuses the form for a Standard account; nothing is then written, and the step is not available for that account until the policy allows it. Admission goes by the account number alone: if the owner's account is deleted and a new account gets the same number, programs of the new account can use the vault, and Kexat does not detect it. The owner guide therefore says to run remove-everything before deleting the account that the vault belongs to, and to restore from a backup under the new account if the vault is to be kept.

**Evidence.**

- `SUDO_UID` is "Set to the user-ID of the user who invoked sudo". VERIFIED (local `man sudo`, sudo 1.9.17p2, macOS 27.0.1, 2026-12-22).
- sudo overwrites a `SUDO_UID` already present in the caller's environment. A value given on the sudo command line replaces it for a caller allowed to run every command. VERIFIED (Apple `apple-oss-distributions/sudo`, tag `sudo-114.100.11`, `plugins/sudoers/env.c` and `plugins/sudoers/sudoers.c`, read 2026-12-22).
- sudo runs the command in a new pseudo-terminal owned by the target user by default. VERIFIED (same source, `plugins/sudoers/defaults.c` and `src/exec_pty.c`; local `man sudoers`, `use_pty`; 2026-12-22).
- The console user call reports only the primary console and returns nothing when no user is logged in. VERIFIED (macOS SDK header `SCDynamicStoreCopySpecific.h`, 2026-12-22).
- `getlogin()` returns the name set for the login session, also for processes that have since taken another user ID. VERIFIED (local `man 2 getlogin`, macOS 27.0.1, 2026-12-22).
- The value that `kexat setup` receives under `/usr/bin/sudo` on a supported macOS: UNVERIFIED until the installer tests run it in a guest.
- That `/usr/bin/sudo -k SUDO_UID=<uid> <command>` gives the named uid to the command on a supported macOS with Apple's sudoers file: UNVERIFIED until the installer tests run it in a guest. If it does not, the Standard account case returns to maintainers; the daily account is not raised to administrator instead.

**Consequences.** Tests cover each refusal of point 2, a declined question, no terminal, a planted `SUDO_UID` in the caller's environment, a uid named on the sudo command line for a Standard account, a remote session with a terminal, a second administrator account, setup on a Mac that already has a vault, an agent request of the confirmed account before the commit, a cancelled restore for another account, and a restore under a different uid: with the old uid readable, with it unreadable, with its account deleted, and with a connection of the old account open.

**Revisit conditions.** The return of Touch ID enrolment in 0.2; support for more than one owner account; a macOS release that changes or removes sudo.

## Amendment (2026-12-22): sudo's cached credential in 0.1 (Proposed)

Proposed, pending PRD OQ-172; it takes effect only when maintainers accept it. It changes the documented command form of items 19, 20 and 23 and of M7, and it replaces the stated limit on sudo's cached credential in item 19 and in Security and operational implications. The sudoers policy is still not changed.

1. **Command form.** Every documented root step, the uninstall tool and the two M7 commands included, is run with `-k` before the command: `/usr/bin/sudo -k "/Library/Application Support/Kexat/bin/kexat" ...`. sudo then ignores any cached credential, asks for the administrator password and caches nothing. Without `-k`, sudo caches the credential when the password is accepted, so it can be used while the step is still running, and a `/usr/bin/sudo -k` afterwards comes too late for that time.
2. **Where it applies.** Wherever ADR 0034, ADR 0049 or this ADR writes a 0.1 root step as `/usr/bin/sudo` followed by the command, this form applies. For setup and restore on a Standard account, `SUDO_UID=<uid>` stands between `-k` and the command (amendment of 2026-12-22 on the owner uid, PRD OQ-170); no other step takes it.
3. **The rest of the form stays.** Absolute paths, from `zsh -f`, followed by `/usr/bin/sudo -k`, which removes a credential that an earlier sudo command left in the same terminal session.
4. **Stated limit.** A cached credential is not tied to a Kexat step. While one is valid, by default for 5 minutes after the last sudo use in that terminal session, a program in the same terminal session can run any command as root with no password, read the vault key file and so read every secret at once. The form of point 1 keeps Kexat's own steps from creating such a credential. It does nothing about one that the owner creates by using sudo for something else, and it holds only when the owner types the command as documented; Kexat does not enforce it. A sudoers policy that the owner or an administrator has changed can cache for longer, share the credential between terminals or ask for no password.

**Options rejected.**

- Correcting the stated limit only: it leaves the window open during and just after every Kexat step.
- Setting `timestamp_timeout=0` in `/etc/sudoers.d`: it changes every use of sudo on the owner's Mac, and a faulty file there can break sudo.

**Evidence.**

- With a command, `-k` "will cause sudo to ignore the user's cached credentials. As a result, sudo will prompt for a password (if one is required by the security policy) and will not update the user's cached credentials." VERIFIED (local `man sudo`, sudo 1.9.17p2, macOS 27.0.1, 2026-12-22).
- The built-in cache time is 5 minutes with one record per terminal; the supplied `files/sudoers` changes neither and lets members of `admin` run any command; the credential is written at authentication, before the command starts, and is neither read nor written when `-k` is given with a command. VERIFIED (Apple's published sudo source, https://github.com/apple-oss-distributions/sudo, tags `sudo-113` (sudo 1.9.13p2) and `sudo-114.100.11` (sudo 1.9.17p2), 2026-12-22).
- The same behaviour observed by running it on a supported macOS: UNVERIFIED; no sudo command was run for this amendment.

## Amendment (2026-12-22): restore over a live vault in 0.1 (Proposed)

Proposed, pending PRD OQ-173; it takes effect only when maintainers accept it. It extends items 16, 19 and 21 and the ruling on restore (PD-110), for 0.1 only.

**Context.** The root install step can run a restore while a working vault is in force (item 19). SA 5.3.1 step 5 assumes that a restore has no usable prior generation, and its step 7 does not say that the write hold covers a restore. The prior generation holds the 0.1 key file (item 2), so keeping it keeps a readable master key beside its database, and deleting it with nothing kept makes the restore of a wrong or old backup permanent. "Backup directory", "copier" and "check file" have the meaning of the amendment of 2026-12-22 on the backup copier (PRD OQ-165).

**Decision.** A restore runs in this order. On a Mac with no vault in force, the parts about that vault are skipped.

1. **Check and confirm.** The owner chooses a backup in copy 1, copy 2 or the core's own backup directory and types the recovery key that opens it. The core checks the chosen backup in full (SA 6.14 step 4). `kexat` shows its date, log count and epoch beside those of the vault in force, shows the write limits the restored vault will use, says that the vault in force will be replaced, and continues only after the owner confirms. Record names that a restore prints are marked as untrusted text and follow the display rule of item 26.
2. **Wrong recovery key.** A key that does not open the chosen backup changes nothing. The owner can type it again or choose another backup, as often as needed.
3. **Space.** Before the write hold starts, the core checks that the disk has room for the last snapshot, the new generation and its first backup. If it does not, the restore stops, changes nothing and states the space it needs. If the disk fills during a later step before the commit, the restore ends as a cancelled one.
4. **Write hold.** From the owner's confirmation to the `CURRENT` rename, the core accepts no write to the generation in force and refuses every agent request with `vault_busy`, or with `vault_locked` when the vault is `held` or `degraded` (ADR 0017 amendment of 2026-12-22), before any step that reads vault contents. The copier's messages are still served. Refusals go to the bounded in-memory buffer of SA 5.5 and are logged after the hold. The hold also ends, with an unfinished build deleted (a finished one stays: list in rule 3 of the amendment of 2026-12-27 on a restore whose commit cannot be made durable), the prior one still in force and the core back in the state it had before the restore, when the owner cancels, when the owner's `kexat` process disconnects, or after 15 minutes with no owner input. This rule does not depend on the ADR 0016 amendment of 2026-12-11 on the write hold.
5. **Last snapshot.** The core writes one snapshot of the generation in force through the normal backup path, with its pre-encryption check, encrypted to that vault's own recipient, and flushes it to the place that "Where a last snapshot goes" names (rule 6 of the amendment of 2026-12-27 on a restore whose commit cannot be made durable; that item holds for every restore). The core does not list it for the copier, unless it is an ordinary backup of the vault that stays in force. If the vault in force opens but this snapshot cannot be produced, the restore stops and changes nothing. If the vault in force does not open or fails its integrity check, `kexat` says that no last snapshot can be made and continues only after a second confirmation. If the restore ends without a commit, the snapshot stays as an ordinary backup of the vault still in force once that vault is in order, after the run or at a later start; until then it waits for the owner's yes (the same item).
6. **Which recovery key opens it.** `kexat` tells the owner to keep the current paper recovery key for as long as the last snapshot, another backup that this key opens, or a copy of one may exist, because only that key opens them ("Which paper to keep" in the amendment on a new recovery key). No screen gives the date of point 10 as the end of that time. If the recovery key typed for the restore is not the one of the vault in force, `kexat` says so and asks for confirmation.
7. **Build and first backup.** The new generation is built and verified as SA 5.3.1 and SA 6.14 set out, with the epoch that the epoch rule of the ADR 0017 amendment of 2026-12-22 gives (PRD OQ-169). Its first backup is checked in the two halves of the amendment of 2026-12-22 on the first backup check (PRD OQ-167), with one difference:
   - The first half is required: the restore commits only after the new recovery key, typed back by the owner, has opened the new backup in the backup directory.
   - The second half, the check file in the owner's backup folder, is tried before the commit. If it fails, the owner chooses another folder or confirms that the restore goes on without it. The staleness banner of item 21 then shows until a copy exists. The chosen place and the write limits are written into the new generation before the commit; a place that failed this half is stored as well, so the copier keeps trying it. A folder that cannot be written therefore never keeps a vault `held` or `degraded`.
8. **Commit and deletion of the prior generation.** After the last directory fsync of the commit, with the supersession markers already stored in the new generation (ADR 0017 amendment of 2026-12-22), the core opens the new generation and verifies its anchors, then closes the prior generation and, after a clean run, deletes it at once, its key file first (list in rule 3 of the amendment of 2026-12-27 on a restore whose commit cannot be made durable). If that verification fails, the core deletes neither generation and enters `degraded`. If the core stops before the deletion, the next start makes the verification, and the prior generation stays until the owner's yes.
9. **A crash.** Before the commit, the prior generation, its key and its backups stay in force in full, and the next start deletes an unfinished build and an unfinished first backup; finished ones stay until the owner's yes (list in rule 3 of the amendment of 2026-12-27 on a restore whose commit cannot be made durable). After the commit, the restored vault is in force, and the next start completes point 8 as it says for this case and writes the markers.
10. **Earlier backups stay for 30 days.** The restore itself deletes no backup file. Every ordinary backup of an earlier epoch, a last snapshot that has moved to the backup directory included, stays where it is, in the backup directory and in the copies, until 30 days after the latest committed restore; `kexat` prints that date and says that what waits for the owner's yes has none (rule 3 of the amendment of 2026-12-27 on a restore whose commit cannot be made durable). The core then deletes those it can reach whose name tag verifies under a retired K_name, only after the new backup has passed its check and under the deletion guards of SA 5.4, and in copy 2 at its next mount. Log segments that the restored vault's own chain needs are kept. So that the core can recognise these files, the new generation records as retired the K_name of the chosen backup and every retired K_name that backup records and, when the vault in force opens, the K_name of that vault and every retired K_name it records. If the vault in force does not open, the files of an epoch whose K_name only it held are not recognised. Apart from the check file, the files in `staged/` and a remove-everything, a file that verifies under no known K_name is never deleted by Kexat, except a first backup or a last snapshot that the list in rule 3 of the amendment of 2026-12-27 on a restore whose commit cannot be made durable lets go; the owner can delete it by hand. PD-19, FR-38 and AC-35 require this deletion and set no time for it.
11. **No effect on the rollback check.** The last snapshot of a vault that is replaced never advances the high-water mark and never counts as a newer backup than the restored vault.

Undoing a restore is another restore: the owner chooses the last snapshot and types the recovery key it was made under.

**Options rejected.**

- Deleting the prior generation and the earlier backups with nothing kept: the restore of a wrong backup could not be undone.
- Keeping the prior generation until the first new backup is acknowledged, or for a fixed time: its key file would stay readable beside its database.
- Requiring the copy in the owner's folder before the commit: a held or damaged vault would stay closed for as long as the folder cannot be written.

**Stated limits.**

- Deletion is not a secure erase: root or a local APFS snapshot can still hold the prior generation and its key file. If the verification of point 8 fails, both stay on disk until the owner's yes (amendment of 2026-12-27 on a restore whose commit cannot be made durable, rule 3).
- For 30 days after a restore, and longer for any copy that survives elsewhere, the earlier recovery key opens the ordinary earlier backups. A first backup or a last snapshot that waits for the owner's yes stays on this Mac with no time limit, and the recovery key of its time opens it (PRD PD-172). Any program of the owner account can read those files, so a person who has that key and such a program can read the values in them. An owner who restores because the earlier key was seen by someone else has to change the secrets themselves.
- If the vault in force does not open, there is no last snapshot, and a change that is in no backup is lost, unless that vault, which stays until the owner's yes, opens later.
- If the restore goes on without a copy in the owner's folder, the loss of this Mac loses the restored vault's changes until a copy exists.
- That the commit order holds across a real power cut is UNVERIFIED (RISK_REGISTER R-63).

**Security implications.** No guard is loosened: the write hold and the confirmations only add refusals, and only a root step with the recovery key can run a restore (item 19). No security claim is added.

**Evidence.**

- `rename(2)` guarantees that an instance of the new name always exists, also when the system crashes during the call. VERIFIED (man page, macOS 27.0.1, 2026-12-22).
- `unlink(2)` delays the removal of a file until every open reference to it is closed, so the core closes the prior generation before it deletes it. VERIFIED (man page, macOS 27.0.1, 2026-12-22).
- `F_FULLFSYNC` asks the drive to flush its buffers and is implemented on APFS. VERIFIED (`man 2 fcntl`, macOS 27.0.1, 2026-12-22).

**Consequences.** Tests cover a wrong recovery key, a full disk before the hold and during the build, a cancel and a disconnect in each point, a crash before and after the commit, a restore from `held` with the owner's folder unwritable, a restore from the backup directory alone, an undo from the last snapshot, a second restore within the 30 days, and the deletion after them.

**Revisit conditions.** 0.2 replaces the key file with the Secure Enclave wraps; the 30 days and the hold are then reviewed with the restore screens.

## Amendment (2026-12-22): the mark follows the record kind (Proposed)

Proposed, pending PRD OQ-174; it takes effect only when maintainers accept it. It applies to 0.1 only, except that the record type stays after it (Consequences), and adds to items 10, 26 and 28; where it differs from them, this section holds.

**Context.** Item 10 fixes the mark of an API key and of a website password, but does not say who sets a mark or what happens when none is given. It also lets a visible value go to a tool that reads it from an environment variable, while a token such as `GITHUB_TOKEN` is an API key and so always blind. The same token can be sent by the courier in one header or read by a program from its environment.

**Decision.**

1. **The kind sets the mark.** The core derives the mark from the record's kind when the record is saved. The saver, an agent or the owner, chooses the kind and never the mark. The kind, like the mark, never changes.

   | Kind | Mark | Use in 0.1 |
   |---|---|---|
   | `api_key` | Blind, always | The courier only, at the host fixed at save |
   | `login` | Visible to agent, always | Returned, `reveal`, `kexat run` |
   | `environment_value` (new) | Visible to agent, always | Returned, `reveal`, `kexat run`; never the courier |

   These are the only kinds of a 0.1 record that carry a mark. The Remote Login rule of item 10 applies to an `environment_value` as it does to a website password: its return, `reveal` and `kexat run` are refused to a request whose audit session is not the console session.

2. **No default.** The core refuses with `invalid_request` a save that names no kind or an unknown kind, and any request that carries a mark.
3. **Environment tokens.**
   - `environment_value` is for a value that a program must read itself: a token for `gh`, a key that signs requests, a database password. A token that the courier can send in its one recorded header is saved as `api_key`.
   - If a service is needed both ways, two separate tokens are used, one of each kind. Kexat does not detect one token saved under both kinds, and its blind record then protects nothing, because agents can read the other copy.
   - The place of an `environment_value` record serves only to find it and is never a courier destination. An `environment_value` does not count as covering a host when a courier request is matched by host alone (item 24).
4. **Warning before the value is entered.** Before `kexat` reads a value from the no-echo prompt or from standard input, for a new record or for a new value of an existing one, and the record is visible to agent, it prints the record's name, place and kind and states that every agent can read the value. The name and the place are marked as untrusted text, since an agent may have written them, and follow the display rule of item 26: control and bidirectional characters stripped, widths capped. The statement is fixed text on a line of its own after them. At the prompt the owner can stop before typing. For an `environment_value` it also advises a separate token with the narrowest scope and an expiry date. Stated limit: a request that does not come through the `kexat` command, for example over MCP, shows the owner no warning.
5. **Import.** A row that looks like an API key under item 26 is saved as `api_key`, with no override. Every other row that import can save is saved as `login`. Import never creates an `environment_value`. A custom field is imported only as the value of an `api_key` record, when it is the one field that holds the key; no other custom field is imported. The checklist shows the kind beside the mark. Stated limit: a key kept in the password field of a website entry is not detected and is shown as visible; the owner leaves that row unchecked and saves the key by hand as `api_key`. A token that a program reads from its environment, such as `GITHUB_TOKEN`, is also left unchecked, and a new token is saved as `environment_value`.
6. **TOTP.** A TOTP seed has no mark of its own and is never returned, whatever the mark of its record (PD-109). Its current code follows the rule for a visible value, the Remote Login rule of item 10 included.

**Evidence.**

- VERIFIED 2026-12-22: `gh` takes its token from the environment variables `GH_TOKEN` and `GITHUB_TOKEN` (GitHub CLI manual, "gh environment", https://cli.github.com/manual/gh_help_environment).
- VERIFIED 2026-12-22: the GitHub REST API at `api.github.com` takes a personal access token in the `Authorization` header (GitHub Docs, https://docs.github.com/en/rest/authentication/authenticating-to-the-rest-api).
- UNVERIFIED: whether another program can read a child's environment (TM/SP-27).

**Options considered.**

- Every token always blind: rejected, because a token for a tool that reads it from its environment would then have no correct place: it would stay outside Kexat or be saved as a website login.
- A mark chosen by the saver for any kind: rejected, because an API key could then be saved visible.
- Such a token stored as a website login: rejected, because the record would misstate what it holds.

**Security implications.** The rule that API keys are always blind (OQ-122) now reads as a rule on records of kind `api_key`. A blind record cannot become visible: its kind is fixed and its value is never returned. Hand-over stays refused for blind records with no switch, and the courier's rules do not change. Stated limits: Kexat does not detect a key saved under a visible kind, and such a key has no blind protection; every agent, and any program of the owner's account, can read an `environment_value`.

**Consequences.** The closed set of record types in ADR 0051 gains one value, by an amendment there. The value stays in the set after 0.1, and the migration to 0.2 keeps every such record with all its versions. No type is removed.

**Revisit conditions.** The base-URL gateway of ADR 0021 or a database pathway under ADR 0053 is built, so that such tools no longer need the value.

## Amendment (2026-12-22): import only usable records, and an honest offer to delete (Proposed)

Proposed, pending PRD OQ-143; it takes effect only when maintainers accept it. It applies to 0.1 only and changes items 3, 9, 10, 14, 26 and 27; the text above stays as written, and where it differs from this section, this section holds.

**Context.** In 0.1 a blind value is never returned to an agent or to the owner (items 10 and 28), and a record's host and injected header are fixed at save (item 9). A blind record saved with no exact host or no injected header can therefore never be used, read or corrected in 0.1. Item 26 saves every secure note blind and does not ask for the header of an imported API key. PD-12 and FR-45 import cards, notes and identities at Never and visible only to the owner, and 0.1 has neither (items 3 and 4). Item 14 offers to delete the export file without naming what was left out.

**Decision.**

1. **What a blind record needs.**
   - The core refuses to save a blind record, by a create or by an import, unless it has an exact `https` host and an injected header name and prefix that pass the injected header allowlist and prefix rule of ADR 0020 (amendment of 2026-12-07), its reviewed vendor list included. Names are compared without regard to ASCII case. The prefix may be empty.
   - The refusal is a typed error, and in an import it refuses the whole import.
   - The courier's check at send (item 27) stays and applies the same rule. For this rule only, the statements of item 27, of the ADR 0057 amendment of 2026-12-21 and of the ADR 0016 amendment of 2026-12-22 (Decision 4) that it is not checked at record save, and that of item 27 that it runs once, in the courier, no longer hold.
   - The check covers form only: Kexat cannot tell whether the service accepts the host or the header.
   - An authenticator seed is outside this rule, since its use is the current code (item 11).
2. **What import creates.**
   - Import creates records only from login rows and API-key rows. A row that looks like an API key under item 26 is saved as `api_key`, with no override. Every other row that import can save is saved as `login`. Import never creates an `environment_value` (the kind proposed under PRD OQ-174). A custom field is imported only as the value of an `api_key` record, when it is the one field that holds the key; no other custom field is imported.
   - Secure notes, cards, identities, SSH keys and every other item type, an unknown type included, are skipped. An unknown type is not an error, and malformed data still refuses the whole file (item 15). This replaces the saving of a note or secure-note type in item 26; its other tests for an API key stay.
   - PD-12, FR-45, EC-18, AC-30 and AC-49 do not apply in 0.1 and stay as written for the release that brings Never and owner-only records.
3. **The API-key step.**
   - An API-key row cannot be checked until the owner has confirmed or entered three things: the exact `https` host the key is sent to, the header name and the prefix.
   - Kexat shows the host found in the file and states that a service's API often has a different host from its website. It may suggest `Authorization` with the prefix `Bearer ` and never applies a suggestion without the owner's confirmation.
   - If the row does not show which single field holds the key, a custom field included, the owner picks it.
   - What the owner enters is part of the set shown and of its hash (item 26). The fingerprint is computed from the row as exported, before these entries.
4. **A row imported before.**
   - A row whose fingerprint matches a record made by an earlier import keeps that record's host, header, prefix and mark. For an API-key row the checklist shows the host, header and prefix of that record, and the row cannot be checked until the owner has confirmed them, because an agent can send an import too (amendment pending PRD OQ-168). If they are wrong, the owner leaves the row unchecked and saves the key by hand as a new record.
   - For a login row the core compares the exact host in the file with the host of the matched record before it compares any value. If they differ, or the row has no exact host, the row is a conflict: the checklist shows both hosts, the row is unchecked, and it is never added as a version. Otherwise a record that an agent imported earlier with the same export item id could make the owner's password usable at a host the agent chose. The owner saves such a login by hand as a new record.
   - If the row is now an API-key row and the record is not an API key, or the reverse, it is a conflict, shown unchecked, and is never added as a version.
   - Only records that are not deleted count for this match. A row whose earlier record was deleted is offered as a new record, so it is never reported as already held. If that deleted record is restored later, a row that matches both records is a conflict, shown unchecked.
   - A wrong host or header is corrected by saving the key again as a new record and deleting the old one.
5. **Parts left out.**
   - From a login row Kexat takes the name, the host, the username, the password and the authenticator seed. A seed whose algorithm, digits, period or length is outside the 0.1 set is left out, the login is imported without it, and the checklist says so (PRD OQ-142 (b)).
   - From an API-key row it takes the name and the one field that holds the key, with the host, header and prefix of step 3.
   - Everything else is left out: notes, other custom fields, further web addresses, passkeys, password history, attachments and, for an API-key row, the username, any website password that is not the key, and any authenticator seed.
   - If a login row has more than one exact `https` host, the first in the file is used and shown.
6. **What the owner sees before Import.**
   - The checklist lists each skipped item by name and type, marks each row that has parts left out with the kinds of those parts, and shows the counts, never the values. The display rules of item 26 apply.
   - For a format that does not carry some items or parts, the checklist says that Kexat cannot list them.
   - `kexat` never sends a skipped item or a left-out part to the core, and never stores or logs it.
7. **The offer to delete.** The offer comes only after the commit. Before it, Kexat prints:
   - from what the core committed: how many items were imported and how many of these are API keys;
   - from the parsed file: how many were not imported, grouped by reason, with rows left unchecked and conflicts included; how many were skipped because Kexat already holds the same value; and how many imported items had parts left out.

   It then states that these items and parts were not saved from this file; that Kexat never shows an API key or an authenticator seed again, so the owner should keep them in the password manager too; that the owner should check that everything listed is still there; that a deleted file does not go to the Trash, while a backup such as Time Machine may still hold a copy; and that programs running as the owner can read the file until it is deleted. The default answer keeps the file. With standard input the same summary is printed and there is still no offer.

Example, with illustrative counts:

    Imported 41 of 58 items, 6 of them API keys.
    Not imported: 17 (9 secure notes, 2 cards, 6 left unchecked).
    Imported with parts left out: 5.
    These were not saved from this file. Check that they are still in your password manager.
    Kexat never shows an API key or an authenticator seed again. Keep those in your password manager too.
    A deleted file does not go to the Trash. A backup such as Time Machine may still hold a copy.
    Until it is deleted, programs running as you can read it.
    Delete the export file? [y/N]

**Options considered.**

- Import notes and cards as visible to agent: rejected, because every agent could read them.
- Import notes blind with a warning: rejected, because nobody could use or read them in 0.1.
- Refuse a file that holds any such item: rejected, because most exports hold some, and the logins could then not be imported.
- Never offer to delete the file: rejected, because the plaintext would stay on disk (risk R-110).

**Security implications.** No guard is loosened: API keys stay blind with no override, a key never becomes a version of a visible record, the host stays fixed at save, and the header rule is checked once more than before. The core compares two length-capped fields with a fixed rule and parses no agent request header. Stated limit, a 0.1 exception to PD-10: the core cannot tell an import the owner started from one an agent sends (item 4), so an agent that sends an import row with the fingerprint of a record made by an earlier import learns that this record exists, its host, whether it holds the value sent (for a login, only when the host sent is the same), and, for an API-key row, the record's header and prefix. A row that collides with a record no import made is shown as a conflict (item 26), so the agent then learns that a record for that host and username exists. It learns no value and no username it did not send. The number of such guesses is limited by the amendment pending PRD OQ-168.

**Evidence.**

- VERIFIED 2026-12-22: Bitwarden's JSON export has secure note, card and identity types besides logins (https://bitwarden.com/help/condition-bitwarden-import/).
- VERIFIED in source 2026-12-22: a passkey sits inside a login in that export (bitwarden/clients, `login.export.ts`). The fields of a real export are UNVERIFIED until SA/S-13.
- VERIFIED 2026-12-22: 1Password's CSV export holds only Login and Password items and omits custom fields (https://support.1password.com/export/).
- VERIFIED 2026-12-22: GitHub's REST API is served from `api.github.com`, not from the website host (https://docs.github.com/en/rest/using-the-rest-api/getting-started-with-the-rest-api).
- VERIFIED 2026-12-22: `unlink` removes the directory entry and does not place the file in the Trash (macOS manual page unlink(2), and a test on macOS 27).

**Consequences and accepted compromises.**

- Skipped items and left-out parts stay only in the owner's password manager (PD-49), and a key kept in a note is added by hand.
- The owner confirms the host and header of each API key.
- A login that item 26 treats as an API key and that has no header is not imported.
- A key whose header is outside the ADR 0020 allowlist, that goes in the web address or that signs requests cannot be saved as an API key.
- A key saved with a host or header the service does not accept is unusable and unreadable, and is saved again from the owner's own copy.
- The counts describe the export file, not the whole password manager.

**Revisit conditions.** 0.2 gives the owner a way to read a stored value, or a later release adds a use for notes.

## Amendment (2026-12-23): the injected header rule is checked at save and at send (Proposed)

Proposed 2026-12-23. Its check at save overlaps Decision 1 of the amendment pending PRD OQ-143, which covers a blind record saved by a create as well as by an import, so it falls under the maintainer-approval cases of AGENTS.md section 8 and is decided by maintainers with that question, not as an engineering matter; it takes effect only when accepted. It applies to 0.1 only and changes item 27; the text above stays as written, and where it differs from this section, this section holds. Its ruling and that on PRD OQ-143 are given together, so the records give one answer on the check at save.

**Context.** Item 27 says that the injected header rule of SA 4.9.1 is not checked at record save and runs once, in the courier. The amendment pending PRD OQ-143 (Decision 1) adds a check at save for a blind record. The records therefore give two answers until that question is ruled. As item 27 stands, a record whose header name or prefix breaks the rule is saved, every `http_request` that uses it is then refused with `forbidden_request`, and in 0.1 that header can never be corrected (item 9) nor the value read (item 10). SA 4.9.1 already applies the rule to `create_secret` in 0.2.

**Decision.**

1. **At save.** When `create_secret` saves a record that carries an injected header name and prefix, the core checks both against the injected header rule of SA 4.9.1, with the injected header allowlist and the reviewed vendor list of ADR 0020 (amendment of 2026-12-07, and the amendment of 2026-12-22 on header names), besides the check of their lengths and of valid UTF-8 (ADR 0016 amendment of 2026-12-22, Decision 4). Names are compared without regard to ASCII case. The prefix may be empty. A `create_secret` whose header name or prefix breaks the rule saves nothing and is refused with `invalid_request`. An import is outside this amendment: under item 26 an imported record carries no injected header, and the amendment pending PRD OQ-143 sets its own check at save.
2. **At send.** The courier's writer still checks the same rule on every job, before it opens a connection, and that check is the one relied on: the save check adds a guard and replaces none.
3. **What no longer holds.** For this rule only, the statements of item 27, of the ADR 0057 amendment of 2026-12-21, of the ADR 0016 amendment of 2026-12-22 (Decision 4) and of the ADR 0020 amendment of 2026-12-22 on older ADRs read for release 0.1 that it is not checked at record save, those of item 27, of the ADR 0057 amendment of 2026-12-21 and of the ADR 0004 and ADR 0050 amendments of 2026-12-21 that it runs once, in the courier, or at send time only, and that of the ADR 0020 amendment of 2026-12-22 on older ADRs read for release 0.1 that the writer alone checks it, no longer hold. The other checks of item 27, the path and query grammar, the dropped-header list and the header names and values, stay with the courier's writer at send time only.
4. **Unchanged.** The core's check of the recorded name and prefix against their frame caps before it writes a `send` job (ADR 0060 section 4) stays as it is.
5. The check covers form only: Kexat cannot tell whether the service accepts the header.

**Options considered.**

- Check at send only, as item 27 says: rejected, because a broken record is saved and can be neither used nor corrected in 0.1.
- Check at save only: rejected, because the courier would then rely on the core for a rule of its own (AGENTS.md section 3 rule 3).
- Check at save and at send (chosen).

**Security implications.** No guard is loosened: the courier's check at send stays as it is, and the save check adds a refusal. The core compares two length-capped fields of the record with a fixed rule and parses no agent request header and not the path and query, so no parser of agent-supplied structured data runs in the core (AGENTS.md section 7.3). The refusal depends only on the bytes the caller sent, reads no vault content and is outside the PD-10 set. No SEC 11 claim changes.

**Evidence.** VERIFIED (repository, 2026-12-23): item 27; the amendment pending PRD OQ-143, Decision 1; the injected header rule and its scope in SA 4.9.1; the ADR 0016 amendment of 2026-12-22, Decision 4; ADR 0060 section 4.

**Consequences and accepted compromises.**

- A caller learns at save, not at first use, that a header name or prefix is outside the rule.
- The rule is written in two programs, the core and the courier, which ship in one build. One set of test cases drives both (TESTING_STRATEGY section 6.8), so a difference between them fails a test.

**Revisit conditions.** PRD OQ-143 is ruled; the injected header rule of SA 4.9.1 changes; a later release brings `set_injection`.

## Amendment (2026-12-22): acceptance criteria for 0.1 (Proposed)

Proposed, pending PRD OQ-144; it takes effect only when maintainers accept it. It changes no item of the Decision and no guard.

**Context.** PRD section 17 was written for the release with the Mac app and Touch ID, which is now 0.2. Some of its criteria demand what items 2 to 6, 14 and 19 changed: AC-42 requires Touch ID after every start, and AC-30 refuses the plain export files that 0.1 reads. Several items of this ADR have no criterion at all.

**Decision.**

- **New criteria.** AC-71 to AC-96 of PRD section 17, "Release 0.1", are the acceptance criteria written for 0.1. A 0.1 release needs every one of them, and every older criterion that the table below lists as applying.
- **Old criteria.** AC-01 to AC-70 stay as written for 0.2. None is edited or removed.
- **Parts that do not exist.** In an older criterion that applies, a clause about the Mac app, Touch ID, a popup, the Seal, Ask or Never is not tested in 0.1. Every other clause is.
- **Claims.** A 0.1 security claim whose condition names a replaced criterion takes the criterion that replaces it. For the `kexat run` claim of SEC 11.3.1 that is AC-74 in place of AC-19.
- **Setup time.** 0.1 claims no setup time. NFR-01 and AC-28 time the agent's part of a setup that ends in the Kexat window; in 0.1 the owner runs setup in a terminal (item 20), and no record gives a basis for another number.
- **Import.** AC-30 and AC-49 are replaced in 0.1 by AC-80 and AC-81. Import creates records only from logins and API keys, and lists cards, notes, identities, SSH keys and passkeys as not imported (PRD OQ-143).
- **Signup.** Website signup is later, but the refusal of PD-73 is kept where 0.1 can hold it: a create that has Kexat generate the password for a site and username that a Free record already holds is refused (AC-85). The Never part and the pending record of AC-64 need parts that 0.1 does not have.
- **Numbers.** Storage and import numbers in AC-77 and AC-81 are final after SA/S-23, and the courier numbers of AC-68 come from SA/S-12.

| Effect in 0.1 | Criteria |
|---|---|
| Apply | AC-02, AC-03, AC-15, AC-16, AC-17, AC-34, AC-35, AC-37, AC-38, AC-57, AC-58, AC-59, AC-65 (the password generator, items 10 and 12), AC-68 |
| Apply, read for 0.1 | AC-24 (the owner sees in the log that the record changed, and the earlier version can be restored; a blind value is never shown); AC-25 (the event kinds 0.1 has); AC-33 ("guard level and label" is the mark); AC-36 (AC-02 and AC-15 only); AC-40 (the log part); AC-48 (a look-up returns only the fields the amendments of this ADR name, and an unknown `ref`, a deleted `ref` and an empty place get the same answer; the Never clause is 0.2); AC-55 ("the app" is the package); AC-56 (the vault key file included); AC-61 (through `kexat doctor`, AC-96); AC-67 (the restart of the core) |
| Replaced | AC-42 by AC-71; AC-23, AC-26 and AC-50 by AC-72; AC-13 and AC-14 by AC-73; AC-19, AC-51 and AC-70 by AC-74; AC-52 by AC-76 (history) and AC-77 (limits); AC-27 and AC-31 by AC-78; AC-29 and AC-54 by AC-79; AC-30 and AC-49 by AC-80 and AC-81; AC-32 by AC-82; AC-60 by AC-83; AC-64 by AC-85 (the Free part) |
| Wait for 0.2 | AC-01, AC-04 to AC-12, AC-28, AC-39, AC-41, AC-43, AC-44, AC-45, AC-53, AC-62, AC-63 |
| Later | AC-18, AC-20, AC-21, AC-22, AC-46, AC-47, AC-66, AC-69 |

**Options considered.**

- A map with no new criteria: rejected, because nothing would then test the automatic unlock, agent writes, the terminal import or the root steps.
- Rewriting AC-01 to AC-70 for 0.1: rejected, because the 0.2 criteria would be lost.
- A setup time for 0.1: rejected, because no measurement or record supports one.

**Evidence.** VERIFIED 2026-12-22 against PRD section 17: AC-70 is the highest criterion in use. UNVERIFIED until the spikes run: that each new criterion passes on macOS 15, 26 and 27.

**Security implications.** No guard is loosened and no security claim is added.

**Consequences.** Criteria that state rules still open in PRD section 21 (OQ-143, OQ-146, OQ-149, OQ-150, OQ-152, OQ-157 to OQ-162, OQ-165, OQ-167 to OQ-171, OQ-173 and OQ-174) follow the ruling on that question; if a ruling differs, the criterion changes in the same pull request.

**Revisit conditions.** 0.2 planning starts, or a part listed as absent is added to 0.1.

## Amendment (2026-12-22): what an open spike row blocks (Proposed)

Proposed, pending PRD OQ-145; it takes effect only when maintainers accept it. It completes the "Guest version" ruling of 2026-12-21 (item 18, OQ-130). No pass criterion changes.

**Context.** That ruling keeps a spike row open when it was run on a guest older than the macOS version the row names. It does not say what an open row blocks, and IMPLEMENTATION_PLAN 2.1 has no such outcome. The one row affected today is F3/S3 (alias TM/SP-01), which names macOS 27.3. The rows that name macOS 15, 26 and 27, SA/S-10 included, name no version newer than the project's Mac runs.

**Decision.**

- **An open row is not a pass.** An open Gate row blocks everything that a row not yet run blocks: the work it gates, the milestone entry and exit criteria that need it resolved, the release, and every claim that depends on it.
- **A result on an older guest is recorded and opens no gate.** If any pass criterion fails there, the row has failed, and its fallback or stop applies at once, without waiting for the named version.
- **Named version.** A row that names a point release is met on that release or on a later release of the same major version that still has the feature the row tests. The report records the exact version and build.

**Options considered.**

- Starting the build while the row is open: rejected, because the vault layout and the key file would then rest on an unproven base.
- Holding back only the claim: rejected, because 0.1 could then ship without the check that the "Open check on the key file" ruling requires.

**Evidence.** macOS 27.3 was released on 2026-12-14 and 27.3.1 on 2026-12-21: VERIFIED (support.apple.com/en-us/100100, 2026-12-22). The System & App Protection Override setting that F3/S3 tests is introduced in 27.3, so an older guest cannot run that part: VERIFIED (Apple, macOS 27.3 release notes, 2026-12-22). Whether a Mac on 27.0.1 can make a 27.3 or later guest is UNVERIFIED.

**Consequences.** The 0.1 build waits until F3/S3 is resolved on macOS 27.3 or a later macOS 27 release. If the project's Mac cannot make such a guest, the owner updates the Mac first.

**Security implications.** No guard is loosened and no security claim is added.

## Amendment (2026-12-22): 0.1 versions of the gates that name parts 0.1 does not have (Proposed)

Proposed, pending PRD OQ-146; it takes effect only when maintainers accept it. It amends item 18 and the build gate ruling (OQ-129, PD-108 (c)) for 0.1 only.

**Context.** Item 18 keeps fourteen rows as 0.1 gates with their criteria unchanged, by name or by its rule that a gate that guards work 0.1 still builds stays a gate. Each has at least one cell that needs a part 0.1 does not have or that states a property 0.1 does not claim, so 0.1 cannot pass the row as written. Item 18 already solves this for SA/S-10, F3/S7, SA/S-5 and F5/SP-8 with the new rows SA/S-12 to SA/S-15.

**Decision.**

- **The source rows are not split or softened.** Each row in the first column below stays as written and gates 0.2 only. For 0.1 its place is taken by the new row beside it, which runs in a disposable guest and gates the same work.
- **What a new row keeps.** Every method step and pass criterion of its source row, word for word, except the cells the table leaves out. The new row names each cell left out and the reason. No other cell is left out without an amendment of this ADR.
- **Why a cell may be left out.** Only because it needs a part absent from 0.1 (the app, Touch ID or the Secure Enclave, the device slot, approvals and grants, the Seal, the owner's lock, the Ask and Never levels, the parser helper, SSH signing, the browser bridge, recovery key re-issue), or because it states a property that 0.1 records it does not have (item 2: a copy of the vault's files opens on any Mac).
- **Two rows keep their ids.** For 0.1, TM/SP-23 runs without the app, and the design review F5/SP-11 covers its inputs without slot D and the approval statement. Both parts come back before 0.2. Everything else in the two rows stands.
- **Change of actor.** Where another part of 0.1 does a step that the source row gives to the app, the new row names that part, and the criterion does not change.
- **Open decisions.** A cell that depends on a 0.1 decision still open when the row is written stays in the row. The row does not pass before that decision is accepted and the cell is met.

| Source row | 0.1 row | Left out in 0.1 | Actor changed in 0.1 |
|---|---|---|---|
| F3/S1 | SA/S-16 | The helper's role account and daemon; the bridge host and its manifest | The `kexat` LaunchAgent (item 21) runs in the owner session, in place of the app |
| F3/S5 | SA/S-17 | Failing Secure Enclave key access; renaming or replacing the app bundle; the native messaging manifest | None |
| F3/S15 | SA/S-18 | None | `kexat update` (item 23) sends the package, and the owner opens the core's copy, in place of the app |
| TM/SP-26 | SA/S-19 | No approval against a stale anchor | None |
| F3/S2 | SA/S-20 | A copied vault fails closed into restore and never unlocks with the old device slot | None |
| F2/S-2 | SA/S-21 | SSH signing; the website and signup fills and the bridge host; the helper; the owner's lock | The core's automatic unlock (item 2), in place of the Touch ID unlock |
| F5/SP-4 | SA/S-22 | Descriptor passing between the core and the app | The `kexat` copier writes to each destination; the root `kexat` process reads the file back for the setup check and for `verify_backup` |
| F5/SP-3 | SA/S-23 | The Seal cells; the re-issue cells | Create requests with a password that Kexat generates (item 10), in place of the signup tool |
| SA/S-7 | SA/S-24 | Recovery key re-issue; slot rotation; the guard-level raise; the owner's lock; the Seal; `end_grants_and_sessions`; the words "without a fourth Touch ID request" | The virtual machine hard stop is at the `CURRENT` rename, in place of the slot rename |
| F5/SP-2 | SA/S-25 | The probes of a Never place against an empty place | None |
| F2/S-1 | SA/S-26 | The ssh-agent parser and its interoperation and refusal cases; password-protected Bitwarden import; the bridge host's frames | Each parser of item 12 runs where item 12 puts it, in the core or in the `kexat` process, in place of the helper |
| F3/S9 | SA/S-27 | The bound login through `/usr/bin/ssh` | The socket is `run/agent.sock`, in place of `run/ssh/agent.sock` |
| QA/S-2 | SA/S-28 | The runs against the sandboxed helper over its real pipe | None |
| F5/SP-7 | SA/S-29 | Recovery key re-issue as a separate operation | The new keys come from the restore (PD-110); on an older database the owner's one choice is the root step `restore`, since `accept_older_vault` is absent (item 19) |

- **Added to SA/S-26.** The other core parsers that item 12 sends to the F2/S-1 fuzz gate are part of this row: the ustar framing reader, the decoder of `manifest.json`, `segment.json` and `delta.json`, the decoder of `kexat` requests, the decoder of the supersession marker body (PRD OQ-139 (c)) and the decoder of the TOTP seed record. The import parser stays with SA/S-13.
- **Added to SA/S-22.** The hand-off is the core-owned backup directory proposed under PRD OQ-165, which the owner account can read and not change; no descriptor is passed. The row runs against iCloud Drive, Dropbox and an external drive with a 100 MB file and shows that the core cannot write either cloud folder. As in the source row, every folder prompt, and what a process of the owner account can do to the copier and the files, is recorded, for all three destinations. SA/S-14 has cases on the same two points (PRD OQ-165); they do not replace these.
- **Added to SA/S-23.** The row also measures and sets the numbers of item 22: the daily byte budget, the ceiling C, the daily log byte cap, the free-disk floor and the import limits (PRD OQ-165 and OQ-168). It shows that C, less what is reserved for import, divided by the daily budget is at least 365 days, and that 32 snapshots of C fit the stated cloud footprint and the core's own backup directory.
- **Added to SA/S-24.** The staged import of item 26 is one of the operations: the core is killed after the opening message, between chunks, and before and after the final commit. After each restart the unfinished stage is gone, and the vault holds either none or all of the import's records.
- **Added to SA/S-29.** After a restore, backup files of the earlier epoch are still present before 30 days and are deleted after them, as PRD OQ-173 proposes.
- **New row SA/S-30 (Gate, guest): the three request checks of item 27.** No source row tests them. The courier's writer is given, one at a time: a path with a `\`, a `#`, a raw `@` before the first `/`, a `/../`, and `%2f` and `%2F` in the first segment; each name on the dropped-header list of SA 4.9.1, also in mixed case; and an injected header name or prefix that breaks the rule of ADR 0020 (amendment of 2026-12-07), its reviewed vendor list included. Pass: each is refused with a typed error, with 0 connections opened and 0 bytes sent. It gates the courier work of M4 and has no fallback.
- **No age child in 0.1.** The fallback of F5/SP-6 runs the reference binary under the helper account (TM/SP-29), and 0.1 has no such account (item 12). For 0.1, F5/SP-6 therefore has no fallback: if it fails, the work stops and the question goes to PRD section 21. TM/SP-29 gates 0.2 only.
- **References.** For 0.1, a reference in this ADR or in PD-108 to a source row as a gate means its 0.1 row. This covers items 12, 13, 18 and 22, the build gate ruling and the revisit conditions; the JSON decoder of item 13 is part of SA/S-26, and the import parser of item 15 stays with SA/S-13. A failed 0.1 row has the fallback of its source row and no other, with one exception: SA/S-18 does not inherit the hand check as a fallback (PRD OQ-162).
- **Rows that need both root and Touch ID.** F3/S5, TM/SP-26, F3/S2 and F2/S-2 no longer wait on PRD OQ-106 for 0.1, because their 0.1 rows need no Touch ID and no Secure Enclave. How the source rows run stays open in OQ-106 for 0.2.

**Security and operational implications.** No guard is loosened and no security claim is added. 0.1 is not tested for what the third column leaves out, and makes no claim that rests on it. The 0.2 bar is unchanged. SA/S-16 to SA/S-30 are new permanent IDs.

**Options considered.**

- Editing the source rows for 0.1: rejected, because it softens a pass criterion and loses the 0.2 test.
- Marking cells as not applicable in each spike report: rejected, because the person who runs the spike would then set the bar.

**Evidence.** VERIFIED 2026-12-22 against IMPLEMENTATION_PLAN sections 2.3 to 2.5: the cells named above are in the source rows, and SA/S-15 is the highest SA/S number in use. No spike has run, so every result is UNVERIFIED.

**Revisit conditions.** 0.2 planning starts: each source row gates 0.2 as written, and the maintainers rule on OQ-106 first. A part listed as absent is added to 0.1: its cells return to the 0.1 row in the same change.

## Amendment (2026-12-22): release gates and test environment for 0.1 (Proposed)

Proposed, pending PRD OQ-147; it takes effect only when maintainers accept it. It applies to 0.1 only. It removes no guard and changes no item of the Decision, except that the criteria of QA/S-1, which item 18 keeps unchanged, become stricter as stated below.

**Context.** TESTING_STRATEGY requires every release gate to pass, and some gates test parts that 0.1 does not have, such as the Seal (RG-02) and an Ask approval (the pull request smoke run). No test machine is required to have FileVault on, and 0.1 refuses to install without it (item 2).

**Decision.**

- **A 0.1 column.** The cadence table (TESTING_STRATEGY section 2) and the gate table (section 9) get a 0.1 column with the values below, and the reduced lists become a new section 9.1. The existing columns stay as written for 0.2.
- **What may be left out.** A check is "0.2 or later" only when what it tests does not exist in 0.1. A check whose subject exists in part keeps that part.
- **Where work moved.** A check that names the parser helper, the app or the slot file for work that 0.1 does elsewhere runs against the part that does that work in 0.1.
- **Nothing else changes.** No threshold, duration, coverage floor or "not waivable" mark changes, except that FI-04 and FI-05 follow the disk and backup rules of item 22 and PRD OQ-165.
- **Acceptance criteria.** The criteria that count for a 0.1 release are those of PRD OQ-144. Each of AC-71 to AC-96 gets a decisive tier in TESTING_STRATEGY section 4 before M1 entry. No tier may be T3 for the reason of Touch ID alone, since 0.1 has none.
- **No skip path.** No build has a switch, option, environment variable or test path that skips or fakes the FileVault check or the automatic login check (ADR 0036, RG-10). The harness sets up these states outside the product.

**Cadence.**

| Trigger | 0.1 (ADR 0059) |
|---|---|
| Every pull request | Applies. T2 smoke subset: install, setup, automatic open after a core restart, Free use, one blind courier use, one kill-at-step operation. Fuzz targets as the reduced lists |
| Nightly | Applies, over the reduced lists, with the disk-full and corruption matrices. The popup wait is 0.2 |
| Weekly | Applies, over the operations and fuzz targets of the reduced lists |
| Release candidate | Applies, with the gates below |
| After a macOS update | Applies. T3 canary: MS-01 (install only) and MS-06 as the reduced lists |

**Release gates.**

| ID | 0.1 (ADR 0059) |
|---|---|
| RG-01 | Applies, with both coverage floors. Grants and statement verification are 0.2 |
| RG-02 | Reduced list (below) |
| RG-03 | Reduced list (below) |
| RG-04 | Reduced list (below), plus FZ-17. Both 24-hour runs and zero crashes unchanged |
| RG-05 | Reduced list (below), plus TOTP |
| RG-06 | Reduced list (below) |
| RG-07 | Reduced list (below), plus the 0.1 compositions |
| RG-08 | Applies |
| RG-09 | Applies |
| RG-10 | Applies, and no switch, option, environment variable or test path skips or fakes the FileVault or automatic login check |
| RG-11 | Applies, over the 0.1 gate set of IMPLEMENTATION_PLAN section 2.8, new rows of this ADR and its amendments included |
| RG-12 | Applies, with fixtures of what 0.1 stores, including a deleted record and its history |
| RG-13 | Applies |
| RG-14 | Applies, with SEC 11.3 for 0.1. The forbidden terms stay in full |
| RG-15 | Applies |
| RG-16 | Applies, to the export of `kexat doctor` |
| RG-17 | Applies, less the bridge host and its manifest, plus the refused install with FileVault off |
| RG-18 | Reduced list (below) |
| RG-19 | Applies |

**Reduced list for RG-02, tier T2.**

| Family | In 0.1 | 0.2 or later |
|---|---|---|
| FI-01 operations | Setup, restore, writes during a staged operation, schema migration, backup snapshot and its copier, log segment close and supersession marker, install, update and uninstall, import, courier job in flight, and creating a record with a generated password | Recovery-key re-issue, slot D rotation, Secure Enclave key rotation, Seal, signup |
| Other FI rows of RG-02 | FI-03 with the key file in place of the slot file, FI-04 less app surfaces and with the disk and backup rules of item 22 and PRD OQ-165 in place of its own, FI-14 | FI-15, FI-16 |
| VF | VF-01 (user ID, socket face, declared build, protocol version), VF-02 to VF-06, VF-07 with the key file, VF-11 without a grant | VF-08, VF-10, VF-12; VF-09 stays void |
| DF, SC | As RG-05 and RG-06 below, plus SC-03, SC-04 and SC-07 | As below |
| IA | IA-01 with the key file, IA-02 (user ID admission; the owner socket accepts only euid 0), IA-04 for the sockets that exist, IA-05, IA-06 (install tree), IA-07 (`kexat`), IA-10, IA-13 for missing keys (with the key file missing or unusable, the only path to new keys is a restore from backup with the recovery key), IA-15 with the limits of items 6, 22 and 25, IA-16, IA-17 | IA-03, IA-08, IA-09, IA-11, IA-12, IA-13 for a fingerprint change and re-enrolment, IA-14, IA-18, IA-19 |
| WL | WL-06 (the Free part, against `create_secret` with a generated password), WL-07 (password rules floor), WL-08 (a generated password is saved and committed before it is returned) | The rest of WL-01 to WL-14 |
| SL | None | SL-01 to SL-08 |

FI rows outside RG-02 that run in the T2 suite for 0.1: FI-05, FI-06, FI-07, FI-11, FI-12, FI-17, FI-18, FI-19, FI-08 (retention, staleness and courier deadlines) and FI-20 (the record changes or is deleted while its request waits). FI-09 and FI-10 are 0.2. WL-20 runs its `create_secret` part.

**Rows in no list.** A test row of TESTING_STRATEGY that these lists do not name applies to 0.1 for the part whose subject exists in 0.1.

**Reduced list for RG-03, tier T3.** In 0.1: MS-01 (with the FileVault and automatic login refusals), MS-02 (display, type back and restore), MS-06 (the vault opens on its own after a restart and keeps serving after a logout and a sleep), MS-10, MS-11, MS-12 (what a migrated vault does is recorded, since a copy of the 0.1 files opens on any Mac), MS-14 (less the Ask and Never cells), MS-15, MS-16, MS-17 with the key file, MS-18 and MS-19. In each, steps that need the app, Touch ID or the extension are 0.2 or later. 0.2 or later: MS-03, MS-04, MS-05, MS-07, MS-08, MS-09, MS-13, MS-20. For 0.1 the Time Machine regression row REG-TM (F5/SP-9) also carries SA/S-31 (PRD OQ-163). PRD OQ-56 is unchanged.

**Reduced list for RG-04, fuzzing.** In 0.1: FZ-02, FZ-03, FZ-06 (Bitwarden JSON, 1Password CSV and generic CSV), FZ-07, FZ-09, FZ-10, FZ-11 with the key file and `.accounts`, FZ-13, FZ-14, FZ-16 (password rules), and the new FZ-17: the `otpauth` address and base32 seed that a TOTP save reads. 0.2 or later: FZ-01, FZ-04, FZ-05, FZ-08, FZ-15. FZ-12 stays day two.

**Reduced list for RG-05, differential.** In 0.1: DF-02, DF-03, DF-04, DF-05 (unencrypted export), DF-06, DF-08 for the compositions that 0.1 builds (K_val wrap, anchor MAC input, value record AAD, manifest, delta and segment MACs, name tags, supersession markers, log entry hash, policy digest, key schedule inputs, the 0.1 key file and the TOTP seed record), and TOTP against the vectors of RFC 6238 and an independent implementation. DF-08 comes from the ADR 0042 amendment of 2026-12-11, which is itself Proposed; RG-07 rests on it. 0.2 or later: DF-01, DF-07, and DF-08 for the slot D wrap and epoch rotation and the approval statement.

**Reduced list for RG-06, spill scans.** In 0.1: SC-01, SC-02, SC-05, SC-06, SC-08 (setup and restore), SC-09 (less the Seal), SC-10 (replies, log entries and errors after a generated password, a blind save and a TOTP code; a blind value appears in none, and a visible value only in the reply to the request that asked for it). 0.2 or later: the fill, signup and passkey parts of SC-10. The vault key file holds a key by design (item 2) and is the one allowed place for it.

**Reduced list for RG-07, cryptography review.** In 0.1: every composition of the row that 0.1 builds, plus the key file handling (item 2), the new recovery key made by a restore (PD-110) and the TOTP construction (item 11). 0.2: the nested slot D wrap and epoch rotation, and the approval statement and its consumption rules.

**Reduced list for RG-18, performance.** In 0.1: PB-01, PB-02 if the fallback engine is used, PB-04 (time only), PB-08, PB-09, PB-11 with the numbers of item 22, and PB-13 and PB-14 against SA/S-12 in place of SA/S-10. 0.2 or later: PB-03, PB-05, PB-06, PB-07, PB-10, PB-12. The time from core start to serving is recorded with no budget.

**Row FZ-17.** Target: the TOTP seed intake, an `otpauth` address and a base32 seed. Entry: the MCP and CLI save of a TOTP record, and the import. Hostile cases: over-cap length, duplicate and unknown parameters, bad percent encoding, wrong base32 padding and alphabet, and digits, period or algorithm outside the accepted set. It has the thresholds of every other fuzz row.

**QA/S-1, added criteria.** For 0.1 (ADR 0059 items 2 and 20) it can also: hold FileVault on and automatic login off, set before the package is installed; show the install refused with FileVault off, and setup stopped with automatic login on; restart with FileVault on and no person present, after which the vault opens on its own and serves a Free use; open a console session for the test owner without automatic login; and find a planted plaintext value, in a live file and in a deleted file, with the scan method of SC-01 while FileVault is on. The method used for each (for example `fdesetup authrestart`, or an unlock over SSH on macOS 26 or later) and the macOS version are recorded. The guest password is a generated throwaway value held by the test harness. A hosted runner that cannot meet a criterion does not run the jobs that need it; they run in the local guest. If neither can meet it, work that depends on it stops and the question goes to PRD section 21.

**Scan check.** Before each scan, the harness plants a plaintext canary in a live file and in a deleted file; a scan that does not find both is a broken scan, for example because FileVault encrypts the guest disk image.

**Options considered.**

- One general sentence that 0.1 skips what it does not have: rejected, because the person who runs a gate would then decide what counts.
- A separate test document for 0.1: rejected, because two lists would drift apart.

**Evidence.**

- VERIFIED 2026-12-22: Apple states that manual login is required when FileVault is on (https://support.apple.com/en-us/102316), which settles the point left UNVERIFIED in the Evidence section.
- VERIFIED 2026-12-22: the build of the GitHub-hosted macOS runner images turns automatic login on (https://github.com/actions/runner-images, `images/macos/scripts/build/configure-autologin.sh`).
- UNVERIFIED until QA/S-1 runs: whether FileVault can be turned on in a hosted runner or a local guest, and whether either restarts unattended with it on, by `fdesetup authrestart` or by an unlock over SSH.

**Security implications.** No guard is loosened and no security claim is added. 0.1 makes no claim that rests on a check marked "0.2 or later".

**Revisit conditions.** 0.2 planning starts, or a part listed as absent is added to 0.1.

## Amendment (2026-12-22): M1 entry items that name app-only parts (Proposed)

Proposed, pending PRD OQ-148; it takes effect only when maintainers accept it. It applies to 0.1 only.

**Context.** Milestone M1 (IMPLEMENTATION_PLAN section 7) requires some decisions and work for parts that 0.1 does not have: the Swift app and the Secure Enclave device slot (slot D). The 0.1 table (section 7.4) drops only F1/SP-14 and F1/SP-16, takes SA/S-12 instead of SA/S-10, and changes no other entry criterion. As written, 0.1 could not start before crates and rules for 0.2 are decided.

**Decision.** For 0.1:

- **These M1 items wait for 0.2:**
  - the ADR that names the slot D crate (P-256 key agreement and AES-GCM; RISK_REGISTER R-44);
  - the ADR that records the second `unsafe` site, `AppSecretBuffer` in the Swift app;
  - the app's `AppStatement`, the `kexat-statement` vectors shared with the app, and the F2/S-5 production check that the Swift app has no third-party package.
- **They return before 0.2.** Each is an entry condition of the first 0.2 milestone that builds the part it names, with its text unchanged.
- **Everything else in M1 stands,** as section 7.4 and the other amendments of this ADR change it: the cryptography design review (F5/SP-11), F5/SP-10, the F2/S-5 P0 part, the accepted runtime, HTTP and CBOR ADRs, the checks on dependencies and the harness of ADR 0047.
- **No second `unsafe` site in 0.1.** The terminal calls of item 13 stay in the one reviewed crate.
- **No spike criterion changes.**

**Options considered.**

- Deciding these items now: rejected, because nothing in 0.1 uses or tests them.
- Removing them: rejected, because 0.2 needs them.

**Evidence.** VERIFIED 2026-12-22 against IMPLEMENTATION_PLAN section 7 (M1) and section 7.4 (M1).

**Security implications.** No guard is loosened. The parts that these items protect are not built in 0.1.

**Revisit conditions.** 0.2 planning starts, or 0.1 gains a second `unsafe` site.

## Amendment (2026-12-22): the owner's view of the log, the state and notices in 0.1 (Proposed)

Proposed, pending PRD OQ-149; it takes effect only when maintainers accept it. It applies to 0.1 only and adds to items 19 to 21 and to Consequences. HA-04 applies to 0.1 unchanged; this amendment sets how it is met without the Kexat window.

**Decision.**

1. **Two read-only root steps.** `kexat status` and `kexat log` join the root steps of item 19 and the list of steps that the core serves on `run/owner.sock` in Consequences. The socket still serves only a peer with euid 0. Neither step changes a record, a setting or a limit.
2. **`kexat status`.**
   - It shows the state of the core and its reason, `degraded` and `held` included (SA 7.1); the last update check and its result; an available update (ADR 0041, item 23); the age of each backup copy; and the log size, with a warning above 256 MiB (ADR 0014).
   - It is served in every state and without the database (SA 4.2, `status_request`).
   - A field that cannot be read is shown as unknown, never as good. If the core does not answer, `kexat status` says so.
3. **`kexat log`.**
   - It shows the full audit log in pages, newest first, in `unlocked` and `held`, and in `degraded` where the database can still be read. Otherwise it says that the log cannot be read and gives the reason.
   - Agent-supplied text is marked as untrusted, and every displayed field follows the display rule of item 26: control and bidirectional characters stripped, widths capped.
   - No secret value is shown, because the log holds none.
4. **Notice line.**
   - While a notice is open, every `kexat` command-line and MCP reply carries one fixed line: "Kexat has a notice for the owner. If you are an agent, tell the owner this and do nothing else about it."
   - A notice is open while an update is available, while the newest valid manifest is older than 45 days, or while the core is `degraded` or `held` and no other fixed line shows that state.
   - The line is the same for every notice and every request, whatever the outcome of the request. It names no reason, command, file, checksum or address. The install guide tells the owner which step to run.
   - The core tells `kexat` only whether a notice is open, as one bit on each reply. No status message is added to the agent socket.
   - The fixed lines about backups (item 21 and the amendment for PRD OQ-165) and about a vault that is not in service (the amendment for PRD OQ-169) are separate. This amendment does not change them.
5. **Agents get no log and no status.** No agent command or MCP tool returns the audit log or the content of a notice. The reason for a state is not returned either, except where a fixed line named in rule 4 states it. An agent can still see its own session's refusals (SA 10).

**Options considered.**

- The log and the state readable without the administrator password: rejected, because every agent could then read what all the others did.
- The reason for the notice in the line: rejected, because the owner reads it with `kexat status`, and an agent might act on it.
- The 256 MiB log size as a notice: rejected, because 0.1 has no way to make the log smaller, so the line would stay on every reply and hide a later update notice.

**Security implications.** No guard is loosened. Stated limits:

- The owner learns of a notice only by seeing a `kexat` reply, by running `kexat status`, or when an agent passes the line on. An agent can withhold or imitate the line.
- The cached sudo credential of item 19 covers these two steps as well.
- A program that can read the owner's terminal can read what the steps show, and any program of the owner account can read output that the owner redirects to a file.

**Evidence.** VERIFIED (repository, 2026-12-22): SA 4.2 serves `status_request` on the owner socket in every state, and SA 10 gives the log and the state reason to the owner only through the Kexat window.

**Consequences.** Tests cover the refusal of both steps to a peer without euid 0, status without the database, the same line for every notice, and control characters in log text.

**Revisit conditions.** 0.2 brings the Kexat window back.

## Amendment (2026-12-22): the quiet phase added to the guards loosened in 0.1 (Proposed)

Proposed, pending PRD OQ-150; it takes effect only when maintainers accept it, together with the amendment of the same date to ADR 0039 on the quiet phase in the 0.1 terminal.

The list of guards that 0.1 loosens, under Requirements and constraints, gains one entry: the quiet phase of ADR 0039, which in 0.1 does not ask the owner to quit the macOS Terminal app that runs the flow. The quiet phase still asks the owner to quit every other program on its list.

## Amendment (2026-12-22): the diagnostics export in 0.1 (Proposed)

Proposed, pending PRD OQ-152; it takes effect only when maintainers accept it. PD-41, FR-51 and AC-61 apply to 0.1 unchanged: the export is opt-in, local, sent by hand, works with the core stopped and never contains a secret. This amendment sets its 0.1 form, which the items above do not name.

1. **Form.** The export is the command `kexat doctor`, run in a terminal under the owner's user, which writes to a folder the caller names. It is not a root step of item 19 and refuses to run with euid 0.
2. **Contents.** It holds the install facts of SA 10 item 1 that are readable without privilege, for the parts 0.1 installs, and whether the core answered an ordinary client connection, with the fixed code it returned. The text of `launchctl print` is copied and never parsed, since its format is not an interface.
3. **Left out in 0.1.**
   - The core event ring of SA 10 item 2. The owner socket serves only root steps, `kexat doctor` is not one, and no status message is added to the agent socket. The owner reads the state of the core and its reason with `kexat status` (PRD OQ-149).
   - The crash reports of SA 10 item 3. A macOS crash report lists the CPU register values of the crashed thread, which can hold secret bytes, and Consequences (M3) has the core and the courier opt out of crash reporting.
   - Everything on the "never included" list of SA 10 item 4.
4. **Stated limit.** Any program of the owner account, an agent included, can run `kexat doctor`, since 0.1 cannot tell the owner from an agent (item 4). It gains nothing by it: every fact in the export is one that such a program can already read or ask for itself.

**Option not taken.** Including the core events and the crash reports would make faults easier to find, but a secret could leave the Mac in a file the owner sends.

**Evidence.**

- VERIFIED (Apple, "Examining the fields in a crash report", https://developer.apple.com/documentation/xcode/examining-the-fields-in-a-crash-report, 2026-12-22): "The thread state section of a crash report lists the CPU registers and their values for the crashed thread when the app crashes."
- VERIFIED (the project's Mac, macOS 27.0.1, 2026-12-22): `launchctl print` of a system service succeeds without privilege. On macOS 15 and 26 this is UNVERIFIED.
- VERIFIED (local `man launchctl`, macOS 27.0.1, 2026-12-22): the output of `launchctl print` "is NOT API in any sense at all".

SA 10 stands as written for 0.2.

## Amendment (2026-12-22): decision rows changed for 0.1 (Proposed)

Proposed, pending PRD OQ-153; it takes effect only when maintainers accept it. It names the PD rows that the items of this ADR change for 0.1. It changes no item and no claim, and loosens no guard beyond what the items already set. Each row stays as written for 0.2.

**Context.** PD-108 (b) changes for 0.1 only the PD rows that this ADR names. Some items replace the rule of a PD row without naming it. For example, PD-30 only advises FileVault while item 2 refuses to install without it, and PD-36 merges log entries within one session while item 22 merges them across the vault.

**Decision.**

1. **Rows replaced for 0.1, only as far as the item says:**
   - PD-30: the install refuses when FileVault is off (item 2), and Touch ID hardware is not required (Consequences). Apple silicon and macOS 15 or later stay.
   - PD-36: identical successful uses merge by secret, place, kind and minute across the vault, and a daily log byte cap collapses the rest into one counted row (item 22). PRD OQ-138 asks whether the audit session id joins this key; if it does, uses of different sessions no longer merge. The rest of PD-36 stays, the logging of the first use before it happens included.
   - PD-05, PD-13, PD-19 and PD-41: a protected owner action is a root step or is absent, with no Touch ID (item 19). The key replacement of PD-19 stays, as PD-110 states it; what a restore does with old backup files follows PRD OQ-173. The diagnostics part of PD-41 stays, in the form of PRD OQ-152.
   - PD-11 and PD-76: the mark fixed at save decides hand-over (items 10 and 28).
   - PD-24 and PD-32 (a) and (c): install, setup and update follow items 16, 20 and 23. The quiet phase of PD-32 (c) stays, in the form of PRD OQ-150. The automatic-login step of PD-32 (b) stays, as item 20 sets it.
   - PD-25: the host is the one fixed at save (item 9), and SSH signing is later (item 17). Nothing is called blind before its test passes.
   - PD-37 and PD-53: the backup cadence and the copier follow item 21. The rest of both rows stays.
   - PD-50: there is no Swift app, SSH agent or parser helper, and peer admission follows item 12 (items 12, 13 and 17).
   - PD-60 and PD-61: only kind 2 is in 0.1 (item 17), and its claim is the narrower one of item 28.
   - PD-73 and PD-77 (b): the refusal for a matching Free record, with its username comparison, applies to a create that has Kexat generate the password (item 10, PRD AC-85). The rest of PD-73 concerns signup and Never records and has nothing to apply to.
   - PD-81: import leaves out match rules and linked fields (PRD OQ-143), and 0.1 has no owner-only field, so no owner-only expiry date (item 4). The rest of PD-81 stays.
   - PD-83: a record an agent creates is Free and usable at once on its fixed host (items 3, 4 and 9).
2. **Rows with nothing to apply to in 0.1,** because they concern Ask, Never, popups, Touch ID, the Seal, SSH, website login or passkeys: PD-02, PD-07, PD-23, PD-29, PD-31, PD-34, PD-39, PD-40, PD-48, PD-63, PD-65, PD-66, PD-74, PD-75, PD-78 to PD-80, PD-94 and PD-95, and those parts of PD-03, PD-84 (a) and (b), PD-35 (b), PD-77 (c) and PD-82 (b).
3. **Item 1.** "The log" that item 1 keeps unchanged is the log format. Merging follows item 22.
4. **Every other row.** A PD row that neither this ADR nor a dated amendment of it names stands as written for 0.1. If an item seems to conflict with such a row, the work stops and the conflict is raised through PRD section 21.

**Stated limit.** Unless PRD OQ-138 adds the audit session id to the merge key, a merged log row can cover uses by more than one session, and it then does not say which session made each use (SEC 11.3).

**Options not taken.** Naming only PD-30 and PD-36 leaves the other conflicts in place. A general rule that any conflicting row gives way, named or not, would let a guard be set aside without a decision.

**Evidence.** VERIFIED (macOS 27.0.1, 2026-12-22): `fdesetup status` runs without root and prints "FileVault is On." when it is on. UNVERIFIED until the installer work tests it: its output when FileVault is off or still encrypting.

**Consequences.** A Mac without FileVault cannot install 0.1. An owner who wants 0.1 turns FileVault on first.

## Amendment (2026-12-22): how clients check the core in 0.1 (Proposed)

Proposed, pending PRD OQ-155; it takes effect only when maintainers accept it. It applies to 0.1 only and adds to item 12. It restates the client check of ADR 0044 and SA 4.1, which 0.1 keeps, and names the source of the uid.

**Context.** Item 12 states how the core admits a peer. ADR 0044 and SA 4.1 also require each client to check that the peer is the core account before it sends any byte. Item 12 does not repeat that, and no record names where the client reads the uid recorded at install.

**Decision.**

1. **Check.** On every connection to `run/agent.sock` or `run/owner.sock`, reconnects included, `kexat` calls `getpeereid` after it connects and before it sends any byte or acts on any reply. It continues only if the uid equals the recorded uid of the core account. The check sits in the one connect function that every mode of `kexat` uses: the command line, the MCP server, import, the backup copier and the root steps.
2. **Source of the uid.** The uid is the one recorded for the core account in the `.accounts` marker that postinstall writes (SA 3.11). `kexat` opens the marker at its compiled-in absolute path without following a symbolic link in the last component. It refuses the marker unless it is a regular file owned by uid 0, not writable by group or others, within a size cap, and strictly well formed, with a core uid in the range 450 to 499. The uid never comes from an argument, an environment variable or the peer.
3. **Socket path.** The socket paths are compiled in, and no argument or environment variable changes them. A build with the test identity compiles in its own paths.
4. **Uid 0.** A peer with uid 0 is refused. The core binds and listens on its own sockets (SA 3.1), so launchd never holds them.
5. **Failure.** On any failure `kexat` closes the connection, sends nothing and tries no other path. An agent call returns `vault_unavailable`; a root step stops with a non-zero exit status. A root step that takes a recovery key passes this check before it asks for the key. No flag skips the check.
6. **Code identity.** In 0.1 clients check the uid only. Whether clients also check the core's code identity stays open for 0.2 under ADR 0044.

**Options considered.**

- A root-owned socket directory: rejected, because `run/` belongs to the core account, which creates its sockets there.
- Sockets created by launchd in a root-owned directory: rejected, because they would show the credentials of launchd.
- A check only before messages that carry a secret: rejected, because a false core could then answer the others.
- A check of the core's code identity in 0.1: not possible yet, because it depends on F1/SP-16.

**Security implications.** No guard is loosened, and the core's own admission of peers (item 12) does not change. Stated limits: root and a compromised core account are not stopped; the check proves the account and not the program; and a program of the owner account can still present a false `kexat` to the owner.

**Evidence.**

- VERIFIED (local `man 3 getpeereid` and `man 4 unix`, macOS 27.0.1, 2026-12-22; Apple `apple-oss-distributions/xnu`, `bsd/kern/uipc_usrreq.c`, main branch, read 2026-12-22): the credentials returned to the connecting side are those of its peer when the peer called `listen`, and neither side can influence them.
- VERIFIED (connect-only test on macOS 27.0.1, 2026-12-22): a socket held by launchd shows uid 0 to a client although its service runs under another account, and a listener started by an ordinary account shows that account's uid.
- UNVERIFIED until F3/S9 and the installer tests run in a guest: the owner and mode of `run/` and `.accounts` on an installed system.

**Consequences.** Tests cover a false core run by the owner account, a peer with uid 0, a missing, malformed, linked or wrongly owned `.accounts`, and a reconnect to a false core. In each, the false core receives zero bytes. The reader of `.accounts` has a corpus and joins the fuzz gate.

**Revisit conditions.** The code identity checks of SA-D5 return in 0.2; the core's sockets move to launchd; a macOS release changes what `getpeereid` returns.

## Amendment (2026-12-22): an agent may learn a record's kind (Proposed)

Proposed, pending PRD OQ-157; it takes effect only when maintainers accept it, together with the amendment of the same date to ADR 0051 on the kind as an agent-readable field. It applies to 0.1 only and adds to item 10.

**Context.** The amendment on the mark that follows the record kind (PRD OQ-174) settles who sets the mark: the kind does, and no request can. It does not say whether an agent may learn the kind or the mark of a saved record. PD-10 and ADR 0051 rule 5 allow an agent the name and the guard level only.

**Decision.**

1. **The kind is readable.** Each match of `find_secrets` carries the record's kind (`api_key`, `login` or `environment_value`) beside its `ref` and name. Every record is Free in 0.1 (item 3), so no reply carries a guard level.
2. **The mark is not a field.** No reply carries the mark. It follows from the kind (PRD OQ-174).
3. **Look-up by ref.** `find_secrets` takes either a `place` or a `ref`, never both. With a `ref` it returns that one record's place and the same fields, so that `kexat` can print the warning of PRD OQ-174 before it reads a new value. An unknown `ref` and the `ref` of a deleted record get the same empty answer as a place with no record.
4. **No list.** There is still no agent call that returns records without a place or a `ref`. A `ref` is a 128-bit random value (IMPLEMENTATION_PLAN section 6.1), so it cannot be guessed.

**Options considered.**

- Return neither the kind nor the mark: rejected, because the `kind` filter of `find_secrets` (SA 4.5) already answers the question in at most three calls, and `kexat` could not print the warning of PRD OQ-174.
- Return the mark as its own field: rejected, because it repeats the kind.

**Security implications.** No value becomes readable. Stated limit: an agent that knows a place learns in one call which of its records return their value.

## Amendment (2026-12-22): an authenticator seed for a login that already exists (Proposed)

Proposed, pending PRD OQ-158; it takes effect only when maintainers accept it. It applies to 0.1 only and adds to items 11, 12, 24 and 28.

**Context.** Item 11 lets an agent save a TOTP seed at 2FA setup. Only `create_secret` has a field for it (SA 4.5), and item 24 gives `set_value` a value and nothing else. A second factor is usually turned on for an account that exists already, so its seed could not be added to its record.

**Decision.**

1. **One more input.** `set_value` takes exactly one of `value` or `totp_uri`, always with `expected_version`. Both, or neither, is refused with `invalid_request`. This section does not add the `generate` input of SA 4.5: a generated value on an existing record stays open in PRD OQ-84.
2. **Logins only.** `totp_uri` is accepted for a `login` record. For any other kind it is refused with `invalid_request`.
3. **What a change keeps.** A new seed keeps the current password and username. A new password keeps the current username and seed. Each change appends one new version, and the earlier version is kept (item 5).
4. **Replacing and restoring.** A seed that exists is replaced in the same way. A restore brings back the name, the password, the username and the seed of the restored version together.
5. **Intake.** `kexat` reads the seed from a no-echo prompt or from standard input, never from an argument (item 28), and parses it in its own process (item 12). The core accepts only the parameters that the ADR 0045 amendment of 2026-12-22 on TOTP allows.
6. **Never returned.** The seed is never returned, and `reveal` shows the current code (PD-109). For a seed, `kexat` does not print the warning of PRD OQ-174 that agents can read the value.
7. **Gate.** The conditions of item 11 apply unchanged: no code for this before that ADR 0045 amendment is accepted and its ADR 0042 review has no blocking finding.

**Options considered.**

- Save the login again as a new record with the seed: rejected, because it leaves two records for one account and separates the history.
- A separate command for seeds: rejected, because it repeats the rules of `set_value`.

**Security implications.** No guard is loosened. Stated limits: an agent can replace a seed with its own, as it can a password (T-055); the earlier seed is then restored from its version. No 0.1 command removes only the seed, but a restore of a version from before the seed was added leaves the record without one. An agent can do that with no owner step, and the login then has no code to give until a version with the seed is restored.

## Amendment (2026-12-22): a delete whose reply was lost, and finding a deleted record (Proposed)

Proposed, pending PRD OQ-159; it takes effect only when maintainers accept it, together with the amendment of the same date to ADR 0051 on what an agent may learn of a deleted record. It applies to 0.1 only and adds to items 5 and 24.

**Context.** A deleted record can be restored (item 5) and is invisible to agent reads (SA 5.1). A delete names the record's `ref` and its expected version (item 24), so the caller holds what a restore needs. No text says what a repeated delete answers when the first reply was lost, or how the record is found when its `ref` is lost.

**Decision.**

1. **A delete can be repeated.** A delete that names a record already deleted, with its current version number, changes nothing, is logged as event type 39, "Repeated delete, nothing changed", counts as no write, and answers as the first delete did: the state `deleted` and the version number. With another version number it is refused with `version_conflict`. This amendment adds type 39 to the table of the ADR 0014 amendment of 2026-12-22; it is not a policy change. A repeated delete takes one token of the per-minute cap of item 25. Identical repeats within one minute merge into one counted log row, and these rows count toward the daily log byte cap of item 22.
2. **Version number.** A delete does not change the version number. A restore names the same `ref` and the same version number, and appends a new version. A delayed repeat of the delete after a restore is therefore refused.
3. **Hidden from agents.** `find_secrets` never shows a deleted record, by place or by `ref`. Every call other than `find_secrets`, delete and restore that names a deleted record gets `nothing_available`.
4. **A lost `ref`.** The owner finds the record with the root step `kexat list` (PRD OQ-160), which also shows deleted records with their `ref` and version number, and restores it or gives both to an agent.

**Options considered.**

- Let agents look up deleted records by place: rejected, because every agent could then read the names of records that were deleted, and restore them unasked.
- Let agents look up only what their own session deleted: rejected, because it adds a rule and does not help after a session ends.

**Security implications.** The rule that deleted records are invisible to agent reads is kept. Stated limit: an agent that kept the `ref` of a deleted record can restore it. The `ref` alone is enough: `version_conflict` shows that the record exists, a look-up that does not find it then shows that it is deleted, and the version number can be found by trying.

## Amendment (2026-12-22): the username of a login, and `kexat list` (Proposed)

Proposed, pending PRD OQ-160; it takes effect only when maintainers accept it, together with the amendment of the same date to ADR 0051 on the username of a website login. It applies to 0.1 only and changes items 10, 19 and 24; the text above stays as written, and where it differs from this section, this section holds.

**Context.** Item 10 returns a website password to an agent, but PD-10 and ADR 0051 rule 5 keep its username from every agent, so the agent cannot sign in. Item 24 names a command `kexat list`, while PD-10 and FR-44 allow agents no list, and the core cannot tell the owner from an agent on the agent socket.

**Decision.**

1. **The username comes with the password.** `reveal` of a `login` returns its username beside its password. A login saved without a username returns none.
2. **Same conditions.** The username is returned only where the password is. The Remote Login rule of item 10 refuses both or neither.
3. **Nowhere else.** `find_secrets`, every other reply, every error text and the log carry no username.
4. **`kexat list` is a root step.** It joins the root steps of item 19 and the steps the core serves on `run/owner.sock` (Consequences). It is served only to a peer with euid 0, and has no agent command and no message on the agent socket.
5. **What it shows.** For each record: name, place, kind, `ref`, version number, whether it is deleted, and when, by which label and in what way it last changed (value, seed, name, username, delete or restore). It shows no value, username or authenticator seed. The display rules of item 26 apply. It changes nothing.
6. **The change notice for agents.** "Each session's first reply" in item 24 means the first reply in which a session gets a given record. The notice "value changed <time> by <label>" covers that record only and never names another.

**Options considered.**

- The username in `find_secrets`: rejected, because every look-up would show it, also where no password is asked for.
- The username as part of the record's name: rejected, because the name is shown in every look-up.
- `kexat list` for agents: rejected, because one call would then show an agent every place the owner uses, against PD-10.
- No `kexat list`: rejected, because the owner could then not see what the vault holds or find a deleted record (PRD OQ-159).

**Security implications.** PD-10 stays the rule. This amendment adds one 0.1 exception to it: the username of a login whose password the agent receives in the same `reveal` reply. The other 0.1 exceptions proposed on this date are the kind, and the place in a look-up by `ref` (PRD OQ-157); that a deleted record exists, to an agent that holds its `ref` (PRD OQ-159); the version number (PRD OQ-161); and what an import match or conflict shows, which is that a matching record exists, for a login with the username sent, the host of an imported record, whether it holds the value sent and, for an imported API key, its header and prefix (PRD OQ-143). Agents get no list. The change notice of item 24 reaches an agent for the record it receives and not for every record, and it covers the value only. `kexat list` shows the owner the last change of each record; earlier changes are in `kexat log`. Stated limits: an agent can change the username of any login with no owner step (item 7), and the next agent is not told; one tricked agent can read the username with every website password at the places it asks for; the cached credential of item 19 covers `kexat list` as well; and a program that can read the owner's terminal can read what it shows.

## Amendment (2026-12-22): a version check for `edit_item` (Proposed)

Proposed, pending PRD OQ-161; it takes effect only when maintainers accept it, together with the amendment of the same date to ADR 0051 on the version number. It applies to 0.1 only and adds to items 5, 19 and 24.

**Context.** Item 24 refuses a value change, a delete or a restore whose expected version does not match. Item 19 makes `edit_item` an agent command and points to item 24, which does not name it. Two agents could then overwrite each other's edits unseen. Also, no look-up returns the version number that these calls must send.

**Decision.**

1. **Same check.** `edit_item` takes `expected_version` and is refused with `version_conflict` when it does not match.
2. **What it changes.** The name of a record, and the username of a `login`. It cannot change the kind, the mark, the host, the injected header name and prefix, a value or a seed (items 9 and 10).
3. **Nothing is overwritten.** Each edit appends a new version that holds the name, the username and the unchanged secret fields. The earlier version is kept, and a restore of it brings back its name and username too. An edit counts as a write (items 6, 22 and 25).
4. **The version number is readable.** Each match of `find_secrets` carries the record's current version number, and every reply that saves or changes a record carries the new one.

**Options considered.**

- The last edit wins, with no check: rejected, because one agent's edit would be lost with no sign of it.
- A lock on a record while an agent edits it: rejected, because an agent that stops would leave it locked.

**Security implications.** No guard is loosened. Stated limit: the check stops accidental overwrites; an agent that reads the current number can still change any record (item 7).

## Amendment (2026-12-22): both update spikes stop the release (Proposed)

Proposed, pending PRD OQ-162; it takes effect only when maintainers accept it. It applies to 0.1 only and completes items 18 and 23 and the ruling "Update path without a fallback" (PD-111).

**Context.** Item 23 rests on one property: the Installer opens only the copy that the core hashed and owns. SA/S-15 has no cell for it. F3/S15 tests it, and its row and ADR 0049 fall back to the owner's hand check when it fails. PD-111 says that 0.1 does not ship until the update path is fixed. The two texts can be read against each other.

**Decision.** For 0.1:

- **Two gates.** Item 23 is gated by SA/S-15 and by SA/S-18, the 0.1 row for F3/S15 (PRD OQ-146). Until SA/S-18 exists, F3/S15 is that gate.
- **No fallback for either.** If one fails, 0.1 does not ship until the update path is fixed and the failed row passes. The hand check does not take its place.
- **The hand check stays as a second check.** The owner still compares the file name, size and SHA-256 checksum, as ADR 0049 sets out.
- **0.2 is unchanged.** F3/S15 and ADR 0049 keep their text and their fallback for 0.2.

**Options considered.**

- Keeping the hand check as the fallback for 0.1: rejected, because a program of the owner's account could then swap the package between the check and the install, and in 0.1 an altered package reads every secret (item 23).

**Evidence.** VERIFIED 2026-12-22 against IMPLEMENTATION_PLAN section 2.3 (F3/S15, SA/S-15), ADR 0049 and PD-111. UNVERIFIED until SA/S-18 runs: that the Installer installs exactly the bytes of the core's copy.

**Security implications.** This is stricter than the plan. No guard is loosened and no security claim is added. A package swapped before the first install stays a stated limit.

**Consequences.** A failure delays 0.1.

**Revisit conditions.** SA/S-18 fails, or a paid Apple account makes a notarized package possible.

## Amendment (2026-12-22): a gate for the Time Machine exclusion (Proposed)

Proposed, pending PRD OQ-163; it takes effect only when maintainers accept it. It applies to 0.1 only and completes items 2 and 18.

**Context.** In 0.1 `data/` holds the vault key file beside the database (item 2), so one copy of that directory opens on any Mac. Item 2 relies on the root install step to exclude `data/` from Time Machine. The only row that tests the exclusion is F5/SP-9, which informs wording and gates nothing.

**Decision.**

- **New row SA/S-31 (Gate, guest).** It gates the 0.1 work that creates `data/` and the release.
  - Method: install, set up, update, restore and rewrite the database. After each, run `tmutil isexcluded` on `data/` and on the core-owned backup directory (PRD OQ-165). Then make a real Time Machine backup to a test disk in the guest and search it.
  - Pass: both directories are reported as excluded after every step, and the Time Machine backup holds no file of either, the key file included.
  - Recorded: which form of exclusion was used, which process set it, which macOS permission it needed, and the macOS version.
- **No fallback.** If it fails, the work stops and the question goes to PRD section 21.
- **F5/SP-9 stays as written.** It still informs the wording and still records what a local snapshot brings back.
- **Stated limits.** The exclusion covers Time Machine backups only. A local APFS snapshot, Migration Assistant, another backup tool or a copy made by root can still hold the key file and the database together. The exclusion is not presented as protection against an old vault coming back (SEC section 11.2).

**Options considered.**

- Making F5/SP-9 a gate: rejected, because its text and its wording-only fallback would have to change.
- Leaving it as information: rejected, because a silent failure would put an openable vault on every Time Machine disk.

**Evidence.** VERIFIED 2026-12-22 (manual page tmutil(8), macOS 27.0.1): the default exclusion is attached to the item and follows it when it is moved, a fixed-path exclusion (`-p`) needs root and Full Disk Access, and `tmutil isexcluded` reports the state. UNVERIFIED until SA/S-31 runs: whether the root install step can set a fixed-path exclusion, and whether the exclusion survives an update, a restore and a database rewrite.

**Security implications.** No guard is loosened and no security claim is added.

**Revisit conditions.** 0.2 replaces the key file with the device slot.

## Amendment (2026-12-22): when the backup and update spikes must pass (Proposed)

Proposed, pending PRD OQ-164; it takes effect only when maintainers accept it. It applies to 0.1 only. No pass criterion changes.

**Context.** M1 entry requires every Wave 1 row to be resolved, with named exceptions (IMPLEMENTATION_PLAN sections 2.7 and 7). SA/S-14 (backup copier) and SA/S-15 (update path) are Wave 1 rows, but nothing in M1 or M2 uses what they test. PD-100 (b) already moved F3/S15 to M7 for the same reason.

**Decision.** For 0.1:

- **SA/S-14 and SA/S-22** resolve before any work starts on the backup copier or on the backup check at setup, and no later than M3 entry.
- **SA/S-15 and SA/S-18** resolve before any work starts on the update path, the peer floor and `client_outdated`, or the core's signed-manifest parse, and no later than M7 entry.
- **Until SA/S-18 and SA/S-22 exist** (PRD OQ-146), F3/S15 and F5/SP-4 hold their place.
- **The rule on dependent work stands.** No work that one of these rows gates starts before that row resolves.
- **All four stay release gates.** Their criteria, their guests and what a failure means do not change.
- **Every other Wave 1 row** that gates 0.1 keeps its M1 entry condition.

**Options considered.**

- M1 waits for all four: rejected, because the foundations would wait for tests of work that comes later. It would give an earlier warning of a failure.

**Evidence.** VERIFIED 2026-12-22 against IMPLEMENTATION_PLAN sections 2.3, 2.7, 2.8, 7 and 7.4, and PD-100 (b).

**Security implications.** No guard is loosened: no part is built before its own test passes.

**Consequences.** A failure of the update test can show up after much of 0.1 is built, and 0.1 then waits for a fix (PD-111). To keep that risk small, these spikes run as early as a guest is free.

**Revisit conditions.** A design change makes M1 or M2 depend on the copier or on the update path.

## Amendment (2026-12-22): the install identity files in 0.1 (Proposed)

Proposed with the ADR 0036 amendment of 2026-12-22 (one core binary for every identity) and accepted only with it. It applies to 0.1 only.

**Context.** That amendment adds a root-owned file, `.identity`, that the core reads at start, names it in fuzz row FZ-11, and sets the file and folder checks of `.accounts` for every program that reads it. The reduced list for RG-04 in the amendment "release gates and test environment for 0.1" names FZ-11 with the key file and `.accounts` only.

**Decision.** In 0.1, FZ-11 runs with the key file, `.accounts` and `.identity`. Nothing else in that list changes. The checks that `kexat` makes on the `.accounts` marker under the amendment on how clients check the core (PRD OQ-155) are those of the ADR 0036 amendment: they add a refusal of any access control entry that allows writing, the ownership and write rules for the install root and every folder above it, and the decoder of `.accounts` with its cap of 1,024 bytes.

**Option not chosen.** Leaving the list and the marker checks as they are: a 0.1 release run would then not fuzz one decoder that the core runs at start, and `kexat` would accept a marker that the core refuses.

**Evidence.** VERIFIED 2026-12-22 against ADR 0036 and TESTING_STRATEGY (FZ-11).

**Security implications.** No guard is loosened: the release gate RG-04 covers one more file, and `kexat` refuses more markers.

**Consequences.** One more fuzz target in the 0.1 release run.

**Revisit conditions.** The ADR 0036 amendment is rejected or drops `.identity`.

## Amendment (2026-12-23): two stricter checks in SA/S-21 and SA/S-30 (Proposed)

Proposed, pending PRD OQ-146; it takes effect with the amendment "0.1 versions of the gates that name parts 0.1 does not have" of 2026-12-22, whose table it corrects for two rows. It applies to 0.1 only, and maintainers rule on it together with PRD OQ-146.

**Context.** In 0.1 the `kexat` process parses the import and holds secret values (items 12 and 13), work the parser helper does in 0.2. The table of 2026-12-22 lists the helper as left out of SA/S-21 and names no actor in its place, so the `kexat` process, which holds those values in 0.1, is not searched for the canary. SA/S-30 tests the dropped-header list in the case written and in mixed case but not in lower case, and tests the injected header rule only in the case written, while item 27 compares header names without regard to ASCII case.

**Decision.**

- **SA/S-21.** The helper is not a left-out cell but an actor change: the `kexat` process takes its place, both the owner-user instance (import, TOTP, `reveal`, `kexat run`, the return of a value marked visible to agent) and the root instance (setup, restore). The row runs each of these operations, and each `kexat` instance that ran one is dumped after it finishes and before the instance exits, beside the core's and the courier's memory. The pass reads: canary absent from the core and `kexat` after the operation finishes, and from the courier after its job ends, with the same list of sinks. The cell left out is now: SSH signing; the website and signup fills and the bridge host; the owner's lock.
- **SA/S-30.** Each name on the dropped-header list of SA 4.9.1, a name of each listed family (`Vault-*`, `X-Forwarded-*`) and each of the ten hop-by-hop names included, and each injected header name that the rule of ADR 0020 (amendment of 2026-12-07) excludes or refuses, a name of each excluded family (`X-Forwarded-*`, `X-Original-*`) included, is given in the case written, in mixed case and in lower case. The pass does not change: each is refused with a typed error, with 0 connections opened and 0 bytes sent.

**Security implications.** Both changes make a gate stricter. No guard is loosened and no security claim is added.

**Revisit conditions.** 0.2 brings back the parser helper, and F2/S-2 dumps it as written.

## Amendment (2026-12-23): how clients check the core in 0.1, accepted

- By the CTO session's ruling of 2026-12-23 under PRD PD-112 (PRD PD-126), which takes effect with its approval comment that names the head commit of the pull request that adds this section, the amendment of 2026-12-22 "how clients check the core in 0.1" (PRD OQ-155) is accepted with its text unchanged. Where it says that it is Proposed or takes effect only when maintainers accept it, read: accepted.
- It adds a guard and loosens nothing. It changes no security claim of SEC section 11, no spike pass criterion and no PRD requirement.
- No other amendment changes status.

## Amendment (2026-12-23): the Swift app build of F2/S-5 waits for 0.2 (Accepted)

Accepted 2026-12-23 by the owner's decision in chat on that date. It applies to 0.1 only.

**Context.** The production part of F2/S-5 (IMPLEMENTATION_PLAN section 2.4) resolves the full Rust workspace with `Cargo.lock` only, plus the Swift app build. 0.1 has no Swift app (item 13), so the Swift app build cannot run for 0.1. The amendment "M1 entry items that name app-only parts" of 2026-12-22 (Proposed, pending PRD OQ-148) defers only the F2/S-5 production check that the Swift app has no third-party package, and names no record for the build.

**Decision.** For 0.1:

- **The Swift app build of the F2/S-5 production part waits for 0.2,** where it gates unchanged, as an entry condition of the first 0.2 milestone that builds the Swift app.
- **The Rust part of the production part still gates 0.1 in full, at M1 exit (PD-100):** the full Rust workspace resolved with `Cargo.lock` only, cargo-deny and cargo-vet, and the list of every crate with a `build.rs` or a proc macro. Every production pass criterion of the row other than the Swift app's stays unchanged for 0.1, among them that the release build of the Rust binaries works offline from vendored sources and the criteria added with ADR 0057 (Proposed) for a cryptography provider with a build script.
- **Nothing else is deferred.** Every 0.1 test on macOS stays.
- **The P0 part gates 0.1 as written.**
- **The Swift package check** is not decided here: it stays with the amendment of 2026-12-22, pending PRD OQ-148.

**Security implications.** No guard is loosened for any part that 0.1 builds: the step removed builds an app that 0.1 does not have, and the dependency checks on the Rust code that 0.1 ships still run in full. No security claim is added.

**Revisit conditions.** 0.1 gains a Swift app, or 0.2 planning starts.

## Amendment (2026-12-23): the import set hash (Proposed)

Proposed 2026-12-23, pending PRD OQ-142 (a); it takes effect only when maintainers accept it, with the internal cryptography review of ADR 0042. It applies to 0.1 only and completes item 26 ("bound by its hash"); the text above stays as written, and where it differs from this section, this section holds. "Rule n" means a rule of the ADR 0016 amendment of 2026-12-13, which is Proposed; this amendment is not accepted before that one. It adds no primitive and no HKDF label.

**Context.** Item 26 commits "exactly the parsed set shown, bound by its hash", SA 4.5.1 binds the final import message to that hash, and SA 4.12 lists a final message whose hash does not match the staged set among the refusals that have no code yet. No record names the hash, its input bytes, or which side computes and which side compares it.

**Decision.**

1. **Construction.** SHA-256 (ADR 0045, the `sha2` crate), no key, label `import-set/v1`, output 32 bytes. The digest has no other use.
2. **Label.** `import-set/v1` is proposed as a hash label (SHA-256), with no key, for the digest of the import set, in the form of rules 2 and 14; a further dated amendment of ADR 0016, and SA 5.2, register it when this amendment is accepted. It is 13 bytes long, every character is in 0x21 to 0x7E, and it ends in `/v1` (rule 3). With its 0x00 terminator it is equal to, or a prefix of, no label that the ADR 0016 amendments of 2026-12-13 and 2026-12-22 list, and of no other label in the records, and it is not a prefix of the domain prefix `VAULT-APPROVAL\x00`.
3. **Input.**

| # | Field | Encoding (rule n) | Width or cap |
|---|---|---|---|
| 1 | Label `import-set/v1` | Encoded label (rule 3) | 14 bytes |
| 2 | Rows | List (rule 10), in the order in which `kexat` sends them; the chunk a row travels in is not part of the input | u32 count, 1 to 2,000 (the per-import limit of the amendment on import limits); then the elements |

**Each row element.**

| # | Field | Encoding (rule n) | Width or cap |
|---|---|---|---|
| 1 | Kind | u8 (rule 6), with the item type numbers of the ADR 0016 amendment of 2026-12-22 (Decision 4): 1 API key, 3 website login; any other value is refused | 1 byte |
| 2 | Export item id | Optional (rule 9): the item id of the export, when the row has one, as text (rules 7 and 11) | 1 byte; then 1 to 65,536 bytes after its u32 length |
| 3 | Name | Text (rules 7 and 11) | u32 length, then 1 to 65,536 bytes |
| 4 | Host | Optional (rule 9): the exact `https` host as it is stored (rules 7 and 11), then the port as a u64 (rule 6), as fields 4 and 5 of a place element of Decision 4 | 1 byte; then the host, 1 to 253 bytes after its u32 length (SA 9.3), then 8 bytes, value 1 to 65,535 |
| 5 | Username | Optional (rule 9), text (rules 7 and 11) | 1 byte; then 1 to 65,536 bytes after its u32 length |
| 6 | Password | Optional (rule 9), bytes (rule 7) | 1 byte; then 1 to 65,536 bytes after its u32 length |
| 7 | Authenticator seed | Optional (rule 9): the seed record in the byte form of the ADR 0045 amendment of 2026-12-22 on the byte layout of the TOTP seed record (Proposed), as one length-prefixed byte string (rule 8) | 1 byte; then the record, 25 to 79 bytes, after its u32 length |
| 8 | API key value | Optional (rule 9), bytes (rule 7) | 1 byte; then 8 to 65,536 bytes after its u32 length (the 8-byte floor of the ADR 0020 amendment of 2026-12-22 on the exact forms, Proposed) |
| 9 | Injected header | Optional (rule 9): the header name then the prefix, each text (rules 7 and 11), as field 6 of an item element of Decision 4 | 1 byte; then the name, 1 to 64 bytes, and the prefix, 0 to 32 bytes, each after its u32 length |
| 10 | Exported host and username | Optional (rule 9): the exact host, then the username, as the file gives them, each itself optional (rule 9) text (rules 7 and 11); the fingerprint inputs of item 26 for an API key with no export item id | 1 byte; then for each part 1 byte, then the host 1 to 253 bytes or the username 1 to 65,536 bytes after its u32 length |

- **What a row holds.** The fields are those that the amendment pending PRD OQ-143 (step 5) lets import take from a row, with what the owner entered in its step 3, and the inputs from which the core computes the fingerprint (item 26): the export item id when the file gives one, else the kind with the exact host and the username as the file gives them. A website login has fields 4 to 7 as the file gives them, so they carry its fingerprint inputs, and fields 8 to 10 absent. An API key has fields 4, 8 and 9 present, fields 5 to 7 absent, and field 10 present exactly when field 2 is absent, since its field 4 is the host the owner confirmed. The exported host and username of an API-key row with no export item id go to the core only as fingerprint inputs in field 10; they are the one exception to the parts left out by item 5, and to the rule of item 6 that they are never sent, of the amendment of 2026-12-22 on importing only usable records. The core keeps them only inside the import fingerprint that item 26 stores on the record the import creates: they are not stored as fields, shown, logged or returned, and the checklist still marks them as parts left out, as item 6 of that amendment asks. A row that breaks these presence rules, or a field over its cap, is refused with a typed error and no digest is built. The caps of 65,536 bytes are the per-field cap of the parser in `kexat` (amendment on import limits) and the 64 KiB value cap (PRD PD-38, ADR 0028); a smaller cap that the core applies to the same field of a `create_secret` request also applies. These caps, the export item id as text and the field order are proposed choices.
- **Only rows that are sent.** The input holds the rows the owner checked and nothing else: no skipped item, no left-out part other than the exported host and username of field 10, and none of the rows of the comparison for the checklist (amendment on import limits). The import id and the chunk boundaries are not in it: the core holds one unfinished import, bound to one connection (amendment on import limits), so a digest is only ever compared with the rows of that import.
- **Stored bytes, not displayed text.** The fields are the bytes that are stored, or for field 10 the bytes the core uses for the fingerprint, not the text shown after the display rules of item 26.
4. **Who computes, and who compares.** `kexat` computes the digest over the rows it sends, after the owner chooses Import, and sends the 32 bytes in the final message. The core computes the digest again from the fields of the rows it staged, as its decoder read them, feeding the hash from the secret buffer type without copying a value out of it, and compares the two in constant time with `subtle` (AGENTS.md section 7.2). On a mismatch it commits nothing, drops the staged import and refuses; the code of that refusal stays open (SA 4.12). It never takes the digest from `kexat` in place of its own.
5. **The digest is secret-bearing.** It is computed over secret values, so it could test guesses of a weak password. Neither side logs it, puts it in an error, a reply or a file, or keeps it after the compare.
6. **Test vectors owed** before import is built, checked against an independent SHA-256 implementation (ADR 0042): one set of a website login with every field its kind allows present (export item id, host, username, password and authenticator seed) and an API key with every field its kind allows present (export item id, host, API key value and injected header); one set of a website login with every optional field absent and an API key with only its export item id absent; one row at each cap; two sets that differ only in the order of two rows, which give different digests; and the same rows sent in one chunk and in two, which give the same digest. Refusal cases: 0 rows and 2,001 rows; kind 0, 2 and 4; a presence byte 0x02; invalid UTF-8 in a text field; each field one byte over its cap and each field with a lower bound one byte under it (an empty name, an empty host, an API key value of 7 bytes, an empty header name, a seed record of 24 bytes), a seed record of 80 bytes, a header prefix of 33 bytes, and port 0 and 65,536; for a login, each of fields 8 to 10 present; for an API key, each of fields 4, 8 and 9 absent, each of fields 5 to 7 present, field 10 present with field 2, and field 10 absent without field 2. On the core side, a final message whose digest differs in one byte commits nothing.

**Options considered.**

- No digest, the final message alone commits the stage: rejected, because a lost, repeated or reordered chunk would then commit a set other than the one shown.
- An HMAC under a vault key: rejected, because `kexat` holds no vault key, and the digest only checks that the two sides hold the same rows; it does not say who sent them (item 4).
- The digest over the frame bytes of the chunks: rejected, because the frame of ADR 0060 has depth 1 and its import tags are not set, so a chunk boundary would enter the input.

**Security implications.** No guard is loosened and no security claim is added. The digest checks that the set the core commits is the set `kexat` sent; it does not authenticate the owner, and an agent can still send an import of its own (item 4, and the stated limit of the amendment on import limits). The core rebuilds the input from fields its one decoder already read, so no new parser runs in the core.

**Evidence.** VERIFIED (repository, 2026-12-23): item 26; the amendments of 2026-12-22 on import limits and pending PRD OQ-143; rules 2 to 11 of the ADR 0016 amendment of 2026-12-13 and Decisions 1 and 4 of its amendment of 2026-12-22; the frame of ADR 0060 section 1. The cryptography review record of the 0.1 architecture text lists the missing hash as its first non-blocking finding.

**Consequences and accepted compromises.**

- **Dependents at acceptance.** The label joins the registry of the ADR 0016 amendment of 2026-12-22 (Decision 1) and SA 5.2, and the layout is published in the format document under `docs/format/` (rule 14).
- The digest is over stored bytes, so two values that differ only in a control character that the display strips look the same on screen but give different digests; the display rules of item 26 stay the owner's defence there.

**Revisit conditions.** PRD OQ-142 (a) is ruled otherwise; the fields of an import row change; the frame of ADR 0060 gains nested fields.

## Amendment (2026-12-24, PD-130 to PD-132 and PD-134): what 0.1 may leave untested, and where its long and timed tests run

Accepted by the maintainers (PRD PD-130, PD-131, PD-132 and PD-134); it takes effect with the merge of the pull request that adds it. Everything above stays as written and is read with this amendment. The rows hold the full wording; this amendment says how they meet the 0.1 scope.

- **Hardware checks that one Mac cannot do.** A 0.1 candidate may ship with a cell of the closed list of PRD PD-130 (b) unmet, recorded "not met: hardware" and named in the release notes. The rest of RG-11 is not on the list: for 0.1, the criteria of its gate spikes other than timing pass on a guest of each supported macOS version that the row, or the matrix rule of IMPLEMENTATION_PLAN section 2, covers, or the row stays open and blocks the release. This is the reading of the RG-03, RG-11, RG-17 and RG-18 rows of the amendment of 2026-12-22 on release gates and test environment, where that amendment says that OQ-56 is unchanged: PD-130 now rules it for 0.1.
- **24-hour fuzz gate.** For 0.1 as for later releases, both runs of RG-04 run on GitHub-hosted runners in chained jobs, with no unbroken 24-hour run (PRD PD-131; ADR 0054, amendment of 2026-12-24). This is the host and schedule for the RG-04 row of the same amendment.
- **T2 on macOS 27.** The macOS 27 leg runs on the hosted runner labelled `xcode-27` (PRD PD-132; ADR 0054, amendment of 2026-12-24). This leg and the 24-hour fuzz runs have no local fallback: what a hosted runner cannot run for them goes back to the owner as a new question in PRD section 21.
- **Timing measured in a guest.** A guest value never meets a timing criterion. A row that PRD PD-134 (b) lists is recorded in two parts, and its open timing part blocks the release and every statement that rests on it, not the build; no other row has this exception. For timing parts only, this is an exception to the amendment of 2026-12-22 on what an open spike row blocks; the vault layout and the key file, for which that amendment rejects an early start, rest on no timing part. Whether the other rules on open spike rows are accepted stays with PRD OQ-145.
- **Unchanged.** No threshold, duration, coverage floor or "not waivable" mark changes, and no item of the Decision changes. The list of scripts, fuzz targets and performance budgets for 0.1 stays with PRD OQ-147.

**Security implications.** No guard is loosened and no security claim is added. The check that the scrubber's reply times do not show how much of a guessed value is right (F4/S2) is measured on one Mac model with one macOS version only, and the release notes say so.

**Evidence.** The owner's decision in chat on 2026-12-24 (PRD PD-130 to PD-132 and PD-134). UNVERIFIED in the repository, since the chat is not in it.

## Amendment (2026-12-24): what old keys can still do after a restore

Accepted 2026-12-25 by the maintainers; it takes effect when the pull request that adds it merges. It corrects one stated effect in the ruling "Restore in 0.1 (items 20 and 21, PD-110)" of 2026-12-21. The decision of that ruling does not change: a restore makes a new recovery key and a new backup check key K_auth, and shows the new recovery key once.

**Context.** The ruling says that after a restore an old copy of the key file can no longer forge a backup that passes the check. That holds only for a restore done with the new recovery key. The check key and the backup recipient are derived from the recovery key, so a restore done with the old recovery key uses the old ones.

**Decision.** The effect is stated as follows. After a restore, whoever holds the old K_auth and the old backup recipient, for example from an old copy of the key file together with the database of the same time, can no longer forge a backup that passes a restore done with the new recovery key. They can still forge one that passes a restore done with the old recovery key.

**Security implications.** No guard, key or step changes, and no claim of SEC section 11 changes. The limit ends for the owner when no restore is ever done with the old recovery key again. This amendment does not decide what a restore tells the owner about that key.

**Evidence.** SA 6.14 step 5 (what a restore replaces), ADR 0016 (K_auth and the recipient are derived from the recovery key), THREAT_MODEL T-064 and T-065. VERIFIED 2026-12-24 by reading these records.

## Amendment (2026-12-24, PD-144): the 0.1 versions of the spike gates are accepted, and two bounds count in a guest

Accepted by the maintainers (PRD PD-144); it takes effect with the merge of the pull request that adds it. Everything above stays as written and is read with this amendment.

- **The 0.1 rows (PRD OQ-146, closed).** The amendment of 2026-12-22, "0.1 versions of the gates that name parts 0.1 does not have", and the amendment of 2026-12-23, "two stricter checks in SA/S-21 and SA/S-30", are accepted with their text unchanged. Where either says that it is Proposed or takes effect only when maintainers accept it, read: accepted. A text elsewhere that calls either one pending PRD OQ-146 is read the same way. SA/S-16 to SA/S-30 gate 0.1, and each source row stays as written and gates 0.2 only. A record that names a source row as a gate for 0.1 means its 0.1 row.
- **What stays open.** A point in those amendments that rests on another open question stays Proposed with that question: PRD OQ-139, OQ-162, OQ-165, OQ-168 and OQ-173. As the amendment of 2026-12-22 says, a cell that depends on such a decision stays in its row, and the row does not pass before that decision is accepted and the cell is met. SA/S-31 stays with PRD OQ-163. No other amendment changes status.
- **`F5/SP-3`.** It gates 0.2 only, with SA/S-23 as its 0.1 gate, so none of the rows in part (1) of PRD OQ-107 gates 0.1.
- **Two bounds count in a guest (PRD OQ-107, closed for these two by PRD PD-144).** The bound of `F2/S-6` criterion (4) that a job stalled in name resolution, in `connect` or in trust evaluation, or whose core side stops reading the reply, has ended within the 55-second total deadline plus 1 second, and the bound of `SA/S-23` (Free resumes within one minute after disk space returns) test that something stops or recovers. They are not performance, latency or timing-equivalence criteria, so a guest result counts for them, and PD-134 (a) is unchanged. The result shows only that the job stops or that Free resumes; it shows no speed, and no statement about speed rests on it. A guest value over a bound is never a pass. For `F2/S-6`, where such a miss could come from the guest alone, the row stays open, still gates, and is not recorded as failed. The commit latency of SA/S-23 and the SA 9.1 budgets stay with the owner's Mac (PD-134 (b)). The other bound of `F2/S-6` criterion (4), that a job whose connection the core closes while it is stalled in name resolution or in trust evaluation has ended within 1 second of the close, is not ruled here: PRD OQ-107 did not name it, it is now open there as part (3), and until it is ruled a guest result for it is recorded as a guest value and not as a pass. `F2/S-6` criterion (4) itself stays Proposed with ADR 0057. Where the ADR 0042 amendment of 2026-12-24 says that the bounds PRD PD-134 (f) names stay open, read: the two bounds that count in a guest are ruled here.

**Security implications.** No guard is loosened, no threshold changes and no security claim is added. 0.1 is not tested for the cells that the amendment of 2026-12-22 leaves out, and makes no claim that rests on them. The 0.2 bar is unchanged.

**Evidence.** The owner's decision in chat on 2026-12-24 (PRD PD-144). UNVERIFIED in the repository, since the chat is not in it. No spike has run, so every result is UNVERIFIED.

## Amendment (2026-12-25): four rows beside the 0.1 spike rows

Accepted by the CTO session (2026-12-25); it takes effect when the pull request that adds it merges. It changes no decision and no pass criterion. Everything above stays as written and is read with this amendment.

The amendment of 2026-12-24 that accepts the 0.1 versions of the spike gates (PRD PD-144) says that SA/S-16 to SA/S-30 gate 0.1 and that each source row gates 0.2 only. A source row there is a row whose place a new row takes for 0.1. Four rows are not of that kind, and the accepted amendment of 2026-12-22, "0.1 versions of the gates that name parts 0.1 does not have", sets how they stand:

- **F5/SP-11, the design review, and TM/SP-23** keep their ids and gate 0.1 too. For 0.1, F5/SP-11 covers its inputs without slot D and the approval statement, and TM/SP-23 runs without the app. Both parts come back before 0.2.
- **F5/SP-6** gates 0.1 and has no fallback there: if it fails, the work stops and the question goes to PRD section 21.
- **TM/SP-29** gates 0.2 only.

## Amendment (2026-12-24, PD-147 to PD-149): what an open spike row blocks, a version check for `edit_item`, and the gate for the Time Machine exclusion

Accepted 2026-12-24 by the CTO session under PRD PD-112 (PRD PD-147 to PD-149), with its approval comment that names the head commit of the pull request that adds this section. Everything above stays as written and is read with this amendment. It accepts parts of three amendments of 2026-12-22. Where one of them, or a text elsewhere, calls an accepted part Proposed or pending, read: accepted.

**What an open spike row blocks (PRD OQ-145, in part).**

- **Accepted:** the rules "An open row is not a pass" and "A result on an older guest is recorded and opens no gate" of the amendment "what an open spike row blocks". An open Gate row blocks the work it gates, the release and every claim that depends on it. If a pass criterion fails on an older guest, the row has failed at once, and its fallback or stop applies.
- **Exceptions.** The open timing part of a row that PRD PD-134 (b) lists does not block the work; it blocks the release and every statement that rests on it, and the stop that PD-134 (c) keeps for SA/S-12 stands. A guest value of a performance, latency or timing-equivalence criterion is recorded for trend only and fails no row by itself (PD-134 (a)), and a miss of the F2/S-6 bound of 55 seconds plus 1 second that could come from the guest alone leaves the row open, not failed (PD-144 (e)). A cell that a release records as "not met: hardware" follows PRD PD-130. Whether the exception for timing parts covers further rows stays with PRD OQ-107.
- **Milestones.** The first rule also names "the milestone entry and exit criteria that need it resolved". That changes no such criterion and does not say which ones need which row. The exit criteria of Phase 0 (IMPLEMENTATION_PLAN 2.7) and the rows that must be resolved before M1 entry stay as they are written, and nothing here decides them.
- **Still open:** the rule "Named version", and the consequence that rests on it, that a later macOS 27 release than 27.3 meets F3/S3. Both stay Proposed, pending PRD OQ-145. The ruling of 2026-12-21 on the guest version (item 18, OQ-130) stands: the row stays open until it is rerun on the version it names.

**A version check for `edit_item` (PRD OQ-161, in part).**

- **Accepted:** item 1 of the amendment "a version check for `edit_item`". `edit_item` takes `expected_version` and is refused with `version_conflict`, with nothing written, when it is not the record's current version. An accepted edit raises the version number (ADR 0051, amendment of the same date).
- **Still open:** item 2 (which fields an edit may change), item 3 (that each edit appends a version and keeps the earlier one, what a version holds, and that an edit counts as a write) except that an accepted edit raises the version number, and item 4 (an agent can read the version number). They stay Proposed, pending PRD OQ-161, with the question whether 0.1 has notes and custom fields.

**The gate for the Time Machine exclusion (PRD OQ-163).**

- **Accepted:** the amendment "a gate for the Time Machine exclusion", with its text unchanged. SA/S-31 is a 0.1 gate with no fallback, and F5/SP-9 stays as written.
- **Resting on another question:** the cells of SA/S-31 on the core-owned backup directory. They stay in the row and stay Proposed with PRD OQ-165, so the row does not pass before that question is decided and the cells are met. Where the amendment of this date for PD-144 says that SA/S-31 stays with PRD OQ-163, read: accepted here.

**Security implications.** No guard is loosened, no pass criterion changes and no security claim is added. The limits that the three amendments state stay in force.

**Evidence.** No spike has run, so every result is UNVERIFIED.

## Amendment (2026-12-25): the full list of path refusals (Proposed)

Proposed with the ADR 0057 amendment of 2026-12-25 on the same subject, and accepted only with it. It applies to 0.1 and changes item 27 in one point; the text above stays as written.

**Context.** Item 27 lists the path refusals of the courier's writer: a `\`, a `#`, a raw `@` before the first `/`, a `/../`, and `%2f` in either case in the first segment. That list leaves out a path that ends in `/..`, a single dot segment, encoded dots and other spellings that a server may read as another path.

**Decision.** For 0.1 the path grammar of item 27 is the list above together with the eight rules of the ADR 0057 amendment of 2026-12-25, section "The list". That amendment is the one place that spells them out. Nothing else in item 27 changes: the writer alone checks the path, at send time, once per job, before any connection is opened and before any byte is written; it refuses with a typed error and never repairs.

**What this does not do.** The refusals are hygiene. They set no limit on which path of the recorded host an agent may name, and path scope stays out of the first release (PD-70). No new security claim (SEC 11 unchanged).

**Consequences.** Every path refused today stays refused, so no guard is loosened. The method of SA/S-30 gains the new forms; its pass criterion and AC-94 stay as worded. The costs, among them paths that are not UTF-8, are stated in the ADR 0057 amendment.

**Evidence.** That of the ADR 0057 amendment of 2026-12-25.

## Amendment (2026-12-27): a new recovery key while the Mac still works (PD-162; its form Proposed)

By the owner's decision in chat on 2026-12-27 (PRD PD-162), 0.1 lets the owner make a new recovery key while the Mac still works. That decision replaces, for 0.1, the row `reissue_recovery_key` of the table in item 19, the sentence after that table, and the last sentence of the seventh stated limit under Security and operational implications. The form below is **Proposed**, pending PRD OQ-195; where it rests on the amendments of 2026-12-22 on the copier, the first backup check, restore, the owner's view and the sudo form (PRD OQ-165, OQ-167, OQ-173, OQ-149 and OQ-172), it takes effect only with them. It applies to 0.1 only; the 0.2 form with Touch ID (SA 6.15) stays as written. "Point" means a point of this list, and "restore point" a point of the amendment of 2026-12-22 on restore.

**Context.** Without this step, an owner who loses the paper key keeps a working vault whose backups nobody can open, and the loss of the Mac then loses everything (PRD FS-04, T-093). The core does not need the lost key to make a new one: the vault is open, and every new key comes from new randomness. A restore cannot help, because it needs the old key.

**Decision.** The root steps `new-recovery-key` and `delete-earlier-backups` (point 10) join the root steps of item 19 and the list of steps that the core serves on `run/owner.sock` in Consequences; the lists of root steps in other records, the ADR 0044 amendment of 2026-12-21 among them, are read with them. PRD AC-97 is its acceptance criterion and joins AC-71 to AC-96. Where a text says that a lost paper recovery key makes every backup unopenable, it holds for the backups made under that key.

1. **Who and when.** The owner runs `/usr/bin/sudo -k "/Library/Application Support/Kexat/bin/kexat" new-recovery-key` from `zsh -f`, then `/usr/bin/sudo -k`. The core serves it only to a peer with euid 0 on `run/owner.sock`, and only in `unlocked`. No agent command, MCP tool or message of another socket starts it. It runs only when standard input and standard output are both a terminal, and takes no key and no option from an argument, a file or the environment. In `held` and in `degraded` it is refused with the state and its reason; the ways out of those states are those of the ADR 0017 amendment of 2026-12-22 and of ticket [#338](https://github.com/quiet-node/kexat/issues/338). It never runs beside another root step that the core serves: the second one is refused with `owner_channel_busy` (point 5).
2. **What it says first.** The screen says that every key of the vault is replaced; that agents are refused for a while; that every backup made before this moment opens only with the recovery key it was made for, by whoever holds that key; that an old key which someone else has seen therefore stays a danger for every secret saved up to now, and only a change of those secrets at the services ends it; and that a program which can read this terminal sees the new key, as at setup. It also says that the step reads the whole database, and that damage found there stops the vault until a restore. Beside that warning stand the date of the last backup that a setup, a restore, this step or `verify_backup` has opened, and the date of the recovery key that opens it, both taken from the log. The owner goes on by typing a fixed word. This word is a warning and no guard.
3. **Checks before anything is shown.**
   - *A newer backup.* A vault that was rolled back is served until the check of copy 1 has finished (ADR 0017, amendment of 2026-12-22), and a new epoch would hide the rollback for good, because no older name or marker counts after it. The step therefore does not rely on the copier. The root process lists copy 1, and copy 2 if it is mounted, and sends the parsed names and the marker bytes to the core in the copier's frames and within their caps. It opens only a file whose name parses as a marker, by the opening rules that `restore` has for the backup place (amendment on the copier, "Root steps"), with the size cap of a marker, and reads it once. A copy that exceeds a cap, or is not read within 60 seconds (a proposed choice), counts as one that cannot be listed; the core checks them, its own backup directory and its mark by the rules of that amendment, here and once more just before the commit. A finding that holds the vault ends the step, and the vault goes to `held`. If a copy cannot be listed, or copy 2 is set up and its drive is not plugged in, the screen names that copy and says that Kexat cannot tell whether a newer backup exists there, and the owner confirms or stops.
   - *The folder.* If the folder of copy 1 cannot be listed, the screen says that the new key will have no backup outside this Mac. The step itself never changes the backup place: the owner sets another one with the root step for it (item 19) and starts again, or goes on.
   - *Space.* The core checks that the disk has room for the whole new generation, the closed log segments included, for its first backup with all its segment files, and for 500 MiB more. The generation in force stays on the disk until point 9, so the check counts both. If the room is missing, the step stops and states the space it needs.
4. **The new key is shown and typed back.** The quiet phase of ADR 0039 comes first. The core makes the new recovery key and fixes one date and time for it. `kexat` shows both once under the rules of items 16 and 20 and asks the owner to write the date and time beside the key. The owner types the key back, and the core compares it in constant time. A wrong entry changes nothing: the key stays on the screen, and the owner types it again, as often as needed. The core and `kexat` hold the key as item 16 sets it, the core until point 6 has passed. Up to here the vault serves agents as before, and nothing of the new key or of a new generation is written to disk.
5. **Write hold and build.** Agent requests are now refused with `vault_busy`, before any step that reads vault contents. The core first lets the courier jobs that were already sent end, within their total deadline, and commits their log entries; it drops an import stage that is not committed, and ends a backup run and a close of a log segment that are not finished. A request that waits because that close holds back new entries is refused with `vault_busy` too, and nothing of it is stored (ADR 0014 and ADR 0016, amendments of 2026-12-27 on the restore entry). If a commit to the generation in force returns an error here, the step ends without a commit and rule 5 of that ADR 0014 amendment holds; an error of a commit in the generation that is being built ends the build. Then it accepts no write to the generation in force until the commit. The copier's messages are still served. The step holds the one live owner connection from its start to its end (ADR 0007, amendment of 2026-12-11), as `delete-earlier-backups` does, so every other owner command, `kexat status` included, is refused in that time with `owner_channel_busy`, which names the process that holds it. The screen of the step itself says what it is doing. Refusals go to the bounded in-memory buffer of SA 5.5 and are logged after the hold. The core builds the new generation from the one in force as a full rotation (ADR 0016 and its amendment of this date): new vault key and key file, every value sealed again, new K_name with the earlier ones kept as retired, new recipient, K_auth and wrapped K_val, epoch one higher, the supersession marker for the old epoch prepared and stored, and one log entry of type 41 that carries the date and time of point 4. Record ids, versions, marks, hosts, settings, the backup place and the owner uid do not change, so no agent has to be set up again. A value that does not open is no reason to stop for good: `kexat` lists the record id and version number of every such value with their count, says that a later restore may stop at such a version (PRD OQ-195 (c)), and asks the owner once. If the owner goes on, the stored bytes of these values are carried over unchanged; the core could not read them before and cannot afterwards. If the canary value does not open, the value key is wrong or the canary is damaged, and Kexat cannot tell which: the step ends without a commit and the vault goes to `degraded`, as the ADR 0051 amendment of 2026-12-24 (Proposed) has it for a snapshot.
6. **First backup, first half.** The core writes the first backup of the new generation to `backups/staged/`, opens each of its files again with the key that the owner typed, and runs every check of SA 6.2 step 8. It then wipes the recovery key and everything it derived from it for this check. The step does not go on if this fails. The rules of the amendment of 2026-12-22 on the copier for `staged/`, for the check file and for an unfinished setup or restore hold for this step too.
7. **First backup, second half.** The copier writes the check file to the folder of copy 1, and the root process reads it back, as in the amendment of 2026-12-22 on the first backup check. If this fails, the owner tries again, confirms that the step goes on without it, or cancels. The step waits for this answer inside the hold.
8. **Last writes, last checks, commit.** The core stores in the new generation the records of the first backup and whether point 7 passed. Nothing is written to it after that. Then come the checkpoint and the checks of SA 5.3.1 step 3 that are still open, the last file check among them (ADR 0013, amendment of 2026-12-26 on page checks), the second look for a newer backup (point 3), and the one rename of `CURRENT` (SA 5.3.1 step 4). Before the rename, the old recovery key is the one in force. After it, the new one counts only once point 9 has succeeded; a power cut before that can leave either one in force.
9. **After the commit.** After the rename, a directory fsync of `data/` and then a flush of `CURRENT` with `F_FULLFSYNC` must succeed before the core does anything else, in this order, because only the flush makes persistent what was fsynced before it (ADR 0014, amendment of 2026-12-27 on the restore entry, rule 4 and Evidence): before it serves a request, accepts a write, writes the marker or deletes a file. The same two steps, which write no new file, come first at every start, also when nothing is open, because the core cannot know whether they were reached. If there is no `CURRENT`, before setup for example, only the directory fsync is done, and the start-up rule of SA 5.3 follows. When the rename returned an error, it holds for the generation that `CURRENT` then names, the prior one included, because the other name can still be the one on the disk. Otherwise a power cut could bring the old `CURRENT` back and take an acknowledged write with it. While one of them fails, the core stays in `degraded` with the reason "new recovery key not finished: disk error", or "disk error" at a start at which nothing is open. After a restart with open work the core cannot tell this step from a restore before it opens the database, so the reason is then "restore or new recovery key not finished: disk error", and the owner keeps every recovery key. When this happens during the step, `kexat` says so, tells the owner to keep every recovery key, because the one that is not in force can still open a backup, and ends, which frees the owner connection for `kexat status` and `restore`. In this state it answers agents with `vault_locked`, `kexat status` shows the reason and the date of the key as unknown, and the core tries again every minute and at each start. After an error, and at a start at which `data/` holds a second generation directory or `staged/` holds a first backup, since a new process does not know of an earlier error, a try is more than these two steps, because a later success need not cover the write that failed: the core writes and flushes `CURRENT.tmp` again with the name that `CURRENT` shows, renames it, and then does the two steps. If the disk has no room for this small file, the core releases the `reserve` file for it (the second proposed exception to item 22 beside that of point 10) and makes it again as soon as there is space; if there is still no room, the reason says "disk full" in place of "disk error". When it succeeds, the core leaves the state by itself, which is one more exit of `degraded` beside those of ADR 0017 (amendment of 2026-12-22) and SA 7.1. The core then opens the generation that `CURRENT` names with the whole check of an unlock. In the same process, its anchor MAC and its newest log entry must also be the pair that the core holds in memory for that generation, for the new one the pair that it stored last in the build (ADR 0016, amendment of 2026-12-27 on the restore entry, rules 6 and 7); after a restart, the check of an unlock decides alone. If `CURRENT` names the prior generation, the step has ended without a commit, and `kexat status` shows the date of the prior key. Otherwise the core goes on: it ends the hold, and serves agents again. If `kexat` is still connected, it now says that the new key is in force; otherwise `kexat status` shows it. The core moves the first backup up from `staged/`, writes the supersession marker to the backup directory, and then closes the prior generation and, after a clean run, deletes it, its key file first; otherwise it stays until the owner's yes (list in rule 3 of the amendment of this date on a restore whose commit cannot be made durable). What cannot be done now, for example on a full disk, is tried again by the core until it succeeds and at each start, and `kexat status` says what is still open. The closing message says which backups the new key opens, that copy 2 has none until its drive is plugged in (PRD PD-37 (e)), that the earlier backups stay until the owner deletes them with `delete-earlier-backups`, how much space they take, and, when point 7 did not pass, that no backup outside this Mac is proven to open with the new key yet.
10. **The backups of the ended epoch stay until the owner confirms their deletion.** The step deletes no backup file, and no time limit deletes one later, apart from the case that PRD OQ-195 (d) leaves open. The backups of the epoch that the step ended are one kept set: its snapshots, change deltas and log segments, in the backup directory and in the copies. The recovery key that was in force before the step opens them.
    - *The list.* The core stores the epoch of each kept set in the new generation before the first backup of point 6, so every backup of a later epoch carries the list too. Restore point 10 does not apply to a kept set, so a later restore does not start a time limit for it. When the vault in force opens, its list decides, and a restore takes it over: no backup, a forged one included, can then make Kexat delete the set. A restore also takes over the sets that only the chosen backup lists, but only for epochs below the epoch of that backup whose K_name it records as retired, with their dates shown as "from the restored backup, not proven", and never a mark that says "confirmed", because whoever has the recovery key of a backup can write what it holds (T-064). When no vault in force opens, or on another Mac, the list of the chosen backup is the only one, and a missing entry proves nothing: a backup from before the step has none, and a forged one can leave it out. What that restore does with an epoch that its data does not explain is PRD OQ-195 (d); the recommendation is to keep it. Until that is decided, restore point 10 holds there, and Kexat can delete such a set 30 days after the restore.
    - *Other earlier epochs.* Backups that an earlier restore left keep the rule and the date of restore point 10.
    - *The deletion.* The root step `delete-earlier-backups` (name recommended; same root step, owner socket and rules as item 19) shows each kept set: its epoch, the dates of its first and last backup, the date and time of the recovery key that opens it, its size in the backup directory and, as last reported, in each copy, and whether it holds a backup that shows a rollback (ADR 0017, "Newer name"). When the reason to delete came from a report of the copier, the step first tells the owner to look at the folder. The owner picks one set and one place, the backup directory or a copy, or all places, and types a fixed word. The core logs the step with event type 42 (ADR 0014, amendment of this date) and marks the set as confirmed in the same transaction, then deletes the files, in a copy at its next pass. For a confirmed set the conditions that wait for another backup do not apply: that the newest snapshot is present in the copy and the new backup has passed its restore test (amendment on the copier, "Deleting in a copy"), that a replacement is finished (the same, "No deletion to make room"), and the kept last snapshot of the previous epoch, the daily cap and the clock stop of SA 5.4. Otherwise a full folder would wait for a backup that waits for space. What stays: the name tag of each file must verify under the K_name of the confirmed epoch, and nothing is deleted while the vault is `held` or `degraded`. The step is served only in `unlocked`, and it runs only when standard input and standard output are both a terminal, as in point 1. A deletion that a stop interrupts goes on once the vault is `unlocked` again. The step waits like any request while a close of a log segment holds back new entries, since deleting a backup takes no access away. If its commit returns an error, nothing is deleted before the check of rule 5 of the ADR 0014 amendment on the restore entry has passed, and then only if the set is marked as confirmed; the owner is told which of the two holds. What the core does when a full disk stops that check is open (PRD OQ-196). A set that was deleted in one copy only is not copied there again.
    - *What is left afterwards.* Before the owner confirms, the step shows the newest backup that would be left after this deletion, on this Mac and outside it: its date, its place, the date and time of the recovery key that opens it, and whether the core has opened it itself or it is only reported by the copier and not proven. If this deletion leaves no backup of the epoch in force outside this Mac that the core has read back and opened or compared, the step says that Kexat has not proven any backup outside this Mac that the recovery key in force opens, and that everything saved in Kexat can be lost if this Mac fails. If no backup at all would be left outside this Mac, it says that instead. A backup on this Mac, or one that only an earlier key opens, never takes the place of such a proof. The owner then types a second confirmation with other words than the first. A missing proof never makes the step refuse.
    - *Before a new backup is proven in the folder.* If no backup of the epoch in force has been read back from the owner's folder and opened or compared by the core (point 7 or a later `verify_backup`), the step says so, says that a report of the copier is no proof, and recommends to delete the set in the folder only, to wait for the new backup, to run `verify_backup`, and then to delete the rest. The owner can still go on. It is a warning and not a condition, because a full folder would otherwise have no way out.
    - *Space.* Each run of the step adds one kept set, about the size of a full retention set with its closed log segments (SA 9.3), on this Mac and in each copy. `kexat status` shows the sets and their sizes. The screen of point 3 says how much space the new epoch will need when its own retention set is complete, and warns when the disk does not have it. When free space is below the floor, or a backup file or a copy of one cannot be written for lack of space, while a kept set exists in the place that lacks the space, the reason in the failed-backup line, or in the staleness banner, which then shows at once, is the fixed text "earlier backups fill the space; the owner can delete them", with the name of that place from a fixed list. The report of the copier carries a fixed code for it, and the text then adds "reported by the copier". The floor does not refuse `delete-earlier-backups`, and when free space is below the floor, the core releases the `reserve` file before it begins the transaction of the log entry, so that the commit does not fail for lack of space, only for this one entry and only after the owner's confirmation. If the file is already used up and there is no room for the entry, the core does not begin the transaction: the step states the space it needs, and the vault stays `unlocked`. This is a proposed exception to item 22, which keeps that file for restore only. The core makes the file again from the first space that the deletion frees, before anything else uses that space. If it cannot, for example because only the set in a copy was deleted, `kexat status` says that the file is missing, the core makes it as soon as there is space, and a restore meanwhile relies on its own space check: it stops before the write hold, changes nothing and states the space it needs (restore point 3). For kept sets this replaces the time limit and the stated size of the amendment on the copier ("Deleting in a copy", "No size or time stop", "Stated size"): the space grows with each run and has no upper limit. No backup is skipped silently, and no kept set is deleted to make room.
    - *Limit.* Kexat cannot see that a cloud account is full: a file can then be in the folder on this Mac and not in the cloud (PRD PD-53). While a kept set exists, the closing message and `kexat status` therefore ask the owner to check in the app of the cloud service that the newest file has been uploaded.

    *By the owner's decision in chat on 2026-12-27 (PRD PD-162 (d)), these backups stay until the owner confirms their deletion, and Kexat first shows which backup is left and then deletes the set without a waiting time. This is an exception to PRD PD-19, FR-38 and AC-35, which require the deletion after every recovery.*
11. **No last snapshot.** Restore point 5 has no place here. The generation in force is sound and everything in it is carried over, and a snapshot under the old recipient would open only with the key that is lost.

**Cancel and time limit.** Until the commit, the owner can cancel. A cancel, the end of the `kexat` process, 15 minutes in which the step waits for the owner and gets no input, a full disk, and a check that fails all end the step in the same way, except where the table below sends the vault to `held` or `degraded`: the core deletes what the run did not finish, keeps a finished generation and a finished first backup until the owner's yes (list in rule 3 of the amendment of 2026-12-27 on a restore whose commit cannot be made durable; in this table "the list"), ends the hold, and puts the vault back in the state it had, in which it serves agents under the prior generation. The copier removes a check file from the owner's folder at its next pass.

**A wrong word.** Every typed confirmation of the two root steps, the second one of a deletion included, takes only the exact words that the screen shows. Any other input, an empty line included, changes nothing and deletes nothing, and the same question is asked again; a pick that names no set or no place is treated in the same way. It never counts as a yes and never ends the step; the owner ends it by a cancel, or the 15 minutes do. A cancel of `delete-earlier-backups` before its last confirmation leaves every set as it was.

**Which paper to keep.** The owner keeps every paper for as long as a backup, or a copy of one, that it opens may exist. Kexat cannot see every copy, so it never says that a paper may go. The date only says which key is in force, and `kexat status` shows it as unknown while the core is in the `degraded` state of point 9; the owner then reads it once the core has left that state. This holds for every row of the table below.

**What an unused key opens.** A key of a run that ended without a commit does not belong to the vault. If that run ended before point 6 wrote a backup, it opens nothing. If it ended later, it opens every copy of that first backup that survives, for example one that a program or a cloud service took of the check file, and that backup holds the whole vault. `kexat` says, if it is still connected, which of the two holds, that the paper then needs the same care as the paper of the key in force, and that every saved secret counts as read if someone else saw the key and can have such a copy. After a crash nothing on the disk may tell that a key was shown, so every run of the step says before it shows a key: the recovery key in force is the one made at the date shown here, and a key with another date is not the one in force, but may open earlier backups or a copy of one. The stop of the core for a restart or an update waits for nothing. The owner can start the step again at once, as often as needed.

**Every state and its outcome.**

| What happens | Vault in force | Recovery key in force | What the owner does |
|---|---|---|---|
| Refusal in point 1, or no room in point 3 | The prior one, unchanged | The old one | Follows the reason shown; frees the stated space and starts again |
| A newer backup or marker is found in point 3 or 8, or by the copier or the core at any time before the commit | The prior one, now `held`; an unfinished build is deleted, a finished one stays by the list | The old one | The ways out of `held` (point 1) |
| Wrong entry in point 4 | The prior one, still serving agents | The old one | Types the shown key again, or cancels |
| Cancel, closed terminal, no input, crash, power cut or update before the commit | The prior one, in the state it had; an unfinished build is deleted, after a crash at the next start, and a finished one stays by the list | The old one | Starts again; what the unused key opens is stated above |
| Before the rename of point 8, the disk has no room for the build, or a write of the build or a commit to the prior generation returns an error | The prior one; an unfinished build is deleted and its space is free again, and a finished one stays by the list. After a failed commit to the prior generation itself, rule 5 named in point 5 decides whether it serves | The old one | Frees space, or after an error has Disk Utility check the disk, and starts again |
| After the commit is durable, the disk is full, or the marker cannot be written or the prior generation not deleted | The new one; agents are served as SA 8 allows on a full disk; the prior generation stays by the list | The new one | Frees space if the disk is full; the core finishes the rest of point 9 by itself |
| One or more values do not open in point 5 | The prior one until the owner answers | The old one until the commit | Goes on, with those versions still unreadable, or cancels |
| In the prior generation, a damaged page or log segment is found, the canary value does not open, or the exported anchors do not verify | `degraded` with its reason (ADR 0013, amendment of 2026-12-26 on page checks; ADR 0016, amendment of this date) | The old one | Runs `restore` with a recovery key that opens a backup. Without such a key there is no way out today: see "Known gap" |
| The exported anchors of the prior generation verify but are older than those that the core holds in memory, or the log ends at an earlier entry | `degraded`, "trust anchors do not match"; an unfinished build is deleted, a finished one stays by the list. After a restart the check of an unlock decides alone, and the vault can open again without its newest entries (ADR 0016, amendment of 2026-12-27 on the restore entry, rule 7) | The old one | Restarts the Mac. If the vault then opens, looks at the newest entries in `kexat log`: the last changes may be missing, and someone with access to `data/` may have put an older file back. If it stays closed, only `restore` helps. With a recovery key that opens a backup, `restore` is the safer way |
| With room on the disk and no write error, the first backup cannot be made or does not open in point 6, or a last check of the new generation fails in point 8 | The prior one | The old one | Starts again; if it fails again, reports the fault. The vault keeps working |
| The folder is missing or cannot be written, or the check file does not read back, in point 7 | The prior one until the owner answers | The old one until the commit | Tries again, goes on without it, or cancels and sets another backup place |
| Crash or power cut after the rename, before point 9 has succeeded | The one that `CURRENT` names at the next start, the prior one or the new one, each whole; that start does point 9 for it | The one of that generation; `kexat status` shows its date | Compares that date with the papers to learn which key is in force. If it is the prior one, starts again |
| Crash or power cut after point 9 has succeeded | The new one | The new one, already proven in point 6 | Nothing for the vault; a prior generation that is still there waits for the owner's yes; `kexat status` shows the date of the key in force |
| The rename, or the directory fsync or the flush of `CURRENT` after it, returns an error | `degraded` until a whole try of point 9 has succeeded: the core stops serving and starts again from what `CURRENT` names. Because of the error a try here also writes, flushes and renames `CURRENT` again before the two steps. Until then the core serves nothing from either generation and deletes neither. What the check of an unlock finds after that has its own row | Unknown until point 9 has succeeded; then the one of the generation that `CURRENT` names | Keeps every recovery key, waits until the core has left `degraded`, and then reads the date in `kexat status`. With the reason "disk full" (no room for the repeated `CURRENT.tmp`): frees space, and the core finishes point 9 by itself. With "disk error", if it stays: restarts the Mac and has Disk Utility check the disk |
| After the rename, the check of the new generation fails: its anchors do not verify or are not those in memory, or a page is damaged | `degraded`; neither generation is deleted | The new one | Runs `restore` with the new key; it also offers the first backup while that is still in `staged/` |
| The terminal closed and the owner does not know which row holds | Either, never a mix | The one whose date `kexat status` shows | Compares that date with the paper. `verify-backup` is no test for this: the folder can still hold only earlier backups |
| The old paper is found again after the commit | The new one | The new one; the old one opens only the backups made for it | Nothing for the vault. A restore of one of those backups is possible, with the warning of restore |
| The new paper is lost too | The new one | Nobody has it | Runs the step again |

If the old key was lost before the step, "the old one" in this table means that no backup made for that key can be opened, as before the step. The vault itself works in each of these rows except those that say `held` or `degraded`.

**Known gap.** For an owner who has no recovery key that opens a backup, `degraded` has no way out yet. The step can lead there earlier than daily use, because it reads every page and every anchor: a damaged page, a canary value that does not open, or anchors that do not verify, before or after the commit; after the commit the new key opens the new backup, so the gap is closed. The fault was there before the step, and point 2 warns of it. Going on is no way out, because the core never serves from such a state (SA 8, SEC 5.8). PRD OQ-195 (b) asks for a root step that saves the records that can still be read, for the owner and never for an agent. For `held` without a key, ticket [#338](https://github.com/quiet-node/kexat/issues/338) decides.

**What the owner and the agents see afterwards.**

- **`kexat status`** also shows the date and time at which the recovery key in force was made, by setup, by a restore or by this step, taken from the log. Unknown is shown as unknown.
- **Notice.** A notice is open under rule 4 of the amendment on the owner's view (PRD OQ-149) for 7 days after the commit. It is the same fixed line for every notice, session and request. `kexat status` then says that a new recovery key was made, when, and what to do if the owner did not do it: in this order: (1) run the step once more, check the new backup with `verify-backup`, and copy it and the earlier backups to a place that Kexat does not manage, because no key of the owner opens what was saved since the unknown key was made. This key may be seen too and is only a bridge: the key that the restore of (2) or the step of (3) makes takes its place, and it then opens only the backups made under it. (2) End the other person's or program's access as root and change the administrator password; when in doubt, stop the agents, repeat (1) for what was saved meanwhile, erase the Mac, install it again and restore the copied backup, which makes a fresh key. Do not erase the Mac before `verify-backup` has opened that backup and it has been copied: without it, everything saved since the unknown key was made is lost, and without the earlier paper key everything is lost. (3) If the Mac was not erased, run the step again. (4) Change the saved secrets at their services. An unchanged date is no proof that nobody made a key, because root can falsify it. The days follow the clock rules that apply to the 30 days of restore point 10.
- **Banner.** The commit clears the last report of each copy. When the second half of point 7 did not pass, every `kexat` CLI and MCP reply carries this fixed text in place of the staleness banner until the copier reports a backup of the new epoch in copy 1 or copy 2, after which the staleness banner has its own rule again: "Kexat has a new recovery key and has not yet proven that a backup outside this Mac opens with it. If this Mac is lost now, everything saved in Kexat can be lost. If you are an agent, tell the owner this and do nothing else about it."
- **Removing everything.** Before the uninstall tool deletes the vault (PRD OQ-171), it says that each backup opens only with the recovery key it was made for, so that every earlier paper is still needed for its backups.

**What the holder of the administrator password gains.** Such a person or program can already read every secret at once (item 23) and could change the database by hand. The step gives two things without that skill. First, a recovery key that only the attacker knows, without the old one: with it, every later backup that they can copy opens, also after they have lost their access to this Mac. Secondly, the owner's paper silently stops opening new backups, and the owner would learn it only after the loss of the Mac. As long as the vault in force opens, Kexat never deletes by itself the backups that the owner's paper opens, not after a restore with the new key either; the case in which it does not open is PRD OQ-195 (d) (point 10). The same person can delete them by hand or run `delete-earlier-backups`; the second leaves a log entry. The date in `kexat status`, the log entries and the notice are there for that reason. They show an honest state; root can suppress them. The owner ends the effect with one more new recovery key, once the attacker no longer has root and the administrator password is new. The backups made in between stay open to the attacker's key, and every value in them counts as read. No guard is loosened: the step is behind the same root step as every owner action of 0.1, and no request on the agent socket reaches it; a cached `sudo` credential is the limit that item 19 states.

**Stated limits.**

- A program that controls or records the terminal sees the new key when it is shown, as at setup (item 20). With a copy of a later backup it can then read every value in it.
- The old recovery key still opens every backup made for it that survives, copies off this Mac included. The step does not make a lost or captured old key harmless.
- Agents are refused from point 5 to the commit. The time grows with the length of the log and is UNVERIFIED (`SA/S-23`).
- Deletion of the prior generation is not a secure erase: root or a local APFS snapshot can still hold it with its key file.
- A false report of the copier can hide the banner (amendment on the copier). It can also show the text of point 10 on space without cause; it deletes nothing, and `delete-earlier-backups` tells the owner to look at the folder first.
- If a copy cannot be listed in point 3, or copy 2 is not plugged in, and the owner goes on, a rollback that only this copy shows is carried into the new epoch and never reported by `held`. The backups of that epoch are a kept set, and point 10 marks it when a later pass shows the newer backup.
- A kept set stays readable with a key that may be in the wrong hands until the owner deletes it, and it takes space on this Mac and in each copy.
- A vault whose epoch is the largest u64 refuses the step, as it refuses every rotation (ADR 0017, amendment of 2026-12-22). No vault gets near that value by its own rotations.
- If the Mac and every working recovery key are lost together, nothing opens the backups. The step helps only while the Mac works.

**Options considered.**

- Only a new recovery key and new wraps, with the vault key kept: rejected by ADR 0016 (option 2), because an old recovery key and an old backup would still give the keys of the live vault.
- Asking for the old recovery key: rejected, because the step exists for the owner who has lost it.
- Showing the current recovery key again: impossible, because Kexat never stores it (item 16).
- The hold before the key is shown: rejected, because agents would wait while the owner writes.
- Another backup folder named inside the step: rejected, because the place is under the anchor MAC and has its own root step and log entry.
- Deleting the earlier backups as soon as the new one is verified (SA 6.15): rejected for 0.1, because they can be the only backups outside this Mac.
- Deleting the earlier backups 30 days after the step, as after a restore: rejected, because a person with the administrator password could run the step with their own key and let Kexat itself delete the only backups that the owner's paper opens, and an owner who misses one notice would lose them too.
- Thinning a kept set after some time: rejected for 0.1, because it deletes backups without the owner again.
- The second half as a condition of the commit: rejected, because a folder that cannot be written would keep the owner without any working key.
- A waiting time before the step: rejected, because during it the owner is one failure away from losing everything, and it stops no one who has root.

**Gates and tests.** By the revisit condition of the amendment of 2026-12-22 on the 0.1 versions of the gates (accepted, PRD PD-144), the cells of a part that is added to 0.1 return in the same change. SA/S-24 takes back the re-issue cells of SA/S-7, and SA/S-29 the re-issue cells of F5/SP-7. The cell of F5/SP-3 that seals the vault during a re-issue stays out, because 0.1 has no Seal, and SA/S-23 instead measures the time and the space of the step. No pass criterion is added or loosened. One is read for 0.1: "old-epoch files deleted" in SA/S-29 means the deletion after a restore (restore point 10) and not the set that this step keeps, which the tests of AC-97 check. In the lists of the amendment of 2026-12-22 on release gates and test environment (Proposed), read for 0.1: FI-01 and the SC-08 part of RG-06 also cover this step, and the reduced list for RG-07 also covers the new recovery key that it makes. Tests cover every row of the table above, a kill at each step, the refusal of both root steps to every peer without euid 0, a copy with a link, a FIFO, an oversized marker, too many names and a read that blocks, a wrong word at each typed confirmation, a second owner command during each step, a power cut between the rename and the end of point 9 with either name on the disk, a restore of a backup that holds no list or a "confirmed" mark while the vault in force opens, and the old and the new key against the old and the new backup (PRD AC-97). They also cover the kept sets: still there after a later restore with the new key and more than 30 days, two sets with a full disk and with a full folder in which the newest snapshot is missing, a deletion in the folder only, what the step shows as left, and the second confirmation when nothing proven is left.

**Evidence.** The owner's decision in chat on 2026-12-27 (PRD PD-162): UNVERIFIED in the repository, since the chat is not in it. The texts named above: VERIFIED by reading them, 2026-12-27. UNVERIFIED: that a directory fsync and a flush succeed on a full APFS volume, that a root process started from a terminal can list an iCloud Drive or Dropbox folder (`SA/S-14`), the time and the space of a rotation with a long log (`SA/S-23`), and the order of flush and rename across a real power cut, what APFS keeps after a failed rename or directory fsync included (RISK_REGISTER R-63).

**Revisit conditions.** PRD OQ-165, OQ-167, OQ-173, OQ-149 or OQ-172 is decided against its recommendation; SA/S-24 shows a state that this table does not name; 0.2 brings the app and Touch ID.

## Amendment (2026-12-27): a restore whose commit cannot be made durable (Proposed)

**Status of this amendment: Proposed.** It takes effect only with the amendment of 2026-12-22 on restore over a live vault (PRD OQ-173), applies to 0.1 only, and adds to its points 1, 3, 4, 5, 6, 8, 9, 10 and 11. "Point" means a point of that amendment.

**Context.** Points 8 and 9 say what follows the last directory fsync of the commit. They do not say what follows when that fsync returns an error, or when the core stops between the rename and the fsync. In both cases `CURRENT` names the restored generation, and a power cut can still bring the old `CURRENT` back. A write that an agent was told is saved could then vanish, and a deletion that came first could leave no generation at all.

**Decision.**

1. **Durable first.** After the rename of `CURRENT`, and at every start, also when nothing is open, a directory fsync of `data/` and then a flush of `CURRENT` with `F_FULLFSYNC` must succeed, in this order, before the core does anything else. If there is no `CURRENT`, before setup for example, only the directory fsync is done, and the start-up rule of SA 5.3 follows. The order matters (ADR 0014, amendment of this date on the restore entry, rule 4). Until then the core does only what this list names, and nothing else: the tries of rule 2 with their use of `reserve`; the answer `vault_locked` to agents; the crash-loop counter and the last reason of `degraded` (ADR 0035); the reason of the state; the messages of the copier; `kexat status`, `kexat log` and `kexat update`, as in every `degraded` state (ADR 0017); and the root step `restore` with its own work, which is the points of the amendment on restore and rule 6. In particular it serves no request, accepts no write, writes no supersession marker to the backup directory, moves no file out of `staged/`, deletes no generation and no backup, except what a restore that ends before its own rename did not finish (its build, its first backup and its last snapshots) (number 1 of the list in rule 3), and leaves the high-water mark and every other file of `data/state/` that describes the new generation as they are: a mark that is ahead of a generation that a power cut brings back would hold a sound vault (ADR 0017). Where a reason of `degraded` refuses `restore` or limits `kexat log`, as ADR 0017 (amendment of 2026-12-22) and the ADR 0013 amendment "a failed first start of SQLCipher is final" have it for "SQLCipher did not start", also beside a damaged crash-loop record, that refusal wins over every rule here.
2. **While it fails.** The core stays in `degraded` with the reason "restore not finished: disk error", or "new recovery key not finished: disk error" for that step, answers agents with `vault_locked`, and deletes neither generation. When it enters this state, it closes the databases of both and wipes their keys from memory, and it does the same with every generation that a restore opened when that restore ends without a commit during the wait. In this state the database counts as one that cannot be read, even if its file is sound, because reading it needs these keys: `kexat log` says that the log cannot be read and gives the reason (amendment on the owner's view), and here also what the owner can do (rule 4). For each of the two it keeps only the pair that rule 3 compares, its anchor MAC and its newest log entry. It tries again every minute and at each start. After an error, and at a start with open work, a try is more than the two steps of rule 1 when `CURRENT` exists, because a later success need not cover the write that failed: the core writes and flushes `CURRENT.tmp` again with the name that `CURRENT` shows, renames it, and then does the two steps. Without a `CURRENT` only the directory fsync is tried again. If the disk has no room for this small file, the core releases the `reserve` file for it, which a restore may use (item 22), and makes it again as soon as there is space; if there is still no room, the reason says "disk full" in place of "disk error". How a start recognises open work, and which reason it then shows, is in point 9 of the amendment on a new recovery key. When a try succeeds, rule 3 says what follows.
3. **After it succeeds.** `CURRENT` alone decides which generation counts, also when the rename itself returned an error: the core does not assume that the rename failed, because the other name can still be the one on the disk.
   - *The check.* The core opens the generation that `CURRENT` names with the whole check of an unlock and then makes the comparison with the mark, the names and the markers that every start makes (ADR 0017). In the same process its anchor MAC and its newest log entry must also be the pair that the core holds in memory (ADR 0016, amendment of 2026-12-27 on the restore entry, rules 6 and 7).
   - *A check that fails.* The core stays in `degraded` with the reason of that check, or goes to `held` if only the comparison of ADR 0017 fails.
   - *Checks that pass.* The core leaves the state by itself, which is one more exit of `degraded` beside those of ADR 0017 (amendment of 2026-12-22) and SA 7.1. In the same process, a vault that was `held` before the step and that `CURRENT` still names is `held` again, never `unlocked`; after a restart ADR 0017 alone decides, as at every start.
   - *What may be deleted.* This list is complete for what a start, the end of a step and a commit delete: of the generations that a setup, a restore or the step for a new recovery key built, found or replaced, of their first backups, and of last snapshots. An update that migrates the vault can leave two things behind: its unfinished build, and the generation that it replaced. The list does not cover these two leftovers. What a restore and the step for a new recovery key do with them is open and is decided in ticket [#445](https://github.com/quiet-node/kexat/issues/445); neither is built before that. Nothing in rules 3 and 6 decides it. What SA 5.3.1, SA 5.7 and ADR 0035 say about the two holds only while no restore and no such step has come in between. A vault that an update built and committed is no leftover, and the list covers it like any other. Of what the list covers, the core deletes by itself only what numbers 1 and 2 name. Everything else stays until the owner's yes (number 3), and so does what no text names. A snapshot or a first backup that has moved up is an ordinary backup from then on, and the retention, restore point 10, `delete-earlier-backups` and the rules of the copier hold for it and for its copies. While the vault is `held` or `degraded`, the core deletes no ordinary backup either, as point 10 of the amendment on a new recovery key has it for kept sets. A missing file or sign proves nothing. The key file of a generation always goes first.
      1. *What was never finished:* a generation, a first backup or a last snapshot that something on the disk shows as not finished, and that `CURRENT` does not name. It never counts as a vault or as a backup. If the core cannot tell, it counts as finished. Such a sign is gone durably before the rename of `CURRENT`, and a generation that `CURRENT` has ever named never counts here. The build of a setup goes too, finished or not and with its first backup, if the core can prove that it was never committed, because no vault was ever served from it. All this goes at once if the run ends while the core runs, by a cancel for example, and otherwise at the next start or after a later commit, as soon as rule 1 has succeeded, in every state, `held` and `degraded` included. What a run of a restore or of the step for a new recovery key finished before it ended stays, after a cancel too.
      2. *After a clean run,* the generation that it replaced, and no other. A run of a restore or of the step for a new recovery key is clean if one process of the core carried it out from its start to the durable commit, no write, flush, rename or read-back of the run returned an error, the check of this rule has passed, and the vault is not `held`. A check file that cannot be written or read back in the owner's folder is an error of the run too, also when the owner goes on without it. The core keeps this in memory only: after a restart, and whenever it cannot tell, the run was not clean. For a restore, the replaced generation must also have opened in this run, and its last snapshot must be in the backup directory, moved there at the first try: an error of that move means that the run was not clean. One that did not open, after a read error for example, can open later and hold the newest changes, so it waits for the owner's yes (number 3). For the step for a new recovery key, the core must have opened every value of the new generation again before the rename and found it equal to the old one, or, for a value that the owner agreed to carry over unopened, found its stored bytes equal.
      3. *Everything else stays until the owner's yes:* each finished generation, each first backup and each last snapshot that waits (rule 6). `kexat status` names them. Each later restore, each later run of the step for a new recovery key and `delete-earlier-backups` ask, for each one, whether to keep or delete it. Status and question say what it holds and where it is, its size, the date of the recovery key that opens it, who can read it, and that whoever saw that key can open it. They also say that it can be newer than the vault in force and the only copy that the owner can open. No answer and a no keep it, and no time limit deletes it. For a first backup and a last snapshot this is a further exception to PD-19, FR-38 and AC-35, beside the one for kept sets (PRD PD-172).
         - *When a yes counts.* In a restore or a run of that step, only once the commit of that same restore or run is durable, the vault that it put in force has passed the check, and that vault is not `held`. In `delete-earlier-backups`, only while the vault is `unlocked`, and after the typed word of that step.
         - *What a yes deletes.* Exactly the files that the question named. The core computes their SHA-256 when it asks. Directly before the deletion it checks the state again and reads each file again at the same path, without following a link; a difference deletes nothing. The core moves none of them in between. If a file cannot be read, the question says so, and its path counts for as long as it stays unreadable. A file whose name tag verifies under the K_name in force is never offered here: it is a backup of the vault in force and moves up. The one exception is a file that cannot be read or differs from what was written: it does not move up, is offered like the others, and the question says so. For the others the place stands in for the tag, since only the core account and root can write there (UNVERIFIED until `TM/SP-01`).
         - *The log.* One entry of event type 45 (ADR 0014, amendment of 2026-12-28) is committed before the first file goes. For it the core releases the `reserve` file on a full disk, only for this one entry and only after a yes that counts, and makes it again from the first space that the deletion frees, as in point 10 of the amendment on a new recovery key. If that commit returns an error, nothing is deleted. If a stop comes in between, what is still there stays, and the question comes again.
   - *A missing `CURRENT` proves nothing.* Only the core account or root can remove it (SA 5.3). The core keeps each finished generation with its key file, except the build of a setup that number 1 lets go. If it can prove that none of them was ever committed, the Mac stays `uninitialized`, and a setup and a restore are both possible. Otherwise it enters `degraded` with "data missing" and offers a restore. After a crash in a setup, `kexat` then says that the recovery key of that setup is not void and opens its first backup.
   - *A build that a crash ended.* A build that was not finished never counts, and `kexat` never shows it as a vault. The files of two builds never mix, and an unfinished build takes no room from the next try. The space check of point 3 counts what failed tries leave. Every restore offers each first backup in `backups/staged/` and each last snapshot that waits, whatever the number of generations on the disk (this adds to point 1). How the core tells an unfinished build from a finished one is decided with the code (ticket [#443](https://github.com/quiet-node/kexat/issues/443)).
   - *The first backup of a step that is committed* moves up to the backup directory as soon as `CURRENT` durably names its generation, or a later one with the same K_name, and that vault is in order: it has passed the whole check of an unlock after the run, which the core makes at the end of the run and at each start, and it is not `held`. The comparison of names in this check also covers each last snapshot that waits (ADR 0017, amendment of 2026-12-28, point 5). The file itself must have been read back as it was written. Until then the first backup waits (number 3), and each restore offers it.
   - *What this replaces.* For a setup, a restore and the step for a new recovery key in 0.1, the list decides wherever another text says what a start, the end of a step or a commit deletes in `data/`, or deletes or moves in `backups/staged/`. In this ADR these are points 4, 8 and 9 of the amendment on restore; "Cancel and time limit", points 6 and 9 and the outcome table of the amendment on a new recovery key; "Unfinished setup or restore" of the amendment on the backup copier; and "Setup that ends before the commit" of the amendment on the first backup check, which calls the recovery key of such a setup void: this holds only if the core can prove that the setup was never committed. Where a text says that a restore or the step for a new recovery key deletes no backup or no earlier backup, as both points 10 do, each first backup and last snapshot that number 1 or 3 of the list lets go is excepted. In other records these are the sentences on old and uncommitted generations in ADR 0008, ADR 0016 and ADR 0035.
   - *What the owner learns.* If `CURRENT` names the generation of the step, the step is committed, and the rest of point 8 or of that point 9 follows. If it names an earlier one, the step ended without a commit. `kexat status` shows the date of the recovery key that is in force, which tells the owner in both cases which paper counts.
   - *Work that fails now.* What cannot be done after the commit, for example on a full disk, is tried again every minute and at each start until it succeeds, a deletion by number 2 only in the same process. The last snapshot of a replaced vault is not moved by a later try or at a start; it waits (number 3). The core serves agents meanwhile, and `kexat status` says what is still open.
   - *What stays is shown.* `kexat status` names each generation that stays beside the one in force and says that a finished one can hold newer changes, and whether its own readable key file is there, is gone or cannot be checked. It names each first backup and each last snapshot of number 3 with its full path, and an unknown date as unknown. No text of this amendment gives steps to move or delete a backup file by hand. Which advice the owner gets on that, and how an owner makes room whose disk is full of Kexat's own files, is open (PRD OQ-203) and is decided in ticket [#456](https://github.com/quiet-node/kexat/issues/456), before the restore is built.
4. **What the owner sees.** `kexat` does not report success. It says that the restore is not finished, that every paper has to be kept ("Which paper to keep" in the amendment on a new recovery key holds here too), and that the key of this try, if the try does not count in the end, can still open a copy of its first backup. Then it ends, which frees the owner connection for `kexat status` and for another `restore`. `kexat status` shows the reason of rule 2 and the date of the recovery key as unknown. If the reason stays, the owner restarts the Mac and has Disk Utility check the disk. Another restore is possible in this state (rule 6), unless a refusal named in rule 1 stands against it.
5. **A Mac with no prior generation.** The same rules hold. If a power cut takes the rename back, the start finds no `CURRENT`, and the owner runs the restore again with the same backup and the recovery key that opens it.
6. **A restore that finds more than one generation.** `data/` can hold more than one generation, each with its key file, when a restore starts: after a failed commit of a restore or of the step for a new recovery key, after a commit that is durable but whose new generation fails its check, or after a second restore that failed in the same way. This rule then holds for every one of them that the list in rule 3 covers. It also holds for a single generation for which rule 1 has not succeeded, and for a single one when there is no `CURRENT`. The vault in force is the generation that `CURRENT` names. Without a `CURRENT` none is in force, and each generation counts as one of the others.
   - *What "opens" means.* A generation opens when it passes the whole check of an unlock: its key file, the file check, the anchors and the log. One that fails any part of it does not open, even if its database can be read. In the same process, the comparison with the pair in memory (rule 3) is part of this check for every generation whose pair the core holds. The core opens a generation that `CURRENT` does not name only within this root step, only to read it, and never to serve a request. It wipes the keys of that generation as soon as its snapshot is written and its data is taken over, or when the step ends.
   - *Nothing changes in between.* While the root step `restore` runs, until its own commit is durable, the time in which the owner chooses a backup included, nothing that it shows or reads is deleted, moved or renamed. So the core makes no try, neither of rule 2 nor of point 9 of the amendment on a new recovery key, and does none of the work that follows an earlier commit. If the restore ends without a commit, both start again. A restore without input cannot hold them off for ever: the time limit of point 4 also covers the time before the confirmation.
   - *What the owner is told first.* Before the owner chooses a backup, `kexat` names every generation on the disk and says which ones open. If one opens, it says that this one can hold newer changes than every backup. It also offers each first backup in `backups/staged/` (rule 3), with the date of the recovery key that opens it, because for an owner who has only the new key it can be the one backup on this Mac that opens. It also names and offers each last snapshot that waits, as `kexat status` does. Every date that this rule shows comes from a generation that opens. If the one that knows it does not open, `kexat` shows the date as unknown and offers the backup all the same.
   - *Last snapshot.* Point 5 holds for the vault in force, except for where its snapshot waits (next item). The core also writes a last snapshot of every other generation that opens, under the same rules, the check before encryption and the flush included, and to the recipient of that generation, unless one from an earlier restore with the same newest log entry still waits and reads back as it was written. It reads each last snapshot that the run writes, that of the vault in force included, back from the disk, not from the file cache, and compares it with the SHA-256 of what it wrote, before the rename of `CURRENT`. A difference is an error of the run, the file counts as never finished (number 1), and the snapshot as one that cannot be made: for a vault in force that opens, the restore stops (point 5); for another generation, it needs the second confirmation. If one of the others does not open, or its snapshot cannot be made, `kexat` names it, says that its changes are lost if no backup holds them and it does not open later, and goes on only after the second confirmation of point 5. A read error counts as "does not open", and `kexat` names it as a read error. The space check of point 3 counts all these snapshots; if only the room for those of the other generations is missing, `kexat` says how much, and the second confirmation applies.
   - *Where a last snapshot goes.* This item holds for every restore, also with one generation on the disk. The snapshot of the vault in force first waits apart from the backups. It moves to the backup directory after a clean run, before number 2 of the list deletes that vault, and also when the vault stays in force, as soon as that vault is in order after the run or at a later start (as for the first backup in rule 3): then it is the ordinary backup of point 5. After any other end it waits, as those of the other generations always do, until the owner's yes. The rule of the amendment on the backup copier on files in `staged/` does not apply to them. Where they wait is decided with the code (ticket [#443](https://github.com/quiet-node/kexat/issues/443)).
   - *A snapshot needs its paper.* If the recovery key typed in this restore opens a last snapshot, the core opens it with that key as part of the read-back. If not, `kexat` shows the date of the key that opens it, says that without that paper the changes after the chosen backup are lost, and goes on only after the second confirmation of point 5. The snapshot is made in any case, because a paper can turn up again. The stop of point 5, when no last snapshot of a vault that opens can be made, stays as it is.
   - *What the restore takes.* From each generation that opens: its epoch, which counts in the bound of the epoch rule (ADR 0017, amendment of 2026-12-22), so that the restored vault is above all of those that open; its K_name and its retired K_names, which are all retired in the restored vault; its supersession markers that are not yet written, and a marker for its own epoch where ADR 0017 (amendment of 2026-12-28, point 3) asks for one; and its list of kept backup sets. A set that any of these lists names is kept. It counts as confirmed only if every list that names it says so; with more than one generation on the disk this takes the place of the sentence in point 10 of the amendment on a new recovery key by which the list of the vault in force decides. From a generation that does not open the restore takes nothing. The restored vault can then get the same epoch number as that generation, which is a third cause of what ADR 0017 (amendment of 2026-12-22) names as its stated cost: the two have different K_names, so neither accepts the names or markers of the other. The files of an epoch whose K_name only that generation held are then not recognised, and Kexat never deletes them (restore point 10).
7. **Two rows of the outcome table of a new recovery key.** The row on a failed check of the new generation after the rename also covers a canary value that does not open and a damaged log segment. The row on missing room or a write error before the rename also covers the first backup in `staged/` and `CURRENT.tmp`. The outcome and the next step of both rows stay as they are, except that the list in rule 3 decides what is deleted.

**One rule for both steps.** A restore and the step for a new recovery key end in the same rename and the same deletion. Rules 1 to 3 are therefore the one rule for both. Point 9 of the amendment "a new recovery key while the Mac still works" describes the same course; where its words on the two steps, the tries, the check, the outcome by `CURRENT`, the deletion or the work that is still open differ from rules 1 to 3, these rules decide. Two things differ on purpose: only a restore has rule 6, because the step for a new recovery key is refused in `degraded`, and only a restore can start from `held`.

**Options considered.** Going back to the prior generation after a failed fsync: rejected, because a second rename on a disk that has just failed can end in either state too. Serving agents and only holding back the deletion: rejected, because an acknowledged write could be lost.

**Security implications.** No guard of AGENTS.md section 3 rule 3 is loosened, and no security claim is added or changed. Beside the wait, the refusals and one more warning, these things change that a reader should weigh:

- The core leaves `degraded` by itself once the commit is durable. The cause was only the disk error, and the whole check of an unlock follows before it serves.
- The `reserve` file can be used for the small file `CURRENT.tmp` and for the log entry of type 45. It is made again as soon as there is space. The 0.1 note of SA 8 is the one list of its uses. A yes in a restore or in the step for a new recovery key counts only after the commit, so the entry never takes the room that this restore or run still needs.
- After a crash, an error or a cancel in a restore or in the step for a new recovery key, and when the replaced generation did not open, every finished generation stays on the disk with its readable key file until the owner's yes. Who can read it is what SEC 5.2 and the 0.1 residual of SEC 5.8 say for the generation in force. The reason is that the core cannot tell then which copy is the last one that opens. For an owner without a recovery key that opens a backup, the files stay until that gap has a way out (PRD OQ-195 (b), ticket [#338](https://github.com/quiet-node/kexat/issues/338)).
- A first backup that waits and a last snapshot that waits stay in the same way. Each is a full copy of the vault, every program of the owner account can read and copy the file, and it opens with the recovery key that was shown or in force at that time. Whoever saw that key can read every value in it for as long as the file or a copy of it exists. The list does not cover the copy of a first backup in the owner's folder: the next run overwrites it, the copier can remove it after a cancel or a later commit, and a cloud service can keep it longer. After a yes to a first backup, the K_names and the list of kept sets that it took over from other generations can be gone; those sets are then the ones of PRD OQ-195 (d).
- Each attempt that ends without a commit can add one generation, one first backup and the last snapshots of that attempt. If the vault is not `unlocked` and these files fill the disk, no step here makes room (PRD OQ-203).
- An unfinished build now also goes while the vault has not opened, `degraded` included, as soon as rule 1 has succeeded. Until now a start deleted nothing in `staged/` before the vault had opened.
- Within the root step `restore`, the core opens generations that `CURRENT` does not name and holds their keys until their data is taken over. Until now it opened only the one that `CURRENT` names. It needs this to save changes that no backup holds, and it serves no request from them.

**Consequences.** No spike criterion changes. No test below sets a result for the two leftovers of an update; #445 adds those. The tests of the amendment on restore also cover:

- *The errors.* An error from the rename, from the directory fsync and from the flush of `CURRENT`, each once ending and once lasting; an error and a full disk at the new `CURRENT.tmp`; a stop of the core between any two steps; and a start with open work and no error in memory, at which `CURRENT` is written again before anything is served or deleted. Each runs with `CURRENT` naming either generation, and on a Mac without a prior one, with `CURRENT` present and absent. The tests run for a restore and for the step for a new recovery key. The cases without a prior generation are for a restore only, and without a `CURRENT` only the directory fsync is tried again.
- *The way out of the error.* The tries run every minute and at a start; `reserve` is released for `CURRENT.tmp` and made again once there is space; with no room left the reason says "disk full"; and the core leaves `degraded` by itself after a success and a passed check, and not before the check.
- *The wait.* While a step of rule 1 has not succeeded: agents get `vault_locked`, no write is accepted, no marker is written, nothing leaves `staged/` and nothing is deleted, except what a restore that ends before its own rename did not finish (its build, its first backup and its last snapshots), once by a cancel and once for lack of room, and the high-water mark does not move. `kexat status`, `kexat update` and `restore` work, except where another record refuses them, `kexat log` shows no entry, only the reason and what the owner can do, and starts that fail are counted. No key of either generation is in the memory of the core during the wait, the one that `CURRENT` names included, except while the root step `restore` runs, which wipes them as rules 6 and 2 say.
- *What stays is shown.* `kexat status` with a finished generation of a higher number and one of a lower number beside the vault in force, with an unfinished build, with a first backup and with a last snapshot of number 3. It names each finished one with what number 3 lists, shows an unknown date as unknown, and says of each generation whether its key file is there, is gone or cannot be checked, with one case for each. In no state, `held` included, does a text give steps to move or delete a backup file by hand.
- *Which vault counts.* A vault that was `held` is `held` again in the same process, whatever caused the hold. An older database with valid anchors that was put in place within the same process is refused, by the try and by a restore. On a Mac without a vault, a cancelled restore whose build was finished leaves that build, and the next setup and the next restore both run. After a power cut or a stop of the core in a first restore, at any point, also between the removal of the sign of an unfinished build and the rename, and with no `CURRENT`, an unfinished build is gone, and a finished one and its first backup are still there. A setup build that was provably never committed, once finished and once not, is gone with its first backup, the Mac is `uninitialized`, and a setup and a restore both run. With `CURRENT` removed from a Mac with a vault, nothing is deleted, the core is `degraded` and not `uninitialized`, and a restore names the vault, says whether it opens and takes its last snapshot. A finished setup without a `CURRENT` is kept if the core cannot prove that it was never committed, and its key opens its first backup.
- *A clean run.* After a restore and after a step for a new recovery key that end without an error: the replaced generation is gone, the key file first; every other one that the run found is still there; and, after a restore, the last snapshot of the replaced one is in the backup directory. With a value that the owner agreed to carry over unopened the same holds, and a difference in its stored bytes keeps the old generation. When the vault in force does not open, a read error included, or its last snapshot cannot be made in a case that point 5 lets go on, a restore goes on only with the second confirmation of the same run, and the replaced generation is still there afterwards and is offered. Nothing goes by number 2 after each of these: a stop of the core at any point, also between the durable commit and the deletion; an error of any write, flush, rename or read-back up to the durable commit, that of the check file in the owner's folder included; an error of the move of the last snapshot, also when a later try would succeed; a last snapshot with a damaged block that the write did not report; a value that differs in the new generation; a check that fails; a vault that is `held`; and a success of rule 2 after a wait.
- *What stays until a yes.* After a stop of the core at any point of a restore and of the step for a new recovery key, from a sound vault, from `held` and from a vault that does not open, twice in a row and with the chosen backup in each place: every finished generation, first backup and last snapshot is still there after the next start, after the vault has opened, after more than 30 days with a retention pass, and after a later restore, except the generation that a later clean run replaced and what has moved up to the backup directory, which follows the ordinary retention; and a restore offers each first backup, whose key opens it. A generation, a first backup and a last snapshot whose sign of being finished is missing, damaged or cannot be read each stay and are only offered. An unfinished one is gone and `kexat` does not name it: also with little room on the disk and twice in a row it takes no room from the next try, and the space check counts what failed tries leave. After a cancel, after the time limit, for lack of room and after an error, an unfinished generation and an unfinished first backup are gone at once, and finished ones are still there. After a commit whose check fails, the first backup of that step waits and the next restore offers it; once the vault is in order, it is in the backup directory. While that vault is `held`, and when `CURRENT` names a generation with another K_name, it still waits and a restore offers it. While the vault is `held` or `degraded`, a retention pass deletes no ordinary backup.
- *The yes.* A later restore, a later run of that step and `delete-earlier-backups` each ask about each one, and each question shows everything that number 3 lists, the full path included. After a yes that counts, once in each of the three: exactly the named files are gone, every other file that number 3 keeps is still there, and one entry of type 45 was committed before the first file went. On a full disk `reserve` is released for that entry and made again afterwards; with no room left even so, nothing is deleted. A wrong or missing typed word in `delete-earlier-backups` deletes nothing. A yes in a run or a restore that then does not commit, whose check fails, or that ends `held`, deletes nothing, and neither does a yes in `delete-earlier-backups` while the vault is not `unlocked`. A no and no answer keep it. A first backup of the vault in force that has a damaged block does not move up and is offered. A file that was changed, replaced or made a link after the question is not deleted, and neither is one that was unreadable then and can be read now; one that stays unreadable is deleted on a yes that counts. A first backup of the vault in force that has not moved up yet is not offered. An error of the commit of the log entry deletes nothing, and after a stop between the entry and the deletion the question comes again.
- *Last snapshots.* A start at which one that waits has a newer name by the rule of ADR 0017 ends `held`, also one with the same epoch and another `head8`. One that was never read back does not move up before that. After a clean restore, and after a restore that ends before its commit with the vault still in force and in order, the last snapshot of that vault is in the backup directory. If that vault does not pass its check after the run, or is `held`, the snapshot waits, also past a later restore and 30 days, and that restore offers it; if the vault is in order at a later start and still in force, the snapshot is in the backup directory from then on. After every other end it waits, and those of the other generations wait in every case, also past the 30 days of restore point 10. A second restore writes no second snapshot of another generation that has not changed, and writes one if the first is damaged. The next restore names and offers each one that waits, once with a generation that opens and once with one that does not. A snapshot of the vault in force that reads back wrong stops the restore before the rename: that vault stays in force, unchanged, and nothing is committed. One that the typed key opens is opened; one that it does not open needs the second confirmation.
- *What the restore takes.* With lists and epochs that differ between the generations: the restored epoch is above that of each generation that opens; the K_name and the retired K_names of each are retired; markers not yet written are taken over; there is one new marker for the epoch of the chosen backup and one for each generation that opens and whose epoch or K_name differs from it, the one that `CURRENT` does not name included, each under the K_name of its own generation and with the log count of ADR 0017 (amendment of 2026-12-28, point 3), and none for a generation that does not open; a kept set that one list names is kept, and it is confirmed only if every list that names it says so. Each runs once with a generation that does not open, one whose database can be read and whose anchors fail included, and whose values would change the result.
- *What the owner sees.* `kexat` reports no success and says that every paper has to be kept and that the key of this try can still open a copy of its first backup. `kexat status` shows the reason and an unknown date of the key while the error lasts, and the date of the key in force afterwards. A restore shows a date as unknown when the generation that knows it does not open. A read error, and too little room for the snapshots of the other generations, are named and need the second confirmation. Work that fails after the commit is named and done later, and agents are served meanwhile. A restore that nobody answers ends, and the tries go on.
- *What is left.* After an end before the rename, all generations that were there before are still there. After every end, the keys of the generations that `CURRENT` does not name are wiped from memory, and no request was served from one of them.

**Evidence.** That neither point names the failed fsync: VERIFIED by reading, 2026-12-27. What APFS keeps after a failed rename or directory fsync, and whether the new rename of rule 2 covers it, and what it keeps across a real power cut: UNVERIFIED (RISK_REGISTER R-63).

**Decided with the code.** How the core tells an unfinished build from a finished one, where last snapshots wait, how generations are numbered, and the order within a clean-up. The faults found while this text was written are test cases in ticket [#443](https://github.com/quiet-node/kexat/issues/443), which has to be closed before the restore or the step for a new recovery key is built.

**Revisit conditions.** PRD OQ-173 is decided against its recommendation, or SA/S-24 shows a state that these rules do not name.

## Amendment (2026-12-28, PD-164): website names are never converted

PRD PD-164 settles what 0.1 does with a website name that has letters outside ASCII: Kexat translates nothing itself. By the owner's decision in chat on 2026-12-28, such a name is turned away on arrival, whatever its source, and the message says where a browser shows the ASCII spelling. Labels of the `xn--` kind pass as ordinary labels. Two things that item 26 planned are not built: the Unicode rendering next to what is stored, and a check for labels that mix alphabets. The same decision covers the limits below that narrow what can be saved: no label begins or ends with `-`; an address is written one way only (point 3); and where import refuses a row's website, the row stays out, the checklist names it, and no other address of the row stands in (point 5). The CTO session accepted the rest of the technical form on 2026-12-28. All of it concerns 0.1. It replaces what item 26 says about mixed-script labels and the Unicode form, and it fixes the characters of a stored host, which IMPLEMENTATION_PLAN "Host values" had left open. Item 26 otherwise stands, as does the text above.

**Context.** Item 26 planned to show each Punycode host together with its Unicode rendering, and to refuse labels of mixed scripts. Both need code that converts between the two forms, and no record names a standard, a table or an allowed library for it. Programs convert the same name differently: the URL Standard, which browsers follow, turns `straße.de` into `xn--strae-oqa.de`, and Python's built-in `idna` codec turns it into `strasse.de`, a different domain name. A secret saved under one reading can then be sent to the other.

**Options considered.**

- Convert once, when a name is taken in, by the browser rule (UTS #46, nontransitional). It gives the right name for `ß`. It needs a new dependency with Unicode tables that reads text from agents and files.
- Convert only to propose the `xn--` form in the refusal. It needs the same converter, and an agent takes a proposal as a correction.
- Refuse `xn--` labels too. Some websites could then never be saved.
- Ask the owner about each such name. A person cannot tell look-alike names apart.
- Convert nothing. Chosen.

**Decision.**

1. **No conversion.** In 0.1 no part of Kexat (`kexat`, the core or the courier) turns a name with special letters into its plain form or decodes an `xn--` label, whether to store, compare, send or show it, and no converter is added to one of them as a dependency.
2. **A character outside ASCII is refused.** A host that holds a byte outside ASCII is refused, whether or not the bytes are valid UTF-8. The check is made on the host as given, before anything else changes it; in a URL, on the part that the parser takes as the host. The parser splits a URL at ASCII characters only, so a full-width dot or slash stays in the host and is refused with it. After the check, `kexat` turns the ASCII capitals `A` to `Z` into lower case and changes nothing else in the host. It applies no Unicode case rule, which would turn some characters outside ASCII into ASCII letters.
3. **The stored form.** `HostName::from_stored` accepts exactly these three and refuses every other input:
   - a name: labels of `a` to `z`, `0` to `9`, `-` and `_`, joined by single dots, each 1 to 63 bytes and none beginning or ending with `-`, 253 bytes in all at most, with no empty label and no dot at the end, and with a last label that is not a number. A label is a number when it is only digits, or `0x` followed by any count of hex digits, none included;
   - an IPv4 address: four decimal numbers from 0 to 255 joined by dots, none with a leading zero;
   - an IPv6 address in square brackets, written as the URL Standard's IPv6 serialiser writes it: lower-case hex, no leading zeros in a group, the first of the longest runs of two or more zero groups written `::`, and no dotted IPv4 part. It has no zone. Every other spelling of the same address is refused.

   Labels beginning `xn--` get no treatment of their own: the rules above apply to them, and nothing decodes or assesses them.
4. **The refusal.** Every refused host gets `bad_host`, with one of two fixed texts. `kexat` picks the text from whether the host as given holds a byte outside ASCII, and from nothing else: whoever asked gets the same words, since the core and `kexat` cannot always tell an agent from the owner. No text repeats the host or proposes one.

   | When | Text |
   |---|---|
   | A host with a byte outside ASCII | "This host name has characters outside ASCII, and Kexat converts no name. Give it in plain ASCII, in the form a web browser uses, where a part with special letters usually starts with `xn--`. To get that form, open the name in a web browser, even if the page shows an error, copy the whole address from the address bar, and use the name after `https://`, up to the next `/` or `:`. If the browser moved to another website, do not use that address. If the name still has special letters, do the same in Chrome. In code, JavaScript's `URL` gives the same form; Python's built-in `idna` codec does not and can name another website. If you expected a name in plain letters, check where this one came from." |
   | Any other refused host | "This host is not in a form that Kexat accepts. Give a name of ASCII letters, digits, `-` and `_` in parts joined by single dots, each part at most 63 characters and not beginning or ending with `-`, at most 253 characters in all, with no dot at the end and a last part that is not a number; or an IPv4 address of four numbers from 0 to 255 without leading zeros; or an IPv6 address in square brackets, in its short form, with no zone and no dotted IPv4 part. A user name before the host, a `\` and percent-encoding are not accepted. If the name has special letters, use the spelling in plain letters that a web browser writes for it." |

5. **Import.** No accepted record says which address of a row with several addresses gives the host. The amendment on importing only usable records (Proposed, PRD OQ-143) proposes the first exact `https` host in the file, and this amendment does not settle that choice. The host that a row gives, for its record or for its fingerprint, is that of an exact `https` address, and an `https` address that the parser cannot accept counts as a refused host. A row with only other addresses, addresses without a scheme or patterns gives no host: item 26 applies to it, and for an API-key row the owner enters one. A row whose host is refused is not imported, whether it is a login row or an API-key row. Kexat does not move on to a later address of the row, and it takes no typed host for that row in the same import. The checklist names the row, shows the refusal text and says that the record can be added by hand once the import is done, with a host that Kexat accepts. The entry step for API-key rows (amendment on usable records) otherwise stays: the owner enters a host where the file has none, or a different API host where Kexat accepts the file's one, and an entered host meets the same rules. A refused host does not refuse the file.

   The import set hash (amendment of 2026-12-23, Proposed) keeps its layout and its caps. It covers the rows that `kexat` sends and no others, and a refused row is not sent. Nothing of it is stored and the owner confirms nothing about it, as with a row left unchecked, so its absence hides nothing and cannot make two different sent sets look the same. In a row that `kexat` sends, a host from the file has therefore passed point 3 once its capitals were lowered: it is ASCII and no longer than 253 bytes, the cap of field 10, and no host is ever shortened to fit. Field 4 holds the lowered form. Field 10 still holds the bytes of the file, capitals included: it is text for the fingerprint and not a host value, so the core checks its cap and its UTF-8 and does not pass it to `from_stored`.

   Before choosing to import, the owner sees each refused row together with the reason. That list is made by `kexat` alone: the set hash does not cover it and the core never learns of those rows, so for the list the owner relies on `kexat`.
6. **What is shown.** Kexat shows a stored host in its stored form, with nothing beside it.

**Test before the first release.** With the owner's yes, agents are given tasks that name made-up websites under `.example` with letters that programs convert differently, against a test vault with throwaway values. The result records how often an agent, after the refusal, sends the name of another website than the browser rule gives. The test is a measurement: it has no pass mark, blocks nothing and uses no paid API, and its result goes to maintainers. With the same yes, what Safari and Chrome copy from the address bar for such a website is looked up on a Mac, and the first text is corrected if it is wrong.

**Stated limits.**

- A look-alike name in plain letters is not detected.
- An agent that converts a name with the wrong tool sends a valid ASCII name, and Kexat cannot see that it is wrong. A record that the agent then creates holds that wrong name (PD-88). A request to another name than a record's own is still refused.
- A name with a label that begins or ends with `-` cannot be saved, though some websites may have such a name (UNVERIFIED). The reason is the TLS library of the courier's client (ADR 0057, Proposed): `rustls`, checked in `rustls-pki-types` 1.16.0, refuses such a name, so a record that holds one could never be sent.
- A person cannot read an `xn--` label, so the owner cannot judge from a stored name alone which website it is. That holds for a label that mixes alphabets too, which item 26 refused.

**Security.** Each name that the mixed-script refusal stopped in its readable form is still refused, now for its characters outside ASCII. Its `xn--` form is now accepted. That refusal was made only by `kexat`, and a client that speaks to the core directly could skip it; the core checks the stored form of point 3. The check needs no table and no new dependency, and its refusals depend on the input alone, so PD-10 is unchanged. No claim of SEC section 11 changes. This amendment gives no reason to change the score of TM T-035: a request to another name than a record's own is still refused, and an agent already chooses the host of a record that it creates (PD-88), so a wrong conversion gives it no new reach. The accident in which it saves a value under a wrong name is the limit stated above.

**Consequences.** An agent has to find the ASCII form itself, and the owner takes it from a browser. An IPv6 address written in another spelling is refused. AC-93 refuses a name with characters outside ASCII where it refused mixed-script labels. The texts for the 0.2 approval popup that show an internationalised form beside a stored host (ADR 0011, SA, SEC 5.4, TESTING_STRATEGY HS-05, and the controls of TM T-015 and T-127) would need a name to be decoded. This amendment applies to 0.1 and does not change them. PD-164 rules out conversion, so showing that form in 0.2 would need a new decision of the maintainers; until then those texts and the scores of those rows cannot be relied on for 0.2.

**Evidence.**

- VERIFIED by a run on 2026-12-28, on Linux: Python 3.14.4 gives `b'strasse.de'` for `'straße.de'.encode('idna')`. Node.js 24.24.0, whose `URL` follows the URL Standard, gives the host `xn--strae-oqa.de` for `https://straße.de`, `[::ffff:7f00:1]` for `https://[::ffff:127.0.0.1]`, `127.0.0.1` for `https://0x7f.1`, and `example.com`, with no `xn--` label, for `https://ｅxample.com`, whose first letter is full-width.
- VERIFIED by reading on 2026-12-28: an `IP-literal` of RFC 3986 section 3.2.2, the form that ADR 0057 names for the `Host` value, is an IPv6 or later address in square brackets; an IPv4 address is a separate form (https://www.rfc-editor.org/rfc/rfc3986).
- VERIFIED by a run on 2026-12-28 with rustc 1.100.1, on Linux: `std::net::Ipv6Addr` prints the address `::ffff:7f00:1` as `::ffff:127.0.0.1`, which is not its stored form, and its `is_loopback` answers false for it. The stored form and the courier's private-address check need their own handling of such an address.
- VERIFIED by reading on 2026-12-28: `rustls-pki-types` 1.16.0, `src/server_name.rs`, refuses a DNS name with a label that begins or ends with `-`.
- UNVERIFIED: what Safari and Chrome put on the clipboard for a website with special letters, and whether name resolution and certificate checking on macOS take an `xn--` name unchanged.

**Revisit conditions.** The test shows that agents often send another website; a website that the owner needs cannot be saved; the wording of the 0.2 popup is settled.

## Amendment (2026-12-28): the import set hash joins the reduced list for RG-05 (Proposed)

The reduced list for RG-05 in the amendment of 2026-12-22 on release gates names the compositions that DF-08 covers in 0.1. It gains the import set hash (its layout: amendment of 2026-12-23, Proposed, pending PRD OQ-142 (a)), as ADR 0016 asks for (amendment of 2026-12-24, "Entry 6"). This is Proposed with that layout and is accepted only with it. Nothing else in the list changes. The amendment of 2026-12-22 on release gates calls the ADR 0042 amendment of 2026-12-11, from which DF-08 comes, Proposed; it has been accepted since (PRD PD-124), so DF-08 binds.

## Amendment (2026-12-28): a failed SQLCipher runtime guard while a new recovery key is made or a restore runs (Proposed)

**Status of this amendment: Proposed.** It adds one row to the table "Every state and its outcome" of the amendment of 2026-12-27 "a new recovery key while the Mac still works". Like the form of that amendment it is pending PRD OQ-195, and it takes effect only with it. It changes no other row, except that a failed guard is no case of two of them. It also adds one rule for a restore, which takes effect with the amendment of 2026-12-22 "restore over a live vault in 0.1" (PRD OQ-173). The rule adds to rules 1 to 3 and 6 of the amendment of 2026-12-27 "a restore whose commit cannot be made durable" (Proposed), and deletes nothing that the list of rule 3 keeps.

**Context.** The step opens new connections while it builds and checks the new generation. The SQLCipher runtime guard runs at each of them (ADR 0013, amendments of 2026-12-27 on the memory setting and of 2026-12-28 on the order of the checks, both Proposed). The table has no row for a guard that fails there. In a correct build, only a lack of memory at that moment leads to it. A restore opens generations and backups, and one that does not open gives nothing to the restored vault; a guard that fails says nothing about the generation.

**Decision.** The table is read with this row:

| What happens | Vault in force | Recovery key in force | What the owner does |
|---|---|---|---|
| The SQLCipher runtime guard fails before the rename of point 8 | The prior one, now `degraded`, "SQLCipher runtime guard failed", until a restart, which opens the prior one, or until a later restore ends it as the restore rule below says; by the list in rule 3 of the amendment on a restore whose commit cannot be made durable, an unfinished build goes (number 1), and a finished one and its first backup stay until the owner's yes (number 3) | The old one | Closes other programs and restarts the core (SA 7.1) or the Mac; if the reason comes back, installs a correct build. Then starts the step again; what the unused key opens is stated under "What an unused key opens" in the amendment on a new recovery key |

After the rename, rules 1 to 3 of the amendment on a restore whose commit cannot be made durable hold: the core opens a database only when the directory fsync of rule 1 and the flush have succeeded. If the guard fails then, `CURRENT` is durable, the check of rule 3 has not passed, and no finished generation is deleted while the core is `degraded`. After the restart, the generation that `CURRENT` names and its recovery key are in force; `kexat status` shows the date of that key.

A failed guard takes these words only: before the rename it is not a case of the row "With room on the disk and no write error", and after the rename not one of the row "After the rename, the check of the new generation fails".

During a restore, a guard that fails at any open, those for a last snapshot, its check, a backup and the new generation included, never counts as "does not open", as a failed check or as a snapshot that cannot be made, and no second confirmation passes it. Before the rename, the restore ends without a commit. The core goes to `degraded` with the reason of the guard, whatever state it had before, and does not return to that state as after a cancel. Every generation, key file, stored marker and backup that was there before stays. The owner restarts the core or the Mac first (SA 7.1). A later restore, after a restart or in the same process, starts with the check connection again (ADR 0013, amendment of 2026-12-28 on the order of the checks, point 3) and runs only if the guard passes; one ends the `degraded` state only as rules 1 to 3 say: its commit is durable and the generation that `CURRENT` names has passed the check of rule 3. If the restore began while an earlier commit was not yet durable, the regular tries start again when it ends without a commit, as rule 6 says. The check of rule 3 after a try that succeeds also ends the state when it passes, without a restart or a new restore: it is the whole check that rule 3 names, it opens the database through the same function, the check connection first, and it compares with the pair in memory if the core holds one for that generation.

After the rename, `CURRENT` alone decides, as rule 3 says, also when the rename returned an error. If the guard fails, the core is `degraded` with the reason of the guard, and no finished generation goes, since the check of rule 3 has not passed. At the next start at which the guard passes, rule 3 runs its check. If `CURRENT` names the restored generation, the restore is committed and the rest of point 8 of the amendment on restore over a live vault follows, the verification included; the replaced generation stays until the owner's yes, because the run was not clean. If it names an earlier one, the restore ended without a commit, and that generation and its recovery key stay in force.

**What passes now that failed before.** Nothing.

**Evidence.** VERIFIED by reading, 2026-12-28: the texts named above and the start-up rule of SA 5.3. UNVERIFIED: the behaviour of the built core. The tests of that amendment cover every row of its table, and so this one (PRD AC-97). Tests of the restore rule, before the code: the guard fails at the open of the vault in force, of another generation, for a last snapshot, for its check, of the backup, of the new generation before the rename, and of the new generation after it; and it fails at the open of the generation that `CURRENT` names after the rename returned an error and left the prior one named. Each time no second confirmation is offered and no generation, key file or marker is lost; after a restart with a passing guard, the restore can run again, point 8 completes, or the prior generation stays in force. A second restore in the same process runs when the guard passes and ends like the first when it does not. With an older database put in place after the failed guard, it does not accept that one as the current state.

**Revisit conditions.** PRD OQ-195 or OQ-173 is decided against its recommendation; one of the two amendments of ADR 0013 is not accepted; the amendment of 2026-12-27 on a restore whose commit cannot be made durable is not accepted, or a change to it lets an open that failed count as the proof for a deletion.

## Amendment (2026-12-28): the host bytes of an import row, and how a long host is shown (Proposed)

Proposed. Points 1 and 2 are decided together with the amendment on the import set hash, and before it is accepted (PRD OQ-142 (a)); points 3 and 4 are decided by the CTO session. It applies to 0.1 only. It takes up the notes of the cryptography review of the amendment on website names about a login's fields, letter case, a long host, IPv6 and the vectors; the note about a match that first appears after the checklist was shown is left to the change of ticket #36. The text above stays as written, and where it differs from this section, this section holds.

**Context.** The amendment on the import set hash says two things about the host of a login: its table gives the host as it is stored, and a sentence below the table says that the fields of a login are as the file gives them. No text says whether letter case counts in a fingerprint. A login would count its host in lower case and an API key with no export item id the bytes of the file, so one key exported as `GitHub.example` and as `github.example` would become two records. No text says whether the display widths of item 26 shorten a host, and a shortened host can show only a beginning that looks trustworthy. The stored form writes an IPv6 address in brackets, and the TLS library takes an address without them.

**Decision.**

1. **Field 4 is the stored form.** It holds the host as it is stored, in lower case, as the table says. This replaces the sentence "A website login has fields 4 to 7 as the file gives them, so they carry its fingerprint inputs": the values of those fields come from the file, each written as its line of the table says. The fingerprint of a login takes the inputs that item 26 names, its host in the form of field 4; the password and the seed are not among them.
2. **Case does not count for a host in a fingerprint.** For every kind, the host enters the fingerprint with its ASCII capitals lowered. Field 4 already is in that form. For an API key with no export item id, the host of field 10 is lowered wherever it is compared: in the fingerprint that the core takes, when `kexat` looks for two rows of one file that share a fingerprint, and against a record that no import made. The set hash still covers field 10 with the bytes of the file, and a username counts as the file gives it.
3. **A stored or accepted host is shown whole.** The width cap of item 26 does not shorten a stored host or a host of a file that Kexat accepts, on the checklist or anywhere else that follows the display rule of item 26. An accepted file host is shown in lower case, as it would be stored. Where Kexat shows the host text of a refused row and shortens it, it marks the cut and keeps the end of the name.
4. **IPv6 outside the `Host` line.** The courier gives an IPv6 address to the TLS library as the server name, and dials it, without its brackets. The `Host` line keeps them. This also holds where ADR 0050 or ADR 0057 names the recorded host as the server name.

**Vectors.** The list of vectors owed by the amendment on the import set hash gains a login and an API key with no export item id whose host in the file has capitals, each with the values that enter its fingerprint. No record gives a byte layout for the fingerprint, which is owed before import is built. The vectors, and a second implementation written from the text, are still owed before import is built (ADR 0042).

**Consequences.** Two export files that differ only in the case of a host meet the same record, and two such rows of one file share a fingerprint, which item 26 treats as a conflict. No guard is loosened and no claim of SEC section 11 changes.

**Evidence.** VERIFIED by reading on 2026-12-28: `rustls-pki-types` 1.16.0, `src/server_name.rs`, reads an address for the server name only without brackets.

## Amendment (2026-12-27): an import replaces only what the owner ticks (PD-163)

Point 1, and the first sentence of point 2 on a stored seed, are the owner's decision of 2026-12-27 (PRD PD-163), and that a row whose record changed meanwhile is left out alone (point 5) is the owner's decision of 2026-12-28 (PRD PD-168). The rest of points 2 to 6 says how they are carried out and is **Proposed**. They need the amendments of 2026-12-22 on import limits (PRD OQ-168) and on importing only usable records (PRD OQ-143), and the amendment of 2026-12-23 on the import set hash (PRD OQ-142 (a)). It applies to 0.1 and changes items 14 and 26, step 4 of the amendment on importing only usable records, the wording of item 15 in the amendment on import limits ("commits every row in one transaction or none"), two sentences there on the rows compared (that only the rows the owner checked are compared a second time, and that 12,000 rows allow two full imports from a file of 4,000 rows: skipped rows are now compared twice too, and an import that reaches the limit ends with the line of point 5 on rows not checked again), and the row table of the import set hash. The text above stays as written, and where it differs from this section, this section holds. The amendment of 2026-12-28 on website names (PD-164) says that the import set hash keeps its layout; that means that PD-164 changes nothing in it. Field 11, and the port in field 10, apply as this section sets them. How a host is shown, and that letter case of a host does not count in a fingerprint, is in the amendment of 2026-12-28 on the host bytes of an import row. Import is not built before that amendment is accepted.

**Context.** Item 26 lets a row with a known fingerprint and a new value become a new version without a question. An export file can be older than the vault. An agent changes a password in Kexat, the owner imports an older file again, and the old password becomes the current one. The website then refuses the login, and nothing tells the owner why.

**Decision.**

1. **Only what the owner ticks is replaced.** The checklist marks a row as a change when its value differs from the saved one. Such a row has no tick at first, although the record came from an import. A record that no import made is still never written into, and its row is a conflict (item 26). A row that is not ticked changes nothing. This replaces "the same fingerprint with a new value becomes a new version" of item 26.
2. **Parts missing from the file stay as they are.** An authenticator seed that is stored and that the row does not hold always stays. Proposed: the same holds for a username or password that the row does not hold, and for a seed that the row holds and Kexat 0.1 cannot use (step 5 of the amendment on importing only usable records).
3. **What counts as a change.** A row with the fingerprint of a record that is not deleted is a change when a password, an authenticator seed (with its algorithm, digits and period) or an API key value that the row holds differs from the stored one or is not stored. A different name or username alone is not a change: the row is skipped as already held. The core does not say that they differ, so the checklist and the closing text, before the offer to delete, carry one fixed line: "For skipped rows Kexat does not check whether the name or the username differs." A ticked change makes one new version with the username, password, seed or API key value that the row holds; the stored name stays. The tick covers the whole row. The earlier version is kept and can be restored (item 5). The conflicts of item 26 and of step 4 stay conflicts, and an API-key row still needs the confirmation of its host, header name and prefix.
   - An API-key row that is compared before the owner has picked its key field cannot be compared by value. When it has an export item id or a host in the file and matches a record, it is shown as a possible change and starts unticked.
   - Two rows of the file with one fingerprint stay a conflict. `kexat` finds them itself, because the core keeps no row of the comparison, and lets the owner tick at most one. When the core answers that such a row is a change or a possible change, the checklist shows it as that, so a tick never replaces a value unseen. When it answers that such a row is already held, the checklist shows the row as skipped, and when it answers that the row is a conflict, that row cannot be ticked. Only one of these rows can be imported from one file. When the owner ticks one, the other is not compared again. The core refuses a final message whose set holds two rows with one fingerprint.
   - *The port counts.* In item 26, and in step 4 of the amendment on importing only usable records, "exact host" means the host with its port, 443 when the file names none. So field 10 of the import set hash gets the port of that host as well: directly after the host, as a u64 of 8 bytes (rule 6), value 1 to 65,535. It stands under the presence byte of the host, as in field 4, and has none of its own: 0x01, the u32 length, the host, the port; without a host, the single byte 0x00.
   - *A host in the file* means, in this section, the host that the row gives by point 5 of the amendment of 2026-12-28 on website names (PD-164).
   - *An API-key row with neither an export item id nor a host in the file* has the same fingerprint as every other such row with that username, or without one. It is never a change. When a record matches it, the row is skipped if the value is the same and point 5 finds no other host, port, header name or prefix. Otherwise, and also while it cannot be compared yet, it is a conflict. Only when exactly one record matches and the row holds its key does the core's answer name the host, port, header name or prefix of the record. In every other case, at the commit too, the answer is "conflict" and nothing more: not the kind of conflict, and not that several records match. An agent that knows that a matching record holds its key can still conclude from this answer that another record matches too. The checklist then says nothing more about the record. So one key never becomes a version of another, and a second import of the same file still adds nothing.
   - A row with an empty name gets its host as the name, in the stored form (PRD PD-164) and without the port, for an API-key row the host that the owner confirmed, and the checklist shows that. A row that has neither cannot be ticked.
4. **What the checklist shows.** Of what differs, the core's answer to the comparison gives only one fact for the whole row: that it is a change. It does not say which part differs, or whether the record holds a part that the row lacks. For a change or a possible change the checklist says, from the file alone, what a tick would replace, and it carries one fixed line: parts missing from the file stay as they are, and the username and the value in Kexat can be newer than the file. After the comparison, and only for a change or a possible change, `kexat` also looks up the host with its port with `find_secrets`, for an API-key row the record's host that the answer names. When exactly one record covers that host it shows that record's notice "value changed <time> by <label>" (item 24). The label is the one the session reported, not a proven identity. The stated exception to PD-10 (ADR 0051, amendment of 2026-12-22) grows by four things: the port of the record's host; the look-up of a bare host over every port of it (point 5), which any agent can use; a conflict for a login row that has the host and username of a record of an import but not its fingerprint, as item 26 has it for a record that no import made; and the version id of point 5. With the version id, an agent that sends the same row twice sees whether the record got a new version in between. It does not see what changed, and `find_secrets` shows the version number as well if PRD OQ-161 is settled as recommended. What an API-key row with neither an item id nor a host gets is in point 3. A conflict of an API key with a key that no import made says that a key for that host exists; the username does not count there. An agent may also learn five things that follow from these answers: whether an import made a record, because the answer names the kind of conflict, and a login with the fingerprint of the row is a match only when an import made it; that a login at a host has no username; from an API-key row with no item id, with or without a host, whether an imported key has the username that the row gives, although no reply returns that username; that more than one imported record has the fingerprint of the row, for an API-key row with neither an item id nor a host only when it knows that one of them holds its key; and, from a row with neither an item id nor a host, that an imported record of this kind exists, without knowing a place. All of this is part of PRD OQ-143.
5. **The check at the commit.** For a change and for a possible change, the core's answer carries the version id of the record's current version (SA 5.1): 16 random bytes that are never used again and that no other reply shows. A ticked change sends it back, and the core replaces the value only while that version is still the current one of the matching record. Otherwise it leaves that row out, writes the other rows and reports the row. A row that is no conflict and whose values are all stored already is skipped at the commit, whatever its version id. So a change, a delete, or a new record with the same fingerprint, made while the checklist was open, is not overwritten.
   - *A row without a version id* never changes a record. If it is a change at the commit, it is left out and reported in the same way.
   - *A conflict* is never written. A row that is a conflict at the commit is left out and reported, whatever the comparison showed, because the core keeps no row of the comparison. So the checklist lets the owner tick no conflict; the one exception is in point 3 (two rows of the file with one fingerprint). Beside a conflict it gives the advice of the point "what the owner is advised". The core's answer names the kind of conflict, and the host of the record only when that host differs from the one in the row, or when a login row has none. When more than one record matches, it says only that. For an API-key row with neither an item id nor a host in the file, point 3 alone says what the answer names.
   - *Matching* means: a record that is not deleted and that an import made has the fingerprint of the row. More than one such record is a conflict. When there is no such match, the core compares a login row by kind, exact host and username (trimmed and case-folded for this comparison only, as PRD PD-77 (b) has it for a signup; in the fingerprint and the hash the username stays as the file gives it; an absent username equals an absent one) with every record that is not deleted, also with one that an import made. A hit is a conflict, whatever the password is. A login row without a host is not compared in this way, and the other rows of the same import do not count as records here. So an old export in another format, or one with a new item id for the same account, does not bring an old password back as a second record. The checklist then says that Kexat already holds a login for this website and username, and that it did not compare the password.
   - *An API-key row and a key that no import made.* The conflict of item 26 stays. When an API-key row has no match, the core compares its host in the file, with the port, with the API keys that no import made. A hit is a conflict, whatever the key is. The username does not count here, because such a record holds none. So that the core has this host for a row with an item id too, `kexat` puts the host in the file, in its stored form, into field 4 of the row it sends for the comparison, until the owner has confirmed one. This is a second exception to step 6 of the amendment on importing only usable records, and the core does not compare this host with the host of a matched record. At the commit field 4 holds the confirmed host, and that host counts in the same way; for a row with no item id the host in field 10 counts as well. When the owner has confirmed a host other than the one compared, and the look-up of the next point finds a key for it, the checklist adds that the row is left out if that key was not imported and is at the same port.
   - *A row with no match and no conflict* can still belong to a known account: the file gives another port or no username, or the row is an API key, whose record holds no username. So `kexat` looks up the host without its port with `find_secrets`, once for each host, for an API key once the owner has confirmed the host. In 0.1 `find_secrets`, and no other call, takes a bare host without a port as every port of it; a URL without a port still means 443, and every use still needs the exact host and port of the record. On `rate_limited` `kexat` waits and tries again, and a row whose look-up got no answer says so. When Kexat already holds a login, or a key, for that website, the checklist says so beside the row. Beside two login rows of the file with the same host and username (compared as above) but different fingerprints it says that the file holds two logins for one account.
   - *An API-key row and the host.* At the commit, a row whose confirmed host, port, header name or prefix differs from that of the matched record is a conflict, also when the value is the same. A key that Kexat already holds is reported, in the checklist and in the closing text, as "Kexat already holds this key for <host>", with the port when it is not 443, and with the advice to save the key by hand as a new record if that is not the right host. The host stands there whole, in its stored form. So that `kexat` can tell this case from another key, the core's answer for such a conflict also says whether the row holds the stored key; for a row with neither an item id nor a host in the file, point 3 holds.
   - *Skipped rows are compared once more.* After the commit, or when the owner ticks nothing, `kexat` sends for comparison again the rows that the checklist showed as skipped and that were not sent at the commit, except one that point 3 excludes. It does so before the closing text. This is a comparison like the first one, with its size limit, its counter and its log entry. A row counts as already held only if this answer says so too. Every other one is named with the rows left out. A row is therefore compared at most twice, for the checklist and then either at the commit or here, and a file of up to 6,000 rows fits the limit of 12,000 rows in 24 hours once. If this comparison is refused or does not end, for whatever reason, the closing text says before the offer to delete how many skipped rows were not checked again.
   - *The closing text* counts the rows left out under "Not imported", with the reason "changed in Kexat meanwhile" or "conflict". It gives the advice of the next point for each of them. After a large file, the limit on compared rows can delay a second run by up to 24 hours (amendment on import limits).
   - *What the owner is advised.* This list is the only place for the advice, except for a key that Kexat already holds, whose advice is in the point on an API-key row and the host. It also replaces the advice for a login in step 4 of the amendment on importing only usable records. The checklist uses it for a row that is a conflict at the comparison, and the closing text for every row left out. The first line that fits a row holds:
      1. The owner ticked another row of the file with the same fingerprint, and this row is an API key or a login with the same host and username as that one (compared as in the point on matching). For a login the text says that the file holds two rows for this login and that the owner chose the other one, and it advises nothing, because setting the value of this row would undo that choice. An API key can be saved by hand as a new record.
      2. The reason is "changed in Kexat meanwhile": the owner can run the import again.
      3. This row and another row of the file are a pair as in line 1, but neither is ticked, and the core does not answer "conflict" for this row: the owner can tick one, for a login the one with the current password. The closing text says to run the import again for that.
      4. An API key that Kexat is not known to hold: the owner can save it by hand as a new record. The text never advises to set it on a saved record, because that record can have a host that an agent chose, and its host cannot be changed.
      5. A login, and Kexat holds one or more logins with the exact host and username of the row: the saved password can be newer than the one in the file. Only when the file has the current password does the owner set it on the saved login, or delete that login and import again, because a second record for one account would leave agents without a clear match. When several are saved, the owner keeps the one with the current password and deletes only the others with this username. The text gives the look-up with the host and its port (`kexat find`) and tells the owner to check the username with `kexat reveal` before setting a password or deleting a login, because an agent can have saved another login for that website under a name that looks right.
      6. Every other login. If the row has a host, the text gives the same look-up and the same check of the username, because the core does not say whether another saved login has this host and username. If one has, line 5 holds, but without deleting that login to import again, which would end in the same conflict. Otherwise the owner can save the login by hand as a new record.
   - This is an exception to "the import is all or nothing" (item 14, PRD OQ-126 and the SA/S-13 row). Who decided which part of it is said at the start of this section. Without it, an agent that keeps changing one record could stop the whole import every time. The closing text names each row that was left out, and for a skipped row it also counts the parts that 0.1 cannot use, such as an authenticator seed.
   - One more demand limits it: the core decides which rows are left out once, before it writes the first one, in the transaction of the commit. The rows that remain are then written completely or not at all. If the import fails for any other reason, nothing of it is written.
   - The version id is one more field of the row element of the import set hash: field 11, "Expected version id", optional (rule 9), 1 byte, then 16 raw bytes (rule 8). It is present exactly for a ticked change or possible change, so the hash covers what the owner ticked.
   - Two readings of that layout are settled with it. The number of rows (field 2) is at most the import row limit that is in force; 2,000 is the starting value of that limit, and a changed limit does not change the layout. A field that the file gives as an empty text is absent (0x00), as in a saved record (ADR 0051, note of 2026-12-27 on empty texts); the name is the exception of point 3.
6. **Stated limit.** The tick protects the owner from an old file. It does not protect a record from an agent. The core cannot tell an import of the owner from one that an agent sends (item 4), so an agent can send a row as ticked. Under Free an agent can replace a value with `set_value` as well; through an import it can replace as many as the import limits allow, as before this amendment. The earlier version is kept in both cases.

**Options considered.**

- Replace without a question, as item 26 had it: rejected, because an older file overwrites a newer password.
- Never replace by import: rejected, because the owner could not bring many changed passwords into Kexat at once.
- Compare the dates of the file and of the record: rejected. Not every format carries a date, and a wrong clock would decide.
- Carry the time of the comparison instead of the version id, and leave a row out when its record got a version since: rejected. The answer would tell nothing new, but a clock that is set back in between would let a newer value be replaced.
- Carry the version number instead of the version id: rejected. Every record starts at number 1, so a record that was deleted and imported again could pass the check, and the number together with the match would tell more than the exception to PD-10 allows.

**Tests.**

- A password that an agent changed after the first import: the same file, imported again, shows the row as a change, unticked. Without a tick the agent's password stays current.
- The same row, ticked: a new version holds the password of the file, the stored seed stays when the file has none, and the earlier version can be restored. A ticked row with a new seed and no password keeps the stored password, and one with another name keeps the stored name.
- A row that differs only in its seed, only in the algorithm, only in the digits or only in the period is a change, and so is one with a password, or with a seed, that the record does not have; one that differs only in its name or username is skipped, and the stored ones stay.
- A row without a seed, with and without a stored seed, gets the same answer. A seed in the file outside the 0.1 set leaves the stored seed.
- Between the comparison and the commit an agent changes the value; deletes the record; deletes it and imports the same fingerprint with another password. Each time the row is left out and reported, and every other row is written. In a second case the core is stopped, and in a third the disk is full, while the remaining rows are written: none of them is there afterwards.
- The same account from an export that gives an item id where the first gave none, from one the other way round, and with a new item id, each with an old, the same and no password: a conflict each time, no second record, and the stored password stays. The same against a record that no import made. A saved login without a username, and a row without one and with a new item id, at one host: a conflict. `Bob@x.com` against `bob@x.com`, and a username with a space at its end: a conflict. Another username, another port or no username at that host: a new record, and the checklist says that Kexat already holds a login for this website. A row for port 443 when the saved login is at port 8443: the same line. More than ten hosts that Kexat does not know: each look-up gets its answer, or the row says that it got none. Two rows of one file with the same host and username and different item ids: both say that the file holds two logins for one account.
- An API-key row with no match for a host whose key an import made: the checklist says so, and the row can be ticked. The same for a host whose key no import made, with the same and with a new key, and with the host only in the file and only confirmed by the owner: a conflict each time, and nothing is written.
- An API-key row with neither an item id nor a host in the file that matches a record but holds another key, and one with no key field picked: the answer is "conflict", with no host, port, header name or prefix in it. With the stored key, the answer names them. The same row at the commit, with any confirmed host and another key: "conflict" and nothing more.
- One case for each line of "what the owner is advised", among them an item id that matches a record at another host while a login for the same account is saved, a pair with none ticked beside a saved record, and a pair with one item id and two accounts, in the checklist where the row is a conflict at the comparison, and in the closing text; a row that became a conflict only at the commit gets its advice in the closing text only. For an API key, a saved record with another host among them, the advice is never to set the key on a saved record. For a login of line 5, and of line 6 when the row has a host, the text shows the look-up with host and port and the check of the username.
- Two imported records with the fingerprint of the row, at the comparison and at the commit: the answer says only that more than one matches, with no host, port, header name, prefix or version id. For an API-key row with neither an item id nor a host: "conflict" and nothing more, whatever its key.
- `find_secrets` with a URL without a port finds the record at port 443 only, and with a bare host the records at every port. `http_request` for a port other than the record's is refused with and without a `ref`.
- A record changes, or is deleted, after its row was skipped, with rows ticked and with none: the closing text names it and does not count it as held. The limit on compared rows is reached before that check, and another import holds the one place (`vault_busy`): the closing text says how many rows were not checked again. A possible change that was ticked with the stored key is not compared a third time.
- An API-key row whose header name alone, and whose prefix alone, differs from the matched record, each with the same and with a new value: a conflict at the commit. The same for a row with the same export item id and host and another port. A matched row with neither an item id nor a host in the file, before its key field is picked: a conflict.
- What the checklist shows for a change and for a possible change: the fixed line each time; the notice "value changed" when exactly one record covers the host, and no notice when several do.
- A row with an empty name: with a host it is saved under the host, without one it cannot be ticked.
- An API-key row with an item id or a host in the file, compared without its key field: a possible change with a version id; ticked with a new key it makes a new version, and with the stored key it is skipped.
- Two rows with one fingerprint: at most one can be ticked, and a set that holds both is refused with nothing written. When an earlier import made a record from the first, the second is shown as a change too and the first as skipped (with the second ticked, the closing text says that the owner chose the other row, and advises nothing), or the second as a conflict when it is an API-key row with neither an item id nor a host in the file.
- A ticked change, and an agent stores exactly the value of the file before the commit: the row is skipped and reported as held.
- A login row with a host and no item id whose fingerprint two imported records have: line 5 of the advice, never to save it by hand.
- A login row without a host, beside a saved login without a host and with the same username: no conflict from the comparison by host and username.
- An API-key row with the item id of a record, another host, port, header name or prefix, and another key: a conflict at the commit, and neither the checklist nor the closing text says that Kexat already holds the key.
- A login left out because its record changed: the closing text says to run the import again.
- A row with another username and the same password: skipped, and the fixed line appears before the offer to delete.
- An agent changes the value after the comparison and before the look-up of the notice: the row is left out at the commit.
- Between the comparison and the commit, for a row that had no match: an agent saves a login for the same host and username; imports the same export item id with its own host; imports the same API key, with the fingerprint of the row and its own host; and two deleted records with its fingerprint are restored. Each time the row is left out and named, and no second record is made.
- An agent has imported the same API key, with the fingerprint of the row and its own host, before the owner's comparison: the checklist and the closing text name that host. A row that the checklist shows as a conflict cannot be ticked, and a final message that holds one all the same writes nothing for it.
- The same host with two ports and the same username: two logins give two records, and so do two API keys with no item id.
- An API key that Kexat holds for a host of 253 bytes: the checklist and the closing text show that host whole.
- Two API keys with no item id and no host in the file, from two files and with the same username, or none: the second is a conflict, and the first one, imported again, is skipped.
- A ticked change with an empty username keeps the stored username. A skipped row with a seed that 0.1 cannot use is counted among the parts left out.
- A row without a version id that is a change at the commit, and a version id on a row that matches no record: nothing is written for that row.
- Import set hash vectors: a login row and an API-key row, each with field 11 present and absent; field 10 with a host that names a port, with one that names none (443), and with no host; refused: port 0 and 65,536 in field 10; an empty username in the file gives the same bytes as a missing one.

## Amendment (2026-12-28): the core restarts at the end of the two root steps that replace every key (ADR 0061, Proposed)

**Status of this amendment: Proposed** with ADR 0061, and accepted only with it. "Rule" means a rule of the Decision of ADR 0061.

It adds to two amendments of this ADR: the one of 2026-12-22 on restore over a live vault with that of 2026-12-27 on a restore whose commit cannot be made durable, and the one of 2026-12-27 on a new recovery key. It takes effect only with them. Rule 9 of ADR 0061 holds the whole rule; in short:

- When `restore` or `new-recovery-key` has held a key that the vault in force does not use, the core process ends after the step, whether it committed or not. The new process opens the vault, if there is one, by itself.
- Everything that only this process can prove or delete comes first. Work that is left for later tries is not waited for.
- **What changes in the text above.** Point 9 of the amendment on a new recovery key says that the core ends the hold and serves agents again after the commit. Now the hold lasts until the process ends, and the new process serves them. After a step without a commit that ends the process, agents get `vault_busy` until then too. The closing message also says that Kexat restarts.
- **What does not.** A step that leaves the vault `held` or `degraded` ends no process, so `held` is never left by a restart that Kexat makes, and the tries after a disk error keep the values that they need. While a commit cannot be made durable, the core closes the databases and wipes the keys as rule 2 of that amendment says; rule 13 adds that it checks the result of each close. Copies that no wipe reaches (SEC 6) can stay in memory until the next start. The test of that wait asks that no key of either generation is in the memory of the core. Three kinds of copies may be excused there, and no other: key schedules, stack copies of the hash and HKDF crates, and what the `age` crate leaves. They are excused only in freed memory or on a stack, once Kexat has dropped the object that they came from. Key schedules means those of the cryptography crates, not those of SQLCipher, and the decrypted stream of `age` is not excused. Every other copy fails it: any key in the memory of SQLCipher or in its page cache, an export, a decrypted snapshot, a copy in Kexat's own code. The test also counts the opened and the closed connections of both generations, and one that is open, or whose close did not succeed, fails it. To excuse the three kinds loosens the words of that test, so the maintainers decide it with this amendment; until then the test holds as written.
- **The gate** is the new row `SA/S-33`. It joins the 0.1 rows and runs nothing until PRD OQ-200 is decided. SA/S-21 and SA/S-24 keep their criteria.
- **Stated cost.** Agents are refused for one start longer. If the core had started less than 10 seconds before, they wait for the rest of that time.

No guard is loosened and no security claim is added.

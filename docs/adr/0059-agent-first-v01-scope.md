# ADR 0059: Agent-first 0.1 scope: an agents' own password manager with no Mac app, one guard level and automatic unlock

## Status

Proposed 2026-12-21. Splits the first release into a 0.1 release, with no Mac app, no Touch ID and no Secure Enclave, and a 0.2 release that brings them back. The decision rows it changes are raised to maintainers as PRD section 21 rows OQ-115 to OQ-132; until they are ruled and this ADR is accepted, every accepted ADR, PD row, SA and SEC section stays in force as written, and nothing of 0.1 is built (AGENTS.md section 5 step 7). Each accepted ADR this one changes carries a dated amendment of 2026-12-21 that points here and states the change as proposed.

## Date

2026-12-21

## Context and problem

The first release as designed (PRD section 18, IMPLEMENTATION_PLAN section 1.1) is a vault the owner guards with Touch ID: three guard levels (Free, Ask, Never, PD-09), a Swift app that holds the Secure Enclave keys and shows the approval popups (ADR 0044, ADR 0009, ADR 0011), a lock at every start that only Touch ID opens (PD-04, PD-52), owner-only powers behind Touch ID (PD-06, ADR 0037), owner review of agent changes (PD-86), the Seal (PD-64, ADR 0048), and the website login, signup and passkey work through a Chrome extension (ADR 0052). Its design-changing gate spikes include F1/SP-1, F1/SP-14 and F1/SP-16 and the Touch ID rows that run only on the project's one Mac in the separate test account (PD-98), several of them blocked on PRD OQ-106; F1/SP-14 also carries the question of key confinement without a paid Apple account (ADR 0043).

The product the owner wants first is narrower: the agents' own password manager. Agents create, use and change the accounts and keys they need for their own work; the owner keeps their existing password manager for daily use (PD-49). For that product the Touch ID guard is the part that costs the most to prove and gives the agent the least, and it is the part that keeps the first build behind the host-only spikes.

The problem: define a 0.1 release that ships the agent vault without the Mac app, Touch ID and the Secure Enclave, keeps every guard that does not depend on them, states plainly what it gives up, and moves the rest to a 0.2 release without deleting it from the design.

## Requirements and constraints

- PD-49 stands: Kexat is the agent vault only.
- Section 3 rule 3 of AGENTS.md stands for everything 0.1 keeps: no guard is weakened inside 0.1; a guard that 0.1 does not ship is moved to 0.2 by this ADR and the PRD rows, not stubbed, flagged off or bypassed in code. No "test mode", "trust anything" or "skip Touch ID" path exists in any binary (ADR 0036): a 0.1 binary has no Touch ID path at all, and a 0.2 binary has no path that skips it.
- The courier rules of section 3 rule 3 stay unchanged (ADR 0050, PD-59, PD-71): destination only from the record, the secret only in its one recorded header, no redirects, the reply scrubbed, one fresh process per job, no reach into the vault.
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

Stated limits of 0.1 (they go to SEC 11.2 and the 0.1 rows of SEC 11.1, and are never softened):

- One tricked agent can read every website password in the vault and use every API key at its recorded host. In 0.1 every secret is Free and the agent space is shared.
- A program of the owner account that is not an agent can do the same, because without Touch ID the core cannot tell the owner, an agent and any other owner-account program apart.
- After a restart the vault opens with no owner step. A copy of the vault's files together with the key held by the vault role account opens the vault on any Mac; root defeats it; the claim that a copy of the files is useless without this Mac's Secure Enclave is not made for 0.1.
- No Seal and no lock in 0.1: the owner's containment control is to stop the vault service as administrator, or to uninstall.
- Agents can change and delete any record. Deleted records and every earlier version are kept and restorable, and no command erases history; the vault grows until the write limit and the storage limits refuse further agent writes.
- CAPTCHA and email or SMS signup verification are not solved; TOTP codes are, and only for seeds saved in Kexat.
- A lost paper recovery key makes every backup unopenable.

Operational: the install runs in the owner's terminal, once, with the administrator password typed by the owner in person (AGENTS.md section 4: no agent enters an administrator password). The recovery key is shown once in that terminal; an agent that reads that terminal sees it, which is why the owner, not an agent, runs the install.

## Evidence

- VERIFIED (repository, 2026-12-21): PD-04, PD-06, PD-08, PD-09, PD-10, PD-14, PD-16, PD-18, PD-20, PD-21, PD-22, PD-33, PD-38, PD-49, PD-52, PD-64, PD-67, PD-68, PD-70, PD-86, PD-87 to PD-89 and PD-91 exist in PRD section 3 with the meanings this ADR changes; the M1 entry criteria in IMPLEMENTATION_PLAN section 7.1 require F1/SP-14, F1/SP-16 and SA/S-10; SA/S-10 is marked blocked in IMPLEMENTATION_PLAN section 2.3 Group C; no spike has run (`experiments/` holds only its templates).
- VERIFIED (repository, 2026-12-21): SEC 11.1 rows for Ask approval, the restart lock, Secure Enclave binding, Never, "Agents cannot delete secrets", website login and passkeys each depend on the app, Touch ID or the extension, so 0.1 cannot carry them.
- UNVERIFIED: that a key file readable only by the vault role account is out of reach of owner-account programs that hold Full Disk Access; TM/SP-01 and F3/S3 decide it, as they already do for the vault files (SEC 11.1, the "program running as you" row).
- UNVERIFIED: the Credential Exchange Protocol (CXP) import named for 0.2 is reported, as of 2026-12-21, to be offered by a macOS 26 API and shipped by Bitwarden; it is not checked against a primary source and needs a paid Apple account to test, so it is a 0.2 item only.
- UNVERIFIED: the export formats of Bitwarden (JSON) and 1Password (CSV) as of 2026-12-21; the import spike F5/SP-8, re-scoped below, fixes them against real exports before the parser is written.

## Decision

Adopt option 2 as the 0.1 release. Each item below is proposed; the PRD section 21 row that raises it is named.

1. **Scope and product (OQ-115).** 0.1 is the agents' own password manager. Storage, the key hierarchy below the vault key, the log and the backup format are unchanged.
2. **Automatic unlock (OQ-116).** The core unlocks by itself at boot and after every restart, crash and update. The key that opens the vault is held in a file of mode 0600, owned by the vault role account (`_kexat`), in that account's state directory under the install root; it is not in the owner's login keychain (a daemon has no data protection keychain, AGENTS.md section 3 rule 9) and needs no crate beyond the standard library. No further wrap is added around it, since a wrap whose key sits beside it would be a construction with no gain (AGENTS.md section 3 rule 1). This replaces the lock at every start (PD-04, PD-52) for 0.1. There is no logout lock in 0.1: the vault is a system daemon that runs independently of the owner's login, so ADR 0012 does not apply until 0.2. The Seal (PD-64, ADR 0048) is not in 0.1, because only Touch ID unseals; it returns in 0.2. Stated limit: root, and a local APFS snapshot (SEC 11.2), obtain the key file and the database together. The key hierarchy is otherwise unchanged; the Secure Enclave wraps of ADR 0008 and ADR 0009 return in 0.2.
3. **One guard level, Free (OQ-117).** Ask and Never move to 0.2. Every record is Free. PD-09, PD-10 (Never indistinguishability), PD-52 (the approval popup), PD-68 and PD-72 (the starting-level setting) and PD-87 to PD-89 do not apply in 0.1, because there is no other level to start at.
4. **Agents own records (OQ-118).** Create, change and delete by an agent take effect at once. There is no owner review step (PD-86) and no owner-only power (PD-06, PD-08, PD-33): without Touch ID the core cannot tell the owner from an agent, so 0.1 does not pretend to.
5. **History kept (OQ-119).** Every earlier version and every deleted record is kept and can be restored. No command clears or erases history in 0.1 (PD-21's clear with Touch ID moves to 0.2).
6. **Write limit kept, raised (OQ-120).** The write limits of PD-38 stay as a runaway guard; the 200 writes in any 24 hours limit is raised well above 200, the number set during the build from measured agent use, and recorded by an amendment of this ADR. The per-value and kept-storage limits stay.
7. **One shared agent space (OQ-118).** Every agent sees and uses every record. The creator recorded on a record is a label, not a lock.
8. **Blind courier use kept.** API keys are used through the courier under the courier rules of AGENTS.md section 3 rule 3, unchanged.
9. **Destination fixed at save (OQ-121).** A record's host is fixed when the record is saved and never changes: there is no change command and no "copy to a new host" command in 0.1. Changing a destination returns in 0.2 as an owner action with Touch ID.
10. **Generated passwords; blind and visible (OQ-122).** Kexat generates passwords (PD-67). A website password is returned to the agent and is visible to it. An API key stays blind: it is always saved with the mark "blind". Each secret carries a mark, "blind" or "visible to agent", fixed at save and never changed; a blind secret is never returned to an agent.
11. **TOTP (OQ-123).** TOTP is in 0.1. The seed stays in Kexat and an agent receives only the current code. An agent sees the seed once, at 2FA setup, when it saves it. Email and SMS codes are not covered. This changes PD-70 and the closed item "authenticator code fill" of AGENTS.md section 3 rule 10. It depends on a separate amendment of ADR 0045, written and reviewed under the ADR 0042 gate in its own pull request before any TOTP code: it confirms `hmac` as its own allowlist entry, adds `sha1`, names HOTP and TOTP (RFC 4226, RFC 6238) as constructions, and checks them against the RFC 6238 Appendix B vectors and an independent implementation. This ADR does not admit any crate. The time step reads wall-clock time through the one clock interface (AGENTS.md section 7.1, SA 12).
12. **Two role accounts; parser helper cut (OQ-124, OQ-131, OQ-132).** 0.1 has two role accounts: the vault (`_kexat`) and the courier (`_kexat-courier`). The parser helper (`kexat-parse`, ADR 0004) is not in 0.1; on acceptance this ADR supersedes ADR 0004 for 0.1, and ADR 0004 returns with the helper in 0.2. Each helper job gets a home:
    - Agent-shaped data (the `fields` job for URLs and headers, the `names` job, the signup password rules, and the new TOTP seed intake of an `otpauth` URI and base32) is parsed in the `kexat` process under the owner's user, which holds no vault key, as MCP JSON already is (SA 3).
    - The core reads only flat, length-prefixed, fixed-field frames, through one decoder with a size cap, a depth cap and a typed error (AGENTS.md section 7.1). This places the socket frame decoder in the core and closes IND-06 for 0.1.
    - The `import` job moves to `kexat` (item 15).
    - The `restore` and `manifest` jobs are parsed in the core only after authentication: a backup only after the age decryption succeeds, an update manifest only after its Ed25519 signature verifies. This narrows the DP-1 rule of the ADR 0004 amendment and is raised on its own as OQ-131.
    - The update check stays as PD-69 and PD-71 set it, a courier job with no secret.
    - The courier handles web data.
   **Peer admission (OQ-132).** With F1/SP-16 in 0.2 and no app, the core admits a peer on its sockets by the peer's uid (`getpeereid`) plus the peer floor and the protocol version, not by audit token and code identity (SA-D5) as in 0.2. The courier channel keeps its peer checks on both sides by uid. Stated limit: this equals the 0.1 limit that any program of the owner account counts as an agent.
   The administrator password is typed once, at install, by the owner.
13. **No Mac app and no web app (OQ-125).** 0.1 has no Swift app (ADR 0044's app side) and no localhost web app. The owner uses the `kexat` command in a terminal. `kexat` therefore holds secret values in 0.1 (import plaintext, a revealed visible password, a TOTP code), only in the secret buffer type (AGENTS.md section 7.2) and only for the one call; this amends ADR 0018's "the shim holds no secrets" for 0.1. The terminal checklist needs raw mode: the termios calls through `libc` sit in the one reviewed `unsafe` crate behind a safe wrapper that restores the terminal on every exit path, as ADR 0044 allows for an OS call without a safe binding and as ADR 0057 recorded for `_exit`; it is not a second `unsafe` site. Output goes through `std::io::Write`, never the print macros (AGENTS.md section 3 rule 4). **JSON.** No JSON crate is admitted. `kexat` has one hand-written JSON decoder with caps on size, depth, element count and string length that rejects duplicate keys, trailing bytes and invalid UTF-8; MCP and the import share it, it joins the F2/S-1 fuzz gate, and it follows the precedent of ADR 0056 (CBOR without a library). Only the unencrypted Bitwarden JSON export is read; the password-protected export needs a key derivation outside the ADR 0045 set and stays with the helper in 0.2 (F5/SP-8).
14. **Terminal import (OQ-126).** Import is a checklist in `kexat`. Formats: Bitwarden JSON, 1Password CSV, and a generic CSV with automatic column matching; no `.1pux`. Accounts the checklist judges risky start unchecked. The screen shows how many passwords agents will be able to read. Nothing is written until the owner chooses Import; the import is all or nothing and idempotent; Kexat then offers to delete the export file. This changes PD-16, which accepts only Bitwarden's password-protected export and refuses plain JSON and CSV; OQ-126 raises it.
15. **Where the import parser runs (OQ-127).** The export file is hostile input. Its parser runs in the `kexat` process that the owner starts in the terminal, under the owner's user, never in the core and never in the courier. It is a total function with caps on file size, record count, field length and nesting depth, it rejects rather than repairs (AGENTS.md section 7.3), and it joins the F2/S-1 fuzz gate. It hands the core only the records the owner checked, each sent as an ordinary create request through the core's one strict capped decoder, so the core parses nothing of the export format. Reason: the file is already readable by every program of the owner account, so a parser exploited by a hostile export gains only what an owner-account program already has (the second stated limit above); running it in the core would put a hand-written parser in the process that holds the vault key, and running it in the courier would give the courier a job that reaches into the vault, against ADR 0050. Stated limit: the plaintext of the export passes through an owner-account process, as it already sits in an owner-account file.
16. **Backups and recovery key (OQ-128).** Backups stay as PD-18 and ADR 0015 set them, in format and schedule. The recovery key, in the PD-20 format, is shown once at install in the owner's terminal and is never stored; it is written to the controlling terminal (`/dev/tty`), not to standard output, and the screen is cleared once the owner types it back to prove it. No claim is made about terminal scrollback. This changes PD-20 and the wording of AGENTS.md section 3 rule 4 for 0.1. With no app, the step that ADR 0015 gives the app, copying the finished ciphertext to copy 1 and copy 2, is done by `kexat` under the owner's user on the schedule the core sets; it handles ciphertext only. The owner, not an agent, runs the install. PD-14's five hand steps become: install with the administrator password, write down the recovery key and type it back, pick the backup folder, and run the import.
17. **0.2 and later.** 0.2 brings the Mac app, Touch ID and the Secure Enclave, Ask and Never, owner-only records, destination change with Touch ID, the Seal (PD-64, ADR 0048), the lock on restart, and CXP import. Later: the Chrome extension and bridge, passkeys (PD-89 to PD-91), SSH signing (ADR 0022). Their design stays in the records as written, marked 0.2 or later.
18. **Spike gating (OQ-129, OQ-130).** No pass criterion changes. New rows get new IDs (AGENTS.md section 6).
    - Design-changing gates for 0.1, all in a disposable guest: TM/SP-01 (alias F3/S3; same-user reach of the vault files, now also the vault key file), a new row SA/S-12 (0.1 courier isolation and launch: the pass criteria of SA/S-10 less only its cells that need Touch ID, an approval or a grant), and F2/S-6 (the courier's HTTP client; SA/S-3 if F2/S-6 fails or under ADR 0057). SA/S-10 is not split or softened: it stays as written and gates 0.2, because its cells that name Touch ID or an approval wait on PRD OQ-106.
    - Gates only for 0.2: F1/SP-1, F1/SP-14, F1/SP-16 and every row marked host (the Touch ID and Secure Enclave rows); SA/S-1 (logout lock).
    - Not gating 0.1 because their work is cut or later: SA/S-2, TM/SP-28 and F2/S-3 (parser helper; F2/S-3 tests the helper's launch shape and sandbox, while the courier's sandbox is covered by the isolation criteria and the recorded sandbox allowances of SA/S-10, which SA/S-12 copies); SA/S-11 and the browser rows (later); F4/S4 (SSH, later).
    - Every other Wave 2 and Wave 3 gate that guards work 0.1 still builds (for example F3/S1 installer, F5/SP-1 to F5/SP-4, F5/SP-6, F5/SP-10, the F5/SP-11 design pass, F2/S-1, F2/S-4, F2/S-5, F4/S1, F4/S2, F4/S3, F3/S4, F3/S7, the QA/S rows) stays a gate before that work, unchanged. F5/SP-8 (password-protected Bitwarden export decrypted in the helper) stays as written and gates 0.2; a new row SA/S-13 (0.1 terminal import parse) gates the import of items 14 and 15. F4/S7 (the Never claim) moves with Never to 0.2.
    - The M1 entry criteria for 0.1 drop F1/SP-14, F1/SP-16 and SA/S-10 and take SA/S-12 instead; the 0.2 milestones carry them.
    - Guest macOS versions: some rows name a guest macOS version newer than the project's Mac can run today (for example F3/S3 names 27.3, and SA/S-10 names 15, 26 and 27). The criteria are not changed; OQ-130 raises how such a row is run.

## Consequences and accepted compromises

- The 0.1 SEC 11.1 is narrower: the Ask, restart-lock, Secure Enclave, Never, agent-deletion, website-login and passkey claims are not made for 0.1. The API-key claim keeps its courier conditions, and loses the hand-over switch wording because 0.1 has no Touch ID switch: a blind secret is never handed over.
- The stated limits in Security and operational implications are accepted for 0.1.
- The Touch ID design is kept and moved, not deleted; 0.2 needs its own milestone plan and its gates as written today.
- New work: the key file under the vault role account, the blind and visible mark, TOTP code generation (RFC 6238 is HMAC over the stored seed, usually with SHA-1, which the ADR 0045 set does not name; the crate choice is an ADR 0045 amendment with test vectors and the ADR 0042 review, raised with OQ-123), the terminal import checklist and parser, and the `kexat` backup copy step.
- The parser helper's protocol, sandbox profile and role account stay designed and unbuilt.
- The platform floor of ADR 0031 (Apple silicon, macOS 15 or later) stays; 0.1 does not use Touch ID, so a Mac without working Touch ID can run 0.1, and the floor's Touch ID part applies from 0.2.
- Uninstall in 0.1 (ADR 0034): remove-everything is confirmed in the owner's terminal and needs the administrator password the owner types in person, as the uninstall needs it anyway; the Touch ID confirmation returns in 0.2. Raised with OQ-125.
- Peer admission on the app socket (ADR 0007) has no peer in 0.1, since there is no app; the socket peer checks for `kexat` and the courier stay as written.

## Revisit conditions

- TM/SP-01 or F3/S3 shows that an owner-account program can read the vault key file: 0.1 does not ship as written; maintainers decide.
- SA/S-12 or F2/S-6 fails: its named fallback, or a new ADR.
- Measured agent use shows the raised write limit is too low or too high: an amendment sets the number.
- Maintainers rule against any of OQ-115 to OQ-132: this ADR is amended or rejected.
- 0.2 planning starts: a new ADR or an amendment sets its milestones.

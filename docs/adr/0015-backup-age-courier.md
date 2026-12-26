# ADR 0015: Backup: age v1 hybrid recipient via pinned reference binary, app as courier, names bound to manifests

## Status

Accepted 2026-12-07 (decision panel F5, SA-D7). Pending spike F5/SP-4 and internal cryptography review (ADR 0042); F5/SP-5 retired (PD-53); F5/SP-6 applies to the age binary only and no longer gates the design (amendment of 2026-12-09). Amended 2026-12-07 (REL-04, REL-06, REL-11, REL-15, REL-16, SEC-06; DP-10, DP-1; PD-31, PD-37; see Amendments). Amended 2026-12-08 (PD-46, see Amendment): external review gate superseded by ADR 0042. Amended 2026-12-08 (PD-47, see Amendment): age binary check has no Team ID. Amended 2026-12-09 (PD-50, PD-51, PD-53, see Amendment): the `age` crate in the core replaces the age child; backup cuts. Amended 2026-12-11 (see Amendment): one statement of the cadence; where restore decryption runs raised as PRD OQ-53. Amended 2026-12-11 (see Amendment; its content is Proposed): F5/SP-6 re-scoped for the `age` crate stays a Gate. Amended 2026-12-22 (see Amendment; its content is Proposed): byte layouts of the backup MACs and file-name tags for release 0.1. Amended 2026-12-21 (see Amendment, agent-first 0.1 scope; accepted with ADR 0059 on 2026-12-21): in 0.1 a `kexat` LaunchAgent, not the app, copies the finished ciphertext, and every change follows the agent cadence; the age construction and manifest rules are unchanged. Amended 2026-12-22 (see Amendment, the backup queue bound does not apply in 0.1; Proposed, pending PRD OQ-165): no size or time stop on the core's backup files in 0.1. Amended 2026-12-24 (see Amendment, form of the published derivation script; accepted 2026-12-24 by the CTO session, PRD PD-139): one Python 3 file with the standard library only. Amended 2026-12-24 (see Amendment, command and limits of the published derivation script; accepted 2026-12-24 by the CTO session, PRD PD-143): the command is `python3 -I -S`, and stock `age` opens the archive and does not unseal the secret values in it, which narrows "readable without our product". Amended 2026-12-25 (see Amendment, release test and environment variables of the published derivation script; accepted 2026-12-25 by the CTO session, PRD PD-153): the release test checks the opened archive, three more start-up cases run on macOS, and one more limit is stated. Amended 2026-12-25 (see Amendment, the snapshot image is compared with the live database by content; Proposed): the row counts of the pre-encryption self-check give way to a comparison of every table, row and column. Amended 2026-12-26 (see Amendment, when the core writes the backup files of closed log segments; Proposed): the making of a snapshot writes each missing segment file first; the close of a segment writes none.

## Date

2026-12-07

## Context and problem

PD-18 requires an encrypted backup in a cloud-synced folder the owner already uses (copy 1) and a strongly advised external drive (copy 2), rewritten after every change, readable with the recovery key on a new Mac (PD-19, PD-20), with no company backup service. The core account cannot write the owner's cloud folders, so the owner-session app must move files. Backups must be a standard format (no custom cryptography) and must resist agents that can copy, delete, swap or rename the files in the folder.

## Requirements and constraints

- PD-18, PD-19, PD-20, FR-35 to FR-39, SEC-13, FS-05, NFR-03, NFR-06.
- PD-26 with PD-18: the app courier is unavoidable.
- F5 RT-5, RT-7, RT-8, RT-9, RT-13, RT-15.

## Options considered

| Option | Summary | Outcome |
|---|---|---|
| B-1 | age v1 with the hybrid `mlkem768x25519` recipient, identity seed derived from the recovery key by HKDF, via a bundled reference age binary | **Chosen** |
| B-2 | age with the classic X25519 recipient | Deprecated for encryption by the format's author; harvest-now-decrypt-later for years-long cloud copies |
| B-3 | age with the scrypt recipient | Advised against for automated systems; core would hold a key opening every surviving backup |
| B-4 | Own envelope from CryptoKit parts | Custom cryptography; readable only by our tool |
| B-5 | Copy of the SQLCipher file | Ties backups to one SQLCipher major version and to the live key, which PD-19 rotation replaces |

Sub-decision SA-D7: run age as a short-lived child of the core account, not in the helper and not in Swift.

## Trade-off analysis

The reference age implementation is the format's own tool, so a stock `age` can decrypt a backup given the published derivation, which satisfies "readable without our product". A Swift age implementation would be protocol code Kexat must get exactly right (F2 RT-9) and would not cover the post-quantum recipient below macOS 26. Running the Go binary as a core child keeps plaintext snapshots and the derived identity out of the helper (finding F2 RT-9) and avoids a Go wrapper. The residual is a hostile file exploiting age while it runs with core-account file access; the vendored Go wrapper is the fix if F5/SP-6 forces the wrapper anyway. The courier model trades availability (backups need the app running) for the ability to write the owner's folders.

## Security and operational implications

- Snapshot: age v1 to one `mlkem768x25519` recipient; plaintext is a ustar of `manifest.json`, `manifest.hmac` (HMAC-SHA256 under K_auth), `vault.sqlite` (plain export via `ATTACH ':memory:'` and `sqlite3_serialize`, never a file path), and `pad` to the next 1 MiB. No compression.
- Names: `<vid8>-e<epoch>-<logcount>-<UTCtime>-<head8>-<tag>.age` with tag = first 16 bytes hex of HMAC-SHA256(K_name, `backup-name/v1` || ...). Segments `<vid8>-s<segid>-<tag>.age`; supersession markers (ADR 0017).
- The core checks the binary's code signature (Team ID, identifier) and pinned SHA-256 before each run, passes the recipient on descriptor 3 (never argv), parses the age header after encryption and requires exactly one `mlkem768x25519` stanza, and verifies `manifest.hmac` before parsing anything after decryption. Decrypt uses `-i -` with the identity on standard input.
- Setup finishes only when the first backup restores (canary item check, F5 RT-10).
- Courier: read-only descriptor to the app; the core trusts the app for availability only; warns when copy 1 is not acknowledged within 2 hours or copy 2 is older than 7 days.
- Upload status shown as uploaded only where `ubiquitousItemIsUploadedKey` confirms it (F5/SP-5); Dropbox "written, upload not confirmable" until proven otherwise.
- Retention: current epoch newest two snapshots plus the last of each of the previous 30 local days; cadence per SA 5.4.
- Emergency decrypt without the product: published derivation script piped into `age -d -i -`, never an identity file (F5 RT-15).
- `age -R` accepting a descriptor path is UNVERIFIED (F5/SP-6).

## Evidence

- Decision panels F5 (findings RT-5 to RT-15) and F2 (finding RT-9), as summarised in this ADR; [R5](../research/tech/R5-storage-crypto-backup-import.md); [SYSTEM_ARCHITECTURE 3.10, 4.11, 5.4, Appendix B](../architecture/SYSTEM_ARCHITECTURE.md)
- age project and spec: https://c2sp.org/age ; releases: https://github.com/FiloSottile/age/releases . Checked 2026-12-07: `mlkem768x25519` first appeared in v1.3.0; v1.4.0 is the latest release (1 December 2026 asset timestamps). The design pinned reference age 1.4.x.
- age licence BSD-3-Clause: https://github.com/FiloSottile/age/blob/main/LICENSE ; Go package: https://pkg.go.dev/filippo.io/age ; man page: https://github.com/FiloSottile/age/blob/main/doc/age.1.ronn
- Post-quantum draft: https://datatracker.ietf.org/doc/draft-connolly-cfrg-xwing-kem/ ; CryptoKit X-Wing: https://developer.apple.com/tutorials/data/documentation/cryptokit/xwingmlkem768x25519.json
- Local snapshots: https://support.apple.com/guide/mac-help/about-time-machine-local-snapshots-mh35933/15.0/mac/15.0 ; what Time Machine does not back up: https://eclecticlight.co/2025/05/02/what-isnt-backed-up/

## Decision

Encrypt each snapshot and each closed log segment with the pinned reference age binary (built from source in our pipeline with vendored Go modules, cgo off) to the vault's single `mlkem768x25519` recipient derived from the recovery key. The core runs age as a short-lived child, builds and checks names and manifests, and hands finished ciphertext to the owner app, which copies it to copy 1 and copy 2 and reports availability only.

## Consequences and accepted compromises

- Go enters the build and the allowlist (ADR 0027).
- Backups depend on the app running and on folders an agent can modify; only an unplugged copy 2 survives a hostile program.
- Up to about the last minute of changes and an hour of log entries can be lost with the Mac.
- Old keys open any surviving old backup copy (stated, PD-19).
- Growth is unbounded by PD-21; sizes depend on F5/SP-3 measurements.

## Revisit conditions

- age changes or retires the `mlkem768x25519` stanza: switch the recipient type; old files expire within 30 days.
- macOS floor rises to 26 and a maintained Swift age exists, or the core moves to Rust: replace the bundled Go binary.
- F5/SP-6 shows the CLI cannot take the recipient from a descriptor: use the vendored Go wrapper.
- F5/SP-4 shows the core can write cloud folders itself: reconsider the courier.
- F5/SP-5 shows upload status is unreliable for iCloud too: escalate PD-18 wording.

## Amendment (2026-12-07)

Design-review concerns REL-04 and REL-06. Readings of PD-18 were tracked as the former PRD OQ-39.

- **Pre-encryption self-check, every snapshot (REL-04).** Before encrypting, the core opens the serialised database image, runs an integrity check, recomputes the manifest hash and compares row counts for items, versions and places with the live database. On any mismatch it refuses to write and shows a backup-failed notice.
- **Pipeline self-test, per core build and weekly (REL-04).** The core encrypts a synthetic snapshot from a throwaway database to a throwaway hybrid recipient it generates, decrypts it with the age child and runs the restore verification. This proves the binary, layout, padding and manifest code without the recovery key.
- **Owner restore drill (REL-04).** Only as an optional action the owner starts themselves in the Kexat window, with no periodic reminder. It is the one case outside setup, re-issue and restore in which the recovery key is typed (PRD OQ-32).
- **Log-delta files (REL-06).** A full snapshot is written only after a change to items, versions, places or settings, coalesced. Log-only entries are backed up hourly as an encrypted log-delta file to the same recipient. Restore applies the newest snapshot plus its deltas, and retention counts deltas as part of the snapshot they extend (ADR 0038).
- **Courier queue bound (REL-11).** `tmp/` holds at most one pending snapshot plus the deltas and segments it depends on, capped at 256 MiB; at the cap, or while the last snapshot is unacknowledged for over 2 hours, no new backup files are produced and one notice is shown. Orphaned `tmp/` files are deleted at core start (SA 5.4).
- **Retention guards (REL-16).** Ordering and "newest" use the authenticated log count and epoch, never the wall clock; clock-sensitive deletions are capped at 3 files per destination per day and stop on a detected clock jump; the newest snapshot of the previous epoch is kept until the new epoch is restore-tested (SA 5.4).
- **Unlock is never held by backup files (REL-15, review SEC-06).** Only the name check gates `unlocked`, with a 3-second bound; content hashing runs in the background on files already materialised. Destination and owner-chosen files are opened with `O_NOFOLLOW | O_NONBLOCK`, must be regular files of the recorded size, and are read under a timeout; a refused or timed-out file counts as a missing backup (SA 5.6, SEC 7).

## Amendment (2026-12-07): agent-caused change deltas and restore parsing (DP-10, DP-1)

Decisions on the implementation plan decision points.

- **DP-10.** Agent-caused item changes are captured in encrypted change delta files within 60 seconds; full snapshots are written at most daily and on owner changes. This replaces the F5 RT-14 snapshot cap for agent-caused changes (3 an hour, then one every 10 minutes). A change delta carries the changed item, version and place rows exactly as stored, so values stay sealed under K_val, plus the log entries. The worst-case upload at the TM 11.1 L-2 limit falls from about 200 GiB to about 2 to 3 GiB a month (SA 9.3). Final cadence after F5/SP-3.
- **DP-1.** The decrypted archive from the age child is parsed in the parser helper (`restore` job, SA 4.3); the core verifies the `.hmac` member over the boundaries the helper returns before using any field. The age binary stays a child of the core.

## Amendment (2026-12-07, PD-31, PD-37)

On 2026-12-07 PRD OQ-32 and the former OQ-39 were decided as recommended, with no change. The readings of PD-18 and FR-35 are PRD PD-37: an encrypted backup may be a snapshot plus encrypted log-segment and hourly log-delta files; a full snapshot follows soon after a change to secrets, versions, places or settings (coalesced, and throttled for agent-caused changes), while log-only entries go out in an hourly delta, so up to about an hour of log entries can be lost with the Mac; "checks it really leaves the Mac" holds for iCloud only if spike F5/SP-5 confirms the upload signal, and Dropbox shows "written, upload not confirmable"; a recovery-key re-issue may finish without copy 2 mounted. The optional owner restore drill as the one case outside setup, re-issue and restore in which the recovery key is typed is part of PRD PD-31. "Readings of PD-18 were tracked as the former PRD OQ-39" and the OQ-32 reference above now read as decided by PD-37 and PD-31. Spikes F5/SP-4, F5/SP-5, F5/SP-6 and the ADR 0033 review are still pending.

## Amendment (2026-12-08, PD-46 zero budget)

PRD PD-46 and ADR 0042 replace the external cryptography review gate of ADR 0033 with test vectors checked against independent implementations plus an internal adversarial review recorded before build (ADR 0042). A blocking internal finding blocks build and release. The age hybrid recipient stays on the review list as an internal item, with its published age test vectors. Restore on a second Mac is a test that needs a second Mac: it runs in the local virtual machine with software keys (T2) and the real second-Mac case is deferred to the roadmap or a later tester (ADR 0042, TESTING_STRATEGY). The no-custom-cryptography rule stands, and no guard changes.

## Amendment (2026-12-08, PD-47 no paid Apple account)

Read with ADR 0043. The pre-run check of the pinned age binary no longer includes a Team ID. The core checks the binary's code identifier, its pinned code directory hash recorded at install (spike F1/SP-15) and its pinned SHA-256 before each run. The other steps stand.

## Amendment (2026-12-09, PD-50, PD-51, PD-53)

Read with ADR 0044, ADR 0045, ADR 0014 (amendment of 2026-12-09) and PRD PD-53.

**Age engine (PD-50, PD-51).**

- The core encrypts and decrypts with the Rust `age` crate in process (ADR 0045), to the same single `mlkem768x25519` recipient derived from the recovery key. This replaces SA-D7 (age as a short-lived child of the core) and the bundled Go binary; the revisit condition "the core moves to Rust: replace the bundled Go binary" is met. The `age` crate source names the stanza `mlkem768x25519` (VERIFIED from source, 2026-12-09, ADR 0045); interoperability with the Go reference implementation is UNVERIFIED until the cross-check test passes.
- The pinned Go reference binary, built from source, is used only in tests as an independent cross-check in both directions (crate encrypts, reference decrypts, and the reverse). It is never shipped (ADR 0002 amendment), so Go is a test tool, not part of the release build.
- The pre-run checks of the age binary (code identifier, code directory hash, pinned SHA-256, recipient on descriptor 3, identity on standard input) no longer apply, and spike F5/SP-6 and the F1/SP-15 code directory check for the age binary are moot. The post-encryption header check (exactly one `mlkem768x25519` stanza), `manifest.hmac` verification before anything after decryption is parsed, and the `restore` helper job (ADR 0004) stand.
- **Residual.** On restore the `age` crate parses the header of, and decrypts, a file an agent may have changed, inside the core process instead of a child process. A bug in that path is a trap under PD-04 or worse. Whether this vetted-library parse may run in the core is part of the parsing-rule scope that is open at M0 (ADR 0004 amendment, IND-06).
- Emergency decrypt without Kexat is unchanged: the published derivation script piped into a stock `age -d -i -`.

**Backup cuts (PD-53).**

- **(a) No upload check.** Spike F5/SP-5 is retired. The `ubiquitousItemIsUploadedKey` status line above, the Dropbox "upload not confirmable" label and the revisit condition on F5/SP-5 no longer apply. Kexat shows a plain warning to make sure the chosen folder syncs. The app still reports that it wrote each file; the 2-hour warning when copy 1 is not acknowledged as written stays.
- **(b) Cadence and retention.** One snapshot after changes plus the last 30 daily copies. There are no separate hourly log-delta files: the REL-06 log-delta item above and the PD-37 reading of hourly log-delta files no longer hold, and restore applies the newest snapshot and the closed segments. The retention guards of REL-16 stand, including keeping the newest snapshot of the previous epoch until the new epoch is restore-tested. PD-53 does not address the agent-caused change delta files of DP-10; SA 5.4 keeps them, written within 60 seconds of an agent-caused change, and log entries go out with the next snapshot, change delta or segment file.
- **(c)** The restore test at setup stays: setup finishes only when the first backup restores.
- **(d) Copy 2 advised, not required.** An external-drive copy is recommended; the 7-day copy 2 warning applies only when the owner has set one up.
- **(e)** The recovery key is mandatory.
- **(f)** Backups are automatic. The owner cannot copy by hand a vault that is locked to this Mac's Secure Enclave.
- **Loss bound.** "Up to about the last minute of changes and an hour of log entries can be lost with the Mac" no longer holds as written; for the PD-53 cadence SA 5.4 states that log entries written since the last backup file, up to about a day, can be lost with the Mac.

## Amendment (2026-12-11): one statement of the cadence

This amendment makes no new decision. The DP-10 amendment and the PD-53 amendment above together set the cadence, but read alone the PD-53 text ("restore applies the newest snapshot and the closed segments") omits the change deltas that DP-10 keeps, and the plan's DP-10 row omitted them too. The cadence in force, stated once here and followed by SA 5.4 and IMPLEMENTATION_PLAN DP-10:

- **Owner change** to items, versions, places or settings: a snapshot within 60 seconds, coalescing changes in the window.
- **Agent-caused change:** an encrypted change delta within 60 seconds, coalescing changes in the window, and a full snapshot at most once a day (DP-10, which replaced the F5 RT-14 snapshot cap). This bound on agent-caused backup writes stands until a later amendment sets another.
- **Log-only appends:** no separate log file (PD-53); entries go out with the next snapshot, change delta or segment file, and at the latest with one snapshot a day on any day with appends. Loss bound: log entries written since the last backup file, up to about a day, can be lost with the Mac.
- **Segment close:** one segment file, written once.
- **Restore** applies the newest snapshot, then the change deltas that extend it in order, and the closed segments it lists.
- **Retention:** the newest two snapshots plus the last snapshot of each of the previous 30 days, with the REL-16 guards.
- Final timings and upload figures after `F5/SP-3` (RISK_REGISTER R-22).

**Where restore decryption runs.** On restore and in the `verify_backup` drill, the `age` crate decrypts files an agent may have changed inside the core, which holds the VMK (Residual above). The documents leave open whether that decryption must instead run in a separate process that never holds the VMK; that question sits in the IND-06 scope decided at M0 (ADR 0004 amendment), is listed as open in SEC 13.1 with spike `TM/SP-29` (re-scoped in TM), and is raised for maintainers as PRD OQ-53. Nothing changes until it is answered.

## Amendment (2026-12-11): F5/SP-6 re-scoped for the `age` crate stays a Gate

The content of this amendment is **Proposed** (2026-12-11) and waits for maintainers to accept it; the Decision above and the earlier amendments stand until then. It adds a gate and removes none.

- **The gap.** The Status line and the amendment of 2026-12-09 say spike F5/SP-6 applies to the age binary only and no longer gates the design. [IMPLEMENTATION_PLAN section 2](../architecture/IMPLEMENTATION_PLAN.md), SECURITY_ARCHITECTURE section 12 and the backup claim of SECURITY_ARCHITECTURE section 11.1 use F5/SP-6, re-scoped for the `age` crate in the core (ADR 0045), as the Gate that cross-checks the crate against the pinned Go reference binary. Read alone, this ADR would leave that cross-check with no gate, and a backup that stock age cannot decrypt would break "readable without our product".
- **Rule.** "No longer gates the design" applies to the former binary-only spike. F5/SP-6 as re-scoped in IMPLEMENTATION_PLAN section 2 is a Gate for WP-8 and M3, with the pass criteria written there: the Go reference decrypts what the crate writes, the crate decrypts what the Go reference writes, and the vectors are committed and checked in CI.
- **Fallback.** The only pre-approved fallback is the one named in the F5/SP-6 row (the pinned Go reference binary as the age child, which needs an ADR 0045 amendment). Options B-2 and B-3 above stay rejected; any other recipient needs a new ADR.

## Amendment (2026-12-21): agent-first 0.1 scope (ADR 0059, Proposed)

ADR 0059 item 16 (PRD OQ-128) proposes that backups keep the format and schedule of this ADR, and that with no app the step that this ADR gives the app, copying the finished ciphertext to copy 1 and copy 2, is done by the copier of item 21: the root-owned LaunchAgent (ADR 0002 amendment) that runs the `kexat` binary in the owner's session on the schedule the core sets, handling ciphertext only. The recovery key is shown once in the owner's terminal at install. The age construction, the manifest rules and the courier part are unchanged. The original decision stays in force for 0.2 and later, and for 0.1 too until ADR 0059 is accepted and OQ-128 is ruled.

Restore authentication wording (cryptography record). Age encryption to a public recipient gives no sender authentication. A backup in a folder the owner account can write is hostile bytes, so decryption is not authentication. The authentication is the `.hmac` member of each file (`manifest.hmac`, `segment.hmac`, `delta.hmac`; HMAC-SHA256 under K_auth), read only after the ustar framing is parsed. The 0.1 core holds a capped, fuzzed ustar framing reader that reads only the framing up to that `.hmac` check, then verifies the member under K_auth before any other parse. The age header parse and decryption and that framing read are the unauthenticated residual; the Residual above already names the first part, and where decryption runs stays open in PRD OQ-53 (ADR 0004 amendment of 2026-12-21). After the `.hmac` verifies, the core's hand-written decoder of `manifest.json`, `segment.json` and `delta.json` joins the F2/S-1 24-hour fuzz gate.

ADR 0059 item 21 (PRD OQ-128) proposes these 0.1 changes to the copy step and the loss bound, with the age construction and the manifest rules unchanged. The copier is the `kexat` binary run as a LaunchAgent in the owner's session (ADR 0002 amendment); it handles ciphertext only. The core keeps the full current retention set in a core-owned directory the agent cannot touch, and the copier checks each acknowledged copy against the ciphertext SHA-256 the core records and rewrites any copy that is missing or does not match, so an agent's deletion or change costs only the time to re-copy. Every `kexat` CLI and MCP reply carries a fixed staleness banner when copy 1 is older than 24 hours, and the copier posts a macOS notification (the mechanism from a non-bundled binary is UNVERIFIED; SA/S-14 records it). A change delta always starts at the high-water mark kept in `state/`, the newest acknowledged file; at start, if the committed log count is above it, a delta is written at once. Restore stops at the first gap and names the records whose latest changes are lost, as lost values. Cadence in 0.1: every change follows the agent cadence of this ADR (a change delta within 60 seconds, a full snapshot at most once a day), so every change is backed up within 60 seconds; an import makes one snapshot after it commits. Stated limit: off-Mac copies can be deleted by any program running as the owner; only an unplugged drive survives that (PD-18's limit). Item 20 (OQ-128) proposes that the recovery key is shown only to the root `kexat setup` peer on the terminal's alternate screen, and that a lost paper recovery key makes the backups unopenable, since 0.1 has no re-issue (item 19). Spike SA/S-14 gates the copier, and SA/S-7 the staged-operation faults (OQ-129). The original decision stays in force for 0.2, and for 0.1 too until ADR 0059 is accepted and OQ-128 and OQ-129 are ruled.

## Amendment (2026-12-22): byte layouts of the backup MACs and file-name tags for release 0.1 (Proposed)

**Status of this amendment: Proposed.**

It waits for maintainers to accept it and for the internal cryptography review of ADR 0042. Until then the text above stands. It fixes the bytes that enter HMAC-SHA256, which this ADR already names, and adds no primitive, mode, key derivation or MAC construction (AGENTS.md section 3 rule 1). The choices that wait for a ruling are PRD OQ-133 (a), (b), (g) and (h) and OQ-141.

### Context

This ADR and SA 5.4 name the MACs and the name tags of a backup but not the bytes they cover. The ADR 0016 amendment of 2026-12-13, rule 15, assigns these gaps to this ADR: the input of the manifest MAC, the delta MAC, the segment MAC (its key and its label are stated nowhere), and the snapshot, delta and segment name tags. It also says that the delta tag cannot keep sharing `backup-name/v1` with the snapshot tag. "Rule n" below means a rule of that amendment, read as in force.

### Scope

- **Release 0.1.** ADR 0059 items 12, 16 and 21 keep the backup format, so 0.1 writes all three kinds of file: snapshot, change delta and segment. The layouts below cover all three. None of them holds a field that exists only in 0.2, so nothing is dropped for 0.1. Release 0.2 takes these layouts over or records its own version of them by its own amendment.
- **Owned elsewhere.** The tag and the body of the supersession marker (label `backup-superseded/v1`) belong to ADR 0017. The wrap of K_val, whose bytes the manifest carries, belongs to the ADR 0016 amendment of 2026-12-22 (Proposed). The manifest MAC covers those bytes because they are part of `manifest.json`.
- **Foreign formats.** The age file and the ustar container are formats of others (rules 1 and 8). They are taken as the age specification and POSIX define them, and no layout is set for them here.
- **Outside the MAC inputs.** Item 12 sets the JSON members, and item 6 sets the ustar header values and the size of `pad`. No MAC below depends on them, because each MAC covers the received bytes of the member (rule 5).

### Decision

#### 1. Labels

| Label | Key | Use | Registry status |
|---|---|---|---|
| `backup-manifest/v1` | K_auth | HMAC message: `manifest.hmac` | Existing |
| `backup-delta/v1` | K_auth | HMAC message: `delta.hmac` | Existing |
| `backup-segment/v1` | K_auth | HMAC message: `segment.hmac` | New, registered by the ADR 0016 amendment of 2026-12-22 (Proposed) |
| `backup-name/v1` | K_name | HMAC message: snapshot name tag only | Existing, narrowed: it no longer serves the delta tag |
| `backup-name-delta/v1` | K_name | HMAC message: delta name tag | New, registered by the ADR 0016 amendment of 2026-12-22 (Proposed) |
| `backup-name-segment/v1` | K_name | HMAC message: segment name tag | New, registered by the ADR 0016 amendment of 2026-12-22 (Proposed) |

K_auth and K_name are the keys of SA 5.2. No layout here has a nonce, because HMAC takes none.

#### 2. `manifest.hmac` (snapshot)

HMAC-SHA256, key K_auth, label `backup-manifest/v1`, output 32 bytes.

| # | Field | Encoding (rule n) | Width or cap |
|---|---|---|---|
| 1 | Label `backup-manifest/v1` | ASCII bytes, then 0x00 (3) | 19 bytes |
| 2 | `manifest.json`, the member's bytes as received | u32 length, then the bytes (5, 7, 8) | At most 1 MiB (proposed project choice) |

#### 3. `delta.hmac` (change delta)

HMAC-SHA256, key K_auth, label `backup-delta/v1`, output 32 bytes.

| # | Field | Encoding (rule n) | Width or cap |
|---|---|---|---|
| 1 | Label `backup-delta/v1` | ASCII bytes, then 0x00 (3) | 16 bytes |
| 2 | `delta.json`, the member's bytes as received | u32 length, then the bytes (5, 7, 8) | At most 64 KiB (proposed project choice) |

#### 4. `segment.hmac` (segment)

HMAC-SHA256, key K_auth, label `backup-segment/v1`, output 32 bytes. The ADR 0059 scope amendment above already names K_auth for this member; the label was stated nowhere.

| # | Field | Encoding (rule n) | Width or cap |
|---|---|---|---|
| 1 | Label `backup-segment/v1` | ASCII bytes, then 0x00 (3) | 18 bytes |
| 2 | `segment.json`, the member's bytes as received | u32 length, then the bytes (5, 7, 8) | At most 64 KiB (proposed project choice) |

#### 5. Rules for the three MACs

- **No context field outside the member.** No record requires one. The vault id and the epoch are fields of the JSON member, so the MAC covers them there, and a new Mac learns the vault id only from the file it is verifying.
- **Form of the `.hmac` member (proposed project choice; the records do not say raw or hexadecimal).** The member is exactly the 32 raw bytes of the HMAC output (rule 8). Any other length is refused with a typed error. The output is never truncated.
- **Caps (proposed project choice; no record gives one).** The manifest cap is larger because the manifest lists every closed segment. A member over its cap is refused with a typed error before any MAC input is built (rule 7). A writer that would exceed the cap writes no file and reports the backup as failed.
- **Verifier order.** (a) After the age decryption, the capped framing reader reads the ustar framing up to the `.hmac` member (the ADR 0059 scope amendment above). (b) The core computes the MAC over the received bytes of the JSON member. (c) It compares the 32 bytes in constant time. (d) Only then does it parse the JSON member and use any field, the format version first. (e) It checks that the file name equals the name fields. (f) It checks the SHA-256 of the database member (item 6) before SQLite opens that member. A failure at any step refuses the file. The verifier never rebuilds the JSON from parsed fields (rule 5).

#### 6. The database member beside each MAC

Each MAC covers its JSON member only. The database member is covered only if the JSON carries its digest. The records differ by kind:

| File | Database member | Digest in the JSON today | Result |
|---|---|---|---|
| Snapshot | `vault.sqlite` | SHA-256 of `vault.sqlite` (SA 5.4, Manifest) | Covered through `manifest.json` |
| Change delta | `delta.sqlite` | None listed (SA 5.4, Change-delta file) | Not covered. The hash chain covers the log entries in it, not the item, version and place rows |
| Segment | `segment.sqlite` | None listed; SA 5.4 lists no field of `segment.json` | Not covered by its own MAC. A later manifest that lists the segment carries the SHA-256 of its ciphertext; a segment that closed after the newest snapshot has no such entry |

The ADR 0059 scope amendment above calls the `.hmac` member the authentication of each file. For the delta and the segment that holds for the database member only with a digest in the JSON.

**Recommended binding (proposed project choice).** `delta.json` carries the SHA-256 of the `delta.sqlite` member and `segment.json` carries the SHA-256 of the `segment.sqlite` member, each over the member's exact bytes, as the manifest already does for `vault.sqlite`. The digest is a whole-file content digest, outside the encoding rules (rule 1). This uses the existing snapshot construction for the other two kinds. The alternative, placing the database bytes in the MAC input, would give the delta and the segment a different shape from the snapshot for no gain.

Item 12 lists the fields of the three JSON members, the two digests included.

**The `pad` member and the ustar framing.** `pad` holds zero bytes, up to the next 1 MiB boundary of the archive in a snapshot and the next 64 KiB boundary in a delta (SA 5.4). The boundary for a segment is not recorded; 1 MiB, as for a snapshot, is proposed. No MAC covers `pad`, the ustar headers, the fill of a member's last record or the end-of-archive records, and no JSON field describes them. The rest of this item is a proposed project choice.

- **Member length.** The bytes of a member, for a MAC, a digest or a u32 length, are the bytes that the size field of its header counts, without the fill.
- **Size of `pad`.** The whole archive, end records included, is a multiple of the unit U (1 MiB or 64 KiB). Let B be the headers, contents and fill of the first three members, plus 512 bytes for the header of `pad`, plus 1,024 bytes for the two end records. The size of `pad` is (U - B mod U) mod U. `pad` is always present, also at size 0.
- **Header values.** Each of the four headers is 512 bytes: name, the member name; mode `0000600`, uid, gid, devmajor and devminor `0000000`, each followed by one NUL; size, 11 octal digits and one NUL; mtime, 11 zeros and one NUL; checksum, 6 octal digits, one NUL and one space; typeflag `0`; magic `ustar` and one NUL; version `00`; every other byte NUL.
- **Reader.** It holds exactly the four members in the order of SA 5.4. Before the MAC check it reads only the headers and the bytes it needs to reach the `.hmac` member; for each header it rebuilds the 512 bytes from the expected name and the size, and refuses a difference, or a size that runs past the end of the archive. Once the MAC has verified, it refuses, with a typed error, a `pad` of any other size, a byte other than zero in `pad`, in the fill or in the end records, and any byte after them.

#### 7. Snapshot name tag

HMAC-SHA256, key K_name, label `backup-name/v1`, output the first 16 bytes of the HMAC. The truncation is the one that the Decision above and SA 5.4 already record, and it is recorded here for rule 8.

| # | Field | Encoding (rule n) | Width or cap |
|---|---|---|---|
| 1 | Label `backup-name/v1` | ASCII bytes, then 0x00 (3) | 15 bytes |
| 2 | Vault id, in full | Raw bytes (8) | 16 bytes |
| 3 | Key epoch | u64 (5, 6) | 8 bytes |
| 4 | Log count | u64 (5, 6) | 8 bytes |
| 5 | UTC time of the snapshot | u64 Unix seconds (12) | 8 bytes |
| 6 | Log head, first 4 bytes of the 32-byte head: the bytes that `<head8>` shows | Raw bytes, truncation recorded here (8) | 4 bytes |

#### 8. Delta name tag

HMAC-SHA256, key K_name, label `backup-name-delta/v1`, output the first 16 bytes of the HMAC.

| # | Field | Encoding (rule n) | Width or cap |
|---|---|---|---|
| 1 | Label `backup-name-delta/v1` | ASCII bytes, then 0x00 (3) | 21 bytes |
| 2 | Vault id, in full | Raw bytes (8) | 16 bytes |
| 3 | Key epoch | u64 (5, 6) | 8 bytes |
| 4 | Log count at the end of the delta | u64 (5, 6) | 8 bytes |
| 5 | UTC time of the delta | u64 Unix seconds (12) | 8 bytes |
| 6 | Log head at the end of the delta, first 4 bytes: the bytes that `<head8>` shows | Raw bytes, truncation recorded here (8) | 4 bytes |

The label separates the kinds, so the marker `d` is not a field of the input. It stays in the file name, where it tells the parser which label to use. SA 5.4 does not say at which end of the delta the count and the head are taken; the end is proposed, because ordering by log count needs the newest entry the file holds.

#### 9. Segment name tag

HMAC-SHA256, key K_name, label `backup-name-segment/v1`, output the first 16 bytes of the HMAC. The records give the name `<vid8>-s<segid>-<tag>.age` and no tag input; this input is a proposed project choice. It holds every field that the name shows, with the vault id in full.

| # | Field | Encoding (rule n) | Width or cap |
|---|---|---|---|
| 1 | Label `backup-name-segment/v1` | ASCII bytes, then 0x00 (3) | 23 bytes |
| 2 | Vault id, in full | Raw bytes (8) | 16 bytes |
| 3 | Segment id | u64 (5, 6) | 8 bytes |

The segment id is the number `<n>` of the local file `log-<n>.db` (SA 5.3), read here as a counter. It is not one of the 128-bit identifiers of IMPLEMENTATION_PLAN 6.1.

#### 10. The log head in the tag: a choice for maintainers

SA 5.4 writes the full log head into the tag input, while the name shows only its first 8 hexadecimal characters. The core must be able to verify a name alone: it recomputes the tag from the parsed fields (SA 4.3, `names` job), and at unlock a valid tag with a higher log count holds agent requests (ADR 0017, SA 5.6). A core whose database was rolled back does not hold the head of the newer backup, so it cannot recompute a tag over 32 bytes of which the name shows 4. The two records cannot both hold.

| Option | Effect |
|---|---|
| A. Full 32-byte head in the input, name unchanged (SA 5.4 as written) | The name of a backup newer than the database cannot be verified, so the newer-backup check of ADR 0017 does not work |
| B. The 4 bytes that `<head8>` shows in the input (recommended, used in items 7 and 8) | Every input field except the full vault id, which the core holds, comes from the name. The full head stays in the JSON member, under its MAC |
| C. Full head in the input and in the name | Also verifiable; the name grows by 56 characters and SA 5.4, SA 5.5 and ADR 0017 change their name form |

B is recommended because the name keeps its recorded form and the tag covers everything that the name shows. In B the tag vouches for 4 bytes of the head and no more: two unrelated heads agree in them with probability 2^-32, a party that can choose log content can find a second head with the same 4 bytes in about 2^32 hash computations, or a pair of its own choice in about 2^16, and the 128-bit tag itself is not shortened. SA 5.5 already compares only `head8` against the names. Wherever the full head matters, it is read from the authenticated JSON member. If maintainers choose A or C, field 6 of items 7 and 8 becomes 32 raw bytes.

#### 11. The written form of a name

The name forms are those of SA 5.4. The version of the name format, which SA 5.7 asks for, is the suffix of the tag's label (`/v1`): a changed name form takes a new label. Rule 12 leaves the time form to this ADR. Every form below is a proposed project choice except where a record is cited.

| Part | Form | Length |
|---|---|---|
| `<vid8>` | First 8 characters of the vault id in lowercase hexadecimal (its first 4 bytes) | 8 |
| `<epoch>`, `<logcount>`, `<segid>` | Decimal, no sign, no leading zero (0 is `0`, valid for a log count only), at most the largest u64. ADR 0016 (amendment of 2026-12-11) uses decimal epoch and count in its example names | 1 to 20 |
| `<UTCtime>` | `YYYYMMDDThhmmssZ`: UTC, 24-hour clock, every part zero-padded, with the letters `T` and `Z` in upper case; for example `20261222T090507Z`. It is the same second as field 5 of the tag | 16 |
| `<head8>` | First 8 hexadecimal characters of the log head (SA 5.4), lowercase | 8 |
| `<tag>` | The 16 tag bytes in hexadecimal (SA 5.4), lowercase | 32 |

A snapshot name is therefore at most 114 ASCII characters, a delta name at most 115 and a segment name at most 67.

- **Writer.** It builds the name and the tag from the same values, and writes the same values in the JSON member. A time outside `19700101T000000Z` to `99991231T235959Z` (0 to 253402300799 Unix seconds) is refused, by the writer and by the verifier.
- **Verifier.** The parsed text becomes integers and raw bytes before the input is built, so no decimal or hexadecimal text enters it (rule 5). The verifier checks that `<vid8>` matches its own vault id and uses that full vault id in the input. It selects the label from the kind the name shows, and compares the 16 tag bytes in constant time. A snapshot or delta name that shows the live epoch is checked under the current K_name only, one that shows a lower epoch under each retired K_name only (SA 5.2), and one that shows a higher epoch is an "unrecognised file", because a genuine one is tagged under a K_name that this database does not hold. A segment name shows no epoch, so it is checked under the current K_name and then each retired one, and it never changes state. It also rebuilds the canonical name from the fields and compares it byte for byte (SA 4.3), so a leading zero, an upper-case hexadecimal digit, an invalid date or any other second spelling is refused. A known conflict suffix is stripped first (SA 4.3). Proposed: the only known suffix in version 1 is one space and a decimal number of 1 to 3 digits, with no leading zero, directly before `.age` or, for a marker (ADR 0017), `.marker`. A name with any other extra text is not recognised: it holds no request, and the file stays a restore candidate that is accepted only on its MAC. The names that each sync service really writes are UNVERIFIED.
- **New Mac.** The vault id and the K_name list are unknown until the first snapshot is open, so names only rank candidates until then (ADR 0017). That first file is accepted on its MAC, not on its name tag.

#### 12. The three JSON members

SA 5.4 lists the contents of `manifest.json` and `delta.json`, and no record lists those of `segment.json`. No record gives a spelling or a type. Everything in this item is a proposed project choice except where a record is cited.

**Form.**

- The member is one JSON object in ASCII. The writer emits the fields in the order of the tables, with no whitespace, no escape sequence and no byte order mark.
- Every value is a string, except `segments`, which is an array of objects. A JSON number is not used, because RFC 8259 section 6 calls integers interoperable only up to 2^53 - 1 and the counters here are u64.
- A **counter** is decimal, with no sign and no leading zero (0 is `0`), at most the largest u64; an epoch or segment id of 0 is refused (ADR 0016). A **hex** value is lowercase hexadecimal of exactly the length given. A **text** value is 1 to 32 printable ASCII characters (0x20 to 0x7E) without `"` and `\`.
- The reader refuses, with a typed error, every other form: a field that is missing, unknown, repeated or out of order, a null, whitespace, an escape sequence, a wrong length, a number over the largest u64, and any byte after the closing brace. It reads `format_version` first and refuses every value other than `1`. A new or changed field takes a new format version.
- Decimal and hexadecimal text is allowed here, because the member enters the MAC whole, as one byte string (rule 5).

**`manifest.json`.**

| # | Field | Form | Meaning |
|---|---|---|---|
| 1 | `format_version` | Counter | `1` |
| 2 | `vault_id` | Hex, 32 | Vault id |
| 3 | `epoch` | Counter | Key epoch |
| 4 | `log_count` | Counter | Log count |
| 5 | `log_head` | Hex, 64 | Log head |
| 6 | `time` | Counter | UTC time, Unix seconds, in the range of item 11 |
| 7 | `schema_version` | Counter | Schema version of `vault.sqlite` |
| 8 | `sqlite_version` | Text | SQLite version |
| 9 | `sqlcipher_version` | Text | SQLCipher version |
| 10 | `database_sha256` | Hex, 64 | SHA-256 of `vault.sqlite` |
| 11 | `kval_wrap` | Hex, 122 | The 61 bytes of the wrap of K_val (ADR 0016 amendment of 2026-12-22, Proposed) |
| 12 | `writer_build` | Text | Core build that wrote the file, in the form of the core floor of ADR 0016 |
| 13 | `canary_item_id` | Hex, 32 | Item id of the canary |
| 14 | `segments` | Array, at most 4,096 objects | Closed segments, ascending by `segment_id`; a repeated id or one out of order is refused |

Each object of `segments` holds `segment_id` (counter), `last_seq` (counter, the sequence number of its last entry), `log_head` (hex, 64, the head of that segment) and `file_sha256` (hex, 64, the SHA-256 of the age file), in that order. A segment that a restore flagged as a gap (state 2 of the ADR 0016 amendment of 2026-12-22, field 7, Proposed) stays listed in every later manifest with the same four values, `file_sha256` included, which the restore copies from the verified manifest into the segment row (SA 5.1). A later restore therefore flags the same gap again and still has the head and the last sequence number that the entry after the gap is checked against (Proposed). The limit of 4,096 is the one that the ADR 0016 amendment of 2026-12-22 (Proposed) sets for the verified segment heads. A manifest with 4,096 segments and every other field at its greatest length is 946,894 bytes, under the 1 MiB cap.

The exact file-name fields that SA 5.4 asks for are fields 2 to 6; they are not repeated.

**`delta.json`.**

| # | Field | Form | Meaning |
|---|---|---|---|
| 1 | `format_version` | Counter | `1` |
| 2 | `vault_id` | Hex, 32 | Vault id |
| 3 | `epoch` | Counter | Key epoch |
| 4 | `first_seq` | Counter | Sequence number of the first log entry in the file |
| 5 | `last_seq` | Counter | Sequence number of the last log entry in the file; it is also the log count that the name shows (ADR 0014 amendment of 2026-12-22, Proposed) |
| 6 | `previous_head` | Hex, 64 | Hash of the entry before `first_seq`, to which the first entry must chain (SA 5.4) |
| 7 | `log_head` | Hex, 64 | Hash of the entry `last_seq` |
| 8 | `time` | Counter | UTC time, as in the manifest |
| 9 | `extends_tag` | Hex, 32 | Name tag of the snapshot or delta that this file extends, the tag that the high-water mark stores (SA 5.3) |
| 10 | `database_sha256` | Hex, 64 | SHA-256 of `delta.sqlite` |
| 11 | `schema_version` | Counter | Schema version of the rows in `delta.sqlite` |

The reader refuses a file whose `first_seq` is 0 or greater than `last_seq`. `first_seq` is one more than the log count of the extended file, and the reader refuses any other value. It also refuses a delta whose `schema_version` differs from that of the snapshot at the start of its chain, so the first backup after a migration is a full snapshot (proposed).

**`segment.json`.**

| # | Field | Form | Meaning |
|---|---|---|---|
| 1 | `format_version` | Counter | `1` |
| 2 | `vault_id` | Hex, 32 | Vault id |
| 3 | `epoch` | Counter | Epoch of the keys the file was written under |
| 4 | `segment_id` | Counter | Segment id |
| 5 | `first_seq` | Counter | Sequence number of its first entry |
| 6 | `last_seq` | Counter | Sequence number of its last entry, not less than `first_seq` |
| 7 | `log_head` | Hex, 64 | Hash of its last entry |
| 8 | `database_sha256` | Hex, 64 | SHA-256 of `segment.sqlite` |

With every field at its greatest length, `delta.json` is 525 bytes and `segment.json` is 367 bytes.

### Test vectors needed

None is written here; they wait for M1 and belong to spike F5/SP-10.

- One vector of input bytes and output for each of the six layouts.
- For each MAC: an empty JSON member (its MAC verifies and the parse then refuses it), a member at its cap and one byte over it, a length prefix one byte short and one byte long, a changed byte in the member, and an `.hmac` member of 31, 33 and 64 bytes.
- The same bytes as `manifest.json`, `delta.json` and `segment.json` give three different MACs, and the same fields under the snapshot and delta labels give two different tags.
- The re-parse pair of rule 16 (epoch 1 and log count 23 against epoch 12 and log count 3), and a renamed file of each kind, which fails its tag check.
- Name forms refused by item 11: a leading zero, upper-case hexadecimal, a number over the largest u64, an invalid date, the second 60, a date before 1970, an epoch or segment id of 0, and a delta name with its `d` removed.
- JSON forms refused by item 12, each under a valid MAC: a repeated, unknown, missing or out-of-order field, a JSON number, whitespace, an escape sequence, a leading zero, upper-case hexadecimal, a byte after the closing brace, format version 2, a null, a wrong length, a number over the largest u64, a repeated segment id, segments out of order, and 4,097 segments.
- Field values refused, each under a valid MAC: `first_seq` 0, and `first_seq` above `last_seq`, in a delta and in a segment; a delta whose `schema_version` differs from that of the snapshot its chain starts from; a delta whose `first_seq` is not one more than the log count of the file it extends; epoch 0 in each of the three files; segment id 0 in `segment.json` and in `segments`; and a name field that differs from the file name.
- Conflict suffixes of item 11: ` 1`, ` 2` and ` 999` before `.age` are stripped and the name verifies. Not recognised: ` 02`, ` 1000`, ` (1)`, two spaces, a suffix after `.age`, and two suffixes.
- Epochs of item 11: a snapshot or delta name that shows the live epoch but is tagged under a retired K_name, and one that shows a higher epoch, are not recognised; one of a lower epoch verifies under its retired K_name.
- Framing refused by item 6: a changed byte in each header field, a non-zero byte in the fill and in the end records, a byte after the end records, a fifth member, and a `pad` one record too long. One archive whose first three members already end on the boundary gives the size of `pad` at the edge.
- With item 6: a changed byte in each database member with an unchanged JSON member, which is refused before SQLite opens it, and a `pad` that holds a byte other than zero.

### Evidence

- **HMAC truncation.** RFC 2104 section 5 lets an application output "the t leftmost bits of the HMAC computation" and recommends that t be "not less than half the length of the hash output" and "not less than 80 bits". The recorded 16-byte tag is 128 bits, half of the 256-bit output. VERIFIED, https://www.rfc-editor.org/rfc/rfc2104.txt , 2026-12-22.
- **ustar.** The format is a series of 512-octet logical records: for each file a header record followed by its content records, then two 512-octet records of binary zeros as the end-of-archive indicator. VERIFIED, https://pubs.opengroup.org/onlinepubs/9799919799/utilities/pax.html , section "ustar Interchange Format", 2026-12-22.
- **age.** The age header carries a MAC whose key is HKDF-SHA-256 of the file key of that file, and the payload is encrypted in chunks of 64 KiB under a key derived from the same file key. Neither uses K_auth, so the age layer stays separate from the MACs above. VERIFIED, https://raw.githubusercontent.com/C2SP/C2SP/main/age.md , 2026-12-22.
- **Repository facts.** The member lists, the manifest and delta fields and the name forms are in SA 5.4; the `names` job in SA 4.3; the use of a valid tag at unlock in SA 5.6 and ADR 0017. VERIFIED by reading them, 2026-12-22.
- **UNVERIFIED.** That the caps of 1 MiB and 64 KiB suit real vaults; spike F5/SP-3 measures backup sizes, and no backup has been written yet.

### Consequences

- **At acceptance, in the same change or linked ones (AGENTS.md section 5 step 5):** SA 4.3 (the `names` row, whose parsed fields need `head8`, the delta marker and the segment id), SA 5.4 (label and key of the segment MAC, the delta and segment tags, the JSON fields, the size of `pad` and the header values, the log head in the tag, the time form), SA 5.2 (the registry rows and the purpose of K_auth), SEC 5.1 (its list of HMAC labels), IMPLEMENTATION_PLAN (F5/SP-10 vectors), and the format document under `docs/format/`. The layouts here depend on the ADR 0016 amendments of 2026-12-13 and 2026-12-22, so they are accepted with those or after them.
- **No migration.** Nothing has been built, so no file exists under an earlier reading of these inputs.
- **Written once, per epoch.** SA 5.4 says that a segment file is never rewritten, and SA 6.14 step 6 writes new segment files when a restore rotates the keys. Read together, a segment is written once for each epoch, under the K_auth and K_name of that epoch. That is why `segment.json` records the epoch.
- **No security claim changes.** This amendment adds none to SEC 11.
- **Still open.** The choice of item 10, the list of conflict suffixes (item 11), and the order in which restore follows deltas that extend the same file (SA 5.4). Whether restore decryption may run in the core stays with PRD OQ-53.

## Amendment (2026-12-22): the backup queue bound does not apply in 0.1 (Proposed)

Proposed, pending PRD OQ-165; it takes effect only when maintainers accept it, together with the ADR 0059 amendment of the same date and OQ number, which holds the full rules. It applies to 0.1 only. The text above stays as written and in force for 0.2.

- **No size or time stop.** The courier queue bound (REL-11, amendment of 2026-12-07) does not apply: neither its 256 MiB cap nor its stop after 2 hours without an acknowledgement. The cap covers only the queue in `tmp/`. It never covered the retention set, and 0.1 puts no such cap on either.
- **What bounds the disk instead.** The free-disk floor of the ADR 0059 amendment refuses new writes; it never stops, skips or deletes a backup of a change that was accepted.
- **`tmp/` is replaced** by the backup directory `/Library/Application Support/Kexat/backups/`, and the deletion of orphaned `tmp/` files by the rule for `backups/staged/`.
- **Access.** In the amendment of 2026-12-21, "cannot touch" reads "can read but cannot change".
- **The copier acts on the core's answer** to the names it finds in a copy, not on acknowledged files.
- **"The newest acknowledged file"**, as the high-water mark and the start of a delta, reads "the newest file finished in the backup directory, read back from there and equal to its recorded SHA-256".
- **Warning for copy 1.** The banner of the ADR 0059 amendment, at 24 hours, takes the place of the 2-hour warning.
- **Imports.** An import makes a full snapshot at most twice in any 24 hours; a further import is backed up by a change delta within 60 seconds.
- **Unchanged.** The pre-encryption check, the pipeline self-test, the retention rules and deletion guards (REL-16), the age construction, and the manifest and name rules.

## Amendment (2026-12-24): form of the published derivation script

Accepted 2026-12-24 by the CTO session under PRD PD-112 (PRD PD-139), with its approval comment that names the head commit of the pull request that adds this section. It answers PRD OQ-185.

**Decision.** The published derivation script of this ADR is one Python 3 file for Python 3.9 or later, with no import outside the standard library. It derives the seed with the input bytes of the ADR 0016 amendment of 2026-12-24 and offers no other label. PRD PD-139 states how it takes the key and what it refuses. The script is still piped into `age -d -i -`, and the identity is never written to a file.

**Command.** The published command is `python3 -I <script> | age -d -i - <file>`. Where the text above says that the script is piped into `age -d -i -`, it means this command. The option `-I` (isolated mode) keeps the script's own folder, the folders of `PYTHONPATH` and the user's site folder out of the places where Python looks for modules. Only the typed option does this. The check inside the script is a reminder for an owner who forgets the option: it imports only the built-in module `sys` first, and when `sys.flags.isolated` is not set it stops before any other import and before it reads the key. It then exits with a non-zero status, prints one fixed line that shows the right command to standard error, and prints nothing to standard output, so `age` gets no input from a refused run.

**Limit of the command.** Without `-I`, Python runs startup modules before the first line of the script: a `sitecustomize` module or a replaced `encodings` package on `PYTHONPATH`, or a `usercustomize` module or a `.pth` file in the user's site folder. Such a file can read the typed key, and the check inside the script cannot stop it. With `-I`, none of these is loaded. The option does not help against a changed script, a changed Python installation or a hostile computer. The system-wide site folder belongs to the Python installation, and `-I` still loads it.

**Reason.** An owner who recovers without Kexat may sit at any computer. One Python file runs on macOS and Linux, is short enough to read before a key is typed into it, and gets SHA-256 and HMAC from the standard library, so it adds no cryptographic code of its own beyond the two HMAC calls that RFC 5869 defines for this length. `age` has to be downloaded in any case. An owner is likely to run the script from a downloads folder, and there a file named `hmac.py` would replace the module of the standard library and read the typed key; isolated mode keeps that file out.

**Options considered.**

- A script in Perl: rejected, because Apple says that future versions of macOS will not include scripting language runtimes by default, so its one advantage may end.
- A script in Swift: rejected, because it needs the same Command Line Tools on macOS and a compile step.
- The `openssl` program of macOS: rejected, because it has no command for this derivation and its HMAC takes the key as an argument, which other processes can read.
- A small program built by the project: rejected, because the owner would again depend on the project's builds.

**Evidence.**

- Scripting language runtimes in macOS: macOS Catalina 10.15 release notes, developer.apple.com. VERIFIED 2026-12-24.
- The LibreSSL `openssl` source has no `kdf` command: https://github.com/libressl/openbsd . VERIFIED 2026-12-24. The versions that macOS 15, 26 and 27 ship: UNVERIFIED.
- `getpass` of Python warns and then reads with echo when echo cannot be switched off, so the script has to turn that warning into an error: https://docs.python.org/3.9/library/getpass.html . VERIFIED 2026-12-24.
- `-I` leaves out the script's folder, the user's site folder and all `PYTHON*` environment variables: https://docs.python.org/3.9/using/cmdline.html . VERIFIED 2026-12-24. A planted `hmac.py` beside the script and one on `PYTHONPATH` are loaded without `-I` and not with it; so are a `sitecustomize.py` and an `encodings` package on `PYTHONPATH`, and a `usercustomize.py` and a `.pth` file in the user's site folder, all of which run before the script's own check; and `sys.path` still holds the system-wide site folder with it: VERIFIED 2026-12-24 by runs with Python 3.14.4 on Linux; on macOS UNVERIFIED until the tests of the published script run.
- `age` 1.3.0 is the release that brought post-quantum recipients: https://github.com/FiloSottile/age/releases . VERIFIED 2026-12-24.
- That the Command Line Tools of each supported macOS bring Python 3.9 or later: UNVERIFIED; the tests of the published script settle it.

**Consequences.** On a new Mac the owner needs one download from Apple besides `age`, and the published instructions say so. The script is written later, with its own tests; this section adds no code. No guard changes, and no security claim is added (SEC 11 unchanged).

**Revisit conditions.** Apple's Command Line Tools stop bringing Python 3, or `age` changes how it reads an identity from standard input.

## Amendment (2026-12-24): command and limits of the published derivation script

Accepted 2026-12-24 by the CTO session under PRD PD-112 (PRD PD-143), with its approval comment that names the head commit of the pull request that adds this section. It changes the command of the amendment "form of the published derivation script" of the same day and corrects two statements of this ADR.

**What opens without Kexat.** The trade-off analysis above says that a stock `age` can decrypt a backup and that this satisfies "readable without our product". That is true of the archive only. The secret values in `vault.sqlite` and `delta.sqlite` stay sealed under K_val. K_val is stored in the manifest, wrapped under K_bk, and K_bk is a second derivation from the recovery key (ADR 0016) that the published script does not make. With the script and `age`, someone who holds the recovery key can read the manifest, the item names and the other fields stored outside the sealed values, the log entries, and the keys that the database holds in clear: the backup check key K_auth, the current and retired K_name, and the backup recipient (SA 5.1, 5.2). They can also see that the recovery key fits the backup. The two tools do not give a password, a key or any other sealed value of an item. That is a missing tool and not a protection: the recovery key and one copy of a backup are enough to derive K_bk, unwrap K_val and read every secret (T-060), and an owner whose recovery key and backup were taken has to change the secrets. Every statement in this ADR about reading or decrypting a backup without Kexat is read with this limit. PRD PD-145 records the owner's decision of 2026-12-24 on this limit and answers PRD OQ-186: 0.1 states the limit, and recovering the secret values with other tools is left to a later design. SEC 11.3.1 carries it.

**Command.** The published command is `python3 -I -S <script> | age -d -i - <file>`. It replaces `python3 -I <script> | age -d -i - <file>` wherever this ADR states that form. The option `-S` stops Python from loading its `site` module at the start, so that no `.pth` file, `sitecustomize` module or `usercustomize` module of any site folder runs, the system-wide one included. With `-I` alone, a startup file that an installed package left in the system-wide site folder runs before the script and can read the typed key. The two options do not help against a changed script, or against anyone who can change the Python installation itself or the program that `python3` resolves to: they still see the key.

**The check inside the script.** The script imports only the built-in module `sys` first. It then reads the flags `sys.flags.isolated` and `sys.flags.no_site`. If one of them is 0, it stops there, with no further import and no prompt for the key. What this check keeps out and what only the typed options keep out differ:

| Planted file | Kept out by |
|---|---|
| A module that the script would import and that Python has not already loaded at its own start, for example `hmac.py`, beside the script or in a folder on `PYTHONPATH` | The check: the script stops before it imports the module. The typed `-I` as well |
| A module that Python loads at its own start, for example `encodings`, `codecs`, `os` or `stat`, in a folder on `PYTHONPATH` or in a library folder that `PYTHONHOME` names | Only the typed options, never the check: the file runs before the first line of the script. The typed `-I` keeps out every such file. The typed `-S` alone does not: it keeps out only the modules that Python loads for its site setup, `os` and `stat` in the runs below |
| A startup file on `PYTHONPATH` (`sitecustomize`) or in the user's site folder (`usercustomize`, `.pth`) | Only the typed options: the file runs before the first line of the script |
| A startup file in the system-wide site folder | Only the typed `-S` |

For the files of the last three rows the check is a reminder and no more: such a file has already run when the check stops the script, and it can also change what the check sees. Which modules Python loads at its own start, and whether it reads them from files, differs between Python versions, so nothing relies on the check for them.

**Further limits, which the published instructions state.**

- `python3` and `age` are found through `PATH`. A program of that name in an earlier folder runs instead and sees the key or the opened backup.
- The script protects nothing if the script itself was changed. The instructions say where its checksum is published and how to compare it before the key is typed.
- Python cannot reliably wipe the typed key from memory.
- A key that is written into a shell command, for example with `echo`, can stay in the shell's history. The instructions tell the owner to type the key at the prompt of the script.
- `age -d` without the option `-o` writes the opened archive to standard output. The instructions show where to put it.
- The opened archive is not encrypted, and `vault.sqlite` in it holds K_auth and the backup recipient in clear. A program that reads the file can make a forged backup that passes the check of a restore, without the recovery key. A restore makes new keys. After it, that program can no longer forge a backup that passes with the new recovery key, but it can still forge one that passes a restore done with the old recovery key. The instructions tell the owner to keep the opened archive out of shared and synced folders and to delete it after use.
- The recovery key has no checksum. A wrong symbol that is still a valid one gives another valid identity, and `age` then reports only that no identity matches. The instructions tell the owner to check the typed key against the paper in that case.

**Code in the script.** Besides the two HMAC calls, the script holds an encoder for Bech32 with its checksum, because `age` reads an identity only in that form and the Python standard library has no encoder for it. Bech32 is a public text encoding (BIP 173) and not a cryptographic construction. PRD OQ-184 asks how the product itself makes this text; it stays open.

**Options considered.**

- To keep `-I` alone: rejected, because `-S` costs one option and closes the system-wide site folder, and the script needs nothing from any site folder.
- To rely on the check without the typed options: rejected, because startup files, and the modules that Python loads at its own start, run before the check.

**Evidence.**

- With `-I`, a `.pth` file in the site folder of the Python installation runs before the script; with `-I -S` it does not run, `sys.path` holds no site folder, and the standard library modules that the derivation needs still load: VERIFIED 2026-12-24 by runs with Python 3.14.4 on Linux; on macOS UNVERIFIED until the tests of the published script run.
- A `sitecustomize` module and a replaced `encodings` package on `PYTHONPATH`, and a `usercustomize` module and a `.pth` file in the user's site folder, each run before the script with neither option and do not run with `-I -S`. With `-S` alone the replaced `encodings` package still runs, so both options are needed: VERIFIED 2026-12-24 by runs with Python 3.14.4 on Linux; on macOS UNVERIFIED until the tests of the published script run.
- With neither option, a planted `encodings` package, `codecs.py`, `os.py` or `stat.py`, on `PYTHONPATH` or in a library folder that `PYTHONHOME` names, runs before the first line of the script. With `-S` alone the `encodings` package and the `codecs.py` still run, and the `os.py` and the `stat.py` do not. With `-I` alone and with `-I -S` none of the four runs: VERIFIED 2026-12-25 by runs with Python 3.14.4 on Linux, each with `-X frozen_modules=off` on the command line. Without that option this version takes `codecs`, `os` and `stat` from its own program and not from a file on `PYTHONPATH`. The environment variable `PYTHON_FROZEN_MODULES` does not replace it in these runs, because `-I` ignores the variable. The same files beside the script do not run before the check. On macOS UNVERIFIED until the tests of the published script run.
- The meaning of `-I`, `-S`, `sys.flags.isolated` and `sys.flags.no_site`: https://docs.python.org/3/using/cmdline.html and https://docs.python.org/3/library/site.html and https://docs.python.org/3/library/sys.html : VERIFIED 2026-12-24 in the Python 3 documentation. `-S` is not implied by `-I`.
- The owner's decision in chat on 2026-12-24 (PRD PD-145): UNVERIFIED in the repository, since the chat is not in it.
- The archive members and the sealing of values: [SYSTEM_ARCHITECTURE 5.1 and 5.4](../architecture/SYSTEM_ARCHITECTURE.md).

**Consequences.** The release test of the published script gains the cases of [TESTING_STRATEGY 7.6](../architecture/TESTING_STRATEGY.md). No product code changes. No guard is weakened, and no security claim is added: SEC 11.3.1 gains the stated limit of PRD PD-145 on its backup claim, which narrows that claim.

**Revisit conditions.** The way without Kexat of PRD PD-145 is designed, which needs an accepted layout for the wrap of K_val under K_bk (Proposed today, ADR 0016, amendment of 2026-12-22).

## Amendment (2026-12-25): release test and environment variables of the published derivation script

Accepted 2026-12-25 by the CTO session under PRD PD-112 (PRD PD-153), with its approval comment that names the head commit of the pull request that adds this section. It adds to the amendment "command and limits of the published derivation script" of 2026-12-24, states more narrowly what its typed options keep out, and corrects the clause of its evidence on `PYTHON_FROZEN_MODULES`. It also corrects the clause on all `PYTHON*` variables in the evidence of the amendment "form of the published derivation script" of the same date. The command, the check inside the script and the way a backup is made do not change.

**What the release test checks in the opened archive.** The test of [TESTING_STRATEGY 7.6](../architecture/TESTING_STRATEGY.md) opens each archive of a backup set with the script and `age`. Opening alone does not show that the archive is whole, or that the secret values in it are sealed. So the test also checks two things:

- **Members.** The opened archive holds exactly the members that [SYSTEM_ARCHITECTURE 5.4](../architecture/SYSTEM_ARCHITECTURE.md) lists for its kind and its format version, in that order. The backup set holds at least one archive of each kind listed there, so a snapshot, a change delta and a segment, and the test fails if one is missing. The change delta holds planted secret values in its changed rows.
- **A search for planted values in clear.** A pass says one thing only: in the places below, no 16 bytes in a row of a listed form lie together in one of the encodings below, apart from the pieces that the list leaves out by name. It does not prove that the archive holds no trace of a secret value. Every secret value of the fixture is generated for it and is listed beside the fixture, in the form in which it is entered and, where that differs, in the form in which the vault seals it. Each text value holds a run of at least 32 generated letters and digits, so that such a run stays as it is in JSON, and each value that is no text is at least 32 bytes long. The test searches for pieces, every 16 bytes in a row of each listed form, and not for whole values only, because SQLite can split a value over database pages or leave a part of it in unused space. A piece that is no secret by itself, such as the fixed first line of a key file or the public half of a key pair, is left out, and the list beside the fixture names each one with the reason.
  - **Where.** The search covers all bytes that `age` writes for the archive, from the first to the last: headers, padding and whatever follows the last member included. It also covers every field read from the database, every name and every string of the JSON member after decoding, and the encrypted file as it lies in the backup folder, with its name.
  - **In which encodings.** Each piece is searched as it is, in UTF-16 in both byte orders, in hexadecimal in capital and small letters, and in base64 in both alphabets and at each of its three alignments.
  - **Controls.** In every archive, the search of all bytes and the search of the database fields find a text that the archive holds in clear: the name of an item in a snapshot or a change delta, and the reported program label of a log entry in a segment (ADR 0014, field 6). The agent text of a log entry does not serve, because its length is 0 in 0.1 (ADR 0014). The search of the decoded JSON finds the vault id. In addition, the test puts a planted value into copies, and the search finds it in every copy. Of each opened archive there is one copy for each of these places: a member header, the padding, the bytes after the last member, a database field, a name in the JSON member and a string in it; one for each listed form; one for each encoding; one with the value split over two database pages; and one with the value in an unused page. Of each encrypted file there is one copy with the value in its bytes and one with the value in its name. The test fails if a control finds nothing.
  - **What it does not find.** Everything else is outside the search, and no list of it is complete. Examples are a remainder with fewer than 16 bytes in a row, wherever it lies, a value broken into parts that each have fewer than 16 bytes in a row, and a value that is compressed, encrypted or written in an encoding not named above. A value broken into parts is found when one part has at least 16 bytes in a row, as in the control with the value split over two pages. An encoding that turns up later and is missed is a known limit of this check and does not make its result wrong; to search for it as well is a change of the test.

This is a check of the archive. It unseals no value, it does not count as a restore, and it does not show that a value can be recovered without Kexat (PRD PD-145).

**One more limit, which the published instructions state.** The options `-I` and `-S` do not make a hostile environment safe. An environment variable that Python itself, the system loader or a library in the process still reads may be able to load foreign code into it, and that code can read the typed key. A variable whose name starts with `PYTHON` is no exception: the instructions make no promise for it either. Four examples, and no complete list: newer versions of Python, such as 3.12.3 and 3.14, read `PYTHONEXECUTABLE` and `__PYVENV_LAUNCHER__` in spite of `-I`, and each can make Python take its standard library from another folder (Python 3.9.6 reads only the second one with `-I`, and only in a framework build on macOS); on Linux the system loader reads `LD_PRELOAD`, and the OpenSSL library reads `OPENSSL_CONF` when the script imports `hmac`. The check inside the script does not notice them. Whoever can set these variables can also set `PATH`, whose effect is already a stated limit.

**Cases on macOS.** The evidence of the amendment "command and limits of the published derivation script" of 2026-12-24 covers a planted `codecs.py`, a planted `stat.py` and a library folder that `PYTHONHOME` names, but the release test had no case for them. It gains these cases, each with a control run, so that the test settles on macOS what the evidence shows on Linux. It also runs the script once with each of `PYTHONEXECUTABLE` and `__PYVENV_LAUNCHER__` set and records whether the planted module is loaded. That is a stated limit, so neither result fails the test. For each of these two runs, a control run starts the `python3` of the prepared installation directly and has to load the planted module; otherwise the record says nothing and the case fails.

**Corrections to two amendments of 2026-12-24.** The evidence of "form of the published derivation script" says that `-I` leaves out all `PYTHON*` environment variables, as the Python documentation does. That is too wide, because `PYTHONEXECUTABLE` still works in the runs below, with Python 3.14.4. The statements of "command and limits of the published derivation script" that the typed options keep out a planted module or startup file hold for the places it names: the script's own folder, the folders on `PYTHONPATH`, a library folder that `PYTHONHOME` names and the site folders. In the runs below, with one of the two variables above, a planted module in another library folder is loaded with `-I -S` as well.

**Options considered.**

- To clear the environment in the published command, with `env -i` before `python3`: rejected. The command gets longer and harder to type, and `env` itself is found through `PATH` and is started with the same loader variables, so whoever controls the environment still wins.
- To have the script look for such variables: rejected. The code that they load runs before the script or inside its own process, and no list of names would be complete.
- To say in this ADR that the three cases on macOS stay UNVERIFIED: rejected, because each case is a small addition to a test that has to run on macOS in any case.

**Evidence.**

- With `OPENSSL_CONF` naming a configuration file that loads a library from another folder, `python3 -I -S` has that library in its process after `import hmac` and not before. With `LD_PRELOAD` naming the same library, the process has it from the start. With neither variable, it is never loaded. The library was an unchanged copy of the legacy module of OpenSSL, and no key was typed: VERIFIED 2026-12-25 by runs with Python 3.14.4 on Linux.
- With `PYTHONEXECUTABLE` or `__PYVENV_LAUNCHER__` naming a `python3` in a folder whose `pyvenv.cfg` names another installation, `python3 -I -S` reports both flags as set and loads the `hmac.py` of that installation's library folder. With neither variable it loads its own `hmac.py`. No key was typed: VERIFIED 2026-12-25 by runs with Python 3.14.4 on Linux.
- In the source of Python 3.12.3 and 3.14.0 (`Modules/getpath.c` and `Modules/getpath.py`), both variables are read whether or not `-I` is given. In the source of Python 3.9.6 (`Python/initconfig.c`), both are read only on macOS: `PYTHONEXECUTABLE` not with `-I`, and `__PYVENV_LAUNCHER__` also with `-I`, in a framework build: VERIFIED 2026-12-25 in the source at those version tags, https://github.com/python/cpython . What the Python of Apple's Command Line Tools does with them: UNVERIFIED until the release test runs.
- On macOS, whether the Python of Apple's Command Line Tools uses a library that reads `OPENSSL_CONF`, and whether the `DYLD_` variables of the macOS loader reach it: UNVERIFIED. The limit is stated for every system.
- Correction to the evidence of "command and limits of the published derivation script" on the planted `encodings`, `codecs.py`, `os.py` and `stat.py`: `-I` makes Python ignore the variable `PYTHON_FROZEN_MODULES`; in a run without `-I` and without `-X frozen_modules=off` the variable works. The runs that gave the results of that evidence all used `-X frozen_modules=off` on the command line, so that they differ only in the options under test. The results do not change: VERIFIED 2026-12-25 by runs with Python 3.14.4 on Linux.

**Consequences.** The published instructions gain one limit. The release test gains the two checks of the archive and the cases above, and release gate RG-12 names the checks. No product code changes, no guard is weakened, and no security claim is added or changed (SEC 11 unchanged).

**Revisit conditions.** The archive gets other members or another format version, or a tested macOS version gives another result than Linux.

## Amendment (2026-12-25): the snapshot image is compared with the live database by content (Proposed)

Proposed. It changes one step of the pre-encryption self-check of the amendment of 2026-12-07 (REL-04): the row counts of items, versions and places give way to a comparison of the whole content. The other steps stay: the integrity check (for a snapshot always the full one, point 1), the manifest hash and the wrapped K_val bytes. What follows a failed check stays as it is, except as point 4 says. The file format, the manifest, the cadence and the retention do not change.

**Context and problem.** `vault.sqlite` is a plain export. The page MACs that protect `vault.db` do not go with it, and SQLite's integrity check looks at the structure of a file, not at the meaning of a stored blob. If one byte of a sealed value changes while the image is built, the row counts stay equal, the integrity check passes, and the manifest then records the hash of the damaged image. The fault shows only when that value is opened after a restore, perhaps after every good backup has expired. A change delta has no such gap, because SA 5.4 already compares each of its rows byte for byte.

**Requirements and constraints.** No value is unsealed. No construction, label or dependency is added to ADRs 0016 and 0045. Neither the actor nor the writer waits for the length of the comparison (SA 7.1). The snapshot stays one consistent state, and no read transaction is open while age encrypts (SA 6.13 step 2, REL-08).

**Options considered.**

- **Row counts, as today.** Cheap, and blind to a changed row.
- **A digest of each side.** It needs a canonical encoding of every row and, if keyed, a registered label. Both sides are in the same process at the same moment, so a digest saves no reading and only adds an encoding that can itself be wrong.
- **Unseal every value in the image.** It finds damage in sealed values only, puts every secret in memory at each backup, and says nothing about the unsealed columns.
- **Compare the two databases row by row (chosen).** One pass over both sides, and the first difference is the answer.

**Decision.**

1. **What is compared.** The core opens the serialised image read-only and walks it beside the live database.
   - **Schema.** The two sets of schema objects (tables, indexes, views, triggers) must be the same, each compared by the storage class and the bytes of its type, name, table name and SQL text. The root page number is not compared, because an export may place a table on another page.
   - **Rows.** Every table is read on both sides from the table itself, in the order in which it is stored, which is that of its internal row number (`NOT INDEXED ORDER BY rowid`), so no value comes from an index. The export keeps this order (Evidence), so the rows are compared pair by pair. Each column is compared by the storage class and the value that SQLite returns: an `INTEGER` by its 64 bits, a `REAL` by the 64 bits of its double and never as text, in which `0.0` and `-0.0` read the same, `TEXT` and `BLOB` by their bytes. Two encodings of one value count as equal. Sealed values are compared as they are stored and never unsealed. The `rowid` of a table without an `INTEGER PRIMARY KEY` is not compared: the export may give such rows new numbers, so no stored value may refer to one. The bytes are compared in constant time with `subtle`, because the database also holds a few keys in clear (SA 5.4). They are compared in place, as SQLite lends them for the current row; the core copies no column into a buffer of its own.
   - **Rules for the vault's schema** (a proposed choice). No column is named `rowid`, in any letter case. Every table has a `rowid`: `NOT INDEXED` does not keep SQLite from reading an index in place of a `WITHOUT ROWID` table. The read above then ends in an error on such a table, and the check fails. No table uses `AUTOINCREMENT`: SQLite keeps its sequence table after the last such table is dropped, the export then leaves it out, and the check would fail for a sound vault.
   - **Indexes.** The comparison does not read them. `PRAGMA integrity_check` compares each index with its table, within the limits named below under "What the check finds and what it does not"; `quick_check` does not. The image of a snapshot therefore always gets the full check. If the measurement shows that this takes too long, that is raised as a question in PRD section 21 and does not bring `quick_check` back.
   - **Memory.** SQLite sorts no table for this, and the core works on one row of each side at a time. Only the list of schema objects, whose order the export may change, is held as a whole.
   - **Header numbers.** `user_version` and `application_id` lie outside every table and are compared too. The export does not copy them, so the core sets them on the image, before it is serialised, if the schema uses them.
   - **Any difference fails the check**, whichever side it is on: a table or other schema object that only one side has, a row that only one side has, or a column whose storage class or bytes differ.
   - **No table is exempt**, SQLite's own tables included. An exemption needs an amendment that names the table and the reason.
   - **What an error may say.** The name of the schema object and the kind of difference, never a key, a row or a value.
2. **One state on both sides.** The export runs on one read connection. The comparison reads the live side through a second one, which the core opens for this comparison only. Each holds one read transaction, and the core starts both between two commits of its one writer (SA 7.1), each with a first read, because SQLite starts a read transaction there and not at `BEGIN`. Both therefore see the same committed state. SQLite keeps the view of an open read transaction fixed, so a change committed meanwhile is on neither side; it is in the next backup. The work runs on a thread that is neither the actor (ADR 0055) nor the writer. Both transactions end when the comparison ends, before age starts.
   - **The first connection.** It writes nothing to the vault, but the export writes to the in-memory database attached to it. `SQLITE_OPEN_READONLY` and `query_only` would block that write as well, so the connection opens `vault.db` by a URI with `mode=ro`: SQLite then refuses every write to its main database, which is the vault, and allows the export. It attaches nothing but that in-memory database, and with an empty key (`KEY ''`); without this clause SQLCipher gives it the key of the vault database, which is one more copy of K_db.
   - **A second read from the file.** If both sides came from one connection, a page that it read wrongly once would be wrong on both, and they would agree. The second connection writes nothing to the vault either and is opened with `SQLITE_OPEN_READONLY`. It shares no cached page and no parsed schema with the first, so it reads every page that the comparison needs from `vault.db` or its WAL by itself, the first page with the schema and the header numbers included. Emptying the page cache of one connection would not do: SQLite keeps the first page in memory for as long as the transaction is open.
   - **A kept page error.** For a page whose MAC fails, SQLCipher returns zeros and keeps the error for later reads, and the query that reads the page gets no error when it is the last overflow page that the query needs, which only a row of a table longer than 3981 bytes or an index entry longer than 981 bytes can have (ADR 0013 amendment of 2026-12-26 on page checks). A page that is damaged in the file is then zeros on both sides. After the last row the core therefore ends every statement of the comparison, empties the page cache of the second connection (`PRAGMA shrink_memory`) and reads from a table other than `sqlite_schema`, because the first page of the file, where `sqlite_schema` starts, stays in memory. A kept error ends that read. The core then prepares and runs `PRAGMA cipher_status` on both connections: any answer other than 1 means a kept error, and the check has failed.
   - **No auto-vacuum.** In a database that uses auto-vacuum, SQLCipher accepts a page of zero bytes and keeps no error. `vault.db` is therefore created without it, as point 3 of the ADR 0013 amendment of 2026-12-26 on page checks says for every SQLCipher file, and the check fails if `PRAGMA auto_vacuum` on the second connection returns anything but 0.
   - **What waits.** The writer waits for the two first reads and for nothing else. The comparison by itself makes no agent request and no write wait, because under WAL a reader and the writer do not block each other; they only share the processor and the disk with it. A staged operation does wait (a proposed choice): an open read transaction can block the checkpoint of SA 5.3.1 step 1, so the core starts that step, and with it the write hold of ADR 0016, only after both read transactions have ended. ADR 0055 asks that SQLite reads are bounded and leaves the bound to the storage work. It has to cover the two read transactions as a whole, from their first read to their end, so it also ends this wait.
   - **What grows with the vault.** The comparison reads every table of the live database once more and every table of the image once, so the read transactions stay open longer than today, and longer the larger the vault is. During that time a checkpoint cannot go past the state that they see, and the WAL file grows with every write. `F5/SP-3` measures it, and `SA/S-23` for 0.1; this section states no time, and a limit is open (PRD OQ-190).
3. **Order.** The integrity check and the comparison come first. The manifest hash is computed after them over the same buffer that goes into the archive, and that buffer is not written to again. The wrapped K_val bytes of the manifest are checked, against those of the image, once it is built.
   - **One state for the whole backup.** What the manifest, the backup name and the encryption take from the vault comes from the compared image, never from a later read of the vault. With a log head from a later commit a restore would refuse the backup, because the chain must reach the manifest head exactly (SA 5.5).
   - **From the Vault row of the image (SA 5.1):** the vault id, the epoch, the schema version and the wrapped K_val, and with them the backup recipient, K_auth for the manifest HMAC and the current K_name for the name tag, so that the keys and the content belong to the same epoch.
   - **Log count and log head.** They are the sequence number and the entry hash of the newest log entry in the image. When the open segment is empty, as right after a segment has closed, they are the last sequence number and the head hash of the newest closed segment, from its row in the image. A vault with no log entry yet, as in backup 1 of setup (SA 6.2 steps 8 and 9), has log count 0 and a log head of 32 zero bytes (ADR 0014 amendment of 2026-12-22 on the byte layout, item 2, Proposed).
   - **Closed segments.** The list and the four values of each segment come from the segment rows of the image (SA 5.1). The SHA-256 of a file counts only if its Backup record in the image has the same value and the epoch of the image. For a segment flagged as a gap the value of the row counts, because the restore copied it there (byte-layout amendment of 2026-12-22, Proposed). If a closed segment has no SHA-256 that counts, no snapshot is written. The core decides this only after the whole check has passed (integrity check, comparison and the reads of point 2); a failed check keeps the outcome of point 4. A missing SHA-256 is no failed check: "backup failed" is shown, the core tries again, at the latest when SA 5.4 makes the next snapshot due, and its state does not change. Before a migration SA 5.7 rule 3 holds, and a restore or another staged operation ends without its commit. This rule stops no change delta. It must not be built alone: after a restore or a key change only a segment flagged as a gap has a SHA-256 that counts, so there would be no snapshot. When the core writes the files is open (PRD OQ-190 (i), #355). The amendment of 2026-12-26 on the segment files answers that question; by it the core writes the missing files and makes the snapshot again before "backup failed" is shown.
   - **Canary.** Its item id is the id of the one item of type 9 in the image (ADR 0051 amendment of 2026-12-24 on the canary item, Proposed).
   - **Not from the vault.** The time comes from the clock, not from the image, and is read once for the manifest and the name. The format version, the SQLite and SQLCipher versions and the writer build are those of the running core.
4. **What follows a failed check of a snapshot.**
   - **The rule.** After a difference, an error, or an end before the check is complete, no backup is written, "backup failed" is shown, and the core enters `degraded` with "database damaged", or with "data missing" if `vault.db` is missing when the core is about to open it for the export or the comparison (ADR 0013 amendment of 2026-12-26 on page checks, point 4). SA 8 says "database damaged" already for a failed check (row "Corrupted database"); SA 5.4 and the row "Backup pipeline regression" of SA 8 named only the first two and now refer to the third. Before a migration, SA 5.7 rule 3 holds instead, also for the exception below: the migration does not start, and the core enters `degraded` with "cannot back up before upgrading". Only the length check before an open keeps its own reason there too: "data missing" for a missing `vault.db` and "database damaged" for one that is too short (ADR 0013 amendment of 2026-12-26 on page checks, point 4). If `PRAGMA cipher_status` does not return 1 for a file that an operation is still building, that operation fails instead (ADR 0013 amendment of 2026-12-26 on page checks, point 1); after any other failed check of such a file the rule holds until PRD OQ-190 (e) and (f) are answered. A Seal, a logout or a core exit that ends the check before it has reported a difference or an error is no failed check: no backup is written, and the core goes to `locked` at once, as SA 7.1 says. Point 1 of the ADR 0013 amendment of 2026-12-26 on page checks, by which any answer of `PRAGMA cipher_status` other than 1, or none, leads to `degraded`, holds for a read after which the core goes on; when a Seal, a logout or a core exit comes before the core has that answer and before a difference or an error is reported, `locked` holds, and a page error that SQLCipher had kept is then lost with the connection and shows again only when a later read takes that page from the file. The next backup is due as SA 5.4 says.
   - **One exception.** The core can end the check itself, by the bound on SQLite reads (ADR 0055), which covers both read transactions as a whole (point 2). The bound stops a read only in the export, in `PRAGMA integrity_check` of the image and in the comparison. If it runs out in any other step, for example in the `ATTACH` of the empty in-memory database or in the serialisation, the core lets that step finish and then ends the check. When the bound has ended the check, the core first finalizes every open statement of the check and lifts the bound. Only then does it ask `PRAGMA cipher_status` on both connections and `PRAGMA auto_vacuum` on the second one (point 2), each as a new read with a bound of its own. When all of the following is true, no backup is written, "backup failed" is shown, the core tries again later, at the latest when SA 5.4 makes the next backup due, and the vault keeps serving. Anything else, or no answer, leads to the rule.
      - The core's own record, set where the bound stops a read or ends the check between two steps, says that the bound ended the check. What SQLite reports is no such record: `sqlcipher_export` can fail with the same result code after a stop, on a malformed page with a valid MAC, and for lack of memory.
      - Apart from the interruption itself, the check has met no difference and no error that was reported to the core, neither before the stop nor after it.
      - If the bound stopped a read, SQLite reports for it an interruption and no other error, its error text included, or the read ended without an error because the stop came too late.
      - `PRAGMA cipher_status` returns 1 on both connections, and `PRAGMA auto_vacuum` returns 0 on the second one.
   - **What the exception does not say.** It says nothing about the pages that were not read, and the stop can hide a fault that the same read had met. The next complete check meets such a fault again if it is still there.
   - **What is still owed.** The maintainers decided on 2026-12-26 that a sound vault keeps serving (https://github.com/quiet-node/kexat/pull/335#issuecomment-8083948356, clarified in https://github.com/quiet-node/kexat/pull/335#issuecomment-8083977772). The exception carries that decision for one case, and #340 carries it in full. Until the change for #340 is merged, the rule holds in every other case and can stop a sound vault too. The open cases are PRD OQ-190.
5. **The canary.** An image equal to the live database holds the same canary, so this amendment adds no canary check on the image. The step that ADR 0051 proposes before each backup (PRD OQ-173) is separate, and nothing here rests on it.

**What the check finds and what it does not.**

- **Finds:** any difference between the image and the live database as the second connection reads it, in a sealed value, the value of any other column, a row (its `rowid` aside, point 1), the schema or the two header numbers, made while the image was exported, serialised or held in memory until the check read it.
- **Does not find damage that the live database already holds and the export copies faithfully:** both sides agree. Two other parts of the step find some of it: the kept page error, for a page that either connection reads and whose MAC fails (point 2), and the integrity check of the image, for an index that was copied as it is and does not match its table. Damage in a page that neither connection reads, such as a free page, stays unseen. So does an old page that a damaged WAL index gives to both connections, because its MAC is valid. The page MACs protect the live database, and the integrity check of this step reads the image; neither opens a sealed value.
- **Does not find an index entry of the image that differs from its row in the table only as `1` from `1.0` or as `0.0` from `-0.0`**, whether the export changed it or copied it from the live database: the comparison does not read the indexes, and `integrity_check` compares numbers by value. The table itself is compared.
- **Does not find every extra entry of a partial index**, that is an index with a `WHERE` clause: the comparison does not read it, and `integrity_check` does not compare the number of its entries with the table. The table itself is compared.
- **Does not find every change in a part of the image that holds no value**, such as another header field or the unused space of a page.
- **Does not cover what follows it.** A change to a part of the buffer after the check has read it and before the hash goes unseen. A change after the hash is found at a restore, by the manifest hash. For the encrypted file, the core checks the header (SA 4.11) and records the SHA-256 and size of the ciphertext, 0.1 reads the finished file back against that SHA-256, and the pipeline self-test runs a synthetic snapshot through the same code. None of these decrypts the real file: the core does not hold the recovery key. That a given file decrypts to the compared image is proved only by a restore or by the owner's `verify_backup` drill. This limit exists today and stays.

**Security and operational implications.** No new input and no new copy of the database: the comparison reads the buffer that the snapshot already holds, and the page caches of the second connection and of the connection that opens the image both count under the cap of SA 9.2, and no table is sorted (point 1), so that memory budget stands. No kind of secret is in memory that is not there today: the second connection holds a copy of K_db, as every read connection does, and both copies are held for the length of the comparison; how a Seal reaches a read connection is already owed by the storage work (ADR 0055), and so is a bound on SQLite reads, which this read needs too (point 2). Both page caches can hold K_auth and K_name in clear; without `cipher_memory_security` (SA 5.3) that memory is freed without being wiped. Both connections are closed when the comparison ends. SEC section 6 lists these copies. The check becomes stricter: it fails in more cases than the row counts did. Before this amendment SA 8 put the vault in `degraded` after a failed check and did not name a check that the core itself ended. Point 4 departs from that in two cases only: after a check that the core itself ended with no fault reported, the vault keeps serving, by the decision of the maintainers of 2026-12-26; and a page error in a file that an operation is still building ends that operation (ADR 0013 amendment of 2026-12-26 on page checks, point 1). No security claim is added (SEC 11 unchanged).

**Tests owed before the code.** Each case changes the image only, after the export, and must fail the check (point 4):

- one byte of a sealed value, with every row count equal;
- one byte of an unsealed column, two numbers of storage class `REAL` with different bits whose text reads the same (`0.0` and `-0.0`, in a column without a declared type), and a value whose storage class differs while its text reads the same;
- a key column in a table while its index stays unchanged: a text key, a key that changes from `1` to `1.0`, and one that changes from `0.0` to `-0.0`; and a text key in an index while its table stays unchanged;
- a row removed, a row added, and both at once in one table, so that the count stays equal;
- a table removed, a table added, an index, a view and a trigger each removed, the SQL text of a table and of a trigger changed under the same name, and the type of a table stored as a blob with the same bytes;
- a changed `user_version`, a changed `application_id`, and a changed row of SQLite's sequence table.

A test schema supplies the kinds of object that the vault's own schema does not use.

Further cases:

- an unchanged image passes while another thread commits writes after both transactions have started: before the export, between the export and the first read of the comparison, and during the comparison;
- an unchanged image passes for tables whose rows were inserted out of key order and partly deleted: one with a text key, one whose index covers all its columns, and one without an index; a `WITHOUT ROWID` table in the open database fails the check, and the schema of `vault.db`, new and after each migration, has no column named `rowid` in any letter case, no `WITHOUT ROWID` table and no `AUTOINCREMENT`;
- an unchanged image passes when the writer tries to commit between the starts of the two transactions: the commit waits until both have started. The test makes the two starts as separate calls, so it needs no seam beyond the closed list of TESTING_STRATEGY section 1;
- when age starts, neither read connection holds a transaction: after a commit made while both transactions were open, `PRAGMA wal_checkpoint(TRUNCATE)` is not blocked once the check has returned, and both connections are closed. The test calls the check and the encryption separately and looks between the two calls, so it needs no seam either. It proves that the check leaves neither connection and no transaction open, not that the rest of the backup path opens none before age starts (SA 6.13 step 2);
- for each of the two connections `sqlite3_db_readonly` reports the vault as read-only and a write to `vault.db` fails with `SQLITE_READONLY` (a busy error does not count, since a writable connection with an older view gets one too), and the export through the first one succeeds;
- the image is serialised once: the bytes that are hashed and archived are the buffer that was compared;
- a log entry committed after the check has returned and before the manifest is built: the manifest and the backup name carry the log count and the log head of the image, and the backup restores; the same with an image whose open segment has no entry, and with one whose log is empty (the test calls the check and the building separately and commits in between);
- an image, equal to the vault, in which a closed segment has no SHA-256 in its row, one without an equal Backup record, or one of an earlier epoch: no snapshot is written, "backup failed" is shown, the core keeps its state, and a change delta on an earlier snapshot is written; before a migration SA 5.7 rule 3 holds; if the check also reads a damaged page, the core enters `degraded`; with a segment flagged as a gap the snapshot is written (by the amendment of 2026-12-26 on the segment files, "no snapshot" holds only when the missing file cannot be written or the second image lacks a value too, and the earlier snapshot is one of the same epoch and schema version);
- a page that the comparison reads and that changes in the file after the export, while the first connection still holds it in its cache, and a first page that changes between the starts of the two transactions: the check fails, also when the changed page is an older one with a valid MAC, if it differs in something that is compared (for the first page the schema or a header number of point 1);
- a page of the open database that the comparison reads and whose MAC fails, also when it is the last overflow page of a large value and the last page that is read: the check fails;
- the last overflow page of a large value overwritten with zero bytes in the file of the open database, and an open database that uses auto-vacuum: the check fails;
- the pages of the image have no reserved bytes (byte 20 of its header is 0), which shows that the in-memory database took no key;
- an error during the export, the serialisation or the comparison: the check fails;
- an image that differs before a migration: the check fails, with the outcome of SA 5.7 rule 3;
- a `vault.db` that is missing when the core is about to open it for the export, and one that is missing when it is about to open it for the comparison, each also before a migration: no file is written and the core enters `degraded` with "data missing"; the same cases with a `vault.db` shorter than 4096 bytes: no file is written and the core enters `degraded` with "database damaged"; in all of them "backup failed" shows too when no migration is under way; a file that an operation is still building and for which `PRAGMA cipher_status` does not return 1 during the check: that operation fails;
- a failed check of a vault in force, once for a difference and once for wrong wrapped K_val bytes in the manifest: no file is written, "backup failed" shows, and the core enters `degraded` with "database damaged";
- a check that the core ends by the bound on SQLite reads, once during the export, once during `integrity_check`, once during the comparison while the reads of both sides are open, once between two rows and once during the `ATTACH`: with no fault, no file is written, "backup failed" shows, requests are served, and the next backup that SA 5.4 makes due is tried, also when the stop comes too late and the read ends without an error; the core enters `degraded` after a difference or an error, after a kept page error on each of the two connections in turn, also when SQLite reports only the interruption, when `PRAGMA cipher_status` gives no answer on each of them in turn, and when `PRAGMA auto_vacuum` on the second one returns anything but 0 or gives no answer; a check that anything other than this bound interrupts does not get the exception (until the change for #340 is merged); before a migration, the outcome of SA 5.7 rule 3;
- what the core may take from SQLite: a malformed page with a valid MAC, and a lack of memory, each without a stop: `degraded`; a stop on a read that such a page has already ended, so that SQLite gives the error text of that page with the result code of the stop: `degraded`; a stop after which SQLite reports any error but the error text `interrupted` with `SQLITE_INTERRUPT` or, for `sqlcipher_export`, `SQLITE_ERROR`: `degraded`; a stop after `integrity_check` has returned a row that names a fault, and a row of the comparison that differs and that SQLite returns after the stop: `degraded`; a stop of `integrity_check` after it has met a fault in the image and before it has reported it: no file is written, "backup failed" shows, requests are served, and the next check that runs to its end on an image with the same fault leads to `degraded`;
- a Seal, a logout and a core exit during the check, each before a difference or an error is reported, and also when SQLCipher keeps a page error that the core has not yet asked for: no file is written and the core is `locked`, not `degraded` (after a core exit, at its next start);
- a staged operation that is asked for during the comparison starts its checkpoint, and with it the write hold, only after both read transactions have ended, and a write asked for before that is committed;
- no error or log entry holds a key or a value.

**Evidence.**

- `sqlcipher_export` recreates the tables and indexes, copies the rows table by table with `INSERT INTO ... SELECT *`, copies the sequence table if the new database has one, then the entries of views, triggers and virtual tables; it sets neither `user_version` nor `application_id`: `src/sqlcipher.c` of SQLCipher 4.21.0, https://github.com/sqlcipher/sqlcipher/blob/v4.21.0/src/sqlcipher.c . VERIFIED 2026-12-24 by reading, not by a run.
- That `INSERT` goes into an empty table with the same definition, so SQLite copies it by `xferOptimization` (`src/insert.c` of the same version): it walks the stored table from its first row to its last and appends each one, with its `rowid` if the table has an index or an `INTEGER PRIMARY KEY`, and with a new number if it has neither. The order of the rows is kept in both cases, and each index is copied as it is stored, not built from the table. With `foreign_keys=ON` (ADR 0013) SQLite would not use this copy for a table that has a foreign key, but `sqlcipher_export` clears that flag for its own run (`src/sqlcipher.c`). It clears `count_changes` too and adds triggers only after the rows. The other conditions concern the form of the statement, which `SELECT *` meets, or compare the two definitions, which are the same here, or need a virtual table or an authorizer that refuses a read. VERIFIED 2026-12-25 by reading, and by runs with SQLCipher 4.21.0 on Linux: for tables with a text key, an `INTEGER PRIMARY KEY`, an index over all columns or no index, filled out of key order and partly deleted, an unchanged image was equal row by row in `rowid` order, and that read opened only the table; on a `WITHOUT ROWID` table with an index over all columns that starts with the key, a `NOT INDEXED` read in key order opened only the index. With `foreign_keys=ON` on the exporting connection the image was equal too for tables with a foreign key, among them one that refers to itself and one, plain and `STRICT`, with a check, a default expression, generated columns, a trigger, a partial index and an expression index.
- For a page whose MAC fails, `sqlite3Codec` in the same file returns a page of zeros and keeps the error for later reads. `readDbPage` in `src/pager.c` reports an error only when the codec returns no page at all, `accessPayload` in `src/btree.c` returns no error when the last overflow page that the read needs holds zeros, and `sqlite3Step` in `src/vdbeapi.c` then sets the error code of the connection to `SQLITE_ROW`, so the query sees a good row. A zeroed B-tree page is reported as corrupt, because its page type is not valid. All of version 4.21.0, https://github.com/sqlcipher/sqlcipher/tree/v4.21.0/src . VERIFIED 2026-12-25 by reading, and 2026-12-26 by a run with that version on Linux: with a row over three overflow pages, a query for a column that ends on the second page got a wrong value and no error when that page was damaged, a query for the whole value the same with the last page, and `cipher_status` then gave 0 each time.
- `PRAGMA cipher_status` returns 1 only for a connection with a key and no kept error, and the answer is fixed when the statement is prepared; a page of zero bytes whose MAC fails is accepted without an error when the database uses auto-vacuum: `src/sqlcipher.c`. `ATTACH` without a `KEY` clause gives the attached database the key of the main one, and `KEY ''` gives it none: `src/attach.c`. `mode=ro` in the URI of the main database does not reach an attached one, which takes the flags of the open call: `src/main.c` and `src/attach.c`. All of version 4.21.0 (same source). VERIFIED 2026-12-25 by reading, not by a run.
- In WAL mode a reader and a writer do not block each other, a read transaction sees one point in time, and a checkpoint cannot run to completion past a reader that is still open: https://www.sqlite.org/wal.html . VERIFIED 2026-12-24.
- `sqlite3_deserialize` opens a buffer in place, with a read-only flag, and the image must not be in WAL mode: https://www.sqlite.org/c3ref/deserialize.html . VERIFIED 2026-12-24.
- `integrity_check` tests the format and the consistency of the file (record format, page use, indexes, constraints): https://www.sqlite.org/pragma.html#pragma_integrity_check . VERIFIED 2026-12-24. That it returns `ok` after one byte of a stored blob was changed: VERIFIED 2026-12-24 by a run with SQLite 3.46.1 on Linux. The same after the last overflow page of a value was overwritten with zeros: VERIFIED 2026-12-25 by such a run.
- `integrity_check` compares the number of entries of an index with the rows of its table only for an index without a `WHERE` clause: `src/pragma.c` of SQLCipher 4.21.0. An entry whose row had been removed was reported for a full index, and `integrity_check` returned `ok` with the same entry in a partial index. VERIFIED 2026-12-26 by reading the source and by a run with SQLite 3.46.1 on Linux.
- An export that was interrupted left `cipher_status` at 1, and one that met a page whose MAC fails left it at 0. VERIFIED 2026-12-26 by runs with SQLCipher 4.21.0 on Linux.
- What a stopped read reports. `sqlcipher_export` passes on the error text of the statement in it that failed; its result code depends on the way of the stop. At the 996 stop points in the export of a sound file (below), the callback once gave `SQLITE_ERROR` 990 times and `SQLITE_INTERRUPT` 6 times, the callback from there on gave `SQLITE_INTERRUPT` every time, and `sqlite3_interrupt` gave `SQLITE_ERROR` 989 times, `SQLITE_INTERRUPT` 6 times and came too late once; with the callback left on at only every 5, 6, 10 or 100 steps, the export gave `SQLITE_ERROR`. A sound file was stopped at each of 1642 points where SQLite calls the progress callback when it is set to every step: 996 in the export, 103 in two comparison reads and 543 in `integrity_check`. Each point was stopped in three ways: by the callback once, by the callback from there on, and by `sqlite3_interrupt`. In all 4926 stops the error text was `interrupted`, except 6 stops by `sqlite3_interrupt` that came too late: these reads ended without an error and with their full result. `cipher_status` stayed 1. With a page whose MAC fails and the callback stopping at every step from there on, 71 of 409 stops of the export and 12 of 15 stops of a comparison read reported only the interruption while `cipher_status` was 0. The callback that stops at every step from there on also stops a statement that a malformed page with a valid MAC has already ended: 5 of 467 stops of the export and 3 of 6 stops of a comparison read gave `SQLITE_INTERRUPT` with the error text of that page; with `sqlite3_interrupt` the result code stayed that of the fault, with the same text. `integrity_check` of an image with an unused page, stopped by the callback at each of 334 points, gave `SQLITE_INTERRUPT` and the text `interrupted` every time: 28 stops came before the fault was met, 9 after it was met with no row that names it, and 297 after that row. With a malformed page it was 34, 11 and 142 of 187 stops. With `sqlite3_interrupt`, 1 and 3 stops came after the fault was met with no row that names it. These three groups were counted with a counter in a copy of the pinned source. `cipher_status` and `auto_vacuum` gave no answer with the callback left on at every 1 to 5 steps, a row and then the interruption at every 6 steps, and an answer at every 10 or 100 steps; after `sqlite3_interrupt` they gave no answer while the interrupted read was still running, and answered once it had returned its interruption, finalized or not. With every statement finalized and the stop lifted first, as point 4 asks, both answered every time. A stopped `ATTACH` could report `unable to open database: :memory:`. VERIFIED 2026-12-26 by runs with SQLCipher 4.21.0 on Linux and by reading the pinned source. Not covered: `rusqlite`, macOS, the real schema, and a stop during `sqlite3_serialize`, `sqlite3_deserialize` or `DETACH`.
- `quick_check` does not verify that index content matches table content: https://www.sqlite.org/pragma.html#pragma_quick_check . With a key changed in the table of an image and not in its index, a read in the order of the index returned the old key and a read with `NOT INDEXED` the changed one, `quick_check` returned `ok`, and `integrity_check` reported a row missing from the index for a text key, but returned `ok` when the key had changed from `1` to `1.0` or from `0.0` to `-0.0`. VERIFIED 2026-12-25 by runs with SQLite 3.46.1 on Linux, and all but the read in the order of the index also with SQLCipher 4.21.0.
- A read transaction starts with the first read, not with `BEGIN`, and while it is open its connection does not see what other connections commit: https://www.sqlite.org/lang_transaction.html . VERIFIED 2026-12-25.
- With plain SQLite 3.46.1 on Linux, VERIFIED 2026-12-25 by runs: two connections whose read transactions both start between two commits see the same content while a third connection commits writes, and see different content when a commit lands between the two starts; a byte that changes in the file after the export is seen by the second connection and not by the first, which reads its cache; a header number that changes in the first page of the file is not seen by a connection that already holds that page, also after `PRAGMA shrink_memory`, and is seen by a connection opened later; `SQLITE_OPEN_READONLY` and `query_only` block the export, and `mode=ro` allows it and refuses a write to the main database with `SQLITE_READONLY`, where a writable connection with an older view gets a busy error; with a commit made after a read transaction started, `wal_checkpoint(TRUNCATE)` is blocked until that transaction ends; `INSERT INTO ... SELECT *` keeps the `rowid`s of a table with a text primary key and gives new ones to a table without an index, and keeps the order of the rows in both; `sqlite_sequence` stays in the schema after the only `AUTOINCREMENT` table is dropped; `integrity_check` returns `ok` for a table whose type in the schema is a blob with the bytes of `table`, and the condition `type='table'`, with which the export selects its tables, passes it over.
- That two read connections of SQLCipher through `rusqlite`, started between two commits, see one state while writes commit, that the export works with `vault.db` opened by `mode=ro`, and that a kept page error shows there too at a read after `PRAGMA shrink_memory` and in `PRAGMA cipher_status`, as `cipher_status` did in the runs above without `rusqlite`: UNVERIFIED. The two measuring rows check all three and do not pass without them. If one does not hold, this section returns for another way, and no code rests on it before that.

**Consequences.** Every snapshot costs one more read of every table of the live database and one of every table of the image. A build that writes a wrong image is caught at its first snapshot, not at a restore; until the change for #340 is merged, that also stops a sound vault (point 4). The row count comparison of a migration (SA 5.7 rule 4, ADR 0035) and the comparison of a change delta (SA 5.4) stay as they are.

**Revisit conditions.** The measurement shows that the open read transaction lets the WAL grow past what the free-disk rules allow, the snapshot stops being a plain export of the whole database, or an export no longer keeps the order of the rows.

## Amendment (2026-12-26): when the core writes the backup files of closed log segments (Proposed)

Proposed. It answers PRD OQ-190 (i) and completes the item "Closed segments" in point 3 of the amendment of 2026-12-25 on the snapshot image (Proposed). In the cadence list above it replaces the line "Segment close" and, in the line "Log-only appends", the words "or segment file". No file format, name or key changes.

**Context and problem.** A snapshot lists every closed log segment with the SHA-256 of its backup file. By the item named above, no snapshot is written while a closed segment has no SHA-256 that counts. The records say that a segment file is "written once when a segment closes" (SA 5.4). They do not say which part of the core writes it, when its SHA-256 is stored, or what happens when the file is missing. After a restore or another change of the epoch, no segment has a SHA-256 that counts except one flagged as a gap, because a segment is written once for each epoch ("Written once, per epoch" above). Without a rule the vault makes no snapshot from then on.

In this amendment an **uncounted segment** is a closed segment that is not flagged as a gap and has no SHA-256 that counts by that item. A **run** is one attempt of the core to make a snapshot.

**Requirements and constraints.**

- The smallest rule that gives each case one outcome, with no new state, field, lock, queue or mark on disk.
- A Seal, a lock, the end of grants, a guard raise and the close of a segment never wait for a segment file. A sound vault keeps serving.
- After a crash or a power loss at any point, the next run or the next start goes on without a repair step.
- A segment holds up to 64 MiB of entries (SA 5.4) and a manifest lists up to 4,096 segments (item 12 of the byte-layout amendment). After a change of the epoch all of them are uncounted, except the gaps.
- Change deltas stay as they are.

**Options considered.**

- **Write the file when the segment closes.** A close, a backup and an operation that changes the epoch can then all write the same file, which needs a rule for two writers. A second way is needed all the same, because a full disk, a crash after the close and a new epoch leave segments without a file.
- **Store the SHA-256 only in the snapshot that lists it.** The manifest would then hold a value that the image does not have, against point 3 of the amendment of 2026-12-25.
- **List the files of the old epoch in the snapshots of the new one.** A restore would then need the retired recovery key, against SA 6.14 step 6.
- **Let the snapshot write what it lacks (chosen).** One moment and one writer cover the close, the failed write, the crash and the new epoch.

**Decision.**

1. **One moment, one writer.** Only a run writes segment files. When an image has passed its checks and has uncounted segments, the core frees the image, writes the file of each uncounted segment, one at a time and in ascending order, and then at once makes the snapshot again, with a new image and new checks. This holds for every snapshot: an ordinary one, the one before a migration (SA 5.7 rule 3), the last one of a vault that a restore replaces, and the first one of a new epoch. A segment that closes writes no file and waits for none. The core makes one backup file at a time; a change delta that falls due is made between two segment files. A check that fails or does not finish is not covered here (point 4 of the amendment of 2026-12-25, PRD OQ-190).
2. **From which state.** The list of uncounted segments, the vault id, the epoch, the backup recipient, K_auth and K_name come from the image that passed its checks, never from a later read of the vault. The entries come from the closed file `log-<n>.db`, which no longer changes.
3. **Order for each file.**
   - (a) The core builds the archive in memory, records the SHA-256 of the encrypted file and writes that file under one fixed temporary name, over any file left there. The plain entries never reach the disk.
   - (b) It flushes the file with `F_FULLFSYNC`, reads it back and compares the SHA-256.
   - (c) It renames the file to its name and flushes the directory.
   - (d) One transaction stores the SHA-256 in the segment row and adds the Backup record.

   A SHA-256 that counts therefore never exists without its complete file. A file that has passed (d) is kept when the run ends early, and the next run goes on with the rest.
4. **A file without a Backup record** is what a stop between (c) and (d) leaves. Nothing trusts it: its SHA-256 does not count, no snapshot lists it, and the core does not list it for the copier (ADR 0059, amendment of 2026-12-22 on the copier). The next run writes the segment again, and the rename replaces the file. If the epoch changes first, the file goes with the others of its epoch, which are found by their name tag and not by a record (SA 5.4; ADR 0059, amendment of 2026-12-22 on restore, point 10). The one exception, for the last snapshot before a restore, is in the ADR 0059 amendment of 2026-12-26 on segment files.
5. **A run ends after two images at most.** If the second image has an uncounted segment too, the run ends without a snapshot. In a sound vault that happens only when a segment has closed in between. A run also ends without a snapshot at the first segment file that cannot be written, for example on a full disk, after an encryption error, for lack of memory, or when the bound on SQLite reads stops the read (ADR 0055). Then:
   - "backup failed" is shown, the core keeps its state, and it tries again when SA 5.4 makes the next backup due and after one hour at the latest (a proposed choice). Change deltas still extend the last snapshot of the same epoch and schema version.
   - Before a migration SA 5.7 rule 3 holds, and the migration does not start.
   - The last snapshot before a restore "cannot be produced", and the restore stops (ADR 0059, amendment of 2026-12-22 on restore, point 5).
   - An operation that builds a new epoch ends without its commit.
6. **A write hold drops a running backup.** When a staged operation starts its write hold (SA 5.3.1 step 7), a transaction of point 3 (d) that has begun ends first, and the core then drops the running backup of the generation in force and deletes its temporary file. Nothing is lost by that: during the hold its Backup record could not be stored, so it could not count. The backups of the operation start only after that. If the operation ends without its commit, the core starts the dropped backup again at once. So no file of the old epoch is finished after the commit of a new one, and no value reaches another generation. A Seal or a lock acts at once and ends a run as a crash does; what (d) has stored stays. A guard raise and the end of grants are ordinary steps beside a run, and during an operation they cancel it (SA 5.3.1 step 7). None of them waits for a segment file.
7. **A new epoch.** Every operation that changes the epoch makes the first backup of the new generation by points 1 to 5, before its commit. The order is: build the generation; write the segment files and store their values; make the snapshot and store its Backup record; then the checkpoint and the last file check of the new `vault.db`, after which nothing writes to that file (ADR 0013, amendment of 2026-12-26 on page checks, point 2); then the flush and the `CURRENT` rename (SA 5.3.1 step 4). The restore test before the commit covers the segment files too (SA 6.14 step 6). Until the commit the files lie apart from those of the generation in force: in 0.1 in `backups/staged/`, in later releases in `tmp/`, where the core passes none of them to the app before the commit. If the operation ends without its commit, the core deletes every file that it wrote for this backup; their name tags verify under no key that the vault knows, so nothing else would remove them. A migration that keeps the epoch keeps the values, the Backup records and the files.
8. **Damage is not a missing file.** A `log-<n>.db` that is missing, too short or fails a page check when a run reads it has the outcome that points 1 and 4 of the ADR 0013 amendment of 2026-12-26 on page checks give it: `degraded`, "database damaged". If the file belongs to a generation that an operation is still building, the operation ends without its commit instead. Before a migration SA 5.7 rule 3 holds.
9. **Later releases, `tmp/`.** The cap of 256 MiB and the 2-hour stop of the courier queue (SA 5.4) do not apply to the segment files of the first backup of a new epoch, nor to those written for the snapshot before a migration, which is exempt already. A segment file that has a Backup record and is not yet acknowledged is no orphan in `tmp/`.

**How long and how large.** The first snapshot after a long time without one, or after a change of the epoch, can meet many uncounted segments. These limits hold:

- **Disk.** One temporary file at a time, and the free-disk rules of a snapshot apply before each segment file. The finished files are the ones that the vault keeps for its life in any case (SA 5.4), at about 0.9 GiB a year (SA 9.3).
- **Memory.** One image or one segment at a time, a segment with at most 64 MiB of entries.
- **Time.** At most 4,096 files. The read of each segment is a read of its own under the bound of ADR 0055, and one file that cannot be made ends the run. The total time grows with the log and is not measured. A run that ends early has not worked in vain, because each finished file counts.
- **Serving.** The work runs neither on the actor nor on the writer thread; the writer only runs the short transaction (d). No read transaction on `vault.db` is open while a segment file is written, so checkpoints go on and requests are served. During a write hold agents wait in any case.

**How each case ends.**

| Case | Outcome |
|---|---|
| The first snapshot of a new generation or epoch | Point 7: the operation writes the files before its commit, and deletes them if it does not commit |
| A segment has closed and its file is not written | Point 1: the next run writes it |
| The core ended between the write of the file and the commit of its value | Point 4: the next run writes it again under the same name |
| The write fails once, or every time | Point 5: finished files stay and the core tries again; while it always fails there is no new snapshot, "backup failed" stays, and change deltas go on |
| Two writers | Cannot happen: only a run writes segment files, and the core makes one backup file at a time (point 1) |
| A value that arrives late in another generation or epoch | Cannot happen: the hold drops the run first (point 6) |
| The last snapshot before a restore, under the write hold | Points 1 to 5, with the storing of the values and of its Backup records as the only writes (ADR 0059 amendment of 2026-12-26) |
| The state from which epoch and keys are read | Point 2: the image that passed its checks |
| A missing value before a migration | The core writes the file first (point 1); if it cannot, SA 5.7 rule 3 holds (point 5) |
| The order of file and value | Point 3: the file is flushed, read back and renamed before its value is stored |
| The next try after a missing file is written | At once, in the same run (point 1) |

**What a crash or a power loss leaves.** Before the rename: a temporary file, which the next run overwrites. Between the rename and the commit of the value: point 4. After that commit: a file that counts. Inside an operation before its commit: the previous generation stays in force and the next start deletes the uncommitted files. After the commit: the next start finishes the moves (ADR 0059, amendment of 2026-12-26 on segment files).

**Trade-off analysis.** A run that meets uncounted segments makes two images, which costs one more export and check about once a month. In return there is one writer, one order and one place where a missing file is found. A segment file is now written with the next snapshot and not at the close, up to about a day later. The stated loss bound of the log does not change, because it already is one snapshot a day.

**Security and operational implications.** No guard is loosened. The files have the recipient, the name tag and the keys that they have today. A run holds K_auth and K_name for as long as it writes files, in the secret buffer type (AGENTS.md section 7.2), and reads up to 64 MiB of plain log entries into memory for each segment. The core still cannot decrypt a finished file, so nothing here proves that a given segment file opens. No security claim is added.

**Tests owed before the code.** They call the steps one by one and use the crash and disk-full harness of TESTING_STRATEGY 7.1 and 7.4, with no new test seam.

- A segment closes and the core stops before the next run: that run writes the file, stores its value and makes the snapshot in the same run, without a new trigger.
- A stop after each step of point 3: a value never exists without its complete file. After a stop between the rename and the commit, the file is not listed for the copier, no snapshot lists it, and the next run replaces it.
- The disk fills at the first and at a later segment file: no snapshot, "backup failed", the same state, the finished files keep their values, a change delta still extends the last snapshot, and the next run writes only the rest. With a disk that stays full, the core tries again within the hour and not in a loop.
- A segment closes between the two images: the run ends after the second image, and the next one makes the snapshot.
- A segment closes while the file of another one is written: the close does not wait and writes no file. A change delta that falls due meanwhile is made before the next segment file.
- A restore and a change of the epoch each start while a segment file of the old epoch is written: it is dropped, no file of the old epoch is finished after the commit, no value reaches the new generation, and after a cancelled operation the backup starts again at once.
- A Seal, a lock and a guard raise during a segment file: none waits for it.
- A restore and a change of the epoch over several closed segments, one of them a gap: every other one gets a new file under the new keys, all values are stored before the last file check, and the first snapshot lists all of them. A cancelled one leaves none of these files.
- A later owner change, for example of the backup place, while a segment file is written: file, name and record agree with the checked image.
- Before a migration, one uncounted segment: the file is written and the migration goes on; with a full disk it does not start and SA 5.7 rule 3 holds.
- A `log-<n>.db` that is missing, cut or has a changed byte when a run reads it: the outcome of point 8, and no file with its name appears.
- An image with 4,096 closed segments, small ones: one temporary file at a time, requests are served and WAL checkpoints go on during the run.
- The last snapshot before a restore, with an uncounted segment whose file exists and with one whose file does not: the tests of the ADR 0059 amendment of 2026-12-26 on segment files.

**Evidence.**

- The segment row holds the SHA-256 of the backup file, and the Backup record holds kind, epoch and SHA-256 (SA 5.1). No record names the part of the core that writes a segment file, or the moment at which its value is stored. VERIFIED by reading SA 5.1, 5.3.1, 5.4, 5.7, 6.13 and 6.14 and ADR 0059, 2026-12-26.
- Two encryptions of the same segment give different bytes: age takes the file key and the payload nonce from a random generator for each file. VERIFIED, https://raw.githubusercontent.com/C2SP/C2SP/main/age.md , 2026-12-26.
- That a run over many segments ends in an acceptable time, inside a restore too, is UNVERIFIED. `F5/SP-3` measures it, and `SA/S-23` for 0.1.
- That the order of flush, rename and directory flush holds on APFS across a real power cut is UNVERIFIED (RISK_REGISTER R-63).

**Consequences and accepted compromises.**

- A restore and every other change of the epoch take longer and need more disk space the longer the log is. The deadline of 15 minutes without owner input (SA 5.3.1 step 7) runs meanwhile.
- While a segment file can never be written, there is no new snapshot. The change deltas go on, as after any other failed snapshot.
- The content of a segment file is not checked against `log-<n>.db` before it is encrypted, except by the page check of the read (ADR 0013).
- The rule rests on a stored value staying stored. If a power loss took back the commit of point 3 (d), the segment would be uncounted again and its file replaced, and a snapshot that already lists the old file would show a gap at a restore. What holds when the newest commits are lost is ticket #338.
- A finished file that is later lost from the backup directory is not noticed by this rule. A restore then shows the segment as a gap.
- What `clear_log_archive` and `accept_older_vault`, both in later releases, do to segment files is not decided here.
- Dependents changed with this amendment: SA 5.3.1, 5.4, 5.7, 6.13, 6.14 and 14, the ADR 0059 amendment of 2026-12-26 on segment files, PRD section 21 (OQ-190), IMPLEMENTATION_PLAN, TESTING_STRATEGY 7.1 and 7.4, and the ADR index. The segment row and the Backup record of SA 5.1 stay as they are.

**Revisit conditions.** The measurement shows that the files of a new epoch take so long that the 15-minute deadline or the length of the write hold is a problem, or a later release lets the owner remove old segments.

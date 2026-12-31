# ADR 0015: Backup: age v1 hybrid recipient via pinned reference binary, app as courier, names bound to manifests

## Status

Accepted 2026-12-07 (decision panel F5, SA-D7). Pending spike F5/SP-4 and internal cryptography review (ADR 0042); F5/SP-5 retired (PD-53); F5/SP-6 applies to the age binary only and no longer gates the design (amendment of 2026-12-09). Amended 2026-12-07 (REL-04, REL-06, REL-11, REL-15, REL-16, SEC-06; DP-10, DP-1; PD-31, PD-37; see Amendments). Amended 2026-12-08 (PD-46, see Amendment): external review gate superseded by ADR 0042. Amended 2026-12-08 (PD-47, see Amendment): age binary check has no Team ID. Amended 2026-12-09 (PD-50, PD-51, PD-53, see Amendment): the `age` crate in the core replaces the age child; backup cuts. Amended 2026-12-11 (see Amendment): one statement of the cadence; where restore decryption runs raised as PRD OQ-53. Amended 2026-12-11 (see Amendment; its content is Proposed): F5/SP-6 re-scoped for the `age` crate stays a Gate. Amended 2026-12-22 (see Amendment; its content is Proposed): byte layouts of the backup MACs and file-name tags for release 0.1. Amended 2026-12-21 (see Amendment, agent-first 0.1 scope; accepted with ADR 0059 on 2026-12-21): in 0.1 a `kexat` LaunchAgent, not the app, copies the finished ciphertext, and every change follows the agent cadence; the age construction and manifest rules are unchanged. Amended 2026-12-22 (see Amendment, the backup queue bound does not apply in 0.1; Proposed, pending PRD OQ-165): no size or time stop on the core's backup files in 0.1. Amended 2026-12-24 (see Amendment, form of the published derivation script; accepted 2026-12-24 by the CTO session, PRD PD-139): one Python 3 file with the standard library only. Amended 2026-12-24 (see Amendment, command and limits of the published derivation script; accepted 2026-12-24 by the CTO session, PRD PD-143): the command is `python3 -I -S`, and stock `age` opens the archive and does not unseal the secret values in it, which narrows "readable without our product". Amended 2026-12-25 (see Amendment, release test and environment variables of the published derivation script; accepted 2026-12-25 by the CTO session, PRD PD-153): the release test checks the opened archive, three more start-up cases run on macOS, and one more limit is stated. Amended 2026-12-25 (see Amendment, the check of a snapshot image before encryption; Proposed): one read transaction holds the counts, the export and `PRAGMA main.cipher_status` after it, the image always gets the full `integrity_check`, and every value of the vault in the manifest comes from the image that passed its checks. Amended 2026-12-26 (see Amendment, when the core writes the backup files of closed log segments; Proposed): the making of a snapshot writes each missing backup file of a closed segment first; the close of a segment writes no backup file. Amended 2026-12-27 (see Amendment, a new recovery key in 0.1; PRD PD-162): the statement that 0.1 has no re-issue no longer holds. Amended 2026-12-30 (see the notes of that date in the byte-layout amendment of 2026-12-22; Proposed): the name forms and the member order are written out, a conflict suffix is 1 to 999, the manifest refuses more values, and a delta must fit the file that it extends. Amended 2026-12-30 (see Amendment, the wrap of K_val in the manifest; PRD PD-180): `kval_wrap` has 146 hexadecimal digits and `format_version` of the manifest is `2`. Amended 2026-12-30 (Proposed; see Amendment, segment ids without a hole, a head of zero bytes and where the wrap is checked). Amended 2026-12-30 (see Amendment, how a restore applies change deltas; accepted 2026-12-30 by the CTO session, PRD PD-112, PD-144): a delta may start below the log count of the snapshot that it is applied to, the log links the two, a delta carries every changed row, and `delta.json` loses the field `extends_tag`. What a restore asks and shows the owner in addition waits for the maintainers as far as the status of that amendment says.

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
- **Restore** applies the newest snapshot, then the change deltas that extend it in order, and the closed segments it lists. *Note (2026-12-30): the order is that of the amendment of 2026-12-30 on how a restore applies change deltas.*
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

ADR 0059 item 21 (PRD OQ-128) proposes these 0.1 changes to the copy step and the loss bound, with the age construction and the manifest rules unchanged. The copier is the `kexat` binary run as a LaunchAgent in the owner's session (ADR 0002 amendment); it handles ciphertext only. The core keeps the full current retention set in a core-owned directory the agent cannot touch, and the copier checks each acknowledged copy against the ciphertext SHA-256 the core records and rewrites any copy that is missing or does not match, so an agent's deletion or change costs only the time to re-copy. Every `kexat` CLI and MCP reply carries a fixed staleness banner when copy 1 is older than 24 hours, and the copier posts a macOS notification (the mechanism from a non-bundled binary is UNVERIFIED; SA/S-14 records it). A change delta always starts at the high-water mark kept in `state/`, the newest acknowledged file; at start, if the committed log count is above it, a delta is written at once. Restore stops at the first gap and names the records whose latest changes are lost, as lost values. *Note (2026-12-31): what is named is in point 7 of the amendment of 2026-12-30 on how a restore applies change deltas.* Cadence in 0.1: every change follows the agent cadence of this ADR (a change delta within 60 seconds, a full snapshot at most once a day), so every change is backed up within 60 seconds; an import makes one snapshot after it commits. Stated limit: off-Mac copies can be deleted by any program running as the owner; only an unplugged drive survives that (PD-18's limit). Item 20 (OQ-128) proposes that the recovery key is shown only to the root `kexat setup` peer on the terminal's alternate screen, and that a lost paper recovery key makes the backups unopenable, since 0.1 has no re-issue (item 19). Spike SA/S-14 gates the copier, and SA/S-7 the staged-operation faults (OQ-129). The original decision stays in force for 0.2, and for 0.1 too until ADR 0059 is accepted and OQ-128 and OQ-129 are ruled.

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
- *Note (2026-12-30, Proposed): the order of the members.* It is the same for the three kinds: the JSON member, its `.hmac` member, the database member, `pad`. A snapshot holds `manifest.json`, `manifest.hmac`, `vault.sqlite`, `pad`; a change delta `delta.json`, `delta.hmac`, `delta.sqlite`, `pad`; and a segment `segment.json`, `segment.hmac`, `segment.sqlite`, `pad`. This is the order of SA 5.4, repeated here so that this ADR is complete without it.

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

*Note (2026-12-30, Proposed): the three forms, written out.* They are those of SA 5.4, repeated here so that this ADR is complete without it:

| Kind | Name |
|---|---|
| Snapshot | `<vid8>-e<epoch>-<logcount>-<UTCtime>-<head8>-<tag>.age` |
| Change delta | `<vid8>-e<epoch>-d<logcount>-<UTCtime>-<head8>-<tag>.age` |
| Segment | `<vid8>-s<segid>-<tag>.age` |

The letters `e`, `d` and `s` are lowercase and stand directly before their number. The `d` before the log count is the only difference between a delta name and a snapshot name.

- **Writer.** It builds the name and the tag from the same values, and writes the same values in the JSON member. A time outside `19700101T000000Z` to `99991231T235959Z` (0 to 253402300799 Unix seconds) is refused, by the writer and by the verifier.
- **Verifier.** The parsed text becomes integers and raw bytes before the input is built, so no decimal or hexadecimal text enters it (rule 5). The verifier checks that `<vid8>` matches its own vault id and uses that full vault id in the input. It selects the label from the kind the name shows, and compares the 16 tag bytes in constant time. A snapshot or delta name that shows the live epoch is checked under the current K_name only, one that shows a lower epoch under each retired K_name only (SA 5.2), and one that shows a higher epoch is an "unrecognised file", because a genuine one is tagged under a K_name that this database does not hold. A segment name shows no epoch, so it is checked under the current K_name and then each retired one, and it never changes state. It also rebuilds the canonical name from the fields and compares it byte for byte (SA 4.3), so a leading zero, an upper-case hexadecimal digit, an invalid date or any other second spelling is refused. A known conflict suffix is stripped first (SA 4.3). Proposed: the only known suffix in version 1 is one space and a decimal number of 1 to 3 digits, with no leading zero, directly before `.age` or, for a marker (ADR 0017), `.marker`. A name with any other extra text is not recognised: it holds no request, and the file stays a restore candidate that is accepted only on its MAC. The names that each sync service really writes are UNVERIFIED.
  - *Note (2026-12-30, Proposed).* The number of a known conflict suffix is 1 to 999, so ` 0` is not one. This holds for `.age` and for `.marker`.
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

*Note (2026-12-30, Proposed): values of the manifest that are refused.* The writer writes no such manifest, and the reader refuses it with a typed error, when:

- `schema_version` is 0. The first schema has the number 1, so a number that nobody has set is never taken for a version. The reader of `delta.json` refuses 0 as well;
- `last_seq` of an object of `segments` is 0, is not greater than the `last_seq` of the object before it, or is greater than `log_count`. It can equal `log_count`, because the open segment can be empty. The rule holds for a flagged gap too. The reason for the first two is in the note of the same date in ADR 0016, Decision 5; for the third, that the log count is the sequence number of the newest entry;
- `last_seq` of the last object of `segments` equals `log_count` and its `log_head` is not the `log_head` of the manifest. Both then name the same entry, the newest one;
- `log_count` is 0 and `log_head` is not 32 zero bytes, or `log_count` is not 0 and `log_head` is 32 zero bytes. The log is empty in the first case, and the ADR 0014 amendment of 2026-12-22 gives an empty log that head. `segments` is then empty too, by the rule above, since no `last_seq` lies between 1 and 0;
- `writer_build` does not have the form that the ADR 0016 amendment of 2026-12-22 gives a floor string: one to three decimal integers joined by periods, each at most 4,294,967,295 and with no leading zero. A restore can raise the core floor to this value, so another text never reaches that comparison.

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
| 9 | `extends_tag` | Hex, 32 | Name tag of the snapshot or delta that this file extends, the tag that the high-water mark stores (SA 5.3). Taken out by the amendment of 2026-12-30 on how a restore applies change deltas, point 8 |
| 10 | `database_sha256` | Hex, 64 | SHA-256 of `delta.sqlite` |
| 11 | `schema_version` | Counter | Schema version of the rows in `delta.sqlite` |

The reader refuses a file whose `first_seq` is 0 or greater than `last_seq`. `first_seq` is one more than the log count of the extended file, and the reader refuses any other value. *Note (2026-12-30): replaced by the amendment of 2026-12-30 on how a restore applies change deltas, points 3 and 8.* It also refuses a delta whose `schema_version` differs from that of the snapshot at the start of its chain, so the first backup after a migration is a full snapshot (proposed).

*Note (2026-12-30, Proposed): a delta must fit the file that it extends.* The extended file of a delta is the one whose name tag equals its `extends_tag`. Before the reader applies the delta, that file must be the last one applied, and three more fields must fit the verified JSON member of that file:

- `vault_id` and `epoch` equal those of that file;
- `previous_head` equals its `log_head`.

The reader computes the name tag of a file from the JSON fields of that file (item 7 for a snapshot, item 8 for a delta) and does not read it from the file name. The key is the K_name that the Vault row in the snapshot at the start of the chain holds as the current one, for every delta of the chain. The core makes a new K_name whenever the epoch rises (SA 5.2, SA 6.14), and `epoch` is the same along the chain. A delta of a vault generation with other keys that has the same epoch number (ADR 0017, amendment of 2026-12-28, point 4) fails its `delta.hmac`, because that generation has another K_auth. So this one key made every tag in the chain. The reader has the key once the snapshot has verified. It tries no retired K_name and no key of the generation that the restore builds.

A delta that does not fit is not applied, as for a wrong `first_seq`, and the restore keeps what it has applied so far. Two deltas can extend one file, so a delta that names another file does not end the chain while another one fits. In which order the reader tries them stays open (PRD OQ-141). *Note (2026-12-30): decided. The amendment of 2026-12-30 on how a restore applies change deltas sets the order and replaces the rule on the extended file; the checks of `vault_id`, `epoch` and `previous_head` stand there.* In 0.1 the chain ends when no delta that is left fits, and the restore names the records whose latest changes are lost (ADR 0059 item 21). *Note (2026-12-31): what is named is in point 7 of the amendment of 2026-12-30 on how a restore applies change deltas.*

*Note (2026-12-30, Proposed): the log inside the delta, and deltas that are gone.*

- The log entries in `delta.sqlite` have to match the JSON member of the same file. The first one has the number `first_seq` and the previous hash `previous_head`, they follow one another without a gap, and the last one has the number `last_seq` and the hash `log_head`. Otherwise the delta does not fit, and no row of it is applied.
- The restore can name lost changes only from a delta that is still in the folder. If somebody has deleted the newest deltas, nothing in the folder shows it, and the restore cannot name what is lost. On the same Mac the high-water mark still gives its warning that a newer backup existed. A new Mac has no mark (SA 5.6).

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

With every field at its greatest length, `delta.json` is 525 bytes and `segment.json` is 367 bytes. *Note (2026-12-30): `delta.json` is 476 bytes without `extends_tag`, see the amendment of 2026-12-30 on how a restore applies change deltas, point 8.*

### Test vectors needed

None is written here; they wait for M1 and belong to spike F5/SP-10.

- One vector of input bytes and output for each of the six layouts.
- For each MAC: an empty JSON member (its MAC verifies and the parse then refuses it), a member at its cap and one byte over it, a length prefix one byte short and one byte long, a changed byte in the member, and an `.hmac` member of 31, 33 and 64 bytes.
- The same bytes as `manifest.json`, `delta.json` and `segment.json` give three different MACs, and the same fields under the snapshot and delta labels give two different tags.
- The re-parse pair of rule 16 (epoch 1 and log count 23 against epoch 12 and log count 3), and a renamed file of each kind, which fails its tag check.
- Name forms refused by item 11: a leading zero, upper-case hexadecimal, a number over the largest u64, an invalid date, the second 60, a date before 1970, an epoch or segment id of 0, and a delta name with its `d` removed.
- JSON forms refused by item 12, each under a valid MAC: a repeated, unknown, missing or out-of-order field, a JSON number, whitespace, an escape sequence, a leading zero, upper-case hexadecimal, a byte after the closing brace, format version 2, a null, a wrong length, a number over the largest u64, a repeated segment id, segments out of order, and 4,097 segments.
- Field values refused, each under a valid MAC: `first_seq` 0, and `first_seq` above `last_seq`, in a delta and in a segment; a delta whose `schema_version` differs from that of the snapshot its chain starts from; a delta whose `first_seq` is not one more than the log count of the file it extends; *Note (2026-12-30): replaced, see the amendment of 2026-12-30 on how a restore applies change deltas.* epoch 0 in each of the three files; segment id 0 in `segment.json` and in `segments`; and a name field that differs from the file name.
  - *Note (2026-12-30, Proposed).* Also refused, by the notes of the same date in item 12: `schema_version` 0 in the manifest and in a delta; in `segments`, a `last_seq` of 0, one equal to that of the object before it, one below it, and one above `log_count`; `writer_build` as `made-up`, `1.2.3.4`, `01` and `4294967296`; a manifest whose newest `last_seq` equals `log_count` with another `log_head`; one with log count 0 and another head than 32 zero bytes, one with log count 0 and one object in `segments`, and one with log count 1 and a head of 32 zero bytes; and a delta whose `vault_id`, `epoch` or `previous_head` does not fit the file that its `extends_tag` names, once each, one whose `extends_tag` names no file of the chain, and two whose `extends_tag` has the right fields but another key, once a retired K_name of the snapshot and once a K_name that the snapshot does not hold. When two deltas extend one file and one of them has been applied, the other no longer fits. When a delta that names no file of the chain is offered beside one that fits, the one that fits is applied, in either order. *Of these, the refusals for `extends_tag` and `previous_head`, and the two sentences before this one, are replaced by the vectors of the amendment of 2026-12-30 on how a restore applies change deltas; those for `vault_id` and `epoch` stand.* Of the conflict suffixes, ` 0` is not recognised before `.age` and before `.marker`, and ` 1` before `.marker` is stripped and the name verifies. A manifest whose newest `last_seq` equals `log_count` and whose newest `log_head` equals its own `log_head` passes.
  - *Note (2026-12-30, Proposed).* These pass too: a delta that extends another delta; the first delta on a snapshot whose log count is 0, with a `previous_head` of 32 zero bytes; and a `writer_build` of 32 characters. Refused, with no row applied: a delta whose own log entries start at another number or another previous hash than the JSON member says, one whose entries end at another number or another hash, and one whose entries skip a number.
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
- **Still open.** The choice of item 10, the list of conflict suffixes (item 11), and the order in which restore follows deltas that extend the same file (SA 5.4). *Note (2026-12-30): the order is decided by the amendment of 2026-12-30 on how a restore applies change deltas.* Whether restore decryption may run in the core stays with PRD OQ-53.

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

## Amendment (2026-12-25): the check of a snapshot image before encryption (Proposed)

Status of this amendment: Proposed. Date: 2026-12-25. It extends the pre-encryption self-check of a snapshot (amendment of 2026-12-07, REL-04). The check of a change delta (SA 5.4) does not change. Ticket [#286](https://github.com/quiet-node/kexat/issues/286).

**Context.** The core cannot decrypt the backups that it writes after setup, so this check is the last point at which it can find a bad image. The check of 2026-12-07 looks at the image and counts items, versions and places. For a page whose authentication code (MAC) fails, SQLCipher returns zeros. When this is the last overflow page of a value, neither the export nor `integrity_check` reports an error, so a snapshot with a damaged sealed value passes, and the owner finds the damage at a restore.

**Options considered.**

1. **The check of 2026-12-07 as it is (rejected).** It misses the case above.
2. **Compare every row and column of the image with the vault (rejected).** Beyond option 3, this finds a value that option 3 does not compare and that a fault of the export or of the memory has changed, and a row lost from a table that option 3 does not count, for example an older log entry. No such case is recorded. It needs a second pass over the vault, a second read connection and rules for the schema. In the documentation of `pg_dump` and in the backup code of Signal Desktop, no comparison with the source was found (Evidence).
3. **Ask SQLCipher whether every page that it read was sound, check the image by itself, and compare with the vault only the counts and the values that the backup uses (chosen).**

**Decision.**

1. **One read of the vault.** The core opens one new connection to `vault.db`, without the flag `SQLITE_OPEN_READONLY`, because with that flag a database attached as `':memory:'` would be read-only too. In one explicit transaction, in which it only reads the vault, the core does the following, in this order, and then commits, because a rollback would empty the in-memory database.
   - It reads the number of items, versions and places, every value that point 3 takes from the image, and `user_version` and `application_id` if the schema uses them. These reads come first, because with the first read of a transaction SQLite refuses a file that holds fewer pages than its header says, unless the WAL index holds the page count. The export switches that off, and a missing page can then read as zeros with no error.
   - It attaches the in-memory database with an empty key (`KEY ''`) and runs `sqlcipher_export`. Without that clause the in-memory database gets a copy of the vault's key.
   - It prepares and runs `PRAGMA main.cipher_status`, also after a read or an export that failed. A backup is written only if every read of the vault and the export ended without an error and the answer is 1. The answer is 0 after a page whose MAC failed. A page that is read, and is missing although SQLite still counts it, is such a page, for example one cut off after the first read or while the WAL index holds the page count, because no SQLCipher file uses auto-vacuum (ADR 0013 amendment of 2026-12-26 on page checks, point 3).
2. **The image.** The core sets `user_version` and `application_id` on the in-memory database if the schema uses them, because the export does not copy them. It then serialises that database, opens the result read-only and does not write to it again. `PRAGMA integrity_check` must pass, always in full, because `quick_check` does not compare an index with its table. Every count and value that point 1 reads must be the same in the image, byte for byte. K_auth, the current K_name and the backup recipient are secrets: the core copies them only into the secret buffer type and compares them in constant time. Where the ADR 0013 amendment of 2026-12-26 on page checks (point 2) speaks of a comparison of the image with the vault, it means these counts and values. After these checks the manifest hash is computed over the same buffer, which goes into the archive.
3. **The manifest, the backup name and the encryption** take every value of the vault from the image that passed its checks. With the log head of a later commit, a restore would refuse the backup (SA 5.5).
   - **Vault row and canary.** The Vault row gives the vault id, the epoch, the schema version, the wrapped K_val, the backup recipient, K_auth and the current K_name. The canary id is the id of the one item of type 9 (ADR 0051 amendment of 2026-12-24 on the canary item, Proposed).
   - **Log count and log head** are the sequence number and the entry hash of the newest log entry. When the open segment is empty, they are the last sequence number and the head hash of the newest closed segment. A vault with no log entry has 0 and 32 zero bytes (ADR 0014 amendment of 2026-12-22 on the byte layout, item 2, Proposed).
   - **Closed segments** come from the segment rows. The SHA-256 of a file counts only if its Backup record has the same value and the epoch of the image, or if the segment is flagged as a gap in the trust anchors. If a closed segment has no SHA-256 that counts, no snapshot is written and "backup failed" is shown. This is no failed check: the state of the core does not change, change deltas go on, and the core tries again at the latest when SA 5.4 makes the next snapshot due. Before a migration SA 5.7 rule 3 holds, and any other staged operation ends without its commit. This rule must not be built without #355: after a restore or a key change only a segment flagged as a gap has a SHA-256 that counts. When and how the core writes these files is open (PRD OQ-190 (i)). (The amendment of 2026-12-26 on the segment files, Proposed, answers it.)
4. **After a failed or unfinished check** no backup is written and "backup failed" is shown. An answer other than 1 keeps its outcome (ADR 0013 amendment of 2026-12-26 on page checks, point 1). What else the core does is open (PRD OQ-190); #340 answers it from the decision of the maintainers of 2026-12-26 ([decision](https://github.com/quiet-node/kexat/pull/335#issuecomment-8083948356), [clarification](https://github.com/quiet-node/kexat/pull/335#issuecomment-8083977772)). This amendment must not be built without #340.

**Limits.** The comparison in point 2 finds neither a change in a value that it does not compare nor a lost row of a table other than items, versions and places, unless a compared value comes from that row. Damage that the vault holds in a page with a valid MAC can be copied without an error. A damaged or missing page that neither the reads nor the export reads can stay unfound, because SQLCipher checks a page when it reads the page (ADR 0013 amendment of 2026-12-26 on page checks, Context). `PRAGMA cipher_integrity_check` stays a separate health check of the file (SA 8) and is no condition for a backup.

**Security and operational implications.** This change unseals no value, and there is no new cryptographic construction, key, label, dependency or claim. The added work is a few reads of the vault and the full `integrity_check` of the image. No time is claimed.

**Tests owed.** In each of the first three, no backup is written: (a) a damaged last overflow page of a value, once in the main file and once in the write-ahead log, with `PRAGMA main.cipher_status` returning 0; (b) a file cut by one page before the transaction, and one cut during it, each time by a page that the reads or the export still have to read from the file; (c) an export that fails, an image that lacks one item, version, place, closed segment or newest log entry, an image in which an index does not agree with its table, and an image in which one compared value differs, once for each value. (d) A commit during the export: the backup and its manifest hold the state before it. (e) A closed segment that is not flagged as a gap and has no SHA-256, no equal Backup record, or one of an earlier epoch: no snapshot, no change of state, and a change delta on an earlier snapshot of the same epoch and schema version is written. (f) An empty open segment together with a closed segment flagged as a gap: the snapshot is written, with the head hash of the newest closed segment.

**Evidence.**

- Runs with SQLCipher 4.21.0 on Linux, recorded in the ADR 0013 amendment of 2026-12-26 on page checks: with a damaged last overflow page in the main file, `cipher_status` was 0 after a plain read, and the export ended without an error and the new file passed `integrity_check`; with a file cut by one page and no earlier read in the transaction, `cipher_status` was 1 and the exported value was wrong. VERIFIED 2026-12-26.
- `sqlcipher_export` sets neither `user_version` nor `application_id`, and it sets the flag with which SQLite does not refuse a file that holds fewer pages than its header says. Without that flag SQLite refuses such a file with the first read of a transaction, unless the WAL index holds the page count. Without auto-vacuum, SQLCipher tests a page only by its MAC. `ATTACH` without a `KEY` clause gives the attached database the key of the main one, and an empty key gives it none. `src/sqlcipher.c`, `src/btree.c`, `src/pager.c`, `src/wal.c` and `src/attach.c` of 4.21.0, https://github.com/sqlcipher/sqlcipher/tree/v4.21.0/src . VERIFIED 2026-12-27 by reading, not by a run.
- With SQLite 3.46.1 on Linux, not with SQLCipher: a database attached as `':memory:'` to a connection opened with `SQLITE_OPEN_READONLY` refused a write, and one filled in a transaction kept its table after `COMMIT` and lost it after `ROLLBACK`. VERIFIED 2026-12-27 by a run.
- `cipher_status` after an export that read a damaged page, the order in point 1, a file cut during the transaction and a damaged page in the write-ahead log: UNVERIFIED (read in that source, not run). `rusqlite` and macOS: UNVERIFIED.
- A read transaction starts with the first read and sees one state: https://www.sqlite.org/lang_transaction.html . `quick_check` does not compare indexes with tables: https://www.sqlite.org/pragma.html#pragma_quick_check . VERIFIED 2026-12-25.
- `pg_dump` of PostgreSQL 18 names consistent exports and no check of the result: https://www.postgresql.org/docs/18/app-pgdump.html . Signal Desktop checks each written backup file: https://github.com/signalapp/Signal-Desktop/blob/main/ts/services/backups/index.preload.ts . Read 2026-12-26, not tested.

**Consequences.** The check reads the vault once. SA 5.4, 6.13 and 8 and PRD OQ-190 follow this text.

**Revisit conditions.** A backup holds a value that differs from the vault although its check passed, or the snapshot stops being a plain export of the whole database.

## Amendment (2026-12-26): when the core writes the backup files of closed log segments (Proposed)

Status: Proposed. Date: 2026-12-26. It answers PRD OQ-190 (i) and completes the item "Closed segments" in point 3 of the amendment of 2026-12-25 on the snapshot image (Proposed), which stays in force, with its test (e), for a run that ends without a snapshot. It replaces the line "Segment close" of the cadence list and the words "or segment file" in its line "Log-only appends", and gives SA 5.7 rule 1 three exceptions (point 9). It also changes the words "once for each epoch" of the amendment of 2026-12-22 and "backed up once each" of ADR 0014: a later run can write a file again in the same epoch. Ticket [#355](https://github.com/quiet-node/kexat/issues/355).

**Context.** No record says what writes a segment file, or when its SHA-256 is stored. After a restore or another change of the epoch only a gap has a SHA-256 that counts, so the vault would make no more snapshots. An **uncounted segment** is a closed segment with no gap flag and no SHA-256 that counts by that item. A **run** is one attempt to make a snapshot. A **segment file** here is the backup file of a closed segment, not its `log-<n>.db`.

**Options considered.**

1. **Write the file when the segment closes (rejected).** A full disk, a crash and a new epoch would need a second writer.
2. **Store the SHA-256 only in the snapshot that lists it (rejected).** The manifest would hold a value that the image does not have.
3. **List the files of the old epoch in the new snapshots (rejected).** A restore would need the retired recovery key (SA 6.14 step 6).
4. **Let the snapshot write what it lacks (chosen).** One writer covers all cases with no new state, lock or queue.

**Decision.**

1. **One writer.** Only a run writes segment files. When an image has passed its checks and has uncounted segments, the core frees it, writes their files, and at once starts again with a new image and checks. This holds for every snapshot, also before a migration (SA 5.7 rule 3), before a restore and in a new epoch. The core starts a backup file only after the last write of the one before.
2. **From which state.** The list of uncounted segments, the vault id, the epoch, the backup recipient, K_auth and K_name come from the checked image, never from a later read of the vault. The entries come from the closed file `log-<n>.db`.
3. **The file first, then its value.** The core builds the archive in memory and writes the file as it writes every backup file: a temporary name, `F_FULLFSYNC`, the rename, the flush of the directory, `F_FULLFSYNC` of the file again, so that a power cut during the commit below cannot keep the value and lose the name, and, in 0.1, the read back (ADR 0059, amendment of 2026-12-22 on the copier); nothing counts before that has matched. Before the first segment file of a run that stores its values in the generation in force, the core fsyncs the directory of that generation, and the first `F_FULLFSYNC` of the file makes this persistent: SQLite deletes the write-ahead log of `vault.db` without it, and a log with a commit that returned an error must not come back after the file that it names was replaced (ADR 0014, amendment of 2026-12-27, rules 4 and 5; on APFS UNVERIFIED). If this fsync fails, the run ends as at a file that cannot be made. A run in a generation that is being built needs no such fsync. All segment files share one temporary name, so stops leave at most one. Then one transaction stores the SHA-256 in the segment row and adds the Backup record.
4. **A stop between the rename and that transaction** leaves a file that neither a snapshot nor the list for the copier names. The next run replaces it, where point 5 allows. After a change of the epoch it goes with the files of its epoch, found by name tag (SA 5.4), except as item 5 of the ADR 0059 amendment of 2026-12-26 keeps it. A transaction in the generation in force whose commit or rollback returned an error can still have taken effect. The core then first takes the steps of rule 5 of the ADR 0014 amendment of 2026-12-27, and a later run takes its list from an image that is made after them, so it writes the file again only when the value is not there.
5. **At most two images.** A run ends without a snapshot at the first segment file that cannot be made or whose transaction returns an error, also when a read exceeds its time bound, and when the second image has an uncounted segment too. After that last case, outside a staged operation, the core starts the next run within 60 seconds and waits for no other trigger. The item "Closed segments" gives the outcome, and for a taken name in the last snapshot of a 0.1 restore item 3 of the ADR 0059 amendment of 2026-12-26 does. The SHA-256 values of the finished files of the generation in force count, also when the migration or restore that needed the snapshot stops. A segment file never moves the high-water mark of the change deltas. A run over a held vault, and the run of a last snapshot before a restore, renames no file over a segment file: where the backup directory already has a file of the name, the file cannot be made. The file that is there can be the one that a newer backup lists, and a vault that was rolled back, found to be so or not, cannot tell. A run stores values only in the generation that `CURRENT` names or in one that is being built. Over any other generation it writes no segment file, so such a generation with an uncounted segment gets no snapshot. At a start, no run begins before the check of the core's own mark and backup directory (ADR 0017) has ended: the run before a migration included. Where the check holds the vault, ADR 0017 (amendment of 2026-12-22, "While held") allows a new backup only as part of a restore, so no run is made for a migration: the vault stays `held` and is not migrated, and SA 5.7 rule 3 does not turn this into `degraded`.
6. **A run can be ended at any moment.** A Seal, a lock, the change to `held` (ADR 0017) or to `degraded` (on either change a restore that is already running goes on with its run), the start of a write hold (SA 5.3.1 step 7; for a restore and a new recovery key in 0.1, ADR 0059) and the end without a commit of the operation that a run belongs to end it at once. None of them waits for a segment file, nor does the end of grants, a guard raise or the close of a segment. The ended run finishes no file and stores nothing later, in no generation. A snapshot that SA 5.4 had made due is made as soon as the vault is `unlocked` and no write hold is in force.
7. **A new epoch.** An operation that changes the epoch makes the first backup of the new generation before its commit: the segment files and their values, the snapshot and its Backup record. In a re-issue and a rotation the checkpoint and the last file check of the new `vault.db` follow, then no more writes (ADR 0013, amendment of 2026-12-26 on page checks, point 2). If the operation ends without its commit while the core runs, the core first ends the run. In 0.1, rule 3 of the ADR 0059 amendment of 2026-12-27 on a restore whose commit cannot be made durable then says whether and when this backup goes, after a stop too; segment files of a run that never finished go by item 4 of the ADR 0059 amendment of 2026-12-26. In a later release the core deletes it, its segment files as far as the needed files rule of the ADR 0059 amendment of 2026-12-26, item 5, lets each go, and for a stop see Limits. A Seal or a logout that ends the process there (ADR 0061, Proposed) counts as a stop: the next start removes the unfinished generation, and for its backup files Limits holds. A migration keeps the epoch, so the values count in its new generation too. In the step for a new recovery key in 0.1 (ADR 0059, amendment of 2026-12-27), the segment files, their values and their records belong to its point 6, so the only record of the first backup that its point 8 still stores is that of the snapshot.
8. **Damage is not a missing file.** Before it encrypts an archive, the core computes the chain over the entries in it again. The first has to join the element before this segment in the trust anchors of the checked image, or be the first entry of the log, and the last sequence number and the head hash have to be those of this segment's element. A closed segment whose `log-<n>.db` is missing, is too short, fails a page check or does not pass this chain check gets no file, and that ADR 0013 amendment holds for it, a failed chain check counting as a failed page check.
9. **An older schema.** SA 5.7 rule 1 (a build never writes an older format) gets three exceptions. The first holds before a migration, and before a restore, there also over a held vault: the snapshot of a generation with an older schema, the segment files and SHA-256 values it needs, and the Backup records of all these files. The second is the slot D rotation at an unlock (SA 5.3.2), which does not change. Neither of these two allows anything else, and no log entry goes with the files that they write, which SEC section 10 names beside its list of logged events. A third exception is the log: until a vault with an older schema is migrated, its entries, refusals and findings included, are appended in the format of that schema, so that the previous build can still read the vault. From the export of a migration to its commit, entries wait in the memory buffer of SA 5.5, with the limits of that buffer: they are lost if the core stops first. The migration of SA 6.3 step 7 runs after the name check of step 8, or, in a later release, when a hold ends without a restore, and the core floor rises only when a migration has committed or the schema needed none. A restore that builds a generation in the format of an older backup stays as SA 5.7 rule 9 has it. All keep the formats of that schema, so the previous build can still use them after a failed migration (ADR 0035).
10. **What a restore reads for a segment.** A segment that the verified snapshot marks as a gap stays one. For every other segment that the manifest lists, the restore looks for a file with the listed `file_sha256` in each place that it can read without another step of the owner: the place of the chosen backup, the other copy, the backup directory of the core and `backups/staged/`, names with a known conflict suffix included. It takes such a file from any of them, since the manifest vouches for its bytes. A file passes when it has the listed SHA-256, opens with the recovery key of the chosen backup and passes `segment.hmac`, the digest of `segment.sqlite`, the segment id and epoch that the manifest lists, and the chain from the element before it to the listed last sequence number and head hash. The bytes that are hashed are the bytes that are decrypted. The restore looks in the backup directory of the core first and stops at the first file that passes. For each segment it reads, in each place, the file of the exact name first and then at most eight names with a known conflict suffix, none over the size limit of its restore job, and it leaves a place after three reads there have exceeded their time bound. It flags a gap only where no file that it read passes. Where a bound made it skip a file, `kexat` names the place, so that the owner can tidy it and restore the same backup again. The numbers are final with `F5/SP-3` and `SA/S-23`. None of this fails the restore.
11. **A delta across a close.** A change delta takes every entry of its range, those in a closed `log-<n>.db` too, so that it starts one entry after the file that it extends.

**Limits.** A vault that was rolled back and is not yet found to be so can replace, in an ordinary run, a segment file that a newer backup lists. A stop between the rename and the transaction can cost a sound vault its last snapshot before a restore. A stop before the commit of a re-issue or a rotation of a later release can leave files of the new epoch in the backup directory and in copies that no vault recognises, a complete snapshot among them, which the recovery key of the unfinished operation opens; Kexat never deletes them, and the owner can delete them by hand. In 0.1 the step for a new recovery key can leave a complete first backup too, and rule 3 of the ADR 0059 amendment of 2026-12-27 on a restore whose commit cannot be made durable holds for it. A segment file that would leave less than 500 MiB free is not written: the floor that the ADR 0059 amendment of 2026-12-22 on the copier sets for a full snapshot holds for segment files too. The core holds one image or one segment at a time, about 270 MiB for a full segment (SA 9.2). A segment whose close failed can be larger than 64 MiB, and memory and read time grow with it. The time bound on reads (ADR 0055) and the size limit of the restore job (SA 4.3) must suffice for the largest segment that the core has closed, not only for a full one. A change delta that is due waits for one file, not for the run; that delay is a stated limit, and only the reads of that file have a time bound. The work runs on neither the actor nor the writer thread, and no read transaction on `vault.db` is open during a file.

**Security implications.** No guard is loosened, and there is no new format, key, label, dependency or claim. A run holds K_auth and K_name longer, in the secret buffer type, and the log entries of one segment in clear.

**Tests owed before the code**, with the harness of TESTING_STRATEGY 7.1 and 7.4:

- (a) A closed segment without a file, in an ordinary run, before a migration and before a restore: file and snapshot are made in one run, with the epoch and keys of the checked image, and in the hold with only the writes that ADR 0059 names. With an older schema the upgrade succeeds, and the previous build opens the old generation after a failed migration. Before a migration, and before a restore over a held vault with an older schema, the run adds to the old generation only the segment SHA-256 values and the Backup records, and no log entry for them. A held vault with an older schema takes a log entry in its own format, and its core floor does not rise.
- (b) A stop after each step of point 3, a read back that differs and a transaction that returns an error: no value without its complete file, nothing lists a file without a record, and the next run replaces that file, after such an error only when the value is not there after the reopen. A run that stores its values in the generation in force asks for the fsync of its directory before the first segment file, and ends when it fails.
- (c) The disk fills at the second of three segment files, in an ordinary run and before a migration: the outcome of point 5 or of SA 5.7 rule 3, the SHA-256 of the first file counts, and a change delta starts where it would without it; a segment file that would leave less than 500 MiB free is not written, with the same outcomes.
- (d) A segment closes while a file is written, and between the two images: the close neither waits nor writes a file, and the next run makes a snapshot. When a second segment closes between the two images, that run ends with no snapshot and no third image, "backup failed" is shown, and the next run, started within 60 seconds, makes the snapshot.
- (e) Each event of point 6 during a segment file: none waits, an ended run finishes and stores nothing later, and a snapshot still due is made without a new trigger. At a change to `held` or to `degraded` during the run of a restore, that run goes on.
- (f) A restore and another change of the epoch over several closed segments and one gap: every segment but the gap has a new file that opens with the new recovery key, and all values are stored before the commit and any last file check. In 0.1, after a crash before the snapshot of the first backup is finished, these files are never offered and go as item 4 of the ADR 0059 amendment of 2026-12-26 says; after a later crash before the commit they go or stay together with that snapshot, as rule 3 of the ADR 0059 amendment of 2026-12-27 on a restore whose commit cannot be made durable says; after a crash after the commit none is lost, a power cut between these moves included.
- (g) A restore that is cancelled or meets a full disk, in the last snapshot and in the first backup, or a damaged `log-<n>.db` in the former: `staged/` holds of this restore only what rule 3 of the ADR 0059 amendment of 2026-12-27 on a restore whose commit cannot be made durable keeps, and the vault in force and its backups are as before, apart from the finished files of the last snapshot's run and their records; the damage also gives `degraded`. In a later release, a re-issue or a rotation that fails, or is cancelled while the process goes on, leaves no segment file and no snapshot of the new epoch. In 0.1 a new recovery key that ends without its commit keeps and deletes the segment files of its first backup with its snapshot, as the list in that rule says for the first backup of that step, except where item 5 of the ADR 0059 amendment of 2026-12-26 keeps them. After a stop before the commit of a re-issue or a rotation of a later release, no snapshot of the vault in force lists the files that stay and no later run deletes them; a complete snapshot of the new epoch can be among them.
- (h) A run over many segments: requests, change deltas and checkpoints go on.
- (i) A restore of a newer backup over a vault that was rolled back to between the close of a segment and the storing of its value, cancelled and started again: the file in the backup directory stays byte for byte, the restore goes on after the second confirmation, and while the vault is held no segment file in a copy is replaced. A start whose schema is older than the build, on such a vault: the check comes first, no run is made for the migration, and no segment file is written. The vault stays `held`, is not `degraded` and is not migrated.
- (j) A run over a generation that `CURRENT` does not name and that is not being built, with an uncounted segment: it writes no segment file, stores no value and makes no snapshot.
- (k) A `log-<n>.db` with valid pages that lacks its last entries, and one with a changed entry: no file is written, no value counts, and an earlier file of that segment stays. In both, the core does what the page check amendment of ADR 0013 says for a damaged segment.
- (l) A restore takes the listed file from another readable place when the chosen place holds an altered one or none; a listed file that does not open with the typed key, and a segment that the snapshot marks as a gap, are gaps; none of these fails the restore. A listed file that fails a check of point 10 after it opens is a gap. Many planted names of one segment stay within the bounds of that point, and the listed file under its exact name is still found. Where a bound made the restore skip a file, `kexat` names the place.
- (m) A segment closes between the mark and a change delta: the delta holds the entries on both sides, and a restore of the snapshot with its deltas has all of them.
- (n) A listed segment file that is missing or altered when a last snapshot is made: the snapshot does not count, and the replaced generation is still there after the restore. No step deletes a segment file that the needed files rule of the ADR 0059 amendment of 2026-12-26, item 5, keeps: after a yes for a first backup whose files a last snapshot lists, one that waits and one that has moved up, also after a further start and under a name key that no vault stores; where the snapshot of a first backup is damaged; and for a finished generation that waits, past 30 days. `kexat status` and the question name the segments whose file a kept last snapshot lacks. A first backup and a last snapshot that wait under a name key which no vault stores keep their files, also after a yes for one of them. A refusal that arrives between the export and the commit of a migration is in the log of the new generation after the commit.

**Evidence.** Context: VERIFIED by reading SA 5.1, 5.3.1, 5.4, 5.7, 6.13, 6.14 and ADR 0059, 2026-12-26. UNVERIFIED: time and memory over many segments (`F5/SP-3`, for 0.1 `SA/S-23`), the order of flush and rename across a real power cut (RISK_REGISTER R-63), and what a later flush makes persistent after an earlier one failed (ADR 0014, amendment of 2026-12-27).

**Consequences.** A segment that closes between the two images ends the run, so a sound vault shows "backup failed" until the next run. With a long log a change of the epoch takes longer and needs space for the files of both epochs. While a segment file can never be made, there is no new snapshot. The page check of the read and the chain check of point 8 protect the content of a segment file. A restore shows a gap when a file that a snapshot lists was lost, or replaced after the vault was put back to an older state or a power loss took back the transaction (#338).

**Revisit conditions.** The measured time does not fit the 15-minute deadline. A later release brings the courier queue, whose cap (SA 5.4) these files can exceed, or `clear_log_archive`, after which a run must not write removed segments again.

## Amendment (2026-12-27): a new recovery key in 0.1

PRD PD-162 (the owner's decision in chat on 2026-12-27) gives 0.1 a root step with which the owner makes a new recovery key while the Mac still works. The amendment of 2026-12-21 above says that 0.1 has no re-issue and that a lost paper recovery key makes the backups unopenable. The first no longer holds, and the second holds for the backups made under the lost key. The form of the step, the first backup under the new key and the root step with which the owner deletes earlier backups are in the ADR 0059 amendment of the same date (Proposed, pending PRD OQ-195). The age construction, the manifest, the names and the first backup check of this ADR do not change.

## Amendment (2026-12-30): the wrap of K_val in the manifest (PD-180)

The wrap of K_val is 73 bytes (ADR 0013, amendment of 2026-12-30). In `manifest.json`, `kval_wrap` therefore has 146 hexadecimal digits, and `format_version` is `2`; the reader refuses every other value, `1` included. The greatest size of a manifest grows by 24 bytes and stays under its cap. In the refusal vectors of that amendment for the JSON forms, the manifest refuses format versions 1 and 3, while the delta and the segment member still refuse 2. Nothing else changes, and the layout stays Proposed with the amendment of 2026-12-22.

## Amendment (2026-12-30): segment ids without a hole, a head of zero bytes, and where the wrap is checked (Proposed)

It completes the amendment of 2026-12-22 on the byte layouts of the manifest, the delta and the segment member, and like it stays Proposed until the design pass of F5/SP-11 has judged them.

- **Segment ids.** A segment takes the id one above the highest id in the trust anchors, or 1 when they list none (ADR 0014, amendment of 2026-12-27, rule 4), and 0.1 takes no segment out of them, a flagged gap included. So the ids of `segments` are 1, 2, 3 and so on without a hole. The writer writes no other list, and the reader refuses an object whose `segment_id` is not its place in the array, counted from 1. This includes a repeated id and one out of order. A hole would mean that a segment is missing and that nobody was told.
- **The greatest manifest.** With 4,096 segments the ids have 15,277 digits together. The greatest size of a manifest is therefore 880,275 bytes with the wrap of 73 bytes, and no longer 946,918.
- **A head of zero bytes.** 32 zero bytes stand for "no entry" and are never the hash of one. A closed segment holds at least one entry. `log_head` of an object of `segments`, of `segment.json` and of `delta.json` is refused when it is 32 zero bytes.
- **Where the wrap is checked.** The reader of the manifest checks the form of `kval_wrap` and nothing in it: 146 lower-case hexadecimal digits. The version byte is checked in one place, when the wrap is opened and before K_bk is used (ADR 0016, Decision 3, "Opening"). A manifest whose wrap begins with `01` is therefore read, and the opening of its wrap fails.
- **Vectors.** Refused: `segments` with the ids 1 and 3, with the single id 2, and with a `log_head` of 32 zero bytes in the array, in a segment member and in a delta. Passes the reader of the manifest and fails at the opening: a `kval_wrap` that begins with `01`.

**Security implications.** Each point refuses more than before or names the place of a check that exists. No guard is loosened and no security claim is added.

## Amendment (2026-12-30): how a restore applies change deltas

Accepted 2026-12-30 by the CTO session as a technical question (PRD PD-112, PD-144), with its approval comment that names the head commit of the pull request that adds this section, except for what a restore asks and shows the owner beyond ADR 0059 item 21: point 6, the older snapshot in point 4, the new confirmation in point 5 and the parts of point 7 that go further than that item, with the sentences that follow from them in SEC 11.3, PRD AC-89, T-062, R-108 and SA 5.4. On 2026-12-31 the maintainers accepted these points: the owner sees the date of each history and picks one; the restore names its losses; for a damaged file it gives the file and the date, not the records; and the limits that SEC 11.3 states for a restore, together with the rule that a history which no snapshot leads to is not offered. On the same day they accepted that an older snapshot picked by the owner is restored as it is (point 4), and that the owner has to confirm a second time when the end reached is a different one (point 5). One rule is not covered by these answers, also where SEC 11.3 states it: with a missing segment, the restore says before the confirmation what it cannot rule out (point 7). It takes effect only with the decision of the maintainers, recorded on the pull request of this amendment before the merge. This amendment answers PRD OQ-141. It takes one field out of `delta.json`, says which rows a delta carries, and changes no key and no rule on which files are deleted.

**Context.** A change delta starts after the file that the high-water mark names when the core begins to write it. A snapshot and a delta can be in the making at the same time. Example: the mark names delta D120, whose last log entry is 120. A snapshot takes its image at 121. Delta D125 holds the entries 121 to 125 and finishes first; then the snapshot finishes. It covers D120, so SA 5.4 deletes D120. The note of this date in item 12 lets D125 be applied only directly after D120, so a restore would end at 121, and the saved values after it would be lost until the next snapshot. A stop between the end of a snapshot and the move of the mark has the same result. Nothing is missing in the files: the snapshot holds everything up to 121, and D125 holds the changes after 120.

**Decision.** *R* is the log count that the restore has reached, and *H* is the head hash there. Both begin with the values of the snapshot. "File" means a snapshot or a change delta of the epoch, not a segment.

1. **What a delta carries.** It holds every item, version and place row that was changed in its log range, whoever changed it, as the row is at `last_seq`. SA 5.4 spoke of the rows that an agent changed.
2. **The checks come first.** Before it applies any delta, the restore makes every check that the records set, in their order, on each delta of the epoch: `delta.hmac`; the form of `delta.json` and the name (items 11 and 12); the digest, the schema, the page checks and `integrity_check` of `delta.sqlite` (ADR 0013); the log entries against `delta.json` (item 12); the rows of the canary (ADR 0051). Its `vault_id`, `epoch` and `schema_version` must equal those of the snapshot. With two histories, the restore works through this point for each history on its own, and "the snapshot" is then the one that point 6 gives that history. Copies of one file under conflict suffixes (item 11) are tried one after the other until one passes.
   - A delta that fails a check is left out, and the others are still used.
   - A row of the canary in a delta that passed every other check is a sign of a fault or of a changed vault, and ADR 0051 ends the restore there. So when that delta continues the snapshot (point 3), the restore also leaves out every delta whose log, followed back over the links of point 3, holds the first entry of the faulty one above the log count of the snapshot. The entry is compared by its number and its hash, so a delta of another history (point 6) stays unless the two share that entry. When the faulty delta does not continue the snapshot, it alone is left out.
3. **Which delta continues the snapshot.** A delta links to a state (R, H) when `first_seq` is at most R + 1, `last_seq` is above R, and the log agrees: with `first_seq` equal to R + 1, its `previous_head` is H; with a lower `first_seq`, its log entry with the number R has the hash H. Each entry holds the hash of the one before it, so the same hash at R means that all entries that both sides hold are equal. A delta continues the snapshot when it links to the state of the snapshot, or to the end (`last_seq`, `log_head`) of another delta that continues it.
4. **The goal and the way.** With one history, a restore begins with the newest snapshot that verifies, and its goal is, among the deltas that continue the snapshot, the one that ends last. With two, point 6 gives both the snapshot and the goal. When the owner picks an older snapshot of the history (ADR 0059, amendment on a restore over a vault in force; ADR 0017), that snapshot is itself the goal and no delta is applied, so that the owner gets the state whose date was shown. One snapshot can be an older one of one history and the newest one of the other. To pick it is then something else than to choose the other history: the pick gives the state of the snapshot, the choice gives the end that the deltas after it reach. Records that were added after that snapshot are not in the restored vault, and records that were changed or deleted after it are there as they were then. When there are two histories, both are shown all the same, and this pick takes the place of the answer in point 6. A delta lies on the way to the goal when the log up to the goal has an entry with the number `last_seq` and the hash `log_head` of that delta. Of the deltas on the way that link to the state reached, the restore applies the one with the highest `last_seq`, until it is at the goal.
5. **What is applied.** In one transaction the log entries after R are added and all rows of the delta are stored. The rows are those of a later state, so they replace what is there. R and H become the `last_seq` and the `log_head` of the delta. When a row cannot be stored because of what it holds, nothing of the delta stays, it counts as one that failed a check, and the restore begins again from the snapshot without it. An error of the disk ends the restore, as before. When the end reached is not the one that the owner confirmed, the restore commits nothing until the owner has seen the new end and the new list of point 7 and has confirmed again.
6. **Two histories.** After a rollback that was not noticed at once, one vault can have written two different logs in the same epoch (ADR 0017, "Stated limits"). Two files hold different histories when their logs have different entries for one number; each entry holds the hash of the one before, so they stay different from there on. This is true of two snapshots, of a snapshot and a delta, and of two deltas. For two deltas that continue one snapshot it means that neither lies on the way to the other. A file that a check has left out still counts here when its MAC verified: with all its log entries when only the check on the canary failed, and otherwise with the entries whose number and hash its JSON member states. When no other file has an entry with one of these numbers, such a file shows no second history, and point 7 names it. The end of a history is the last state on its log that the files which are left reach, and this can be a state that both histories share.
   - Before anything is applied, the restore shows the end of each history that it found, with the date and the log count, and the owner chooses one. For ends that deltas of one snapshot reach, it also shows the changed records of each. The log cannot tell which history is the right one, so neither the higher log count nor the later date decides.
   - The restore then begins with the newest snapshot whose log belongs to the chosen history, and the chosen end is its goal. The warning for a backup below the high-water mark (SA 5.6) applies to that end as to any other.
   - Without an answer nothing is restored. The answer stays in force when the restore begins again under point 5. When the chosen end cannot be reached any more, the restore says so and asks again, also when only one history is left.
   - A history that no snapshot leads to cannot be restored. It is not offered, and point 7 names its files. A snapshot leads to a history only when entries that the restore can read show that it lies on that log; where a damaged file leaves this open, the answer is no. If this leaves one history from the start, or if all histories end at the same state, there is no question.
   - How the restore compares the snapshots, and what the deletion rule of SA 5.4 may do with the files of a second history, is PRD OQ-213. It is settled before any code of the restore is written.
7. **What is named as lost.** Before the owner confirms, the restore names every file of the epoch that the restored log does not hold, as long as its name tag verifies. The log holds a file when its entry with the number of the file's log count has the `log_head` of the file or, where the MAC of the file has not verified, a hash that begins with the `head8` of its name. A file with the log count 0 counts as held, since the log has no entry with that number; the backup that a setup makes is one.
   - Where a segment is a gap (item 10 of the amendment of 2026-12-26 on the segment files: its file is missing or fails a check, or the snapshot marks it so already), here called a missing segment, the restored log has no entry for some numbers below its end. A file with such a log count cannot be compared. The restore lists it with its date as not compared, and does not say that it is lost. Before the owner confirms, it also says that the segment is missing, for which log numbers, and that neither a loss nor a second history can be ruled out in that range. What the owner sees of the gap after the restore stays open (PRD OQ-135).
   - The restore names the records of a delta when all checks passed, or all but the one on the canary, and the restored log does not hold the delta.
   - Of any other file it shows the log count and the date and, for a delta whose MAC verified, the log range, and says that its records cannot be named. It reads nothing from the database of such a file: ADR 0013 refuses a database that failed a check before any other read.
   - It also names each change of a setting that the log shows after the snapshot, for example of the write limits or the backup place. No delta carries the row of the vault, so the restored vault has the settings of the snapshot with which the restore began. A change whose log entry is not in the restored log is not named: the delta with that entry is lost, or the owner picked an older snapshot.
   - A file that is missing, or whose name tag does not verify, cannot be named, but a gap before a later delta is noticed. For a delta whose MAC verified and whose `first_seq` is above 1, the restore looks for the entry before it, the one with the number before `first_seq` and the hash `previous_head`. It looks in the restored log, in the deltas that passed their checks, and at the last entry that the verified JSON member of any other file states. Of a delta whose database was not opened, only the verified JSON member is used. There is no gap either when the delta itself holds the last entry of a snapshot whose MAC verified, because it then begins inside that snapshot. In every other case there is a gap. An entry of another history has another hash, so it does not hide one. The restore then says that it did not find the entries before that delta, and that it cannot tell which files held them or when they were made. For a number in the range of a missing segment, the notice on the segment takes the place of this one. A later file whose MAC does not verify shows no gap, and when the newest files are missing, nothing in the folder shows it; on the same Mac the high-water mark can (SA 5.6).
   - Files of a later epoch cannot be verified with the keys of the restored one. A restore with an older recovery key therefore names none of them, although they are newer.
   - Where ADR 0051 ("Change deltas") and ADR 0059 item 21 say that a restore names the records whose latest changes are lost, this point says which records and files those are.
8. **`extends_tag` goes.** Field 9 of `delta.json` (item 12) is taken out, and the two fields after it become 9 and 10. The link of point 3 says more, and nothing would read the field. No file with it exists, so `format_version` stays `1`, and a delta that has the field is refused like one with any other unknown field. The greatest length of `delta.json` falls from 525 to 476 bytes. With the field go the rule of item 12 that `first_seq` is one more than the log count of the extended file, and in the note of this date there the extended file and the key of its tag.
9. **What stays.** A snapshot covers a delta of its epoch when its log count is at least the `last_seq` of the delta, and a delta that no finished snapshot covers is kept (SA 5.4). Within one history, the newest snapshot is the one with the highest log count (SA 5.4, SA 6.14).

**How far a restore reaches.** Five conditions: the restore begins with the newest snapshot, one log is written, the files pass their checks, files go only by SA 5.4, and after a migration no delta is written before a snapshot is finished (item 12), so that all deltas after it have one schema version. Then a restore reaches the highest log count of all finished files of the epoch. Take the newest finished snapshot, with the log count N, and the finished file with the highest log count E. If E is N, the snapshot is enough. Otherwise that file is a delta that no snapshot covers, so it is kept. It starts one entry after a file that was finished before it. If that file ends at N or below, the delta links to the state of the snapshot. If it ends above N, it is itself a delta that no snapshot covers, and the same holds for it. The log counts fall with each step, so the steps end at the snapshot. Which files were in the making at the same time, and where the core stopped, plays no part.

**Options considered.**

- *Keep every file that a newer one was built on, and restore the row of files that reaches furthest.* Rejected: that row can begin at an older snapshot and pass over a newer one, and with it over a change of the settings that no delta carries.
- *Make one backup file after the other, from the reading of the vault to the move of the mark.* Rejected: a delta that waits for a large snapshot can miss the 60 seconds of PRD AC-82.
- *Walk back from the newest delta over `extends_tag`* (the recommendation of PRD OQ-141). Not enough: it needs a file that may be deleted, as in the example.

**Evidence.** Two small models check the rule, not the code. The first searches for an order of events after which a restore reaches a lower log count than some finished file had. Its steps are: a commit; the start of a snapshot, at most one at a time; the start of a delta from the mark; the end of a file; the move of the mark; a stop; and the deletion of any one file that SA 5.4 lets go, with only the newest snapshot kept for its own sake. With the rule before this amendment it finds such an order after 7 steps. With this rule it finds none: it covered every order for up to 3 log entries with two deltas in the making, and for 5 entries up to 14 steps with three. The second tried 300,000 random sets of up to six deltas from up to three histories. Point 4 reached each end that point 3 gives, and there was more than one end exactly when two deltas that continue the snapshot held different entries for one number. Neither model covers two histories with a snapshot each.

**Vectors and tests.** Item 12 names vectors for `first_seq` and `extends_tag`. In their place: accepted are a delta that starts at R + 1, one that starts below R + 1 whose entry R has the hash H, and the longer of two deltas that start at the same entry after the shorter one was applied. Refused are a delta that starts at R + 2, one that ends at R, one that starts at R + 1 with another `previous_head`, one that starts below R + 1 whose entry R has another hash, and one with the field `extends_tag`. Tests:

- *Order:* the example above; two deltas that start at the same entry, offered in either order; the longest delta damaged, where the shorter one and those after it are applied; a delta missing in the middle, where the restore ends before it.
- *Rows:* a record that the owner changed and one that an agent changed in the range of one delta, both there after the restore; a delta on the way whose rows cannot all be stored, where nothing of it stays, the restore reaches as far as without that file and commits only after a new confirmation; an error of the disk, which ends the restore.
- *Canary:* a delta with a row of the canary that continues the snapshot, where every delta after it and one that ends inside its range and above the snapshot are left out, once with its first entry above the log count of the snapshot and once with it below; the records of it and of the deltas left out with it, which are named; the same with a second history that splits off before its first entry, where the deltas of that history are still offered and applied, and stay out only when they hold that entry too, so a split at that entry keeps them and a split after it does not; one that does not continue the snapshot, and one that the snapshot covers, where the others are applied.
- *Two histories:* a split after the snapshot, where the owner is asked, each answer restores exactly the rows and the log of the chosen end, and without an answer nothing is restored; the same when, of the two deltas that differ, only one links to the snapshot itself (a snapshot at 3, one delta 4 to 6, one 7 to 12 after it, and one 4 to 10 that differs from entry 7 on); a chosen history with a delta that cannot be stored, where the other one is not taken without a new question; two histories with a snapshot each, where the owner is asked, once with the higher log count on either side, and each answer restores the chosen one; a history that only a snapshot from before the split leads to, while the other one has a newer snapshot, where the restore of the first begins with the older snapshot, and where the pick of that snapshot itself applies no delta; the example with 3, 4 to 6, 7 to 12 and 4 to 10, with a row of the canary in the delta 7 to 12, where the owner is still asked and the first history ends at 6; a wrong digest in the delta 7 to 12 in place of that row, where the owner is asked when the other history reaches entry 12 and is not asked when it ends at 10, and the file is named in both cases; a snapshot at 3, a snapshot at 10 with a wrong digest and a delta 4 to 12 with another entry 10, where nothing shows that the snapshot at 3 lies on the other log, so that there is no question and the damaged snapshot is named; the example with a row of the canary in the delta 7 to 12 and a delta 4 to 10 that differs from entry 9 on, where both end at 6 and there is no question, once more with a snapshot of the first history at 10, where the first ends at 10, the second at 6, and the owner is asked; two histories with different schema versions, where each delta is compared with the snapshot of its own history; an end below the high-water mark, where the warning is shown; a history that no snapshot leads to, which is not offered and whose files are named. Without a second history: an older snapshot picked by the owner, where no delta is applied; the same with a second history, where both are shown and the pick is restored.
- *Named as lost:* the records of an unused delta whose log count is above, and of one whose log count is below, the end reached; a delta with a wrong digest and one with a wrong schema, where only the file is named and its database is not opened for that; a newer snapshot that does not verify; a damaged delta and a whole snapshot of another history with a log count below the end reached; a changed write limit after the snapshot, named when the delta with its log entry is applied and not named when that delta is missing; a delta missing before a later one, where the gap is shown, also when a delta of another history covers the same numbers, with either history chosen; a delta that begins inside a snapshot of the other history, and one that begins inside a snapshot with a wrong digest, where no gap is shown; the same with a later delta whose MAC does not verify, where no gap is shown; the last delta missing, where nothing is said without a mark; a missing segment file and one with a changed byte, where in both cases the missing range is named, a file with a log count in that range is listed as not compared, and no gap is shown for it; a restore with the recovery key of an older epoch, where no file of the later epoch is named. Nothing is named when the backup that the setup made is still in the folder, nor when one of two copies of a file is damaged.
- The search of the first model, repeated as a property test of the code.

**Security implications.** Every file is still accepted only on its MAC under the K_auth of its epoch. Nothing is read from a database that failed its digest, schema, page or integrity check. From a delta that failed only the check on the canary, the names of its records are read and nothing is applied. With one history, no row of the canary and no older snapshot picked, a restore reaches at least as far as before. An older snapshot that the owner picks gives up every later change; the files with those changes are named. No guard is loosened. The sentence of SEC 11.3 on what a restore names gets narrower, and no security claim is added. A planted file cannot pass for a second history without the K_auth of the epoch. An older history brings back older guard levels and values when the owner chooses it, as an older backup does (T-062); the dates and the warning of the high-water mark are there for that. A limit stays: a file of the other history that SA 5.4 has already deleted, because a snapshot covers it by its number, is neither offered nor named (PRD OQ-213). A program that deletes a segment file from a copy can turn a file that would be named as lost into one that is listed as not compared. It also stops the notice of a gap in that range, and it can keep a second history from being recognised there. It cannot do so unseen: the restore names the missing segment and says what it cannot rule out. ADR 0017 says how a rollback is found before that.

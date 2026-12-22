# ADR 0015: Backup: age v1 hybrid recipient via pinned reference binary, app as courier, names bound to manifests

## Status

Accepted 2026-12-07 (decision panel F5, SA-D7). Pending spike F5/SP-4 and internal cryptography review (ADR 0042); F5/SP-5 retired (PD-53); F5/SP-6 applies to the age binary only and no longer gates the design (amendment of 2026-12-09). Amended 2026-12-07 (REL-04, REL-06, REL-11, REL-15, REL-16, SEC-06; DP-10, DP-1; PD-31, PD-37; see Amendments). Amended 2026-12-08 (PD-46, see Amendment): external review gate superseded by ADR 0042. Amended 2026-12-08 (PD-47, see Amendment): age binary check has no Team ID. Amended 2026-12-09 (PD-50, PD-51, PD-53, see Amendment): the `age` crate in the core replaces the age child; backup cuts. Amended 2026-12-11 (see Amendment): one statement of the cadence; where restore decryption runs raised as PRD OQ-53. Amended 2026-12-11 (see Amendment; its content is Proposed): F5/SP-6 re-scoped for the `age` crate stays a Gate. Amended 2026-12-22 (see Amendment; its content is Proposed): byte layouts of the backup MACs and file-name tags for release 0.1.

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

It waits for maintainers to accept it and for the internal cryptography review of ADR 0042. Until then the text above stands. It fixes the bytes that enter HMAC-SHA256, which this ADR already names, and adds no primitive, mode, key derivation or MAC construction (AGENTS.md section 3 rule 1).

### Context

This ADR and SA 5.4 name the MACs and the name tags of a backup but not the bytes they cover. The ADR 0016 amendment of 2026-12-13, rule 15, assigns these gaps to this ADR: the input of the manifest MAC, the delta MAC, the segment MAC (its key and its label are stated nowhere), and the snapshot, delta and segment name tags. It also says that the delta tag cannot keep sharing `backup-name/v1` with the snapshot tag. "Rule n" below means a rule of that amendment, read as in force.

### Scope

- **Release 0.1.** ADR 0059 items 12, 16 and 21 keep the backup format, so 0.1 writes all three kinds of file: snapshot, change delta and segment. The layouts below cover all three. None of them holds a field that exists only in 0.2, so nothing is dropped for 0.1. Release 0.2 takes these layouts over or records its own version of them by its own amendment.
- **Owned elsewhere.** The tag and the body of the supersession marker (label `backup-superseded/v1`) belong to ADR 0017. The wrap of K_val, whose bytes the manifest carries, belongs to the ADR 0016 amendment of 2026-12-22 (Proposed). The manifest MAC covers those bytes because they are part of `manifest.json`.
- **Foreign formats.** The age file and the ustar container are formats of others (rules 1 and 8). They are taken as the age specification and POSIX define them, and no layout is set for them here.
- **Not set here.** The spelling, the JSON type and the order of the fields in the three JSON members, and the values of the ustar header fields. No MAC below depends on them, because each MAC covers the received bytes of the member (rule 5).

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

**Fields that the two JSON members need for it (proposed project choice).**

- `delta.json`: the fields of SA 5.4 (vault id, epoch, first and last sequence number, head hash at each end, the snapshot or delta it extends), plus a format version (SA 5.7 requires one in every format), the log count and the UTC time that its name shows, and the SHA-256 of `delta.sqlite`.
- `segment.json`: format version, vault id, epoch of the keys the file was written under, segment id, first and last sequence number, head hash, and the SHA-256 of `segment.sqlite`.

Format versions start at 1.

**The `pad` member and the ustar headers.** `pad` holds zero bytes, up to the next 1 MiB boundary of the archive in a snapshot and the next 64 KiB boundary in a delta (SA 5.4). The boundary for a segment is not recorded; 1 MiB, as for a snapshot, is proposed. No MAC covers `pad` or the ustar headers, and no JSON field describes them. Proposed: once the MAC has verified, the reader refuses, with a typed error, a file whose `pad` holds a byte other than zero.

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

B is recommended because the name keeps its recorded form and the tag covers everything that the name shows. In B the tag vouches for 4 bytes of the head and no more; wherever the full head matters, it is read from the authenticated JSON member. If maintainers choose A or C, field 6 of items 7 and 8 becomes 32 raw bytes.

#### 11. The written form of a name

The name forms are those of SA 5.4. Rule 12 leaves the time form to this ADR. Every form below is a proposed project choice except where a record is cited.

| Part | Form | Length |
|---|---|---|
| `<vid8>` | First 8 characters of the vault id in lowercase hexadecimal (its first 4 bytes) | 8 |
| `<epoch>`, `<logcount>`, `<segid>` | Decimal, no sign, no leading zero (0 is `0`), at most the largest u64. ADR 0016 (amendment of 2026-12-11) uses decimal epoch and count in its example names | 1 to 20 |
| `<UTCtime>` | `YYYYMMDDThhmmssZ`: UTC, 24-hour clock, every part zero-padded, with the letters `T` and `Z` in upper case; for example `20261222T090507Z`. It is the same second as field 5 of the tag | 16 |
| `<head8>` | First 8 hexadecimal characters of the log head (SA 5.4), lowercase | 8 |
| `<tag>` | The 16 tag bytes in hexadecimal (SA 5.4), lowercase | 32 |

A snapshot name is therefore at most 114 ASCII characters, a delta name at most 115 and a segment name at most 67.

- **Writer.** It builds the name and the tag from the same values, and writes the same values in the JSON member. A time that has no four-digit year form is refused.
- **Verifier.** The parsed text becomes integers and raw bytes before the input is built, so no decimal or hexadecimal text enters it (rule 5). The verifier checks that `<vid8>` matches its own vault id and uses that full vault id in the input. It selects the label from the kind the name shows, and compares the 16 tag bytes in constant time under the current K_name and then each retired one (SA 5.2). It also rebuilds the canonical name from the fields and compares it byte for byte (SA 4.3), so a leading zero, an upper-case hexadecimal digit, an invalid date or any other second spelling is refused. A known conflict suffix is stripped first (SA 4.3).
- **New Mac.** The vault id and the K_name list are unknown until the first snapshot is open, so names only rank candidates until then (ADR 0017). That first file is accepted on its MAC, not on its name tag.

### Test vectors needed

None is written here; they wait for M1 and belong to spike F5/SP-10.

- One vector of input bytes and output for each of the six layouts.
- For each MAC: an empty JSON member, a member at its cap and one byte over it, a length prefix one byte short and one byte long, a changed byte in the member, and an `.hmac` member of 31, 33 and 64 bytes.
- The same bytes as `manifest.json`, `delta.json` and `segment.json` give three different MACs, and the same fields under the snapshot and delta labels give two different tags.
- The re-parse pair of rule 16 (epoch 1 and log count 23 against epoch 12 and log count 3), and a renamed file of each kind, which fails its tag check.
- Name forms refused by item 11: a leading zero, upper-case hexadecimal, a number over the largest u64, an invalid date, the second 60, and a delta name with its `d` removed.
- With item 6: a changed byte in each database member with an unchanged JSON member, which is refused before SQLite opens it, and a `pad` that holds a byte other than zero.

### Evidence

- **HMAC truncation.** RFC 2104 section 5 lets an application output "the t leftmost bits of the HMAC computation" and recommends that t be "not less than half the length of the hash output" and "not less than 80 bits". The recorded 16-byte tag is 128 bits, half of the 256-bit output. VERIFIED, https://www.rfc-editor.org/rfc/rfc2104.txt , 2026-12-22.
- **ustar.** The format is a series of 512-octet logical records: for each file a header record followed by its content records, then two 512-octet records of binary zeros as the end-of-archive indicator. VERIFIED, https://pubs.opengroup.org/onlinepubs/9799919799/utilities/pax.html , section "ustar Interchange Format", 2026-12-22.
- **age.** The age header carries a MAC whose key is HKDF-SHA-256 of the file key of that file, and the payload is encrypted in chunks of 64 KiB under a key derived from the same file key. Neither uses K_auth, so the age layer stays separate from the MACs above. VERIFIED, https://raw.githubusercontent.com/C2SP/C2SP/main/age.md , 2026-12-22.
- **Repository facts.** The member lists, the manifest and delta fields and the name forms are in SA 5.4; the `names` job in SA 4.3; the use of a valid tag at unlock in SA 5.6 and ADR 0017. VERIFIED by reading them, 2026-12-22.
- **UNVERIFIED.** That the caps of 1 MiB and 64 KiB suit real vaults; spike F5/SP-3 measures backup sizes, and no backup has been written yet.

### Consequences

- **At acceptance, in the same change or linked ones (AGENTS.md section 5 step 5):** SA 5.4 (label and key of the segment MAC, the delta and segment tags, the added JSON fields, the segment pad boundary, the log head in the tag, the time form), SA 5.2 (the registry rows and the purpose of K_auth, which today names the manifest only), SEC 5.1 (its list of HMAC labels), IMPLEMENTATION_PLAN (F5/SP-10 vectors), and the format document under `docs/format/`. The layouts here depend on the ADR 0016 amendments of 2026-12-13 and 2026-12-22, so they are accepted with those or after them.
- **No migration.** Nothing has been built, so no file exists under an earlier reading of these inputs.
- **Written once, per epoch.** SA 5.4 says that a segment file is never rewritten, and SA 6.14 step 6 writes new segment files when a restore rotates the keys. Read together, a segment is written once for each epoch, under the K_auth and K_name of that epoch. That is why `segment.json` records the epoch.
- **No security claim changes.** This amendment adds none to SEC 11.
- **Still open.** The JSON schemas and the ustar header values (Scope), how `delta.json` names the file it extends, and the choice of item 10. Whether restore decryption may run in the core stays with PRD OQ-53.

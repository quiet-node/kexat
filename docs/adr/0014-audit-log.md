# ADR 0014: Audit log: hash chain, fixed-length refusals, aggregation, group commit, immutable segments

## Status

Accepted 2026-12-07 (decision panel F5); aggregation reading of FR-31 accepted 2026-12-07 (PD-36). Pending spike F5/SP-3. Amended 2026-12-07 (REL-05, REL-06, REL-12, REL-18; PD-36, PD-37; see Amendments). Amended 2026-12-09 (PD-50, PD-53, see Amendment): no hourly log-delta files. Amended 2026-12-22 (see Amendment; its content is Proposed): byte layout of the log entry hash for release 0.1. Amended 2026-12-22 (see Amendment, older ADRs read for release 0.1; Proposed, pending PRD OQ-151 and, for each part that rests on another pending amendment, the acceptance of that amendment): the 0.1 merge rule, no separate clearing of closed segments, and where the owner reads the log. Amended 2026-12-22 (see Amendment, event type 32 is a policy change; Proposed, pending PRD OQ-166): the write-limit and backup-place entry moves the anchor MAC. Amended 2026-12-22 (see Amendment, four reason codes, two of them for ADR 0060; its content is Proposed): the refusals `private_address`, `owner_channel_busy`, `remote_session` and `clock_error` get reason codes 25 to 28. Amended 2026-12-24 (see Amendment, a raised floor and a flagged gap in the log; accepted 2026-12-24 by the CTO session, PRD PD-146): for 0.1 each raise of a stored floor writes a log entry that counts as a policy change, and the log is verified across a gap that a restore flagged; the byte layout of 2026-12-22 stays Proposed. Amended 2026-12-27 (see Amendment, the restore entry and the first entry of the log; Proposed): for 0.1 the entry of a restore is a policy change and the last one that the restore writes before its commit, the first entry of a log has sequence number 1 and a previous hash of 32 zero bytes, and the first entry of a segment is checked against the segment before it or, when the trust anchors list none before it, against these two values. Amended 2026-12-27 (see Amendment, the log entry of a new recovery key; Proposed, pending PRD OQ-195): event type 41, a policy change, and event type 42, the confirmed deletion of an earlier backup set. Amended 2026-12-27 (see Amendment, a reason code for randomness that cannot be used; Proposed): the refusal `random_error` gets reason code 29. Amended 2026-12-28 (see Amendment, a full disk, and what a request of unknown outcome is told; Proposed, carries out PRD PD-166 and answers OQ-196): for 0.1 uses go on from space that Kexat keeps, the core waits when it is used up, and it says `storage_error` only when nothing was released, sent or changed.

## Date

2026-12-07

## Context and problem

The log is the product's record of what happened (HA-04). It must never contain a value, must not reveal whether a place holds a Never secret (PD-10), must never silently drop entries (FR-31, INV-06), and cannot be allowed to grow without limit through agent refusal floods or heavy honest use (F5 RT-1).

## Requirements and constraints

- PD-10, PD-21, FR-31, INV-06, FR-19, NFR-08; TM 11.2; F5 RT-1 and RT-4.
- Uses that release a value or a signature must be recorded before the release (INV-05).

## Options considered

1. **Chain in the database, with the RT-1 and RT-4 mitigations (chosen).**
2. **Whole log in every snapshot:** passes iCloud's free 5 GB within months under heavy use.
3. **Log checkpoints signed by a Secure Enclave key:** dropped for v1 (R5 8.3 C8); the head travels in the HMAC-authenticated manifest.
4. **Variable-length refusal entries:** entry size, counts and backup scheduling would reveal whether a place holds a Never secret (F5 RT-4).

## Trade-off analysis

Aggregating identical refusals within 60 seconds into one counted entry bounds growth but reads FR-31 ("never drops") more loosely; the truth is still recorded as a count with first and last times, which is why the reading needed a PRD decision (PD-36). Group commit (20 ms) for refusals and log-only entries bounds flood cost; log-before-act with full fsync is kept only for entries that release a value or a signature. Closed monthly or 64 MiB segments written once as their own backup files stop every snapshot carrying the whole log.

## Security and operational implications

- Entry hash = SHA-256(`log-entry/v1` || previous hash || length-prefixed fields). Never contains a value; agent text is length-capped, marked untrusted and escaped on display.
- Every outcome-dependent field of a refusal (item, version, place, reason code) is a fixed-width blob, zero-filled when empty.
- Aggregation key: same reported program, request kind, target and reason. Uses, approvals, changes and owner actions are never aggregated.
- Refusals while locked go to a 10,000-entry memory buffer plus a dropped counter, appended at unlock, lost if the core restarts before unlock (stated limit).
- At unlock the core walks the chain in the background and compares its head with `head8` in each visible backup name.
- Not tamper-proof against root, the core account or a holder of the recovery key. Up to about an hour of log entries can be lost with the Mac (E-5, PD-18 narrowing).
- Kexat window notice when the log passes 256 MiB; refusal rate limit 10 per second per connection (TM 11.2).

## Evidence

- Decision panels F5 (findings RT-1, RT-4, RT-7) and F1 (checkpoint dropped), as summarised in this ADR; [THREAT_MODEL 11.2](../security/THREAT_MODEL.md); [SYSTEM_ARCHITECTURE 5.5, 9.3](../architecture/SYSTEM_ARCHITECTURE.md)
- iCloud free tier 5 GB: VERIFIED, https://support.apple.com/en-us/108047 (checked before 2026-12-07).
- F_FULLFSYNC cost (about 17 ms) is a forum figure and UNVERIFIED; https://mjtsai.com/blog/2022/02/17/apple-ssd-benchmarks-and-f_fullsync .

## Decision

Keep a SHA-256 hash-chained log in the database with fixed-width refusal fields, 60-second aggregation of identical refusals, group commit within 20 ms for refusals and log-only entries, fsync log-before-act for value- and signature-releasing entries, and immutable closed segments (monthly or 64 MiB) backed up once each (ADR 0015).

## Consequences and accepted compromises

- Aggregation is a reading of FR-31 (PD-36).
- The chain is tamper-evident only up to the newest surviving backup and only against people without the database key or recovery key.
- Refusals logged while locked can be lost.

## Revisit conditions

- The aggregation reading is rejected: log growth controls must be redesigned.
- F5/SP-3 shows commit latency misses the budget even with group commit.
- Owners report locked-period loss matters: add sealed, append-only pre-unlock records.

## Amendment (2026-12-07)

Design-review concerns REL-05 and REL-06; details in ADR 0038.

- The statement "uses ... are never aggregated" is narrowed: identical successful uses by the same session, of the same secret, at the same place, within one minute, are recorded as one entry with a count and first and last times. The first use of each window is still logged before the act with full fsync. Approvals, changes and owner actions are never aggregated. Pending (PRD OQ-38), together with the refusal aggregation above.
- Uses are bounded by use-rate token buckets, and distinct refusal rows by a vault-wide budget (ADR 0038).
- Log-only growth is backed up as hourly encrypted log-delta files rather than hourly full snapshots (ADR 0038, ADR 0015 amendment); the reading of PD-18 was the former PRD OQ-39.
- Distinct refusal rows are capped at 50 a second vault-wide; beyond the budget, refusals are counted per (reported program, reason class) per 60-second window with no target in the key, so the switch depends only on the rate and keeps PD-10's identical effects (REL-12, SA 5.5).
- Each closed segment is verified once when it closes and its verified head is stored in the trust anchors; at unlock only the open segment and the links between anchored heads are verified, so unlock cost does not grow with years of history. Closed segments are kept for the life of the vault, removable only by the owner action `clear_log_archive` (REL-18, SA 5.4, 5.5). This replaces "at unlock the core walks the chain" above.

## Amendment (2026-12-07, PD-36, PD-37)

On 2026-12-07 PRD OQ-38 and the former OQ-39 were decided as recommended, with no change. The reading of FR-31 is PRD PD-36: identical refusals within 60 seconds may be one entry with a count and first and last times, and identical successful uses by the same session, of the same secret, at the same place, within one minute, may be one entry with a count; the first use is always logged before it happens. The reading of PD-18 for log-only growth is PRD PD-37 (hourly encrypted log-delta files). "Pending (PRD OQ-38)" and "the reading of PD-18 was the former PRD OQ-39" above now read as decided by PD-36 and PD-37. The revisit condition on rejecting aggregation no longer applies. The fixed-length refusal entries are unchanged, including for the new refusal code `owner_away` (PD-29, ADR 0019 amendment). Spike F5/SP-3 is still pending.

## Amendment (2026-12-09, PD-50, PD-53)

Read with ADR 0015 (amendment of 2026-12-09). PRD PD-53 (b) removes the separate hourly log-delta files. The REL-06 line "log-only growth is backed up as hourly encrypted log-delta files" and the PD-37 reading of "hourly log-delta files" no longer hold: backups are one snapshot after changes plus the last 30 daily copies, and closed segments are still backed up once each. The stated limit "up to about an hour of log entries can be lost with the Mac" is replaced by the bound stated in SA 5.4 for the PD-53 cadence: log entries written since the last backup file, up to about a day, can be lost with the Mac. The chain, fixed-width refusal entries, aggregation, group commit, log-before-act and segment rules are unchanged. In the Rust core the entry hash is SHA-256 from `sha2` (ADR 0045).

## Amendment (2026-12-22): byte layout of the log entry hash for release 0.1 (Proposed)

**Status of this amendment: Proposed.**

It waits for maintainers to accept it and for the internal cryptography review of ADR 0042. Until then the text above stands. It fixes the bytes that enter SHA-256, which this ADR already names, and adds no primitive, mode or construction (AGENTS.md section 3 rule 1). The choices that wait for a ruling are PRD OQ-133 (c) and (h), OQ-135, OQ-136 and OQ-138.

### Context

This ADR gives the entry hash as SHA-256 over `log-entry/v1`, the previous hash and the fields. It does not give the field order, the widths and caps, or the previous hash of the first entry. The ADR 0016 amendment of 2026-12-13, rule 15, assigns these gaps to this ADR, together with two choices left by its rule 17: the width of the place field, and whether the version field holds an identifier or a number. "Rule n" below means a rule of that amendment, read as in force.

### Scope

- **Release 0.1.** ADR 0059 item 1 leaves the log format unchanged, so every field that SA 5.1 lists stays in the layout. 0.1 has one guard level, Free, and no approval (ADR 0059 item 3). The constant-shape fields keep their shape all the same, because rule 17 sets it for every entry.
- **Left to 0.2.** 0.2 brings approvals and takes its own layout version by its own amendment. 0.1 defines version 1 only.
- **Not set here.** What is logged, when entries are merged, the commit policy and the segment rules stay with SA 5.5 and ADR 0059 item 22. The columns of the database table are not set here either; the table must hold every field below, so that a verifier can rebuild the input.

### Decision

#### 1. The entry hash

SHA-256, no key, label `log-entry/v1` (existing), output 32 bytes. There is no nonce. The input is the fields below, joined in this order.

| # | Field | Encoding (rule n) | Width or cap |
|---|---|---|---|
| 1 | Label `log-entry/v1` | ASCII bytes, then 0x00 (3) | 13 bytes |
| 2 | Previous hash: the entry hash of the entry before this one; for the first entry, 32 zero bytes | Raw bytes (8) | 32 bytes |
| 3 | Layout version, value 1 | u8 (6) | 1 byte |
| 4 | Sequence number, first value 1 | u64 (5, 6) | 8 bytes |
| 5 | Time of the event | u64 Unix seconds, UTC (12) | 8 bytes |
| 6 | Actor: reported program label | Presence byte, then u32 length and UTF-8 (7, 9, 11) | 1 byte, or 5 bytes plus at most 1,024 |
| 7 | Actor: start time of that program | Presence byte, then u64 Unix seconds (9, 12) | 1 or 9 bytes |
| 8 | Actor: audit session id | Presence byte, then u64 (6, 9) | 1 or 9 bytes |
| 9 | Event type | u8 (6) | 1 byte |
| 10 | Item id; empty case 16 zero bytes | Constant shape: raw bytes (8, 17) | 16 bytes |
| 11 | Version number, from 1; empty case 0 | Constant shape: u64 (6, 17) | 8 bytes |
| 12 | Place: host, then port; empty case length 0 and port 0 | Constant shape: u32 length, UTF-8, then zero bytes to 257 bytes; then the port as u64 (6, 11, 17) | 265 bytes, host text at most 253 |
| 13 | Reason code; empty case 0 | Constant shape: u8 (6, 17) | 1 byte |
| 14 | Aggregation count, at least 1 | u64 (6) | 8 bytes |
| 15 | First time | u64 Unix seconds (12) | 8 bytes |
| 16 | Last time | u64 Unix seconds (12) | 8 bytes |
| 17 | Approval reference, reserved in 0.1 | 16 zero bytes (8) | 16 bytes |
| 18 | Agent text, untrusted | u32 length, then UTF-8 (7, 11) | 4 bytes plus at most 1,120 |

**The entry hash is not an input.** It is the output. It is stored beside the fields and becomes field 2 of the next entry.

The input is at least 400 bytes and at most 2,564 bytes. The section "Security and operational implications" above says "length-prefixed fields"; under rule 8 only the variable-length fields 6 and 18 carry a prefix, and the place holds its length inside its width.

#### 2. The chain

- **Order of the first fields.** The previous hash follows the label directly, as that section writes it. The layout version comes next, at a fixed offset, so a reader knows the version before it reads any field that depends on it.
- **Layout version (proposed project choice).** SA 5.7 says that every format carries a version, but its list named the log entry only from this amendment on, and no record forbids one. The label is not stored in a row, so the version stored with the row tells a verifier which layout to rebuild. The alternative is no version byte and a new label for each layout. In 0.1 any value other than 1 is refused with a typed error. Rule 4 says that the label fixes the layout, so the amendment that adds a second layout also says whether it takes a new label.
- **First entry (proposed project choice; no record gives it).** The previous hash of the first entry of a vault is 32 zero bytes. A zero value is used only with sequence number 1. The field is never optional, so this value is not an absence marker in the sense of rule 9. An empty log has log count 0 and a log head of 32 zero bytes, which backup 1 needs because setup writes it before the first entry (SA 6.2 steps 8 and 9). A restore continues the log (SA 6.14 step 5), so it starts no second chain.
- **Sequence number.** IMPLEMENTATION_PLAN 6.1 requires it to be strictly increasing. Proposed: it starts at 1 and rises by exactly 1, so the log count equals the sequence number of the newest entry. It orders the log; the time does not, because merged entries and entries held while the disk is full are appended later (SA 5.5) and the wall clock can be set back.
- **Segments.** The head hash of a closed segment is the entry hash of its last entry. The first entry of the next segment carries that same value as its previous hash, so the chain runs across segments with no extra field. The vault id is not an input either: every vault starts from the same first value, and the vault id stands beside the log head in the manifest and in the backup name tag (SA 5.4). In the same way the log head of a backup is the entry hash of the newest entry that it holds.

#### 3. Constant-shape fields

Fields 10 to 13 depend on the outcome of a request. For example, a refusal for a Never secret has an item, and a refusal for an empty place has none. This ADR and SA 5.5 therefore require one width whatever the outcome (PD-10), and rule 17 applies that to every entry. Fields 6, 7, 8 and 18 can vary in length, but only with who called and what the caller sent, never with the outcome. The writer fills them in the same way for every outcome.

- **Version: a number, not an identifier (proposed project choice).** SA 5.1 gives an item version both. A number is unique within its item (IMPLEMENTATION_PLAN 6.1), so fields 10 and 11 together name one version, and a person can read it. Version numbers start at 1. A version number with an empty item is refused.
- **Place: 265 bytes, a host part and a port (proposed project choice).** Rule 17 asks for the decoder cap plus 4 bytes, and names a host of up to 253 bytes (SA 9.3), which gives a host part of 257 bytes. SA 5.1 records the place of an API key as an exact host and port, and the policy digest gives every place a port (amendment of ADR 0016 of 2026-12-22, Decision 4). The port follows the host part as a u64 from 1 to 65,535, because rule 6 names ports and rule 5 allows no decimal text of a number. The host is the stored host, byte for byte (rule 11). Port 0 with a host, a port with an empty host, and a port over 65,535 are refused. Without the port, two ports on one host would look the same in the log. If maintainers prefer the host alone, the width is 257 and the input is at least 392 and at most 2,556 bytes.
- **Refusals of the encoder.** A host over 253 bytes, an all-zero item id where an item exists, a version number 0 where a version exists and a reason code 0 where a reason exists are refused with a typed error. Nothing is truncated. The place is the one that the request named; a request that names none, such as `reveal` by reference, has the empty place, and so does one whose place the input decoder refused.

#### 4. The other fields

- **Actor.** The records name one field, "actor", and state its content elsewhere: the agent program and the time it started (PRD AC-25), as Kexat found them and not as the agent claims (PRD AC-40), and the audit session id (ADR 0030, ADR 0059 item 10). The field lists of SA 5.1 and IMPLEMENTATION_PLAN 6.1 do not name the audit session id. It is included here because ADR 0030 says that it is always logged, and a value outside the hash would not be covered by the chain. An entry with no caller, such as one that the core writes about itself, has all three absent.
- **Program label cap: 1,024 bytes (proposed project choice).** It equals `PATH_MAX` in the macOS SDK, so a program path fits. The label is made valid UTF-8 and brought within the cap once, when the core records the caller, and the log takes the recorded value (rule 11). An unusual program name can then never cause an entry to be refused.
- **Audit session id.** macOS defines it as a signed 32-bit type. It enters as the same 32 bits read as unsigned and widened to u64, so a value over 4,294,967,295 is refused.
- **Event type (proposed project choice).** The table below is the whole 0.1 set. No record numbers the events. The kinds come from PRD AC-25, the SEC list of logged events and ADR 0059, as far as 0.1 has them; AC-25 alone names no deletion, no return from deletion and no floor raise. The records have no field for the request kind, although it is part of the refusal aggregation key (SA 5.5), so each refused request kind has its own event type. 0 is assigned to nothing, a value outside the table is refused with a typed error, and a published number is never reused. The format document of rule 14 copies this table and the next one.

| Value | Event type | Policy change | Source |
|---|---|---|---|
| 1 | Use: web request sent by the courier | No | AC-25 use; SEC courier jobs |
| 2 | Use: TOTP code returned | No | ADR 0059 item 11 |
| 3 | Use: visible value returned (`reveal`, or a generated website password) | No | ADR 0059 item 10 |
| 4 | Hand-over: value placed in the environment of a program (`kexat run`) | No | AC-25 hand-over; ADR 0059 item 10 |
| 5 | Record created, a signup included | Yes | AC-25 addition, signup |
| 6 | Record created by import; one entry for each record | Yes | AC-25 import |
| 7 | Value or name changed, by an agent or by an import | No | AC-25 change; ADR 0059 items 19 and 26 |
| 8 | Earlier version restored on a record that is not deleted | No | AC-25 restore of an earlier version |
| 9 | Record deleted | Yes | ADR 0016 amendment of 2026-12-22; ADR 0059 item 24 |
| 10 | Deleted record returned | Yes | ADR 0016 amendment of 2026-12-22; ADR 0059 item 24 |
| 11 | Refused: search or list | No | AC-25 refusal; SA 5.5 request kind |
| 12 | Refused: web request | No | The same |
| 13 | Refused: TOTP code | No | The same |
| 14 | Refused: `reveal` | No | The same |
| 15 | Refused: hand-over | No | The same |
| 16 | Refused: create or signup | No | The same |
| 17 | Refused: change | No | The same |
| 18 | Refused: restore or return from deletion | No | The same |
| 19 | Refused: delete | No | The same |
| 20 | Refused: import | No | The same |
| 21 | Refused: any other request, or one whose kind could not be read | No | The same |
| 22 | Courier job ended at its deadline | No | SEC list of logged events |
| 23 | Courier job sent, reply withheld, outcome unknown | No | SEC list; PD-82 |
| 24 | Further refusals in this window, targets not itemised | No | SA 5.5 refusal-row budget |
| 25 | Further uses of this day, not itemised | No | ADR 0059 item 22 |
| 26 | Refusals dropped because the buffer was full | No | SA 5.5 buffer |
| 27 | Setup finished | No | SA 6.2 step 9 |
| 28 | Core started and vault opened | No | SEC unlock; ADR 0059 item 2 |
| 29 | Backup written | No | SEC backup |
| 30 | Backup check run (`verify_backup`) | No | ADR 0059 item 19 |
| 31 | Restored from backup, with its key rotation | Yes | SA 6.14 step 5; PD-110 |
| 32 | Backup place or write-limit value set by a root step | No | ADR 0059 item 19 |
| 33 | Update installed | No | ADR 0059 item 23 |
| 34 | Rollback finding or anchor MAC failure | No | SEC rollback findings, anchor MAC failures |
| 35 | Owner-setup check result | No | SEC 4.10 |
| 36 | Quiet-phase override | No | SA 6.2 step 9 |
| 37 | Peer floor raised | Yes | ADR 0016 amendment of 2026-12-22, Decision 5; SA 4.1 |
| 38 | Core floor raised | Yes | The same |

- **Two classes of event.** "Policy change" is the class that the anchor MAC reads (amendment of ADR 0016 of 2026-12-22, Decision 5): 5, 6, 9, 10, 31, 37 and 38, and no other. The restore of an earlier version and the return of a deleted record are separate types for this reason.
- **Reason code (proposed project choice).** The values are, in this order from 1: 1 `nothing_available`, 2 `wrong_place`, 3 `invalid_request`, 4 `ambiguous_secret`, 5 `handover_not_enabled`, 6 `unsupported`, 7 `upstream_error`, 8 `bad_host`, 9 `invalid_token`, 10 `forbidden_request`, 11 `unscannable_response`, 12 `rate_limited`, 13 `agent_write_limit`, 14 `vault_busy`, 15 `storage_error`, 16 `client_outdated`, 17 courier busy, 18 reply withheld, 19 signup match, 20 `version_conflict` (ADR 0059 item 24), 21 storage ceiling reached (ADR 0059 item 22), 22 free-disk floor reached (ADR 0059 item 22), 23 import over its cap (ADR 0059 item 26). The names without an item number are those of SA 4.12; its other codes belong to approvals, the lock, website fill or a reply that is not a refusal, or are never sent by the core. 0 is the empty case, used by an entry that has no reason. A value outside the list is refused with a typed error, and a published number is never reused.
- **Count and times.** Proposed: an entry for one event has count 1 and its first time, last time and time are equal. A merged entry has the count of its window and the times of its first and last event, and its time equals its first time. A count of 0 is refused. No check requires the last time to be later than the first, because the wall clock can be set back.
- **Merged uses (proposed).** This ADR, SA 5.5 and PD-36 merge uses within one session. For 0.1, ADR 0059 item 22 governs (PD-108): uses merge by secret, place, kind and minute across the vault, and the session is not in the key. A use of another version of the same secret closes the open window and starts a new one, so a merged entry names exactly one version.
- **Merged entries with more than one caller (proposed).** A merged use can stand for several programs, and a merged refusal for several runs of one program, because its key holds the program label only. In either, each actor field in which the callers differ is absent, so the log does not credit all the events to one of them. The event type tells such an entry from one that the core writes about itself. ADR 0030 says that the audit session id is always logged; in a merged entry whose callers differ in it, it is not, and that is a stated narrowing for 0.1.
- **Agent text of a merged entry (proposed).** It is the text when every merged event had the same text, and length 0 otherwise.
- **Rows that only count (proposed).** Event types 24, 25 and 26 have the four constant-shape fields empty, except that type 24 holds the reason code. No record defines the "reason class" of SA 5.5, so here it is the reason code. Type 24 names the program label and leaves the other two actor fields absent; types 25 and 26 have no actor. The agent text has length 0.
- **Pending rows.** A pending aggregate row (SA 5.5) holds every field of the entry that it becomes, except the previous hash and the sequence number, which are set when it is sealed.
- **Approval reference.** 0.1 has no approvals (ADR 0059 item 3). The field is a reserved constant of 16 zero bytes, and any other value is refused. It is not an absence marker in the sense of rule 9, because no 0.1 entry can have an approval. The alternative under rule 9 is one presence byte 0x00. The fixed width is recommended because the length then cannot depend on an approval once 0.2 has them. 0.2 sets the encoding of a real reference in its own layout version.
- **Agent text cap: 1,120 bytes (proposed project choice).** This ADR says "length-capped" and gives no number. SA 4.5 allows at most 280 characters for the reason text of `request_access`, and a character takes at most 4 bytes in UTF-8. The input decoder applies the cap, so the log never shortens the text. An entry with no agent text has length 0. `request_access` has no use in 0.1, which has no approvals, so no 0.1 request supplies this text and the length is 0 in 0.1 until a record names a source. The text is hashed as stored; escaping happens on display only.

#### 5. Verification

The verifier rebuilds the input from the stored fields, computes SHA-256 and compares it with the stored entry hash. It also checks that field 2 equals the entry hash of the entry before, and that the sequence number is one higher. A stored field that breaks a rule above, including a non-zero byte in the place after its text, fails the check with a typed error. When the checks run stays as SA 5.5 sets it. Across a gap that a restore has flagged (SA 6.14 step 4) the missing entries themselves cannot be checked, and the verifier reports the gap. The first entry after the gap is still checked: its previous hash equals the head hash, and its sequence number is one higher than the last sequence number that the trust anchors hold for the missing segment just before it (ADR 0016 amendment of 2026-12-22, field 7, state 2, Proposed). A difference fails the check, so a flagged gap hides no change to the entries around it.

### Test vectors needed

None is written here. They wait for M1 and belong to spike F5/SP-10.

- Input bytes and hash for: the first entry, a second entry that chains to it, a refusal with an empty item, version and place and a non-zero reason code, a refusal with all four constant-shape fields filled, a merged entry, and the first entry of a new segment.
- The two refusals above have inputs of the same length.
- Two entries whose program label and agent text together hold the same characters, split at a different point, give different inputs.
- The rule 17 cases: a place and the same place followed by 0x00 give different bytes; a host of 253 bytes is accepted and one of 254 is refused; port 0 with a host, a port with an empty host and port 65,536 are refused; an all-zero item id, a version number 0 and a reason code 0 are refused where they are not the empty case.
- Refusal cases: layout versions 0 and 2, a presence byte 0x02, a length prefix one byte short and one byte long, invalid UTF-8, a program label and an agent text one byte over their caps, a count of 0, a non-zero approval reference, event types 0 and one past the last, a reason code one past the last, an audit session id of 4,294,967,296, and a version number with an empty item.
- Chain checks: a changed previous hash, a sequence number that repeats or skips one, and, after a gap that a restore flagged, a first entry with the right head hash and sequence number, which passes, and one with either of them wrong, which fails.

### Evidence

- **SHA-256.** RFC 6234 defines SHA-256 for a message of any length below 2^64 bits, with a 256-bit digest. VERIFIED, https://www.rfc-editor.org/rfc/rfc6234.txt , 2026-12-22.
- **Host name length.** RFC 1035 section 3.1 restricts a domain name to 255 octets, counting the label octets and the label length octets. The 253 characters of the written form follow from it: the first length octet and the final zero octet are not written, and each other length octet is written as a dot. VERIFIED, https://www.rfc-editor.org/rfc/rfc1035.txt , 2026-12-22.
- **UTF-8.** RFC 3629 section 3 encodes a character in 1 to 4 octets. VERIFIED, https://www.rfc-editor.org/rfc/rfc3629.txt , 2026-12-22.
- **macOS types.** `PATH_MAX` is 1024 (`sys/syslimits.h`), and `au_asid_t` is a `pid_t` (`bsm/audit.h`). VERIFIED in the macOS SDK headers of the Command Line Tools on the project's Mac, 2026-12-22.
- **UNVERIFIED.** That the core can read the audit session id from the socket peer (F1/SP-16, in 0.2; ADR 0059 item 10). If it cannot, field 8 is absent.
- **UNVERIFIED.** That entries stay near the 500 bytes that SA 9.3 assumes. With the entry hash and without the label, a row with every actor field present and no agent text holds 439 bytes plus the program label. F5/SP-3 measures it.

### Consequences

- **At acceptance, in the same change or linked ones (AGENTS.md section 5 step 5):** SA 5.1 and IMPLEMENTATION_PLAN 6.1 (the actor content, the layout version and the version number), SA 5.5 (a reference to this layout, the 0.1 merge key of ADR 0059 item 22 and the reason class), IMPLEMENTATION_PLAN 6.1 (the fields of a pending aggregate), SA 5.7 and IMPLEMENTATION_PLAN 6.2 (the log entry joins the versioned formats), SA 9.3 (the place width), F5/SP-10 (the vectors), and the format document, which copies the two code tables. The layout depends on the ADR 0016 amendment of 2026-12-13, so it is accepted with that amendment or after it.
- **No new label.** `log-entry/v1` keeps its one use.
- **No migration.** Nothing has been built, so no entry exists under an earlier reading.
- **No security claim changes.** This amendment adds none to SEC 11 and weakens no guard.

## Amendment (2026-12-22): older ADRs read for release 0.1 (Proposed)

Proposed, pending PRD OQ-151; it takes effect only when maintainers accept it. The last bullet also depends on PRD OQ-149. A part that rests on another amendment still pending takes effect only with that amendment. It applies to 0.1 only, restates ADR 0059 and its amendments, and decides nothing of its own. The item numbers below are those of ADR 0059.

- **Merging of uses (item 22).** Identical successful uses merge by secret, place, kind and minute across the vault. A log byte cap per day collapses the rest into one counted row; F5/SP-3 sets the number, through its 0.1 row SA/S-23 (ADR 0059 amendment pending PRD OQ-146).
- **Session of a merged row.** Item 22 leaves the session out of that key. PRD OQ-138 asks whether the audit session id joins it. Until that is ruled, the rule of the byte-layout amendment of this date holds: an actor field in which the merged callers differ is absent.
- **Log before act.** The first use of each window is still committed to the log before it releases anything (amendment of 2026-12-07; INV-05).
- **No separate clearing (items 5 and 19).** `clear_log_archive` is absent, so no command clears closed segments separately. Uninstall is outside this bullet: ADR 0034 and its amendments, the one pending PRD OQ-171 included, set what it removes.
- **Reading and the size warning (item 13; PRD OQ-149).** There is no Kexat window. The owner reads the log with the root step `kexat log`, and `kexat status` shows the log size, with a warning above 256 MiB.

The hash chain, the segments and the constant shape of refusal entries are unchanged. The text above stays in force for 0.2.

## Amendment (2026-12-22): event type 32 is a policy change (Proposed)

Proposed, pending PRD OQ-166; it is accepted only with part 1 of the ADR 0016 amendment of this date on the policy digest, and needs the review of ADR 0042 with it. It changes one class in the byte-layout amendment of this date and nothing else.

- **Class.** Event type 32, "Backup place or write-limit value set by a root step", has the class "Yes" under "Policy change" in the event table.
- **Closed list.** The list under "Two classes of event" becomes 5, 6, 9, 10, 31, 32, 37 and 38, and no other.
- **Reason.** Both values are policy rows under the policy digest once PRD OQ-166 is accepted. A committed change of either must therefore bring a new anchor MAC, and the writer and the start check must read the same list.

## Amendment (2026-12-22): four reason codes for refusals of release 0.1, two of them for ADR 0060 (Proposed)

The content of this amendment is Proposed with ADR 0060 and is accepted only with it. It extends the list "Reason code" of the amendment "byte layout of the log entry hash for release 0.1" and needs that amendment.

- **Added.** 25 `private_address` (every address of the recorded host is private and the record does not allow that) and 26 `owner_channel_busy` (a second connection to the owner socket while one is live), both of ADR 0060; 27 `remote_session` (a hand-over or the return of a visible value over Remote Login) and 28 `clock_error` (the clock is out of range for a TOTP code), both named in SA 4.12. The core sends all four, SA 4.12 classes them as refusals, and every refusal is logged (SA 4.12), so each needs a reason code. The statement of that list that the other codes of SA 4.12 are not refusals or are never sent by the core does not hold for these four.
- **Event type.** `private_address` is logged as type 12. `owner_channel_busy` answers a hello, before any request, so it is logged as type 21. `remote_session` and `clock_error` are logged as the type of the refused request.
- **Not a wire number.** These are the numbers of the log. The numbers on the wire are those of ADR 0060 and differ.
- **Not changed.** Every published number, the layout, the constant shape of a refusal entry and the budget for refusal rows (SA 5.5). Reason codes 1 to 23 keep their meaning, 24 is `vault_locked` (ADR 0017 amendment pending PRD OQ-169, Proposed), and a value outside 0 to 28 is refused with a typed error. The range 0 to 28 rests on that amendment for 24: if it is not accepted, 24 has no meaning, and the range is settled again with the ruling on PRD OQ-169.
- **No security claim changes.** Neither code of ADR 0060 tells a Never record from an empty place: `private_address` comes only after every check of SA 4.4, and `owner_channel_busy` reads no vault content. For `remote_session` and `clock_error` this amendment only gives the log a number; SA 4.5.1 sets when `remote_session` is given and SA 4.12 sets when `clock_error` is given.

## Amendment (2026-12-24): a raised floor and a flagged gap in the log

Accepted 2026-12-24 by the CTO session under PRD PD-112 (PRD PD-146), with its approval comment that names the head commit of the pull request that adds this section. It answers PRD OQ-135 in part and applies to release 0.1. Everything above stays as written and is read with this amendment.

**Decision.** Two rules of the amendment of 2026-12-22, "byte layout of the log entry hash for release 0.1", are accepted. Where that amendment says that one of them is Proposed or waits for PRD OQ-135, read: accepted, as written here.

- **A raised floor writes an entry.** Each raise of the stored peer floor or of the core floor writes its own log entry, of a type that counts as a policy change. A start that raises no floor writes none.
- **Checks across a flagged gap.** The missing entries of a log segment that a restore flagged as a gap cannot be checked, so a check of the log that meets the gap never finds the log complete. The first entry after the gap is still checked, against the head hash and the last sequence number that the trust anchors hold for the missing segment. A difference fails the check.

**What stays open.** The byte layout, the numbers of the event types (37 and 38 for the two raises among them) and every other part of that amendment stay Proposed. They wait for the review of ADR 0042 and for PRD OQ-133 (c) and (h), OQ-136 and OQ-138. When, where and how the owner sees a flagged gap in 0.1 stays open (PRD OQ-135).

**Consequences.** The log grows by one entry for each raise of a floor, which happens at most once for each floor and release, and after a restore that raises one.

**Security implications.** Both rules add a record or a check. No guard is loosened and no security claim is added. The ADR 0016 amendment of the same date holds the rules for the trust anchors. By it, for 0.1, the core also verifies a part of the open log segment before it serves any request: from the latest policy-change entry that the anchors name, or from the first entry of the segment when they name none in it, to the newest entry. That check is added: the walk of the chain in the background at unlock stays as written above and covers the rest, and the rule of SEC 5.8, that no later policy-change entry may exist anywhere in the chain, does not change.

## Amendment (2026-12-27): the restore entry and the first entry of the log (Proposed)

**Status of this amendment: Proposed.** It waits for acceptance by the CTO session (AGENTS.md section 8) and applies to release 0.1. Everything above stays as written and is read with this amendment. The ADR 0016 amendment of the same date holds the rules for the trust anchors.

**Context.** The amendment of 2026-12-22, "byte layout of the log entry hash for release 0.1", marks the entry of a restore as a policy change and gives the first entry of a log its two start values. Both are Proposed, and the amendment of 2026-12-24 accepts only the rules on a raised floor and on a flagged gap. No text says what the first entry of the log is checked against. Without that, a log whose oldest segments are missing can pass as a log that starts there. Both points are settled before the first code of release 0.1 that writes or checks the log.

**Decision.** Where the amendment of 2026-12-22 says that one of these points is Proposed, read it as decided here once this amendment is accepted.

1. **The restore entry is a policy change.** The entry "Restored from backup, with its key rotation" is of a policy-change type. Each restore writes exactly one. It continues the chain of the restored log, and it is the last entry of a policy-change type that the restore writes before its commit: if the restore also raises a floor in the new generation, the entry for the floor comes before it. Entries of other types may stand before or after it. A migration inside a restore (SA 5.7 rule 9) keeps the restore entry and writes no second one. A floor that is raised after the commit of the restore, the floor step of such a migration (SA 5.7 rule 5) included, is a later policy change with its own entry.
2. **Start of the log.** The first entry of a log has sequence number 1, and its previous hash is 32 zero bytes. No later entry has either value. A restore, a key rotation and a migration continue the log and start no new one. The restore entry is the first entry of a log only when the restored backup holds no log entry, as backup 1 does.
3. **First entry of a segment.** The first entry of a segment, open or closed, is checked against the segment before it: its previous hash is the head hash of that segment, and its sequence number is one higher than the last sequence number of that segment. Both values come from the trust anchors, also when a restore flagged the segment before it as a gap. If the trust anchors list no segment before it, the entry must have the two values of rule 2. A file or a row that is missing is never a reason to use rule 2. A difference fails the check, also when the entries after it chain correctly.
4. **Closing a segment.** The segment takes the number one above the highest segment id in the trust anchors, or 1 when they list none. One transaction adds the segment to the trust anchors, marks its row as closed and removes its entries from `vault.db`. It runs only after the segment file is complete and has passed its checks (ADR 0013, amendment of 2026-12-26 on page checks), after its directory is fsynced, and after the file is then flushed with `F_FULLFSYNC`. The flush comes last because it also makes persistent what was fsynced on the same device before it, which `fsync` alone does not (Evidence below). After a crash the entries are therefore either all in the open segment, and the trust anchors do not list the segment, or all in the closed segment, and the trust anchors list it. A close whose transaction did not commit is unfinished, whatever ended it: a crash, an error, a file that fails a check, or a file that ends before the newest entry because one was committed after the file was built. The file that it leaves behind is not a closed segment. Before the next close writes its file, it removes any `-wal`, `-shm` and `-journal` file of that segment and then the unfinished file, also when only one of them is left, so that nothing of the old file is applied to the new one. If there is an unfinished file, then before it removes any of these files, it fsyncs the directory of the generation and then flushes the unfinished file with `F_FULLFSYNC`. The reason is rule 5: a commit that returned an error can leave a complete commit in the write-ahead log of `vault.db`, and SQLite deletes that log without a flush of the directory. Without this order, a power cut could bring the log back after the file of the segment is gone, and the trust anchors would then list a segment without a file. The order holds for every unfinished file, because after a crash the core cannot tell where the file comes from. If the fsync or the flush fails, the core removes nothing, this close fails, the entries stay in `vault.db`, and a later close tries again. After a close that ended unfinished, the next one starts one minute later at the earliest (a proposed choice), so that a close that keeps failing does not take up the disk or hold back entries all the time. As long as closes fail, for this or another reason, the open segment can grow past 64 MiB; the ADR 0016 amendment of the same date says what this changes. The checks run on the new file under its final name. If the commit of the transaction returns an error, rule 5 applies. An operation that builds a new generation from the current one takes only the segments that the trust anchors list. An open segment without entries does not close. Rule 4 of the ADR 0016 amendment of the same date says how the check tells such a file from a closed segment that the trust anchors should list.
5. **A commit that returns an error.** If the commit of the transaction in rule 4 returns an error, the core cannot tell whether it took effect. It does the following in this order. Until all of it has succeeded, it serves no request, commits nothing to the database and removes no segment file. Every request that is under way when the commit returns the error ends, and nothing more is released or sent for it, also after the check has passed. If a part fails, the core fails closed as it does when the check at an unlock fails. For an action that only takes access away, only its effect in memory does not wait for these steps; its log entry and its stored change do (ADR 0016, amendment of the same date, rule 7, "What never waits").
   - It closes all its connections to `vault.db`. While one of them stays open, the write-ahead log and its index stay too, and a new connection then does not see a commit that a later recovery would apply.
   - It opens the database again and runs the whole check of an unlock on it, as rule 6 of the ADR 0016 amendment of the same date says. The list in the trust anchors then says whether the segment is closed. If it is not, its file is an unfinished one, and rule 4 says how the next close removes it.

   Not settled here (PRD OQ-196): what the core does when only missing disk space stops one of these steps, or the check at a start, and what a request is told whose commit had begun or which the courier had already sent. Until that is decided, the rule above holds for a full disk too, and the code for these cases is not built.

**When the check runs.** For the open segment, at every unlock before any request is served, and in the same way when a running core opens `vault.db` again (ADR 0016, amendment of the same date, rules 3 and 6). For a closed segment, when it closes, and later wherever its first entry is checked against the heads in the trust anchors (SA 5.5).

**Consequences.** Nothing in release 0.1 takes a segment out of the trust anchors: closed segments are kept for the life of the vault, `clear_log_archive` is absent, and a restore keeps the element of a segment that it finds missing. The trust anchors therefore list no segment only while no segment of this log has ever closed, and the first entry is then the first entry of the log. A correct vault passes rule 3 in every state, also after a crash of the core. After a power cut this rests on the flush order of rule 4 and, when a sync of the write-ahead log has failed and the log stays, on what a later sync of it makes persistent. Both are UNVERIFIED on APFS, as the flush order of the commit of a generation is (SA 5.3.1, R-63).

**Evidence.** Read on 2026-12-27; nothing was run.

- VERIFIED in the source of SQLCipher 4.21.0, which is built on SQLite 3.54.1 (tag `v4.21.0`, `src/wal.c` and `src/os_unix.c`). A commit whose sync fails leaves its frames in the write-ahead log file, but not in the index of that log, so the open connections do not see it (`sqlite3WalFrames`). The last connection that closes copies the commits of the index into the database. If that succeeds, it deletes the log file and asks for no flush of the directory; if not, the log file stays (`sqlite3WalClose`). The first connection that opens the database after that resets the index and reads the log file again, if there still is one (`unixLockSharedMemory`, `walIndexReadHdr`). The first commit in a new log file syncs the header of the file, then the directory, and then the frames of the commit (`walFrames`, `unixSync`). The directory gets a plain `fsync`. The file gets `F_FULLFSYNC` under the settings of `vault.db` (ADR 0013), and the sync of the frames, which comes last, then also makes the directory persistent. A commit that is acknowledged after the reopen therefore needs no further flush by the core. This does not hold when `F_FULLFSYNC` fails and SQLite falls back to `fsync`, or when the sync of the directory fails, an error that SQLite ignores: a power cut could then undo such a commit, here as at every start of a new log file.
- VERIFIED in the manual pages `fsync(2)` and `fcntl(2)` of Apple's `xnu` source: after `fsync` the drive can still write the data late and in another order; `F_FULLFSYNC` makes persistent what was fsynced on the same device before it.
- VERIFIED in "How To Corrupt An SQLite Database File", section 1.4 (sqlite.org): a database file that is overwritten while a journal of the old one stays is likely to be damaged.
- UNVERIFIED: that a name which is created or deleted in a directory on APFS follows this order across a real power cut, and what a later `fsync` of a file makes persistent on macOS after an earlier one failed.

**What stays open.** The byte layout, the numbers of the event types and every other mark in the "policy change" column stay Proposed. How the owner sees a flagged gap in 0.1 stays open (PRD OQ-135).

**Options considered.** The ADR 0016 amendment of the same date lists them with the attack that each one stops or leaves.

**Tests.** The chain-check vectors of the amendment of 2026-12-22 gain these refusals: a first entry with sequence number 1 and another previous hash; a first entry with a zero previous hash and sequence number 2; an open segment that starts at a higher sequence number while the trust anchors list no segment; and a first entry after a closed segment with the right previous hash and the wrong sequence number. A chain whose first closed segment starts with the two values of rule 2 passes. The code that closes a segment brings a test that stops the core at each step of rule 4, opens the vault, and then closes the segment and opens the vault again, also with each of a `-wal`, a `-shm` and a `-journal` file left, each with and without the unfinished file. For rule 5, the commit returns an error once after it took effect and once without effect: the vault goes on in both cases, and no request is served and no segment file is removed before the check has passed. When the database cannot be opened again or the check fails, the core fails closed. In a third case the commit returns an error without effect, so that the unfinished file is left, and the core stops after it has closed its connections: the next unlock passes, and the next close asks for the fsync of the directory and the flush, in this order, before it removes a file. When this fsync or this flush fails, every file and the entries in `vault.db` stay, and a later close without the failure passes. For rule 5 again, an older `vault.db` that would pass the check of an unlock, and that has another anchor MAC than those that rule 6 of the ADR 0016 amendment of the same date allows, is put in place before the core opens the database again, and the core fails closed and writes no anchor MAC. After an unfinished close, each operation that builds a new generation from the current one takes only the segments that the trust anchors list. A close of an open segment without entries writes no file and adds nothing to the list. These tests do not stand in for a power cut. After a commit that returned an error, nothing more is released or sent for a request that was under way, before or after the check has passed: once for a request whose log entry was committed before, and once for a use that waited while a delete of its record took effect in that commit.

**Security implications.** The rules add checks and loosen no guard. No security claim is added, and what the log proves and does not prove (SA 5.5) does not change.

**Revisit conditions.** An action that takes a closed segment out of the vault, such as `clear_log_archive` of 0.2: it needs a rule for what the first remaining segment is checked against before it is built. A finding of the ADR 0042 review on one of these rules.

## Amendment (2026-12-27): the log entry of a new recovery key (Proposed)

**Status of this amendment: Proposed.** It waits for PRD OQ-195 and applies to release 0.1. It adds two rows to the event types of the amendment of 2026-12-22, "byte layout of the log entry hash for release 0.1", and changes no byte layout. The numbers 39 and 40, which that table does not show, are taken by two amendments of ADR 0059: "Repeated delete, nothing changed" and "Import rows compared". The step is that of the ADR 0059 amendment of the same date (PRD PD-162).

| Value | Event type | Policy change | Source |
|---|---|---|---|
| 41 | New recovery key made, with its key rotation | Yes | ADR 0059, amendment of 2026-12-27; PRD PD-162 |
| 42 | Deletion of an earlier backup set confirmed by the owner | No | ADR 0059, amendment of 2026-12-27, point 10 |

- **One entry for each step that commits.** It continues the chain of the log that the new generation carries over, and it is the last entry that the step writes before its commit. A step that ends without a commit writes no entry of this type.
- **Policy change.** The type joins the class "Policy change", beside the entry of a restore and for the same reason: the anchors of the new generation must name an entry that this generation holds (ADR 0016, amendment of the same date).
- **Content.** The entry has no caller, record, version, place or agent text. It holds no key, no part of a key and no value derived from one. Its time, first time and last time are the one date and time that the step fixed when it made the key and showed to the owner beside it, so the paper and `kexat status` agree to the second. This time can be earlier than that of the entry before it, which no check forbids. After a setup or a restore, `kexat status` shows the time of the entry of type 27 or 31.
- **Type 42.** One entry for each confirmed set, written in one transaction with the mark in the list of kept sets and before the first file is deleted. It is no policy change, and the comparison with the newest entry holds for it as for every entry (ADR 0016, amendment of this date on the restore entry, rule 7). It has no caller, record, version, place or agent text and names no epoch; the list of kept sets in the vault records which set was confirmed, where and when.
- **Quiet-phase override.** An override given in this step is logged at once with type 36. The scan ends when the key has been typed back, which is before the write hold begins (ADR 0039).

**Security implications.** The entry lets the owner see a step that they did not run. A writer with the rights of root can suppress it, as any entry (SA 5.5). No claim is added.

## Amendment (2026-12-27): a reason code for randomness that cannot be used (Proposed)

The content of this amendment is Proposed. It extends the list "Reason code" of the amendment "byte layout of the log entry hash for release 0.1" and the amendment "four reason codes for refusals of release 0.1", and needs both.

- **Added.** 29 `random_error`: the core got no usable random bytes for a call of SA 4.5.1, because `getrandom` returned an error, for example for the nonce of a value seal (ADR 0013), or because a bound of the password draw was reached (ADR 0052, amendment of the same date). SA 4.12 classes the code as a refusal, and every refusal is logged, so it needs a number.
- **Event type.** The entry has the type of the refused request. Setup and the other root steps do not get this code: such a step stops, and its text is one of the refusals without a code in SA 4.12.
- **Backups and database pages.** Without random bytes, an operation that the core starts by itself, such as a snapshot or a change delta, fails and leaves nothing that counts as finished. SQLCipher draws the IV of each page itself, with `SecRandomCopyBytes` (ADR 0013); an error there is handled as a failed commit. The entry of a `random_error` refusal needs such an IV too. If it cannot be stored, the refusal is still given, and the entry waits in the memory buffer that SA 5.5 describes for a full disk. UNVERIFIED: whether SQLCipher reports a failed `SecRandomCopyBytes` as an error, and whether the `age` crate returns an error or panics when it gets no random bytes. The first is checked before the storage code is built and the second before the backup code, because a panic in the core would stop the vault for every agent.
- **Range.** A value outside 0 to 29 is refused with a typed error. As before, the range rests on the ADR 0017 amendment pending PRD OQ-169 for code 24.
- **Vectors.** One refusal entry with code 29. The refused value one past the last is then 30 and no longer 29, which entry 3 of the ADR 0016 amendment of 2026-12-24 on the canary item names; the ADR 0016 amendment of the same date as this one changes that entry.
- **Not changed.** Every published number, the layout and the constant shape of a refusal entry. No security claim changes: the code comes only after steps 1 to 7 of SA 4.4, so it does not tell a Never record from an empty place.

## Amendment (2026-12-28): a full disk, and what a request of unknown outcome is told (Proposed)

The owner decided on 2026-12-28 that a full disk does not stop the use of secrets that exist (PRD PD-166). This amendment says how, for 0.1, and answers PRD OQ-196. Its content is Proposed and stays so until `SA/S-23` has measured it. It completes rule 5 of the amendment of 2026-12-27 on the restore entry and the first entry of the log; the other text of that rule stands. A migration and a restore that lack space are not covered, and the two steps on `CURRENT` before the database is opened stay as two ADR 0059 amendments of 2026-12-27 have them: the one on a new recovery key (point 9) and the one on a restore whose commit cannot be made durable (rules 1 and 2).

**Context.** Every use needs a log entry before anything is released (INV-05), and an entry needs a few database pages. On a full disk a commit can fail, and rule 5 then fails closed until a restart or a `restore`. A disk that is full for a minute would stop every agent until somebody acts. And SA 5.5 answers `storage_error` ("did not perform it") after 5 seconds, also when the commit of a change is running and may still take effect.

**Decision.**

1. **Space for uses.** `data/` holds a file `use_reserve` of 64 MiB (a starting value, an estimate). It is filled with real blocks, not left sparse.
   - **Short of space.** Below the free-disk floor of ADR 0059 item 22, and as long as `use_reserve` is not whole, the core refuses every new write of an agent (`create_secret`, `set_value`, `edit_item`, `delete_item`, `restore_version`, an import; AC-77) and closes no log segment. Uses go on. Backups follow the ADR 0059 amendment on storage limits: the delta of each accepted change is still written, a full snapshot can be postponed. Refusals are logged as always while the volume has 64 MiB free or more (a starting value). Below that, and during the wait of point 2, they go to the memory buffer of SA 5.5 and are stored when that much is free again and the core serves. So refusals do not use up the space that `use_reserve` gives up. `kexat status` says how many refusals wait in the buffer and how many were dropped. This rule on refusals, with the note of the next point, waits for PRD OQ-204, because SEC section 11 says that every refusal is logged and names this buffer only for a locked vault.
   - **A note that refusals may be lost.** When a refusal goes to the buffer for lack of space, the core keeps one small file in `state/` with two times: of the first and of the latest such refusal. It is written like the other files there, and the latest time at most once an hour. No refusal and no use waits for writing or deleting it, and if either fails, nothing else changes. The file is deleted 30 days (a starting value) after the latest time. It goes earlier only when every refusal since it was made is stored: none was dropped, and no start found the file. As long as a refusal was dropped or a start found the file, `kexat status` shows one line: "Refused requests between <first> and about <latest> may be missing from the log, because the disk was nearly full." There is never more than one such line, and no reply to an agent carries it. A file that cannot be read or decoded changes no state; the line then says that the time is unknown, and the file is deleted 30 days after its last change on the disk.
   - **Taking from it.** Before a commit of a use, and before a try of point 2, the core looks at the free space of the volume. When less than 32 MiB is free, it shortens `use_reserve` by 1 MiB (both starting values). It does so before the disk is quite full, because freeing space on a full volume can fail too. If shortening fails, the core tries the commit all the same.
   - **Filling it again.** As soon as the volume has 1 GiB free (a starting value), the core fills `use_reserve` up. It accepts a new write only when the file is whole and the volume is above the floor. So new writes can stay refused for a short time after the volume is above the floor again. PRD AC-77 names only the floor; this short time is Proposed and waits for PRD OQ-201. If filling fails, new writes stay refused, uses go on, the warning stays, and the core tries again every minute. The same holds when the file is missing at a start.
   - **Two files, two purposes.** `use_reserve` never serves a restore or another step, and `reserve` never serves a use.
2. **When it is used up, the core waits.** The check after a commit that returned an error, and the check at a start, have three results:
   - **It passes.** The core returns to the state it had before: a vault that was `held` is `held` again, never `unlocked`. At a start the comparison of ADR 0017 follows first, as at every start. If a commit returns an error for lack of space again within one minute, the next check starts only after 5 seconds, so the core does not go back and forth without a pause.
   - **It finds a difference or a damaged page.** The core fails closed, as today, and does not try again.
   - **It ends with neither, because a file operation or SQLite returned an error.** If the volume had less than 2 GiB free before or after the try, the core waits: it closes its connections to the database and starts the whole check again after 5 seconds. Otherwise it fails closed, as today. The core measures the free space and does not go by the name of the error, because SQLite can report a full disk under a name other than `SQLITE_FULL`.
   - **Every other failure of an unlock,** for example a missing key file, a key that does not open the database, a failed SQLCipher runtime guard or a build that is too old, keeps its own state and reason and is not tried again. This comes before the result above it.
   - **While it waits,** the core is in the state `unlocking`, without the end after 60 seconds, and keeps in memory the one or two pairs that rule 6 of the ADR 0016 amendment of 2026-12-27 on the restore entry allows. It wipes the keys when it closes its connections and reads the key file again at each try. It answers every agent request with `storage_error`, reads included; a vault that was `held` keeps the answer `vault_locked` (ADR 0017). It serves `kexat status`, `kexat log` (which gives only the state and its reason), the copier's messages, `restore`, an update and a stop. An update and a stop end the wait; a restore ends it only when it commits, otherwise the core goes on waiting. No try runs during the write hold of a restore, and agents then get the same answers as in the wait. To the last snapshot of a restore (point 5 of the restore steps in ADR 0059), a vault that waits is not one that does not open: the restore opens it itself, with the whole check and, if the core holds any, the pairs in memory. If that ends for lack of space too, the restore stops and changes nothing, and the owner is told to free space first. Each try makes its entry in the crash-loop record (SA 5.7 rule 7) before it opens the database and takes it back when it ends in the wait, so a wait is no failed attempt and a try that ends the core still counts. If the entry cannot be written for lack of space, the earlier record must stay whole, and the core opens nothing and goes on waiting. The same holds for the first check of a start: the core then opens nothing and begins to wait. Taking an entry back can fail for lack of space as well; the core then does it before the next try and opens nothing until it is done. With 2 GiB or more free, a failure here fails closed, like any other error. If restarts come in between and the count of three is reached with less than 2 GiB free, this is a wait and not `degraded`: the core opens nothing until the oldest of the three entries is more than 10 minutes old, also when space comes back earlier, and then tries again. `kexat status` then adds that three tries to open the vault did not end properly and that this build may not be able to open it. This does not hold when the last entry carries the note that SQLCipher did not start, or when the record is damaged: both keep their own state (ADR 0035, amendment of 2026-12-26; ADR 0013). It is a case of the crash-loop counter: the pass criterion that service resumes within one minute stays as it is and is not measured on it.
   - **A root step whose commit returned an error** ends when the wait begins. It says that its result is not known and names `kexat status`, so it does not hold the owner connection during the wait.
3. **The warning.** Below the floor every reply of `kexat` carries the line on backups that PRD OQ-165 has for it. While `use_reserve` is not whole, the notice for the owner is open (PRD OQ-149), and `kexat status` says how much of `use_reserve` is left. While the core waits, `kexat status` shows state reason 14, "waiting for free disk space" (ADR 0060), the only reason that comes with `unlocking`. It then also says that freeing some space anywhere on this disk can end the wait and, when kept backup sets exist, that `delete-earlier-backups` can free more once the core serves again. It adds that a wait which goes on after space was freed can mean a fault of the disk.
4. **`storage_error` only when nothing happened.** The core gives this code only when it knows that nothing was released or sent and that no record was changed. A log entry alone does not count.
5. **In every other case it closes the connection without a reply.** `kexat` then says by itself that the result is unknown, as ADR 0060 has it for a connection that closes: the reply-withheld code for `http_request`, and `vault_unavailable` for every other call. No new code is needed.
6. **The 5 seconds end only a wait before the commit.** A request whose commit has not begun after 5 seconds is withdrawn for good and gets `storage_error`. A change whose commit has begun waits for its end. If that takes longer than the 10 seconds that `kexat` waits (SA 4.1), `kexat` says by itself that the result is unknown.

| Moment | Use of a secret | Change, create or import |
|---|---|---|
| The commit has not begun: 5 seconds have passed, a storage step before it failed (a failed draw of random bytes gives `random_error`), or another commit returned an error | `storage_error` | `storage_error` |
| The commit is running after 5 seconds | Withdrawn: `storage_error`, nothing is released | Waits for the end |
| Its own commit returned an error | `storage_error`, nothing is released | Closed: unknown |
| Its own commit succeeded, another one returned an error before the reply began, and nothing was handed to the courier | `storage_error`, nothing is released | Closed: unknown |
| Another commit returned an error while the reply was partly written | Closed: unknown | Closed: unknown |
| Another commit returned an error after the request was handed to the courier and before the reply began | Closed: unknown. The answer of the server is not passed on | Does not occur |

A repeated use that only raises a count (SA 5.5) needs a commit too and is a use in this table.

**What an agent does with "unknown".** The text of `vault_unavailable` in 0.1 says it: look for the record before creating it again, and read its version number before repeating another change; a delete can be repeated as it was (SA 4.12). An agent that ignores this can create a record twice. This is the price of point 5: the check finds out whether the change was stored, and the agent is not told, because the wait can last for hours and a client has to handle an unknown result after a crash in any case.

**Stated limits.**

- A program that keeps the free space below 64 MiB keeps refusals out of the stored log, also while uses go on (PRD OQ-204). The buffer holds 10,000 of them, the rest is only counted, and a restart loses all of it (SA 5.5). The note in `state/` tells the owner so, but it is no proof: a program that can write there can remove it, and on a full disk it may not get written. No use is hidden this way.
- `use_reserve` is a help and no guarantee. Space that it frees belongs to every program on the volume, and one that keeps writing can take it at once. A local snapshot of the volume, which Time Machine makes about every hour, can keep the freed blocks. The core then waits earlier (point 2). Nothing is released without its entry in any of these cases.
- How long uses go on depends on the disk and on the other programs. No text of Kexat names a number of days or uses. The sizes above are estimates until `SA/S-23` has measured them.

**Fallback, if `SA/S-23` shows that the file helps too little:** an own APFS volume for the database with a reserve, for which the `diskutil` manual names "an assured minimum capacity". It is not built now, because it changes setup, mounting at a start and uninstall. UNVERIFIED: whether FileVault protects such a volume, whether its reserve holds for the writes of SQLite on a full disk, and how it behaves with snapshots. The key file would stay where it is.

**Options considered.**

- Fail closed on every full disk, as rule 5 says, or serve nothing while space is missing: rejected by PD-166.
- Release a use without its entry while the disk is full: rejected, it breaks INV-05.
- Use the `reserve` file for uses too: rejected, because a restore on a full disk would then find it used up.
- Reserve room inside the database files: rejected as the first choice. SQLite overwrites its write-ahead log from the start after a checkpoint, but whether APFS then needs new blocks, above all with a snapshot, is UNVERIFIED.
- Wait whenever SQLite reports a full disk by name: rejected, because it misses the case in which the index file beside the database cannot grow (`SQLITE_IOERR_SHMSIZE`).
- Tell the agent afterwards whether its change was stored: rejected for 0.1, because it needs stored replies.

**Evidence.** Read at the source on 2026-12-28 unless another date is given.

- VERIFIED (2026-12-27): `SQLITE_FULL` and `SQLITE_IOERR_SHMSIZE` (https://sqlite.org/rescode.html); a WAL database is opened only when its `-shm` and `-wal` files exist or can be created, unless it is opened as immutable (https://sqlite.org/wal.html).
- VERIFIED: a checkpoint does not normally shorten the write-ahead log, SQLite overwrites it from the start (https://sqlite.org/wal.html); an APFS volume can have a reserve against "competition from other Volumes" (manual page of `diskutil`); Time Machine saves a local snapshot about every hour and keeps it for 24 hours (https://support.apple.com/en-us/102154).
- VERIFIED, how others do it: HashiCorp Vault refuses a request that it cannot log to at least one audit device (https://developer.hashicorp.com/vault/docs/audit). SQL Server can let audited actions fail while the audit cannot be written (`FAIL_OPERATION`) and can allocate the audit file in advance (`RESERVE_DISK_SPACE`) (https://learn.microsoft.com/en-us/sql/t-sql/statements/create-server-audit-transact-sql). Each CockroachDB node sets a file aside when it starts, by default the smaller of 1 GiB and 1 percent of the disk, which an operator can delete to get room to repair a full disk (https://www.cockroachlabs.com/docs/stable/cluster-setup-troubleshooting). Elasticsearch blocks writes when a disk is nearly full and lifts the block by itself (https://www.elastic.co/docs/troubleshoot/elasticsearch/fix-watermark-errors).
- UNVERIFIED until `SA/S-23` has run: which errors a full APFS volume gives at a commit, a close, a reopen and a start; that shortening `use_reserve` frees space there, with and without a snapshot; how much one use needs; whether free space reads below 2 GiB on every full volume; whether SQLCipher still answers `cipher_status` there, because no answer counts as a damaged database (ADR 0013); that a try and its 5 seconds together stay under one minute.

**Tests.**

- The volume fills up while uses go on: saves are refused below the floor, uses go on, `use_reserve` shrinks by 1 MiB at a time, the notice opens, and every released use has its entry.
- `use_reserve` is used up: the core waits and releases nothing. Space returns: the core serves again without a restart and within one minute, fills the file up, and only then accepts a save. Filling fails: saves stay refused and uses go on. The volume stays between 1 GiB and the floor: the file is whole again and saves stay refused.
- Below the floor, with 64 MiB or more free: a change that was accepted before still gets its delta, and a refusal is in the log.
- A missing key file and a failed runtime guard with less than 2 GiB free: each shows its own reason, and nothing is tried again.
- A `restore` that the space check or the owner stops during the wait: the core goes on waiting and serves again when space returns. Three restarts within 10 minutes, each between two tries: no crash loop is reported. Three tries within 10 minutes that end the core, with 2 GiB or more free: the crash loop is reported. No space for the entry of a try, also at the first check of a start: the database is not opened.
- Another program takes each freed MiB at once: the core waits, and no use is released without its entry.
- `use_reserve` is missing at a start, with space and without. `reserve` is unchanged after each case here, and `use_reserve` after a restore on a full disk.
- During the wait of a vault that was not `held`: every agent call gets `storage_error`; `kexat status` shows reason 14; `restore`, an update and a stop work.
- A difference and a damaged page on a full disk: the core fails closed at once and never tries again. An older file is put in place during the wait: the pair in memory refuses it.
- An error with 2 GiB or more free before and after the try: the core fails closed. `SQLITE_IOERR_SHMSIZE` with less free: the core waits.
- One case for each cell of the table. No case answers `storage_error` when a record was changed or something was sent.
- Ten tries in one start leave the crash-loop record unchanged.
- A `held` vault: a refusal entry fails on a full disk, and space returns. The vault is `held` again, and agents get `vault_locked` the whole time. At a start on a full disk with a newer backup name in copy 1: the vault ends in `held`.
- An `http_request` whose answer the courier has delivered, when another commit fails before the reply begins: closed, never `storage_error`.
- An agent sends refused saves with less than 64 MiB free: `use_reserve` does not shrink, and the refusals are stored when there is space again, and the note is gone. The same with a restart before that, and with more than 10,000 refusals: `kexat status` shows the line, once. After that a second period whose refusals are all stored: the line stays, for 30 days after the latest time. The note cannot be written or deleted: refusals and uses go on without a delay. A damaged note: the vault serves, the line says that the time is unknown, and it goes after 30 days.
- The entry of a try fits and taking it back fails, with three restarts in 10 minutes: the core waits, `kexat status` names the three tries, and the core tries again after 10 minutes, also when space comes back before that. The same with 2 GiB or more free is a crash loop. With a last entry that says that SQLCipher did not start, or with a damaged record, the state is the one of ADR 0035 and ADR 0013, however full the disk is.
- A restore confirmed during the wait, after space came back: it makes its last snapshot. With no space: it stops and changes nothing.
- `delete-earlier-backups` whose commit fails: the step ends, says that the result is unknown, and `kexat status` answers.

**Dependents.** SA 4.12, 5.3, 5.4, 5.5, 5.7, 7.1, 8 and 14, TM T-084, SEC 4.6, ADR 0016 and ADR 0059 (which named the question open), ADR 0017 and ADR 0035 (exits of a failed open, crash-loop counter), ADR 0060 (state reason), IMPLEMENTATION_PLAN (`SA/S-23`, the files outside the database), TESTING_STRATEGY 7.4, PRD PD-166, OQ-196 and OQ-204. For 0.2 the full-disk row of SA 8 releases `reserve` at the first error; in 0.1 it stays for a restore and for the exceptions that these two ADR 0059 amendments name.

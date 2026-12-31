# ADR 0014: Audit log: hash chain, fixed-length refusals, aggregation, group commit, immutable segments

## Status

Accepted 2026-12-07 (decision panel F5); aggregation reading of FR-31 accepted 2026-12-07 (PD-36). Pending spike F5/SP-3. Amended 2026-12-07 (REL-05, REL-06, REL-12, REL-18; PD-36, PD-37; see Amendments). Amended 2026-12-09 (PD-50, PD-53, see Amendment): no hourly log-delta files. Amended 2026-12-22 (see Amendment; its content is Proposed): byte layout of the log entry hash for release 0.1. Amended 2026-12-22 (see Amendment, older ADRs read for release 0.1; Proposed, pending PRD OQ-151 and, for each part that rests on another pending amendment, the acceptance of that amendment): the 0.1 merge rule, no separate clearing of closed segments, and where the owner reads the log. Amended 2026-12-22 (see Amendment, event type 32 is a policy change; Proposed, pending PRD OQ-166): the write-limit and backup-place entry moves the anchor MAC. Amended 2026-12-22 (see Amendment, four reason codes, two of them for ADR 0060; its content is Proposed): the refusals `private_address`, `owner_channel_busy`, `remote_session` and `clock_error` get reason codes 25 to 28. Amended 2026-12-24 (see Amendment, a raised floor and a flagged gap in the log; accepted 2026-12-24 by the CTO session, PRD PD-146): for 0.1 each raise of a stored floor writes a log entry that counts as a policy change, and the log is verified across a gap that a restore flagged; the byte layout of 2026-12-22 stays Proposed. Amended 2026-12-27 (see Amendment, the restore entry and the first entry of the log; Proposed): for 0.1 the entry of a restore is a policy change and the last one that the restore writes before its commit, the first entry of a log has sequence number 1 and a previous hash of 32 zero bytes, and the first entry of a segment is checked against the segment before it or, when the trust anchors list none before it, against these two values. Amended 2026-12-27 (see Amendment, the log entry of a new recovery key; Proposed, pending PRD OQ-195): event type 41, a policy change, and event type 42, the confirmed deletion of an earlier backup set. Amended 2026-12-27 (see Amendment, a reason code for randomness that cannot be used; Proposed): the refusal `random_error` gets reason code 29. Amended 2026-12-28 (see Amendment, the log entry of a leftover that the owner deletes; Proposed): event type 45. Amended 2026-12-28 (see Amendment, when a segment file is written; Proposed): a segment file can be written again in the same epoch. Amended 2026-12-30 (see the note in the amendment on the log entry of a leftover; Proposed): the event types 43 and 44 are assigned to nothing. Amended 2026-12-30 (see the note under Verification in the byte-layout amendment of 2026-12-22; Proposed): the encoder and the verifier of a log entry share one check, which refuses sequence number 0 and says for each event type which fields are filled or empty and whether entries merge. Note 2026-12-30 (Proposed; amendment of 2026-12-22, the place of an entry): of the host, an entry is checked for UTF-8 and its cap only. Notes 2026-12-31 (Proposed): an entry gets time 0 when the clock gives none, and the class of an event type is fixed with the layout version.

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
- **Sequence number.** IMPLEMENTATION_PLAN 6.1 requires it to be strictly increasing. Proposed: it starts at 1 and rises by exactly 1, so the log count equals the sequence number of the newest entry. It orders the log; the time does not, because merged entries and entries held while the disk is full are appended later (SA 5.5) and the wall clock can be set back. *Note (2026-12-31, Proposed):* when the wall clock cannot be read or shows a time before 1970, the time of the entry is 0, and a display shows it as unknown. The entry is written all the same, a refusal with `clock_error` included. Test: with a clock that gives an error, and with one that shows 1969, a refusal is written with the time 0, alone and merged with a second one, the chain verifies, and the display says that the time is unknown.
- **Segments.** The head hash of a closed segment is the entry hash of its last entry. The first entry of the next segment carries that same value as its previous hash, so the chain runs across segments with no extra field. The vault id is not an input either: every vault starts from the same first value, and the vault id stands beside the log head in the manifest and in the backup name tag (SA 5.4). In the same way the log head of a backup is the entry hash of the newest entry that it holds.

#### 3. Constant-shape fields

Fields 10 to 13 depend on the outcome of a request. For example, a refusal for a Never secret has an item, and a refusal for an empty place has none. This ADR and SA 5.5 therefore require one width whatever the outcome (PD-10), and rule 17 applies that to every entry. Fields 6, 7, 8 and 18 can vary in length, but only with who called and what the caller sent, never with the outcome. The writer fills them in the same way for every outcome.

- **Version: a number, not an identifier (proposed project choice).** SA 5.1 gives an item version both. A number is unique within its item (IMPLEMENTATION_PLAN 6.1), so fields 10 and 11 together name one version, and a person can read it. Version numbers start at 1. A version number with an empty item is refused.
- **Place: 265 bytes, a host part and a port (proposed project choice).** Rule 17 asks for the decoder cap plus 4 bytes, and names a host of up to 253 bytes (SA 9.3), which gives a host part of 257 bytes. SA 5.1 records the place of an API key as an exact host and port, and the policy digest gives every place a port (amendment of ADR 0016 of 2026-12-22, Decision 4). The port follows the host part as a u64 from 1 to 65,535, because rule 6 names ports and rule 5 allows no decimal text of a number. The host is the stored host, byte for byte (rule 11). Port 0 with a host, a port with an empty host, and a port over 65,535 are refused. *Note (2026-12-30, Proposed):* of the host text, the encoder and the verifier check that it is valid UTF-8 of at most 253 bytes, and nothing more. Whether it is a host that Kexat would store is decided where a host is saved (ADR 0059, amendment of 2026-12-28 on website names). That rule can change in a later release, and an entry written before the change must still verify, because a log that fails its check keeps the vault closed. A vector holds it: an entry with a host in capital letters passes. The host can therefore hold control and bidi characters, so every display escapes both, as it does for text from an agent (SA 5.5). Without the port, two ports on one host would look the same in the log. If maintainers prefer the host alone, the width is 257 and the input is at least 392 and at most 2,556 bytes.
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

*Note (2026-12-30, Proposed): one set of refusals for the encoder and the verifier.* Both run the same check of an entry, the encoder before it builds the input, so an entry that the core wrote always passes the verifier. The check covers the widths, caps and values that the tables and items 3 and 4 above give for a single field, and these rules:

- the sequence number is 1 to the largest u64; *Note (2026-12-31, Proposed):* and at most the cap of a stored counter (ADR 0016, note of the same date, 2^63 minus 1);
- the reason code is not 24. Its meaning, `vault_locked`, rests on the ADR 0017 amendment that waits for PRD OQ-169, and a code with no settled meaning is refused like one outside the range. When that amendment is accepted, 24 is valid again and this point ends. The layout and its label stay as they are, because no entry with 24 can exist before;
- a version number other than 0 needs an item other than the empty case, and the host and the port of the place are both present or both empty;
- with a count of 1, the time, the first time and the last time are equal; with a higher count, the time equals the first time;
- a program label that is present has 1 to 1,024 bytes, in every type;
- an entry of types 1 to 21, 39 and 40 with a count of 1 has a program label, because it stands for a request of one caller;
- the fields of an entry fit its event type by this table. For the three actor fields, "filled" means present and "empty" means absent. For the four constant-shape fields, "empty" means the empty case and "filled" any other value. For the agent text, "empty" means length 0. A field or count that a row does not name is not checked against the type.

| Event types | Filled | Empty | Count |
|---|---|---|---|
| 1 to 4, uses | Item, version; for type 1 also the place | | Any |
| 5 to 10, changes of a record | Item, version | | 1 |
| 11 to 21, refusals | Program label, reason | | Any |
| 24, further refusals | Program label, reason | Start time, audit session id, item, version, place, agent text | Any |
| 25 and 26, counted rows | | All three actor fields, item, version, place, reason, agent text | Any |
| 39, repeated delete | Item, version | | Any |
| 40, import rows compared | | Item, version, place, reason | Any |
| 41, 42 and 45, steps of the owner | | All three actor fields, item, version, place, reason, agent text | 1 |
| Every other type | | | 1 |

The version of types 5 to 10 and 39 is the current version number of the record after the action. When the core cannot read which program a caller is, or reads an empty text, the label is the fixed text `unknown program`, so a caller always has one; a program path begins with `/` and is never equal to it. The counts follow SA 5.5 and, for types 39 and 40, ADR 0059: uses, refusals, the counted rows, repeated deletes and import comparisons merge, and changes and owner actions never do. A refusal that is logged and for which SA 4.12 lists no code yet, such as the one for a wrong import set hash, gets its reason code before it is built.

What the table does not check depends on the event and binds the writer only: for example whether a refused request named an item, whether the callers of a merged entry differed, and whether the core found a start time. Of the refusals of rule 16 on an empty item, version or reason, these and no others run against the writer only: the item and the version in types 11 to 23 and 27 to 38, and the reason in types 1 to 10, 22, 23 and 27 to 39.

*Note (2026-12-30, Proposed): a pending row is checked too.* The input of a merged entry is built only when its pending row is sealed, but the use that the row counts is released once the row is committed (SA 5.5). The core therefore runs the same check on a pending row before every commit of it. Only the previous hash and the sequence number are left out, because a pending row has neither before it is sealed. So no released use can wait on a row that never seals. A row that fails is not committed. A use or a change then ends as when the log cannot be written (SA 5.5): the answer is `storage_error`, and nothing is released or changed. A refusal keeps the answer that it had, as on a full disk (SA section 8), so the answer never depends on the content of the row; the refusal is counted as dropped, in the entry of type 26, which then also stands for these. The diagnostic log names the rule that failed and no value of a field. The other requests of the same batch go on, because the check runs before the row joins the batch. The core caps and checks what a caller sends before it makes a row, so a row that fails shows a mistake of the core.

The check finds mistakes of the writer. It is no protection against a changed log: whoever can write the log and compute the chain again can also write entries that pass. What the log proves and does not prove stays as SA 5.5 and SEC 5.8 say. For the event types above, the check is fixed with layout version 1: a later rule about their content comes with a new layout version, so that no update can make an older log fail. A new event type brings its own row, and a new reason code only widens the range of field 13; neither needs a new layout version. *Note (2026-12-31, Proposed):* whether an event type counts as a policy change is fixed with layout version 1 in the same way. A change of it needs a new layout version, because the anchor check looks for the latest policy change in the log (ADR 0016), and an old log would fail it. Test: a table in the code lists every event type of version 1 with its class, and a changed class fails against a fixed copy of that table.

### Test vectors needed

None is written here. They wait for M1 and belong to spike F5/SP-10.

- Input bytes and hash for: the first entry, a second entry that chains to it, a refusal with an empty item, version and place and a non-zero reason code, a refusal with all four constant-shape fields filled, a merged entry, and the first entry of a new segment.
- The two refusals above have inputs of the same length.
- Two entries whose program label and agent text together hold the same characters, split at a different point, give different inputs.
- The rule 17 cases: a place and the same place followed by 0x00 give different bytes; a host of 253 bytes is accepted and one of 254 is refused; port 0 with a host, a port with an empty host and port 65,536 are refused; an all-zero item id, a version number 0 and a reason code 0 are refused where they are not the empty case.
- Refusal cases: layout versions 0 and 2, a presence byte 0x02, a length prefix one byte short and one byte long, invalid UTF-8, a program label and an agent text one byte over their caps, a count of 0, a non-zero approval reference, event types 0 and one past the last, a reason code one past the last, an audit session id of 4,294,967,296, and a version number with an empty item.
- Chain checks: a changed previous hash, a sequence number that repeats or skips one, and, after a gap that a restore flagged, a first entry with the right head hash and sequence number, which passes, and one with either of them wrong, which fails.
- *Note (2026-12-30, Proposed).* For the note of the same date under Verification, one refusal by the encoder and by the verifier for each rule of its list and for each cell of its table, once for each event type and each field that the cell covers. So a field that has to be filled is empty once, a field that has to be empty is filled once, and each type with the count 1 has the count 2 once. With a count of 1, the first time differs from the time once and the last time once. These pass: one entry of each type; an entry with the count 2 of each type that allows it; an entry with the count 2 and no program label of types 1 to 4, 39 and 40; and an entry with the count 2 whose last time is before its first time.
- *Note (2026-12-30, Proposed).* A rule with two conditions has a refusal for each of them. An entry with the count 2 whose time differs from its first time is refused. A version number with an empty item, a host without a port and a port without a host are three refusals. One test that is not a vector: a pending row that breaks a rule is not committed, once for a use and once for a refusal. The use gets `storage_error` and releases nothing. Once for a change too: it gets `storage_error`, and the stored records stay as they were. The refusal gives the same answer as with a sound row, and the count of dropped refusals rises by one. Another request of the same batch is served.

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

## Amendment (2026-12-28): the log entry of a leftover that the owner deletes (Proposed)

**Status of this amendment: Proposed.** It is accepted only with the ADR 0059 amendment of 2026-12-27 on a restore whose commit cannot be made durable and applies to release 0.1. It adds one row to the event types and changes no byte layout.

| Value | Event type | Policy change | Source |
|---|---|---|---|
| 45 | Deletion of leftovers of a restore, a setup or a step for a new recovery key confirmed by the owner | No | ADR 0059, amendment of 2026-12-27 on a restore whose commit cannot be made durable, number 3 of the list in rule 3 |

One entry covers all files that the owner confirmed together, and it is committed before the first one goes. Like type 42 it has no caller, record, version, place or agent text. It is a type of its own, because type 42 stands for a kept set with its mark, and here there is neither.

*Note (2026-12-30, Proposed).* The event types 43 and 44 are assigned to nothing. A verifier refuses them like every value outside the table. The vectors of the byte-layout amendment of 2026-12-22 gain one entry for each of the types 39 to 42 and 45, and the refusal of 43, 44 and 46, which is the one past the last. If the amendment that adds one of these types is rejected, that type is refused too and has no entry.

## Amendment (2026-12-28): when a segment file is written (Proposed)

**Status of this amendment: Proposed.** The words "written once as their own backup files" and "backed up once each" no longer hold as written: the ADR 0015 amendment of 2026-12-26 on the segment files says when a segment file is written, and that it can be written again in the same epoch.

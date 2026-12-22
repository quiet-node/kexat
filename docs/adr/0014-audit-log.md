# ADR 0014: Audit log: hash chain, fixed-length refusals, aggregation, group commit, immutable segments

## Status

Accepted 2026-12-07 (decision panel F5); aggregation reading of FR-31 accepted 2026-12-07 (PD-36). Pending spike F5/SP-3. Amended 2026-12-07 (REL-05, REL-06, REL-12, REL-18; PD-36, PD-37; see Amendments). Amended 2026-12-09 (PD-50, PD-53, see Amendment): no hourly log-delta files. Amended 2026-12-22 (see Amendment; its content is Proposed): byte layout of the log entry hash for release 0.1.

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

It waits for maintainers to accept it and for the internal cryptography review of ADR 0042. Until then the text above stands. It fixes the bytes that enter SHA-256, which this ADR already names, and adds no primitive, mode or construction (AGENTS.md section 3 rule 1).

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
| 12 | Place; empty case length 0 | Constant shape: u32 length, UTF-8, then zero bytes to the width (11, 17) | 263 bytes, text at most 259 |
| 13 | Reason code; empty case 0 | Constant shape: u8 (6, 17) | 1 byte |
| 14 | Aggregation count, at least 1 | u64 (6) | 8 bytes |
| 15 | First time | u64 Unix seconds (12) | 8 bytes |
| 16 | Last time | u64 Unix seconds (12) | 8 bytes |
| 17 | Approval reference, reserved in 0.1 | 16 zero bytes (8) | 16 bytes |
| 18 | Agent text, untrusted | u32 length, then UTF-8 (7, 11) | 4 bytes plus at most 1,120 |

**The entry hash is not an input.** It is the output. It is stored beside the fields and becomes field 2 of the next entry.

The input is at least 398 bytes and at most 2,562 bytes. The section "Security and operational implications" above says "length-prefixed fields"; under rule 8 only the variable-length fields 6 and 18 carry a prefix, and the place holds its length inside its width.

#### 2. The chain

- **Order of the first fields.** The previous hash follows the label directly, as that section writes it. The layout version comes next, at a fixed offset, so a reader knows the version before it reads any field that depends on it.
- **Layout version (proposed project choice).** SA 5.7 says that every format carries a version, but its list does not name the log entry, and no record forbids one. The label is not stored in a row, so the version stored with the row tells a verifier which layout to rebuild. The alternative is no version byte and a new label for each layout. In 0.1 any value other than 1 is refused with a typed error. Rule 4 says that the label fixes the layout, so the amendment that adds a second layout also says whether it takes a new label.
- **First entry (proposed project choice; no record gives it).** The previous hash of the first entry of a vault is 32 zero bytes. A zero value is used only with sequence number 1. A restore continues the log (SA 6.14 step 5), so it starts no second chain.
- **Sequence number.** IMPLEMENTATION_PLAN 6.1 requires it to be strictly increasing. Proposed: it starts at 1 and rises by exactly 1, so the log count equals the sequence number of the newest entry. It orders the log; the time does not, because entries held while locked are appended later (SA 5.5) and the wall clock can be set back.
- **Segments.** The head hash of a closed segment is the entry hash of its last entry. The first entry of the next segment carries that same value as its previous hash, so the chain runs across segments with no extra field. In the same way the log head of a backup is the entry hash of the newest entry that it holds.

#### 3. Constant-shape fields

Fields 10 to 13 depend on the outcome of a request. For example, a refusal for a Never secret has an item, and a refusal for an empty place has none. This ADR and SA 5.5 therefore require one width whatever the outcome (PD-10), and rule 17 applies that to every entry. Fields 6, 7, 8 and 18 can vary in length, but only with who called and what the caller sent, never with the outcome. The writer fills them in the same way for every outcome.

- **Version: a number, not an identifier (proposed project choice).** SA 5.1 gives an item version both. A number is unique within its item (IMPLEMENTATION_PLAN 6.1), so fields 10 and 11 together name one version, and a person can read it. Version numbers start at 1. A version number with an empty item is refused.
- **Place: 263 bytes (proposed project choice).** Rule 17 asks for the decoder cap plus 4 bytes, and names a host of up to 253 bytes (SA 9.3), which gives 257. SA 5.1 records the place of an API key as an exact host and port. The place text of an API key is therefore the stored host, a colon and the port in decimal with no leading zero, for example `api.example.com:443`, and the port is always written. That is at most 253 + 1 + 5 = 259 bytes, and 263 with the length. A website place is the stored host alone. With 257 bytes the entry could hold only the host, and two ports on one host would look the same in the log. If maintainers prefer the host alone, the width is 257 and nothing else changes.
- **Refusals of the encoder.** A place over 259 bytes, an all-zero item id where an item exists, a version number 0 where a version exists and a reason code 0 where a reason exists are refused with a typed error. Nothing is truncated. A place that the input decoder refused never reaches the log; that entry has the empty place.

#### 4. The other fields

- **Actor.** The records name one field, "actor", and state its content elsewhere: the agent program and the time it started (PRD AC-25), as Kexat found them and not as the agent claims (PRD AC-40), and the audit session id (ADR 0030, ADR 0059 item 10). The field lists of SA 5.1 and IMPLEMENTATION_PLAN 6.1 do not name the audit session id. It is included here because ADR 0030 says that it is always logged, and a value outside the hash would not be covered by the chain. An entry with no caller, such as one that the core writes about itself, has all three absent.
- **Program label cap: 1,024 bytes (proposed project choice).** It equals `PATH_MAX` in the macOS SDK, so a program path fits. The label is made valid UTF-8 and brought within the cap once, when the core records the caller, and the log takes the recorded value (rule 11). An unusual program name can then never cause an entry to be refused.
- **Audit session id.** macOS defines it as a signed 32-bit type. It enters as the same 32 bits read as unsigned and widened to u64.
- **Event type and reason code.** The two code tables are published in the format document under `docs/format/` (rule 14), which does not exist yet. The kinds of event are those of PRD AC-25 and the reasons are the vocabulary of SA 4.12, as far as 0.1 has them. No record gives any of them a number, and none is assigned here. Proposed: 0 is never assigned in either table, and a published number is never reused. The records have no field for the request kind, although it is part of the refusal aggregation key, so the event-type table gives each request kind that must be told apart its own code.
- **Count and times.** Proposed: an entry for one event has count 1 and its first time, last time and time are equal. A merged entry has the count and times of its window, and its time equals its first time. A count of 0 is refused. No check requires the last time to be later than the first, because the wall clock can be set back.
- **Merged entries with more than one caller.** ADR 0059 item 22 merges uses across the vault without the session, so one entry can stand for several programs. Proposed: such an entry has an absent value in each actor field in which its callers differ, so the log does not credit all the uses to one of them.
- **Approval reference.** 0.1 has no approvals (ADR 0059 item 3). The field is a reserved constant of 16 zero bytes, and any other value is refused. It is not an absence marker in the sense of rule 9, because no 0.1 entry can have an approval. The alternative under rule 9 is one presence byte 0x00. The fixed width is recommended because the length then cannot depend on an approval once 0.2 has them. 0.2 sets the encoding of a real reference in its own layout version.
- **Agent text cap: 1,120 bytes (proposed project choice).** This ADR says "length-capped" and gives no number. SA 4.5 allows at most 280 characters for the reason text of `request_access`, and a character takes at most 4 bytes in UTF-8. The input decoder applies the cap, so the log never shortens the text. An entry with no agent text has length 0. The text is hashed as stored; escaping happens on display only.

#### 5. Verification

The verifier rebuilds the input from the stored fields, computes SHA-256 and compares it with the stored entry hash. It also checks that field 2 equals the entry hash of the entry before, and that the sequence number is one higher. A stored field that breaks a rule above, including a non-zero byte in the place after its text, fails the check with a typed error. When the checks run stays as SA 5.5 sets it.

### Test vectors needed

None is written here. They wait for M1 and belong to spike F5/SP-10.

- Input bytes and hash for: the first entry, a second entry that chains to it, a refusal with all four constant-shape fields empty, a refusal with all four filled, a merged entry, and the first entry of a new segment.
- The two refusals above have inputs of the same length.
- Two entries whose program label and agent text together hold the same characters, split at a different point, give different inputs.
- The rule 17 cases: a place and the same place followed by 0x00 give different bytes; a place of 259 bytes is accepted and one of 260 is refused; an all-zero item id, a version number 0 and a reason code 0 are refused where they are not the empty case.
- Refusal cases: layout versions 0 and 2, a presence byte 0x02, a length prefix one byte short and one byte long, invalid UTF-8, a program label and an agent text one byte over their caps, a count of 0, and a non-zero approval reference.

### Evidence

- **SHA-256.** RFC 6234 defines SHA-256 for a message of any length below 2^64 bits, with a 256-bit digest. VERIFIED, https://www.rfc-editor.org/rfc/rfc6234.txt , 2026-12-22.
- **Host name length.** RFC 1035 section 3.1 restricts a domain name to 255 octets, counting the label octets and the label length octets. The 253 characters of the written form follow from it: the first length octet and the final zero octet are not written, and each other length octet is written as a dot. VERIFIED, https://www.rfc-editor.org/rfc/rfc1035.txt , 2026-12-22.
- **UTF-8.** RFC 3629 section 3 encodes a character in 1 to 4 octets. VERIFIED, https://www.rfc-editor.org/rfc/rfc3629.txt , 2026-12-22.
- **macOS types.** `PATH_MAX` is 1024 (`sys/syslimits.h`), and `au_asid_t` is a `pid_t` (`bsm/audit.h`). VERIFIED in the macOS SDK headers of the Command Line Tools on the project's Mac, 2026-12-22.
- **UNVERIFIED.** That the core can read the audit session id from the socket peer (F1/SP-16, in 0.2; ADR 0059 item 10). If it cannot, field 8 is absent.
- **UNVERIFIED.** That entries stay near the 500 bytes that SA 9.3 assumes. With the entry hash and without the label, a row with every actor field present and no agent text holds 437 bytes plus the program label. F5/SP-3 measures it.

### Consequences

- **At acceptance, in the same change or linked ones (AGENTS.md section 5 step 5):** SA 5.1 and IMPLEMENTATION_PLAN 6.1 (the actor content, the layout version and the version number), SA 5.5 (a reference to this layout), SA 5.7 and IMPLEMENTATION_PLAN 6.2 (the log entry joins the versioned formats), SA 9.3 (the place width), F5/SP-10 (the vectors), and the format document with its two code tables. The layout depends on the ADR 0016 amendment of 2026-12-13, so it is accepted with that amendment or after it.
- **No new label.** `log-entry/v1` keeps its one use.
- **No migration.** Nothing has been built, so no entry exists under an earlier reading.
- **No security claim changes.** This amendment adds none to SEC 11 and weakens no guard.

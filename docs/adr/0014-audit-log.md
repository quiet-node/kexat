# ADR 0014: Audit log: hash chain, fixed-length refusals, aggregation, group commit, immutable segments

## Status

Accepted 2026-12-07 (decision panel F5); aggregation reading of FR-31 accepted 2026-12-07 (PD-36). Pending spike F5/SP-3. Amended 2026-12-07 (REL-05, REL-06, REL-12, REL-18; PD-36, PD-37; see Amendments). Amended 2026-12-09 (PD-50, PD-53, see Amendment): no hourly log-delta files.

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

# ADR 0038: Log volume controls: use-rate token buckets, counted entries and hourly log-delta files

## Status

Accepted 2026-12-07 (design review REL-05, REL-06). Aggregation of successful uses: accepted 2026-12-07 (PD-36). Log-delta reading of PD-18: accepted 2026-12-07 (PD-37). Numbers are provisional constants pending spike F5/SP-3 (DP-6). Amended 2026-12-07 (DP-6, DP-10; PD-36, PD-37; see Amendments). Amended 2026-12-09 (PD-53, see Amendment): hourly log-delta files dropped. Amended 2026-12-22 (see Amendment, older ADRs read for release 0.1; Proposed, pending PRD OQ-151 and, for each part that rests on another pending amendment, the acceptance of that amendment): the 0.1 merge rule, the backup cadence and where the log size is shown.

## Date

2026-12-07

## Context and problem

Successful uses were never limited or aggregated, so one agent in a retry loop issuing 20 Free requests a second writes about 1.7 million log entries a day, fills the disk and makes Kexat refuse every use (REL-05). Separately, every hour with any log activity triggered a full encrypted snapshot of 15 to 45 MiB, which uploads 11 to 32 GiB a month in normal use and exhausts consumer cloud quotas within weeks (REL-06). ADR 0014 already aggregates identical refusals; ADR 0028 limits agent writes; neither bounds uses or backup volume.

## Requirements and constraints

- FR-31, PD-18, FR-35, INV-05 (log before a value or signature is released), INV-06 (no silent drop), FR-19 (alerts only at the cut-off), A-17; REL-05, REL-06 (high), REL-12 (medium).

## Options considered

1. **Use-rate token buckets derived from a daily log budget, counted entries for identical successful uses per minute, and hourly log-delta files with full snapshots only on state changes (chosen).**
2. **Rate limits only:** bounds growth but logs every honest burst in full.
3. **Keep hourly full snapshots and require a paid cloud tier:** pushes cost and upload volume onto every owner.

## Trade-off analysis

A budget-derived cap turns "the log can grow without limit" into a computed worst case (about 216 MB a day at 500 bytes an entry) while never throttling honest use of thousands of uses a day. Counted entries keep the truth as a count with first and last times; the first use in each window is still logged before it happens. Log-delta files carry only new entries, so upload volume follows log volume instead of database size.

## Security and operational implications

- Check-order step 2 (SA 4.4) applies token buckets to uses: starting values vault-wide refill 5 a second with a burst of 200, and per session refill 2 a second with a burst of 100, answered with `rate_limited`. Numbers are confirmed or changed by F5/SP-3.
- Identical successful uses (same session, same secret, same place, same outcome class) within one minute are recorded as one entry with a count and first and last times; the first use of each window is logged before the act with full fsync (pending OQ-38).
- Proposed by the architecture, not by a design-review ruling (SA-D13, REL-12, medium): a vault-wide budget for distinct refusal rows applies beyond the per-connection limit; past it, refusals still answer correctly and increment one counter per reported program and reason class per window, with no target in the key, so the budget adds no Never oracle (SA-D13, REL-12).
- Past a configured local log size (starting 2 GiB) Kexat shows a Kexat-window notice; no entry is deleted silently.
- Backups: a full snapshot only after a change to items, versions, places or settings, coalesced; log-only entries go out hourly as an encrypted log-delta file to the same recipient. Restore applies the newest snapshot plus its deltas; retention counts deltas as part of the snapshot they extend (pending OQ-39). Up to about an hour of log entries can still be lost with the Mac (PD-37).

## Evidence

- Design review concerns REL-05, REL-06, REL-12, REL-18 (plain ids; open concerns in [RISK_REGISTER](../architecture/RISK_REGISTER.md)); [SYSTEM_ARCHITECTURE SA-D13, 4.4, 5.4, 5.5](../architecture/SYSTEM_ARCHITECTURE.md); [ADR 0014](0014-audit-log.md); [ADR 0015](0015-backup-age-courier.md); [ADR 0028](0028-agent-write-limits.md); [PRD OQ-38, OQ-39](../product/PRD.md).
- iCloud free tier 5 GB: VERIFIED for F5 RT-1 (2026-12-07). Whether replaced or deleted cloud files keep counting toward quota is UNVERIFIED (F5/SP-5).

## Decision

Bound uses with budget-derived token buckets, record identical successful uses per minute as counted entries, cap distinct refusal rows vault-wide (proposed, REL-12), and back up log-only growth as hourly encrypted log-delta files with full snapshots only on state changes.

## Consequences and accepted compromises

- A runaway agent is throttled with `rate_limited` instead of filling the disk.
- The log shows counts rather than one row per repeated use (reading of FR-31, OQ-38).
- Restore needs a snapshot plus its deltas, which adds restore steps and test cases.

## Revisit conditions

- PD-36 (counted use entries, formerly OQ-38) or PD-37 (log-delta files, formerly OQ-39) is reversed.
- F5/SP-3 measurements show the budget or entry size assumptions are wrong.

## Amendment (2026-12-07): provisional numbers and change deltas (DP-6, DP-10)

Rulings on the blueprint decision points (2026-12-07).

- **DP-6.** The use-rate bucket numbers and the refusal-row budget are provisional constants; final values after F5/SP-3.
- **DP-10.** Besides the hourly log-delta files, agent-caused item changes are captured in encrypted change delta files within 60 seconds, and full snapshots are written at most daily and on owner changes (ADR 0015 amendment, SA 5.4, 9.3). Final cadence after F5/SP-3.

## Amendment (2026-12-07, PD-36, PD-37)

On 2026-12-07 PRD OQ-38 and OQ-39 (the backup-promise question, since closed) were decided as PD-36 and PD-37. Counted log entries are PRD PD-36 (reading of FR-31): identical refusals within 60 seconds, and identical successful uses by the same session, of the same secret, at the same place, within one minute, may each be one entry with a count; the first use is always logged before it happens; use-rate limits apply in any case. Log-delta files are PRD PD-37 (reading of PD-18 and FR-35), including that up to about an hour of log entries can be lost with the Mac. "Pending OQ-38" and "pending OQ-39" in the implications and "reading of FR-31, OQ-38" in the consequences now read as decided by PD-36 and PD-37. The numbers stay provisional constants until spike F5/SP-3 (DP-6).

## Amendment (2026-12-09, PD-53)

PRD PD-53 cuts the backup design (ADR 0015 amendment). There are no separate hourly log-delta files: backups are one snapshot written after changes plus the last 30 daily copies. The backup half of the Decision ("back up log-only growth as hourly encrypted log-delta files with full snapshots only on state changes"), the restore rule for snapshots plus deltas and the consequence about extra restore steps no longer apply, and the agent-caused change delta files of the DP-10 amendment above stay as designed until SA 5.4 settles them with the PD-53 cadence (ADR 0015 amendment). The statement that up to about an hour of log entries can be lost with the Mac no longer follows from this design; the bound for the PD-53 cadence is stated in SA 5.4 and SEC 11, and this ADR adds no figure or claim. The "file really left the Mac" check is dropped for a plain warning to make sure the backup folder syncs, so spike F5/SP-5 is retired and the cloud-quota question cited above under it stays UNVERIFIED. The use-rate token buckets, the counted entries (PD-36), the refusal-row budget and the local log-size notice are unchanged.

## Amendment (2026-12-22): older ADRs read for release 0.1 (Proposed)

Proposed, pending PRD OQ-151; it takes effect only when maintainers accept it. The last bullet also depends on PRD OQ-149. A part that rests on another amendment still pending takes effect only with that amendment. It applies to 0.1 only, restates ADR 0059 and its amendments, and decides nothing of its own. The item numbers below are those of ADR 0059.

- **Merging of uses (item 22).** As in the ADR 0014 amendment of the same date and subject: uses merge by secret, place, kind and minute across the vault, and a log byte cap per day collapses the rest into one counted row. The first use of each window is still committed to the log before it releases anything. PRD OQ-138 asks whether the audit session id joins the key.
- **Counters and buckets (item 22).** They are durable across a restart. Each TOTP code costs a bucket token (ADR 0059, Consequences, M2).
- **Backup cadence.** Item 21 sets it: every change to a record is captured in a change delta within 60 seconds, and changes lead to a full snapshot at most once a day. The daily limit covers only snapshots written because of changes. A snapshot that another rule requires, for example at setup, after an import, at a restore or around a schema migration, is not held back by the limit. The amendment of ADR 0059 pending PRD OQ-165 limits import snapshots.
- **No Kexat window (items 13 and 19).** The notice of SA 5.5 past 2 GiB of log offers `clear_log_archive`, which is absent, so 0.1 has no such notice. `kexat status` shows the log size (PRD OQ-149).

The rates of the use-rate buckets and the budget for refusal rows are unchanged. The text above stays in force for 0.2.

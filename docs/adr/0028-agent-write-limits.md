# ADR 0028: Agent write limits and log growth controls

## Status

Accepted with provisional constants (DP-6, 2026-12-07; numbers from TM 11.1, final values after F5/SP-3); reading of PD-21: accepted 2026-12-07 (PD-38; numbers stay provisional until F5/SP-3). Amended 2026-12-07 (see Amendments). Amended 2026-12-09 (PD-48, PD-53, see Amendment). Amended 2026-12-11 (see Amendment, fill limits and signup): the fill limits apply again with ADR 0052; signup counts against the agent write limits. Amended 2026-12-12 (see Amendment, ADR 0052 accepted): ADR 0052 accepted (PRD PD-93), keeping its pending conditions; accepted with it: the amendment of 2026-12-11 "fill limits and signup". Amended 2026-12-21 (see Amendment, agent-first 0.1 scope; accepted with ADR 0059 on 2026-12-21): for 0.1 the limit of 200 writes in any 24 hours is to be raised, and a daily byte budget and a retained ceiling replace L-3; the per-value limit is unchanged. Amended 2026-12-28 (see Amendment, where the counting of a write is set; Proposed, pending PRD OQ-89).

## Date

2026-12-07

## Context and problem

PD-21 keeps every earlier version until the owner clears it with Touch ID and forbids automatic dropping, because a tricked agent could push the good value out by changing a secret several times. FR-30 requires one vault-wide limit on growth from agent writes, set by the threat model. The limit must refuse further agent writes rather than discard history.

## Requirements and constraints

- PD-21, FR-30, FR-19 (alerts only at the cut-off), FR-31, FR-42 (raising a limit is an owner action), PD-06; TM 11.1 and 11.2; F5 RT-1 and RT-14; A-17 (no invented product targets).

## Options considered

1. **Three vault-wide limits with refusal on reaching them (chosen, TM 11.1).**
2. **Automatic pruning of agent versions:** forbidden by PD-21.
3. **Per-secret version ceiling:** forbidden by PD-21 ("no per-secret version ceiling").
4. **No limit:** unbounded backup and database growth.

## Trade-off analysis

The numbers are first estimates with no product targets (A-17), so they are proposed, not accepted: an honest solo setup is expected to create tens of agent writes a day, and 200 a day lets an attacker reach L-3 in about 25 days. They bound worst-case agent-originated growth at 32 MiB of values plus overhead, well inside a consumer cloud quota. Reaching a limit is a Kexat-window notice, not an alert; whether to alert was a PRD open question (TM 17 item 7, later OQ-40), decided by PD-38.

## Security and operational implications

- L-1: 64 KiB per stored value. L-2: 200 agent-originated writes per rolling 24 hours, vault-wide (new secrets and new versions, including vault-generated passwords an agent triggered). L-3: 5,000 agent-originated records or 32 MiB of agent-originated values, whichever first.
- Reaching L-2 or L-3 refuses writes with `agent_write_limit` until the window rolls or the owner clears versions or raises the limit with a fresh Touch ID. Owner writes and imports never count; refusals are logged and do not count toward the cut-off.
- Other growth controls: refusal rate limit 10 per second per connection (`rate_limited`), 60-second refusal aggregation, agent-caused backup cadence capped (3 per hour at 60 seconds, then one per 10 minutes), a notice at 256 MiB log size (ADR 0014); fill limits 30 per session and 120 vault-wide per hour (ADR 0023).

## Evidence

- [THREAT_MODEL 11.1, 11.2, 17 item 7](../security/THREAT_MODEL.md); [SECURITY_ARCHITECTURE 4.6](../security/SECURITY_ARCHITECTURE.md); [SYSTEM_ARCHITECTURE 4.4, 5.1, 5.4, 9.3](../architecture/SYSTEM_ARCHITECTURE.md); F5 red-team findings RT-1, RT-14 (plain ids); [PRD PD-21](../product/PRD.md)

## Decision

Adopt L-1, L-2 and L-3 as the starting vault-wide agent write limits, with refusal (never discard) on reaching them and owner-only raising, and revisit the numbers after dogfooding. Marked proposed because the numbers are an estimate awaiting confirmation (accepted as provisional constants by DP-6, see Amendment).

## Consequences and accepted compromises

- An agent legitimately rotating many secrets can hit L-2; the owner must lift it.
- The limit counts per vault, not per agent.

## Revisit conditions

- Dogfooding shows honest use reaches the limits.
- F5/SP-3 hostile-load results change the growth analysis.
- PD-38 changes on alerting at the limit.

## Amendment (2026-12-07)

Design review IND-03 and rulings REL-05 and REL-06 (2026-12-07).

- PD-21 asks for one vault-wide growth limit; this ADR sets three (L-1 per value, L-2 per rolling 24 hours, L-3 retained). L-2 is a rate limit that PD-21 did not authorise. The reading of PD-21, including a Kexat-window notice instead of an alert at the limit, is PRD OQ-40, which replaces the reference to TM 17 item 7 above.
- Use-rate limits, counted use entries and hourly log-delta backups are decided in ADR 0038, which also carries the proposed vault-wide refusal-row budget (REL-12). The refusal rate limit and refusal aggregation listed above stay as they are.

## Amendment (2026-12-07): provisional constants and agent-caused backup cadence (DP-6, DP-10)

Rulings on the blueprint decision points (2026-12-07).

- **DP-6.** The limits L-1 to L-3 are accepted as provisional constants. Their final values are set after F5/SP-3; the status above changes from Proposed to Accepted with provisional constants. The reading of PD-21 (three limits and a notice) stays open as PRD OQ-40.
- **DP-10.** The "agent-caused backup cadence capped (3 per hour at 60 seconds, then one per 10 minutes)" listed above is replaced: agent-caused changes are captured in encrypted change delta files within 60 seconds, with full snapshots at most daily and on owner changes (ADR 0015 amendment, SA 5.4). Final cadence after F5/SP-3.

## Amendment (2026-12-07, PD-38)

On 2026-12-07 PRD OQ-40 was decided as PRD PD-38, a reading of PD-21: three limits instead of one (at most 64 KiB per value, at most 200 agent writes in any 24 hours, at most 5,000 agent records or 32 MiB of agent values kept); reaching a limit refuses further agent writes, discards nothing and shows a notice in the Kexat window, not an alert. The numbers stay starting values, final after spike F5/SP-3, and are revisited after dogfooding. "The reading of PD-21 ... is PRD OQ-40" and "stays open as PRD OQ-40" above now read as decided by PD-38.

## Amendment (2026-12-09, PD-48, PD-53)

- **Backup cadence (PD-53).** ADR 0015 as amended by PD-53 sets the backup cadence: one snapshot after changes plus the last 30 daily copies, with no separate hourly log-delta files. PD-53 does not address the agent-caused change delta files of the DP-10 amendment above; per the ADR 0015 amendment they stay as designed until SA 5.4 settles them with the PD-53 cadence. Final cadence still follows F5/SP-3. The limits L-1 to L-3 and the refusal behaviour are unchanged.
- **Fill limits (PD-48).** There is no website fill in the first release (ADR 0046), so the fill limits listed among the other growth controls (30 per session and 120 vault-wide per hour, ADR 0023) do not apply to it.

## Amendment (2026-12-11): fill limits and signup

- **Fill limits return.** The amendment of 2026-12-09 says the fill limits do not apply because there is no website fill. With ADR 0052 (proposed 2026-12-11, built last) they apply again, unchanged: 30 per session and 120 vault-wide per hour (technical lead's ruling adopting the recommendation of ADR 0052 (n), recorded as PRD PD-84, which maintainers may revisit, answering OQ-74). They count every fill, the re-fills of a pending signup value included. Per-signature limits for passkeys stay a recommendation of ADR 0052.
- **Signup.** A signup creates a record and a pending version without Touch ID, and the agent write limits of this ADR cap flooding (PD-67).
- The constants stay provisional until F5/SP-3.

## Amendment (2026-12-12): ADR 0052 accepted

- On 2026-12-12 the maintainers accepted ADR 0052 (PRD PD-93), keeping its pending conditions (its spikes, or design-only status, or open questions). Accepted with it, as tied to it: the amendment of 2026-12-11 "fill limits and signup" above; nothing in it that depends on a spike is claimed until it passes. Every other amendment above keeps its own status.

## Amendment (2026-12-21): agent-first 0.1 scope (ADR 0059, Proposed)

ADR 0059 item 6 (PRD OQ-120) proposes that the write limits of this ADR stay as a runaway guard in 0.1, that the limit of 200 writes in any 24 hours is raised well above 200 to a number set during the build from measured agent use, and that the per-value limit is unchanged; the kept-storage limit (L-3) is replaced in 0.1 by item 22 below. The new number is recorded by an amendment of ADR 0059. The original decision stays in force for 0.2, and for 0.1 too until ADR 0059 is accepted and OQ-120 is ruled.

ADR 0059 item 22 (PRD OQ-120) proposes that in 0.1 L-3 is replaced by a byte budget per day (all agent-written bytes, history included) and a retained ceiling C. At C new writes are refused with a fixed code, nothing is pruned, and uses keep working. The numbers make C divided by the daily budget at least 365 days and make 32 snapshots of C fit the cloud footprint that the install screen states. Use-log merging drops the session from the merge key: merge by (secret, place, kind, minute) vault-wide, and a log byte cap per day collapses the rest into one counted row. A free-disk floor refuses new writes before `ENOSPC`; `reserve` is kept for restore only. Counters and buckets are durable across restart. The numbers are gated on F5/SP-3 and the staged-operation faults on SA/S-7. This changes PD-38's L-3; OQ-120 raises it and does not decide it.

Item 25 (OQ-120) proposes the 0.1 write-limit behaviour: a read call `write_headroom` that agents check before an outside step; restore and undelete of rows from the last 24 hours use a separate undo budget; a per-minute cap (starting value 30) and a per-session share below the global cap, so a looping session hits its own limit first. Item 19 proposes that the write-limit values are set only by the root install step and stored root-owned; `raise_write_limit` is absent from the 0.1 binary. Item 24 proposes that a generated signup password version is committed with full fsync before the value is returned. The numbers stay provisional until F5/SP-3, which gates 0.1 for them.

## Amendment (2026-12-28): where the counting of a write is set (Proposed)

Point 4 of the ADR 0016 amendment of 2026-12-27 on corrections to rules 6 and 7 proposes when a write counts against the limits of this ADR: in the transaction that stores it, where the limits are compared again. The per-minute cap is the exception. That point also counts a create that is refused with `signup_match`. It is pending PRD OQ-89, and this note is accepted only with it. No limit and no number changes.

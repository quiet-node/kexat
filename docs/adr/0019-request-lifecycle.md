# ADR 0019: Request lifecycle: request ids, auto-join, per-session caps, tasks and polling, cut-off counting

## Status

Accepted 2026-12-07 (decision panel F4, finding F4 RT-11; decisions C-2, C-3 below). Amended 2026-12-07 (DP-2, DP-5; PD-29, PD-40; see Amendments). Amended 2026-12-11 (see Amendment): grant-end list aligned with SEC 4.2; requests in flight raised as PRD OQ-60. Amended 2026-12-11 (see Amendment, passkey popups and requests in flight): passkey sign-in returns as a popup under C-1; a courier job in flight at a seal or a core restart has its reply withheld. Amended 2026-12-12 (see Amendment, ADR 0050 and ADR 0052 accepted): ADR 0050 and ADR 0052 accepted (PRD PD-93), keeping their pending conditions; accepted with them: the amendment of 2026-12-11 "passkey popups and requests in flight"; an Ask passkey needs Touch ID for every signature (PRD PD-91), and the Touch ID at an agent's passkey creation applies only with the starting-level setting off (PRD PD-89). Amended 2026-12-21 (see Amendment, agent-first 0.1 scope; accepted with ADR 0059 on 2026-12-21): in 0.1 every record is Free, so there is no approval popup, popup queue or per-secret grant; request ids, caps, counting rules and clock rules stay.

## Date

2026-12-07

## Context and problem

Ask requests need a popup and a Touch ID, but agents poll, retry and run in loops. PD-07 makes one popup on screen vault-wide, a 5-minute wait, and a vault-wide cut-off of 3 consecutive popups ending without a yes. F4 RT-7 showed that re-calls without a request id open new requests, so one honest small model can trip the cut-off; F4 RT-11 showed that withdrawn popups make the cut-off a one-second denial of service.

## Requirements and constraints

- PD-07, PD-02, FR-10 to FR-15, FR-19, FR-43, AC-04 to AC-11, AC-41, AC-45.
- Decisions recorded in this ADR. C-1: Touch ID prompts on Free paths (an agent-typed value; passkey sign-in, which is out of the first release under PD-48) are popups under PD-07, so during a cut-off they are refused. C-2: a queued Ask request's 5-minute clock starts when its popup is shown; a request never shown expires after 15 minutes as "no answer" and does not count toward the cut-off. C-3: re-calling with the same request id joins the open popup and is not a replay (PD-07).
- PRD decisions stated as technical problems by decision panel F4 (PD-07 counts an unplugged Touch ID keyboard).

## Options considered

1. **Joined requests keyed by (session, secret, purpose) and request id, per-session cap, queue with round-robin, 5-minute clock starting at display (chosen).**
2. **Each call opens a new request:** allows self-inflicted cut-off (F4 RT-7).
3. **Replay of a request when approved:** forbidden by PD-07 ("Kexat never replays a request").
4. **Per-session cut-off count:** replaced by PD-07's vault-wide count.

## Trade-off analysis

Auto-join removes the honest-agent failure mode without weakening PD-07 (C-3: re-calling with the same request id joins the open popup and is not a replay). The queue clock rule (C-2) starts the 5 minutes at display so a queued request is never judged ignored; a request never shown expires after 15 minutes as "no answer" and does not count. Round-robin across sessions with FIFO inside a session stops one session starving others (T-085). The cost is bookkeeping in the core actor and the need to document that abandoned polling still counts.

## Security and operational implications

- Popup queue: one slot vault-wide; owner actions started in the Kexat window take priority over queued agent requests; a popup on screen is never pre-empted. Caps: 3 open per session, 64 vault-wide, then `vault_busy` (not counted).
- Counting: `denied`, `no_answer` and `touch_id_unavailable` after display count; `no_answer_unshown`, `vault_locked` and `approvals_paused` do not. Only a signed yes resets the count. A cut-off stops popups only; the owner resumes with Touch ID.
- Grants live in memory only; they end at the earlier of session end and 3,600 seconds on `mach_continuous_time`, a guard-level change, or a Kexat lock. Terminal results can be re-read for 5 minutes by `request_id`; a request id from another session gets `nothing_available`.
- Requester exit: the popup stays visible, marked, and still counts.
- Touch ID absent entirely: the popup is shown and ends with `touch_id_unavailable` (counts); an immediate refusal without a popup would change PD-05's text, a PRD item.
- MCP Tasks (2026-07-28 era) with a 50-second polling floor otherwise.

## Evidence

- Decision panel F4 (findings RT-7, RT-11), as summarised in this ADR; [SYSTEM_ARCHITECTURE 6.5, 7.2, 7.3](../architecture/SYSTEM_ARCHITECTURE.md); [PRD PD-02, PD-07](../product/PRD.md); [R3 F10, F11](../research/tech/R3-agent-interface-api-proxy.md)

## Decision

Implement the request lifecycle in SA 7.2 and the popup queue in SA 7.3: joined requests, per-session and vault-wide caps, round-robin, clock at display, 15-minute unshown expiry, counting rules, and `mach_continuous_time` for every expiry.

## Consequences and accepted compromises

- An unplugged Touch ID keyboard produces counted `touch_id_unavailable` popups, and three pause approvals.
- An abandoned open request still counts.
- Per-session caps are labels, not boundaries (PD-03): an agent can start a fresh session.

## Revisit conditions

- PD-03 or PD-07 changes, or the conflicts raised by decision panel F4 are decided in PRD section 21.
- Cut-off options in TM 10.3 are chosen (per-program block or not counting explicit denials).
- Dogfooding shows the caps or the 15-minute expiry are wrong.

## Amendment (2026-12-07): owner pre-emption and cut-off counting (DP-2, DP-5)

Decisions on the implementation plan decision points.

- **DP-2 (IND-07).** There is no owner "withdraw" of an agent popup. An owner-started action pre-empts the queue: if an agent popup is on screen, it is taken down and re-queued at the front of its session's queue, not ended and not counted, and shown again when the owner action ends, with its 5-minute clock restarting at that display (C-2). This replaces "a popup on screen is never pre-empted" above. An explicit owner "No" counts toward the cut-off, as PD-07 says.
- **DP-5.** An owner-started action that ends without a yes does not count toward the cut-off, because the cut-off guards against agent-driven fatigue (SA 6.20 step 3).

## Amendment (2026-12-07, PD-29, PD-40): screen lock and no Touch ID hardware

On 2026-12-07 PRD OQ-29 and OQ-42 were decided as recommended, with no change; the decisions are PRD PD-29 and PD-40. Both add an immediate, non-counted refusal for Ask requests. Normative text: SA 4.4 step 7, 4.12, 7.2, 7.3.

- **Screen lock (PD-29).** An approval survives a screen lock; it still ends at session end or after 3,600 seconds, as above. An Ask request made while the app reports the screen locked, from a session with no live grant for that secret, is refused at once with the new refusal code `owner_away`: no popup, and it does not count toward the cut-off. The agent may ask again after the owner unlocks. Requests for Never secrets and unknown secrets keep the PD-10 answer, `nothing_available`, unchanged. Stated limit: the immediate refusal tells an agent that the owner is away. This amends PD-07's counting for this case, EC-06 and AC-09.
- **No Touch ID hardware (PD-40).** When the app reports no biometric hardware at all, an Ask request is refused at once with `touch_id_unavailable`: no popup, and it does not count toward the cut-off. When Touch ID exists but is temporarily unavailable, PD-05 applies as written: the popup is shown, waits, ends without a yes and counts. This supersedes the line "Touch ID absent entirely ... a PRD item" in the security and operational implications above.
- **Counting.** The counting rule above gains two non-counted outcomes: `owner_away` and the immediate `touch_id_unavailable` with no biometric hardware.
- **Scope.** Both refusals apply only to a call that would open a new request. A call that joins an open request or re-reads a terminal result by `request_id` is answered as before, so a request made before the screen locked keeps its popup, outcome and counting.
- **PD-10.** Both refusals are given at check step 7, after the visibility step, and only for Ask secrets, whose names and levels agents can already learn (PD-10). Never and unknown secrets are answered at the visibility step with identical bytes, so neither refusal lets an agent tell a Never secret from an empty place. Both refusals use the fixed-length log entry (ADR 0014).

## Amendment (2026-12-11): grant-end list aligned with SEC 4.2; requests in flight

- **Grant end.** The Security and operational implications above end a grant at "a guard-level change, or a Kexat lock". SECURITY_ARCHITECTURE 4.2 (review SEC-10), SA 6.20 and PRD AC-39 end it on more events, and this ADR now carries that list: besides session end, the 3,600 seconds and any lock of Kexat (restart, logout, crash or update), a grant ends at any change to that secret's policy or value: guard level, hand-over switch, place, injected header or prefix, fill hosts or match mode, recorded host keys, an owner value change, a version restore or deletion, and at every owner item action except `add_item` (SA 6.20). This adds ends and removes none, and records a list already accepted with review SEC-10 and AC-39 (A-14, settled by design) rather than a new decision.
- **Requests in flight.** No document says what happens to a request that is waiting for a popup, or has already passed the level and grant step of the check order (SA 4.4 step 7) and is waiting on its log commit or its upstream call, when the owner changes that secret's policy or value, raises it to Never, or Kexat locks: whether the request ends, is re-checked against the new policy before it acts, or keeps going, and whether its statement shows the old policy when the owner signs it. That is raised for maintainers as PRD OQ-60 (recommended: any policy or value change on a secret, and any lock, ends that secret's open requests without counting them toward the cut-off, and the execute step re-checks the policy after the log commit and refuses with the generic refusal if it changed). Nothing changes until it is answered.

## Amendment (2026-12-11): passkey popups and requests in flight

- **C-1 and passkeys.** Passkey sign-in returns to the first release with ADR 0052 (proposed 2026-12-11). An Ask passkey signature and the one Touch ID at an agent's passkey creation are popups under PD-07, so during a cut-off they are refused, like every popup. On Free a passkey signs with no popup (PD-65 (c)).
- **Requests in flight (OQ-60, raised in the amendment above).** For a courier job in flight at a seal or a core restart: its reply is withheld, the agent gets a fixed code meaning "sent, reply withheld, outcome unknown", distinct from `vault_locked`, and a courier wipes its value and exits when its connection to the vault ends (technical lead's ruling, recorded as PRD PD-82, which maintainers may revisit; ADR 0048, ADR 0050). The rest of OQ-60 (policy and value changes while a request waits) stays as PRD section 21 has it.
- **Grant ends.** The "fill hosts or match mode" item of the grant-end list applies again (website hosts and passkey relying parties, ADR 0051), and the Seal ends every grant (PD-64). Every fill and every re-fill of a pending signup value uses its own single-use request id (ADR 0052).

## Amendment (2026-12-12): ADR 0050 and ADR 0052 accepted

- On 2026-12-12 the maintainers accepted ADR 0050 and ADR 0052 (PRD PD-93), each keeping its pending conditions (its spikes, or design-only status, or open questions). Accepted with them, as tied to them: the amendment of 2026-12-11 "passkey popups and requests in flight" above; nothing in it that depends on a spike is claimed until it passes. Every other amendment above keeps its own status.
- **C-1 and passkeys (PRD PD-89, PD-91).** Every Ask passkey signature is its own popup under PD-07; a grant never serves one. The Touch ID at an agent's passkey creation is a popup only while the owner's starting-level setting is off; with it on there is none. On Free a passkey signs with no popup, as before; every signature is still logged before it is returned.

## Amendment (2026-12-21): agent-first 0.1 scope (ADR 0059, Proposed)

ADR 0059 item 3 (PRD OQ-117) proposes that 0.1 has only Free records, so there is no approval popup, no popup queue and no per-secret grant. The request ids, caps, counting rules and clock rules stay for the requests 0.1 serves. The original decision stays in force for 0.2, and for 0.1 too until ADR 0059 is accepted and OQ-117 is ruled.

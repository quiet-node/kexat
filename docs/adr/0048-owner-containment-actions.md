# ADR 0048: Owner containment actions: lock now, and end all grants and sessions

## Status

Accepted 2026-12-11 (maintainers; PRD PD-64 and the decision rows of 2026-12-11). Amended 2026-12-11 (see Amendment, the Seal): OQ-49 is answered by PRD PD-64; "lock now" becomes the Seal, a menu bar item of the app only, with no hotkey and no command-line form, no Touch ID to seal, Touch ID to unseal, and sealed across a core restart and a reboot. Amended 2026-12-11 (see Amendment, courier replies and staged operations): a courier job in flight at a seal or a core restart has its reply withheld with a fixed code, and the Seal is never delayed (technical lead's rulings recorded as PRD decision rows of 2026-12-11, which maintainers may revisit; they answer OQ-65 for the Seal). No spike gates it. Still open, with recommendations: the form of the persisted seal state, and whether a completed restore or recovery clears it. PD-64 does not name `end_grants_and_sessions`; it is accepted with this ADR as written, since it only tightens. No claim is made for it (SEC 11).

## Date

2026-12-11

## Context and problem

An owner who sees an agent misusing Kexat has no quick, complete way to stop it. The cut-off stops popups only (PD-07): live Ask grants keep working for up to an hour, and Free secrets keep working for every process. The cut-off alert names the sessions that asked but offers no action. The owner's only fast stops are raising each affected secret one by one (any policy change ends that secret's grants, SEC 4.2), logging out of macOS, or restarting the core with an admin command (SA 7.1). There is no idle auto-lock (PD-52), and SA 7.1 lists a core start and owner logout as the only ways to `locked`. No owner action in SEC 4.4 locks the vault, ends grants or ends sessions.

## Requirements and constraints

- PD-06 (Touch ID only for owner actions that give agents more, remove undo or the log, or change recovery), PD-07 (cut-off stops popups only), PD-52 (no idle auto-lock; locks on restart, logout, crash and update only), PD-04 (lock on restart), PD-03 (sessions are not a safety boundary).
- AGENTS.md section 3 rule 3: never weaken a guard. A containment action may only take power away from agents.
- INV-03: agents never perform owner actions; owner actions exist only on the owner socket (SA 4.1, TM T-004).
- SEC 11 is the only claims list; this ADR adds no claim.

## Options considered

1. **Two owner actions in the Kexat window, with no Touch ID: "lock now" and "end all grants and sessions" (chosen, pending OQ-49).**
2. **No new action; the owner raises each secret, logs out or restarts the core:** slow and incomplete during an attack, and the restart needs an admin prompt.
3. **End the named sessions' grants automatically when the cut-off triggers:** changes PD-07, and the cut-off can be triggered by any agent (T-079), so an agent could end other sessions' grants at will. Not taken; it can be raised separately.
4. **Also "pause all agent use, Free included":** a wider stop than either chosen action; it adds a new vault state. Not taken in this ADR; "lock now" already stops all agent use, Free included, until the owner unlocks with Touch ID.

## Trade-off analysis

Option 1 gives the owner two stops of different weight: ending grants and sessions keeps Free working and needs no unlock afterwards; locking stops everything, Free included, and needs one Touch ID to undo. Both reuse transitions that exist already (the lock on logout of SA 3.1 and SA 7.1; the session and grant ending of SA 7.4 and SEC 4.2), so neither adds a new state. Requiring no Touch ID follows PD-06, which covers widening only; raising security already needs none (SEC 4.4).

## Security and operational implications

- **Lock now (`lock_now`).** The core wipes the VMK and every subkey, ends every grant and session, withdraws every popup with reason `ended`, and enters `locked`, exactly as on owner logout (SA 3.1 item 2). Unlock is the normal Touch ID unlock (SA 6.3).
- **End all grants and sessions (`end_grants_and_sessions`).** The core ends every grant and every session and withdraws every open request with reason `ended`; whether a withdrawn popup counts toward the cut-off follows PD-07 and ADR 0019 unchanged, and this ADR adds no exception to the count. It closes every connection on the agent socket, so each running shim reconnects and registers a new session with no grant, as after a core restart (SA 3.5; ADR 0007 amendment of 2026-12-11). The vault stays unlocked and Free keeps working.
- **Owner socket only.** Both are `owner_action_begin` kinds on `run/owner.sock` (SA 4.2). Neither exists on the agent socket, the ssh-agent socket or any other agent face (INV-03, TM T-004). Each writes one fixed-length log entry (SA 5.5).
- **During a staged operation.** Neither action is held by the write hold of a re-issue or rotation (ADR 0016 amendment of 2026-12-11, SA 5.3.1 step 7): like a guard raise, each cancels the staged operation, deletes the uncommitted generation and then applies. That this lets a window-driving agent cancel every re-issue is PRD OQ-65.
- **A lock loop is visible.** The `lock_now` log entry records the owner connection's peer process id as read from its audit token, and the unlock screen shows "Locked by Lock now at <time>", so an agent that locks again after each unlock is visible to the owner.
- **No Touch ID.** Both only take power away from agents, so under PD-06 they need no Touch ID, the same rule as raising a guard level (SEC 4.4). A window-driving agent (T-055) or a same-user process holding the owner connection could therefore trigger them. The effect is denial of service only: the lock needs the owner's Touch ID to clear, and ended Ask grants need new approvals. This is the same class as the existing cut-off denial of service (T-079).
- **Cut-off unchanged.** The cut-off still stops popups only (PD-07); live grants keep working through it. The cut-off alert points the owner to these two actions.
- **PD-52.** PD-52 was written against idle auto-lock. Whether its "only" also rules out a lock that the owner starts is PRD OQ-49; this ADR proceeds on the recommendation to allow both actions once OQ-49 is answered.

## Evidence

- VERIFIED (design documents, read 2026-12-11): [SYSTEM_ARCHITECTURE 3.1, 7.1, 7.4, 6.12](../architecture/SYSTEM_ARCHITECTURE.md) give the lock transitions, the session table and the cut-off flow; [SECURITY_ARCHITECTURE 4.2, 4.4](../security/SECURITY_ARCHITECTURE.md) give the grant lifetime, the owner action kinds and the rule that raising security needs no Touch ID; [PRD](../product/PRD.md) PD-06, PD-07, PD-52.
- VERIFIED (design review of 2026-12-11, agent-authz-3, checked against the documents above): no lock-now, revoke or end-session action exists, and the cut-off leaves live grants running.
- UNVERIFIED: that owners need these stops in practice; dogfooding will show it (Revisit conditions).

## Decision

Add two owner actions in the Kexat window, `lock_now` and `end_grants_and_sessions`, each without Touch ID, on the owner socket only, as described above. Proceed on this recommendation once PRD OQ-49 is answered; until then it is Proposed and nothing is built for it.

## Consequences and accepted compromises

- SEC 4.4 gains two kinds that tighten, SA 4.2 lists them under `owner_action_begin`, and SA 7.1 gains an owner-started transition to `locked`, all when this ADR is accepted.
- A window-driving agent can lock the vault or end grants without Touch ID: denial of service only, accepted with T-079.
- After `end_grants_and_sessions`, agents see `vault_unavailable` until their shims have reconnected and registered new sessions.
- Tests for both actions are added to TESTING_STRATEGY when this ADR is accepted.

## Revisit conditions

- OQ-49 is answered that PD-52 forbids an owner-started lock: drop `lock_now` and keep `end_grants_and_sessions`, or withdraw this ADR.
- Dogfooding shows owners need a stop that keeps the vault unlocked but stops Free too: reconsider option 4.
- A change to PD-07 is proposed: reconsider option 3 through PRD section 21.

## Amendment (2026-12-11): the Seal

The content of this amendment is **Proposed** (2026-12-11), as is the rest of this ADR. Where it and the text above differ, this amendment wins.

- **Decision of the maintainers (PRD PD-64, answering OQ-49 yes).** The owner containment control exists and is called **Seal**, not "lock now". One click on a menu bar item of the Kexat app seals the vault: the core wipes the vault master key and every subkey from memory, every live grant ends, and an audit entry is written. Sealing needs no Touch ID, because it only tightens (PD-06); unsealing needs Touch ID. The vault stays sealed across a restart of the core and a reboot until the owner unseals. Requests already sent are not recalled. There is no hotkey and no command-line form in the first release: owner actions stay on the owner channel only.
- **What this changes above.** The action `lock_now` is renamed `seal`, and the "Lock now" texts read "Seal" (the unlock screen shows "Sealed by the owner at <time>", and the log entry keeps the peer process id, so a seal loop stays visible). It is reached from a menu bar item of the app, not from the Kexat window, and from nowhere else: it stays an `owner_action_begin` kind on `run/owner.sock` (SA 4.2), never on the agent socket, the ssh-agent socket, the CLI or the MCP server (INV-03, TM T-004). The sentence "exactly as on owner logout" no longer holds in one respect: a logout lock clears at the next Touch ID unlock, while a seal persists across a core restart and a reboot until the owner unseals with Touch ID.
- **Grants and sessions.** The Seal ends every live grant, as PD-64 says, and, as proposed above for the lock, every session, and withdraws every popup with reason `ended`. The separate action "end all grants and sessions" (`end_grants_and_sessions`) stays as proposed above: it keeps the vault unsealed and Free working, needs no Touch ID, and is reached from the owner channel only. PD-64 does not name it; whether it shares the menu bar item is a recommendation for the app design (recommended: the Kexat window only, so the menu bar carries the one stronger stop).
- **Courier jobs (ADR 0050, Proposed).** After a seal the core hands out no further courier job. A job already in flight finishes or hits its deadline (PD-64); the seal does not close its job connection. Stated limit: that job's value lives in the courier process until the job ends, at most the 55-second deadline of ADR 0020. Open, with a recommendation: the reply of such a job. The core's own scrub pass over the courier's reply (ADR 0050) needs the job's value, which the seal wipes from the core. Recommended: the core does not deliver the reply; it answers the agent with a new fixed-text code meaning "sent; reply withheld after a seal; outcome unknown", kept outside the PD-10 refusal set, and logs the job as sent with its outcome unknown (as SA 4.9.1 logs a timeout), so no unscrubbed byte reaches an agent, no value stays in the core after the seal, and the agent is not told that nothing was sent. `vault_locked` is not used for it: a refusal code tells the agent the request was not sent, which invites a duplicate of a non-idempotent call (a payment, a deploy) after the unseal. Stated limit: PD-60 returns the raw result of every sent request, and this one is withheld. The alternative, keeping that one job's value in the core until the job ends, is not recommended. Logout, crash and update while a job is in flight stay with PRD OQ-60.
- **Persisted state.** PD-64 says the vault stays sealed across a restart, but not how. PD-04 already starts the vault locked after every restart and needs a fresh Touch ID; the difference is that an unseal is a deliberate owner act and not the ordinary start-up unlock. Open, with a recommendation: whether "sealed" is a new persisted vault state or a durable marker read at start-up. Recommended: a marker written under the generation-directory and two-phase commit rules (SA 5.3) before the seal is reported done, read at start-up so the core starts sealed and the unlock screen names the seal; the unseal is the Touch ID unlock of SA 6.3 and clears the marker in the same commit. A crash before the marker commits starts the core locked under PD-04, which is no weaker. Not covered by PD-64 and open with PRD OQ-65: what a seal does during a restore with the recovery key (SA 6.14), which is the only way back when the Touch ID keys are missing (SA 6.16), and whether a completed restore or recovery clears the seal marker in its commit. A seal cancels a staged rotation, and restore and re-issue are rotations, so a window-driving agent that seals during each restore makes the owner type the recovery key again each time (F1 RT-3).
- **OQ-65 stays open, now naming restore.** A seal, like any lock, cancels a staged re-issue or rotation (ADR 0016 amendment of 2026-12-11), and a restore with the recovery key (above). PRD OQ-65 stays open.
- **No Touch ID, no new claim.** The denial-of-service reading above (T-055, T-079) applies to the Seal unchanged: a window-driving agent or a same-user process that reaches the menu bar item or holds the owner connection can seal the vault, and the owner's Touch ID clears it. No SEC 11 row is added; on acceptance SEC 4.4 gains `seal` and `end_grants_and_sessions` as tightening kinds, SA 4.2 lists them, and SA 7.1 gains the owner-started transition to the sealed state.
- **Texts that still say "lock now" or `lock_now`** (not edited in this change, updated on acceptance): this ADR's title and body above, the ADR 0016 amendment of 2026-12-11, SA 5.3.1 step 7 and SA 7.1, and SEC 4.4. SA 6.12 step 3, SA 7.1 and SEC 4.4 also still cite OQ-49 as pending; OQ-49 is closed by PD-64, and they are updated on acceptance.

## Amendment (2026-12-11): courier replies and staged operations

This ADR and its Seal amendment were accepted on 2026-12-11 (Status); where the text above says Proposed or that nothing is built until acceptance, read it as accepted. This amendment records two rulings of the technical lead of 2026-12-11, delegated by the maintainers and recorded as PRD decision rows of 2026-12-11, which maintainers may revisit. Where it and the text above differ, this amendment wins.

- **The reply of a courier job in flight (answering OQ-60 for courier jobs, with the Seal).** When the vault seals, or the core restarts (after a crash or an update included), a courier job in flight has its reply withheld. The agent gets a fixed code meaning "sent, reply withheld, outcome unknown", distinct from `vault_locked`, so that it does not blindly resend a non-idempotent call; the code is kept outside the PD-10 refusal set, and the job is logged as sent with its outcome unknown. This turns the recommendation of the Seal amendment into the rule. At a seal the job connection stays open, so the job finishes or hits its 55-second deadline as PD-64 says, and the core discards its reply unread; no value stays in the core after the seal. A courier wipes its value and exits when its connection to the vault ends, whatever the cause, a core crash included (ADR 0050). Not named by the ruling and kept as a recommendation: a logout, which wipes the same keys, withholds the reply the same way. Stated limit, unchanged: PD-60 returns the raw result of every sent request, and this one is withheld.
- **The Seal is never delayed (answering OQ-65 for the Seal).** A seal applies at once, whatever is in progress. A staged operation (a restore, a re-issue or a rotation) interrupted by a seal is cancelled, its uncommitted generation deleted, and it is started again later (ADR 0016 amendment of 2026-12-11). Stated and accepted limit: a window-driving agent, or a same-user process that reaches the menu bar item or holds the owner connection, can seal during each such operation and so deny it, and an owner restoring with the recovery key types it again each time (F1 RT-3). The ruling covers the Seal only: what a guard raise and `end_grants_and_sessions` do during a staged operation stays as PRD section 21 has it.
- **Still open, with the recommendations of the Seal amendment.** The form of the persisted seal state (recommended: a marker written under the generation-directory and two-phase commit rules of SA 5.3 and cleared in the unseal commit), and whether a completed restore or recovery with the recovery key clears it. Neither changes the rules above.
- **Texts that still say "lock now" or `lock_now`.** The title and body above, the ADR 0016 amendment of 2026-12-11, SA 5.3.1 step 7, SA 7.1 and SEC 4.4 are read as `seal` and "Seal"; ADR 0016 records it in its amendment of 2026-12-11 on the Seal. No SEC 11 row is added.

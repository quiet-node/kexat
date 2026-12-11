# ADR 0048: Owner containment actions: lock now, and end all grants and sessions

## Status

Proposed 2026-12-11. Pending PRD OQ-49 (whether PD-52 allows a lock that the owner starts) and OQ-65 (owner actions that cancel a staged operation). Nothing is built for it until OQ-49 is answered.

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

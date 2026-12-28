# ADR 0012: Logout lock by owner loginwindow presence; root session watcher as fallback

## Status

Proposed: the primary design (option 1, the owner `loginwindow` predicate) is pending spike SA/S-1. The fallback (option 2, the root session watcher) is pre-approved for the case that SA/S-1 fails (FND-01; PRD PD-35 (e) of 2026-12-07, formerly PRD OQ-37; finding F3 RT-1, SA-D1). Applies from release 0.2 on, not to release 0.1: release 0.1 has no logout lock, and SA/S-1 gates 0.2, not 0.1 (ADR 0059 items 2 and 18; PRD OQ-116, OQ-129). Amended 2026-12-07 (FND-01, SEC-08; PD-35; see Amendments). Amended 2026-12-09 (PD-50, see Amendment): Rust core; fallback watcher reports over a socket. Amended 2026-12-21 (see Amendment, agent-first 0.1 scope; ADR 0059, accepted 2026-12-21): no logout lock in 0.1. Amended 2026-12-22 (see Amendment, status wording): changes no decision. Amended 2026-12-28 (see Amendment, a logout ends the core process; Proposed with ADR 0061 and accepted only with it): a lock at logout ends the core process, with a bound of 0.5 seconds.

## Date

2026-12-07

## Context and problem

PD-04 says logout locks Kexat. F3's first plan, locking when the owner's audit session ends, is not available to a non-root daemon (XNU `audit_session.c`: only the superuser can reference other sessions). Decision panel F3 replaced the plan. Locking on app disconnect is worse, because an agent can kill the app and so stop Free for every agent.

## Requirements and constraints

- PD-04, FR-40, F1/SP-9 (lock within 5 seconds), D-07 (Free works with the screen locked), F3 RT-1 (high, must change).

## Options considered

1. **Owner `loginwindow` presence, polled every 2 seconds and woken by `SCDynamicStore` console-user notifications (chosen).** Two consecutive false results lock.
2. **Root session watcher** `<id>.sessiond` (pre-approved fallback): minimal root daemon on the audit session device with all-sessions set; input surface is the kernel only; reports to the core over a fourth Mach listener.
3. **Lock on app disconnect:** lets any agent stop Free at will; needs a separate PRD decision.
4. **`SCDynamicStoreCopyConsoleUser` alone:** cannot distinguish logout from fast user switching.
5. **`State:/Users/ConsoleUser` `SessionInfo`:** undocumented key, not in any public SDK header.

## Trade-off analysis

Option 1 uses only unprivileged facts and adds no root code, but whether a non-root daemon can read another user's `loginwindow` executable path, and whether an owner process can spoof the predicate, are unproven. Option 2 is robust but adds a root component, which needed a PRD decision (PD-35 e). Failure direction: a spurious lock is a denial of service cleared by one Touch ID; a missed lock leaves Kexat as it would be with the owner logged in and the screen locked, which D-07 already accepts for Free.

## Security and operational implications

- Predicate: a process owned by the enrolled owner uid with executable path `/System/Library/CoreServices/loginwindow.app/Contents/MacOS/loginwindow`. Fast user switching leaves the switched-out `loginwindow` running, so it is not logout.
- Lock wipes VMK and subkeys, ends grants, sessions and popups, closes helper jobs.
- App connection loss never locks (an agent can kill the app).
- Spoofing path: an owner process running at the system `loginwindow` path that survives logout; unproven (SA/S-1).
- Whether `proc_pidpath` returns another user's executable path to a non-root daemon is UNVERIFIED.

## Evidence

- Decision panels F3 (finding RT-1) and F1, as summarised in this ADR; [SYSTEM_ARCHITECTURE 3.1, 6.18, 7.1, SA-D1, SA/S-1](../architecture/SYSTEM_ARCHITECTURE.md)
- XNU `bsd/security/audit/audit_session.c` (fetched 2026-12-07; non-root cannot reference other sessions).
- `SCDynamicStoreCopyConsoleUser` header text: "does not provide any details about console sessions that have fast user switched out" (F3 RT-1; SDK header).
- Local `ps` on this Mac shows `loginwindow` owned by the logged-in user (VERIFIED (local) per SA 3.1).

## Decision

Use option 1 as the primary signal. If SA/S-1 fails on any of macOS 15, 26 or 27, take option 2 (pre-approved fallback, pending confirmation). Option 3 requires a separate PRD decision and is not part of this decision.

## Consequences and accepted compromises

- The primary signal is unproven; the decision stays proposed until SA/S-1 passes.
- The fallback adds a root component and a fourth listener.
- Spurious locks cost the owner a Touch ID.

## Revisit conditions

- SA/S-1 fails: adopt the root session watcher (PD-35 e).
- Apple documents a public logout notification for non-root daemons: replace the predicate.
- Multi-user: the predicate keys on a uid-to-vault mapping.

## Amendment (2026-12-07)

Integration finding FND-01. If spike SA/S-1 fails, the minimal root session watcher is the pre-approved fallback. The extra root code is accepted as a fallback only, never as the primary design. If the fallback also fails, the remaining option (lock on app disconnect, which lets any agent stop Free) is not adopted without a new PRD decision; it returns to the register in PRD section 21.

Second change, concern SEC-08. The predicate "some owner-uid process exists at the system `loginwindow` path" can be kept true after logout by a never-running copy started with `POSIX_SPAWN_START_SUSPENDED`. At each unlock the core therefore pins the owner's session `loginwindow` by pid and start time (the owner-uid process at that path whose parent is launchd and whose start time precedes the app's connection for this unlock), and locks when that pinned process exits. Another process at the same path never satisfies the predicate. Spike SA/S-1 gains the suspended-spawn case and the pinned-process rule. Normative text: SA 3.1 item 5, SEC 4.9.

## Amendment (2026-12-07, PD-35)

On 2026-12-07 PRD OQ-37 was decided as recommended, with no change; the decision is PRD PD-35. Item (e) applies here: if spike SA/S-1 shows Kexat cannot detect logout as designed, the small root session watcher (option 2) is added; if that also fails, the question returns to PRD section 21. "Pending confirmation" in the Decision and the matching revisit condition above now read as decided by PD-35 (e). Option 3 still needs a new PRD decision. This ADR stays Proposed until SA/S-1 passes.

## Amendment (2026-12-09, PD-50)

Read with ADR 0044. The Rust core evaluates the same predicate: the owner-uid `loginwindow` process pinned by pid and start time at each unlock, polled every 2 seconds. Process facts (`proc_pidpath`, start time, parent) and the `SCDynamicStore` console-user notifications are OS calls without a safe binding in the allowlist, so they sit in the one reviewed unsafe crate (ADR 0044). The lock-within-5-seconds criterion of F1/SP-9 applies with or without the notification wake-up. The pre-approved fallback, the root session watcher `<id>.sessiond`, would be a Rust binary that reports to the core over a Unix socket with the same peer checks (ADR 0044), in place of "a fourth Mach listener". Lock still wipes the VMK and subkeys (zeroising secret buffer) and ends grants, sessions, popups and helper jobs. SA/S-1 is unchanged and still gates this ADR.

## Amendment (2026-12-21): agent-first 0.1 scope (ADR 0059, Proposed)

ADR 0059 item 2 (PRD OQ-116) proposes that 0.1 has no lock at every start and no logout lock: the core unlocks by itself and stays unlocked when the owner logs out. In 0.1 the owner can stop the vault service as administrator, or uninstall; this is an available action, not a claimed containment control (SEC 11.3). Spike SA/S-1 gates 0.2 only (ADR 0059 item 18, OQ-129). The original decision stays in force for 0.2, and for 0.1 too until ADR 0059 is accepted and OQ-116 and OQ-129 are ruled.

## Amendment (2026-12-22): status wording

Changes no decision. The Status section is reworded because its opening words, "Proposed; fallback accepted (FND-01) and accepted 2026-12-07", could be read as the whole ADR being accepted. It now states three things this record already holds. The primary design (option 1) stays Proposed until spike SA/S-1 passes (Consequences; amendment of 2026-12-07, PD-35). The fallback (option 2) is pre-approved by PRD PD-35 (e) for the case that SA/S-1 fails. The decision applies from release 0.2 on, not to release 0.1: ADR 0059, accepted on 2026-12-21, gives release 0.1 no logout lock and makes SA/S-1 a gate for 0.2, not for 0.1 (ADR 0059 items 2 and 18; PRD OQ-116 and OQ-129, closed on 2026-12-21). The amendment of 2026-12-21 above is read with ADR 0059 as accepted, as the Status section of ADR 0059 says.

## Amendment (2026-12-28): a logout ends the core process (ADR 0061, Proposed)

**Status of this amendment: Proposed** with ADR 0061, and accepted only with it. "Rule" means a rule of the Decision of ADR 0061.

Where the text above says that a lock wipes the VMK and the subkeys, the wipe of the secret buffers stays, and the core process then ends (rule 8). launchd starts it again, and it is locked, as at every start. The reason is that a wipe does not reach the key copies of SQLCipher, of the cryptography crates and of stacks and heap.

- The bound is 0.5 seconds from the moment at which the watcher has decided. Two polls take up to 4 of the 5 seconds of `F1/SP-9`, whose criterion does not change.
- A core that has not held a key since its start does not end (rule 2).
- The predicate, the pinned process, `SA/S-1` and the pre-approved fallback stay as they are. The fallback watcher reports, and the core then does the same.
- What a logout does to a courier job in flight stays with PRD OQ-60, whose recommendation rule 8 follows.

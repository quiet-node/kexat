# ADR 0012: Logout lock by owner loginwindow presence; root session watcher as fallback

## Status

Proposed; fallback accepted by the CTO (FND-01) and founder accepted 2026-12-07 (PD-35 e, formerly PRD OQ-37; F3 ruling RT-1, SA-D1). Pending spike SA/S-1. Amended 2026-12-07 (FND-01, review SEC-08; founder answers; see Amendments).

## Date

2026-12-07

## Context and problem

PD-04 says logout locks the vault. F3's first plan, locking when the owner's audit session ends, is not available to a non-root daemon (XNU `audit_session.c`: only the superuser can reference other sessions). The CTO ruling replaced the plan. Locking on app disconnect is worse, because an agent can kill the app and so stop Free for every agent.

## Requirements and constraints

- PD-04, FR-40, F1/SP-9 (lock within 5 seconds), D-07 (Free works with the screen locked), F3 RT-1 (high, must change).

## Options considered

1. **Owner `loginwindow` presence, polled every 2 seconds and woken by `SCDynamicStore` console-user notifications (chosen).** Two consecutive false results lock.
2. **Root session watcher** `<id>.sessiond` (pre-approved fallback): minimal root daemon on the audit session device with all-sessions set; input surface is the kernel only; reports to the core over a fourth Mach listener.
3. **Lock on app disconnect:** lets any agent stop Free at will; needs explicit founder acceptance.
4. **`SCDynamicStoreCopyConsoleUser` alone:** cannot distinguish logout from fast user switching.
5. **`State:/Users/ConsoleUser` `SessionInfo`:** undocumented key, not in any public SDK header.

## Trade-off analysis

Option 1 uses only unprivileged facts and adds no root code, but whether a non-root daemon can read another user's `loginwindow` executable path, and whether an owner process can spoof the predicate, are unproven. Option 2 is robust but adds a root component, which the founder must accept. Failure direction: a spurious lock is a denial of service cleared by one Touch ID; a missed lock leaves the vault as it would be with the owner logged in and the screen locked, which D-07 already accepts for Free.

## Security and operational implications

- Predicate: a process owned by the enrolled owner uid with executable path `/System/Library/CoreServices/loginwindow.app/Contents/MacOS/loginwindow`. Fast user switching leaves the switched-out `loginwindow` running, so it is not logout.
- Lock wipes VMK and subkeys, ends grants, sessions and popups, closes helper jobs.
- App connection loss never locks (an agent can kill the app).
- Spoofing path: an owner process running at the system `loginwindow` path that survives logout; unproven (SA/S-1).
- Whether `proc_pidpath` returns another user's executable path to a non-root daemon is UNVERIFIED.

## Evidence

- [F3 10.2 RT-1](../architecture/decisions/F3-process-topology-install-update.md); [SYSTEM_ARCHITECTURE 3.1, 6.18, 7.1, SA-D1, SA/S-1](../architecture/SYSTEM_ARCHITECTURE.md); [F1 section 9](../architecture/decisions/F1-key-custody-unlock-approval.md)
- XNU `bsd/security/audit/audit_session.c` (fetched 2026-12-07 per F3 RT-1; non-root cannot reference other sessions).
- `SCDynamicStoreCopyConsoleUser` header text: "does not provide any details about console sessions that have fast user switched out" (F3 RT-1; SDK header).
- Local `ps` on this Mac shows `loginwindow` owned by the logged-in user (VERIFIED (local) per SA 3.1).

## Decision

Use option 1 as the primary signal. If SA/S-1 fails on any of macOS 15, 26 or 27, take option 2 (pre-approved fallback, pending founder confirmation). Option 3 requires explicit founder acceptance and is not part of this decision.

## Consequences and accepted compromises

- The primary signal is unproven; the decision stays proposed until SA/S-1 passes.
- The fallback adds a root component and a fourth listener.
- Spurious locks cost the owner a Touch ID.

## Revisit conditions

- SA/S-1 fails: adopt the root session watcher and ask the founder to confirm.
- Apple documents a public logout notification for non-root daemons: replace the predicate.
- Multi-user: the predicate keys on a uid-to-vault mapping.

## Amendment (2026-12-07)

CTO ruling on design review, FND-01. If spike SA/S-1 fails, the minimal root session watcher is the pre-approved fallback. The CTO accepts the extra root code as a fallback only, never as the primary design. If the fallback also fails, the remaining option (lock on app disconnect, which lets any agent stop Free) is not adopted without a new founder decision; it returns to the register in PRD section 21.

Second change, review SEC-08 (recorded by the design-review closure check). The predicate "some owner-uid process exists at the system `loginwindow` path" can be kept true after logout by a never-running copy started with `POSIX_SPAWN_START_SUSPENDED`. At each unlock the core therefore pins the owner's session `loginwindow` by pid and start time (the owner-uid process at that path whose parent is launchd and whose start time precedes the app's connection for this unlock), and locks when that pinned process exits. Another process at the same path never satisfies the predicate. Spike SA/S-1 gains the suspended-spawn case and the pinned-process rule. Normative text: SA 3.1 item 5, SEC 4.9.

## Amendment (2026-12-07, founder answers)

On 2026-12-07 the founder accepted the CTO recommendation on PRD OQ-37 with no change; the decision is PRD PD-35. Item (e) applies here: if spike SA/S-1 shows the vault cannot detect logout as designed, the small root session watcher (option 2) is added; if that also fails, the question returns to PRD section 21. "Pending founder confirmation" in the Decision and "ask the founder to confirm" in the revisit conditions above now read as decided by PD-35 (e). Option 3 still needs a new founder decision. This ADR stays Proposed until SA/S-1 passes.

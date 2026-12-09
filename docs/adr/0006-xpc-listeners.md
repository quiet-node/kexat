# ADR 0006: XPC transport: three Mach services, one requirement per listener, privileged client pinning

## Status

Superseded by 0044 (2026-12-09, PRD PD-50). Previously accepted 2026-12-07 (decision panels F3 and F4, finding F4 RT-10); amended 2026-12-07 (REL-07) and 2026-12-08 (PD-47), see Amendments. The text below is kept as the record of the earlier decision. The core now has no XPC listeners: the app and agents reach it over local Unix sockets with peer checks (ADR 0044, spike F1/SP-16, which replaces F1/SP-15). The hung-core rules of the REL-07 amendment carry over to the socket (ADR 0044).

## Date

2026-12-07

## Context and problem

Different peers must reach the core with different powers: the owner app may submit approval signatures and owner actions, the agent-facing binary may only issue envelope operations, and the native messaging host may only relay fill requests. The core runs in the system domain while peers run in the owner's session.

## Requirements and constraints

- PD-23, PD-26, SEC-01, SEC-20, AG-04, INV-03 (the agent listener never accepts a signature or an owner action).
- R1 8.3: one Mach service per peer class, one code-signing requirement per listener, set once before resume; clients connect with the privileged option.

## Options considered

1. **XPC with three Mach services (chosen):** `<id>.owner`, `<id>.agent`, `<id>.fill`.
2. **Unix sockets for every face, identity by peer token (F4 option D):** `LOCAL_PEERTOKEN` is racy by source (R1 F-14) and the per-message code-signing filter is lost.
3. **Local HTTP control plane (F4 option B):** no peer identity, 60-second timeouts, DNS rebinding and CSRF exposure.
4. **Service names:** F3 `<id>.agent` versus F4 `request`; F3's names were chosen (F4 RT-10).

## Trade-off analysis

XPC gives a system-checked, per-message code-signing requirement and keeps the approval class on a separate listener from agent traffic. Sockets are used only where a protocol forces them (ssh-agent, and the day-two gateway). The cost is that a system-domain daemon cannot reliably look up a user-domain service, so the app opens the connection and exports an object for core pushes (SA 4.2). Clients connect privileged and pin the core's requirement so a same-user look-alike in the user domain is never reached; whether a user-domain service could shadow the system service is UNVERIFIED (F4 RT-10).

## Security and operational implications

- Listener requirement: the designated requirement of a real Developer ID release build of the peer, copied from `codesign -d -r-`, plus `identifier`, plus a `CFBundleVersion` floor clause (see ADR 0007).
- Core checks effective uid equals the enrolled owner uid and logs the audit session id.
- The app is the only peer whose connection can submit a signature (ADR 0011).
- Message fields are plist types only, with fixed caps; no custom `NSSecureCoding`.
- `SecCodeCreateWithXPCMessage` availability and behaviour on macOS 15 is UNVERIFIED (SA SEC 12; F3/S4).

## Evidence

- [R1 8.3, F-12 to F-14](../research/tech/R1-macos-isolation-ipc.md); decision panels F3 and F4 (finding RT-10), as summarised in this ADR; [SYSTEM_ARCHITECTURE 4.1, 4.2](../architecture/SYSTEM_ARCHITECTURE.md)
- `NSXPCConnection.setCodeSigningRequirement`: https://developer.apple.com/documentation/foundation/nsxpcconnection/setcodesigningrequirement(_:) (VERIFIED from Apple documentation, checked before 2026-12-07).

## Decision

The core vends exactly three Mach services, `<id>.owner`, `<id>.agent` and `<id>.fill`, each with one code-signing requirement set once before resume. Peers connect with the privileged option and pin the core's requirement. The owner channel is app-initiated with core pushes. The only other core listeners are `run/ssh/agent.sock` and, on day two, `run/gateway.sock`, both Unix sockets (ADR 0021, ADR 0022).

## Consequences and accepted compromises

- XPC code-signing requirements for command-line tools (info-plist clauses) need a spike (F3/S4); fallback is an accept-time signing-information check.
- The shim and CLI are "a Kexat binary", not "an honest agent"; any agent can drive them (R1 S6).

## Revisit conditions

- F3/S4 or F1/SP-5 shows the version clause does not work for a command-line tool: use the accept-time check (already specified).
- Cloud agents or a second user enter scope: add a remote face that sets `principal` from its own authentication.

## Amendment (2026-12-07)

Design-review concern REL-07 (SA-D14). A hung or unreachable core now has defined behaviour.

- Every XPC call that is not a deliberate wait carries a per-call deadline (starting value 10 seconds).
- When the core does not answer or the connection fails, the `kexat` binary emits the refusal code `vault_unavailable` itself, with the message "The vault is not running or not responding; ask the owner" and a distinct exit code. The app shows "not responding".
- The app re-establishes its owner connection on invalidation with exponential backoff capped at 5 seconds and re-sends `hello`.
- The core never kills itself. There is no automatic watchdog restart, because that would apply the PD-04 lock to a state that is not a crash. The owner restarts the core deliberately, by restarting the Mac or by running the `sudo launchctl kickstart` command the Kexat window shows (one admin prompt), followed by the normal PD-04 unlock (SA 7.1).
- A condition that makes the vault unusable (SQLCipher runtime guard failure, crash loop, failed migration, missing data) puts the core in a `degraded` state that stays up, answers agents with `vault_locked` and a distinct reason, never opens the database for agents, and shows the reason in the Kexat window (ADR 0035).

## Amendment (2026-12-08, PD-47 no paid Apple account)

Read with ADR 0043. The listener requirement can no longer name a Developer ID or Team ID. It pins a requirement without a Team ID, for example the code directory hash of the genuine peer recorded at install and at each update from the single package (ADR 0002), plus `identifier`, plus the `CFBundleVersion` floor clause. Spike F1/SP-15 decides whether this admits only the genuine peers. If it fails, dependent work stops and the maintainers choose between paying and a stated weaker guard; there is no silent fallback.

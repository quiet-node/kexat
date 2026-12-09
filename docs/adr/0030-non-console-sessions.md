# ADR 0030: Remote Login sessions: Free hand-over and fill off by default

## Status

Accepted 2026-12-07 (PD-35 d; F4 RT-18; formerly PRD OQ-37 item d). Amended 2026-12-07 (PD-35, see Amendment). Amended 2026-12-09 (PD-48, PD-50, see Amendment): fill out of the first release; audit session id read from the socket peer.

## Date

2026-12-07

## Context and problem

D-06 and D-07 make Free secrets available to every agent, assuming local agents. A thief or intruder with the login password and Remote Login enabled can use every Free secret over SSH, including Free hand-over values (`reveal` with no popup) and Free website logins, while the console shows nothing (F4 RT-18).

## Requirements and constraints

- D-06, D-07, PD-11, PD-22, SEC-03, FR-24; AG-05 (no per-agent configuration); F4 RT-18 (medium).

## Options considered

1. **Vault-wide owner setting, off by default, that serves Free hand-over and fill to non-console audit sessions; always log the audit session id (chosen).**
2. **No distinction:** thief with the password and Remote Login gets Free secrets silently.
3. **Per-agent configuration:** conflicts with AG-05; this is a setting about where requests come from.

## Trade-off analysis

The default-off setting narrows D-07 only for non-console audit sessions, so local agents are unaffected. It does not stop Free blind uses (`http_request`, SSH signing) from a remote session; those are still logged with the audit session id. The narrowing is accepted by PD-35 (d).

## Security and operational implications

- Core records the XPC audit session id on every request and logs it; the popup shows it when not the console session.
- Setting is an owner action with Touch ID (it gives agents more).
- Does not address Ask (still needs the owner's Touch ID at the Mac).

## Evidence

- F4 red-team finding RT-18 (plain id); [SYSTEM_ARCHITECTURE 4.8.2, 10](../architecture/SYSTEM_ARCHITECTURE.md); [R1 8.3 item 3 (asid)](../research/tech/R1-macos-isolation-ipc.md)

## Decision

Add a vault-wide owner setting, off by default, that allows Free hand-over and website fill to non-console audit sessions. Always log the audit session id. Proceed on this recommendation, pending confirmation.

## Consequences and accepted compromises

- Free blind uses still work from remote sessions.
- Owners who rely on remote agents must switch the setting on.

## Revisit conditions

- PD-35 (d) is reversed: document the exposure plainly.
- Dogfooding shows remote agents are common: reconsider the default.

## Amendment (2026-12-07, PD-35)

On 2026-12-07 PRD OQ-37 was decided as PRD PD-35. Item (d) is this ADR: over Remote Login, Free hand-over and Free website fill are off by default, and Free blind uses still work and are logged. The default-off setting is kept. "Proceed on this recommendation, pending confirmation" in the Decision now reads as decided by PD-35 (d), and the revisit condition "PD-35 (d) is reversed" applies only if that decision changes.

## Amendment (2026-12-09, PD-48, PD-50)

- **No website fill (PD-48).** There is no browser extension and no website fill in the first release (ADR 0046), so the setting covers Free hand-over only; its website-fill half is moot until browser fill returns.
- **Audit session id over the socket (PD-50).** The core is the Rust daemon of ADR 0044 and agents and the app reach it over a local Unix socket, not XPC. The "XPC audit session id" above becomes the audit session id the core reads from the socket peer's audit token. Whether the core can read it that way is UNVERIFIED until F1/SP-16 passes. The default-off setting, the Touch ID owner action and the logging of the audit session id on every request are unchanged.

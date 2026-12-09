# ADR 0030: Remote Login sessions: Free hand-over and fill off by default

## Status

Accepted 2026-12-07 (founder accepted the CTO recommendation, PD-35 d; F4 RT-18; formerly PRD OQ-37 item d). Amended 2026-12-07 (founder answers, see Amendment).

## Date

2026-12-07

## Context and problem

D-06 and D-07 make Free secrets available to every agent, assuming local agents. A thief or intruder with the login password and Remote Login enabled can use every Free secret over SSH, including Free hand-over values (`reveal` with no popup) and Free website logins, while the console shows nothing (F4 RT-18).

## Requirements and constraints

- D-06, D-07, PD-11, PD-22, SEC-03, FR-24; AG-05 (no per-agent configuration); F4 RT-18 (medium, founder-level).

## Options considered

1. **Vault-wide owner setting, off by default, that serves Free hand-over and fill to non-console audit sessions; always log the audit session id (chosen).**
2. **No distinction:** thief with the password and Remote Login gets Free secrets silently.
3. **Per-agent configuration:** conflicts with AG-05; this is a setting about where requests come from.

## Trade-off analysis

The default-off setting narrows D-07 only for non-console audit sessions, so local agents are unaffected. It does not stop Free blind uses (`http_request`, SSH signing) from a remote session; those are still logged with the audit session id. The founder must accept the narrowing.

## Security and operational implications

- Core records the XPC audit session id on every request and logs it; the popup shows it when not the console session.
- Setting is an owner action with Touch ID (it gives agents more).
- Does not address Ask (still needs the owner's Touch ID at the Mac).

## Evidence

- [F4 10 RT-18](../architecture/decisions/F4-agent-surface-protocols.md); [SYSTEM_ARCHITECTURE 4.8.2, 10](../architecture/SYSTEM_ARCHITECTURE.md); [R1 8.3 item 3 (asid)](../research/tech/R1-macos-isolation-ipc.md)

## Decision

Add a vault-wide owner setting, off by default, that allows Free hand-over and website fill to non-console audit sessions. Always log the audit session id. Proceed on this recommendation, pending founder confirmation.

## Consequences and accepted compromises

- Free blind uses still work from remote sessions.
- Founders who rely on remote agents must switch the setting on.

## Revisit conditions

- Founder rejects the setting: document the exposure plainly.
- Dogfooding shows remote agents are common: reconsider the default.

## Amendment (2026-12-07, founder answers)

On 2026-12-07 the founder accepted the CTO recommendation on PRD OQ-37 with no change; the decision is PRD PD-35. Item (d) is this ADR: over Remote Login, Free hand-over and Free website fill are off by default, and Free blind uses still work and are logged. The default-off setting is kept. "Proceed on this recommendation, pending founder confirmation" in the Decision now reads as decided by PD-35 (d), and the revisit condition "Founder rejects the setting" no longer applies.

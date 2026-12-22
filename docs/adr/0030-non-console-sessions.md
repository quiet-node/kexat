# ADR 0030: Remote Login sessions: Free hand-over and fill off by default

## Status

Accepted 2026-12-07 (PD-35 d; F4 RT-18; formerly PRD OQ-37 item d). Amended 2026-12-07 (PD-35, see Amendment). Amended 2026-12-09 (PD-48, PD-50, see Amendment): fill out of the first release; audit session id read from the socket peer. Amended 2026-12-11 (see Amendment): the default rests on an audit session id read that is unproven and may be laundered. Amended 2026-12-11 (see Amendment, website fill returns): the website-fill half of the setting applies again with ADR 0052. Amended 2026-12-12 (see Amendment, ADR 0052 accepted): ADR 0052 accepted (PRD PD-93), keeping its pending conditions; accepted with it: the amendment of 2026-12-11 "website fill returns". Amended 2026-12-22 (see Amendment, older ADRs read for release 0.1; Proposed, pending PRD OQ-151 and, for each part that rests on another pending amendment, the acceptance of that amendment): in 0.1 the setting is absent and stays off.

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

## Amendment (2026-12-11): audit session id laundering

This amendment changes no decision. It records what the default-off setting rests on.

- **The read is not of the connector.** The setting tells console from non-console requests by the audit session id the core reads from the socket peer's audit token (Amendment of 2026-12-09). Research R1 F-14 found that `LOCAL_PEERTOKEN` reports the last process that used the peer socket, not the process that connected. The audit session id the core reads can therefore name a process other than the one that asked.
- **Laundering.** A process of the owner started in a Remote Login session might get a process that runs in the console audit session to connect or to use a connection for it: for example by launching a program through LaunchServices while the owner is logged in at the console, by loading a user LaunchAgent, or by handing it a descriptor. Whether a launch started from an SSH session lands in the console audit session is UNVERIFIED. If it does, a same-user remote actor can make a non-console request look like a console one, and the default-off setting does not stop it.
- **Status of the default.** The default-off setting, the Touch ID owner action and the logging of the audit session id on every request are unchanged. Until F1/SP-16 passes and records the audit session id read in these laundering cases (case added to its row in IMPLEMENTATION_PLAN section 2), the setting is unproven against a same-user remote actor. Whether the Remote Login row of SEC 11.1 must be narrowed is a claims-list question for SEC 11 (TM T-111).

## Amendment (2026-12-11): website fill returns

- With ADR 0052 (proposed 2026-12-11, built last) website fill returns, so the website-fill half of this setting applies again: over Remote Login, Free website fill is off by default. Recommended, with the passkey work: the same default for Free passkey signatures. The caveat of the amendment of 2026-12-11 on the audit session id applies to fill as to hand-over.

## Amendment (2026-12-12): ADR 0052 accepted

- On 2026-12-12 the maintainers accepted ADR 0052 (PRD PD-93), keeping its pending conditions (its spikes, or design-only status, or open questions). Accepted with it, as tied to it: the amendment of 2026-12-11 "website fill returns" above; nothing in it that depends on a spike is claimed until it passes. Every other amendment above keeps its own status.

## Amendment (2026-12-22): older ADRs read for release 0.1 (Proposed)

Proposed, pending PRD OQ-151; it takes effect only when maintainers accept it. A part that rests on another amendment still pending takes effect only with that amendment. It applies to 0.1 only, restates ADR 0059 and its amendments, and decides nothing of its own. The item numbers below are those of ADR 0059.

- **The setting is absent (items 10 and 19).** `enable_nonconsole_free` needs Touch ID and is not in 0.1, so the default stays off and cannot be changed.
- **What is refused (item 10).** `kexat run`, `reveal` and the return of a visible website password are refused to a request whose audit session is not the console session. A TOTP code follows the same rule. So does the return of an `environment_value`, where the ADR 0059 amendment that adds this kind is accepted (PRD OQ-174), and the return of a login's username with its password (PRD OQ-160).
- **What still works (item 10).** Blind uses through the courier work over Remote Login and are logged with the audit session id.
- **Merged rows (item 22).** "Always logged" does not hold for every row (ADR 0014, byte-layout amendment of 2026-12-22, Proposed). In a merged row whose callers differ in the audit session id, the id is absent. The rows that only count (event types 24, 25 and 26) and the rows with no caller never carry it. PRD OQ-138 asks whether the id joins the merge key of uses, which would remove the first case for uses only.
- **Stated limit (item 10).** The audit session id is unproven until F1/SP-16 runs in 0.2, so this is a default and not a claim.

The text above stays in force for 0.2.

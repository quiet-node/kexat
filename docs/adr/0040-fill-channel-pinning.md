# ADR 0040: Ask website fills pinned to the browser channel present at approval time

## Status

Accepted (CTO ruling on design review, 2026-12-07; SEC-01). Public wording of the residual: founder accepted 2026-12-07 (PD-34 c); stays broad until TM/SP-10 passes and an independent review confirms it (roadmap, ADR 0042; DP-8). Pending spikes F3/S10 and F4/S5 (TM/SP-10). Amended 2026-12-07 (DP-8; founder answers; see Amendments). Amended 2026-12-08 (PD-46, see Amendment).

## Date

2026-12-07

## Context and problem

The core sent a fill to whichever native messaging channel answered `locate` with a matching tab. A hostile owner-account process with no special permissions can start the genuine native messaging host by hand, kill the browser-spawned host (same uid), and receive the username, password and live code of an Ask login the next time any honest session with a live approval calls `fill`. The owner approved "this agent, this site"; the value went to an unrelated process with no popup and no alert. The grant check bound the requesting session, but nothing bound the delivery channel (SEC-01).

## Requirements and constraints

- PD-22, PD-02, FR-20, D-14; SEC-01 (high); TM T-046, T-053, T-109; F4 RT-2, RT-3; E-5.

## Options considered

1. **Deliver Ask fills only to channels whose host's reported parent is a signed, supported browser, pinned at grant time to the parent browser process (chosen).**
2. **Browser-parent rule only, no pinning:** a rogue host that impersonates a browser parent after the approval still wins.
3. **No change, wording only:** leaves "any process, any time" exposure for Ask logins.

## Trade-off analysis

Pinning moves the attack from "any process, any time after any approval" to "a process already in place before the approval that impersonates a browser parent". The parent check is reported and racy (SA 3.6), so this is a narrowing, not a closure, and the claim wording must change either way.

## Security and operational implications

- When the grant is created, the core records the set of qualifying channels connected at that moment: channels whose host's reported parent is a signed, supported browser binary (code identity checked against a fixed list of browser Team IDs and identifiers). The pin identifies the parent browser process (pid plus start time), not the native-messaging port, so an MV3 service-worker restart that reconnects the same browser process keeps the pin (SA 4.8.1, SEC 4.7).
- `locate` and `fill` for that grant go only to channels in the pinned set. A channel whose parent is another process, an unsupported program or an unsigned binary never receives an Ask value, even when it is the only one connected; a channel that connects after the grant is not in the set. Otherwise the core refuses with `browser_not_connected` and logs the refused channel's reported parent. If no qualifying channel was connected when the grant was created, the grant cannot be used for fill.
- The security review also proposed refusing whenever the set of connected channels changed at all since the grant. That is not adopted: pinning to the browser process gives the same protection against a later rogue channel without breaking fills on a reconnect (SEC 4.7).
- The vault-window log entry shows the delivering channel's reported parent.
- Free fills are unchanged: any owner-account process can obtain a Free website login (E-5).
- Test case for TM/SP-10: a rogue host plus a killed genuine host plus an honest Ask fill must fail.

## Evidence

- [Security review SEC-01](../architecture/review/security.md); [SYSTEM_ARCHITECTURE SA-D18, 3.6, 4.8.1, 6.9](../architecture/SYSTEM_ARCHITECTURE.md); [THREAT_MODEL T-046, T-053, T-109](../security/THREAT_MODEL.md); [F4 RT-2, RT-3](../architecture/decisions/F4-agent-surface-protocols.md); [ADR 0023](0023-browser-fill-passkeys.md).

## Decision

Pin each Ask website-fill grant to the qualifying browser processes connected at grant time, deliver only to channels whose reported parent is one of them, and state the residual publicly.

## Consequences and accepted compromises

- Stated residual: a rogue channel that is already connected, alone, when the grant is created is pinned with it; a process that launches a real browser binary as the host's parent passes the parent check (T-109).
- Public wording (OQ-35): "Any program on the Mac can obtain a Free website login, and an Ask website login while any session's approval for it is live."
- A browser restart during an approved task (a new browser process) forces a new approval; a service-worker reconnect does not.

## Revisit conditions

- TM/SP-10 shows the reported parent can be spoofed cheaply: treat Ask fills as no stronger than Free in all wording.
- Browsers offer an authenticated native messaging caller identity.

## Amendment (2026-12-07): public wording (DP-8)

CTO ruling DP-8. The public wording for Ask website logins stays broad ("any program in your account can obtain it while an approval is live") until TM/SP-10 passes and the external security review confirms the pinning; only then may it narrow. SECURITY_ARCHITECTURE 11.1 and PRD OQ-35 (c) follow this rule.

## Amendment (2026-12-07, founder answers)

On 2026-12-07 the founder accepted the CTO recommendation on PRD OQ-35 with no change; the decision is PRD PD-34. Item (c) is the public wording of this ADR's residual: "any program on the Mac can obtain a Free website login, and an Ask website login while any session's approval for it is live". It stays this broad until spike TM/SP-10 passes and the external security review confirms the fill pinning (DP-8). The references to OQ-35 above now read as decided by PD-34 (c). Spikes F3/S10 and F4/S5 (TM/SP-10) are still pending.

## Amendment (2026-12-08, PD-46 zero budget)

The condition in the public-wording amendment above (DP-8) changes from "until TM/SP-10 passes and the external security review confirms the pinning" to "until TM/SP-10 passes and an independent review confirms it (roadmap, ADR 0042)". No paid review happens in the first release, so the wording stays broad: "any program in your account can obtain it while an approval is live". No claim is added.
